//! Views: an app describes its widgets, and the widgets are made to match.
//!
//! A [`View`] is a short-lived description of widgets, such as a column
//! with a label and a button in it. An app made of views implements
//! [`App`]: its `view` returns the description for its current state,
//! and after every message the new description is compared with the last
//! one, and only what differs changes in the widgets, and so in the scene
//! graph. The app never changes a widget by hand, so no change of state
//! can leave the screen out of date.
//!
//! The widgets themselves are the descriptions: a [`Label`](super::Label)
//! is a view of one label. [`ViewExt`] gives any of them children, a
//! sizing, and a style. A tuple, a `Vec`, and an `Option` of views are
//! views of all their widgets, in order, and [`AnyView`] holds views of
//! different types in one place.
//!
//! ```
//! use viewwire_sdk::widgets::{App, Button, ButtonStyle, Column, Commands, Label, View, ViewExt};
//! use viewwire_sdk::hex;
//!
//! struct Counter(u32);
//!
//! impl App for Counter {
//!     type Message = ();
//!
//!     fn update(&mut self, (): (), _: &mut Commands<()>) {
//!         self.0 += 1;
//!     }
//!
//!     fn view(&self) -> impl View<()> + use<> {
//!         let style = ButtonStyle {
//!             background: hex(0x333333),
//!             pressed_background: hex(0x666666),
//!             text: hex(0xffffff),
//!         };
//!         Column::new().gap(8.0).children((
//!             Label::new(&self.0.to_string()),
//!             Button::new("+", style).on_tap(()),
//!         ))
//!     }
//! }
//! ```
//!
//! This follows the architecture of [Xilem](https://github.com/linebender/xilem),
//! where a tree of views is compared with the last to change a retained
//! tree of widgets, and [iced](https://github.com/iced-rs/iced) and Elm,
//! where an app is `update` and `view` and its messages are plain values.
//! "Reconcile" is React's word for making the retained tree match.

use std::any::Any;
use std::collections::HashMap;
use std::hash::Hash;
use std::time::{Duration, Instant};

use super::{
    Cell, Commands, Cx, ImperativeApp, ScrollId, ScrollView, Sizing, Style, Widget, WidgetId,
    WidgetMut,
};
use crate::Transition;

/// A description of widgets: none, one, or several in a row.
///
/// Most views describe one widget and its descendants; a tuple, a `Vec`,
/// and an `Option` describe the widgets of their views, one after another,
/// as the children of a widget.
pub trait View<M>: Send + 'static {
    /// How many widgets the view describes, not counting their descendants.
    fn count(&self) -> usize;

    /// Adds, for each widget the view describes, the cell it asks for in a
    /// grid, if any.
    fn cells(&self, cells: &mut Vec<Option<Cell>>) {
        cells.extend(std::iter::repeat_n(None, self.count()));
    }

    /// Makes the widgets, and adds them to `widgets`.
    fn build(&self, cx: &mut Cx<'_, M>, widgets: &mut Vec<WidgetId>);

    /// Makes the widgets of `previous` match this view, changing only what
    /// differs. It takes them from `old`, as many as `previous` counts, and
    /// adds those of this view to `widgets`. Widgets no longer described
    /// are removed.
    fn reconcile(
        &self,
        previous: &Self,
        cx: &mut Cx<'_, M>,
        old: &mut dyn Iterator<Item = WidgetId>,
        widgets: &mut Vec<WidgetId>,
    );
}

/// Marks a type as the description of one widget, which makes it a
/// [`View`] and gives it [`ViewExt`]. Implement [`WidgetView`] too.
pub trait OneWidget: Send + Sized + 'static {}

/// The description of one widget: how to make the widget, and how to make
/// one match a newer description.
pub trait WidgetView<M>: OneWidget {
    type Widget: Widget<M>;

    fn make_widget(&self) -> Self::Widget;

    /// Whether the widget places its children in the cells they ask for
    /// with [`Cell::with`], so that [`WidgetView::set_cells`] is called.
    const USES_CELLS: bool = false;

