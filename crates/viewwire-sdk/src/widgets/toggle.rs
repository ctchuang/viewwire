use std::sync::Arc;

use super::{
    Constraints, EventCx, LayoutCx, OneWidget, Response, Size, Widget, WidgetMut, WidgetPointer,
    WidgetView,
};
use crate::{
    Color, GestureEvent, GesturePhase, GestureValue, LayerId, PointerPhase, Props, SceneProxy,
    Shadow, Transform, Transition, easing, rect, rgba,
};

/// Colors of a toggle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToggleStyle {
    pub off: Color,
    pub on: Color,
    pub knob: Color,
}

const WIDTH: f32 = 52.0;
const HEIGHT: f32 = 32.0;
/// Space between the knob and the edges of the track.
const INSET: f32 = 2.0;
const KNOB: f32 = HEIGHT - 2.0 * INSET;
/// How far the knob moves from off to on.
const TRAVEL: f32 = WIDTH - 2.0 * INSET - KNOB;
/// The knob sliding across, and the track changing color.
const SWITCH: Transition = Transition::new(200, easing::EASE_IN_OUT);

type OnChange<M> = Arc<dyn Fn(bool) -> M + Send + Sync>;

/// A switch that is on or off, and flips when tapped. Its knob can also be
/// dragged across. Sends a message with the new state each time it flips.
///
/// Its state is a gesture value with snap points at off and on: the
/// display flips it when tapped and moves the knob with a drag by itself,
/// without waiting for the app, and tells the app where it settled. The
/// app can set it back with [`WidgetMut::set_on`].
pub struct Toggle<M> {
    on: bool,
    style: ToggleStyle,
    on_change: Option<OnChange<M>>,
    /// How the knob slides: its own unless an animated view gives one.
    transition: Transition,
    layers: Option<(LayerId, LayerId)>,
}

impl<M> Toggle<M> {
    pub fn new(on: bool, style: ToggleStyle) -> Toggle<M> {
        Toggle {
            on,
            style,
            on_change: None,
            transition: SWITCH,
            layers: None,
        }
    }

    /// The message to send with the new state when the toggle flips.
    pub fn on_change(mut self, message: impl Fn(bool) -> M + Send + Sync + 'static) -> Toggle<M> {
        self.on_change = Some(Arc::new(message));
        self
    }

    pub fn is_on(&self) -> bool {
        self.on
    }

    /// Gives the root layer the gesture value that moves the knob and
    /// colors the track, at the current state.
    fn set_gesture_value(&self, ui: &mut SceneProxy) {
        let Some((root, knob)) = self.layers else {
            return;
        };
        let move_x = |x| Props::new().transform(Transform::new().translate(x, 0.0, 0.0));
        let start = INSET + KNOB / 2.0;
        let gesture =
            GestureValue::horizontal(start, start + TRAVEL, if self.on { 1.0 } else { 0.0 })
                .relative()
                .snap_points(&[0.0, 1.0])
                .tap_to_next_snap_point()
                .transition(self.transition)
                .bind(knob, move_x(0.0), move_x(TRAVEL))
                .bind(
                    root,
                    Props::new().background_color(self.style.off),
                    Props::new().background_color(self.style.on),
                );
        ui.set_gesture_value(root, gesture);
    }
}

impl<M: Send + 'static> Widget<M> for Toggle<M> {
    fn mount(&mut self, ui: &mut SceneProxy, layer: LayerId) {
        ui.set(layer, Props::new().corner_radius(HEIGHT / 2.0));
        let knob = ui.create_layer(
            Props::new()
                .frame(rect(INSET, INSET, KNOB, KNOB))
                .background_color(self.style.knob)
                .corner_radius(KNOB / 2.0)
                .shadow(Shadow::new(rgba(0.0, 0.0, 0.0, 0.3), 0.0, 1.0, 3.0)),
        );
        ui.set_children(layer, &[knob]);
        self.layers = Some((layer, knob));
        self.set_gesture_value(ui);
    }

    fn measure(&mut self, _cx: &mut LayoutCx<'_, M>, constraints: Constraints) -> Size {
        constraints.constrain(Size::new(WIDTH, HEIGHT))
    }

    fn place(&mut self, _cx: &mut LayoutCx<'_, M>, _size: Size) {}

    fn pointer(&mut self, _cx: &mut EventCx<'_, M>, event: &WidgetPointer) -> Response {
        // The display flips and drags the value; the toggle only keeps the
        // pointer from reaching the widgets around it.
        match event.phase {
            PointerPhase::Down => Response::Capture,
            _ => Response::Handled,
        }
    }

    fn gesture(&mut self, cx: &mut EventCx<'_, M>, event: &GestureEvent) {
        if event.phase != GesturePhase::Ended {
            return;
        }
        let on = event.value >= 0.5;
        if on == self.on {
            return;
        }
        self.on = on;
        if let Some(on_change) = &self.on_change {
            cx.send(on_change(on));
        }
    }
}

