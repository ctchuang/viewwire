//! The widget tree of one app.

use std::any::Any;
use std::collections::HashMap;
use std::fmt;
use std::marker::PhantomData;
use std::time::{Duration, Instant};

mod input;

pub use input::{EventCx, Response, WidgetPointer};

use super::{Constraints, Size, Sizing, Style};
use crate::{GestureEvent, LayerId, Props, Rect, SceneProxy, Transition, rect};

/// Something on screen: the type every widget implements.
///
/// A widget owns one root layer, which the tree creates, and may create more
/// layers under it to draw itself. The tree makes the root layers of the
/// widget's children the children of its root layer, and sets every frame.
/// `M` is the type of the messages that the app's widgets send.
pub trait Widget<M>: Any + Send {
    /// Called once, when the widget joins a tree, with its root layer: the
    /// time to give the layer the widget's content.
    fn mount(&mut self, _ui: &mut SceneProxy, _layer: LayerId) {}

    /// Whether the widget takes a share of the space left over along a row
    /// or a column, as if it filled that axis, while fitting its content
    /// across. A spacer does.
    fn flexible(&self) -> bool {
        false
    }

    /// Returns the widget's size within `constraints`, measuring its
    /// children through `cx` as it needs. A size outside the constraints is
    /// brought within them.
    fn measure(&mut self, cx: &mut LayoutCx<'_, M>, constraints: Constraints) -> Size;

    /// Places the children within `size`, the size that `measure` gave,
    /// through `cx`.
    fn place(&mut self, cx: &mut LayoutCx<'_, M>, size: Size);

    /// Handles a press or a movement offered to the widget, or any event of
    /// a pointer it captured. Returns what it did with it.
    fn pointer(&mut self, _cx: &mut EventCx<'_, M>, _event: &WidgetPointer) -> Response {
        Response::Ignored
    }

    /// Called when a pointer changed a gesture value on one of the widget's
    /// layers, which the widget set with
    /// [`SceneProxy::set_gesture_value`].
    fn gesture(&mut self, _cx: &mut EventCx<'_, M>, _event: &GestureEvent) {}

    /// Called when a pointer that is not down enters or leaves the widget,
    /// or one of its descendants.
    fn hover(&mut self, _cx: &mut EventCx<'_, M>, _inside: bool) {}

    /// Sees each press within the widget, and each movement of a pointer a
    /// descendant captured, before the descendant does. Returning true takes
    /// the pointer: the descendant gets a cancellation, and this widget the
    /// pointer's further events. For widgets that drag, such as a scroll
    /// view.
    fn intercept(&mut self, _cx: &mut EventCx<'_, M>, _event: &WidgetPointer) -> bool {
        false
    }

    /// How often the widget wants [`Widget::tick`], if at all. The tree
    /// ticks every widget that wants it at the shortest interval any of
    /// them asks for, so a widget may be ticked more often.
    fn tick_interval(&self) -> Option<Duration> {
        None
    }

    /// Called regularly while [`Widget::tick_interval`] is not `None`.
    fn tick(&mut self, _cx: &mut EventCx<'_, M>) {}

    /// Called when the widget is removed, before its layers are: the time
    /// to clean up what the tree does not know about, such as layers the
    /// widget made outside its root layer.
    fn unmount(&mut self, _ui: &mut SceneProxy) {}
}

/// Identifies a widget in its tree. IDs are never reused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WidgetId(u32);

/// A widget's ID that remembers the widget's type, to get the widget back
/// with [`Widgets::get`].
pub struct WidgetRef<T> {
    id: WidgetId,
    kind: PhantomData<fn() -> T>,
}

impl<T> WidgetRef<T> {
    pub fn id(self) -> WidgetId {
        self.id
    }
}

impl<T> Clone for WidgetRef<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for WidgetRef<T> {}

impl<T> PartialEq for WidgetRef<T> {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl<T> Eq for WidgetRef<T> {}

impl<T> fmt::Debug for WidgetRef<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "WidgetRef({})", self.id.0)
    }
}

impl<T> From<WidgetRef<T>> for WidgetId {
    fn from(widget: WidgetRef<T>) -> WidgetId {
        widget.id
    }
}

struct Node<M> {
    /// Taken out while the widget itself is being called.
    widget: Option<Box<dyn Widget<M>>>,
    layer: LayerId,
    parent: Option<WidgetId>,
    children: Vec<WidgetId>,
    sizing: Sizing,
    /// What [`Widget::flexible`] returned.
    flexible: bool,
    /// Whether the widget changed since it was last laid out. Every
    /// ancestor of a dirty widget is dirty too.
    dirty: bool,
    /// The constraints the widget was last measured within, and its size.
    measured: Option<(Constraints, Size)>,
    /// The frame last given to the root layer.
    frame: Rect,
    /// Whether the widget has been given a frame since it joined its
    /// parent. Its first frame is set at once.
    placed: bool,
    /// How the widget's own frame changes in the current layout pass, if
    /// not at once.
    moving: Option<Transition>,
    /// How the frames of the children this widget places change, if not at
    /// once; see [`Widgets::set_layout_transition`].
    layout_transition: Option<Transition>,
    /// The layer the parent keeps between its own and this widget's root
    /// layer, if it gives its children effects.
    item: Option<LayerId>,
    /// The styles the widget's children enter from and leave to; see
    /// [`Widgets::set_item_effects`].
    enter: Option<Style>,
    exit: Option<Style>,
    /// The item layers of removed children that are still leaving, in
    /// drawing order, each with the child it is drawn right after: `None`
    /// for under every child.
    leaving: Vec<(LayerId, Option<WidgetId>)>,
}

/// Where a leaving layer drawn after `anchor` comes among `children`.
fn slot(children: &[WidgetId], anchor: Option<WidgetId>) -> usize {
    anchor
        .and_then(|anchor| children.iter().position(|&child| child == anchor))
        .map_or(0, |index| index + 1)
}

/// The item layer of a removed widget, kept while it leaves.
struct Exit {
    /// When the layer is removed.
    due: Instant,
    layer: LayerId,
    parent: WidgetId,
}

/// How often leaving layers are checked: they are removed up to this late.
const EXIT_RESOLUTION: Duration = Duration::from_millis(10);

/// The widgets of one app, as a tree, and their layout.
///
/// Changes reach the display through the [`SceneProxy`] passed in. Frames are
/// set only by [`Widgets::layout`], which lays out again only the widgets
/// that changed, and sends only the frames that moved. A widget that places
/// children owns their frames, and decides whether they move at once or
/// with a transition: see [`Widgets::set_layout_transition`]. It can also
/// let them enter and leave with an effect: see
/// [`Widgets::set_item_effects`].
///
/// Referring to a widget that does not exist is a bug in the app and panics.
pub struct Widgets<M> {
    next_id: u32,
    nodes: HashMap<WidgetId, Node<M>>,
    root: Option<WidgetId>,
    /// The widget of each root layer.
    layers: HashMap<LayerId, WidgetId>,
    /// The widget that captured each pointer.
    captures: HashMap<u32, WidgetId>,
    /// The widgets each pointer that is not down is over, deepest first.
    hovered: HashMap<u32, Vec<WidgetId>>,
    /// Messages sent while handling the current event.
    messages: Vec<M>,
    /// Set during a layout pass that moves every frame at once.
    at_once: bool,
    /// The layers of removed widgets that are still leaving.
    exits: Vec<Exit>,
}

impl<M: 'static> Default for Widgets<M> {
    fn default() -> Self {
        Widgets::new()
    }
}

impl<M: 'static> Widgets<M> {
    pub fn new() -> Self {
        Widgets {
            next_id: 1,
            nodes: HashMap::new(),
            root: None,
            layers: HashMap::new(),
            captures: HashMap::new(),
            hovered: HashMap::new(),
            messages: Vec::new(),
            at_once: false,
            exits: Vec::new(),
        }
    }

    /// Adds a widget, with no parent, and creates its root layer.
    pub fn add<T: Widget<M>>(&mut self, ui: &mut SceneProxy, mut widget: T) -> WidgetRef<T> {
        let layer = ui.create_layer(Props::new());
        widget.mount(ui, layer);
        let id = WidgetId(self.next_id);
        self.next_id = self.next_id.checked_add(1).expect("widget IDs exhausted");
        self.layers.insert(layer, id);
        let flexible = widget.flexible();
        self.nodes.insert(
            id,
            Node {
                flexible,
                widget: Some(Box::new(widget)),
                layer,
                parent: None,
                children: Vec::new(),
                sizing: Sizing::FIT,
                dirty: true,
                measured: None,
                frame: Rect::default(),
                placed: false,
                moving: None,
                layout_transition: None,
                item: None,
                enter: None,
                exit: None,
                leaving: Vec::new(),
            },
        );
        WidgetRef {
            id,
            kind: PhantomData,
        }
    }

    /// The widget, to read or change it.
    pub fn get<'a, T: Widget<M>>(
        &'a mut self,
        ui: &'a mut SceneProxy,
        widget: WidgetRef<T>,
    ) -> WidgetMut<'a, T, M> {
        self.node(widget.id);
        WidgetMut {
            tree: self,
            ui,
            id: widget.id,
            kind: PhantomData,
        }
    }

    /// The widget, to read it.
    pub fn widget<T: Widget<M>>(&self, widget: WidgetRef<T>) -> &T {
        let node = self.node(widget.id);
        let widget: &dyn Widget<M> = node
            .widget
            .as_deref()
            .expect("a widget is read while it is laid out");
        let widget: &dyn Any = widget;
        widget
            .downcast_ref()
            .expect("a widget reference has its widget's type")
    }

    /// A typed reference to the widget `id`.
    ///
    /// # Panics
    ///
    /// If the widget is not a `T`.
    pub fn cast<T: Widget<M>>(&self, id: impl Into<WidgetId>) -> WidgetRef<T> {
        let widget = WidgetRef {
            id: id.into(),
            kind: PhantomData,
        };
        self.widget(widget);
        widget
    }

    /// A widget of type `T` that `matches`, if there is one: for finding a
    /// widget by a name it carries, such as a scroll view's ID.
    pub fn find<T: Widget<M>>(&self, matches: impl Fn(&T) -> bool) -> Option<WidgetRef<T>> {
        self.nodes.iter().find_map(|(&id, node)| {
            let widget: &dyn Any = node.widget.as_deref()?;
            let widget = widget.downcast_ref::<T>()?;
            matches(widget).then_some(WidgetRef {
                id,
                kind: PhantomData,
            })
        })
    }

    /// Makes `id` the widget that fills the viewport.
    pub fn set_root(&mut self, ui: &mut SceneProxy, id: impl Into<WidgetId>) {
        let id = id.into();
        assert!(self.node(id).parent.is_none(), "the root has no parent");
        ui.set_root(self.node(id).layer);
        self.root = Some(id);
        self.mark_dirty(id);
    }

    pub fn root(&self) -> Option<WidgetId> {
        self.root
    }

    /// Replaces the children of `parent`, which are drawn in this order,
    /// the last on top. A child that had another parent moves; a former
    /// child stays, without a parent.
    pub fn set_children(
        &mut self,
        ui: &mut SceneProxy,
        parent: impl Into<WidgetId>,
        children: &[WidgetId],
    ) {
        let parent = parent.into();
        assert!(
            self.root.is_none_or(|root| !children.contains(&root)),
            "the root cannot be a child"
        );
        for (index, child) in children.iter().enumerate() {
            self.node(*child);
            assert!(
                !children[..index].contains(child),
                "set_children lists widget {} twice",
                child.0
            );
        }
        let wraps = self.node(parent).enter.is_some() || self.node(parent).exit.is_some();
        let entrance = self.entrance(parent);

        let previous = std::mem::replace(&mut self.node_mut(parent).children, children.to_vec());
        self.reanchor(parent, &previous);
        for id in previous {
            if !children.contains(&id) {
                self.node_mut(id).parent = None;
                self.unwrap(ui, id);
            }
        }
        for &child in children {
            match self.node(child).parent {
                Some(old) if old == parent => continue,
                Some(old) => {
                    let previous = self.node(old).children.clone();
                    self.node_mut(old).children.retain(|&id| id != child);
                    self.reanchor(old, &previous);
                    self.mark_dirty(old);
                    self.unwrap(ui, child);
                }
                None => {}
            }
            let node = self.node_mut(child);
            node.parent = Some(parent);
            // Its last frame was in another widget's coordinates.
            node.placed = false;
            if wraps {
                let item = self.wrap(ui, child);
                if let Some((from, to, transition)) = entrance.clone() {
                    ui.animate_from(item, from, to, transition);
                }
            }
        }
        // Refuses cycles.
        self.attach_children(ui, parent);
        self.mark_dirty(parent);
    }

    /// Removes a widget, its descendants, and their layers. If its parent
    /// gives its children an exit, the layers stay while it plays, without
    /// the widget.
    pub fn remove(&mut self, ui: &mut SceneProxy, id: impl Into<WidgetId>) {
        let id = id.into();
        let layer = self.outer_layer(id);
        let exit = self.exit(id);
        if let Some(parent) = self.node(id).parent {
            let node = self.node_mut(parent);
            let previous = node.children.clone();
            if exit.is_some() {
                // The layer stays where the widget was: before the layers
                // that left from right after it.
                let after = slot(&previous, Some(id));
                let at = (node.leaving.iter())
                    .position(|&(_, anchor)| slot(&previous, anchor) >= after)
                    .unwrap_or(node.leaving.len());
                node.leaving.insert(at, (layer, Some(id)));
            }
            node.children.retain(|&child| child != id);
            self.reanchor(parent, &previous);
            self.mark_dirty(parent);
        }
        if self.root == Some(id) {
            self.root = None;
        }
        let mut pending = vec![id];
        while let Some(id) = pending.pop() {
            if let Some(node) = self.nodes.remove(&id) {
                self.layers.remove(&node.layer);
                pending.extend(node.children);
                if let Some(mut widget) = node.widget {
                    widget.unmount(ui);
                }
            }
        }
        // Pointers on removed widgets are forgotten.
        let nodes = &self.nodes;
        self.captures.retain(|_, id| nodes.contains_key(id));
        for chain in self.hovered.values_mut() {
            chain.retain(|id| nodes.contains_key(id));
        }
        match exit {
            Some((parent, to, transition)) => {
                ui.animate(layer, to, transition);
                let lasts = u64::from(transition.delay_ms) + u64::from(transition.duration_ms);
                self.exits.push(Exit {
                    due: Instant::now() + Duration::from_millis(lasts),
                    layer,
                    parent,
                });
            }
            None => ui.remove(layer),
        }
    }

    /// Makes the children of `id` enter from one style and leave to
    /// another, with the widget's [layout
    /// transition](Widgets::layout_transition): a child added after the
    /// widget was first laid out starts at `enter` and animates to its own
    /// look, and a child that is removed animates to `exit` before its
    /// layers go, while its siblings already take its place. Only the
    /// opacity and the transform of the two styles are used.
    ///
    /// The effects play on an item layer that the widget keeps around each
    /// child, so they never meet the child's own style. Without a layout
    /// transition, children come and go at once.
    pub fn set_item_effects(
        &mut self,
        ui: &mut SceneProxy,
        id: impl Into<WidgetId>,
        enter: Option<Style>,
        exit: Option<Style>,
    ) {
        let id = id.into();
        let wraps = enter.is_some() || exit.is_some();
        let node = self.node_mut(id);
        node.enter = enter;
        node.exit = exit;
        let children = node.children.clone();
        let bare: Vec<WidgetId> = (children.into_iter())
            .filter(|&child| wraps && self.node(child).item.is_none())
            .collect();
        if !bare.is_empty() {
            for child in bare {
                self.wrap(ui, child);
            }
            self.attach_children(ui, id);
            self.mark_dirty(id);
        }
    }

    /// Makes every leaving layer due, so that the next tick removes it, as
    /// tests do instead of waiting.
    pub fn expire_exits(&mut self) {
        let now = Instant::now();
        for exit in &mut self.exits {
            exit.due = now;
        }
    }

    /// Gives the widget's layer its children's layers, with those that are
    /// still leaving where their widgets were among them.
    fn attach_children(&mut self, ui: &mut SceneProxy, id: WidgetId) {
        let node = self.node(id);
        let mut leaving = node.leaving.iter().peekable();
        let mut layers = Vec::with_capacity(node.leaving.len() + node.children.len());
        let children = std::iter::once(None).chain(node.children.iter().copied().map(Some));
        for child in children {
            layers.extend(child.map(|child| self.outer_layer(child)));
            while let Some(&(layer, _)) = leaving.next_if(|&&(_, anchor)| anchor == child) {
                layers.push(layer);
            }
        }
        ui.set_children(node.layer, &layers);
    }

    /// Keeps the leaving layers of `id` in their places after its
    /// children changed from `previous`: a layer drawn after a child that
    /// is gone is drawn after the nearest child before that one that is
    /// still there.
    fn reanchor(&mut self, id: WidgetId, previous: &[WidgetId]) {
        let node = self.node_mut(id);
        if node.leaving.is_empty() {
            return;
        }
        let children = &node.children;
        for (_, anchor) in &mut node.leaving {
            let before = slot(previous, *anchor);
            *anchor = (previous[..before].iter().rev())
                .find(|child| children.contains(child))
                .copied();
        }
        // Stable, so layers after the same child keep their order.
        node.leaving
            .sort_by_key(|&(_, anchor)| slot(children, anchor));
    }

    /// The layer that the widget's parent holds: its item layer, or its
    /// root layer.
    fn outer_layer(&self, id: WidgetId) -> LayerId {
        let node = self.node(id);
        node.item.unwrap_or(node.layer)
    }

    /// Puts the widget's root layer in a new item layer, which lets presses
    /// through to the widget, and returns it.
    fn wrap(&mut self, ui: &mut SceneProxy, id: WidgetId) -> LayerId {
        let item = ui.create_layer(Props::new().pointer_transparent(true));
        let node = self.node_mut(id);
        ui.set_children(item, &[node.layer]);
        node.item = Some(item);
        node.placed = false;
        item
    }

    /// Removes the widget's item layer, if it has one, leaving its root
    /// layer without a parent.
    fn unwrap(&mut self, ui: &mut SceneProxy, id: WidgetId) {
        let node = self.node_mut(id);
        if let Some(item) = node.item.take() {
            node.placed = false;
            ui.set_children(item, &[]);
            ui.remove(item);
        }
    }

    /// What a child added to `parent` now animates from and to, and how.
    fn entrance(&self, parent: WidgetId) -> Option<(Props, Props, Transition)> {
        let node = self.node(parent);
        if !node.placed {
            return None;
        }
        let (from, to) = node.enter.as_ref()?.item_effect()?;
        Some((from, to, self.layout_transition(parent)?))
    }

    /// The parent whose exit the widget plays when it is removed, what its
    /// item layer animates to, and how.
    fn exit(&self, id: WidgetId) -> Option<(WidgetId, Props, Transition)> {
        let node = self.node(id);
        let parent = node.parent?;
        if node.item.is_none() || !node.placed {
            return None;
        }
        let (to, _) = self.node(parent).exit.as_ref()?.item_effect()?;
        Some((parent, to, self.layout_transition(parent)?))
    }

    pub fn set_sizing(&mut self, id: impl Into<WidgetId>, sizing: Sizing) {
        let id = id.into();
        if self.node(id).sizing != sizing {
            self.node_mut(id).sizing = sizing;
            self.mark_dirty(id);
        }
    }

    pub fn sizing(&self, id: impl Into<WidgetId>) -> Sizing {
        self.node(id.into()).sizing
    }

    /// Makes the frames of the children that the widget places change with
    /// `transition` when layout moves or resizes them, or at once with
    /// `None`, as they do at first. A widget without a transition takes that
    /// of the nearest ancestor that has one, so that what is inside a
    /// sliding widget moves with it.
    ///
    /// A child's first frame is always set at once, so that it appears
    /// where it belongs, and so is every frame in
    /// [`Widgets::layout_at_once`].
    pub fn set_layout_transition(
        &mut self,
        id: impl Into<WidgetId>,
        transition: Option<Transition>,
    ) {
        self.node_mut(id.into()).layout_transition = transition;
    }

    /// The transition the widget moves its children's frames with: its own,
    /// or that of the nearest ancestor that has one.
    pub fn layout_transition(&self, id: impl Into<WidgetId>) -> Option<Transition> {
        let mut current = Some(id.into());
        while let Some(id) = current {
            let node = self.node(id);
            if node.layout_transition.is_some() {
                return node.layout_transition;
            }
            current = node.parent;
        }
        None
    }

    /// The widget's root layer.
    pub fn layer(&self, id: impl Into<WidgetId>) -> LayerId {
        self.node(id.into()).layer
    }

    /// The frame layout last gave the widget, relative to its parent.
    pub fn frame(&self, id: impl Into<WidgetId>) -> Rect {
        self.node(id.into()).frame
    }

    /// The widget's frame in the viewport, through the frames of its
    /// ancestors but not their transforms.
    pub fn frame_in_viewport(&self, id: impl Into<WidgetId>) -> Rect {
        let id = id.into();
        let mut frame = self.node(id).frame;
        let mut current = self.node(id).parent;
        while let Some(ancestor) = current {
            let node = self.node(ancestor);
            frame.x += node.frame.x;
            frame.y += node.frame.y;
            current = node.parent;
        }
        frame
    }

    pub fn parent(&self, id: impl Into<WidgetId>) -> Option<WidgetId> {
        self.node(id.into()).parent
    }

    pub fn children(&self, id: impl Into<WidgetId>) -> &[WidgetId] {
        &self.node(id.into()).children
    }

    pub fn exists(&self, id: impl Into<WidgetId>) -> bool {
        self.nodes.contains_key(&id.into())
    }

    /// The number of widgets.
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Sets the widget's style at once, cancelling animations of the
    /// properties it sets.
    pub fn set_style(&mut self, ui: &mut SceneProxy, id: impl Into<WidgetId>, style: Style) {
        ui.set(self.layer(id), style.into());
    }

    /// Animates the widget from its current style to `to`.
    pub fn animate(
        &mut self,
        ui: &mut SceneProxy,
        id: impl Into<WidgetId>,
        to: Style,
        transition: Transition,
    ) {
        ui.animate(self.layer(id), to.into(), transition);
    }

    /// Animates the widget from `from` to `to`.
    pub fn animate_from(
        &mut self,
        ui: &mut SceneProxy,
        id: impl Into<WidgetId>,
        from: Style,
        to: Style,
        transition: Transition,
    ) {
        ui.animate_from(self.layer(id), from.into(), to.into(), transition);
    }

    /// The shortest interval at which a widget wants to be ticked.
    pub fn tick_interval(&self) -> Option<Duration> {
        let exits = (!self.exits.is_empty()).then_some(EXIT_RESOLUTION);
        self.nodes
            .values()
            .filter_map(|node| node.widget.as_ref()?.tick_interval())
            .chain(exits)
            .min()
    }

    /// Removes the layers of removed widgets whose exit has played.
    fn finish_exits(&mut self, ui: &mut SceneProxy) {
        let now = Instant::now();
        let (due, pending) = std::mem::take(&mut self.exits)
            .into_iter()
            .partition::<Vec<_>, _>(|exit| exit.due <= now);
        self.exits = pending;
        for exit in due {
            if let Some(parent) = self.nodes.get_mut(&exit.parent) {
                parent.leaving.retain(|&(layer, _)| layer != exit.layer);
            }
            // The parent's removal took the layer with it.
            if ui.exists(exit.layer) {
                ui.remove(exit.layer);
            }
        }
    }

    /// Ticks every widget that wants it, and returns the messages they sent.
    pub fn tick(&mut self, ui: &mut SceneProxy) -> Vec<M> {
        self.finish_exits(ui);
        let ticking: Vec<WidgetId> = self
            .nodes
            .iter()
            .filter(|(_, node)| {
                node.widget
                    .as_ref()
                    .is_some_and(|widget| widget.tick_interval().is_some())
            })
            .map(|(&id, _)| id)
            .collect();
        for id in ticking {
            // A tick may remove other widgets.
            if self.exists(id) {
                self.call(ui, id, |widget, cx| widget.tick(cx));
            }
        }
        std::mem::take(&mut self.messages)
    }

    /// Like [`Widgets::layout`], but every frame changes at once, whatever
    /// transitions the widgets have: for when the viewport changed, so that
    /// a window being resized is not followed by animations chasing it.
    pub fn layout_at_once(&mut self, ui: &mut SceneProxy) {
        self.at_once = true;
        self.layout(ui);
        self.at_once = false;
    }

    /// Lays out the widgets that changed, giving the root exactly the
    /// viewport, and sends the frames that moved.
    pub fn layout(&mut self, ui: &mut SceneProxy) {
        let Some(root) = self.root else {
            return;
        };
        let (width, height) = ui.viewport();
        self.measure(ui, root, Constraints::tight(Size::new(width, height)));
        self.place(ui, root, 0.0, 0.0);
    }

    fn measure(&mut self, ui: &mut SceneProxy, id: WidgetId, constraints: Constraints) -> Size {
        let node = self.node_mut(id);
        let constraints = node.sizing.apply(constraints);
        if !node.dirty
            && let Some((last, size)) = node.measured
            && last == constraints
        {
            return size;
        }
        let mut widget = node
            .widget
            .take()
            .expect("a widget is laid out inside itself");
        let size = widget.measure(&mut LayoutCx { tree: self, ui, id }, constraints);
        let size = constraints.constrain(size);
        let node = self.node_mut(id);
        node.widget = Some(widget);
        node.measured = Some((constraints, size));
        size
    }

    fn place(&mut self, ui: &mut SceneProxy, id: WidgetId, x: f32, y: f32) {
        // The widget that places this one owns its frame.
        let transition = match self.node(id).parent {
            Some(parent) if !self.at_once => self.layout_transition(parent),
            _ => None,
        };
        let node = self.node_mut(id);
        let (_, size) = node
            .measured
            .expect("a widget is placed after it is measured");
        let resized = (node.frame.width, node.frame.height) != (size.width, size.height);
        let frame = rect(x, y, size.width, size.height);
        node.moving = transition.filter(|_| node.placed);
        if frame != node.frame || !node.placed {
            node.frame = frame;
            // With an item layer, the item is placed, and the root layer
            // fills it.
            let inside = rect(0.0, 0.0, size.width, size.height);
            let layers = match node.item {
                Some(item) => [Some((item, frame)), Some((node.layer, inside))],
                None => [Some((node.layer, frame)), None],
            };
            for (layer, frame) in layers.into_iter().flatten() {
                let props = Props::new().frame(frame);
                match node.moving {
                    Some(transition) => ui.animate(layer, props, transition),
                    None => ui.set(layer, props),
                }
            }
            node.placed = true;
        }
        // The children's places depend only on this widget's size and
        // theirs, and their sizes changed only if one of them is dirty.
        if node.dirty || resized {
            let mut widget = node
                .widget
                .take()
                .expect("a widget is laid out inside itself");
            widget.place(&mut LayoutCx { tree: self, ui, id }, size);
            self.node_mut(id).widget = Some(widget);
        }
        self.node_mut(id).dirty = false;
    }

    /// Marks a widget and its ancestors as needing layout.
    fn mark_dirty(&mut self, id: WidgetId) {
        let mut current = Some(id);
        while let Some(id) = current {
            let node = self.node_mut(id);
            node.dirty = true;
            current = node.parent;
        }
    }

    fn node(&self, id: WidgetId) -> &Node<M> {
        self.nodes
            .get(&id)
            .unwrap_or_else(|| panic!("widget {} does not exist", id.0))
    }

    fn node_mut(&mut self, id: WidgetId) -> &mut Node<M> {
        self.nodes
            .get_mut(&id)
            .unwrap_or_else(|| panic!("widget {} does not exist", id.0))
    }
}

