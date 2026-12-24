//! The ViewWire web display.
//!
//! Connects to the app over a WebSocket at `/ws` on the page's own host,
//! applies the transactions it receives to a [`Scene`], and draws the scene
//! into the canvas with ID `viewwire`, with WebGPU or WebGL 2, on every
//! animation frame in which something changed, always at two device pixels
//! per logical pixel (see [`scale`]), and keeps the browser from zooming the
//! page (see [`zoom`]). Reports the canvas size and
//! pointer presses and movement back to the app, movement at most once per
//! pointer for each frame. The page's query string is passed on to
//! the WebSocket URL, so that the server can use it, for example to choose
//! an app.

mod build;
mod debug;
mod moves;
mod presses;
mod renderer;
mod scale;
mod zoom;

use std::cell::RefCell;
use std::rc::Rc;

use prost::Message;
use viewwire_display::{DrawCommand, GesturePhase, PointerPhase, Scene};
use viewwire_protocol::v1::{
    AppToDisplay, DisplayToApp, GestureEvent as GestureMessage, PointerEvent as PointerMessage,
    Viewport, app_to_display, display_to_app, gesture_event, pointer_event::Phase,
};
use wasm_bindgen::prelude::*;
use web_sys::{
    AddEventListenerOptions, BinaryType, CloseEvent, HtmlCanvasElement, MessageEvent, PointerEvent,
    WebSocket, WheelEvent, Window,
};

use debug::{DebugInfo, FrameCounter, Traffic};
use moves::PendingMoves;
use presses::{Press, Presses, primary_down};
use renderer::Renderer;

/// CSS pixels that a wheel which counts in lines scrolls per line.
const WHEEL_LINE: f64 = 40.0;
/// CSS pixels that a wheel which counts in pages scrolls per page.
const WHEEL_PAGE: f64 = 800.0;

const CANVAS_ID: &str = "viewwire";
const STATUS_ID: &str = "viewwire-status";
/// The message shown over the scene while the connection is lost.
const OFFLINE_ID: &str = "viewwire-offline";
const OFFLINE_MESSAGE: &str = "Connection lost. Trying to reconnect\u{2026}";
const DEBUG_ID: &str = "viewwire-debug";
const RECONNECT_DELAY_MS: i32 = 1000;
/// While more than this many bytes wait to be sent, pointer movement is held
/// back, so that a slow connection does not queue stale positions.
const MOVE_BACKLOG_BYTES: u32 = 4096;

#[wasm_bindgen(start)]
pub fn start() {
    console_error_panic_hook::set_once();
    // Setting up WebGPU waits for the browser, so the display starts
    // asynchronously.
    js_sys::futures::spawn_local(async {
        if let Err(error) = run().await {
            set_status(&format!(
                "Cannot start the display: {}",
                renderer::describe(&error)
            ));
            web_sys::console::error_1(&error);
        }
    });
}

async fn run() -> Result<(), JsValue> {
    let window = web_sys::window().ok_or("no window")?;
    let canvas: HtmlCanvasElement = window
        .document()
        .ok_or("no document")?
        .get_element_by_id(CANVAS_ID)
        .ok_or("no canvas element with ID viewwire")?
        .dyn_into()?;

    let choice = renderer_choice(&window);
    let renderer = Renderer::new(canvas.clone(), choice.as_deref()).await?;
    web_sys::console::info_1(&format!("ViewWire: display build {}", build::name()).into());
    web_sys::console::info_1(&format!("ViewWire: drawing with {}", renderer.api()).into());

    let display = Rc::new(RefCell::new(WebDisplay {
        renderer,
        scene: Scene::new(),
        draw_list: Vec::new(),
        dirty: true,
        animating: false,
        connection: None,
        frame_counter: FrameCounter::default(),
        traffic: Traffic::default(),
        moves: PendingMoves::default(),
        presses: Presses::default(),
    }));

    listen_for_pointers(&canvas, &display)?;
    zoom::block(&window)?;
    let url = websocket_url(&window)?;
    connect(&display, url)?;
    run_frame_loop(display)
}

