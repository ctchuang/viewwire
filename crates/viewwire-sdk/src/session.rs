use std::fmt;
use std::time::Duration;

use prost::Message;
use viewwire_protocol::v1::{
    AppToDisplay, DisplayToApp, app_to_display, display_to_app, gesture_event, pointer_event::Phase,
};

use crate::{
    GestureEvent, GesturePhase, IntoSceneGraphApp, LayerId, PointerEvent, PointerPhase,
    SceneGraphApp, SceneProxy,
};

/// Why a message from the display was dropped. The session stays usable.
#[derive(Debug)]
pub enum InputError {
    Decode(prost::DecodeError),
    /// A position or size is NaN, infinite, or negative where it must not be.
    InvalidValue(&'static str),
}

impl fmt::Display for InputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            InputError::Decode(error) => write!(f, "cannot decode message: {error}"),
            InputError::InvalidValue(what) => write!(f, "invalid {what}"),
        }
    }
}

impl std::error::Error for InputError {}

/// One app connected to one display, independent of the transport.
///
/// The transport passes each message from the display to
/// [`Session::handle_message`] and sends whatever
/// [`Session::take_message`] returns.
pub struct Session {
    app: Box<dyn SceneGraphApp>,
    ui: SceneProxy,
    started: bool,
}

impl Session {
    pub fn new(app: impl IntoSceneGraphApp) -> Self {
        Session {
            app: app.into_scene_graph_app(),
            ui: SceneProxy::new(),
            started: false,
        }
    }

    /// Lets the app build its initial UI, ideally after the display's first
    /// message, which reports its viewport. Later calls do nothing.
    pub fn start(&mut self) {
        if !self.started {
            self.started = true;
            self.app.start(&mut self.ui);
        }
    }

    /// Decodes, validates, and dispatches one message from the display.
    ///
    /// Everything from the display is untrusted, so an invalid message is
    /// dropped and reported, and the session continues.
    pub fn handle_message(&mut self, bytes: &[u8]) -> Result<(), InputError> {
        let message = DisplayToApp::decode(bytes).map_err(InputError::Decode)?;
        match message.body {
            Some(display_to_app::Body::Viewport(viewport)) => {
                let valid = |v: f32| v.is_finite() && v >= 0.0;
                if !valid(viewport.width) || !valid(viewport.height) {
                    return Err(InputError::InvalidValue("viewport size"));
                }
                let size = (viewport.width, viewport.height);
                let changed = self.ui.viewport() != size;
                self.ui.set_viewport(size.0, size.1);
                // A display may report the same size again, for example
                // after it reconnects.
                if self.started && changed {
                    self.app.viewport_changed(&mut self.ui);
                }
            }
            Some(display_to_app::Body::Pointer(pointer)) => {
                if !pointer.x.is_finite() || !pointer.y.is_finite() {
                    return Err(InputError::InvalidValue("pointer position"));
                }
                let phase = match pointer.phase() {
                    Phase::Down => PointerPhase::Down,
                    Phase::Up => PointerPhase::Up,
                    Phase::Cancel => PointerPhase::Cancel,
                    Phase::Move => PointerPhase::Move,
                    Phase::Leave => PointerPhase::Leave,
                    // Unknown phases come from a newer display.
                    Phase::Unspecified => return Ok(()),
                };
                if self.started {
                    let event = PointerEvent {
                        phase,
                        pointer_id: pointer.pointer_id,
                        x: pointer.x,
                        y: pointer.y,
                        layer: LayerId::from_wire(pointer.layer_id),
                    };
                    self.app.pointer(&mut self.ui, &event);
                }
            }
            Some(display_to_app::Body::Gesture(gesture)) => {
                if !(0.0..=1.0).contains(&gesture.value) {
                    return Err(InputError::InvalidValue("gesture value"));
                }
                let phase = match gesture.phase() {
                    gesture_event::Phase::Began => GesturePhase::Began,
                    gesture_event::Phase::Changed => GesturePhase::Changed,
                    gesture_event::Phase::Ended => GesturePhase::Ended,
                    // Unknown phases come from a newer display.
                    gesture_event::Phase::Unspecified => return Ok(()),
                };
                let Some(layer) = LayerId::from_wire(gesture.layer_id) else {
                    return Err(InputError::InvalidValue("gesture layer"));
                };
                if self.started {
                    let event = GestureEvent {
                        phase,
                        layer,
                        value: gesture.value,
                        span: gesture.span,
                    };
                    self.app.gesture(&mut self.ui, &event);
                }
            }
            // A message from a newer display.
            None => {}
        }
        Ok(())
    }

    /// Advances the app's timer. Call it every [`Session::tick_interval`].
    pub fn tick(&mut self) {
        if self.started {
            self.app.tick(&mut self.ui);
        }
    }

    pub fn tick_interval(&self) -> Option<Duration> {
        self.app.tick_interval()
    }

