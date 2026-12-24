//! Validated value types, converted from their protocol messages.

use std::sync::Arc;

use viewwire_protocol::v1;

use crate::Error;

mod effects;
mod lerp;
mod text;

pub use effects::*;
pub(crate) use lerp::Lerp;
pub use text::*;

/// A rectangle in logical pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// An sRGB color with straight (non-premultiplied) alpha: red, green, and
/// blue in the range 0 to 16, above 1 for HDR, and alpha in the range 0 to
/// 1. The default is fully transparent.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Color {
    pub red: f32,
    pub green: f32,
    pub blue: f32,
    pub alpha: f32,
}

/// The largest magnitude of any number in a message. Far beyond any real
/// layout, and small enough that interpolating between two such numbers,
/// even with an easing curve that overshoots, never overflows.
pub const MAX_MAGNITUDE: f32 = 1e6;

/// Checks that `value` is finite and at most [`MAX_MAGNITUDE`] in magnitude.
pub(crate) fn finite(value: f32, what: &'static str) -> Result<f32, Error> {
    if !value.is_finite() {
        Err(Error::NonFinite(what))
    } else if value.abs() > MAX_MAGNITUDE {
        Err(Error::OutOfRange(what))
    } else {
        Ok(value)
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

/// The largest red, green, or blue component: 1 is SDR white, and above 1
/// is brighter, for HDR screens.
pub const MAX_COLOR_COMPONENT: f32 = 16.0;

fn color_component(value: f32, what: &'static str) -> Result<f32, Error> {
    if (0.0..=MAX_COLOR_COMPONENT).contains(&finite(value, what)?) {
        Ok(value)
    } else {
        Err(Error::OutOfRange(what))
    }
}

impl TryFrom<&v1::Color> for Color {
    type Error = Error;

    fn try_from(color: &v1::Color) -> Result<Self, Error> {
        Ok(Color {
            red: color_component(color.red, "red")?,
            green: color_component(color.green, "green")?,
            blue: color_component(color.blue, "blue")?,
            alpha: unit(color.alpha, "alpha")?,
        })
    }
}

/// A 3D transform in components; see the `Transform` message.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    pub translate: [f32; 3],
    /// Degrees about x, y, and z.
    pub rotate: [f32; 3],
    pub scale: [f32; 2],
    /// Fraction of the frame's width and height.
    pub anchor: [f32; 2],
}

impl Default for Transform {
    fn default() -> Self {
        Transform {
            translate: [0.0; 3],
            rotate: [0.0; 3],
            scale: [1.0; 2],
            anchor: [0.5; 2],
        }
    }
}

impl TryFrom<&v1::Transform> for Transform {
    type Error = Error;

    fn try_from(t: &v1::Transform) -> Result<Self, Error> {
        Ok(Transform {
            translate: [
                finite(t.translate_x, "translate_x")?,
                finite(t.translate_y, "translate_y")?,
                finite(t.translate_z, "translate_z")?,
            ],
            rotate: [
                finite(t.rotate_x, "rotate_x")?,
                finite(t.rotate_y, "rotate_y")?,
                finite(t.rotate_z, "rotate_z")?,
            ],
            scale: [
                finite(t.scale_x.unwrap_or(1.0), "scale_x")?,
                finite(t.scale_y.unwrap_or(1.0), "scale_y")?,
            ],
            anchor: [
                finite(t.anchor_x.unwrap_or(0.5), "anchor_x")?,
                finite(t.anchor_y.unwrap_or(0.5), "anchor_y")?,
            ],
        })
    }
}

/// The distance of the eye for a layer's children; 0 means none.
/// Interpolated on its reciprocal, so that 0 behaves as infinitely far.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Perspective(pub f32);

impl Perspective {
    fn from_value(distance: f32) -> Result<Self, Error> {
        if finite(distance, "child_perspective")? < 0.0 {
            return Err(Error::OutOfRange("child_perspective"));
        }
        Ok(Perspective(distance))
    }

    fn reciprocal(self) -> f32 {
        if self.0 == 0.0 { 0.0 } else { 1.0 / self.0 }
    }
}

/// How a layer's own content is combined with what is beneath it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BlendMode {
    #[default]
    Normal,
    /// Premultiplied colors are added, as light adds up.
    Add,
}

impl BlendMode {
    fn from_value(value: i32) -> BlendMode {
        // Unknown values, from a newer protocol version, fall back to the
        // default.
        match v1::BlendMode::try_from(value) {
            Ok(v1::BlendMode::Add) => BlendMode::Add,
            _ => BlendMode::Normal,
        }
    }
}

/// Longest allowed image path, in bytes.
pub const MAX_IMAGE_URL_BYTES: usize = 2048;

