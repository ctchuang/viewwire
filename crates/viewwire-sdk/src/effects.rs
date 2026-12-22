//! Shadows, lights, and gradients.

use viewwire_protocol::v1;

use crate::Color;

/// A drop shadow: a blurred copy of the layer's frame drawn beneath it, in
/// the layer's own plane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    pub color: Color,
    /// Offset from the frame, in the layer's coordinates.
    pub offset: [f32; 2],
    /// Blur radius in logical pixels, 0 to 1000.
    pub radius: f32,
}

impl Shadow {
    pub fn new(color: Color, offset_x: f32, offset_y: f32, radius: f32) -> Shadow {
        Shadow {
            color,
            offset: [offset_x, offset_y],
            radius,
        }
    }

    pub(crate) fn to_message(self) -> v1::Shadow {
        v1::Shadow {
            color: Some(self.color),
            offset_x: self.offset[0],
            offset_y: self.offset[1],
            radius: self.radius,
        }
    }
}

/// A directional light for a layer's descendants. A lit layer's colors are
/// multiplied by `ambient + diffuse * cos(angle to the light)`, and a white
/// highlight of strength `specular` is added where the layer reflects the
/// light toward the eye.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    /// Toward the light, in the coordinates of the layer holding it, with z
    /// toward the viewer. All zeros is [`Light::NONE`].
    pub direction: [f32; 3],
    /// 0 to 10.
    pub diffuse: f32,
    /// 0 to 10.
    pub ambient: f32,
    /// 0 to 10; 0 for no highlight.
    pub specular: f32,
    /// 1 to 1000: higher values give a smaller, sharper highlight.
    pub shininess: f32,
    /// 1 to 16: how bright the highlight gets, as a multiple of SDR white,
    /// on HDR displays. SDR displays use 1.
    pub highlight_brightness: f32,
}

impl Light {
    /// No light: the layer passes on its ancestors' light.
    pub const NONE: Light = Light {
        direction: [0.0; 3],
        diffuse: 0.5,
        ambient: 0.5,
        specular: 0.0,
        shininess: 32.0,
        highlight_brightness: 1.0,
    };

    /// A light from `direction` with the default strengths, which keep the
    /// colors of a layer that faces the light.
    pub fn new(x: f32, y: f32, z: f32) -> Light {
        Light {
            direction: [x, y, z],
            ..Light::NONE
        }
    }

    pub fn diffuse(mut self, diffuse: f32) -> Light {
        self.diffuse = diffuse;
        self
    }

    pub fn ambient(mut self, ambient: f32) -> Light {
        self.ambient = ambient;
        self
    }

    /// Adds a highlight of strength `specular` and tightness `shininess`.
    pub fn specular(mut self, specular: f32, shininess: f32) -> Light {
        self.specular = specular;
        self.shininess = shininess;
        self
    }

    /// Lets the highlight get `brightness` times as bright as SDR white on
    /// HDR displays.
    pub fn highlight_brightness(mut self, brightness: f32) -> Light {
        self.highlight_brightness = brightness;
        self
    }

    pub(crate) fn to_message(self) -> v1::Light {
        let [direction_x, direction_y, direction_z] = self.direction;
        v1::Light {
            direction_x,
            direction_y,
            direction_z,
            diffuse: Some(self.diffuse),
            ambient: Some(self.ambient),
            specular: Some(self.specular),
            shininess: Some(self.shininess),
            highlight_brightness: Some(self.highlight_brightness),
        }
    }
}

/// The geometry of a gradient, in fractions of the layer's frame: (0, 0) is
/// its top-left corner and (1, 1) its bottom-right corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GradientShape {
    /// Along the line from `start` to `end`.
    Linear { start: [f32; 2], end: [f32; 2] },
    /// Out from `center` to the ellipse with radii `radius`, as fractions of
    /// the width and height.
    Radial { center: [f32; 2], radius: [f32; 2] },
}

/// A gradient drawn over a layer's background color, with up to 8 stops.
/// Colors between stops are interpolated in premultiplied alpha, so fading
/// to transparent does not darken.
#[derive(Clone, Debug, PartialEq)]
pub struct Gradient {
    pub shape: GradientShape,
    /// Positions from 0 to 1, in order, and their colors.
    pub stops: Vec<(f32, Color)>,
}

impl Gradient {
    /// No gradient; setting it removes a layer's gradient.
    pub fn none() -> Gradient {
        Gradient {
            shape: GradientShape::Linear {
                start: [0.0; 2],
                end: [0.0; 2],
            },
            stops: Vec::new(),
        }
    }

    pub fn linear(start: [f32; 2], end: [f32; 2]) -> Gradient {
        Gradient {
            shape: GradientShape::Linear { start, end },
            stops: Vec::new(),
        }
    }

    pub fn radial(center: [f32; 2], radius: [f32; 2]) -> Gradient {
        Gradient {
            shape: GradientShape::Radial { center, radius },
            stops: Vec::new(),
        }
    }

    /// Adds a stop after the others.
    pub fn stop(mut self, position: f32, color: Color) -> Gradient {
        self.stops.push((position, color));
        self
    }

    pub(crate) fn to_message(&self) -> v1::Gradient {
        let shape = (!self.stops.is_empty()).then_some(match self.shape {
            GradientShape::Linear { start, end } => {
                v1::gradient::Shape::Linear(v1::LinearGradient {
                    start_x: start[0],
                    start_y: start[1],
                    end_x: end[0],
                    end_y: end[1],
                })
            }
            GradientShape::Radial { center, radius } => {
                v1::gradient::Shape::Radial(v1::RadialGradient {
                    center_x: center[0],
                    center_y: center[1],
                    radius_x: radius[0],
                    radius_y: radius[1],
                })
            }
        });
        v1::Gradient {
            shape,
            stops: self
                .stops
                .iter()
                .map(|&(position, color)| v1::GradientStop {
                    position,
                    color: Some(color),
                })
                .collect(),
        }
    }
}

/// An effect on the image of a layer and its descendants, which the viewer
/// renders offscreen and draws through the effect. It costs the viewer an
/// image as large as the layer on screen, so it is more expensive than a
/// plain layer. The layer's descendants are flattened into the image and
/// clipped to the layer's frame and corners.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SubtreeEffect {
    /// No effect; setting it removes one.
    None,
    /// A convex lens like a glass dome: it magnifies by 1 / (1 - strength)
    /// at the center of an ellipse with radii `radius` (fractions of the
    /// frame, centered on it) and less toward its rim, where it leaves the
    /// image unchanged. `strength` is from 0 to 0.9 and `radius` from 0 to
    /// 1.
    Lens { strength: f32, radius: [f32; 2] },
}

impl SubtreeEffect {
    /// A lens of `strength` over the ellipse that touches the frame's edges.
    pub const fn lens(strength: f32) -> SubtreeEffect {
        SubtreeEffect::Lens {
            strength,
            radius: [0.5, 0.5],
        }
    }

    pub(crate) fn to_message(self) -> v1::SubtreeEffect {
        let kind = match self {
            SubtreeEffect::None => None,
            SubtreeEffect::Lens { strength, radius } => {
                Some(v1::subtree_effect::Kind::Lens(v1::LensEffect {
                    strength,
                    radius_x: Some(radius[0]),
                    radius_y: Some(radius[1]),
                }))
            }
        };
        v1::SubtreeEffect { kind }
    }
}