/// What a widget can do while it is laid out.
pub struct LayoutCx<'a, M> {
    tree: &'a mut Widgets<M>,
    ui: &'a mut SceneProxy,
    id: WidgetId,
}

impl<M: 'static> LayoutCx<'_, M> {
    /// The widget's children, in drawing order.
    pub fn children(&self) -> Vec<WidgetId> {
        self.tree.node(self.id).children.clone()
    }

    /// Measures a child within `constraints`, narrowed by the child's own
    /// sizing, and returns its size.
    pub fn measure(&mut self, child: WidgetId, constraints: Constraints) -> Size {
        self.check_child(child);
        self.tree.measure(self.ui, child, constraints)
    }

    /// A child's sizing.
    pub fn sizing(&self, child: WidgetId) -> Sizing {
        self.check_child(child);
        self.tree.node(child).sizing
    }

    /// Whether a child takes a share of the space left over in a row or a
    /// column; see [`Widget::flexible`].
    pub fn is_flexible(&self, child: WidgetId) -> bool {
        self.check_child(child);
        self.tree.node(child).flexible
    }

    /// The size a child was last measured at.
    pub fn size(&self, child: WidgetId) -> Size {
        self.check_child(child);
        self.tree
            .node(child)
            .measured
            .map_or(Size::ZERO, |(_, size)| size)
    }