    /// The encoded message to send to the display, if the app changed
    /// anything.
    pub fn take_message(&mut self) -> Option<Vec<u8>> {
        let transaction = self.ui.take_transaction()?;
        let message = AppToDisplay {
            body: Some(app_to_display::Body::Transaction(transaction)),
        };
        Some(message.encode_to_vec())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use viewwire_protocol::v1::{self, Viewport};

    use super::*;
    use crate::{Props, rect};

    /// Records what it receives.
    struct Recorder(Arc<Mutex<Vec<String>>>);

    impl SceneGraphApp for Recorder {
        fn start(&mut self, ui: &mut SceneProxy) {
            let (w, h) = ui.viewport();
            let root = ui.create_layer(Props::new().frame(rect(0.0, 0.0, w, h)));
            ui.set_root(root);
            self.0.lock().unwrap().push(format!("start {w}x{h}"));
        }
        fn viewport_changed(&mut self, ui: &mut SceneProxy) {
            let (w, h) = ui.viewport();
            self.0.lock().unwrap().push(format!("viewport {w}x{h}"));
        }
        fn pointer(&mut self, _ui: &mut SceneProxy, event: &PointerEvent) {
            self.0
                .lock()
                .unwrap()
                .push(format!("{:?} {:?}", event.phase, event.layer));
        }
        fn gesture(&mut self, _ui: &mut SceneProxy, event: &GestureEvent) {
            self.0.lock().unwrap().push(format!(
                "{:?} {:?} {}",
                event.phase, event.layer, event.value
            ));
        }
    }

    fn session() -> (Session, Arc<Mutex<Vec<String>>>) {
        let log = Arc::new(Mutex::new(Vec::new()));
        let app: Box<dyn SceneGraphApp> = Box::new(Recorder(log.clone()));
        (Session::new(app), log)
    }

    fn viewport(width: f32, height: f32) -> Vec<u8> {
        DisplayToApp {
            body: Some(display_to_app::Body::Viewport(Viewport { width, height })),
        }
        .encode_to_vec()
    }

    fn pointer(phase: Phase, x: f32, layer_id: u32) -> Vec<u8> {
        DisplayToApp {
            body: Some(display_to_app::Body::Pointer(v1::PointerEvent {
                phase: phase.into(),
                pointer_id: 1,
                x,
                y: 0.0,
                layer_id,
            })),
        }
        .encode_to_vec()
    }

    #[test]
    fn start_sees_the_reported_viewport() {
        let (mut session, log) = session();
        session.handle_message(&viewport(320.0, 480.0)).unwrap();
        session.start();
        assert_eq!(*log.lock().unwrap(), vec!["start 320x480"]);
        let bytes = session.take_message().expect("initial transaction");
        assert!(AppToDisplay::decode(bytes.as_slice()).is_ok());
        assert!(session.take_message().is_none());
    }

    #[test]
    fn the_same_viewport_again_is_not_a_change() {
        let (mut session, log) = session();
        session.handle_message(&viewport(320.0, 480.0)).unwrap();
        session.start();
        session.handle_message(&viewport(320.0, 480.0)).unwrap();
        session.handle_message(&viewport(640.0, 480.0)).unwrap();
        assert_eq!(
            *log.lock().unwrap(),
            vec!["start 320x480", "viewport 640x480"]
        );
    }

    #[test]
    fn dispatches_viewport_changes_and_pointers_after_start() {
        let (mut session, log) = session();
        session
            .handle_message(&pointer(Phase::Down, 0.0, 1))
            .unwrap();
        session.start();
        session.handle_message(&viewport(100.0, 50.0)).unwrap();
        session.handle_message(&pointer(Phase::Up, 0.0, 0)).unwrap();
        session
            .handle_message(&pointer(Phase::Move, 0.0, 1))
            .unwrap();
        session
            .handle_message(&pointer(Phase::Leave, 0.0, 0))
            .unwrap();
        assert_eq!(
            *log.lock().unwrap(),
            vec![
                "start 800x600",
                "viewport 100x50",
                "Up None",
                "Move Some(LayerId(1))",
                "Leave None"
            ]
        );
    }

    #[test]
    fn rejects_invalid_input_and_keeps_going() {
        let (mut session, log) = session();
        session.start();
        assert!(matches!(
            session.handle_message(&[0xff, 0xff, 0xff]),
            Err(InputError::Decode(_))
        ));
        assert!(matches!(
            session.handle_message(&viewport(f32::NAN, 1.0)),
            Err(InputError::InvalidValue(_))
        ));
        assert!(matches!(
            session.handle_message(&pointer(Phase::Down, f32::INFINITY, 1)),
            Err(InputError::InvalidValue(_))
        ));
        session
            .handle_message(&pointer(Phase::Down, 1.0, 1))
            .unwrap();
        assert_eq!(log.lock().unwrap().last().unwrap(), "Down Some(LayerId(1))");
    }

    fn gesture(phase: gesture_event::Phase, layer_id: u32, value: f32) -> Vec<u8> {
        DisplayToApp {
            body: Some(display_to_app::Body::Gesture(v1::GestureEvent {
                phase: phase.into(),
                layer_id,
                value,
                span: 100.0,
            })),
        }
        .encode_to_vec()
    }

    #[test]
    fn dispatches_gestures_and_rejects_invalid_ones() {
        let (mut session, log) = session();
        session.start();
        use gesture_event::Phase as G;
        session.handle_message(&gesture(G::Began, 1, 0.25)).unwrap();
        session.handle_message(&gesture(G::Ended, 1, 1.0)).unwrap();
        session
            .handle_message(&gesture(G::Unspecified, 1, 0.5))
            .unwrap();
        for invalid in [
            gesture(G::Changed, 1, 1.5),
            gesture(G::Changed, 1, f32::NAN),
        ] {
            assert_eq!(
                session.handle_message(&invalid).unwrap_err().to_string(),
                InputError::InvalidValue("gesture value").to_string()
            );
        }
        assert!(
            session
                .handle_message(&gesture(G::Changed, 0, 0.5))
                .is_err()
        );
        assert_eq!(
            log.lock().unwrap()[1..],
            ["Began LayerId(1) 0.25", "Ended LayerId(1) 1"]
        );
    }

    #[test]
    fn ignores_unknown_phases() {
        let (mut session, log) = session();
        session.start();
        session
            .handle_message(&pointer(Phase::Unspecified, 0.0, 1))
            .unwrap();
        assert_eq!(log.lock().unwrap().len(), 1);
    }
}
