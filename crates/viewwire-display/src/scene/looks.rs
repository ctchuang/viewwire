//! A layer's hover and pressed looks: values the display shows on top of the
//! layer's own while a pointer is over it or pressing it, and the pointers
//! that decide when.

use std::collections::{HashMap, HashSet};

use viewwire_protocol::v1;

use crate::value::{Lerp, Properties, Shadow, Transform};
use crate::{Color, CubicBezier, Error};

use super::{Layer, Scene};

/// What a pointer did, as the display reports it to the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerPhase {
    Down,
    Move,
    Up,
    Cancel,
    /// A pointer that is not down left the drawing area.
    Leave,
}

/// A pointer the display knows of.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Pointer {
    /// The layer it went down on, while it is down.
    down_on: Option<u32>,
    /// The layer it is over.
    over: Option<u32>,
}

/// The pointers, and the layers whose looks are on because of them.
#[derive(Debug, Default)]
pub(crate) struct Pointers {
    pointers: HashMap<u32, Pointer>,
    pub(super) hovered: HashSet<u32>,
    pressed: HashSet<u32>,
}

/// The looks of one layer, and how far each is shown.
#[derive(Clone, Debug, Default)]
pub(crate) struct Looks {
    pub hover: Option<Look>,
    pub pressed: Option<Look>,
    pub hover_mix: Mix,
    pub pressed_mix: Mix,
}

/// How far a look is shown, from 0 to 1, fading between the two.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Mix {
    from: f32,
    to: f32,
    start: f64,
    fade: Fade,
}

impl Mix {
    /// Shows `value`, without fading.
    pub(super) fn at(value: f32) -> Mix {
        Mix {
            from: value,
            to: value,
            start: 0.0,
            fade: Fade::default(),
        }
    }

    pub(super) fn value_at(&self, now: f64) -> f32 {
        let elapsed = now - self.start;
        if self.fade.duration <= 0.0 || elapsed >= self.fade.duration {
            return self.to;
        }
        let mut t = (elapsed / self.fade.duration).max(0.0) as f32;
        if let Some(curve) = &self.fade.easing {
            t = curve.progress(t);
        }
        self.from + (self.to - self.from) * t
    }

    pub(super) fn is_running(&self, now: f64) -> bool {
        self.from != self.to && now - self.start < self.fade.duration
    }

    /// Fades from what is shown at `now` to `to`.
    pub(super) fn go(&mut self, to: f32, fade: Fade, now: f64) {
        *self = Mix {
            from: self.value_at(now),
            to,
            start: now,
            fade,
        };
    }
}

/// Values to show, and the transitions to and from them.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Look {
    pub values: LookValues,
    pub enter: Fade,
    pub exit: Fade,
}

/// The properties a look may set.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct LookValues {
    pub opacity: Option<f32>,
    pub background_color: Option<Color>,
    pub text_color: Option<Color>,
    pub transform: Option<Transform>,
    pub shadow: Option<Shadow>,
}

/// A transition into or out of a look.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Fade {
    pub duration: f64,
    pub easing: Option<CubicBezier>,
}

impl Looks {
    /// The looks a `SetLooks` gives the layer `layer_id`, validated.
    pub fn from_message(op: &v1::SetLooks) -> Result<Option<Looks>, Error> {
        let look = |message: &Option<v1::Look>| {
            message
                .as_ref()
                .map(|look| Look::from_message(op.layer_id, look))
                .transpose()
        };
        let looks = Looks {
            hover: look(&op.hover)?,
            pressed: look(&op.pressed)?,
            ..Looks::default()
        };
        Ok((looks.hover.is_some() || looks.pressed.is_some()).then_some(looks))
    }
}

impl LookValues {
    /// The properties of `properties` that a look, or a gesture binding,
    /// may set, validated; any other property set there is an error for
    /// layer `layer_id`.
    pub fn from_message(
        layer_id: u32,
        properties: Option<&v1::LayerProperties>,
    ) -> Result<LookValues, Error> {
        let properties = Properties::from_message(properties)?;
        let Properties {
            opacity,
            background_color,
            text_color,
            transform,
            shadow,
            ..
        } = properties;
        // Whatever is left is a property a look may not set.
        let rest = Properties {
            opacity: None,
            background_color: None,
            text_color: None,
            transform: None,
            shadow: None,
            ..properties
        };
        if !rest.is_empty() {
            return Err(Error::NotALookProperty(layer_id, rest.first_name()));
        }
        Ok(LookValues {
            opacity,
            background_color,
            text_color,
            transform,
            shadow,
        })
    }

    /// Which properties are set, one flag each.
    pub fn present(&self) -> [bool; 5] {
        [
            self.opacity.is_some(),
            self.background_color.is_some(),
            self.text_color.is_some(),
            self.transform.is_some(),
            self.shadow.is_some(),
        ]
    }
}

impl Look {
    fn from_message(layer_id: u32, look: &v1::Look) -> Result<Look, Error> {
        let values = LookValues::from_message(layer_id, look.properties.as_ref())?;
        let fade = |duration_ms: u32, easing: &Option<v1::CubicBezier>| {
            Ok::<_, Error>(Fade {
                duration: f64::from(duration_ms),
                easing: easing.as_ref().map(CubicBezier::try_from).transpose()?,
            })
        };
        Ok(Look {
            values,
            enter: fade(look.enter_ms, &look.enter_easing)?,
            exit: fade(look.exit_ms, &look.exit_easing)?,
        })
    }
}

