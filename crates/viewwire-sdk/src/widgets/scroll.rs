use std::collections::HashMap;

use super::{
    Constraints, DRAG_SLOP, EventCx, LayoutCx, OneWidget, Response, Size, Widget, WidgetMut,
    WidgetPointer, WidgetView,
};
use crate::{
    Deceleration, GestureEvent, GestureValue, LayerId, PointerPhase, Props, SceneProxy, Transform,
};

/// Shows a part of its child, the content, which a finger, a mouse, or a
/// wheel scrolls along one axis.
///
/// The view clips the content to its frame. Across the axis, the content
/// is measured within the view's constraints; along it, it takes the length
/// it needs, and the view takes as much of that as its constraints allow.
///
/// The offset is a gesture value: the display scrolls the content by itself,
/// with momentum after a fling, without waiting for the app, and tells the
/// app where it will stop. The content's transform is the offset, so its
/// own transform is not shown. A press on the content goes to it as usual,
/// unless the pointer moves beyond [`DRAG_SLOP`] along the axis, which
/// makes it a scroll: the content's widgets then get a cancellation.
///
/// As a view, it describes only the axis: where the content is scrolled
/// is the widget's, moved by the display, and stays when the view is
/// reconciled.
pub struct ScrollView {
    vertical: bool,
    /// How far the content is scrolled, in logical pixels.
    offset: f32,
    /// How far it can be scrolled: the content's length less the view's.
    range: f32,
    layer: Option<LayerId>,
    /// The content's layer and the range and offset last sent with it.
    sent: Option<(LayerId, f32, f32)>,
    /// Where each pointer that may start a scroll went down.
    presses: HashMap<u32, (f32, f32)>,
}

impl ScrollView {
    /// A view that scrolls up and down.
    pub fn vertical() -> ScrollView {
        ScrollView::new(true)
    }

    /// A view that scrolls left and right.
    pub fn horizontal() -> ScrollView {
        ScrollView::new(false)
    }

    fn new(vertical: bool) -> ScrollView {
        ScrollView {
            vertical,
            offset: 0.0,
            range: 0.0,
            layer: None,
            sent: None,
            presses: HashMap::new(),
        }
    }

    /// How far the content is scrolled, in logical pixels, as the app last
    /// heard: where the display said it will stop.
    pub fn offset(&self) -> f32 {
        self.offset
    }

    /// How far the content can be scrolled, in logical pixels.
    pub fn range(&self) -> f32 {
        self.range
    }

    fn along(&self, size: Size) -> f32 {
        if self.vertical {
            size.height
        } else {
            size.width
        }
    }

    /// Gives the view's layer the gesture value that moves `content`, if it
    /// changed since it was last sent.
    fn send(&mut self, ui: &mut SceneProxy, content: LayerId) {
        let Some(layer) = self.layer else {
            return;
        };
        if self.sent == Some((content, self.range, self.offset)) {
            return;
        }
        self.sent = Some((content, self.range, self.offset));
        let shift = |by: f32| {
            let (x, y) = if self.vertical { (0.0, by) } else { (by, 0.0) };
            Props::new().transform(Transform::new().translate(x, y, 0.0))
        };
        // Dragging toward the start scrolls toward the end. Content that
        // fits does not move, but the range must not be empty.
        let end = -self.range.max(1.0);
        let value = if self.range > 0.0 {
            self.offset / self.range
        } else {
            0.0
        };
        let gesture = if self.vertical {
            GestureValue::vertical(0.0, end, value)
        } else {
            GestureValue::horizontal(0.0, end, value)
        };
        let gesture = gesture
            .relative()
            .momentum(Deceleration::NORMAL)
            .wheel()
            .bind(content, shift(0.0), shift(-self.range));
        ui.set_gesture_value(layer, gesture);
    }

    /// Changes the offset, kept within the range, and moves the content
    /// there.
    fn scroll_to(&mut self, ui: &mut SceneProxy, offset: f32) {
        self.offset = offset.clamp(0.0, self.range);
        if let Some((content, _, _)) = self.sent {
            self.send(ui, content);
        }
    }
}

