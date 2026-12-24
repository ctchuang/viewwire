//! Interpolating values for animations, and keeping the results valid.

use super::*;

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
