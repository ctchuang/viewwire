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
/// How far back, in milliseconds, the speed of a released value is
/// measured.
const VELOCITY_WINDOW: f64 = 100.0;
/// The speed, in logical pixels per millisecond, below which a released
/// value does not coast, and at which coasting stops.
const MIN_SPEED: f32 = 0.02;
/// The lowest deceleration rate other than 0.
const MIN_DECELERATION_RATE: f32 = 0.9;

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
    /// The fraction of its speed a released value keeps each millisecond,
    /// or 0 for no momentum.
    deceleration_rate: f32,
    /// Whether a wheel moves it.
    pub wheel: bool,
    /// The momentum of a released value, while it coasts to `value`.
    coast: Option<Coast>,
    /// The values while dragged, with their times, over the last
    /// [`VELOCITY_WINDOW`].
    samples: Vec<(f64, f32)>,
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

/// A released value moving on with the speed it had, slowing down
/// exponentially.
#[derive(Clone, Copy, Debug)]
struct Coast {
    start: f64,
    from: f32,
    /// In value per millisecond, at the start.
    velocity: f32,
    /// The natural logarithm of the deceleration rate: below 0.
    log_rate: f32,
    /// How long it coasts, in milliseconds, and where it stops.
    duration: f64,
    to: f32,
}

impl Coast {
    /// The coast from `from` at `velocity` starting at `now`, stopping at
    /// 0 or 1, or where its speed falls to `min_speed`, both in value per
    /// millisecond; `None` if it is already slower than that.
    fn new(from: f32, velocity: f32, rate: f32, min_speed: f32, now: f64) -> Option<Coast> {
        if velocity.abs() <= min_speed {
            return None;
        }
        let log_rate = rate.ln();
        let mut duration = (min_speed / velocity.abs()).ln() / log_rate;
        let mut to = from + velocity * ((log_rate * duration).exp() - 1.0) / log_rate;
        let bound = if velocity > 0.0 { 1.0 } else { 0.0 };
        if (to - bound) * velocity.signum() >= 0.0 {
            // It gets to the bound first: when the distance it has moved
            // reaches the bound's.
            duration = (1.0 + log_rate * (bound - from) / velocity).ln() / log_rate;
            to = bound;
        }
        Some(Coast {
            start: now,
            from,
            velocity,
            log_rate,
            duration: f64::from(duration),
            to,
        })
    }

    fn value_at(&self, now: f64) -> f32 {
        let elapsed = now - self.start;
        if elapsed >= self.duration {
            return self.to;
        }
        let t = elapsed.max(0.0) as f32;
        let value = self.from + self.velocity * ((self.log_rate * t).exp() - 1.0) / self.log_rate;
        // Within the coast, without rounding past where it stops.
        value.clamp(self.from.min(self.to), self.from.max(self.to))
    }

    fn is_running(&self, now: f64) -> bool {
        now - self.start < self.duration
    }

