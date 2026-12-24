//! Images that the demo apps show but the repository does not hold: the
//! server downloads each from where it is published, scales it down to the
//! width it needs, and serves it at a path of its own.
//!
//! A display downloads images only from the origin its session came from
//! (design decision 9), so an image published elsewhere has to come
//! through this server. Each image is downloaded once, when the server
//! starts, and kept in memory; a request that comes before it is ready
//! waits for it. If the download fails, requests get 502 Bad Gateway, the
//! display draws the background color instead, and the first request after
//! [`RETRY_AFTER`] tries again; requests until then get the failure at once
//! instead of each waiting for a download of its own.

use std::collections::HashMap;
use std::io::Cursor;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::Router;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use image::codecs::jpeg::JpegEncoder;
use tokio::sync::Mutex;

/// An image published on another server.
pub struct RemoteImage {
    /// Where this server serves it, such as `/images/andromeda.jpg`.
    pub path: &'static str,
    /// Where it is downloaded from.
    pub source: &'static str,
    /// It is scaled down to at most this many pixels wide.
    pub max_width: u32,
}

/// "Andromeda galaxy 2023" by Taavi Niittee, released under CC0, from
/// <https://commons.wikimedia.org/wiki/File:Andromeda_galaxy_2023.jpg>.
/// The original is 9363 by 6162 pixels; 6016 wide covers a 6K screen.
pub const ANDROMEDA: RemoteImage = RemoteImage {
    path: "/images/andromeda.jpg",
    source: "https://upload.wikimedia.org/wikipedia/commons/1/10/Andromeda_galaxy_2023.jpg",
    max_width: 6016,
};

/// Every image the demo apps show.
pub const IMAGES: &[&RemoteImage] = &[&ANDROMEDA];

/// Largest download accepted, in bytes.
const MAX_DOWNLOAD: usize = 64 << 20;
/// Largest image accepted, in pixels on each side, so that decoding stays
/// within a bounded amount of memory.
const MAX_SOURCE_SIDE: u32 = 16384;
const JPEG_QUALITY: u8 = 88;
/// How long a browser may keep an image without asking again.
const CACHE_SECONDS: u32 = 24 * 60 * 60;
/// Sent to the servers images come from, which ask automated clients to say
/// what they are.
const USER_AGENT: &str = "viewwire-demo-server (+https://github.com/wireos-dev/viewwire)";

/// How long after a failed download requests get the failure without
/// downloading again.
const RETRY_AFTER: Duration = Duration::from_secs(30);

/// Where an image stands.
enum Slot {
    NotTried,
    Ready(Arc<Vec<u8>>),
    Failed { error: String, at: Instant },
}

/// Each image by path.
type Ready = HashMap<&'static str, Mutex<Slot>>;

/// The images, downloaded on demand and kept once ready.
#[derive(Clone)]
pub struct RemoteImages {
    client: reqwest::Client,
    ready: Arc<Ready>,
}

impl RemoteImages {
    pub fn new(images: &[&'static RemoteImage]) -> RemoteImages {
        let client = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(60))
            .build()
            .expect("an HTTP client");
        let ready = images
            .iter()
            .map(|image| (image.path, Mutex::new(Slot::NotTried)))
            .collect();
        RemoteImages {
            client,
            ready: Arc::new(ready),
        }
    }

