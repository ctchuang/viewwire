//! Gesture values: numbers from 0 to 1 that pointers drag on a handle
//! layer, and that bound layers' properties follow.

use viewwire_protocol::v1;

use crate::Error;
use crate::value::{Lerp, finite, unit};

use super::draw::Visit;
use super::looks::LookValues;
use super::{Layer, Scene};

/// The most layers one gesture value can bind.
pub const MAX_BINDINGS: usize = 16;

/// A gesture value, kept on its handle.
#[derive(Clone, Debug)]
pub(crate) struct Gesture {
    /// Whether the pointer is followed along the handle's y axis, not x.
    vertical: bool,
    start: f32,
    end: f32,
    pub value: f32,
    /// The layers bound to it.
    pub bound: Vec<u32>,
    /// The pointer dragging it, if one is.
    pub pointer: Option<u32>,
}

/// What a bound layer shows at either end of its gesture value.
#[derive(Clone, Debug)]
pub(crate) struct Binding {
    pub handle: u32,
    at_start: LookValues,
    at_end: LookValues,
}

/// A change of a gesture value, for the app.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GestureEvent {
    pub phase: GesturePhase,
    /// The handle.
    pub layer: u32,
    pub value: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GesturePhase {
    Began,
    Changed,
    Ended,
}

impl Gesture {
    /// The gesture value and bindings that `op` describes, validated.
    pub fn from_message(op: &v1::SetGestureValue) -> Result<(Gesture, Vec<(u32, Binding)>), Error> {
        let start = finite(op.start, "start")?;
        let end = finite(op.end, "end")?;
        if start == end {
            return Err(Error::OutOfRange("gesture value range"));
        }
        if op.bindings.len() > MAX_BINDINGS {
            return Err(Error::OutOfRange("number of bindings"));
        }
        let bindings = op
            .bindings
            .iter()
            .map(|binding| {
                let at_start =
                    LookValues::from_message(binding.layer_id, binding.at_start.as_ref())?;
                let at_end = LookValues::from_message(binding.layer_id, binding.at_end.as_ref())?;
                if at_start.present() != at_end.present() {
                    return Err(Error::MismatchedBinding(binding.layer_id));
                }
                let binding_of = Binding {
                    handle: op.layer_id,
                    at_start,
                    at_end,
                };
                Ok((binding.layer_id, binding_of))
            })
            .collect::<Result<Vec<_>, Error>>()?;
        let gesture = Gesture {
            vertical: op.axis() == v1::set_gesture_value::Axis::Y,
            start,
            end,
            value: unit(op.value, "value")?,
            bound: bindings.iter().map(|(id, _)| *id).collect(),
            pointer: None,
        };
        Ok((gesture, bindings))
    }

    /// The value for a point in the handle's coordinates.
    fn value_at(&self, (x, y): (f32, f32)) -> f32 {
        let along = if self.vertical { y } else { x };
        ((along - self.start) / (self.end - self.start)).clamp(0.0, 1.0)
    }
}

impl Scene {
    /// `value`, a property of `layer` as the layer itself shows it, or as a
    /// gesture value it is bound to makes it, with its looks on top.
    pub(super) fn shown<T: Lerp>(
        &self,
        layer: &Layer,
        value: T,
        pick: impl Fn(&LookValues) -> Option<T>,
        now: f64,
    ) -> T {
        let bound = layer.binding.as_ref().and_then(|binding| {
            let gesture = self.layers.get(&binding.handle)?.gesture.as_ref()?;
            let from = pick(&binding.at_start)?;
            let to = pick(&binding.at_end)?;
            Some(from.lerp(to, gesture.value).valid())
        });
        layer.with_looks(bound.unwrap_or(value), pick, now)
    }

    /// Follows a pointer event on gesture values: a press on a handle
    /// starts a gesture, and its movement drags the value. Returns whether
    /// a value changed.
    pub(crate) fn drag(
        &mut self,
        phase: super::PointerPhase,
        pointer_id: u32,
        layer: Option<u32>,
        position: (f32, f32),
        now: f64,
    ) -> bool {
        use super::PointerPhase as Phase;
        let handle = match phase {
            Phase::Down => {
                let free_handle = self.ancestors(layer).into_iter().find(|id| {
                    self.layers[id]
                        .gesture
                        .as_ref()
                        .is_some_and(|gesture| gesture.pointer.is_none())
                });
                let Some(handle) = free_handle else {
                    return false;
                };
                self.gesture_mut(handle).expect("found above").pointer = Some(pointer_id);
                self.dragging.insert(pointer_id, handle);
                handle
            }
            _ => {
                let Some(&handle) = self.dragging.get(&pointer_id) else {
                    return false;
                };
                handle
            }
        };
        let local = self.local_point(handle, position, now);
        // Borrows only the layers, not the map of dragging pointers.
        let gesture = self
            .layers
            .get_mut(&handle)
            .and_then(|layer| layer.gesture.as_deref_mut());
        let Some(gesture) = gesture else {
            // The handle, or its gesture value, was removed.
            self.dragging.remove(&pointer_id);
            return false;
        };
        let before = gesture.value;
        if let Some(local) = local {
            gesture.value = gesture.value_at(local);
        }
        let event_phase = match phase {
            Phase::Down => GesturePhase::Began,
            Phase::Up | Phase::Cancel | Phase::Leave => {
                gesture.pointer = None;
                self.dragging.remove(&pointer_id);
                GesturePhase::Ended
            }
            Phase::Move if gesture.value == before => return false,
            Phase::Move => GesturePhase::Changed,
        };
        let value = gesture.value;
        let event = GestureEvent {
            phase: event_phase,
            layer: handle,
            value,
        };
        // Changes the app has not heard yet are reported once, with the
        // latest value, as movement is.
        match self.gesture_events.last_mut() {
            Some(last)
                if event_phase == GesturePhase::Changed
                    && last.phase == GesturePhase::Changed
                    && last.layer == handle =>
            {
                *last = event;
            }
            _ => self.gesture_events.push(event),
        }
        value != before
    }

    /// The changes of gesture values since this was last called, for the
    /// app.
    pub fn take_gesture_events(&mut self) -> Vec<GestureEvent> {
        std::mem::take(&mut self.gesture_events)
    }

    fn gesture_mut(&mut self, handle: u32) -> Option<&mut Gesture> {
        self.layers.get_mut(&handle)?.gesture.as_deref_mut()
    }

    /// A point on screen in the coordinates of layer `id`, as it is
    /// displayed at `now`, or `None` if it is not displayed, or seen edge
    /// on.
    fn local_point(&self, id: u32, (x, y): (f32, f32), now: f64) -> Option<(f32, f32)> {
        let mut local = None;
        self.walk(
            now,
            |_| {},
            |visit| {
                if let Visit::Layer(placed) = visit
                    && placed.id == id
                {
                    local = placed.quad.transform.unproject(x, y);
                }
            },
        );
        local
    }
}
