//! The ViewWire web viewer.
//!
//! Connects to the app over a WebSocket at `/ws` on the page's own host,
//! applies the transactions it receives to a [`Scene`], and draws the scene
//! into the canvas with ID `viewwire` on every animation frame in which
//! something changed.

mod renderer;

use std::cell::RefCell;
use std::rc::Rc;

use prost::Message;
use viewwire_protocol::v1::{AppToViewer, app_to_viewer::Body};
use viewwire_viewer::{DrawRect, Scene};
use wasm_bindgen::prelude::*;
use web_sys::{BinaryType, CloseEvent, HtmlCanvasElement, MessageEvent, WebSocket, Window};

use renderer::Renderer;

const CANVAS_ID: &str = "viewwire";
const STATUS_ID: &str = "viewwire-status";
const RECONNECT_DELAY_MS: i32 = 1000;

#[wasm_bindgen(start)]
pub fn start() -> Result<(), JsValue> {
    console_error_panic_hook::set_once();

    let window = web_sys::window().ok_or("no window")?;
    let canvas: HtmlCanvasElement = window
        .document()
        .ok_or("no document")?
        .get_element_by_id(CANVAS_ID)
        .ok_or("no canvas element with ID viewwire")?
        .dyn_into()?;

    let viewer = Rc::new(RefCell::new(Viewer {
        renderer: Renderer::new(canvas)?,
        scene: Scene::new(),
        draw_list: Vec::new(),
        dirty: true,
        animating: false,
        connection: None,
    }));

    let url = websocket_url(&window)?;
    connect(&viewer, url)?;
    run_frame_loop(viewer)
}

struct Viewer {
    renderer: Renderer,
    scene: Scene,
    draw_list: Vec<DrawRect>,
    /// The scene changed since it was last drawn.
    dirty: bool,
    /// An animation was running at the last draw, so the next frame must be
    /// drawn too.
    animating: bool,
    connection: Option<Connection>,
}

impl Viewer {
    fn handle_message(&mut self, bytes: &[u8]) {
        let message = match AppToViewer::decode(bytes) {
            Ok(message) => message,
            Err(error) => {
                warn(&format!("cannot decode message: {error}"));
                return;
            }
        };
        match message.body {
            Some(Body::Transaction(transaction)) => match self.scene.apply(&transaction, now()) {
                Ok(()) => self.dirty = true,
                Err(error) => warn(&format!("rejected transaction: {error}")),
            },
            // A message from a newer protocol version.
            None => {}
        }
    }

    fn frame(&mut self) {
        let window = web_sys::window().expect("no window");
        let resized = self.renderer.resize(window.device_pixel_ratio());
        if !(self.dirty || self.animating || resized) {
            return;
        }
        self.draw_list.clear();
        self.animating = self.scene.draw(now(), &mut self.draw_list);
        self.renderer.render(&self.draw_list);
        self.dirty = false;
    }
}

/// A WebSocket and the event handlers attached to it. Dropping it detaches
/// the handlers, so it must not be dropped from inside one of them.
struct Connection {
    socket: WebSocket,
    _on_open: Closure<dyn FnMut()>,
    _on_message: Closure<dyn FnMut(MessageEvent)>,
    _on_close: Closure<dyn FnMut(CloseEvent)>,
}

impl Drop for Connection {
    fn drop(&mut self) {
        self.socket.set_onopen(None);
        self.socket.set_onmessage(None);
        self.socket.set_onclose(None);
        let _ = self.socket.close();
    }
}

