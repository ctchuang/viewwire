//! Text content of a layer. The display lays the text out in the layer's
//! frame with its own fonts, so the app chooses a frame and an alignment
//! rather than measuring the text.

use viewwire_protocol::v1;

pub use viewwire_protocol::v1::{HorizontalAlignment, VerticalAlignment};

/// A font request. The display uses the closest font it has.
#[derive(Clone, Debug, PartialEq)]
pub struct Font {
    /// A family name, or `sans-serif`, `serif`, or `monospace`. Only ASCII
    /// letters, digits, spaces, and hyphens, at most 64 bytes.
    pub family: String,
    /// Em size in logical pixels, greater than 0 and at most 1024.
    pub size: f32,
    /// 1 to 1000; 400 is regular and 700 bold.
    pub weight: u32,
    pub italic: bool,
}

impl Font {
    /// A regular, upright font.
    pub fn new(family: &str, size: f32) -> Font {
        Font {
            family: family.to_owned(),
            size,
            weight: 400,
            italic: false,
        }
    }

    pub fn weight(mut self, weight: u32) -> Font {
        self.weight = weight;
        self
    }

    pub fn italic(mut self) -> Font {
        self.italic = true;
        self
    }
}

impl Default for Font {
    fn default() -> Self {
        Font::new("sans-serif", 16.0)
    }
}

/// A single line of text, placed in its layer's frame by alignment and
/// clipped to it. By default it is left-aligned and vertically centered.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Text {
    pub content: String,
    pub font: Font,
    pub horizontal_alignment: HorizontalAlignment,
    pub vertical_alignment: VerticalAlignment,
}

impl Text {
    pub fn new(content: &str) -> Text {
        Text {
            content: content.to_owned(),
            ..Text::default()
        }
    }

    pub fn font(mut self, font: Font) -> Text {
        self.font = font;
        self
    }

    pub fn align(mut self, horizontal: HorizontalAlignment) -> Text {
        self.horizontal_alignment = horizontal;
        self
    }

    pub fn align_vertically(mut self, vertical: VerticalAlignment) -> Text {
        self.vertical_alignment = vertical;
        self
    }

    pub(crate) fn into_message(self) -> v1::Text {
        v1::Text {
            content: self.content,
            font: Some(v1::Font {
                family: self.font.family,
                size: self.font.size,
                weight: self.font.weight,
                italic: self.font.italic,
            }),
            horizontal_alignment: self.horizontal_alignment.into(),
            vertical_alignment: self.vertical_alignment.into(),
        }
    }
}