    /// Changes in `widget`, which matches `previous`, what differs in this
    /// description.
    fn reconcile_widget(&self, previous: &Self, widget: &mut WidgetMut<'_, Self::Widget, M>);

    /// Like [`WidgetView::reconcile_widget`], for a view given
    /// [`.animate(transition)`](Element::animate): a widget with values of
    /// its own that the display can move, such as a slider's, moves them to
    /// the new description's with `transition`. By default, the same as
    /// `reconcile_widget`.
    fn reconcile_widget_animated(
        &self,
        previous: &Self,
        widget: &mut WidgetMut<'_, Self::Widget, M>,
        _transition: Transition,
    ) {
        self.reconcile_widget(previous, widget);
    }

    /// Gives the widget its children and the cell each asks for.
    fn set_cells(
        &self,
        _widget: &mut WidgetMut<'_, Self::Widget, M>,
        _children: &[(WidgetId, Option<Cell>)],
    ) {
    }
}

impl<M: 'static, W: OneWidget + WidgetView<M>> View<M> for W {
    fn count(&self) -> usize {
        1
    }

    fn build(&self, cx: &mut Cx<'_, M>, widgets: &mut Vec<WidgetId>) {
        widgets.push(cx.add(self.make_widget()).id());
    }

    fn reconcile(
        &self,
        previous: &Self,
        cx: &mut Cx<'_, M>,
        old: &mut dyn Iterator<Item = WidgetId>,
        widgets: &mut Vec<WidgetId>,
    ) {
        let id = old.next().expect("a view's widget exists");
        let widget = cx.widgets().cast::<W::Widget>(id);
        self.reconcile_widget(previous, &mut cx.get(widget));
        widgets.push(id);
    }
}

/// One widget with its children, sizing, and style, made by [`ViewExt`].
#[derive(Clone, Debug, PartialEq)]
pub struct Element<W, C> {
    widget: W,
    sizing: Sizing,
    style: Style,
    /// How changes to the style animate, if they do.
    transition: Option<Transition>,
    /// What the style starts from when the widget is built.
    enter: Option<Style>,
    /// What the widget's children enter from and leave to.
    items: (Option<Style>, Option<Style>),
    children: C,
}

impl<W, C> Element<W, C> {
    /// The views of the widget's children.
    pub fn children<D>(self, children: D) -> Element<W, D> {
        Element {
            widget: self.widget,
            sizing: self.sizing,
            style: self.style,
            transition: self.transition,
            enter: self.enter,
            items: self.items,
            children,
        }
    }

    pub fn sizing(mut self, sizing: Sizing) -> Element<W, C> {
        self.sizing = sizing;
        self
    }

    /// The style of the widget's root layer. A property that a later view
    /// no longer names keeps its value: name it with its default to reset
    /// it.
    pub fn style(mut self, style: Style) -> Element<W, C> {
        self.style = style;
        self
    }

    /// Animates, with `transition`, what would otherwise change at once
    /// when the view is reconciled:
    ///
    /// - The style's changes. Properties that cannot be animated, or
    ///   animate only between values of the same kind, such as gradients,
    ///   are still set at once, and so is the first view's style.
    /// - The values of its own that the widget moves on the display, such
    ///   as a slider's value.
    /// - The frames of the children that the widget places: on a column, a
    ///   row, a grid, or a stack, the children slide to their new places
    ///   when one is added, removed, or resized. A widget inside it that
    ///   has no transition of its own slides its children the same way.
    ///   A child's first frame is set at once, and so are all frames when
    ///   the viewport changes. In a `Vec`, a view takes over the widget in
    ///   its place, so nothing moves when views are reordered; give them
    ///   keys with [`Keyed`] to make their widgets slide.
    pub fn animate(mut self, transition: Transition) -> Element<W, C> {
        self.transition = Some(transition);
        self
    }

    /// When the widget is built, the properties that `from` names start
    /// at its values, and animate to the style's with the transition given
    /// to [`Element::animate`]: a widget that appears can grow, slide, or
    /// fade in. Only properties that the style names too animate. To make
    /// a widget appear again, give its view a new key, so that a new widget
    /// is built.
    pub fn enter_from(mut self, from: Style) -> Element<W, C> {
        self.enter = Some(from);
        self
    }

    /// Makes each child that is added later enter from `from`, such as
    /// faded and shrunk, with the transition given to
    /// [`Element::animate`], while the other children slide to make room.
    /// The children the widget is built with do not enter. Only the
    /// opacity and the transform of `from` are used; they play on a layer
    /// of the widget's own around the child, so the child's style is free
    /// to animate too.
    pub fn items_enter_from(mut self, from: Style) -> Element<W, C> {
        self.items.0 = Some(from);
        self
    }

