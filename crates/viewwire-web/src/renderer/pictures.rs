//! Pictures: the images of layers' `background_image`, downloaded with HTTP
//! GET from the page's own origin, as the viewer core guarantees that each
//! is named by a path.
//!
//! The browser downloads and decodes a picture as an `<img>`. Once it has
//! loaded, it is drawn into a 2D canvas, which a renderer uploads as it does
//! rasterized text, with mipmaps, so that a large picture stays smooth when
//! drawn small. Pictures that fail to load are remembered and not tried
//! again. A picture not drawn for [`UNUSED_MS`] is freed, and downloaded
//! again, usually from the browser's cache, if it is drawn later.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use wasm_bindgen::prelude::*;
use web_sys::{HtmlCanvasElement, HtmlImageElement};

use super::frame::{PictureSource, TextSize};
use super::text::canvas_2d;

/// The largest picture, in pixels on each side; larger ones are not drawn.
/// It is the largest texture WebGPU guarantees, and enough to cover a 6K or
/// 8K display at its native resolution. On a device that cannot make a
/// texture this large, the renderer refuses to upload the picture, which is
/// then not drawn.
pub const MAX_PICTURE_SIZE: u32 = 8192;
/// How long a picture stays uploaded without being drawn.
const UNUSED_MS: f64 = 30_000.0;

enum Picture<T> {
    Loading,
    Ready {
        texture: T,
        size: (u32, u32),
        /// When the picture was last drawn, in milliseconds.
        last_used: f64,
    },
    Failed,
}

/// Pictures that finished loading, as canvases, or `None` for those that
/// could not be loaded, waiting to be uploaded.
type Arrivals = Rc<RefCell<Vec<(Rc<str>, Option<HtmlCanvasElement>)>>>;

/// Pictures with textures of type `T`, by path.
pub struct PictureCache<T> {
    pictures: HashMap<Rc<str>, Picture<T>>,
    arrivals: Arrivals,
    /// The time of the frame being built, in milliseconds.
    now: f64,
}

impl<T> PictureCache<T> {
    pub fn new() -> Self {
        PictureCache {
            pictures: HashMap::new(),
            arrivals: Rc::default(),
            now: 0.0,
        }
    }

    /// Whether pictures have finished loading since the last frame, so that
    /// the next one should be drawn.
    pub fn has_arrivals(&self) -> bool {
        !self.arrivals.borrow().is_empty()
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
                (Some(texture), Some(size)) => Picture::Ready {
                    texture,
                    size,
                    last_used: now,
                },
                _ => {
                    warn(&format!("cannot load the picture {url}"));
                    Picture::Failed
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
        let unused: Vec<Rc<str>> = self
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
    fn picture(&mut self, url: &Rc<str>) -> Option<(u32, u32)> {
        match self.pictures.get_mut(url) {
            Some(Picture::Ready {
                size, last_used, ..
            }) => {
                *last_used = self.now;
                Some(*size)
            }
            Some(Picture::Loading | Picture::Failed) => None,
            None => {
                let picture = match download(url.clone(), self.arrivals.clone()) {
                    Ok(()) => Picture::Loading,
                    Err(error) => {
                        warn(&format!("cannot download the picture {url}: {error:?}"));
                        Picture::Failed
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
fn download(url: Rc<str>, arrivals: Arrivals) -> Result<(), JsValue> {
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