    /// Places a measured child with its top left corner at `x`, `y` in the
    /// widget's coordinates.
    pub fn place(&mut self, child: WidgetId, x: f32, y: f32) {
        self.check_child(child);
        self.tree.place(self.ui, child, x, y);
    }

    /// The widget's root layer.
    pub fn layer(&self) -> LayerId {
        self.tree.node(self.id).layer
    }

    /// The transition the widget's own frame changes with in this layout
    /// pass, or `None` if it changes at once: its first frame, a pass for a
    /// new viewport, or a parent without a layout transition. A widget
    /// that places layers of its own inside its root layer moves them the
    /// same way, with [`LayoutCx::set_frame`], so that they keep up with
    /// a frame that slides or grows.
    pub fn transition(&self) -> Option<Transition> {
        self.tree.node(self.id).moving
    }

    /// Gives one of the widget's own layers its frame, in the widget's
    /// coordinates, changing it as the widget's own frame changes: see
    /// [`LayoutCx::transition`].
    pub fn set_frame(&mut self, layer: LayerId, frame: Rect) {
        let props = Props::new().frame(frame);
        match self.transition() {
            Some(transition) => self.ui.animate(layer, props, transition),
            None => self.ui.set(layer, props),
        }
    }

    /// A child's root layer, for a widget that binds it to a gesture
    /// value, as a scroll view binds its content.
    pub fn child_layer(&self, child: WidgetId) -> LayerId {
        self.check_child(child);
        self.tree.node(child).layer
    }

