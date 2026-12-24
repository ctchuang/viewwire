//! Widgets: what apps build their UI from, instead of layers.
//!
//! An app's widgets form a tree, held by [`Widgets`], which lays them out:
//! constraints go down, sizes come up, and each parent places its children.
//! Every widget owns a root layer, so the widget tree is part of the scene
//! graph, and has a [`Style`] for the look of that layer. Pointer events go
//! to widgets through [`Widgets::pointer`], and widgets answer with the
//! app's messages. The widgets so far are [`Stack`], [`Row`], [`Column`],
//! [`Grid`], [`Spacer`], [`Label`], [`Image`], [`Button`], [`Slider`],
//! [`Toggle`], [`ScrollView`], [`AppView`], which runs another app, and
//! [`Layers`], the escape hatch for drawing with layers directly;
//! `docs/widget-reference.md` describes each, and `docs/widgets.md` has
//! the design.
//!
//! An app describes its widgets as a [`View`] of its state, and leaves
//! changing them to the framework: it implements [`App`], which
//! [`ViewAdapter`] runs as an [`ImperativeApp`]. An app that builds and
//! changes its widgets itself, for what views cannot describe yet,
//! implements [`ImperativeApp`], which [`ImperativeAdapter`] runs as a
//! [`SceneGraphApp`](crate::SceneGraphApp).
//!
//! Widgets run entirely in the app. The display only ever sees the layers they
//! create, so adding a widget never requires a display change.
//!
//! [`Press`] and [`Drag`] follow a tap and a drag, for widgets that can
//! be tapped or dragged.
//!
//! [`Particles`] fills its area with glowing particles that drift and
//! burst. [`GridLayout`] computes frames for code that places layers
//! itself.

mod app;
mod app_view;
mod button;
mod commands;
mod drag;
mod grid;
mod image;
mod label;
mod layers;
mod layout;
mod linear;
mod particles;
mod press;
mod scroll;
mod slider;
mod stack;
mod style;
mod toggle;
mod tree;
mod view;

/// The part of `transition` that a gesture value can take: its duration and
/// easing, played once without a delay.
pub(crate) fn gesture_transition(transition: crate::Transition) -> crate::Transition {
    crate::Transition {
        duration_ms: transition.duration_ms,
        easing: transition.easing,
        ..crate::Transition::new(0, crate::easing::LINEAR)
    }
}

pub use app::{Cx, ImperativeAdapter, ImperativeApp};
pub use app_view::AppView;
pub use button::{Button, ButtonStyle};
pub use commands::Commands;
pub use drag::{DRAG_SLOP, Drag, DragChange};
pub use grid::{Cell, Grid, GridLayout};
pub use image::Image;
pub use label::Label;
pub use layers::Layers;
pub use layout::{Align, Constraints, Insets, Length, Size, Sizing};
pub use linear::{Column, Row, Spacer};
pub use particles::Particles;
pub use press::{Press, PressChange};
pub use scroll::{ScrollId, ScrollView};
pub use slider::{KNOB_SIZE, Slider, SliderStyle};
pub use stack::Stack;
pub use style::Style;
pub use toggle::{Toggle, ToggleStyle};
pub use tree::{
    EventCx, LayoutCx, Response, Widget, WidgetId, WidgetMut, WidgetPointer, WidgetRef, Widgets,
};
pub use view::{
    AnyView, App, Element, InCell, Keyed, OneWidget, View, ViewAdapter, ViewExt, WidgetView,
};

#[cfg(test)]
mod tests;
