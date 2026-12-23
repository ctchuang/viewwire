//! Text, rasterized by the browser into an offscreen 2D canvas as a white
//! coverage mask, then uploaded by a renderer as a mipmapped texture and
//! drawn tinted with the text color, so that animating the color never
//! rasterizes again. Textures are cached by content, font, and pixel
//! density, and freed when a frame no longer uses them.

use std::collections::HashMap;

use wasm_bindgen::{JsCast, JsValue};
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

use super::frame::{TextSize, TextSource};

/// Upper bound on the size of a text texture in device pixels; text beyond
/// it is cut off.
const MAX_TEXT_TEXTURE: u32 = 4096;

/// An offscreen 2D canvas that text is drawn into.
pub struct Rasterizer {
    pub canvas: HtmlCanvasElement,
    context: CanvasRenderingContext2d,
}

impl Rasterizer {
    pub fn new() -> Result<Self, JsValue> {
        let (canvas, context) = canvas_2d()?;
        Ok(Rasterizer { canvas, context })
    }

    /// Whether the canvas's context was lost, as happens when the GPU
    /// process restarts: it then draws nothing until the browser restores
    /// it.
    pub fn is_lost(&self) -> bool {
        is_context_lost(&self.context)
    }

    /// Draws `content` in white into the canvas, resized to fit it, or
    /// returns `None` if it has no visible size.
    pub fn rasterize(&self, content: &str, css_font: &str) -> Option<TextSize> {
        let context = &self.context;
        context.set_font(css_font);
        let metrics = context.measure_text(content).ok()?;
        let advance = metrics.width() as f32;
        let mut ascent = metrics.font_bounding_box_ascent() as f32;
        let mut descent = metrics.font_bounding_box_descent() as f32;
        // Older browsers lack font bounding boxes; NaN or 0 falls back to the
        // bounds of the glyphs themselves.
        if (ascent + descent).is_nan() || ascent + descent <= 0.0 {
            ascent = metrics.actual_bounding_box_ascent() as f32;
            descent = metrics.actual_bounding_box_descent() as f32;
        }
        // Room for glyphs that reach past their advance, such as italics.
        let overhang_left = (metrics.actual_bounding_box_left() as f32).max(0.0);
        let overhang_right = (metrics.actual_bounding_box_right() as f32 - advance).max(0.0);
        let padding = overhang_left.ceil() + 1.0;
        let width = ((padding + advance + overhang_right).ceil() + 1.0) as u32;
        let height = (ascent + descent).ceil() as u32;
        if advance <= 0.0 || height == 0 {
            return None;
        }
        let width = width.min(MAX_TEXT_TEXTURE);
        let height = height.min(MAX_TEXT_TEXTURE);

        // Resizing a canvas clears it and resets its state, including the
        // font, so the font is set again afterwards.
        self.canvas.set_width(width);
        self.canvas.set_height(height);
        context.set_font(css_font);
        context.set_fill_style_str("#fff");
        context.set_text_baseline("alphabetic");
        context.set_text_align("left");
        context
            .fill_text(content, f64::from(padding), f64::from(ascent))
            .ok()?;
        Some(TextSize {
            width,
            height,
            advance,
            padding,
        })
    }
}

/// A new offscreen canvas and its 2D context.
/// Whether a 2D context was lost. Browsers without `isContextLost` never
/// lose one.
pub fn is_context_lost(context: &CanvasRenderingContext2d) -> bool {
    js_sys::Reflect::get(context, &"isContextLost".into())
        .ok()
        .and_then(|method| method.dyn_into::<js_sys::Function>().ok())
        .and_then(|method| method.call0(context).ok())
        .is_some_and(|lost| lost.is_truthy())
}

pub fn canvas_2d() -> Result<(HtmlCanvasElement, CanvasRenderingContext2d), JsValue> {
    let document = web_sys::window()
        .and_then(|window| window.document())
        .ok_or("no document")?;
    let canvas: HtmlCanvasElement = document.create_element("canvas")?.dyn_into()?;
    let context: CanvasRenderingContext2d = canvas
        .get_context("2d")?
        .ok_or("2D canvas is not available")?
        .dyn_into()?;
    Ok((canvas, context))
}

struct Entry<T> {
    texture: T,
    size: TextSize,
    /// The frame in which the texture was last used.
    last_used: u64,
}

/// Text textures of type `T`, by key.
pub struct TextCache<T> {
    entries: HashMap<String, Entry<T>>,
    frame: u64,
}

impl<T> TextCache<T> {
    pub fn new() -> Self {
        TextCache {
            entries: HashMap::new(),
            frame: 0,
        }
    }

    /// Starts a frame: textures not used from now until
    /// [`free_unused`](Self::free_unused) are freed then.
    pub fn begin_frame(&mut self) {
        self.frame += 1;
    }

    pub fn texture(&self, key: &str) -> Option<&T> {
        self.entries.get(key).map(|entry| &entry.texture)
    }

    /// Frees, with `free`, the textures that this frame did not use.
    pub fn free_unused(&mut self, mut free: impl FnMut(T)) {
        let frame = self.frame;
        let unused: Vec<String> = self
            .entries
            .iter()
            .filter(|(_, entry)| entry.last_used != frame)
            .map(|(key, _)| key.clone())
            .collect();
        for key in unused {
            if let Some(entry) = self.entries.remove(&key) {
                free(entry.texture);
            }
        }
    }

    /// A [`TextSource`] that takes textures from this cache, and rasterizes
    /// and uploads, with `upload`, those it lacks.
    pub fn source<'a, U>(&'a mut self, rasterizer: &'a Rasterizer, upload: U) -> Source<'a, T, U>
    where
        U: FnMut(&HtmlCanvasElement, TextSize) -> Option<T>,
    {
        Source {
            cache: self,
            rasterizer,
            upload,
        }
    }
}

pub struct Source<'a, T, U> {
    cache: &'a mut TextCache<T>,
    rasterizer: &'a Rasterizer,
    upload: U,
}

impl<T, U> TextSource for Source<'_, T, U>
where
    U: FnMut(&HtmlCanvasElement, TextSize) -> Option<T>,
{
    fn text(&mut self, key: &str, content: &str, css_font: &str) -> Option<TextSize> {
        let frame = self.cache.frame;
        if let Some(entry) = self.cache.entries.get_mut(key) {
            entry.last_used = frame;
            return Some(entry.size);
        }
        let size = self.rasterizer.rasterize(content, css_font)?;
        let texture = (self.upload)(&self.rasterizer.canvas, size)?;
        self.cache.entries.insert(
            key.to_owned(),
            Entry {
                texture,
                size,
                last_used: frame,
            },
        );
        Some(size)
    }
}
