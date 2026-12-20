//! Shadows and lights.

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
}

impl Light {
    /// No light: the layer passes on its ancestors' light.
    pub const NONE: Light = Light {
        direction: [0.0; 3],
        diffuse: 0.5,
        ambient: 0.5,
        specular: 0.0,
        shininess: 32.0,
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
        }
    }
}
