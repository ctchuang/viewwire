//! Draws a list of draw commands into the canvas, with WebGPU where the
//! browser supports it and WebGL 2 elsewhere.
//!
//! Both renderers draw the same vertices, built by [`frame`], with ports of
//! the same shader, and take text from [`text`] and downloaded pictures from
//! [`pictures`]. The page can choose one
//! with `renderer=webgpu` or `renderer=webgl` in its query string; without
//! it, WebGPU is tried first, and the reason it is not used is kept for the
//! page's debug overlay.
//!
//! When a renderer loses the GPU, for example because the GPU process
//! restarted, it draws nothing, and is set up again on the same canvas with
//! the same API: see [`Renderer::start_recovery`].

mod frame;
mod pictures;
mod recovery;
mod text;
mod webgl;
mod webgpu;

use std::cell::Cell;
use std::rc::Rc;

use viewwire_display::DrawCommand;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Event, HtmlCanvasElement};

use crate::scale::{CanvasSize, SCALE};

use frame::Frame;
use recovery::Recovery;
use text::Rasterizer;
use webgl::WebGl;
use webgpu::WebGpu;

/// What a renderer draws into, for one frame.
pub struct Target<'a> {
    /// Size of the drawing area in logical pixels.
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
    size: CanvasSize,
    recovery: Recovery,
    /// Set when the browser gives a lost WebGL context back, so that the
    /// renderer can be set up again on it.
    webgl_restored: Rc<Cell<bool>>,
    _context_listeners: [EventListener; 2],
}

type EventListener = Closure<dyn FnMut(Event)>;

/// Setting a lost renderer up again, which runs outside the renderer since
/// it waits for the GPU; [`Renderer::finish_recovery`] takes its result.
pub struct Recovering {
    canvas: HtmlCanvasElement,
    webgpu: bool,
    /// Whether this is the first attempt since the GPU was lost.
    pub first: bool,
}

/// A renderer set up again, for [`Renderer::finish_recovery`].
pub struct Recovered(Result<Backend, JsValue>);