struct WebDisplay {
    renderer: Renderer,
    scene: Scene,
    draw_list: Vec<DrawCommand>,
    /// The scene changed since it was last drawn.
    dirty: bool,
    /// An animation was running at the last draw, so the next frame must be
    /// drawn too.
    animating: bool,
    connection: Option<Connection>,
    frame_counter: FrameCounter,
    traffic: Traffic,
    /// Pointer movement not reported yet.
    moves: PendingMoves,
    /// Pointers whose primary button is down.
    presses: Presses,
}

impl WebDisplay {
    fn handle_message(&mut self, bytes: &[u8]) {
        self.traffic.received(bytes.len());
        let message = match AppToDisplay::decode(bytes) {
            Ok(message) => message,
            Err(error) => {
                warn(&format!("cannot decode message: {error}"));
                return;
            }
        };
        match message.body {
            Some(app_to_display::Body::Transaction(transaction)) => {
                match self.scene.apply(&transaction, now()) {
                    Ok(()) => self.dirty = true,
                    Err(error) => warn(&format!("rejected transaction: {error}")),
                }
            }
            // A message from a newer protocol version.
            None => {}
        }
    }

    /// Sends a message to the app if the connection is open; otherwise the
    /// message is dropped.
    fn send(&self, body: display_to_app::Body) {
        let Some(connection) = &self.connection else {
            return;
        };
        if connection.socket.ready_state() != WebSocket::OPEN {
            return;
        }
        let bytes = DisplayToApp { body: Some(body) }.encode_to_vec();
        match connection.socket.send_with_u8_array(&bytes) {
            Ok(()) => self.traffic.sent(bytes.len()),
            Err(error) => warn(&format!("cannot send message: {error:?}")),
        }
    }

    fn send_viewport(&self) {
        let (width, height) = self.renderer.logical_size();
        self.send(display_to_app::Body::Viewport(Viewport { width, height }));
    }

    /// Reports a press or a pointer leaving, after any movement of the same
    /// pointer that has not been reported yet.
    fn pointer(&mut self, phase: Phase, event: &PointerEvent) {
        let pointer_id = event.pointer_id() as u32;
        let (x, y) = self.position(event);
        let pending = self.moves.take(pointer_id);
        if phase == Phase::Leave {
            // The leave carries the last position, and nothing is under it.
            self.send_pointer(phase, pointer_id, x, y, 0);
            return;
        }
        if let Some((x, y)) = pending {
            self.send_pointer_at(Phase::Move, pointer_id, x, y);
        }
        self.send_pointer_at(phase, pointer_id, x, y);
    }

    /// Reports a press or release of the primary button if `event` shows
    /// one, and otherwise holds a movement for the next frame. Returns
    /// whether the button went down.
    fn pointer_buttons(&mut self, event: &PointerEvent) -> bool {
        let pointer_id = event.pointer_id() as u32;
        match self
            .presses
            .update(pointer_id, primary_down(event.buttons()))
        {
            Some(Press::Down) => {
                self.pointer(Phase::Down, event);
                true
            }
            Some(Press::Up) => {
                self.pointer(Phase::Up, event);
                false
            }
            None => {
                if event.type_() == "pointermove" {
                    self.pointer_moved(event);
                }
                false
            }
        }
    }

    /// Moves the gesture values that take the wheel under the pointer by
    /// `event`'s scrolling. Returns whether one moved.
    fn wheel(&mut self, event: &WheelEvent) -> bool {
        let unit = match event.delta_mode() {
            WheelEvent::DOM_DELTA_LINE => WHEEL_LINE,
            WheelEvent::DOM_DELTA_PAGE => WHEEL_PAGE,
            _ => 1.0,
        };
        let (x, y) = self.renderer.to_logical(event.offset_x(), event.offset_y());
        let delta = self
            .renderer
            .to_logical(event.delta_x() * unit, event.delta_y() * unit);
        let now = now();
        let layer = self.scene.hit_test(x, y, now);
        if !self.scene.wheel(layer, delta, now) {
            return false;
        }
        self.dirty = true;
        self.send_gestures();
        true
    }

    fn pointer_cancelled(&mut self, event: &PointerEvent) {
        self.presses.cancel(event.pointer_id() as u32);
        self.pointer(Phase::Cancel, event);
    }

    fn pointer_moved(&mut self, event: &PointerEvent) {
        let (x, y) = self.position(event);
        self.moves.moved(event.pointer_id() as u32, x, y);
    }