    /// Makes each child that is removed leave to `to`, as
    /// [`Element::items_enter_from`] makes it enter: its widget goes at
    /// once, so it no longer takes presses, and what it showed stays until
    /// the transition has played, while the other children already slide
    /// into its place.
    pub fn items_exit_to(mut self, to: Style) -> Element<W, C> {
        self.items.1 = Some(to);
        self
    }
}

/// What every description of one widget can be given.
pub trait ViewExt: OneWidget {
    /// The views of the widget's children: one view, or a tuple of them.
    fn children<C>(self, children: C) -> Element<Self, C> {
        self.element().children(children)
    }

    fn sizing(self, sizing: Sizing) -> Element<Self, ()> {
        self.element().sizing(sizing)
    }

    /// See [`Element::style`].
    fn style(self, style: Style) -> Element<Self, ()> {
        self.element().style(style)
    }

    /// See [`Element::animate`].
    fn animate(self, transition: Transition) -> Element<Self, ()> {
        self.element().animate(transition)
    }

    /// See [`Element::enter_from`].
    fn enter_from(self, from: Style) -> Element<Self, ()> {
        self.element().enter_from(from)
    }

    /// See [`Element::items_enter_from`].
    fn items_enter_from(self, from: Style) -> Element<Self, ()> {
        self.element().items_enter_from(from)
    }

    /// See [`Element::items_exit_to`].
    fn items_exit_to(self, to: Style) -> Element<Self, ()> {
        self.element().items_exit_to(to)
    }

    #[doc(hidden)]
    fn element(self) -> Element<Self, ()> {
        Element {
            widget: self,
            sizing: Sizing::FIT,
            style: Style::new(),
            transition: None,
            enter: None,
            items: (None, None),
            children: (),
        }
    }
}

impl<W: OneWidget> ViewExt for W {}

impl<W, C> Element<W, C> {
    /// Tells a widget that uses them the cells its children ask for.
    fn set_cells<M: 'static>(&self, cx: &mut Cx<'_, M>, id: WidgetId, children: &[WidgetId])
    where
        W: WidgetView<M>,
        C: View<M>,
    {
        if !W::USES_CELLS {
            return;
        }
        let mut cells = Vec::with_capacity(children.len());
        self.children.cells(&mut cells);
        let children: Vec<_> = children.iter().copied().zip(cells).collect();
        let widget = cx.widgets().cast::<W::Widget>(id);
        self.widget.set_cells(&mut cx.get(widget), &children);
    }
}

impl<M: 'static, W: WidgetView<M>, C: View<M>> View<M> for Element<W, C> {
    fn count(&self) -> usize {
        1
    }

    fn build(&self, cx: &mut Cx<'_, M>, widgets: &mut Vec<WidgetId>) {
        let id = cx.add(self.widget.make_widget()).id();
        if self.sizing != Sizing::FIT {
            cx.set_sizing(id, self.sizing);
        }
        if self.style != Style::new() {
            cx.set_style(id, self.style.clone());
        }
        if self.transition.is_some() {
            cx.widgets().set_layout_transition(id, self.transition);
        }
        if self.items != (None, None) {
            let (enter, exit) = self.items.clone();
            cx.set_item_effects(id, enter, exit);
        }
        if let (Some(from), Some(transition)) = (&self.enter, self.transition) {
            let to = self.style.named_in(from);
            if to != Style::new() {
                cx.animate_from(id, from.named_in(&to), to, transition);
            }
        }
        let mut children = Vec::with_capacity(self.children.count());
        self.children.build(cx, &mut children);
        if !children.is_empty() {
            cx.set_children(id, &children);
        }
        self.set_cells(cx, id, &children);
        widgets.push(id);
    }

    fn reconcile(
        &self,
        previous: &Self,
        cx: &mut Cx<'_, M>,
        old: &mut dyn Iterator<Item = WidgetId>,
        widgets: &mut Vec<WidgetId>,
    ) {
        let id = old.next().expect("a view's widget exists");
        let widget = cx.widgets().cast::<W::Widget>(id);
        match self.transition {
            Some(transition) => self.widget.reconcile_widget_animated(
                &previous.widget,
                &mut cx.get(widget),
                transition,
            ),
            None => self
                .widget
                .reconcile_widget(&previous.widget, &mut cx.get(widget)),
        }
        if self.sizing != previous.sizing {
            cx.set_sizing(id, self.sizing);
        }
        if self.transition != previous.transition {
            cx.widgets().set_layout_transition(id, self.transition);
        }
        if self.items != previous.items {
            let (enter, exit) = self.items.clone();
            cx.set_item_effects(id, enter, exit);
        }
        if self.style != previous.style {
            match self.transition {
                Some(transition) => {
                    let (animated, set) = self.style.changes_from(&previous.style);
                    if animated != Style::new() {
                        cx.animate(id, animated, transition);
                    }
                    if set != Style::new() {
                        cx.set_style(id, set);
                    }
                }
                None => cx.set_style(id, self.style.clone()),
            }
        }
        let before = cx.widgets().children(id).to_vec();
        let mut children = Vec::with_capacity(self.children.count());
        self.children.reconcile(
            &previous.children,
            cx,
            &mut before.iter().copied(),
            &mut children,
        );
        if children != before {
            cx.set_children(id, &children);
        }
        self.set_cells(cx, id, &children);
        widgets.push(id);
    }
}

