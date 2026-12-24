//! Shadows, lights, gradients, and subtree effects.

use super::*;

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
    pub(super) stops: [GradientStop; MAX_GRADIENT_STOPS],
    pub(super) count: usize,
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
