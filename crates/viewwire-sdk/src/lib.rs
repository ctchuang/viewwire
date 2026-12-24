//! App-side ViewWire framework.
//!
//! An app implements [`App`]: it changes its state in `update`, and
//! describes its widgets for that state in `view`; see [`widgets`].
//!
//! Beneath the widgets, an app can implement [`SceneGraphApp`] and change
//! its UI through [`SceneProxy`], the app's stand-in for the display's scene
//! graph, which assigns layer IDs, records the structure of the tree, and
//! collects changes into transactions. Few apps need to.
//!
//! A [`Session`] connects an app to one display: it decodes and validates what
//! the display sends and encodes what the app changed. It does no networking,
//! so any transport that moves whole messages can carry it. Over a byte
//! stream, [`stream`] marks where each message ends.
//!
//! The [`widgets`] module builds common controls out of layers. An app can
//! run other apps inside its own layers with [`Embedded`], and with
//! [`RemoteApp`] such an app can run in another process.

mod checks;
pub mod easing;
mod effects;
mod embed;
mod remote;
#[cfg(unix)]
pub mod serve;
mod session;
pub mod stream;
mod text;
mod transform;
mod ui;
pub mod widgets;

use std::time::Duration;

pub use effects::{Gradient, GradientShape, Light, Shadow, SubtreeEffect};
pub use embed::Embedded;
pub use remote::{Link, RemoteApp, RemoteError};
pub use session::{InputError, Session};
pub use text::{Font, HorizontalAlignment, Text, VerticalAlignment};
pub use transform::Transform;
pub use ui::{Deceleration, GestureValue, Keyframes, LayerId, Look, Props, SceneProxy, Transition};
pub use viewwire_protocol::v1::{BlendMode, Color, CubicBezier, Rect};
pub use widgets::App;

/// An app written with the layers of the scene graph, the lowest level an
/// app can be written at, and what a [`Session`] runs. Most apps implement
/// [`App`] instead, which [`widgets::ViewAdapter`] and
/// [`widgets::ImperativeAdapter`] run as a `SceneGraphApp`.
///
/// All methods receive the [`SceneProxy`] to change; the changes made during
/// one call reach the display as one transaction.
pub trait SceneGraphApp: Send {
    /// Builds the initial UI. [`SceneProxy::viewport`] is already the display's
    /// size if the display reported it in time.
    fn start(&mut self, ui: &mut SceneProxy);

    /// Called when the display's drawing area changed size.
    fn viewport_changed(&mut self, _ui: &mut SceneProxy) {}

    /// Called for each validated pointer event.
    fn pointer(&mut self, _ui: &mut SceneProxy, _event: &PointerEvent) {}

    /// Called when a pointer changed a gesture value that the app set with
    /// [`SceneProxy::set_gesture_value`].
    fn gesture(&mut self, _ui: &mut SceneProxy, _event: &GestureEvent) {}

    /// How often [`SceneGraphApp::tick`] should be called, if at all.
    fn tick_interval(&self) -> Option<Duration> {
        None
    }

    /// Called every [`SceneGraphApp::tick_interval`].
    fn tick(&mut self, _ui: &mut SceneProxy) {}

    /// Whether the app has ended by itself and will draw nothing more, as
    /// a [`RemoteApp`] has when its process exited. Whatever runs the app
    /// may then stop it; a [`widgets::AppView`] tells its host.
    fn finished(&self) -> bool {
        false
    }
}

/// What a [`Session`], an [`Embedded`] app, or a
/// [`widgets::AppView`] can run: an [`App`], an
/// [`widgets::ImperativeAdapter`] running an
/// [`widgets::ImperativeApp`], or any boxed [`SceneGraphApp`].
pub trait IntoSceneGraphApp {
    /// The app, with the adapters that run it as a [`SceneGraphApp`].
    fn into_scene_graph_app(self) -> Box<dyn SceneGraphApp>;
}

