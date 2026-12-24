//! 3D transforms of layers.

use viewwire_protocol::v1;

/// A 3D transform in components, applied about an anchor point: scale, then
/// rotation about z, y, and x, then translation. Coordinates are logical
/// pixels with x to the right, y down, and z toward the display. Angles are in
/// degrees and are animated as numbers, so animating `rotate_y` from 0 to 360
/// turns a layer once.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    pub translate: [f32; 3],
    pub rotate: [f32; 3],
    pub scale: [f32; 2],
    /// Fraction of the frame's width and height; the center by default.
    pub anchor: [f32; 2],
}

impl Default for Transform {
    fn default() -> Self {
        Transform::IDENTITY
    }
}

impl Transform {
    pub const IDENTITY: Transform = Transform {
        translate: [0.0; 3],
        rotate: [0.0; 3],
        scale: [1.0; 2],
        anchor: [0.5; 2],
    };

    pub fn new() -> Transform {
        Transform::IDENTITY
    }

    pub fn translate(mut self, x: f32, y: f32, z: f32) -> Transform {
        self.translate = [x, y, z];
        self
    }

    /// Positive angles bring the bottom edge closer.
    pub fn rotate_x(mut self, degrees: f32) -> Transform {
        self.rotate[0] = degrees;
        self
    }

    /// Positive angles make the right edge recede.
    pub fn rotate_y(mut self, degrees: f32) -> Transform {
        self.rotate[1] = degrees;
        self
    }

    /// Positive angles turn clockwise on screen.
    pub fn rotate_z(mut self, degrees: f32) -> Transform {
        self.rotate[2] = degrees;
        self
    }

    pub fn scale(mut self, x: f32, y: f32) -> Transform {
        self.scale = [x, y];
        self
    }

    pub fn anchor(mut self, x: f32, y: f32) -> Transform {
        self.anchor = [x, y];
        self
    }

    pub(crate) fn to_message(self) -> v1::Transform {
        let [translate_x, translate_y, translate_z] = self.translate;
        let [rotate_x, rotate_y, rotate_z] = self.rotate;
        v1::Transform {
            translate_x,
            translate_y,
            translate_z,
            rotate_x,
            rotate_y,
            rotate_z,
            scale_x: Some(self.scale[0]),
            scale_y: Some(self.scale[1]),
            anchor_x: Some(self.anchor[0]),
            anchor_y: Some(self.anchor[1]),
        }
    }
}
