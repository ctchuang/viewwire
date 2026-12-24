//! Showing an app that runs somewhere else, such as in another process.

use std::collections::HashMap;
use std::fmt;
use std::time::Duration;

use prost::Message;
use viewwire_protocol::v1::{
    AppToDisplay, DisplayToApp, Viewport, app_to_display, display_to_app, gesture_event,
    operation::Kind, pointer_event,
};

use crate::{
    GestureEvent, GesturePhase, LayerId, PointerEvent, PointerPhase, SceneGraphApp, SceneProxy,
};

/// How often a [`RemoteApp`] looks for messages from its app.
const POLL_INTERVAL: Duration = Duration::from_millis(8);

/// The channel between a [`RemoteApp`] and the app it shows. It carries
/// whole protocol messages; what carries them, such as a Unix domain socket
/// with [`stream`](crate::stream) framing, is up to the implementation.
///
/// Neither method may block.
pub trait Link: Send {
    /// Sends a `DisplayToApp` message to the app. A link that is closed
    /// drops it.
    fn send(&mut self, message: Vec<u8>);

    /// The next `AppToDisplay` message from the app, if one has arrived.
    fn receive(&mut self) -> Option<Vec<u8>>;

    /// Whether the app is gone, for example because its process exited.
    /// Nothing more arrives from a closed link.
    fn is_closed(&self) -> bool {
        false
    }

    /// Called once, when the app sent something that cannot be shown.
    /// Nothing more is read from the link after it.
    fn failed(&mut self, _error: &RemoteError) {}
}

/// Why a remote app's message could not be shown.
#[derive(Debug)]
pub enum RemoteError {
    Decode(prost::DecodeError),
    /// The app named a layer it has not created, or 0.
    UnknownLayer(u32),
    /// A list of children that the display would reject.
    Children(&'static str),
}

impl fmt::Display for RemoteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RemoteError::Decode(error) => write!(f, "cannot decode message: {error}"),
            RemoteError::UnknownLayer(id) => write!(f, "layer {id} does not exist"),
            RemoteError::Children(why) => write!(f, "invalid children: {why}"),
        }
    }
}

impl std::error::Error for RemoteError {}

/// An app that runs somewhere else, shown here: to the app it is the
/// display, and to whatever runs it, it is the app.
///
/// Run it like any other app, most usefully embedded in a host, with
/// [`Embedded`](crate::Embedded) or a
/// [`widgets::AppView`](crate::widgets::AppView): the remote app then
/// believes it has a display the size of its slot.
///
/// The remote app numbers its layers itself. Each gets a layer of this
/// `SceneProxy` with an ID from here, and every operation is rewritten, so
/// the remote app can only name layers it created, never its host's.
///
/// That keeps the remote app out of its host's layers, but does not check
/// the values it sends, such as a color or a text's length. A display
/// rejects a whole transaction for one invalid value, the host's own
/// changes with it, so a host that does not trust the remote app must
/// check its messages before the [`Link`] hands them over, with
/// `viewwire_display::Scene`.
///
/// Messages from the app are looked for every few milliseconds, with the
/// app's tick, so they are shown slightly late.
pub struct RemoteApp {
    link: Box<dyn Link>,
    /// This side's layer for each of the remote app's.
    here: HashMap<u32, LayerId>,
    /// The remote app's ID for each layer here.
    there: HashMap<LayerId, u32>,
    failed: bool,
}

impl RemoteApp {
    pub fn new(link: impl Link + 'static) -> RemoteApp {
        RemoteApp {
            link: Box::new(link),
            here: HashMap::new(),
            there: HashMap::new(),
            failed: false,
        }
    }

    fn send(&mut self, body: display_to_app::Body) {
        let message = DisplayToApp { body: Some(body) };
        self.link.send(message.encode_to_vec());
    }

    fn send_viewport(&mut self, ui: &SceneProxy) {
        let (width, height) = ui.viewport();
        self.send(display_to_app::Body::Viewport(Viewport { width, height }));
    }

    /// Shows what the app sent since the last call.
    fn receive(&mut self, ui: &mut SceneProxy) {
        while !self.failed {
            let Some(message) = self.link.receive() else {
                return;
            };
            if let Err(error) = self.apply(ui, &message) {
                self.failed = true;
                self.link.failed(&error);
            }
        }
    }

    fn layer(&self, id: u32) -> Result<LayerId, RemoteError> {
        self.here
            .get(&id)
            .copied()
            .ok_or(RemoteError::UnknownLayer(id))
    }