    /// Where it would stop if nothing stopped it.
    fn projected(from: f32, velocity: f32, rate: f32) -> f32 {
        if rate <= 0.0 {
            return from;
        }
        (from - velocity / rate.ln()).clamp(0.0, 1.0)
    }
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
    /// The length of the value's track when `value` was computed, in
    /// logical pixels.
    pub span: f32,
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
        let deceleration_rate = finite(op.deceleration_rate, "deceleration rate")?;
        if deceleration_rate != 0.0 && !(MIN_DECELERATION_RATE..1.0).contains(&deceleration_rate) {
            return Err(Error::OutOfRange("deceleration rate"));
        }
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
            deceleration_rate,
            wheel: op.wheel,
            coast: None,
            samples: Vec::new(),
            bound: bindings.iter().map(|(id, _)| *id).collect(),
            grab: None,
        };
        Ok((gesture, bindings))
    }

    /// Takes the place of `old`, the handle's earlier gesture value, at
    /// `now`: a gesture in progress keeps its pointer and its value, a
    /// value that stays the same keeps moving as it was, and otherwise the
    /// value moves to the new one with the transition.
    pub fn replace(&mut self, old: &Gesture, now: f64) {
        if old.grab.is_some() {
            self.grab = old.grab;
            self.samples.clone_from(&old.samples);
            self.value = old.value;
            self.mix = old.mix;
        } else if self.value == old.value {
            self.mix = old.mix;
            self.coast = old.coast;
        } else {
            self.mix = Mix::at(old.shown(now));
            self.mix.go(self.value, self.transition, now);
        }
    }

    /// The value as it is shown at `now`.
    pub fn shown(&self, now: f64) -> f32 {
        match self.coast {
            Some(coast) if coast.is_running(now) => coast.value_at(now),
            _ => self.mix.value_at(now),
        }
    }

    pub fn is_moving(&self, now: f64) -> bool {
        self.coast.is_some_and(|coast| coast.is_running(now)) || self.mix.is_running(now)
    }

    /// Stops the value where it is shown at `now`.
    fn stop(&mut self, now: f64) {
        self.value = self.shown(now);
        self.mix = Mix::at(self.value);
        self.coast = None;
    }

    /// The length of the range in the handle's coordinates.
    fn length(&self) -> f32 {
        (self.end - self.start).abs()
    }

    /// Notes the value at `now`, while dragged, for measuring its speed.
    fn sample(&mut self, now: f64) {
        self.samples
            .retain(|&(time, _)| now - time <= VELOCITY_WINDOW);
        self.samples.push((now, self.value));
    }

    /// The speed of the dragged value, in value per millisecond, over the
    /// samples: 0 if the pointer held still before it was released.
    fn velocity(&self) -> f32 {
        match (self.samples.first(), self.samples.last()) {
            (Some(&(t0, v0)), Some(&(t1, v1))) if t1 - t0 >= 1.0 => (v1 - v0) / (t1 - t0) as f32,
            _ => 0.0,
        }
    }

    /// Releases the value at `now`, as a tap or not, with momentum if it
    /// has any: it settles, or coasts, and `value` is where it will stop.
    fn release(&mut self, tapped: bool, with_momentum: bool, now: f64) {
        let velocity = if with_momentum && self.deceleration_rate > 0.0 {
            self.velocity()
        } else {
            0.0
        };
        self.samples.clear();
        if self.snap_points.is_empty() {
            let min_speed = MIN_SPEED / self.length();
            self.coast = Coast::new(self.value, velocity, self.deceleration_rate, min_speed, now);
            if let Some(coast) = self.coast {
                self.value = coast.to;
                self.mix = Mix::at(coast.to);
            }
            return;
        }
        let projected = Coast::projected(self.value, velocity, self.deceleration_rate);
        let settled = self.settle(tapped, projected);
        self.value = settled;
        self.mix.go(settled, self.transition, now);
    }

    /// Moves the value by a wheel's `delta` along its axis, in logical
    /// pixels, at `now`, as dragging the pointer the other way would.
    /// Returns whether it changed.
    fn turn_wheel(&mut self, delta: f32, now: f64) -> bool {
        self.stop(now);
        let before = self.value;
        self.value = (self.value - delta / (self.end - self.start)).clamp(0.0, 1.0);
        self.mix = Mix::at(self.value);
        self.value != before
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
    /// not, if it would stop at `projected` by itself.
    fn settle(&self, tapped: bool, projected: f32) -> f32 {
        let Some(nearest) = self.nearest_snap_point(projected) else {
            return projected;
        };
        if tapped && self.tap_to_next {
            let next = (nearest + 1) % self.snap_points.len();
            return self.snap_points[next];
        }
        self.snap_points[nearest]
    }

    /// The index of the snap point nearest `value`.
    fn nearest_snap_point(&self, value: f32) -> Option<usize> {
        let distance = |&(_, point): &(usize, &f32)| (point - value).abs();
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
                gesture.stop(now);
                gesture.samples.clear();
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
        gesture.sample(now);
        let event_phase = match phase {
            Phase::Down => GesturePhase::Began,
            Phase::Up | Phase::Cancel | Phase::Leave => {
                let released = phase == Phase::Up;
                gesture.release(released && !grab.moved, released, now);
                gesture.grab = None;
                self.dragging.remove(&pointer_id);
                GesturePhase::Ended
            }
            Phase::Move if gesture.value == before => return false,
            Phase::Move => GesturePhase::Changed,
        };
        let value = gesture.value;
        self.report(event_phase, handle, value);
        value != before
    }

    /// Queues a change of the gesture value on `handle` for the app.
    /// Changes it has not heard yet are reported once, with the latest
    /// value, as movement is.
    fn report(&mut self, phase: GesturePhase, handle: u32, value: f32) {
        let event = GestureEvent {
            phase,
            layer: handle,
            value,
            span: self.span(handle),
        };
        self.wheeled = None;
        match self.gesture_events.last_mut() {
            Some(last)
                if phase == GesturePhase::Changed
                    && last.phase == GesturePhase::Changed
                    && last.layer == handle =>
            {
                *last = event;
            }
            _ => self.gesture_events.push(event),
        }
    }

    /// Moves gesture values that take the wheel by `delta`, in logical
    /// pixels along x and y, at `now`: on each axis, the innermost handle
    /// at or above `layer` that takes the wheel along it and that no
    /// pointer drags. The app hears each move as a gesture that began and
    /// ended, and moves it has not heard yet as one. Returns whether a
    /// value changed.
    pub fn wheel(&mut self, layer: Option<u32>, delta: (f32, f32), now: f64) -> bool {
        let mut changed = false;
        for (vertical, along) in [(false, delta.0), (true, delta.1)] {
            if along == 0.0 {
                continue;
            }
            let handle = self.ancestors(layer).into_iter().find(|id| {
                self.layers[id].gesture.as_ref().is_some_and(|gesture| {
                    gesture.wheel && gesture.vertical == vertical && gesture.grab.is_none()
                })
            });
            let Some(handle) = handle else {
                continue;
            };
            let gesture = self.gesture_mut(handle).expect("found above");
            if !gesture.turn_wheel(along, now) {
                continue;
            }
            changed = true;
            let value = gesture.value;
            let ended = GestureEvent {
                phase: GesturePhase::Ended,
                layer: handle,
                value,
                span: self.span(handle),
            };
            if self.wheeled == Some(handle)
                && let Some(last) = self.gesture_events.last_mut()
            {
                *last = ended;
                continue;
            }
            self.report(GesturePhase::Began, handle, value);
            self.gesture_events.push(ended);
            self.wheeled = Some(handle);
        }
        changed
    }

    /// The changes of gesture values since this was last called, for the
    /// app.
    pub fn take_gesture_events(&mut self) -> Vec<GestureEvent> {
        self.wheeled = None;
        std::mem::take(&mut self.gesture_events)
    }

    /// The length of the track of the gesture value on `handle`.
    fn span(&self, handle: u32) -> f32 {
        let gesture = self
            .layers
            .get(&handle)
            .and_then(|layer| layer.gesture.as_deref());
        gesture.map_or(0.0, |gesture| (gesture.end - gesture.start).abs())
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
