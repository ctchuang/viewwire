//! App-side ViewWire framework.
//!
//! An app implements [`App`] and changes its UI through [`Ui`], which assigns
//! layer IDs, mirrors the layer tree, and collects changes into transactions.
//! A [`Session`] connects an app to one viewer: it decodes and validates what
//! the viewer sends and encodes what the app changed. It does no networking,
//! so any transport that moves whole messages can carry it.
//!
//! The [`widgets`] module builds common controls out of layers. An app can
//! run other apps inside its own layers with [`Embedded`].

pub mod easing;
mod effects;
mod embed;
mod session;
mod text;
mod transform;
mod ui;
pub mod widgets;

use std::time::Duration;

pub use effects::{Gradient, GradientShape, Light, Shadow};
pub use embed::Embedded;
pub use session::{InputError, Session};
pub use text::{Font, HorizontalAlignment, Text, VerticalAlignment};
pub use transform::Transform;
pub use ui::{LayerId, Props, Transition, Ui};
pub use viewwire_protocol::v1::{BlendMode, Color, CubicBezier, Rect};

/// An application driven by one viewer.
///
/// All methods receive the [`Ui`] to change; the changes made during one call
/// reach the viewer as one transaction.
pub trait App: Send {
    /// Builds the initial UI. [`Ui::viewport`] is already the viewer's size
    /// if the viewer reported it in time.
    fn start(&mut self, ui: &mut Ui);

    /// Called when the viewer's drawing area changed size.
    fn viewport_changed(&mut self, _ui: &mut Ui) {}

    /// Called for each validated pointer event.
    fn pointer(&mut self, _ui: &mut Ui, _event: &PointerEvent) {}

    /// How often [`App::tick`] should be called, if at all.
    fn tick_interval(&self) -> Option<Duration> {
        None
    }

    /// Called every [`App::tick_interval`].
    fn tick(&mut self, _ui: &mut Ui) {}
}

/// What a pointer did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerPhase {
    Down,
    Up,
    /// The pointer was taken away without being released; undo whatever the
    /// press started.
    Cancel,
}

/// A validated pointer event from the viewer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointerEvent {
    pub phase: PointerPhase,
    pub pointer_id: u32,
    /// Position in logical pixels relative to the drawing area.
    pub x: f32,
    pub y: f32,
    /// The deepest layer the viewer found under the pointer. It may name a
    /// layer that no longer exists; use [`Ui::is_within`] to test it.
    pub layer: Option<LayerId>,
}

/// Builds an opaque color from a `0xRRGGBB` value.
pub const fn hex(rgb: u32) -> Color {
    Color {
        red: ((rgb >> 16) & 0xff) as f32 / 255.0,
        green: ((rgb >> 8) & 0xff) as f32 / 255.0,
        blue: (rgb & 0xff) as f32 / 255.0,
        alpha: 1.0,
    }
}

/// Builds a color from straight-alpha components, each from 0 to 1.
pub const fn rgba(red: f32, green: f32, blue: f32, alpha: f32) -> Color {
    Color {
        red,
        green,
        blue,
        alpha,
    }
}

/// Builds a rectangle.
pub fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

/// A fully transparent color.
pub const TRANSPARENT: Color = Color {
    red: 0.0,
    green: 0.0,
    blue: 0.0,
    alpha: 0.0,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_splits_channels() {
        let color = hex(0xff8000);
        assert_eq!(color.red, 1.0);
        assert!((color.green - 128.0 / 255.0).abs() < 1e-6);
        assert_eq!(color.blue, 0.0);
        assert_eq!(color.alpha, 1.0);
    }
}