/// Removes the widgets of a view that is gone.
fn remove<M: 'static>(count: usize, cx: &mut Cx<'_, M>, old: &mut dyn Iterator<Item = WidgetId>) {
    for _ in 0..count {
        cx.remove(old.next().expect("a view's widget exists"));
    }
}

impl<M: 'static> View<M> for () {
    fn count(&self) -> usize {
        0
    }

    fn build(&self, _cx: &mut Cx<'_, M>, _widgets: &mut Vec<WidgetId>) {}

    fn reconcile(
        &self,
        _previous: &Self,
        _cx: &mut Cx<'_, M>,
        _old: &mut dyn Iterator<Item = WidgetId>,
        _widgets: &mut Vec<WidgetId>,
    ) {
    }
}

macro_rules! tuple_view {
    ($($name:ident $index:tt),+) => {
        impl<M: 'static, $($name: View<M>),+> View<M> for ($($name,)+) {
            fn count(&self) -> usize {
                0 $(+ self.$index.count())+
            }

            fn cells(&self, cells: &mut Vec<Option<Cell>>) {
                $(self.$index.cells(cells);)+
            }

            fn build(&self, cx: &mut Cx<'_, M>, widgets: &mut Vec<WidgetId>) {
                $(self.$index.build(cx, widgets);)+
            }

            fn reconcile(
                &self,
                previous: &Self,
                cx: &mut Cx<'_, M>,
                old: &mut dyn Iterator<Item = WidgetId>,
                widgets: &mut Vec<WidgetId>,
            ) {
                $(self.$index.reconcile(&previous.$index, cx, old, widgets);)+
            }
        }
    };
}

tuple_view!(A 0);
tuple_view!(A 0, B 1);
tuple_view!(A 0, B 1, C 2);
tuple_view!(A 0, B 1, C 2, D 3);
tuple_view!(A 0, B 1, C 2, D 3, E 4);
tuple_view!(A 0, B 1, C 2, D 3, E 4, F 5);
tuple_view!(A 0, B 1, C 2, D 3, E 4, F 5, G 6);
tuple_view!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7);
tuple_view!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8);
tuple_view!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8, J 9);
tuple_view!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8, J 9, K 10);
tuple_view!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8, J 9, K 10, L 11);

/// The views in order. A view keeps the widgets of the view that had its
/// place before, so an item added or removed in the middle changes every
/// widget after it.
impl<M: 'static, V: View<M>> View<M> for Vec<V> {
    fn count(&self) -> usize {
        self.iter().map(View::count).sum()
    }

    fn cells(&self, cells: &mut Vec<Option<Cell>>) {
        for view in self {
            view.cells(cells);
        }
    }

    fn build(&self, cx: &mut Cx<'_, M>, widgets: &mut Vec<WidgetId>) {
        for view in self {
            view.build(cx, widgets);
        }
    }

    fn reconcile(
        &self,
        previous: &Self,
        cx: &mut Cx<'_, M>,
        old: &mut dyn Iterator<Item = WidgetId>,
        widgets: &mut Vec<WidgetId>,
    ) {
        for (index, view) in self.iter().enumerate() {
            match previous.get(index) {
                Some(previous) => view.reconcile(previous, cx, old, widgets),
                None => view.build(cx, widgets),
            }
        }
        for gone in previous.iter().skip(self.len()) {
            remove(gone.count(), cx, old);
        }
    }
}