/// Validates an `Image` message: its path on the session's origin, or `None`
/// for an empty one, which removes the image. The path is shared because the
/// draw list refers to it.
pub(crate) fn image_from_message(image: &v1::Image) -> Result<Option<Arc<str>>, Error> {
    let url = image.url.as_str();
    if url.is_empty() {
        return Ok(None);
    }
    // A single leading slash keeps the path on the session's origin: "//"
    // would start another host's address.
    let on_origin = url.starts_with('/') && !url.starts_with("//");
    let allowed = |c: char| c.is_ascii_graphic() && c != '\\';
    if !on_origin || url.len() > MAX_IMAGE_URL_BYTES || !url.chars().all(allowed) {
        return Err(Error::InvalidImageUrl);
    }
    Ok(Some(Arc::from(url)))
}

/// A validated `LayerProperties` message: each field is present only if the
/// message set it.
#[derive(Clone, Debug, Default)]
pub(crate) struct Properties {
    pub frame: Option<Rect>,
    pub opacity: Option<f32>,
    pub background_color: Option<Color>,
    /// `Some(None)` removes the text.
    pub text: Option<Option<Arc<Text>>>,
    pub text_color: Option<Color>,
    pub transform: Option<Transform>,
    pub child_perspective: Option<Perspective>,
    pub backface_visible: Option<bool>,
    pub shadow: Option<Shadow>,
    /// `Some(None)` removes the light.
    pub child_light: Option<Option<Light>>,
    pub corner_radius: Option<f32>,
    /// `Some(None)` removes the gradient.
    pub background_gradient: Option<Option<Gradient>>,
    pub blend_mode: Option<BlendMode>,
    /// `Some(None)` removes the effect.
    pub subtree_effect: Option<Option<SubtreeEffect>>,
    /// The image's path; `Some(None)` removes the image.
    pub background_image: Option<Option<Arc<str>>>,
    pub pointer_transparent: Option<bool>,
    pub clips_children: Option<bool>,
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
            transform: message
                .transform
                .as_ref()
                .map(Transform::try_from)
                .transpose()?,
            child_perspective: message
                .child_perspective
                .map(Perspective::from_value)
                .transpose()?,
            backface_visible: message.backface_visible,
            shadow: message.shadow.as_ref().map(Shadow::try_from).transpose()?,
            child_light: message
                .child_light
                .as_ref()
                .map(light_from_message)
                .transpose()?,
            corner_radius: message
                .corner_radius
                .map(|radius| {
                    if finite(radius, "corner_radius")? < 0.0 {
                        return Err(Error::OutOfRange("corner_radius"));
                    }
                    Ok(radius)
                })
                .transpose()?,
            background_gradient: message
                .background_gradient
                .as_ref()
                .map(gradient_from_message)
                .transpose()?,
            blend_mode: message.blend_mode.map(BlendMode::from_value),
            subtree_effect: message
                .subtree_effect
                .as_ref()
                .map(effect_from_message)
                .transpose()?,
            background_image: message
                .background_image
                .as_ref()
                .map(image_from_message)
                .transpose()?,
            pointer_transparent: message.pointer_transparent,
            clips_children: message.clips_children,
        })
    }

    /// The name of the first property that is set, in the order of
    /// [`Properties::present`], or an empty string if none is.
    pub fn first_name(&self) -> &'static str {
        const NAMES: [&str; 17] = [
            "frame",
            "opacity",
            "background_color",
            "text",
            "text_color",
            "transform",
            "child_perspective",
            "backface_visible",
            "shadow",
            "child_light",
            "corner_radius",
            "background_gradient",
            "blend_mode",
            "subtree_effect",
            "background_image",
            "pointer_transparent",
            "clips_children",
        ];
        self.present()
            .iter()
            .position(|&set| set)
            .map_or("", |index| NAMES[index])
    }

    /// Which properties are set, one flag each, for comparing the sets of
    /// properties that two messages set.
    pub fn present(&self) -> [bool; 17] {
        [
            self.frame.is_some(),
            self.opacity.is_some(),
            self.background_color.is_some(),
            self.text.is_some(),
            self.text_color.is_some(),
            self.transform.is_some(),
            self.child_perspective.is_some(),
            self.backface_visible.is_some(),
            self.shadow.is_some(),
            self.child_light.is_some(),
            self.corner_radius.is_some(),
            self.background_gradient.is_some(),
            self.blend_mode.is_some(),
            self.subtree_effect.is_some(),
            self.background_image.is_some(),
            self.pointer_transparent.is_some(),
            self.clips_children.is_some(),
        ]
    }

    pub fn is_empty(&self) -> bool {
        self.frame.is_none()
            && self.opacity.is_none()
            && self.background_color.is_none()
            && self.text.is_none()
            && self.text_color.is_none()
            && self.transform.is_none()
            && self.child_perspective.is_none()
            && self.backface_visible.is_none()
            && self.shadow.is_none()
            && self.child_light.is_none()
            && self.corner_radius.is_none()
            && self.background_gradient.is_none()
            && self.blend_mode.is_none()
            && self.subtree_effect.is_none()
            && self.background_image.is_none()
            && self.pointer_transparent.is_none()
            && self.clips_children.is_none()
    }
}

#[cfg(test)]
mod tests;