    /// Where `event` happened, in logical pixels relative to the canvas.
    fn position(&self, event: &PointerEvent) -> (f32, f32) {
        self.renderer.to_logical(event.offset_x(), event.offset_y())
    }

    /// Reports the latest movement of each pointer, unless the connection is
    /// backed up.
    fn send_moves(&mut self) {
        if self.moves.is_empty() {
            return;
        }
        let backed_up = self
            .connection
            .as_ref()
            .is_some_and(|connection| connection.socket.buffered_amount() > MOVE_BACKLOG_BYTES);
        if backed_up {
            // Looks follow the pointer even while the app cannot hear it.
            let moves = self.moves.pending().to_vec();
            for (pointer_id, x, y) in moves {
                let layer = self.scene.hit_test(x, y, now());
                if self
                    .scene
                    .pointer(PointerPhase::Move, pointer_id, layer, (x, y), now())
                {
                    self.dirty = true;
                }
            }
            return;
        }
        let moves: Vec<_> = self.moves.drain().collect();
        for (pointer_id, x, y) in moves {
            self.send_pointer_at(Phase::Move, pointer_id, x, y);
        }
    }

    /// Reports a pointer event with the layer under the pointer.
    fn send_pointer_at(&mut self, phase: Phase, pointer_id: u32, x: f32, y: f32) {
        let layer_id = self.scene.hit_test(x, y, now()).unwrap_or(0);
        self.send_pointer(phase, pointer_id, x, y, layer_id);
    }

    /// Reports a pointer event to the app, and to the scene, which shows
    /// the hover and pressed looks it calls for at once.
    fn send_pointer(&mut self, phase: Phase, pointer_id: u32, x: f32, y: f32, layer_id: u32) {
        let looks_phase = match phase {
            Phase::Down => Some(PointerPhase::Down),
            Phase::Move => Some(PointerPhase::Move),
            Phase::Up => Some(PointerPhase::Up),
            Phase::Cancel => Some(PointerPhase::Cancel),
            Phase::Leave => Some(PointerPhase::Leave),
            Phase::Unspecified => None,
        };
        let layer = (layer_id != 0).then_some(layer_id);
        if let Some(looks_phase) = looks_phase
            && self
                .scene
                .pointer(looks_phase, pointer_id, layer, (x, y), now())
        {
            self.dirty = true;
        }
        self.send(display_to_app::Body::Pointer(PointerMessage {
            phase: phase.into(),
            pointer_id,
            x,
            y,
            layer_id,
        }));
        self.send_gestures();
    }

    /// Reports the gesture values that pointers changed, after the pointer
    /// events that changed them.
    fn send_gestures(&mut self) {
        for event in self.scene.take_gesture_events() {
            let phase = match event.phase {
                GesturePhase::Began => gesture_event::Phase::Began,
                GesturePhase::Changed => gesture_event::Phase::Changed,
                GesturePhase::Ended => gesture_event::Phase::Ended,
            };
            self.send(display_to_app::Body::Gesture(GestureMessage {
                phase: phase.into(),
                layer_id: event.layer,
                value: event.value,
                span: event.span,
            }));
        }
    }

    fn frame(&mut self) {
        let window = web_sys::window().expect("no window");
        let resized = self.renderer.resize(window.device_pixel_ratio());
        if resized {
            self.send_viewport();
        }
        self.send_moves();
        let now = now();
        // A picture that has loaded is drawn as soon as it is uploaded, and
        // one that failed is downloaded again when its retry is due.
        let pictures = self.renderer.pictures_need_frame(now);
        // A renderer that lost the GPU draws once it is set up again.
        if self.renderer.is_lost() {
            self.dirty = true;
        } else if self.dirty || self.animating || resized || pictures {
            self.draw_list.clear();
            self.animating = self.scene.draw(now, &mut self.draw_list);
            self.renderer.render(&self.draw_list, now);
            self.dirty = false;
            self.frame_counter.drawn();
        }
        if let Some(frames_per_second) = self.frame_counter.report(now) {
            self.show_debug_info(now, window.device_pixel_ratio(), frames_per_second);
        }
    }

