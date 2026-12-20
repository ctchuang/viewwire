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
/// is brighter, for HDR displays.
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

/// Largest allowed shadow blur radius, in logical pixels.
pub const MAX_SHADOW_RADIUS: f32 = 1000.0;
/// Largest allowed diffuse, ambient, or specular strength of a light.
pub const MAX_LIGHT_STRENGTH: f32 = 10.0;

/// A drop shadow; see the `Shadow` message. The default is fully transparent,
/// which draws nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shadow {
    pub color: Color,
    pub offset: [f32; 2],
    /// Blur radius; the Gaussian's standard deviation is half of it.
    pub radius: f32,
}

impl TryFrom<&v1::Shadow> for Shadow {
    type Error = Error;

    fn try_from(shadow: &v1::Shadow) -> Result<Self, Error> {
        let radius = finite(shadow.radius, "shadow radius")?;
        if !(0.0..=MAX_SHADOW_RADIUS).contains(&radius) {
            return Err(Error::OutOfRange("shadow radius"));
        }
        Ok(Shadow {
            color: shadow
                .color
                .as_ref()
                .map(Color::try_from)
                .transpose()?
                .unwrap_or_default(),
            offset: [
                finite(shadow.offset_x, "shadow offset_x")?,
                finite(shadow.offset_y, "shadow offset_y")?,
            ],
            radius,
        })
    }
}

/// A directional light; see the `Light` message.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    /// Toward the light, in the coordinates of the layer holding it; never
    /// all zeros.
    pub direction: [f32; 3],
    pub diffuse: f32,
    pub ambient: f32,
    /// Strength of the highlight; 0 for none.
    pub specular: f32,
    /// Exponent of the highlight.
    pub shininess: f32,
    /// How bright the highlight gets, as a multiple of SDR white.
    pub highlight_brightness: f32,
}

impl Light {
    /// The defaults when the message leaves them out.
    pub const DEFAULT_DIFFUSE: f32 = 0.5;
    pub const DEFAULT_AMBIENT: f32 = 0.5;
    pub const DEFAULT_SPECULAR: f32 = 0.0;
    pub const DEFAULT_SHININESS: f32 = 32.0;
    pub const DEFAULT_HIGHLIGHT_BRIGHTNESS: f32 = 1.0;
}

/// Largest allowed highlight exponent.
pub const MAX_SHININESS: f32 = 1000.0;

/// Converts a `Light` message: `None` if its direction is all zeros, which
/// means no light.
pub(crate) fn light_from_message(light: &v1::Light) -> Result<Option<Light>, Error> {
    let direction = [
        finite(light.direction_x, "light direction_x")?,
        finite(light.direction_y, "light direction_y")?,
        finite(light.direction_z, "light direction_z")?,
    ];
    let strength = |value: Option<f32>, default: f32, what| -> Result<f32, Error> {
        let value = finite(value.unwrap_or(default), what)?;
        if (0.0..=MAX_LIGHT_STRENGTH).contains(&value) {
            Ok(value)
        } else {
            Err(Error::OutOfRange(what))
        }
    };
    let diffuse = strength(light.diffuse, Light::DEFAULT_DIFFUSE, "light diffuse")?;
    let ambient = strength(light.ambient, Light::DEFAULT_AMBIENT, "light ambient")?;
    let specular = strength(light.specular, Light::DEFAULT_SPECULAR, "light specular")?;
    let shininess = finite(
        light.shininess.unwrap_or(Light::DEFAULT_SHININESS),
        "light shininess",
    )?;
    if !(1.0..=MAX_SHININESS).contains(&shininess) {
        return Err(Error::OutOfRange("light shininess"));
    }
    let highlight_brightness = finite(
        light
            .highlight_brightness
            .unwrap_or(Light::DEFAULT_HIGHLIGHT_BRIGHTNESS),
        "light highlight_brightness",
    )?;
    if !(1.0..=MAX_COLOR_COMPONENT).contains(&highlight_brightness) {
        return Err(Error::OutOfRange("light highlight_brightness"));
    }
    if direction == [0.0; 3] {
        return Ok(None);
    }
    Ok(Some(Light {
        direction,
        diffuse,
        ambient,
        specular,
        shininess,
        highlight_brightness,
    }))
}