    fn apply(&mut self, ui: &mut SceneProxy, message: &[u8]) -> Result<(), RemoteError> {
        let message = AppToDisplay::decode(message).map_err(RemoteError::Decode)?;
        let Some(app_to_display::Body::Transaction(transaction)) = message.body else {
            // A message from a newer app.
            return Ok(());
        };
        for operation in transaction.operations {
            match operation.kind {
                Some(Kind::SetLayer(set)) => {
                    let properties = set.properties;
                    let layer = match self.here.get(&set.id) {
                        Some(&layer) => {
                            if let Some(properties) = properties {
                                ui.set_from(layer, properties);
                            }
                            layer
                        }
                        None if set.id == 0 => return Err(RemoteError::UnknownLayer(0)),
                        None => {
                            let layer = ui.create_layer_from(properties.unwrap_or_default());
                            self.here.insert(set.id, layer);
                            self.there.insert(layer, set.id);
                            layer
                        }
                    };
                    if let Some(list) = set.children {
                        let children = list.ids.iter().map(|&id| self.layer(id)).collect::<Result<
                            Vec<_>,
                            _,
                        >>(
                        )?;
                        if let Some(why) = ui.children_error(layer, &children) {
                            return Err(RemoteError::Children(why));
                        }
                        ui.set_children(layer, &children);
                    }
                }
                Some(Kind::RemoveLayer(remove)) => {
                    ui.remove(self.layer(remove.id)?);
                    // Its descendants went with it.
                    self.there.retain(|&layer, _| ui.exists(layer));
                    self.here.retain(|_, layer| ui.exists(*layer));
                }
                Some(Kind::SetRoot(root)) if root.id == 0 => ui.clear_root(),
                Some(Kind::SetRoot(root)) => ui.set_root(self.layer(root.id)?),
                Some(Kind::Animate(mut animate)) => {
                    animate.layer_id = self.layer(animate.layer_id)?.get();
                    ui.push_operation(Kind::Animate(animate));
                }
                Some(Kind::SetLooks(mut looks)) => {
                    looks.layer_id = self.layer(looks.layer_id)?.get();
                    ui.push_operation(Kind::SetLooks(looks));
                }
                Some(Kind::SetGestureValue(mut gesture)) => {
                    gesture.layer_id = self.layer(gesture.layer_id)?.get();
                    for binding in &mut gesture.bindings {
                        binding.layer_id = self.layer(binding.layer_id)?.get();
                    }
                    ui.push_operation(Kind::SetGestureValue(gesture));
                }
                // An operation from a newer app.
                None => {}
            }
        }
        Ok(())
    }
}

impl SceneGraphApp for RemoteApp {
    fn start(&mut self, ui: &mut SceneProxy) {
        self.send_viewport(ui);
        self.receive(ui);
    }

    fn viewport_changed(&mut self, ui: &mut SceneProxy) {
        self.send_viewport(ui);
        self.receive(ui);
    }

    fn pointer(&mut self, ui: &mut SceneProxy, event: &PointerEvent) {
        let phase = match event.phase {
            PointerPhase::Down => pointer_event::Phase::Down,
            PointerPhase::Up => pointer_event::Phase::Up,
            PointerPhase::Cancel => pointer_event::Phase::Cancel,
            PointerPhase::Move => pointer_event::Phase::Move,
            PointerPhase::Leave => pointer_event::Phase::Leave,
        };
        // A layer of the host's is none of the app's business.
        let layer = event.layer.and_then(|layer| self.there.get(&layer));
        self.send(display_to_app::Body::Pointer(
            viewwire_protocol::v1::PointerEvent {
                phase: phase as i32,
                pointer_id: event.pointer_id,
                x: event.x,
                y: event.y,
                layer_id: layer.copied().unwrap_or(0),
            },
        ));
        self.receive(ui);
    }

    fn gesture(&mut self, ui: &mut SceneProxy, event: &GestureEvent) {
        let Some(&layer_id) = self.there.get(&event.layer) else {
            return;
        };
        let phase = match event.phase {
            GesturePhase::Began => gesture_event::Phase::Began,
            GesturePhase::Changed => gesture_event::Phase::Changed,
            GesturePhase::Ended => gesture_event::Phase::Ended,
        };
        self.send(display_to_app::Body::Gesture(
            viewwire_protocol::v1::GestureEvent {
                phase: phase as i32,
                layer_id,
                value: event.value,
                span: event.span,
            },
        ));
        self.receive(ui);
    }

    fn tick_interval(&self) -> Option<Duration> {
        (!self.finished()).then_some(POLL_INTERVAL)
    }

    fn finished(&self) -> bool {
        self.failed || self.link.is_closed()
    }

    fn tick(&mut self, ui: &mut SceneProxy) {
        self.receive(ui);
    }
}

#[cfg(test)]
mod tests;
