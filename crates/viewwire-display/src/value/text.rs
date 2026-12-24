//! Text and fonts.

use super::*;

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
pub(crate) fn text_from_message(text: &v1::Text) -> Result<Option<Arc<Text>>, Error> {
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
    Ok(Some(Arc::new(Text {
        content: text.content.clone(),
        font: font.unwrap_or_default(),
        horizontal_alignment,
        vertical_alignment,
    })))
}