impl<M: 'static> Widget<M> for ScrollView {
    fn mount(&mut self, ui: &mut SceneProxy, layer: LayerId) {
        ui.set(layer, Props::new().clips_children(true));
        self.layer = Some(layer);
    }

    fn measure(&mut self, cx: &mut LayoutCx<'_, M>, constraints: Constraints) -> Size {
        let children = cx.children();
        assert!(children.len() <= 1, "a scroll view has one child");
        let Some(&content) = children.first() else {
            return constraints.constrain(Size::ZERO);
        };
        let mut inner = constraints.loosen();
        if self.vertical {
            inner.max.height = f32::INFINITY;
        } else {
            inner.max.width = f32::INFINITY;
        }
        let size = cx.measure(content, inner);
        constraints.constrain(size)
    }

    fn place(&mut self, cx: &mut LayoutCx<'_, M>, size: Size) {
        let Some(&content) = cx.children().first() else {
            return;
        };
        cx.place(content, 0.0, 0.0);
        self.range = (self.along(cx.size(content)) - self.along(size)).max(0.0);
        self.offset = self.offset.clamp(0.0, self.range);
        let layer = cx.child_layer(content);
        self.send(cx.ui(), layer);
    }

    fn intercept(&mut self, _cx: &mut EventCx<'_, M>, event: &WidgetPointer) -> bool {
        match event.phase {
            PointerPhase::Down => {
                self.presses.insert(event.pointer_id, (event.x, event.y));
                false
            }
            PointerPhase::Move => {
                let Some(&(x, y)) = self.presses.get(&event.pointer_id) else {
                    return false;
                };
                let moved = if self.vertical {
                    event.y - y
                } else {
                    event.x - x
                };
                // The display is scrolling: the content's press is over.
                let scrolls = moved.abs() > DRAG_SLOP;
                if scrolls {
                    self.presses.remove(&event.pointer_id);
                }
                scrolls
            }
            _ => {
                self.presses.remove(&event.pointer_id);
                false
            }
        }
    }

    fn pointer(&mut self, _cx: &mut EventCx<'_, M>, event: &WidgetPointer) -> Response {
        // The display scrolls; the view only keeps the pointer from reaching
        // the widgets around it.
        match event.phase {
            PointerPhase::Down => Response::Capture,
            _ => Response::Handled,
        }
    }

    fn gesture(&mut self, _cx: &mut EventCx<'_, M>, event: &GestureEvent) {
        // In pixels, as the display measured it: the range may have
        // changed since, when the content did.
        self.offset = (event.value * event.span).clamp(0.0, self.range);
        if let Some((content, range, _)) = self.sent {
            // What the display has already: no need to send it back.
            self.sent = Some((content, range, self.offset));
        }
    }
}

impl OneWidget for ScrollView {}

impl<M: 'static> WidgetView<M> for ScrollView {
    type Widget = ScrollView;

    fn make_widget(&self) -> ScrollView {
        ScrollView::new(self.vertical)
    }

    /// Keeps the offset, unless the axis changed, which scrolls back to
    /// the start.
    fn reconcile_widget(&self, _previous: &ScrollView, widget: &mut WidgetMut<'_, ScrollView, M>) {
        let view = widget.widget();
        if view.vertical != self.vertical {
            view.vertical = self.vertical;
            view.offset = 0.0;
            view.sent = None;
            view.presses.clear();
            widget.request_layout();
        }
    }
}

impl<M: 'static> WidgetMut<'_, ScrollView, M> {
    /// Scrolls to `offset` logical pixels from the start, within the
    /// range, unless a finger holds the content.
    pub fn scroll_to(&mut self, offset: f32) {
        let (view, ui) = self.widget_and_ui();
        view.scroll_to(ui, offset);
    }
}

#[cfg(test)]
mod tests;
