//! Platform-independent core of a ViewWire viewer.
//!
//! [`Scene`] holds the layer tree received from an app. It applies
//! transactions atomically, validating everything it receives, and evaluates
//! animations against a clock supplied by the caller. [`Scene::draw`]
//! flattens the visible tree into a list of filled rectangles and text runs
//! that a platform renderer can draw without knowing anything about layers.
//!
//! Nothing in this crate touches a GPU, a window, or the network, so it can
//! be tested natively and shared by every viewer.

mod animation;
mod easing;
mod error;
mod scene;
mod value;

pub use easing::CubicBezier;
pub use error::Error;
pub use scene::{DrawCommand, Scene};
pub use value::{Color, Font, HorizontalAlignment, Rect, Text, VerticalAlignment};
