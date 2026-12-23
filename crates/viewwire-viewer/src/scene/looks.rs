//! A layer's hover and pressed looks: values the viewer shows on top of the
//! layer's own while a pointer is over it or pressing it.

use viewwire_protocol::v1;

use crate::value::{Properties, Shadow, Transform};
use crate::{Color, CubicBezier, Error};

/// The looks of one layer, and how far each is shown.
#[derive(Clone, Debug, Default)]
pub(crate) struct Looks {
    pub hover: Option<Look>,
    pub pressed: Option<Look>,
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
        };
        Ok((looks.hover.is_some() || looks.pressed.is_some()).then_some(looks))
    }
}

impl Look {
    fn from_message(layer_id: u32, look: &v1::Look) -> Result<Look, Error> {
        let properties = Properties::from_message(look.properties.as_ref())?;
        let Properties {
            opacity,
            background_color,
            text_color,
            transform,
            shadow,
            ..
        } = properties;
        let values = LookValues {
            opacity,
            background_color,
            text_color,
            transform,
            shadow,
        };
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
