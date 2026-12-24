//! Passing pointer events to widgets: capture, interception, and hover.

use super::{Widget, WidgetId, Widgets};
use crate::widgets::{Size, Style};
use crate::{GestureEvent, LayerId, PointerEvent, PointerPhase, SceneProxy, Transition};

/// A pointer event as a widget sees it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WidgetPointer {
    /// `Down`, `Move`, `Up`, or `Cancel`; leaving is reported through
    /// [`Widget::hover`].
    pub phase: PointerPhase,
    pub pointer_id: u32,
    /// Position in the widget's coordinates, through frames only: a widget
    /// with a transform sees positions as if it had none.
    pub x: f32,
    pub y: f32,
    /// Whether the pointer is over the widget or one of its descendants.
    pub inside: bool,
    /// The layer the display found under the pointer, which may be one the
    /// widget made itself, or a descendant's; `None` over nothing.
    pub layer: Option<LayerId>,
}

/// What a widget did with a press or a movement offered to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Response {
    /// Not for this widget: offer it to the parent.
    Ignored,
    /// Used, and not offered further.
    Handled,
    /// For a press: the widget takes the pointer, and receives its
    /// movements and its release or cancellation, wherever they happen.
    Capture,
}

/// What a widget can do while it handles an event.
pub struct EventCx<'a, M> {
    tree: &'a mut Widgets<M>,
    ui: &'a mut SceneProxy,
    id: WidgetId,
}

impl<M: 'static> EventCx<'_, M> {
    /// Sends a message to the app, which [`Widgets::pointer`] returns.
    pub fn send(&mut self, message: M) {
        self.tree.messages.push(message);
    }

    /// The widget's root layer.
    pub fn layer(&self) -> LayerId {
        self.tree.node(self.id).layer
    }

    /// The widget's size, as layout last gave it.
    pub fn size(&self) -> Size {
        let frame = self.tree.node(self.id).frame;
        Size::new(frame.width, frame.height)
    }

    pub fn ui(&mut self) -> &mut SceneProxy {
        self.ui
    }

    pub fn set_style(&mut self, style: Style) {
        let layer = self.layer();
        self.ui.set(layer, style.into());
    }

    pub fn animate(&mut self, to: Style, transition: Transition) {
        let layer = self.layer();
        self.ui.animate(layer, to.into(), transition);
    }

    /// Lays the widget out again at the next [`Widgets::layout`].
    pub fn request_layout(&mut self) {
        self.tree.mark_dirty(self.id);
    }
}