/// Most stops a gradient can have.
pub const MAX_GRADIENT_STOPS: usize = 8;

/// The geometry of a gradient, in fractions of the layer's frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GradientShape {
    Linear {
        start: [f32; 2],
        end: [f32; 2],
    },
    /// `radius` is never negative.
    Radial {
        center: [f32; 2],
        radius: [f32; 2],
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GradientStop {
    /// From 0 to 1.
    pub position: f32,
    pub color: Color,
}

/// A validated gradient with at least one stop; see the `Gradient` message.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gradient {
    pub shape: GradientShape,
    stops: [GradientStop; MAX_GRADIENT_STOPS],
    count: usize,
}

impl Gradient {
    /// The stops, at least one, with positions that do not decrease.
    pub fn stops(&self) -> &[GradientStop] {
        &self.stops[..self.count]
    }

    /// The same gradient with every stop's color changed by `f`.
    pub fn map_colors(mut self, f: impl Fn(Color) -> Color) -> Gradient {
        for stop in &mut self.stops[..self.count] {
            stop.color = f(stop.color);
        }
        self
    }

    /// Whether an animation can go between the two: the same kind of shape
    /// and the same number of stops.
    pub(crate) fn matches(&self, other: &Gradient) -> bool {
        let same_kind = matches!(
            (self.shape, other.shape),
            (GradientShape::Linear { .. }, GradientShape::Linear { .. })
                | (GradientShape::Radial { .. }, GradientShape::Radial { .. })
        );
        same_kind && self.count == other.count
    }
}

/// An effect on the image of a layer's subtree; see the `SubtreeEffect`
/// message.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SubtreeEffect {
    Lens(Lens),
}

impl SubtreeEffect {
    /// Whether an animation can go between the two: the same kind.
    pub(crate) fn matches(&self, other: &SubtreeEffect) -> bool {
        match (self, other) {
            (SubtreeEffect::Lens(_), SubtreeEffect::Lens(_)) => true,
        }
    }
}

/// A convex lens; see the `LensEffect` message.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lens {
    /// From 0 to [`MAX_LENS_STRENGTH`].
    pub strength: f32,
    /// The ellipse's radii, in fractions of the frame, from 0 to 1.
    pub radius: [f32; 2],
}

impl Lens {
    pub const DEFAULT_RADIUS: f32 = 0.5;
}

/// The strongest lens: it magnifies ten times at its center.
pub const MAX_LENS_STRENGTH: f32 = 0.9;

/// Converts a `SubtreeEffect` message: `None` if it has no kind, which means
/// no effect.
pub(crate) fn effect_from_message(
    effect: &v1::SubtreeEffect,
) -> Result<Option<SubtreeEffect>, Error> {
    use v1::subtree_effect::Kind;
    let Some(kind) = &effect.kind else {
        return Ok(None);
    };
    Ok(Some(match kind {
        Kind::Lens(lens) => {
            let strength = finite(lens.strength, "lens strength")?;
            if !(0.0..=MAX_LENS_STRENGTH).contains(&strength) {
                return Err(Error::OutOfRange("lens strength"));
            }
            let radius = |value: Option<f32>| -> Result<f32, Error> {
                let value = finite(value.unwrap_or(Lens::DEFAULT_RADIUS), "lens radius")?;
                if (0.0..=1.0).contains(&value) {
                    Ok(value)
                } else {
                    Err(Error::OutOfRange("lens radius"))
                }
            };
            SubtreeEffect::Lens(Lens {
                strength,
                radius: [radius(lens.radius_x)?, radius(lens.radius_y)?],
            })
        }
    }))
}