impl<M: 'static, V: View<M>> View<M> for Option<V> {
    fn count(&self) -> usize {
        self.as_ref().map_or(0, View::count)
    }

    fn cells(&self, cells: &mut Vec<Option<Cell>>) {
        if let Some(view) = self {
            view.cells(cells);
        }
    }

    fn build(&self, cx: &mut Cx<'_, M>, widgets: &mut Vec<WidgetId>) {
        if let Some(view) = self {
            view.build(cx, widgets);
        }
    }

    fn reconcile(
        &self,
        previous: &Self,
        cx: &mut Cx<'_, M>,
        old: &mut dyn Iterator<Item = WidgetId>,
        widgets: &mut Vec<WidgetId>,
    ) {
        match (self, previous) {
            (Some(view), Some(previous)) => view.reconcile(previous, cx, old, widgets),
            (Some(view), None) => view.build(cx, widgets),
            (None, Some(gone)) => remove(gone.count(), cx, old),
            (None, None) => {}
        }
    }
}

/// Views with keys, in order. A view keeps the widgets of the view that had
/// its key before, wherever it was, so items can be inserted, removed, and
/// reordered without changing the widgets of the others: they keep their
/// state, and an animation of their style starts from where they were.
///
/// # Panics
///
/// When reconciled, if two views have the same key.
#[derive(Clone, Debug, PartialEq)]
pub struct Keyed<K, V>(Vec<(K, V)>);

impl<K, V> Keyed<K, V> {
    pub fn new(items: impl IntoIterator<Item = (K, V)>) -> Keyed<K, V> {
        Keyed(items.into_iter().collect())
    }
}

impl<M: 'static, K: Eq + Hash + Send + 'static, V: View<M>> View<M> for Keyed<K, V> {
    fn count(&self) -> usize {
        self.0.iter().map(|(_, view)| view.count()).sum()
    }

    fn cells(&self, cells: &mut Vec<Option<Cell>>) {
        for (_, view) in &self.0 {
            view.cells(cells);
        }
    }

    fn build(&self, cx: &mut Cx<'_, M>, widgets: &mut Vec<WidgetId>) {
        for (_, view) in &self.0 {
            view.build(cx, widgets);
        }
    }

    fn reconcile(
        &self,
        previous: &Self,
        cx: &mut Cx<'_, M>,
        old: &mut dyn Iterator<Item = WidgetId>,
        widgets: &mut Vec<WidgetId>,
    ) {
        // The widgets of each previous view, by key.
        let mut before: HashMap<&K, (&V, Vec<WidgetId>)> = HashMap::new();
        for (key, view) in &previous.0 {
            let ids = old.take(view.count()).collect();
            assert!(before.insert(key, (view, ids)).is_none(), "keys are unique");
        }
        let mut seen = std::collections::HashSet::new();
        for (key, view) in &self.0 {
            assert!(seen.insert(key), "keys are unique");
            match before.remove(key) {
                Some((previous, ids)) => {
                    view.reconcile(previous, cx, &mut ids.into_iter(), widgets);
                }
                None => view.build(cx, widgets),
            }
        }
        for (_, (_, ids)) in before {
            for id in ids {
                cx.remove(id);
            }
        }
    }
}

/// The widgets of a view, each in a cell of a grid, made by
/// [`Cell::with`].
#[derive(Clone, Debug, PartialEq)]
pub struct InCell<V> {
    cell: Cell,
    view: V,
}

impl<V> InCell<V> {
    pub(super) fn new(cell: Cell, view: V) -> InCell<V> {
        InCell { cell, view }
    }
}

impl<M: 'static, V: View<M>> View<M> for InCell<V> {
    fn count(&self) -> usize {
        self.view.count()
    }

    fn cells(&self, cells: &mut Vec<Option<Cell>>) {
        cells.extend(std::iter::repeat_n(Some(self.cell), self.count()));
    }

    fn build(&self, cx: &mut Cx<'_, M>, widgets: &mut Vec<WidgetId>) {
        self.view.build(cx, widgets);
    }

    fn reconcile(
        &self,
        previous: &Self,
        cx: &mut Cx<'_, M>,
        old: &mut dyn Iterator<Item = WidgetId>,
        widgets: &mut Vec<WidgetId>,
    ) {
        self.view.reconcile(&previous.view, cx, old, widgets);
    }
}

