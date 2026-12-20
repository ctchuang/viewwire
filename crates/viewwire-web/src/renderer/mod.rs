//! Draws a list of draw commands into the canvas, with WebGPU where the
//! browser supports it and WebGL 2 elsewhere.
//!
//! Both renderers draw the same vertices, built by [`frame`], with ports of
//! the same shader, and take text from [`text`] and downloaded pictures from
//! [`pictures`]. The page can choose one
//! with `renderer=webgpu` or `renderer=webgl` in its query string; without
//! it, WebGPU is tried first, and the reason it is not used is kept for the
//! page's debug overlay.

mod frame;
mod pictures;
mod text;
mod webgl;
mod webgpu;

use viewwire_viewer::DrawCommand;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::HtmlCanvasElement;

use frame::Frame;
use text::Rasterizer;
use webgl::WebGl;
use webgpu::WebGpu;

/// What a renderer draws into, for one frame.
pub struct Target<'a> {
    /// Size of the drawing area in logical (CSS) pixels.
    pub logical_size: (f32, f32),
    /// Device pixels per logical pixel.
    pub scale: f32,
    /// The time of the frame, in milliseconds.
    pub now: f64,
    pub rasterizer: &'a Rasterizer,
}

enum Backend {
    WebGl(Box<WebGl>),
    WebGpu(Box<WebGpu>),
}

pub struct Renderer {
    canvas: HtmlCanvasElement,
    backend: Backend,
    /// Why WebGPU does not draw, when it does not.
    fallback_reason: Option<String>,
    rasterizer: Rasterizer,
    frame: Frame,
    logical_size: (f32, f32),
    device_pixel_ratio: f32,
}

impl Renderer {
    /// Sets up a renderer on `canvas`, as `choice` (`webgpu` or `webgl`)
    /// asks, or else the best one available.
    pub async fn new(canvas: HtmlCanvasElement, choice: Option<&str>) -> Result<Self, JsValue> {
        let (backend, fallback_reason) = match choice {
            Some("webgl") => (
                Backend::WebGl(Box::new(WebGl::new(&canvas)?)),
                Some("renderer=webgl in the query string".to_owned()),
            ),
            Some("webgpu") => (Backend::WebGpu(Box::new(WebGpu::new(&canvas).await?)), None),
            _ => match WebGpu::new(&canvas).await {
                Ok(webgpu) => (Backend::WebGpu(Box::new(webgpu)), None),
                Err(error) => {
                    let reason = webgpu_unavailable_reason(&error);
                    let message = format!("WebGPU not used: {reason}");
                    web_sys::console::warn_1(&message.into());
                    (Backend::WebGl(Box::new(WebGl::new(&canvas)?)), Some(reason))
                }
            },
        };
        Ok(Renderer {
            canvas,
            backend,
            fallback_reason,
            rasterizer: Rasterizer::new()?,
            frame: Frame::default(),
            logical_size: (0.0, 0.0),
            device_pixel_ratio: 1.0,
        })
    }

    /// The name of the API that draws.
    pub fn api(&self) -> &'static str {
        match self.backend {
            Backend::WebGl(_) => "WebGL 2",
            Backend::WebGpu(_) => "WebGPU",
        }
    }

    /// Whether colors brighter than SDR white are shown, and if not, why.
    pub fn hdr(&self) -> Result<(), &'static str> {
        match &self.backend {
            Backend::WebGl(_) => Err("WebGL cannot show HDR"),
            Backend::WebGpu(webgpu) => webgpu.hdr(),
        }
    }

    /// Why WebGPU does not draw, if it does not.
    pub fn fallback_reason(&self) -> Option<&str> {
        self.fallback_reason.as_deref()
    }

    /// Matches the canvas's backing store to its displayed size and the
    /// device pixel ratio. Returns whether the size changed.
    pub fn resize(&mut self, device_pixel_ratio: f64) -> bool {
        let css_width = self.canvas.client_width().max(0) as f64;
        let css_height = self.canvas.client_height().max(0) as f64;
        let logical = (css_width as f32, css_height as f32);
        let width = (css_width * device_pixel_ratio).round() as u32;
        let height = (css_height * device_pixel_ratio).round() as u32;

        if logical == self.logical_size
            && width == self.canvas.width()
            && height == self.canvas.height()
        {
            return false;
        }
        self.logical_size = logical;
        self.device_pixel_ratio = device_pixel_ratio as f32;
        self.canvas.set_width(width);
        self.canvas.set_height(height);
        if let Backend::WebGl(webgl) = &mut self.backend {
            webgl.resized(width, height);
        }
        true
    }

    /// Size of the drawing area in logical pixels, as of the last resize.
    pub fn logical_size(&self) -> (f32, f32) {
        self.logical_size
    }

    /// Whether the frame at `now` should be drawn for the pictures' sake,
    /// even if nothing else changed: some have loaded since the last frame,
    /// or one that failed is due to be downloaded again.
    pub fn pictures_need_frame(&self, now: f64) -> bool {
        match &self.backend {
            Backend::WebGl(webgl) => webgl.pictures_need_frame(now),
            Backend::WebGpu(webgpu) => webgpu.pictures_need_frame(now),
        }
    }

    /// Draws `commands` at time `now`, in milliseconds.
    pub fn render(&mut self, commands: &[DrawCommand], now: f64) {
        let target = Target {
            logical_size: self.logical_size,
            scale: self.device_pixel_ratio,
            now,
            rasterizer: &self.rasterizer,
        };
        match &mut self.backend {
            Backend::WebGl(webgl) => webgl.render(commands, &target, &mut self.frame),
            Backend::WebGpu(webgpu) => webgpu.render(commands, &target, &mut self.frame),
        }
    }
}

/// Why WebGPU could not be set up, given the error it failed with.
fn webgpu_unavailable_reason(error: &JsValue) -> String {
    let window = web_sys::window();
    // Browsers offer WebGPU only to secure contexts: HTTPS pages and
    // localhost.
    if window
        .as_ref()
        .is_some_and(|window| !window.is_secure_context())
    {
        return "insecure context: WebGPU needs HTTPS or localhost".to_owned();
    }
    if webgpu::gpu().is_none() {
        return "this browser does not offer WebGPU".to_owned();
    }
    describe(error)
}

/// A JavaScript error or value as text.
pub fn describe(value: &JsValue) -> String {
    if let Some(text) = value.as_string() {
        return text;
    }
    match value.dyn_ref::<js_sys::Error>() {
        Some(error) => String::from(error.message()),
        None => format!("{value:?}"),
    }
}
