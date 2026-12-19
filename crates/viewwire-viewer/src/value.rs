//! Validated value types, converted from their protocol messages.

use std::rc::Rc;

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

/// Longest allowed text content, in UTF-8 bytes.
pub const MAX_TEXT_BYTES: usize = 4096;
/// Longest allowed font family name, in bytes.
pub const MAX_FAMILY_BYTES: usize = 64;
/// Largest allowed font size, in logical pixels.
pub const MAX_FONT_SIZE: f32 = 1024.0;

/// Horizontal placement of text in its frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum HorizontalAlignment {
    #[default]
    Left,
    Center,
    Right,
}

/// Vertical placement of the text's line box in its frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum VerticalAlignment {
    #[default]
    Middle,
    Top,
    Bottom,
}

/// A validated font request.
#[derive(Clone, Debug, PartialEq)]
pub struct Font {
    /// A family name or a generic family; never empty. Contains only ASCII
    /// letters, digits, spaces, and hyphens.
    pub family: String,
    /// Em size in logical pixels, greater than 0.
    pub size: f32,
    /// 1 to 1000.
    pub weight: u32,
    pub italic: bool,
}

impl Default for Font {
    fn default() -> Self {
        Font {
            family: "sans-serif".to_owned(),
            size: 16.0,
            weight: 400,
            italic: false,
        }
    }
}

impl TryFrom<&v1::Font> for Font {
    type Error = Error;

    fn try_from(font: &v1::Font) -> Result<Self, Error> {
        let family = if font.family.is_empty() {
            "sans-serif".to_owned()
        } else {
            let allowed = |c: char| c.is_ascii_alphanumeric() || c == ' ' || c == '-';
            if font.family.len() > MAX_FAMILY_BYTES || !font.family.chars().all(allowed) {
                return Err(Error::InvalidFontFamily);
            }
            font.family.clone()
        };
        let size = finite(font.size, "font size")?;
        let size = if size == 0.0 { 16.0 } else { size };
        if !(size > 0.0 && size <= MAX_FONT_SIZE) {
            return Err(Error::OutOfRange("font size"));
        }
        let weight = match font.weight {
            0 => 400,
            1..=1000 => font.weight,
            _ => return Err(Error::OutOfRange("font weight")),
        };
        Ok(Font {
            family,
            size,
            weight,
            italic: font.italic,
        })
    }
}

/// Validated text content of a layer. Never empty: a layer without text has
/// no `Text` at all.
#[derive(Clone, Debug, PartialEq)]
pub struct Text {
    pub content: String,
    pub font: Font,
    pub horizontal_alignment: HorizontalAlignment,
    pub vertical_alignment: VerticalAlignment,
}

/// Converts a `Text` message: `None` if it has no content, which removes
/// the text. The result is shared because the draw list refers to it.
pub(crate) fn text_from_message(text: &v1::Text) -> Result<Option<Rc<Text>>, Error> {
    if text.content.len() > MAX_TEXT_BYTES {
        return Err(Error::OutOfRange("text length"));
    }
    if text.content.is_empty() {
        return Ok(None);
    }
    let font = text.font.as_ref().map(Font::try_from).transpose()?;
    // Unknown alignment values, from a newer protocol version, fall back to
    // the default.
    let horizontal_alignment = match v1::HorizontalAlignment::try_from(text.horizontal_alignment) {
        Ok(v1::HorizontalAlignment::Center) => HorizontalAlignment::Center,
        Ok(v1::HorizontalAlignment::Right) => HorizontalAlignment::Right,
        _ => HorizontalAlignment::Left,
    };
    let vertical_alignment = match v1::VerticalAlignment::try_from(text.vertical_alignment) {
        Ok(v1::VerticalAlignment::Top) => VerticalAlignment::Top,
        Ok(v1::VerticalAlignment::Bottom) => VerticalAlignment::Bottom,
        _ => VerticalAlignment::Middle,
    };
    Ok(Some(Rc::new(Text {
        content: text.content.clone(),
        font: font.unwrap_or_default(),
        horizontal_alignment,
        vertical_alignment,
    })))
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
#[derive(Clone, Debug, Default)]
pub(crate) struct Properties {
    pub frame: Option<Rect>,
    pub opacity: Option<f32>,
    pub background_color: Option<Color>,
    /// `Some(None)` removes the text.
    pub text: Option<Option<Rc<Text>>>,
    pub text_color: Option<Color>,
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
            text: message.text.as_ref().map(text_from_message).transpose()?,
            text_color: message
                .text_color
                .as_ref()
                .map(Color::try_from)
                .transpose()?,
        })
    }

    pub fn is_empty(&self) -> bool {
        self.frame.is_none()
            && self.opacity.is_none()
            && self.background_color.is_none()
            && self.text.is_none()
            && self.text_color.is_none()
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

    fn text(content: &str, font: Option<v1::Font>) -> v1::Text {
        v1::Text {
            content: content.to_owned(),
            font,
            horizontal_alignment: 0,
            vertical_alignment: 0,
        }
    }

    #[test]
    fn empty_text_means_no_text() {
        assert_eq!(text_from_message(&text("", None)), Ok(None));
    }

    #[test]
    fn fills_in_font_defaults() {
        let font = v1::Font::default();
        let converted = text_from_message(&text("hi", Some(font))).unwrap().unwrap();
        assert_eq!(converted.font, Font::default());
    }

    #[test]
    fn rejects_unsafe_family_names() {
        for family in ["Inter\"", "a;b", "x\u{0}", &"a".repeat(65)] {
            let font = v1::Font {
                family: family.to_owned(),
                ..Default::default()
            };
            assert_eq!(
                Font::try_from(&font),
                Err(Error::InvalidFontFamily),
                "{family}"
            );
        }
        let font = v1::Font {
            family: "Noto Sans-TC 2".to_owned(),
            ..Default::default()
        };
        assert!(Font::try_from(&font).is_ok());
    }

    #[test]
    fn rejects_bad_sizes_weights_and_lengths() {
        let font = |size, weight| v1::Font {
            size,
            weight,
            ..Default::default()
        };
        assert_eq!(
            Font::try_from(&font(-1.0, 0)),
            Err(Error::OutOfRange("font size"))
        );
        assert_eq!(
            Font::try_from(&font(2000.0, 0)),
            Err(Error::OutOfRange("font size"))
        );
        assert_eq!(
            Font::try_from(&font(f32::NAN, 0)),
            Err(Error::NonFinite("font size"))
        );
        assert_eq!(
            Font::try_from(&font(12.0, 1001)),
            Err(Error::OutOfRange("font weight"))
        );
        let long = "x".repeat(MAX_TEXT_BYTES + 1);
        assert_eq!(
            text_from_message(&text(&long, None)),
            Err(Error::OutOfRange("text length"))
        );
    }

    #[test]
    fn unknown_alignment_falls_back_to_default() {
        let message = v1::Text {
            horizontal_alignment: 99,
            vertical_alignment: 99,
            ..text("hi", None)
        };
        let converted = text_from_message(&message).unwrap().unwrap();
        assert_eq!(converted.horizontal_alignment, HorizontalAlignment::Left);
        assert_eq!(converted.vertical_alignment, VerticalAlignment::Middle);
    }
}
