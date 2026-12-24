//! Pictures: the images of layers' `background_image`, downloaded with HTTP
//! GET from the page's own origin, as the display core guarantees that each
//! is named by a path.
//!
//! The browser downloads and decodes a picture as an `<img>`. Once it has
//! loaded, it is drawn into a 2D canvas, which a renderer uploads as it does
//! rasterized text, with mipmaps, so that a large picture stays smooth when
//! drawn small. A picture that fails to load is downloaded again after a
//! wait that doubles with each failure, from [`FIRST_RETRY_MS`] up to
//! [`MAX_RETRY_MS`]. A picture not drawn for [`UNUSED_MS`] is freed, and
//! downloaded again, usually from the browser's cache, if it is drawn later.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use wasm_bindgen::prelude::*;
use web_sys::{HtmlCanvasElement, HtmlImageElement};

use super::frame::{PictureSource, TextSize};
use super::text::canvas_2d;

/// The largest picture, in pixels on each side; larger ones are not drawn.
/// It is the largest texture WebGPU guarantees, and enough to cover a 6K or
/// 8K screen at its native resolution. On a device that cannot make a
/// texture this large, the renderer refuses to upload the picture, which is
/// then not drawn.
pub const MAX_PICTURE_SIZE: u32 = 8192;
/// How long a picture stays uploaded without being drawn.
const UNUSED_MS: f64 = 30_000.0;
/// How long to wait before downloading a picture again after it first
/// fails: a server that proxies it may have failed only for a moment.
const FIRST_RETRY_MS: f64 = 5_000.0;
/// The longest wait between downloads of a picture that keeps failing.
const MAX_RETRY_MS: f64 = 300_000.0;

/// How long to wait before the next download of a picture after one more
/// failure, given the wait before the last one, if it failed before.
fn retry_wait(previous: Option<f64>) -> f64 {
    previous.map_or(FIRST_RETRY_MS, |wait| (wait * 2.0).min(MAX_RETRY_MS))
}

enum Picture<T> {
    Loading,
    Ready {
        texture: T,
        size: (u32, u32),
        /// When the picture was last drawn, in milliseconds.
        last_used: f64,
    },
    /// Downloaded again once a frame at or after `retry_at` uses it.
    Failed {
        retry_at: f64,
    },
}

/// Pictures that finished loading, as canvases, or `None` for those that
/// could not be loaded, waiting to be uploaded.
type Arrivals = Rc<RefCell<Vec<(Arc<str>, Option<HtmlCanvasElement>)>>>;

/// Pictures with textures of type `T`, by path.
pub struct PictureCache<T> {
    pictures: HashMap<Arc<str>, Picture<T>>,
    arrivals: Arrivals,
    /// The wait before the last retry of each picture that has failed since
    /// it last loaded.
    waits: HashMap<Arc<str>, f64>,
    /// The time of the frame being built, in milliseconds.
    now: f64,
}

impl<T> PictureCache<T> {
    pub fn new() -> Self {
        PictureCache {
            pictures: HashMap::new(),
            arrivals: Rc::default(),
            waits: HashMap::new(),
            now: 0.0,
        }
    }

    /// Whether the frame at `now` should be drawn for the pictures' sake:
    /// some have finished loading, or one that failed is due to be
    /// downloaded again.
    pub fn need_frame(&self, now: f64) -> bool {
        !self.arrivals.borrow().is_empty()
            || self
                .pictures
                .values()
                .any(|picture| matches!(picture, Picture::Failed { retry_at } if now >= *retry_at))
    }

    /// Records that the picture at `url` failed, and when to try it again.
    fn failed(&mut self, url: &Arc<str>) -> Picture<T> {
        let wait = retry_wait(self.waits.get(url).copied());
        self.waits.insert(url.clone(), wait);
        Picture::Failed {
            retry_at: self.now + wait,
        }
    }