/// Converts a `Gradient` message: `None` if it has no stops, which means no
/// gradient.
pub(crate) fn gradient_from_message(gradient: &v1::Gradient) -> Result<Option<Gradient>, Error> {
    use v1::gradient::Shape;
    if gradient.stops.len() > MAX_GRADIENT_STOPS {
        return Err(Error::OutOfRange("gradient stops"));
    }
    if gradient.stops.is_empty() {
        return Ok(None);
    }
    let point = |x: f32, y: f32, what| -> Result<[f32; 2], Error> {
        Ok([finite(x, what)?, finite(y, what)?])
    };
    let shape = match &gradient.shape {
        Some(Shape::Linear(linear)) => GradientShape::Linear {
            start: point(linear.start_x, linear.start_y, "gradient start")?,
            end: point(linear.end_x, linear.end_y, "gradient end")?,
        },
        Some(Shape::Radial(radial)) => {
            let radius = point(radial.radius_x, radial.radius_y, "gradient radius")?;
            if radius[0] < 0.0 || radius[1] < 0.0 {
                return Err(Error::OutOfRange("gradient radius"));
            }
            GradientShape::Radial {
                center: point(radial.center_x, radial.center_y, "gradient center")?,
                radius,
            }
        }
        None => return Err(Error::OutOfRange("gradient shape")),
    };
    let mut stops = [GradientStop::default(); MAX_GRADIENT_STOPS];
    let mut previous = 0.0;
    for (stop, message) in stops.iter_mut().zip(&gradient.stops) {
        let position = unit(message.position, "gradient stop position")?;
        if position < previous {
            return Err(Error::OutOfRange("gradient stop position"));
        }
        previous = position;
        *stop = GradientStop {
            position,
            color: message
                .color
                .as_ref()
                .map(Color::try_from)
                .transpose()?
                .unwrap_or_default(),
        };
    }
    Ok(Some(Gradient {
        shape,
        stops,
        count: gradient.stops.len(),
    }))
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

    /// The value with each component clamped to its valid range. An easing
    /// curve can overshoot, and a timeline can pass through any values the
    /// app chose, so an interpolated value may leave the range that the
    /// value's message is validated against.
    fn valid(self) -> Self;
}

impl Lerp for f32 {
    fn lerp(self, to: Self, t: f32) -> Self {
        self + (to - self) * t
    }

    /// A bare number, an opacity or a corner radius, has no range of its
    /// own: where it is used, it is clamped to the range of what it is.
    fn valid(self) -> Self {
        self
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

    fn valid(self) -> Self {
        Rect {
            width: self.width.max(0.0),
            height: self.height.max(0.0),
            ..self
        }
    }
}

impl<const N: usize> Lerp for [f32; N] {
    fn lerp(self, to: Self, t: f32) -> Self {
        std::array::from_fn(|i| self[i].lerp(to[i], t))
    }

    fn valid(self) -> Self {
        self
    }
}

impl Lerp for Transform {
    fn lerp(self, to: Self, t: f32) -> Self {
        Transform {
            translate: self.translate.lerp(to.translate, t),
            rotate: self.rotate.lerp(to.rotate, t),
            scale: self.scale.lerp(to.scale, t),
            anchor: self.anchor.lerp(to.anchor, t),
        }
    }

    /// Every finite component is valid.
    fn valid(self) -> Self {
        self
    }
}

impl Lerp for Shadow {
    fn lerp(self, to: Self, t: f32) -> Self {
        Shadow {
            color: self.color.lerp(to.color, t),
            offset: self.offset.lerp(to.offset, t),
            radius: self.radius.lerp(to.radius, t),
        }
    }

    fn valid(self) -> Self {
        Shadow {
            color: self.color.valid(),
            offset: self.offset,
            radius: self.radius.clamp(0.0, MAX_SHADOW_RADIUS),
        }
    }
}

impl Lerp for Light {
    fn lerp(self, to: Self, t: f32) -> Self {
        Light {
            direction: self.direction.lerp(to.direction, t),
            diffuse: self.diffuse.lerp(to.diffuse, t),
            ambient: self.ambient.lerp(to.ambient, t),
            specular: self.specular.lerp(to.specular, t),
            shininess: self.shininess.lerp(to.shininess, t),
            highlight_brightness: self.highlight_brightness.lerp(to.highlight_brightness, t),
        }
    }

