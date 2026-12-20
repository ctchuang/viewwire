//! Widgets: what apps build their UI from, instead of layers.
//!
//! An app's widgets form a tree, held by [`Widgets`], which lays them out:
//! constraints go down, sizes come up, and each parent places its children.
//! Every widget owns a root layer, so the widget tree is part of the scene
//! graph, and has a [`Style`] for the look of that layer. Pointer events go
//! to widgets through [`Widgets::pointer`], and widgets answer with the
//! app's messages. [`Stack`] and [`Label`] are the first widgets, and
//! [`Press`] is the behavior of anything that can be tapped; `docs/widgets.md` has the design.
//!
//! Widgets run entirely in the app. The viewer only ever sees the layers they
//! create, so adding a widget never requires a viewer change.
//!
//! [`LayerButton`], [`GridLayout`], and [`Particles`] predate the tree and work
//! on layers directly; they move into it as it grows.

mod grid;
mod label;
mod layer_button;
mod layout;
mod particles;
mod press;
mod stack;
mod style;
mod tree;

pub use grid::{Cell, GridLayout};
pub use label::Label;
pub use layer_button::{ButtonStyle, LayerButton};
pub use layout::{Align, Constraints, Insets, Length, Size, Sizing};
pub use particles::Particles;
pub use press::{Press, PressChange};
pub use stack::Stack;
pub use style::Style;
pub use tree::{
    EventCx, LayoutCx, Response, Widget, WidgetId, WidgetMut, WidgetPointer, WidgetRef, Widgets,
};

#[cfg(test)]
mod tests;
