//! Validated value types, converted from their protocol messages.

use viewwire_protocol::v1;

use crate::Error;

/// A rectangle in logical pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// An sRGB color with straight (non-premultiplied) alpha, each component in
/// the range 0 to 1. The default is fully transparent.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Color {
    pub red: f32,
    pub green: f32,
    pub blue: f32,
    pub alpha: f32,
}

pub(crate) fn finite(value: f32, what: &'static str) -> Result<f32, Error> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(Error::NonFinite(what))
    }
}

pub(crate) fn unit(value: f32, what: &'static str) -> Result<f32, Error> {
    if (0.0..=1.0).contains(&finite(value, what)?) {
        Ok(value)
    } else {
        Err(Error::OutOfRange(what))
    }
}

impl TryFrom<&v1::Rect> for Rect {
    type Error = Error;

    fn try_from(rect: &v1::Rect) -> Result<Self, Error> {
        let width = finite(rect.width, "width")?;
        let height = finite(rect.height, "height")?;
        if width < 0.0 {
            return Err(Error::OutOfRange("width"));
        }
        if height < 0.0 {
            return Err(Error::OutOfRange("height"));
        }
        Ok(Rect {
            x: finite(rect.x, "x")?,
            y: finite(rect.y, "y")?,
            width,
            height,
        })
    }
}

impl TryFrom<&v1::Color> for Color {
    type Error = Error;

    fn try_from(color: &v1::Color) -> Result<Self, Error> {
        Ok(Color {
            red: unit(color.red, "red")?,
            green: unit(color.green, "green")?,
            blue: unit(color.blue, "blue")?,
            alpha: unit(color.alpha, "alpha")?,
        })
    }
}

/// Linear interpolation between two values of the same type.
pub(crate) trait Lerp: Copy {
    fn lerp(self, to: Self, t: f32) -> Self;
}

impl Lerp for f32 {
    fn lerp(self, to: Self, t: f32) -> Self {
        self + (to - self) * t
    }
}

impl Lerp for Rect {
    fn lerp(self, to: Self, t: f32) -> Self {
        Rect {
            x: self.x.lerp(to.x, t),
            y: self.y.lerp(to.y, t),
            width: self.width.lerp(to.width, t),
            height: self.height.lerp(to.height, t),
        }
    }
}

impl Lerp for Color {
    fn lerp(self, to: Self, t: f32) -> Self {
        Color {
            red: self.red.lerp(to.red, t),
            green: self.green.lerp(to.green, t),
            blue: self.blue.lerp(to.blue, t),
            alpha: self.alpha.lerp(to.alpha, t),
        }
    }
}

/// A validated `LayerProperties` message: each field is present only if the
/// message set it.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Properties {
    pub frame: Option<Rect>,
    pub opacity: Option<f32>,
    pub background_color: Option<Color>,
}

impl Properties {
    pub fn from_message(message: Option<&v1::LayerProperties>) -> Result<Self, Error> {
        let Some(message) = message else {
            return Ok(Properties::default());
        };
        Ok(Properties {
            frame: message.frame.as_ref().map(Rect::try_from).transpose()?,
            opacity: message.opacity.map(|o| unit(o, "opacity")).transpose()?,
            background_color: message
                .background_color
                .as_ref()
                .map(Color::try_from)
                .transpose()?,
        })
    }

    pub fn is_empty(&self) -> bool {
        self.frame.is_none() && self.opacity.is_none() && self.background_color.is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_negative_size_and_non_finite_values() {
        let negative = v1::Rect {
            x: 0.0,
            y: 0.0,
            width: -1.0,
            height: 1.0,
        };
        assert_eq!(Rect::try_from(&negative), Err(Error::OutOfRange("width")));

        let nan = v1::Rect {
            x: f32::NAN,
            y: 0.0,
            width: 1.0,
            height: 1.0,
        };
        assert_eq!(Rect::try_from(&nan), Err(Error::NonFinite("x")));
    }

    #[test]
    fn rejects_color_components_out_of_range() {
        let color = v1::Color {
            red: 1.5,
            green: 0.0,
            blue: 0.0,
            alpha: 1.0,
        };
        assert_eq!(Color::try_from(&color), Err(Error::OutOfRange("red")));
    }
}