impl IntoSceneGraphApp for Box<dyn SceneGraphApp> {
    fn into_scene_graph_app(self) -> Box<dyn SceneGraphApp> {
        self
    }
}

impl<A: App> IntoSceneGraphApp for A {
    fn into_scene_graph_app(self) -> Box<dyn SceneGraphApp> {
        Box::new(widgets::ImperativeAdapter::new(widgets::ViewAdapter::new(
            self,
        )))
    }
}

impl<A: widgets::ImperativeApp> IntoSceneGraphApp for widgets::ImperativeAdapter<A> {
    fn into_scene_graph_app(self) -> Box<dyn SceneGraphApp> {
        Box::new(self)
    }
}

/// What a pointer did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerPhase {
    Down,
    Up,
    /// The pointer was taken away without being released; undo whatever the
    /// press started.
    Cancel,
    /// The pointer moved, whether or not it is down. The display reports at
    /// most one movement per frame, so positions in between are not seen.
    Move,
    /// A pointer that is not down left the drawing area; end whatever
    /// hovering started.
    Leave,
}

/// A validated pointer event from the display.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointerEvent {
    pub phase: PointerPhase,
    pub pointer_id: u32,
    /// Position in logical pixels relative to the drawing area.
    pub x: f32,
    pub y: f32,
    /// The deepest layer the display found under the pointer. It may name a
    /// layer that no longer exists; use [`SceneProxy::is_within`] to test it.
    pub layer: Option<LayerId>,
}

/// A gesture value that a pointer changed on the display.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GestureEvent {
    pub phase: GesturePhase,
    /// The handle. It may name a layer that no longer exists.
    pub layer: LayerId,
    /// The value, from 0 to 1.
    pub value: f32,
    /// The length of the value's track when the display computed `value`,
    /// in logical pixels: the distance from the start to the end that the
    /// display had then. An app that changes the track, as a scroll view
    /// does when its content grows, may hear a value measured along the
    /// old one; `value * span` is how far the value was from its start
    /// either way.
    pub span: f32,
}

/// What a gesture value's pointer did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GesturePhase {
    /// A pointer went down on the handle and put the value where it is.
    Began,
    /// The pointer moved the value. Values in between are not seen.
    Changed,
    /// The pointer went up or was cancelled, leaving the value where it is.
    Ended,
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

/// Builds a color from straight-alpha components. Alpha is from 0 to 1; red,
/// green, and blue are from 0 to 1 for SDR colors, and up to 16 for colors
/// brighter than SDR white on HDR screens.
pub const fn rgba(red: f32, green: f32, blue: f32, alpha: f32) -> Color {
    Color {
        red,
        green,
        blue,
        alpha,
    }
}

/// `color` made `intensity` times as bright, keeping its alpha. Above 1, the
/// result is brighter than SDR: an HDR screen shows it brighter, and an SDR
/// screen clips each component to 1, so a white or gray stays neutral there
/// while a saturated color shifts toward white.
pub const fn brighter(color: Color, intensity: f32) -> Color {
    Color {
        red: color.red * intensity,
        green: color.green * intensity,
        blue: color.blue * intensity,
        alpha: color.alpha,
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

    #[test]
    fn brighter_scales_color_but_not_alpha() {
        let color = brighter(rgba(1.0, 0.5, 0.25, 0.8), 3.0);
        assert_eq!(
            (color.red, color.green, color.blue, color.alpha),
            (3.0, 1.5, 0.75, 0.8)
        );
    }

    #[test]
    fn the_display_accepts_colors_brighter_than_sdr_white() {
        let mut ui = SceneProxy::new();
        let layer = ui.create_layer(
            Props::new()
                .frame(rect(0.0, 0.0, 10.0, 10.0))
                .background_color(brighter(hex(0xffffff), 4.0)),
        );
        ui.set_root(layer);
        let mut scene = viewwire_display::Scene::new();
        scene
            .apply(&ui.take_transaction().expect("changes"), 0.0)
            .expect("valid");
    }
}