impl Recovering {
    pub async fn run(self) -> Recovered {
        Recovered(if self.webgpu {
            WebGpu::new(&self.canvas)
                .await
                .map(|webgpu| Backend::WebGpu(Box::new(webgpu)))
        } else {
            WebGl::new(&self.canvas).map(|webgl| Backend::WebGl(Box::new(webgl)))
        })
    }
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
        let webgl_restored = Rc::new(Cell::new(false));
        let _context_listeners = listen_for_webgl_context(&canvas, &webgl_restored)?;
        Ok(Renderer {
            canvas,
            backend,
            fallback_reason,
            rasterizer: Rasterizer::new()?,
            frame: Frame::default(),
            size: CanvasSize::default(),
            recovery: Recovery::default(),
            webgl_restored,
            _context_listeners,
        })
    }

    /// Whether the renderer lost the GPU, and draws nothing until it is set
    /// up again.
    pub fn is_lost(&self) -> bool {
        let backend = match &self.backend {
            // A restored context has none of the renderer's resources.
            Backend::WebGl(webgl) => webgl.is_lost() || self.webgl_restored.get(),
            Backend::WebGpu(webgpu) => webgpu.is_lost(),
        };
        // Text drawn by a lost 2D canvas is blank, and would stay blank in
        // the text cache.
        backend || self.rasterizer.is_lost()
    }

    /// If the renderer lost the GPU, and it is time at `now` to try setting
    /// it up again, starts that, to be run and passed to
    /// [`Renderer::finish_recovery`]. A WebGPU device can be asked for again
    /// at once; a WebGL context only once the browser gives it back.
    ///
    /// The 2D canvas that text is drawn in is lost with the GPU too, and
    /// the browser may take long to give it back, so a lost one is replaced
    /// by a new canvas, and the renderer set up again with an empty text
    /// cache.
    pub fn start_recovery(&mut self, now: f64) -> Option<Recovering> {
        let text_lost = self.rasterizer.is_lost();
        let ready = match &self.backend {
            Backend::WebGl(webgl) => self.webgl_restored.get() || (text_lost && !webgl.is_lost()),
            Backend::WebGpu(webgpu) => webgpu.is_lost() || text_lost,
        };
        if !ready || !self.recovery.start(now) {
            return None;
        }
        if text_lost {
            match Rasterizer::new() {
                Ok(rasterizer) => self.rasterizer = rasterizer,
                Err(error) => {
                    self.recovery.failed(now);
                    web_sys::console::warn_1(&error);
                    return None;
                }
            }
        }
        Some(Recovering {
            canvas: self.canvas.clone(),
            webgpu: matches!(self.backend, Backend::WebGpu(_)),
            first: self.recovery.is_first(),
        })
    }

    /// Draws with the renderer that was set up again, or, if that failed,
    /// tries again later. Returns the error it failed with.
    pub fn finish_recovery(&mut self, recovered: Recovered, now: f64) -> Result<(), JsValue> {
        match recovered.0 {
            Ok(backend) => {
                self.backend = backend;
                self.webgl_restored.set(false);
                self.recovery.succeeded();
                Ok(())
            }
            Err(error) => {
                self.recovery.failed(now);
                Err(error)
            }
        }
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
    /// device pixel ratio, at [`SCALE`] device pixels per logical pixel.
    /// Returns whether the size in logical pixels changed.
    pub fn resize(&mut self, device_pixel_ratio: f64) -> bool {
        let size = CanvasSize::new(
            self.canvas.client_width().max(0) as f64,
            self.canvas.client_height().max(0) as f64,
            device_pixel_ratio,
        );
        // A zoom that keeps the device size still changes how pointer
        // positions map.
        let changed = size.logical != self.size.logical;
        self.size = size;
        let (width, height) = size.device;
        if width != self.canvas.width() || height != self.canvas.height() {
            self.canvas.set_width(width);
            self.canvas.set_height(height);
            if let Backend::WebGl(webgl) = &mut self.backend {
                webgl.resized(width, height);
            }
        }
        changed
    }

    /// Size of the drawing area in logical pixels, as of the last resize.
    pub fn logical_size(&self) -> (f32, f32) {
        self.size.logical
    }

    /// A position in CSS pixels relative to the canvas, as pointer events
    /// give it, in logical pixels.
    pub fn to_logical(&self, x: f64, y: f64) -> (f32, f32) {
        self.size.to_logical(x, y)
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
            logical_size: self.size.logical,
            scale: SCALE as f32,
            now,
            rasterizer: &self.rasterizer,
        };
        match &mut self.backend {
            Backend::WebGl(webgl) => webgl.render(commands, &target, &mut self.frame),
            Backend::WebGpu(webgpu) => webgpu.render(commands, &target, &mut self.frame),
        }
    }
}

/// Listens for the browser taking the canvas's WebGL context away, and
/// asks for it back, which is only given to pages that ask; `restored` is
/// set when it is. The listeners stay attached while they are kept.
fn listen_for_webgl_context(
    canvas: &HtmlCanvasElement,
    restored: &Rc<Cell<bool>>,
) -> Result<[EventListener; 2], JsValue> {
    let on_lost = EventListener::new(|event: Event| {
        web_sys::console::warn_1(&"the WebGL context was lost".into());
        event.prevent_default();
    });
    let restored = restored.clone();
    let on_restored = EventListener::new(move |_: Event| restored.set(true));
    canvas
        .add_event_listener_with_callback("webglcontextlost", on_lost.as_ref().unchecked_ref())?;
    canvas.add_event_listener_with_callback(
        "webglcontextrestored",
        on_restored.as_ref().unchecked_ref(),
    )?;
    Ok([on_lost, on_restored])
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