    fn valid(self) -> Self {
        let strength = |value: f32| value.clamp(0.0, MAX_LIGHT_STRENGTH);
        Light {
            direction: self.direction,
            diffuse: strength(self.diffuse),
            ambient: strength(self.ambient),
            specular: strength(self.specular),
            shininess: self.shininess.clamp(1.0, MAX_SHININESS),
            highlight_brightness: self.highlight_brightness.clamp(1.0, MAX_COLOR_COMPONENT),
        }
    }
}

impl Lerp for Perspective {
    fn lerp(self, to: Self, t: f32) -> Self {
        let reciprocal = self.reciprocal().lerp(to.reciprocal(), t);
        Perspective(if reciprocal == 0.0 {
            0.0
        } else {
            1.0 / reciprocal
        })
    }

    /// Past no perspective, the reciprocal turns negative: there is still
    /// none.
    fn valid(self) -> Self {
        Perspective(self.0.max(0.0))
    }
}

impl Lerp for GradientShape {
    fn lerp(self, to: Self, t: f32) -> Self {
        match (self, to) {
            (
                GradientShape::Linear { start, end },
                GradientShape::Linear {
                    start: to_start,
                    end: to_end,
                },
            ) => GradientShape::Linear {
                start: start.lerp(to_start, t),
                end: end.lerp(to_end, t),
            },
            (
                GradientShape::Radial { center, radius },
                GradientShape::Radial {
                    center: to_center,
                    radius: to_radius,
                },
            ) => GradientShape::Radial {
                center: center.lerp(to_center, t),
                radius: radius.lerp(to_radius, t),
            },
            // Animations between different shapes are rejected when they
            // are applied.
            _ => to,
        }
    }

    fn valid(self) -> Self {
        match self {
            GradientShape::Radial { center, radius } => GradientShape::Radial {
                center,
                radius: radius.map(|r| r.max(0.0)),
            },
            linear => linear,
        }
    }
}

impl Lerp for Gradient {
    fn lerp(self, to: Self, t: f32) -> Self {
        let mut stops = to.stops;
        for (stop, from) in stops.iter_mut().zip(self.stops).take(to.count) {
            *stop = GradientStop {
                position: from.position.lerp(stop.position, t),
                color: from.color.lerp(stop.color, t),
            };
        }
        Gradient {
            shape: self.shape.lerp(to.shape, t),
            stops,
            count: to.count,
        }
    }

    fn valid(mut self) -> Self {
        let mut previous = 0.0;
        for stop in &mut self.stops[..self.count] {
            stop.position = stop.position.clamp(previous, 1.0);
            previous = stop.position;
            stop.color = stop.color.valid();
        }
        self.shape = self.shape.valid();
        self
    }
}

impl Lerp for SubtreeEffect {
    fn lerp(self, to: Self, t: f32) -> Self {
        match (self, to) {
            (SubtreeEffect::Lens(from), SubtreeEffect::Lens(to)) => SubtreeEffect::Lens(Lens {
                strength: from.strength.lerp(to.strength, t),
                radius: from.radius.lerp(to.radius, t),
            }),
        }
    }

    fn valid(self) -> Self {
        match self {
            SubtreeEffect::Lens(lens) => SubtreeEffect::Lens(Lens {
                strength: lens.strength.clamp(0.0, MAX_LENS_STRENGTH),
                radius: lens.radius.map(|r| r.clamp(0.0, 1.0)),
            }),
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

    fn valid(self) -> Self {
        let component = |value: f32| value.clamp(0.0, MAX_COLOR_COMPONENT);
        Color {
            red: component(self.red),
            green: component(self.green),
            blue: component(self.blue),
            alpha: self.alpha.clamp(0.0, 1.0),
        }
    }
}

/// Longest allowed image path, in bytes.
pub const MAX_IMAGE_URL_BYTES: usize = 2048;

/// Validates an `Image` message: its path on the session's origin, or `None`
/// for an empty one, which removes the image. The path is shared because the
/// draw list refers to it.
pub(crate) fn image_from_message(image: &v1::Image) -> Result<Option<Rc<str>>, Error> {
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
    Ok(Some(Rc::from(url)))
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
    pub background_image: Option<Option<Rc<str>>>,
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
        })
    }

