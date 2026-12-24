use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

use super::{
    Constraints, DRAG_SLOP, EventCx, LayoutCx, OneWidget, Response, Size, Widget, WidgetMut,
    WidgetPointer, WidgetView,
};
use crate::{
    Deceleration, GestureEvent, GestureValue, LayerId, PointerPhase, Props, SceneProxy, Transform,
    Transition,
};

/// Names a scroll view, so that an app made of views can scroll it with a
/// command: the app makes one, keeps it in its state, gives it to the
/// view with [`ScrollView::id`], and to
/// [`Commands::scroll_to`](super::Commands::scroll_to). No two are equal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ScrollId(u64);

impl ScrollId {
    #[allow(clippy::new_without_default)]
    pub fn new() -> ScrollId {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        ScrollId(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

/// Shows a part of its child, the content, which a finger, a mouse, or a
/// wheel scrolls along one axis.
///
/// The view clips the content to its frame. Across the axis, the content
/// is measured within the view's constraints; along it, it takes the length
/// it needs, and the view takes as much of that as its constraints allow.
///
/// The offset is a gesture value: the display scrolls the content by itself,
/// with momentum after a fling, without waiting for the app, and tells the
/// app where it will stop. Content dragged or flung beyond an end follows
/// on a rubber band and springs back, unless it all fits in the view. The content's transform is the offset, so its
/// own transform is not shown. A press on the content goes to it as usual,
/// unless the pointer moves beyond [`DRAG_SLOP`] along the axis, which
/// makes it a scroll: the content's widgets then get a cancellation.
///
/// As a view, it describes only the axis and its ID: where the content is
/// scrolled is the widget's, moved by the display, and stays when the view
/// is reconciled. The app scrolls it with a command,
/// [`Commands::scroll_to`](super::Commands::scroll_to), which finds it by
/// the ID given with [`ScrollView::id`].
pub struct ScrollView {
    vertical: bool,
    id: Option<ScrollId>,
    /// Where the app asked to scroll to, and how, until the next layout,
    /// which knows how far the content can be scrolled.
    target: Option<(f32, Option<Transition>)>,
    /// How the offset sent next moves there, if not at once.
    glide: Option<Transition>,
    /// How far the content is scrolled, in logical pixels.
    offset: f32,
    /// How far it can be scrolled: the content's length less the view's.
    range: f32,
    layer: Option<LayerId>,
    /// The view's length along its axis: how far its rubber band
    /// stretches.
    length: f32,
    /// The content's layer and the range, offset, and length last sent
    /// with it.
    sent: Option<(LayerId, f32, f32, f32)>,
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
            id: None,
            target: None,
            glide: None,
            offset: 0.0,
            range: 0.0,
            length: 0.0,
            layer: None,
            sent: None,
            presses: HashMap::new(),
        }
    }

    /// Names the view, for [`Commands::scroll_to`](super::Commands::scroll_to).
    pub fn id(mut self, id: ScrollId) -> ScrollView {
        self.id = Some(id);
        self
    }

    /// The ID the view was given, if any.
    pub fn scroll_id(&self) -> Option<ScrollId> {
        self.id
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
        let sent = (content, self.range, self.offset, self.length);
        if self.sent == Some(sent) {
            return;
        }
        self.sent = Some(sent);
        let glide = self.glide.take();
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
        let mut gesture = gesture
            .relative()
            .momentum(Deceleration::NORMAL)
            .wheel()
            .rubber_band(self.length)
            .bind(content, shift(0.0), shift(-self.range));
        if let Some(transition) = glide {
            gesture = gesture.transition(transition);
        }
        ui.set_gesture_value(layer, gesture);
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
        self.length = self.along(size);
        self.range = (self.along(cx.size(content)) - self.length).max(0.0);
        if let Some((offset, transition)) = self.target.take() {
            self.offset = offset;
            self.glide = transition;
        }
        self.offset = self.offset.clamp(0.0, self.range);
        let layer = cx.child_layer(content);
        self.send(cx.ui(), layer);
        // Only the offset asked for glides, not a later one.
        self.glide = None;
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
        if let Some((content, range, _, length)) = self.sent {
            // What the display has already: no need to send it back.
            self.sent = Some((content, range, self.offset, length));
        }
    }
}

impl OneWidget for ScrollView {}

impl<M: 'static> WidgetView<M> for ScrollView {
    type Widget = ScrollView;

    fn make_widget(&self) -> ScrollView {
        ScrollView {
            id: self.id,
            ..ScrollView::new(self.vertical)
        }
    }

    /// Keeps the offset, unless the axis changed, which scrolls back to
    /// the start.
    fn reconcile_widget(&self, _previous: &ScrollView, widget: &mut WidgetMut<'_, ScrollView, M>) {
        let view = widget.widget();
        view.id = self.id;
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
    /// range, unless a finger holds the content. It happens at the next
    /// layout, so that the offset can lie in content added just before.
    pub fn scroll_to(&mut self, offset: f32) {
        self.widget().target = Some((offset, None));
        self.request_layout();
    }

    /// Like [`scroll_to`](Self::scroll_to), but the display moves the
    /// content there with `transition`, from wherever it is. Only the
    /// transition's duration and easing are used.
    pub fn glide_to(&mut self, offset: f32, transition: Transition) {
        let transition = super::gesture_transition(transition);
        self.widget().target = Some((offset, Some(transition)));
        self.request_layout();
    }
}

#[cfg(test)]
mod tests;