    pub fn ui(&mut self) -> &mut SceneProxy {
        self.ui
    }

    fn check_child(&self, child: WidgetId) {
        assert_eq!(
            self.tree.node(child).parent,
            Some(self.id),
            "a widget lays out only its own children"
        );
    }
}

/// A widget borrowed from its tree, to read or change it.
///
/// Each kind of widget adds its own methods, which change its layers through
/// [`WidgetMut::ui`] and call [`WidgetMut::request_layout`] when its size may
/// have changed.
pub struct WidgetMut<'a, T, M> {
    tree: &'a mut Widgets<M>,
    ui: &'a mut SceneProxy,
    id: WidgetId,
    kind: PhantomData<fn() -> T>,
}

impl<T: Widget<M>, M: 'static> WidgetMut<'_, T, M> {
    pub fn widget(&mut self) -> &mut T {
        self.widget_and_ui().0
    }

    /// The widget and the layers, at once: for widgets defined outside this
    /// crate, which cannot add methods to `WidgetMut`, and change their
    /// layers through methods of their own that take the [`SceneProxy`].
    pub fn widget_and_ui(&mut self) -> (&mut T, &mut SceneProxy) {
        let widget: &mut dyn Widget<M> = self
            .tree
            .node_mut(self.id)
            .widget
            .as_deref_mut()
            .expect("a widget is changed while it is laid out");
        let widget: &mut dyn Any = widget;
        let widget = widget
            .downcast_mut()
            .expect("a widget reference has its widget's type");
        (widget, self.ui)
    }

    /// The widget's root layer.
    pub fn layer(&self) -> LayerId {
        self.tree.node(self.id).layer
    }

    pub fn ui(&mut self) -> &mut SceneProxy {
        self.ui
    }

    /// Lays the widget out again at the next [`Widgets::layout`].
    pub fn request_layout(&mut self) {
        self.tree.mark_dirty(self.id);
    }
}

#[cfg(test)]
mod tests;