    fn show_debug_info(&self, now: f64, device_pixel_ratio: f64, frames_per_second: u32) {
        let (download, upload) = self.traffic.report(now);
        let info = DebugInfo {
            build: build::name(),
            api: self.renderer.api(),
            fallback_reason: self.renderer.fallback_reason().map(str::to_owned),
            hdr: self.renderer.hdr(),
            logical_size: self.renderer.logical_size(),
            scale: scale::SCALE,
            device_pixel_ratio,
            frames_per_second,
            download,
            upload,
        };
        set_text(DEBUG_ID, &info.text());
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

fn connect(display: &Rc<RefCell<WebDisplay>>, url: String) -> Result<(), JsValue> {
    set_status(&format!("Connecting to {url}"));
    let socket = WebSocket::new(&url)?;
    socket.set_binary_type(BinaryType::Arraybuffer);

    let on_open = {
        let display = display.clone();
        Closure::<dyn FnMut()>::new(move || {
            // Each connection is a new session that builds its scene from
            // scratch.
            let mut display = display.borrow_mut();
            display.scene = Scene::new();
            display.dirty = true;
            // The viewport must be the first message on the connection.
            let window = web_sys::window().expect("no window");
            display.renderer.resize(window.device_pixel_ratio());
            display.send_viewport();
            set_status("");
            set_text(OFFLINE_ID, "");
            // A server that restarted may offer a newer display.
            js_sys::futures::spawn_local(build::reload_if_outdated(window));
        })
    };

    let on_message = {
        let display = display.clone();
        Closure::<dyn FnMut(MessageEvent)>::new(move |event: MessageEvent| match event
            .data()
            .dyn_into::<js_sys::ArrayBuffer>(
        ) {
            Ok(buffer) => {
                let bytes = js_sys::Uint8Array::new(&buffer).to_vec();
                display.borrow_mut().handle_message(&bytes);
            }
            Err(_) => warn("ignoring a non-binary message"),
        })
    };

    let on_close = {
        let display = display.clone();
        let url = url.clone();
        Closure::<dyn FnMut(CloseEvent)>::new(move |_: CloseEvent| {
            // The old scene stays on screen but nothing in it responds, so
            // the page says why, over the scene.
            set_status("");
            set_text(OFFLINE_ID, OFFLINE_MESSAGE);
            schedule_reconnect(display.clone(), url.clone());
        })
    };

    socket.set_onopen(Some(on_open.as_ref().unchecked_ref()));
    socket.set_onmessage(Some(on_message.as_ref().unchecked_ref()));
    socket.set_onclose(Some(on_close.as_ref().unchecked_ref()));

    // Replacing the previous connection drops its handlers. This runs from
    // a timer or from start(), never from one of those handlers.
    display.borrow_mut().connection = Some(Connection {
        socket,
        _on_open: on_open,
        _on_message: on_message,
        _on_close: on_close,
    });
    Ok(())
}

fn schedule_reconnect(display: Rc<RefCell<WebDisplay>>, url: String) {
    let callback = Closure::once_into_js(move || {
        if let Err(error) = connect(&display, url) {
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

/// Reports pointer presses, movement, and leaving on the canvas to the app.
fn listen_for_pointers(
    canvas: &HtmlCanvasElement,
    display: &Rc<RefCell<WebDisplay>>,
) -> Result<(), JsValue> {
    // Only the primary button presses: the left mouse button, or a touch or
    // pen contact. Any of these events can press or release it, since a
    // button changed while another is held comes as a move. Other movement
    // is held until the next frame. A captured pointer, one that is down,
    // keeps reporting movement outside the canvas and does not leave.
    for event_name in ["pointerdown", "pointerup", "pointermove"] {
        let display = display.clone();
        let canvas_for_capture = canvas.clone();
        let handler = Closure::<dyn FnMut(PointerEvent)>::new(move |event: PointerEvent| {
            if display.borrow_mut().pointer_buttons(&event) {
                event.prevent_default();
                // Keeps the release coming to the canvas even if the pointer
                // leaves it.
                let _ = canvas_for_capture.set_pointer_capture(event.pointer_id());
            }
        });
        canvas.add_event_listener_with_callback(event_name, handler.as_ref().unchecked_ref())?;
        // The listeners live as long as the page.
        handler.forget();
    }
    let on_cancel = {
        let display = display.clone();
        Closure::<dyn FnMut(PointerEvent)>::new(move |event: PointerEvent| {
            display.borrow_mut().pointer_cancelled(&event);
        })
    };
    canvas.add_event_listener_with_callback("pointercancel", on_cancel.as_ref().unchecked_ref())?;
    on_cancel.forget();
    let on_leave = {
        let display = display.clone();
        Closure::<dyn FnMut(PointerEvent)>::new(move |event: PointerEvent| {
            display.borrow_mut().pointer(Phase::Leave, &event);
        })
    };
    canvas.add_event_listener_with_callback("pointerleave", on_leave.as_ref().unchecked_ref())?;
    on_leave.forget();
    // A wheel that moves a gesture value does not scroll the page; one that
    // zooms is the zoom blocker's.
    let on_wheel = {
        let display = display.clone();
        Closure::<dyn FnMut(WheelEvent)>::new(move |event: WheelEvent| {
            if !event.ctrl_key() && display.borrow_mut().wheel(&event) {
                event.prevent_default();
            }
        })
    };
    let options = AddEventListenerOptions::new();
    options.set_passive(false);
    canvas.add_event_listener_with_callback_and_add_event_listener_options(
        "wheel",
        on_wheel.as_ref().unchecked_ref(),
        &options,
    )?;
    on_wheel.forget();
    Ok(())
}

type FrameCallback = Rc<RefCell<Option<Closure<dyn FnMut()>>>>;

fn run_frame_loop(display: Rc<RefCell<WebDisplay>>) -> Result<(), JsValue> {
    // The callback must re-register itself, so it holds a reference to the
    // cell that holds it.
    let callback: FrameCallback = Rc::new(RefCell::new(None));
    let next = callback.clone();
    *callback.borrow_mut() = Some(Closure::new(move || {
        display.borrow_mut().frame();
        recover_renderer(&display);
        if let Some(callback) = next.borrow().as_ref() {
            request_animation_frame(callback);
        }
    }));
    request_animation_frame(callback.borrow().as_ref().expect("just set"));
    Ok(())
}

/// If the renderer lost the GPU, sets it up again when it is time to try.
fn recover_renderer(display: &Rc<RefCell<WebDisplay>>) {
    let Some(recovering) = display.borrow_mut().renderer.start_recovery(now()) else {
        return;
    };
    if recovering.first {
        warn("the renderer lost the GPU; setting it up again");
        set_status("The GPU was reset; setting up the renderer again");
    }
    let display = display.clone();
    js_sys::futures::spawn_local(async move {
        let recovered = recovering.run().await;
        let mut display = display.borrow_mut();
        match display.renderer.finish_recovery(recovered, now()) {
            Ok(()) => {
                web_sys::console::info_1(&"ViewWire: the renderer was set up again".into());
                set_status("");
            }
            Err(error) => warn(&format!(
                "cannot set the renderer up again yet: {}",
                renderer::describe(&error)
            )),
        }
    });
}

fn request_animation_frame(callback: &Closure<dyn FnMut()>) {
    let window = web_sys::window().expect("no window");
    if let Err(error) = window.request_animation_frame(callback.as_ref().unchecked_ref()) {
        warn(&format!("requestAnimationFrame failed: {error:?}"));
    }
}

/// The WebSocket URL on the page's own host, using `wss:` when the page was
/// loaded over HTTPS, with the page's query string.
fn websocket_url(window: &Window) -> Result<String, JsValue> {
    let location = window.location();
    let scheme = if location.protocol()? == "https:" {
        "wss"
    } else {
        "ws"
    };
    Ok(format!(
        "{scheme}://{}/ws{}",
        location.host()?,
        location.search()?
    ))
}

/// The renderer that the page's query string asks for with `renderer=`.
fn renderer_choice(window: &Window) -> Option<String> {
    let search = window.location().search().ok()?;
    web_sys::UrlSearchParams::new_with_str(&search)
        .ok()?
        .get("renderer")
}

/// Milliseconds on the display's clock.
fn now() -> f64 {
    web_sys::window()
        .and_then(|window| window.performance())
        .map(|performance| performance.now())
        .unwrap_or(0.0)
}

/// Shows `text` in the page's status line.
fn set_status(text: &str) {
    set_text(STATUS_ID, text);
}

/// Sets the text of the page's element with ID `id`, if it has one.
fn set_text(id: &str, text: &str) {
    let element = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id(id));
    if let Some(element) = element {
        element.set_text_content(Some(text));
    }
}

fn warn(message: &str) {
    web_sys::console::warn_1(&JsValue::from_str(message));
}