    /// Routes that serve `images`, which must be those given to
    /// [`RemoteImages::new`].
    pub fn routes(&self, images: &[&'static RemoteImage]) -> Router {
        images.iter().fold(Router::new(), |router, &image| {
            let this = self.clone();
            router.route(
                image.path,
                get(move || async move { this.respond(image).await }),
            )
        })
    }

    /// Starts downloading every image in the background, so that the first
    /// display does not wait.
    pub fn prefetch(&self, images: &[&'static RemoteImage]) {
        for &image in images {
            let this = self.clone();
            tokio::spawn(async move {
                if let Err(error) = this.get(image).await {
                    eprintln!("cannot prepare {}: {error}", image.path);
                }
            });
        }
    }

    async fn respond(&self, image: &'static RemoteImage) -> Response {
        match self.get(image).await {
            Ok(bytes) => (
                [
                    (header::CONTENT_TYPE, HeaderValue::from_static("image/jpeg")),
                    (
                        header::CACHE_CONTROL,
                        HeaderValue::from_str(&format!("public, max-age={CACHE_SECONDS}"))
                            .expect("a valid header"),
                    ),
                ],
                bytes.as_ref().clone(),
            )
                .into_response(),
            Err(error) => (StatusCode::BAD_GATEWAY, error).into_response(),
        }
    }

    /// The image, ready to serve: downloaded and scaled the first time, and
    /// again after a failure once [`RETRY_AFTER`] has passed.
    pub async fn get(&self, image: &'static RemoteImage) -> Result<Arc<Vec<u8>>, String> {
        let slot = self
            .ready
            .get(image.path)
            .ok_or_else(|| format!("{} is not a known image", image.path))?;
        // Held while downloading, so that requests in the meantime wait
        // instead of downloading again.
        let mut slot = slot.lock().await;
        match &*slot {
            Slot::Ready(bytes) => return Ok(bytes.clone()),
            Slot::Failed { error, at } if at.elapsed() < RETRY_AFTER => return Err(error.clone()),
            _ => {}
        }
        let scaled = match self.prepare(image).await {
            Ok(scaled) => scaled,
            Err(error) => {
                *slot = Slot::Failed {
                    error: error.clone(),
                    at: Instant::now(),
                };
                return Err(error);
            }
        };
        println!(
            "Prepared {} from {} ({} bytes)",
            image.path,
            image.source,
            scaled.len()
        );
        let bytes = Arc::new(scaled);
        *slot = Slot::Ready(bytes.clone());
        Ok(bytes)
    }

    /// Downloads and scales the image.
    async fn prepare(&self, image: &'static RemoteImage) -> Result<Vec<u8>, String> {
        let downloaded = self.download(image.source).await?;
        let max_width = image.max_width;
        tokio::task::spawn_blocking(move || scale_down(&downloaded, max_width))
            .await
            .map_err(|error| format!("scaling failed: {error}"))?
    }

    async fn download(&self, url: &str) -> Result<Vec<u8>, String> {
        let mut response = self
            .client
            .get(url)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(|error| format!("cannot download {url}: {error}"))?;
        let mut bytes = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|error| format!("cannot download {url}: {error}"))?
        {
            if bytes.len() + chunk.len() > MAX_DOWNLOAD {
                return Err(format!("{url} is larger than {MAX_DOWNLOAD} bytes"));
            }
            bytes.extend_from_slice(&chunk);
        }
        Ok(bytes)
    }
}

/// `bytes`, an image, as a JPEG at most `max_width` pixels wide, keeping its
/// aspect ratio. Smaller images keep their size. Re-encoding even those
/// means that only what this server made is ever served.
pub fn scale_down(bytes: &[u8], max_width: u32) -> Result<Vec<u8>, String> {
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| error.to_string())?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_SOURCE_SIDE);
    limits.max_image_height = Some(MAX_SOURCE_SIDE);
    reader.limits(limits);
    let decoded = reader
        .decode()
        .map_err(|error| format!("cannot decode: {error}"))?;
    let scaled = if decoded.width() > max_width {
        let height = (u64::from(decoded.height()) * u64::from(max_width)
            / u64::from(decoded.width()))
        .max(1) as u32;
        // An area average in integers: resize_exact would first make a
        // float image as wide as the original, some 600 MB for a 9363-pixel
        // photo.
        decoded.thumbnail_exact(max_width, height)
    } else {
        decoded
    };
    let mut out = Vec::new();
    JpegEncoder::new_with_quality(&mut out, JPEG_QUALITY)
        .encode_image(&scaled.to_rgb8())
        .map_err(|error| format!("cannot encode: {error}"))?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    fn jpeg(width: u32, height: u32) -> Vec<u8> {
        let pixels = image::RgbImage::from_fn(width, height, |x, y| {
            image::Rgb([(x % 256) as u8, (y % 256) as u8, 128])
        });
        let mut out = Vec::new();
        JpegEncoder::new_with_quality(&mut out, 90)
            .encode_image(&pixels)
            .unwrap();
        out
    }

    fn size(bytes: &[u8]) -> (u32, u32) {
        let decoded = image::load_from_memory(bytes).unwrap();
        (decoded.width(), decoded.height())
    }

    #[test]
    fn large_images_are_scaled_down_keeping_their_shape() {
        assert_eq!(size(&scale_down(&jpeg(300, 200), 120).unwrap()), (120, 80));
        // Smaller ones keep their size.
        assert_eq!(size(&scale_down(&jpeg(100, 50), 120).unwrap()), (100, 50));
    }

    #[test]
    fn what_is_not_an_image_is_refused() {
        assert!(scale_down(b"<html>not found</html>", 120).is_err());
    }

    #[tokio::test]
    async fn an_image_is_downloaded_once_and_then_served_from_memory() {
        // A server that publishes one image and counts its downloads.
        let downloads = Arc::new(AtomicUsize::new(0));
        let counter = downloads.clone();
        let published = Router::new().route(
            "/galaxy.jpg",
            get(move || {
                counter.fetch_add(1, Ordering::SeqCst);
                async { jpeg(400, 300) }
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, published).await });

        let source: &'static str = Box::leak(format!("http://{address}/galaxy.jpg").into());
        let image: &'static RemoteImage = Box::leak(Box::new(RemoteImage {
            path: "/images/galaxy.jpg",
            source,
            max_width: 200,
        }));
        let images = RemoteImages::new(&[image]);
        let first = images.get(image).await.unwrap();
        let second = images.get(image).await.unwrap();
        assert_eq!(size(&first), (200, 150));
        assert_eq!(first, second);
        assert_eq!(downloads.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn a_failed_download_is_tried_again_only_after_a_while() {
        // A server that fails every download, and counts them.
        let downloads = Arc::new(AtomicUsize::new(0));
        let counter = downloads.clone();
        let failing = Router::new().route(
            "/galaxy.jpg",
            get(move || {
                counter.fetch_add(1, Ordering::SeqCst);
                async { StatusCode::SERVICE_UNAVAILABLE }
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, failing).await });

        let source: &'static str = Box::leak(format!("http://{address}/galaxy.jpg").into());
        let image: &'static RemoteImage = Box::leak(Box::new(RemoteImage {
            path: "/images/failing.jpg",
            source,
            max_width: 200,
        }));
        let images = RemoteImages::new(&[image]);
        assert!(images.get(image).await.is_err());
        // Right after, the failure is answered without downloading.
        assert!(images.get(image).await.is_err());
        assert_eq!(downloads.load(Ordering::SeqCst), 1);
        // Once the wait is over, the next request downloads again.
        if let Slot::Failed { at, .. } = &mut *images.ready[image.path].lock().await {
            *at -= RETRY_AFTER;
        }
        assert!(images.get(image).await.is_err());
        assert_eq!(downloads.load(Ordering::SeqCst), 2);
    }
}