impl<M: Send + 'static> WidgetMut<'_, Toggle<M>, M> {
    /// Turns the toggle on or off, without sending a message. The knob
    /// slides there, unless a finger holds it.
    pub fn set_on(&mut self, on: bool) {
        self.slide(on, SWITCH);
    }

    /// Turns the toggle on or off as [`WidgetMut::set_on`] does, sliding
    /// the knob with `transition` instead of the toggle's own; flips and
    /// releases then slide with it too.
    pub fn animate_on(&mut self, on: bool, transition: Transition) {
        self.slide(on, super::gesture_transition(transition));
    }

    fn slide(&mut self, on: bool, transition: Transition) {
        let (toggle, ui) = self.widget_and_ui();
        if toggle.on != on || toggle.transition != transition {
            toggle.on = on;
            toggle.transition = transition;
            toggle.set_gesture_value(ui);
        }
    }

    pub fn set_style(&mut self, style: ToggleStyle) {
        self.restyle(style, None);
    }

    /// Changes the colors, the knob's with `transition`. The track takes
    /// its colors from the gesture value, which changes at once.
    pub fn animate_style(&mut self, style: ToggleStyle, transition: Transition) {
        self.restyle(style, Some(transition));
    }

    fn restyle(&mut self, style: ToggleStyle, transition: Option<Transition>) {
        let (toggle, ui) = self.widget_and_ui();
        toggle.style = style;
        if let Some((_, knob)) = toggle.layers {
            let props = Props::new().background_color(style.knob);
            match transition {
                Some(transition) => ui.animate(knob, props, transition),
                None => ui.set(knob, props),
            }
        }
        toggle.set_gesture_value(ui);
    }
}

impl<M: 'static> OneWidget for Toggle<M> {}

impl<M: Send + 'static> WidgetView<M> for Toggle<M> {
    type Widget = Toggle<M>;

    fn make_widget(&self) -> Toggle<M> {
        let mut widget = Toggle::new(self.on, self.style);
        widget.on_change = self.on_change.clone();
        widget
    }

    /// The widget takes the value of the app's state. The display moves the
    /// widget's value first and the state follows with each message, so
    /// the two agree unless the app chose another value.
    fn reconcile_widget(&self, previous: &Toggle<M>, widget: &mut WidgetMut<'_, Toggle<M>, M>) {
        widget.set_on(self.on);
        if self.style != previous.style {
            widget.set_style(self.style);
        }
        widget.widget().on_change = self.on_change.clone();
    }

    /// The knob slides with the view's transition, and the knob's color
    /// changes with it.
    fn reconcile_widget_animated(
        &self,
        previous: &Toggle<M>,
        widget: &mut WidgetMut<'_, Toggle<M>, M>,
        transition: Transition,
    ) {
        widget.animate_on(self.on, transition);
        if self.style != previous.style {
            widget.animate_style(self.style, transition);
        }
        widget.widget().on_change = self.on_change.clone();
    }
}

#[cfg(test)]
mod tests {
    use viewwire_display::{
        DrawCommand, GesturePhase as DisplayGesturePhase, PointerPhase as DisplayPhase, Scene,
    };

    use super::*;
    use crate::widgets::{Align, Stack, WidgetRef, Widgets};
    use crate::{PointerEvent, hex};

    const STYLE: ToggleStyle = ToggleStyle {
        off: hex(0x444444),
        on: hex(0x33cc66),
        knob: hex(0xffffff),
    };

    /// A toggle at the top left of the viewport, that sends its state.
    struct Harness {
        ui: SceneProxy,
        scene: Scene,
        widgets: Widgets<bool>,
        toggle: WidgetRef<Toggle<bool>>,
        now: f64,
    }

    impl Harness {
        fn new(on: bool) -> Harness {
            let mut ui = SceneProxy::new();
            let mut widgets = Widgets::new();
            let root = widgets.add(&mut ui, Stack::new().align(Align::Start, Align::Start));
            let toggle = widgets.add(&mut ui, Toggle::new(on, STYLE).on_change(|on| on));
            widgets.set_children(&mut ui, root, &[toggle.id()]);
            widgets.set_root(&mut ui, root);
            let mut harness = Harness {
                ui,
                scene: Scene::new(),
                widgets,
                toggle,
                now: 0.0,
            };
            harness.sync();
            harness
        }

        /// Applies the changes, and lets their animations finish.
        fn sync(&mut self) {
            self.widgets.layout(&mut self.ui);
            if let Some(transaction) = self.ui.take_transaction() {
                self.scene
                    .apply(&transaction, self.now)
                    .expect("display rejected");
            }
            self.now += 1000.0;
        }

        fn tap(&mut self, at: (f32, f32)) -> Vec<bool> {
            let mut messages = self.pointer(PointerPhase::Down, at);
            messages.extend(self.pointer(PointerPhase::Up, at));
            messages
        }