impl Looks {
    pub fn is_running(&self, now: f64) -> bool {
        self.hover_mix.is_running(now) || self.pressed_mix.is_running(now)
    }

    /// Keeps how far the looks of `old` were shown.
    pub fn keep_mixes(&mut self, old: &Looks) {
        self.hover_mix = old.hover_mix;
        self.pressed_mix = old.pressed_mix;
    }
}

impl Layer {
    /// `value`, the layer's own displayed value, with its looks on top, as
    /// far as each is shown at `now`.
    pub(super) fn with_looks<T: Lerp>(
        &self,
        value: T,
        pick: impl Fn(&LookValues) -> Option<T>,
        now: f64,
    ) -> T {
        let Some(looks) = &self.looks else {
            return value;
        };
        let mut value = value;
        for (look, mix) in [
            (&looks.hover, &looks.hover_mix),
            (&looks.pressed, &looks.pressed_mix),
        ] {
            let Some(target) = look.as_ref().and_then(|look| pick(&look.values)) else {
                continue;
            };
            let shown = mix.value_at(now);
            if shown > 0.0 {
                value = value.lerp(target, shown).valid();
            }
        }
        value
    }
}

impl Scene {
    /// Follows a pointer event at `now`, at `position` in logical pixels,
    /// with `layer` the layer under the pointer as [`Scene::hit_test`]
    /// found it: starts showing or hiding looks, and drags gesture values,
    /// whose changes [`Scene::take_gesture_events`] then returns. Returns
    /// whether anything displayed changed, so that the scene must be drawn
    /// again.
    pub fn pointer(
        &mut self,
        phase: PointerPhase,
        pointer_id: u32,
        layer: Option<u32>,
        position: (f32, f32),
        now: f64,
    ) -> bool {
        let dragged = self.drag(phase, pointer_id, layer, position, now);
        let pointers = &mut self.pointers.pointers;
        match phase {
            PointerPhase::Down => {
                pointers.insert(
                    pointer_id,
                    Pointer {
                        down_on: layer,
                        over: layer,
                    },
                );
            }
            PointerPhase::Move => pointers.entry(pointer_id).or_default().over = layer,
            // A mouse is still over what it released; a finger leaves
            // afterwards.
            PointerPhase::Up | PointerPhase::Cancel => {
                pointers.insert(
                    pointer_id,
                    Pointer {
                        down_on: None,
                        over: layer,
                    },
                );
            }
            PointerPhase::Leave => {
                pointers.remove(&pointer_id);
            }
        }
        self.update_looks(now) || dragged
    }

    /// Starts showing the looks whose state began, and hiding those whose
    /// state ended, as the pointers and the tree now are. Returns whether
    /// any did.
    pub(crate) fn update_looks(&mut self, now: f64) -> bool {
        let mut hovered = HashSet::new();
        let mut pressed = HashSet::new();
        for pointer in self.pointers.pointers.values() {
            let over = self.ancestors(pointer.over);
            match pointer.down_on {
                None => hovered.extend(
                    over.into_iter()
                        .filter(|id| self.has_look(*id, |looks| looks.hover.is_some())),
                ),
                Some(_) => {
                    let down_on = self.ancestors(pointer.down_on);
                    pressed.extend(down_on.into_iter().filter(|id| {
                        over.contains(id) && self.has_look(*id, |looks| looks.pressed.is_some())
                    }));
                }
            }
        }
        let mut changed = false;
        for (on, was, hover) in [
            (hovered, &mut self.pointers.hovered, true),
            (pressed, &mut self.pointers.pressed, false),
        ] {
            for &id in on.symmetric_difference(was) {
                let Some(looks) = self
                    .layers
                    .get_mut(&id)
                    .and_then(|layer| layer.looks.as_mut())
                else {
                    continue;
                };
                let begins = on.contains(&id);
                let (look, mix) = if hover {
                    (&looks.hover, &mut looks.hover_mix)
                } else {
                    (&looks.pressed, &mut looks.pressed_mix)
                };
                let fade = look.as_ref().map_or_else(Fade::default, |look| {
                    if begins { look.enter } else { look.exit }
                });
                mix.go(if begins { 1.0 } else { 0.0 }, fade, now);
                changed = true;
            }
            *was = on;
        }
        changed
    }

    fn has_look(&self, id: u32, which: impl Fn(&Looks) -> bool) -> bool {
        self.layers
            .get(&id)
            .and_then(|layer| layer.looks.as_deref())
            .is_some_and(which)
    }

    /// `id` and its ancestors.
    pub(super) fn ancestors(&self, id: Option<u32>) -> Vec<u32> {
        let mut ancestors = Vec::new();
        let mut next = id;
        while let Some(id) = next {
            let Some(layer) = self.layers.get(&id) else {
                break;
            };
            ancestors.push(id);
            next = layer.parent;
        }
        ancestors
    }
}