impl<M: 'static> Widgets<M> {
    /// Passes a pointer event from the display to the widgets, and returns
    /// the messages they sent.
    ///
    /// A press goes to the widget under the pointer, then to each ancestor,
    /// until one captures or handles it; an ancestor that intercepts sees it
    /// first. The rest of a captured pointer goes to the widget that
    /// captured it, unless an ancestor takes it over. Movement of a pointer
    /// that is not down goes to the widget under it, then its ancestors,
    /// which are told when it enters and leaves them.
    pub fn pointer(&mut self, ui: &mut SceneProxy, event: &PointerEvent) -> Vec<M> {
        let hit = event.layer.and_then(|layer| self.widget_at(ui, layer));
        let captor = self.captures.get(&event.pointer_id).copied();
        match (event.phase, captor) {
            (PointerPhase::Down, _) => self.press(ui, event, hit),
            (PointerPhase::Move, Some(captor)) => self.drag(ui, event, hit, captor),
            (PointerPhase::Move, None) => self.hover_at(ui, event, hit),
            (PointerPhase::Up | PointerPhase::Cancel, Some(captor)) => {
                self.captures.remove(&event.pointer_id);
                self.deliver(ui, captor, event, hit);
            }
            (PointerPhase::Up | PointerPhase::Cancel, None) => {}
            (PointerPhase::Leave, _) => self.hover_chain(ui, event.pointer_id, Vec::new()),
        }
        std::mem::take(&mut self.messages)
    }

    /// Passes a gesture event from the display to the widget that owns its
    /// handle, and returns the messages it sent.
    pub fn gesture(&mut self, ui: &mut SceneProxy, event: &GestureEvent) -> Vec<M> {
        if let Some(id) = self.widget_at(ui, event.layer) {
            self.call(ui, id, |widget, cx| widget.gesture(cx, event));
        }
        std::mem::take(&mut self.messages)
    }

    fn press(&mut self, ui: &mut SceneProxy, event: &PointerEvent, hit: Option<WidgetId>) {
        let Some(hit) = hit else {
            return;
        };
        let chain = self.ancestors(hit);
        for &id in chain.iter().rev() {
            if self.intercepts(ui, id, event, Some(hit)) {
                self.captures.insert(event.pointer_id, id);
                return;
            }
        }
        for id in chain {
            match self.deliver(ui, id, event, Some(hit)) {
                Response::Capture => {
                    self.captures.insert(event.pointer_id, id);
                    return;
                }
                Response::Handled => return,
                Response::Ignored => {}
            }
        }
    }

    fn drag(
        &mut self,
        ui: &mut SceneProxy,
        event: &PointerEvent,
        hit: Option<WidgetId>,
        captor: WidgetId,
    ) {
        // Ancestors may take the pointer over, the outermost first.
        let ancestors = self.ancestors(captor);
        for &id in ancestors[1..].iter().rev() {
            if self.intercepts(ui, id, event, hit) {
                let cancel = PointerEvent {
                    phase: PointerPhase::Cancel,
                    ..*event
                };
                self.deliver(ui, captor, &cancel, hit);
                self.captures.insert(event.pointer_id, id);
                return;
            }
        }
        self.deliver(ui, captor, event, hit);
    }

    fn hover_at(&mut self, ui: &mut SceneProxy, event: &PointerEvent, hit: Option<WidgetId>) {
        let chain = hit.map(|hit| self.ancestors(hit)).unwrap_or_default();
        self.hover_chain(ui, event.pointer_id, chain.clone());
        for id in chain {
            if self.deliver(ui, id, event, hit) != Response::Ignored {
                break;
            }
        }
    }

    /// Makes `chain`, deepest first, the widgets a pointer is over, telling
    /// those it left and those it entered.
    fn hover_chain(&mut self, ui: &mut SceneProxy, pointer_id: u32, chain: Vec<WidgetId>) {
        let old = self.hovered.remove(&pointer_id).unwrap_or_default();
        for &id in &old {
            if !chain.contains(&id) && self.exists(id) {
                self.call(ui, id, |widget, cx| widget.hover(cx, false));
            }
        }
        for &id in chain.iter().rev() {
            if !old.contains(&id) {
                self.call(ui, id, |widget, cx| widget.hover(cx, true));
            }
        }
        if !chain.is_empty() {
            self.hovered.insert(pointer_id, chain);
        }
    }

    fn intercepts(
        &mut self,
        ui: &mut SceneProxy,
        id: WidgetId,
        event: &PointerEvent,
        hit: Option<WidgetId>,
    ) -> bool {
        let event = self.local(id, event, hit);
        self.call(ui, id, |widget, cx| widget.intercept(cx, &event))
    }

    fn deliver(
        &mut self,
        ui: &mut SceneProxy,
        id: WidgetId,
        event: &PointerEvent,
        hit: Option<WidgetId>,
    ) -> Response {
        let event = self.local(id, event, hit);
        self.call(ui, id, |widget, cx| widget.pointer(cx, &event))
    }

    pub(super) fn call<R>(
        &mut self,
        ui: &mut SceneProxy,
        id: WidgetId,
        f: impl FnOnce(&mut dyn Widget<M>, &mut EventCx<'_, M>) -> R,
    ) -> R {
        let mut widget = self
            .node_mut(id)
            .widget
            .take()
            .expect("a widget handles an event inside itself");
        let result = f(&mut *widget, &mut EventCx { tree: self, ui, id });
        self.node_mut(id).widget = Some(widget);
        result
    }

    /// The event in the coordinates of widget `id`.
    fn local(&self, id: WidgetId, event: &PointerEvent, hit: Option<WidgetId>) -> WidgetPointer {
        let (mut x, mut y) = (event.x, event.y);
        for ancestor in self.ancestors(id) {
            let frame = self.node(ancestor).frame;
            x -= frame.x;
            y -= frame.y;
        }
        WidgetPointer {
            phase: event.phase,
            pointer_id: event.pointer_id,
            x,
            y,
            inside: hit.is_some_and(|hit| self.ancestors(hit).contains(&id)),
            layer: event.layer,
        }
    }

    /// The widget that owns `layer`: the nearest whose root layer contains it.
    fn widget_at(&self, ui: &SceneProxy, layer: LayerId) -> Option<WidgetId> {
        let mut current = Some(layer);
        while let Some(layer) = current {
            if let Some(&id) = self.layers.get(&layer) {
                return Some(id);
            }
            current = ui.parent(layer);
        }
        None
    }

    /// The widget and its ancestors, the widget first.
    fn ancestors(&self, id: WidgetId) -> Vec<WidgetId> {
        let mut chain = vec![id];
        while let Some(parent) = self.node(*chain.last().expect("not empty")).parent {
            chain.push(parent);
        }
        chain
    }
}

#[cfg(test)]
mod tests;