    /// Which properties are set, one flag each, for comparing the sets of
    /// properties that two messages set.
    pub fn present(&self) -> [bool; 15] {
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

    fn color(red: f32, green: f32, blue: f32, alpha: f32) -> v1::Color {
        v1::Color {
            red,
            green,
            blue,
            alpha,
        }
    }

    #[test]
    fn accepts_colors_brighter_than_sdr_white() {
        let bright = color(4.0, MAX_COLOR_COMPONENT, 1.0, 1.0);
        assert_eq!(
            Color::try_from(&bright).map(|c| (c.red, c.green)),
            Ok((4.0, 16.0))
        );
    }

    #[test]
    fn rejects_color_components_out_of_range() {
        let cases = [
            (color(16.5, 0.0, 0.0, 1.0), "red"),
            (color(0.0, -0.1, 0.0, 1.0), "green"),
            (color(0.0, 0.0, 0.0, 1.5), "alpha"),
        ];
        for (color, what) in cases {
            assert_eq!(Color::try_from(&color), Err(Error::OutOfRange(what)));
        }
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
    fn transform_defaults_to_identity_components() {
        assert_eq!(
            Transform::try_from(&v1::Transform::default()),
            Ok(Transform::default())
        );
        let nan = v1::Transform {
            rotate_y: f32::NAN,
            ..Default::default()
        };
        assert_eq!(Transform::try_from(&nan), Err(Error::NonFinite("rotate_y")));
    }

    #[test]
    fn validates_shadows() {
        let shadow = |radius| v1::Shadow {
            radius,
            ..Default::default()
        };
        assert_eq!(Shadow::try_from(&shadow(0.0)), Ok(Shadow::default()));
        assert_eq!(
            Shadow::try_from(&shadow(-1.0)),
            Err(Error::OutOfRange("shadow radius"))
        );
        assert_eq!(
            Shadow::try_from(&shadow(f32::INFINITY)),
            Err(Error::NonFinite("shadow radius"))
        );
    }

    #[test]
    fn zero_direction_means_no_light() {
        assert_eq!(light_from_message(&v1::Light::default()), Ok(None));
        let light = v1::Light {
            direction_z: 1.0,
            ..Default::default()
        };
        assert_eq!(
            light_from_message(&light),
            Ok(Some(Light {
                direction: [0.0, 0.0, 1.0],
                diffuse: 0.5,
                ambient: 0.5,
                specular: 0.0,
                shininess: 32.0,
                highlight_brightness: 1.0,
            }))
        );
        let too_bright = v1::Light {
            diffuse: Some(11.0),
            ..light
        };
        assert_eq!(
            light_from_message(&too_bright),
            Err(Error::OutOfRange("light diffuse"))
        );
        let too_glossy = v1::Light {
            specular: Some(-0.1),
            ..light
        };
        assert_eq!(
            light_from_message(&too_glossy),
            Err(Error::OutOfRange("light specular"))
        );
        let too_dull = v1::Light {
            shininess: Some(0.5),
            ..light
        };
        assert_eq!(
            light_from_message(&too_dull),
            Err(Error::OutOfRange("light shininess"))
        );
        for brightness in [0.5, 16.5] {
            let out_of_range = v1::Light {
                highlight_brightness: Some(brightness),
                ..light
            };
            assert_eq!(
                light_from_message(&out_of_range),
                Err(Error::OutOfRange("light highlight_brightness"))
            );
        }
        let hdr = v1::Light {
            highlight_brightness: Some(4.0),
            ..light
        };
        assert_eq!(
            light_from_message(&hdr).map(|light| light.map(|l| l.highlight_brightness)),
            Ok(Some(4.0))
        );
    }

    #[test]
    fn perspective_interpolates_on_reciprocal() {
        let none = Perspective(0.0);
        let near = Perspective(500.0);
        assert!((none.lerp(near, 0.5).0 - 1000.0).abs() < 0.01);
        assert_eq!(none.lerp(near, 0.0), none);
        assert_eq!(
            Perspective::from_value(-1.0),
            Err(Error::OutOfRange("child_perspective"))
        );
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