/// A [`View`] whose type is not known.
trait Erased<M>: Send {
    fn as_any(&self) -> &dyn Any;
    fn erased_count(&self) -> usize;
    fn erased_cells(&self, cells: &mut Vec<Option<Cell>>);
    fn erased_build(&self, cx: &mut Cx<'_, M>, widgets: &mut Vec<WidgetId>);
    fn erased_reconcile(
        &self,
        previous: &dyn Erased<M>,
        cx: &mut Cx<'_, M>,
        old: &mut dyn Iterator<Item = WidgetId>,
        widgets: &mut Vec<WidgetId>,
    );
}

impl<M: 'static, V: View<M>> Erased<M> for V {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn erased_count(&self) -> usize {
        View::count(self)
    }

    fn erased_cells(&self, cells: &mut Vec<Option<Cell>>) {
        View::cells(self, cells);
    }

    fn erased_build(&self, cx: &mut Cx<'_, M>, widgets: &mut Vec<WidgetId>) {
        View::build(self, cx, widgets);
    }

    fn erased_reconcile(
        &self,
        previous: &dyn Erased<M>,
        cx: &mut Cx<'_, M>,
        old: &mut dyn Iterator<Item = WidgetId>,
        widgets: &mut Vec<WidgetId>,
    ) {
        match previous.as_any().downcast_ref::<V>() {
            Some(previous) => View::reconcile(self, previous, cx, old, widgets),
            None => {
                remove(previous.erased_count(), cx, old);
                View::build(self, cx, widgets);
            }
        }
    }
}

/// Any view, for where views of different types take the same place, such
/// as the two branches of an `if`. When the type of the view it holds
/// changes, the old widgets are removed and new ones made.
pub struct AnyView<M>(Box<dyn Erased<M>>);

impl<M: 'static> AnyView<M> {
    pub fn new(view: impl View<M>) -> AnyView<M> {
        AnyView(Box::new(view))
    }
}

impl<M: 'static> View<M> for AnyView<M> {
    fn count(&self) -> usize {
        self.0.erased_count()
    }

    fn cells(&self, cells: &mut Vec<Option<Cell>>) {
        self.0.erased_cells(cells);
    }

    fn build(&self, cx: &mut Cx<'_, M>, widgets: &mut Vec<WidgetId>) {
        self.0.erased_build(cx, widgets);
    }

    fn reconcile(
        &self,
        previous: &Self,
        cx: &mut Cx<'_, M>,
        old: &mut dyn Iterator<Item = WidgetId>,
        widgets: &mut Vec<WidgetId>,
    ) {
        self.0.erased_reconcile(&*previous.0, cx, old, widgets);
    }
}

/// An app made of views, run as an [`ImperativeApp`] by [`ViewAdapter`].
///
/// The app holds its state, changes it in `update`, and describes its
/// widgets for that state in `view`.
pub trait App: Send + 'static {
    /// What the app's widgets send it, such as which key was tapped.
    type Message: Send + 'static;

    /// Handles a message, by changing the app's state. A message comes
    /// from a widget, or from a command that an earlier `update` gave
    /// `commands`.
    fn update(&mut self, message: Self::Message, commands: &mut Commands<Self::Message>);

    /// The widgets for the app's state: one widget, which fills the
    /// viewport. It is called at the start and after every message and
    /// tick.
    fn view(&self) -> impl View<Self::Message> + use<Self>;

    /// Tells the app the size of its viewport, at the start and whenever it
    /// changes, before `view` is called. Layout fits the widgets to the
    /// viewport without it; an app needs it only to place something by
    /// hand, such as where an animation starts.
    fn viewport_changed(&mut self, _viewport: (f32, f32)) {}

    /// How often [`App::tick`] should be called, if at all.
    fn tick_interval(&self) -> Option<Duration> {
        None
    }

    /// Called every [`App::tick_interval`].
    fn tick(&mut self) {}
}

