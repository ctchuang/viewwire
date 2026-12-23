//! Gesture values: numbers from 0 to 1 that pointers drag on a handle
//! layer, and that bound layers' properties follow.

use viewwire_protocol::v1;

use crate::Error;
use crate::value::{Lerp, finite, unit};

use super::draw::Visit;
use super::looks::{Fade, LookValues, Mix};
use super::{Layer, Scene};
use crate::CubicBezier;

/// The most layers one gesture value can bind.
pub const MAX_BINDINGS: usize = 16;
/// The most snap points one gesture value can have.
pub const MAX_SNAP_POINTS: usize = 16;
/// How far, in logical pixels, a press may move and still be a tap.
const TAP_SLOP: f32 = 4.0;

/// A gesture value, kept on its handle.
#[derive(Clone, Debug)]
pub(crate) struct Gesture {
    /// Whether the pointer is followed along the handle's y axis, not x.
    vertical: bool,
    start: f32,
    end: f32,
    /// Where the value is, or is moving to.
    pub value: f32,
    /// How the value is shown on its way to `value`.
    pub mix: Mix,
    relative: bool,
    /// In increasing order.
    snap_points: Vec<f32>,
    tap_to_next: bool,
    transition: Fade,
    /// The layers bound to it.
    pub bound: Vec<u32>,
    /// The pointer dragging it, if one is.
    pub grab: Option<Grab>,
}

/// A pointer dragging a gesture value, which `Scene::dragging` names.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Grab {
    /// Where it went down, on screen.
    origin: (f32, f32),
    /// Where it went down along the axis, in the handle's coordinates.
    along: Option<f32>,
    /// The value when it went down.
    value: f32,
    /// Whether it moved beyond the slop of a tap.
    moved: bool,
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
        if op.snap_points.len() > MAX_SNAP_POINTS {
            return Err(Error::OutOfRange("number of snap points"));
        }
        let mut snap_points = op
            .snap_points
            .iter()
            .map(|&point| unit(point, "snap point"))
            .collect::<Result<Vec<_>, Error>>()?;
        snap_points.sort_by(f32::total_cmp);
        let value = unit(op.value, "value")?;
        let gesture = Gesture {
            vertical: op.axis() == v1::set_gesture_value::Axis::Y,
            start,
            end,
            value,
            mix: Mix::at(value),
            relative: op.relative,
            snap_points,
            tap_to_next: op.tap() == v1::set_gesture_value::Tap::NextSnapPoint,
            transition: Fade {
                duration: f64::from(op.transition_ms),
                easing: op
                    .transition_easing
                    .as_ref()
                    .map(CubicBezier::try_from)
                    .transpose()?,
            },
            bound: bindings.iter().map(|(id, _)| *id).collect(),
            grab: None,
        };
        Ok((gesture, bindings))
    }

    /// Takes the place of `old`, the handle's earlier gesture value, at
    /// `now`: a gesture in progress keeps its pointer and its value, and
    /// otherwise the value moves to the new one with the transition.
    pub fn replace(&mut self, old: &Gesture, now: f64) {
        if old.grab.is_some() {
            self.grab = old.grab;
            self.value = old.value;
            self.mix = old.mix;
        } else {
            self.mix = old.mix;
            self.mix.go(self.value, self.transition, now);
        }
    }

    /// The value as it is shown at `now`.
    pub fn shown(&self, now: f64) -> f32 {
        self.mix.value_at(now)
    }

    pub fn is_moving(&self, now: f64) -> bool {
        self.mix.is_running(now)
    }

    /// Where along the axis a point in the handle's coordinates is.
    fn along(&self, (x, y): (f32, f32)) -> f32 {
        if self.vertical { y } else { x }
    }

    /// The value for a pointer at `along`, dragging as `grab` describes.
    fn dragged_to(&self, grab: &Grab, along: f32) -> f32 {
        let fraction = |along: f32| (along - self.start) / (self.end - self.start);
        let value = match (self.relative, grab.along) {
            (true, Some(down)) => grab.value + fraction(along) - fraction(down),
            // A relative value grabbed where the handle could not be
            // unprojected stays where it was.
            (true, None) => grab.value,
            (false, _) => fraction(along),
        };
        value.clamp(0.0, 1.0)
    }

    /// Where the value settles when its pointer is released, as a tap or
    /// not.
    fn settle(&self, tapped: bool) -> f32 {
        let Some(nearest) = self.nearest_snap_point() else {
            return self.value;
        };
        if tapped && self.tap_to_next {
            let next = (nearest + 1) % self.snap_points.len();
            return self.snap_points[next];
        }
        self.snap_points[nearest]
    }

    /// The index of the snap point nearest the value.
    fn nearest_snap_point(&self) -> Option<usize> {
        let distance = |&(_, point): &(usize, &f32)| (point - self.value).abs();
        self.snap_points
            .iter()
            .enumerate()
            .min_by(|a, b| distance(a).total_cmp(&distance(b)))
            .map(|(index, _)| index)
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
            // At either end, exactly what the binding says, without the
            // rounding of interpolating.
            let value = match gesture.shown(now) {
                0.0 => from,
                1.0 => to,
                value => from.lerp(to, value).valid(),
            };
            Some(value)
        });
        layer.with_looks(bound.unwrap_or(value), pick, now)
    }

    /// Whether a gesture value that `layer` is bound to is moving at `now`.
    pub(super) fn bound_value_moves(&self, layer: &Layer, now: f64) -> bool {
        layer.binding.as_ref().is_some_and(|binding| {
            self.layers
                .get(&binding.handle)
                .and_then(|handle| handle.gesture.as_ref())
                .is_some_and(|gesture| gesture.is_moving(now))
        })
    }

    /// Follows a pointer event on gesture values: a press on a handle
    /// starts a gesture, its movement drags the value, and its release
    /// settles it. Returns whether a value changed.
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
                        .is_some_and(|gesture| gesture.grab.is_none())
                });
                let Some(handle) = free_handle else {
                    return false;
                };
                let local = self.local_point(handle, position, now);
                let gesture = self.gesture_mut(handle).expect("found above");
                // A value on its way somewhere stops where it is shown.
                gesture.value = gesture.shown(now);
                gesture.mix = Mix::at(gesture.value);
                gesture.grab = Some(Grab {
                    origin: position,
                    along: local.map(|local| gesture.along(local)),
                    value: gesture.value,
                    moved: false,
                });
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
        let Some(mut grab) = gesture.grab else {
            self.dragging.remove(&pointer_id);
            return false;
        };
        let before = gesture.value;
        let (dx, dy) = (position.0 - grab.origin.0, position.1 - grab.origin.1);
        grab.moved |= dx.hypot(dy) > TAP_SLOP;
        if let Some(local) = local {
            gesture.value = gesture.dragged_to(&grab, gesture.along(local));
        }
        gesture.mix = Mix::at(gesture.value);
        gesture.grab = Some(grab);
        let event_phase = match phase {
            Phase::Down => GesturePhase::Began,
            Phase::Up | Phase::Cancel | Phase::Leave => {
                let tapped = phase == Phase::Up && !grab.moved;
                let settled = gesture.settle(tapped);
                gesture.value = settled;
                gesture.mix.go(settled, gesture.transition, now);
                gesture.grab = None;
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