        /// Reports a pointer event as the display does: to its scene, which
        /// drags gesture values, then to the widgets, then the gesture
        /// values that changed.
        fn pointer(&mut self, phase: PointerPhase, (x, y): (f32, f32)) -> Vec<bool> {
            let layer = self.scene.hit_test(x, y, self.now);
            let event = PointerEvent {
                phase,
                pointer_id: 1,
                x,
                y,
                layer: layer.and_then(LayerId::from_wire),
            };
            self.display_pointer(phase, (x, y));
            let mut messages = self.widgets.pointer(&mut self.ui, &event);
            for event in self.scene.take_gesture_events() {
                let event = GestureEvent {
                    phase: match event.phase {
                        DisplayGesturePhase::Began => GesturePhase::Began,
                        DisplayGesturePhase::Changed => GesturePhase::Changed,
                        DisplayGesturePhase::Ended => GesturePhase::Ended,
                    },
                    layer: LayerId::from_wire(event.layer).expect("a layer"),
                    value: event.value,
                    span: event.span,
                };
                messages.extend(self.widgets.gesture(&mut self.ui, &event));
            }
            self.sync();
            messages
        }

        /// What the display does with a pointer event by itself.
        fn display_pointer(&mut self, phase: PointerPhase, (x, y): (f32, f32)) {
            let layer = self.scene.hit_test(x, y, self.now);
            let phase = match phase {
                PointerPhase::Down => DisplayPhase::Down,
                PointerPhase::Up => DisplayPhase::Up,
                PointerPhase::Cancel => DisplayPhase::Cancel,
                PointerPhase::Move => DisplayPhase::Move,
                PointerPhase::Leave => DisplayPhase::Leave,
            };
            self.scene.pointer(phase, 1, layer, (x, y), self.now);
        }

        /// Where the display draws the knob's left edge, and the green of
        /// the track, which tells the colors apart.
        fn drawn(&self) -> (f32, f32) {
            let mut commands = Vec::new();
            self.scene.draw(self.now, &mut commands);
            let fills: Vec<_> = commands
                .iter()
                .filter_map(|command| match command {
                    DrawCommand::Fill { quad, color, .. } => {
                        Some((quad.transform.apply(0.0, 0.0, 0.0)[0], color.green))
                    }
                    _ => None,
                })
                .collect();
            let [(_, track), (knob, _)] = fills[..] else {
                panic!("expected the track and the knob, got {fills:?}");
            };
            (knob, track)
        }
    }

    #[test]
    fn a_tap_flips_the_toggle() {
        let mut harness = Harness::new(false);
        assert_eq!(harness.drawn(), (INSET, STYLE.off.green));
        assert_eq!(harness.tap((10.0, 10.0)), vec![true]);
        assert!(harness.widgets.widget(harness.toggle).is_on());
        assert_eq!(harness.drawn(), (INSET + TRAVEL, STYLE.on.green));
        assert_eq!(harness.tap((10.0, 10.0)), vec![false]);
        assert_eq!(harness.drawn(), (INSET, STYLE.off.green));
    }

    #[test]
    fn the_display_flips_it_before_the_app_hears_the_tap() {
        let mut harness = Harness::new(false);
        for phase in [PointerPhase::Down, PointerPhase::Up] {
            harness.display_pointer(phase, (10.0, 10.0));
        }
        harness.now += 1000.0;
        assert_eq!(harness.drawn(), (INSET + TRAVEL, STYLE.on.green));
        assert!(!harness.widgets.widget(harness.toggle).is_on());
    }

    #[test]
    fn the_knob_follows_a_drag_and_settles_on_the_nearer_side() {
        let mut harness = Harness::new(false);
        let mut messages = harness.pointer(PointerPhase::Down, (10.0, 10.0));
        // Past halfway, then back short of it: off is nearer.
        messages.extend(harness.pointer(PointerPhase::Move, (25.0, 10.0)));
        assert_eq!(harness.drawn().0, INSET + 15.0);
        messages.extend(harness.pointer(PointerPhase::Move, (18.0, 10.0)));
        messages.extend(harness.pointer(PointerPhase::Up, (18.0, 10.0)));
        assert!(messages.is_empty());
        assert_eq!(harness.drawn(), (INSET, STYLE.off.green));
        // Dragged past halfway, even off the toggle, it turns on.
        harness.pointer(PointerPhase::Down, (10.0, 10.0));
        harness.pointer(PointerPhase::Move, (300.0, 10.0));
        assert_eq!(harness.pointer(PointerPhase::Up, (300.0, 10.0)), vec![true]);
        assert_eq!(harness.drawn(), (INSET + TRAVEL, STYLE.on.green));
    }

    #[test]
    fn the_app_can_turn_it_on_and_off() {
        let mut harness = Harness::new(false);
        harness
            .widgets
            .get(&mut harness.ui, harness.toggle)
            .set_on(true);
        harness.sync();
        assert_eq!(harness.drawn(), (INSET + TRAVEL, STYLE.on.green));
    }
}