    /// Starts a frame at `now`: uploads, with `upload`, the pictures that
    /// have loaded since the last one.
    pub fn begin_frame(
        &mut self,
        now: f64,
        mut upload: impl FnMut(&HtmlCanvasElement, TextSize) -> Option<T>,
    ) {
        self.now = now;
        let arrivals = std::mem::take(&mut *self.arrivals.borrow_mut());
        for (url, canvas) in arrivals {
            let size = canvas
                .as_ref()
                .map(|canvas| (canvas.width(), canvas.height()));
            let texture = canvas.zip(size).and_then(|(canvas, (width, height))| {
                let size = TextSize {
                    width,
                    height,
                    advance: 0.0,
                    padding: 0.0,
                };
                upload(&canvas, size)
            });
            let picture = match (texture, size) {
                (Some(texture), Some(size)) => {
                    self.waits.remove(&url);
                    Picture::Ready {
                        texture,
                        size,
                        last_used: now,
                    }
                }
                _ => {
                    warn(&format!("cannot load the picture {url}"));
                    self.failed(&url)
                }
            };
            self.pictures.insert(url, picture);
        }
    }

    pub fn texture(&self, url: &str) -> Option<&T> {
        match self.pictures.get(url) {
            Some(Picture::Ready { texture, .. }) => Some(texture),
            _ => None,
        }
    }

    /// Frees, with `free`, the pictures not drawn for a while.
    pub fn free_unused(&mut self, mut free: impl FnMut(T)) {
        let now = self.now;
        let unused: Vec<Arc<str>> = self
            .pictures
            .iter()
            .filter(|(_, picture)| {
                matches!(picture, Picture::Ready { last_used, .. } if now - last_used > UNUSED_MS)
            })
            .map(|(url, _)| url.clone())
            .collect();
        for url in unused {
            if let Some(Picture::Ready { texture, .. }) = self.pictures.remove(&url) {
                free(texture);
            }
        }
    }
}

impl<T> PictureSource for PictureCache<T> {
    fn picture(&mut self, url: &Arc<str>) -> Option<(u32, u32)> {
        match self.pictures.get_mut(url) {
            Some(Picture::Ready {
                size, last_used, ..
            }) => {
                *last_used = self.now;
                Some(*size)
            }
            Some(Picture::Loading) => None,
            Some(Picture::Failed { retry_at }) if self.now < *retry_at => None,
            _ => {
                let picture = match download(url.clone(), self.arrivals.clone()) {
                    Ok(()) => Picture::Loading,
                    Err(error) => {
                        warn(&format!("cannot download the picture {url}: {error:?}"));
                        self.failed(url)
                    }
                };
                self.pictures.insert(url.clone(), picture);
                None
            }
        }
    }
}

/// Starts downloading the picture at `url`; once it has loaded, or failed
/// to, it is added to `arrivals`.
fn download(url: Arc<str>, arrivals: Arrivals) -> Result<(), JsValue> {
    let image = HtmlImageElement::new()?;
    let element = image.clone();
    let path = url.clone();
    // Only one of load and error fires, so the callback runs once.
    let done = Closure::once_into_js(move || {
        let canvas = to_canvas(&element);
        arrivals.borrow_mut().push((url, canvas));
    });
    image.set_onload(Some(done.unchecked_ref()));
    image.set_onerror(Some(done.unchecked_ref()));
    // A path resolves against the page, whose origin the session's
    // WebSocket shares.
    image.set_src(&path);
    Ok(())
}

/// `image` drawn into a canvas of its size, or `None` if it did not load or
/// is too large.
fn to_canvas(image: &HtmlImageElement) -> Option<HtmlCanvasElement> {
    let (width, height) = (image.natural_width(), image.natural_height());
    if width == 0 || height == 0 || width > MAX_PICTURE_SIZE || height > MAX_PICTURE_SIZE {
        return None;
    }
    let (canvas, context) = canvas_2d().ok()?;
    canvas.set_width(width);
    canvas.set_height(height);
    context
        .draw_image_with_html_image_element(image, 0.0, 0.0)
        .ok()?;
    Some(canvas)
}

fn warn(message: &str) {
    web_sys::console::warn_1(&message.into());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failing_picture_is_retried_less_and_less_often() {
        let mut wait = None;
        let waits: Vec<f64> = (0..9)
            .map(|_| {
                let next = retry_wait(wait);
                wait = Some(next);
                next / 1000.0
            })
            .collect();
        assert_eq!(
            waits,
            [5.0, 10.0, 20.0, 40.0, 80.0, 160.0, 300.0, 300.0, 300.0]
        );
    }
}