fn connect(viewer: &Rc<RefCell<Viewer>>, url: String) -> Result<(), JsValue> {
    set_status(&format!("Connecting to {url}"));
    let socket = WebSocket::new(&url)?;
    socket.set_binary_type(BinaryType::Arraybuffer);

    let on_open = {
        let viewer = viewer.clone();
        Closure::<dyn FnMut()>::new(move || {
            // Each connection is a new session that builds its scene from
            // scratch.
            let mut viewer = viewer.borrow_mut();
            viewer.scene = Scene::new();
            viewer.dirty = true;
            set_status("");
        })
    };

    let on_message = {
        let viewer = viewer.clone();
        Closure::<dyn FnMut(MessageEvent)>::new(move |event: MessageEvent| match event
            .data()
            .dyn_into::<js_sys::ArrayBuffer>(
        ) {
            Ok(buffer) => {
                let bytes = js_sys::Uint8Array::new(&buffer).to_vec();
                viewer.borrow_mut().handle_message(&bytes);
            }
            Err(_) => warn("ignoring a non-binary message"),
        })
    };

    let on_close = {
        let viewer = viewer.clone();
        let url = url.clone();
        Closure::<dyn FnMut(CloseEvent)>::new(move |_: CloseEvent| {
            set_status("Disconnected; reconnecting");
            schedule_reconnect(viewer.clone(), url.clone());
        })
    };

    socket.set_onopen(Some(on_open.as_ref().unchecked_ref()));
    socket.set_onmessage(Some(on_message.as_ref().unchecked_ref()));
    socket.set_onclose(Some(on_close.as_ref().unchecked_ref()));

    // Replacing the previous connection drops its handlers. This runs from
    // a timer or from start(), never from one of those handlers.
    viewer.borrow_mut().connection = Some(Connection {
        socket,
        _on_open: on_open,
        _on_message: on_message,
        _on_close: on_close,
    });
    Ok(())
}

fn schedule_reconnect(viewer: Rc<RefCell<Viewer>>, url: String) {
    let callback = Closure::once_into_js(move || {
        if let Err(error) = connect(&viewer, url) {
            warn(&format!("cannot reconnect: {error:?}"));
        }
    });
    let window = web_sys::window().expect("no window");
    if let Err(error) = window.set_timeout_with_callback_and_timeout_and_arguments_0(
        callback.unchecked_ref(),
        RECONNECT_DELAY_MS,
    ) {
        warn(&format!("cannot schedule reconnect: {error:?}"));
    }
}

type FrameCallback = Rc<RefCell<Option<Closure<dyn FnMut()>>>>;

fn run_frame_loop(viewer: Rc<RefCell<Viewer>>) -> Result<(), JsValue> {
    // The callback must re-register itself, so it holds a reference to the
    // cell that holds it.
    let callback: FrameCallback = Rc::new(RefCell::new(None));
    let next = callback.clone();
    *callback.borrow_mut() = Some(Closure::new(move || {
        viewer.borrow_mut().frame();
        if let Some(callback) = next.borrow().as_ref() {
            request_animation_frame(callback);
        }
    }));
    request_animation_frame(callback.borrow().as_ref().expect("just set"));
    Ok(())
}

fn request_animation_frame(callback: &Closure<dyn FnMut()>) {
    let window = web_sys::window().expect("no window");
    if let Err(error) = window.request_animation_frame(callback.as_ref().unchecked_ref()) {
        warn(&format!("requestAnimationFrame failed: {error:?}"));
    }
}

/// The WebSocket URL on the page's own host, using `wss:` when the page was
/// loaded over HTTPS.
fn websocket_url(window: &Window) -> Result<String, JsValue> {
    let location = window.location();
    let scheme = if location.protocol()? == "https:" {
        "wss"
    } else {
        "ws"
    };
    Ok(format!("{scheme}://{}/ws", location.host()?))
}

/// Milliseconds on the viewer's clock.
fn now() -> f64 {
    web_sys::window()
        .and_then(|window| window.performance())
        .map(|performance| performance.now())
        .unwrap_or(0.0)
}

fn set_status(text: &str) {
    let element = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id(STATUS_ID));
    if let Some(element) = element {
        element.set_text_content(Some(text));
    }
}

fn warn(message: &str) {
    web_sys::console::warn_1(&JsValue::from_str(message));
}