/// Runs a [`App`] as an [`ImperativeApp`]: it builds the widgets of the
/// app's view, and reconciles them with the view again after every change.
pub struct ViewAdapter<A: App> {
    app: A,
    /// The view the widgets match, and the widget it describes.
    shown: Option<(AnyView<A::Message>, WidgetId)>,
    /// Messages to send when they are due, in the order they were asked
    /// for.
    timers: Vec<(Instant, A::Message)>,
    /// The scrolls asked for since the widgets last matched the view.
    scrolls: Vec<(ScrollId, f32, Option<Transition>)>,
}

/// How often pending timers are checked: they fire up to this late.
const TIMER_RESOLUTION: Duration = Duration::from_millis(10);

impl<A: App> ViewAdapter<A> {
    pub fn new(app: A) -> ViewAdapter<A> {
        ViewAdapter {
            app,
            shown: None,
            timers: Vec::new(),
            scrolls: Vec::new(),
        }
    }

    pub fn app(&self) -> &A {
        &self.app
    }

    /// The app, to change it outside an event, as tests do; the widgets
    /// match it again at the next tick.
    pub fn app_mut(&mut self) -> &mut A {
        &mut self.app
    }

    /// Makes every pending timer due, so that the next tick sends its
    /// message, as tests do instead of waiting.
    pub fn expire_timers(&mut self) {
        let now = Instant::now();
        for (due, _) in &mut self.timers {
            *due = now;
        }
    }

    /// Lets the app handle `message`, as if a widget had sent it, and keeps
    /// the commands it gives. The widgets follow at the next event or tick;
    /// meant for tests.
    pub fn handle(&mut self, message: A::Message) {
        let mut commands = Commands::new();
        self.app.update(message, &mut commands);
        self.scrolls.append(&mut commands.scrolls);
        let now = Instant::now();
        self.timers.extend(
            commands
                .timers
                .into_iter()
                .map(|(delay, message)| (now + delay, message)),
        );
    }

    fn reconcile(&mut self, cx: &mut Cx<'_, A::Message>) {
        let (previous, root) = self.shown.take().expect("the app has started");
        let view = AnyView::new(self.app.view());
        let mut widgets = Vec::new();
        view.reconcile(&previous, cx, &mut [root].into_iter(), &mut widgets);
        let new_root = one_widget(&widgets);
        if new_root != root {
            cx.set_root(new_root);
        }
        self.shown = Some((view, new_root));
        for (id, offset, transition) in self.scrolls.drain(..) {
            let named = |view: &ScrollView| view.scroll_id() == Some(id);
            let Some(view) = cx.widgets().find(named) else {
                continue;
            };
            match transition {
                Some(transition) => cx.get(view).glide_to(offset, transition),
                None => cx.get(view).scroll_to(offset),
            }
        }
    }
}

/// The widget of an app's view.
fn one_widget(widgets: &[WidgetId]) -> WidgetId {
    match widgets {
        [root] => *root,
        _ => panic!("an app's view describes one widget"),
    }
}

impl<A: App> ImperativeApp for ViewAdapter<A> {
    type Message = A::Message;

    fn start(&mut self, cx: &mut Cx<'_, A::Message>) -> WidgetId {
        self.app.viewport_changed(cx.viewport());
        let view = AnyView::new(self.app.view());
        let mut widgets = Vec::new();
        view.build(cx, &mut widgets);
        let root = one_widget(&widgets);
        self.shown = Some((view, root));
        root
    }

    fn update(&mut self, cx: &mut Cx<'_, A::Message>, message: A::Message) {
        self.handle(message);
        self.reconcile(cx);
    }

    fn viewport_changed(&mut self, cx: &mut Cx<'_, A::Message>) {
        self.app.viewport_changed(cx.viewport());
        self.reconcile(cx);
    }

    fn tick_interval(&self) -> Option<Duration> {
        let timers = (!self.timers.is_empty()).then_some(TIMER_RESOLUTION);
        self.app.tick_interval().into_iter().chain(timers).min()
    }

    fn tick(&mut self, cx: &mut Cx<'_, A::Message>) {
        let now = Instant::now();
        let (due, pending) = std::mem::take(&mut self.timers)
            .into_iter()
            .partition::<Vec<_>, _>(|(due, _)| *due <= now);
        self.timers = pending;
        for (_, message) in due {
            self.handle(message);
        }
        self.app.tick();
        self.reconcile(cx);
    }
}

#[cfg(test)]
mod tests;
