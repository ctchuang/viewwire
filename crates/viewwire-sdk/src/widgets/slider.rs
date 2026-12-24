use std::sync::Arc;

use super::{
    Constraints, EventCx, LayoutCx, OneWidget, Response, Size, Widget, WidgetMut, WidgetPointer,
    WidgetView,
};
use crate::{
    Color, GestureEvent, GesturePhase, GestureValue, LayerId, PointerPhase, Props, SceneProxy,
    Shadow, Transform, Transition, rect, rgba,
};

/// Colors of a slider.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SliderStyle {
    /// The track to the right of the knob.
    pub track: Color,
    /// The track to the left of the knob, which shows the value.
    pub fill: Color,
    pub knob: Color,
}

/// The knob's diameter, which is also the slider's height.
pub const KNOB_SIZE: f32 = 28.0;
/// The track's thickness.
const TRACK_HEIGHT: f32 = 4.0;
/// The slider's width unless its sizing says otherwise.
const DEFAULT_WIDTH: f32 = 200.0;

type OnChange<M> = Arc<dyn Fn(f32) -> M + Send + Sync>;

/// Chooses a value from 0 to 1 by dragging a knob along a track, or by
/// pressing the track where the value should be. Sends a message each time
/// the value changes.
///
/// The value is a gesture value: the display moves the knob and the fill
/// with the finger by itself, without waiting for the app, and tells the
/// app the value as it changes.
pub struct Slider<M> {
    value: f32,
    style: SliderStyle,
    on_change: Option<OnChange<M>>,
    dragging: bool,
    width: f32,
    /// How the knob moves to a value the app sets, if it glides.
    transition: Option<Transition>,
    layers: Option<Parts>,
}

#[derive(Clone, Copy)]
struct Parts {
    /// The widget's root layer, the handle of the gesture value.
    root: LayerId,
    track: LayerId,
    fill: LayerId,
    knob: LayerId,
}

impl<M> Slider<M> {
    pub fn new(value: f32, style: SliderStyle) -> Slider<M> {
        Slider {
            value: value.clamp(0.0, 1.0),
            style,
            on_change: None,
            dragging: false,
            width: 0.0,
            transition: None,
            layers: None,
        }
    }

    /// The message to send with the new value when the value changes.
    pub fn on_change(mut self, message: impl Fn(f32) -> M + Send + Sync + 'static) -> Slider<M> {
        self.on_change = Some(Arc::new(message));
        self
    }

    pub fn value(&self) -> f32 {
        self.value
    }

    pub fn is_dragging(&self) -> bool {
        self.dragging
    }

    /// Places the track, the fill, and the knob, and gives the root layer
    /// the gesture value that moves the knob and stretches the fill.
    fn arrange(&self, ui: &mut SceneProxy) {
        let Some(parts) = self.layers else {
            return;
        };
        let track_y = (KNOB_SIZE - TRACK_HEIGHT) / 2.0;
        let travel = (self.width - KNOB_SIZE).max(0.0);
        let track = rect(KNOB_SIZE / 2.0, track_y, travel, TRACK_HEIGHT);
        ui.set(parts.track, Props::new().frame(track));
        // The fill covers the track, scaled from its left edge to end at
        // the knob's center.
        ui.set(parts.fill, Props::new().frame(track));
        ui.set(
            parts.knob,
            Props::new().frame(rect(0.0, 0.0, KNOB_SIZE, KNOB_SIZE)),
        );
        let from_left = Transform::new().anchor(0.0, 0.5);
        let scale_x = |x| Props::new().transform(from_left.scale(x, 1.0));
        let move_x = |x| Props::new().transform(Transform::new().translate(x, 0.0, 0.0));
        // The knob's center follows the pointer. A slider too narrow to
        // move still needs two different ends.
        let start = KNOB_SIZE / 2.0;
        let mut gesture = GestureValue::horizontal(start, start + travel.max(1.0), self.value)
            .bind(parts.fill, scale_x(0.0), scale_x(1.0))
            .bind(parts.knob, move_x(0.0), move_x(travel));
        if let Some(transition) = self.transition {
            gesture = gesture.transition(transition);
        }
        ui.set_gesture_value(parts.root, gesture);
    }

    /// Colors the track, the fill, and the knob, at once or with
    /// `transition`.
    fn color(&self, ui: &mut SceneProxy, transition: Option<Transition>) {
        let Some(parts) = self.layers else {
            return;
        };
        for (layer, color) in [
            (parts.track, self.style.track),
            (parts.fill, self.style.fill),
            (parts.knob, self.style.knob),
        ] {
            let props = Props::new().background_color(color);
            match transition {
                Some(transition) => ui.animate(layer, props, transition),
                None => ui.set(layer, props),
            }
        }
    }
}

impl<M: Send + 'static> Widget<M> for Slider<M> {
    fn mount(&mut self, ui: &mut SceneProxy, layer: LayerId) {
        let rounded = Props::new().corner_radius(TRACK_HEIGHT / 2.0);
        let track = ui.create_layer(rounded.clone());
        let fill = ui.create_layer(rounded);
        let knob = ui.create_layer(
            Props::new()
                .corner_radius(KNOB_SIZE / 2.0)
                .shadow(Shadow::new(rgba(0.0, 0.0, 0.0, 0.3), 0.0, 1.0, 4.0)),
        );
        ui.set_children(layer, &[track, fill, knob]);
        self.layers = Some(Parts {
            root: layer,
            track,
            fill,
            knob,
        });
        self.color(ui, None);
    }

    fn measure(&mut self, _cx: &mut LayoutCx<'_, M>, constraints: Constraints) -> Size {
        constraints.constrain(Size::new(DEFAULT_WIDTH, KNOB_SIZE))
    }

    fn place(&mut self, cx: &mut LayoutCx<'_, M>, size: Size) {
        self.width = size.width;
        self.arrange(cx.ui());
    }

    fn pointer(&mut self, _cx: &mut EventCx<'_, M>, event: &WidgetPointer) -> Response {
        // The display drags the value; the slider only keeps the pointer
        // from reaching the widgets around it.
        match event.phase {
            PointerPhase::Down => Response::Capture,
            _ => Response::Handled,
        }
    }

    fn gesture(&mut self, cx: &mut EventCx<'_, M>, event: &GestureEvent) {
        self.dragging = event.phase != GesturePhase::Ended;
        if event.value == self.value {
            return;
        }
        self.value = event.value;
        if let Some(on_change) = &self.on_change {
            cx.send(on_change(event.value));
        }
    }
}

impl<M: Send + 'static> WidgetMut<'_, Slider<M>, M> {
    /// Moves the knob to `value`, from 0 to 1, without sending a message.
    /// While the slider is being dragged, the knob stays under the finger.
    pub fn set_value(&mut self, value: f32) {
        self.move_to(value, None);
    }

    /// Glides the knob to `value` with `transition`, without sending a
    /// message. Only the transition's duration and easing are used.
    pub fn animate_value(&mut self, value: f32, transition: Transition) {
        self.move_to(value, Some(super::gesture_transition(transition)));
    }

    fn move_to(&mut self, value: f32, transition: Option<Transition>) {
        let value = value.clamp(0.0, 1.0);
        let (slider, ui) = self.widget_and_ui();
        if slider.value != value {
            slider.value = value;
            slider.transition = transition;
            slider.arrange(ui);
        }
    }

    pub fn set_style(&mut self, style: SliderStyle) {
        self.restyle(style, None);
    }

    /// Changes the colors with `transition`.
    pub fn animate_style(&mut self, style: SliderStyle, transition: Transition) {
        self.restyle(style, Some(transition));
    }

    fn restyle(&mut self, style: SliderStyle, transition: Option<Transition>) {
        let (slider, ui) = self.widget_and_ui();
        slider.style = style;
        slider.color(ui, transition);
    }
}

impl<M: 'static> OneWidget for Slider<M> {}

impl<M: Send + 'static> WidgetView<M> for Slider<M> {
    type Widget = Slider<M>;

    fn make_widget(&self) -> Slider<M> {
        let mut widget = Slider::new(self.value, self.style);
        widget.on_change = self.on_change.clone();
        widget
    }

    /// The widget takes the value of the app's state. The display moves the
    /// widget's value first and the state follows with each message, so
    /// the two agree unless the app chose another value.
    fn reconcile_widget(&self, previous: &Slider<M>, widget: &mut WidgetMut<'_, Slider<M>, M>) {
        widget.set_value(self.value);
        if self.style != previous.style {
            widget.set_style(self.style);
        }
        widget.widget().on_change = self.on_change.clone();
    }

    /// The knob glides to a value the app chose, and the colors change
    /// with the transition too.
    fn reconcile_widget_animated(
        &self,
        previous: &Slider<M>,
        widget: &mut WidgetMut<'_, Slider<M>, M>,
        transition: Transition,
    ) {
        widget.animate_value(self.value, transition);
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
    use crate::widgets::{Align, Length, Sizing, Stack, WidgetRef, Widgets};
    use crate::{PointerEvent, hex};

    const STYLE: SliderStyle = SliderStyle {
        track: hex(0x444444),
        fill: hex(0x3388ff),
        knob: hex(0xffffff),
    };

    /// A slider 228 wide, so 200 of travel, at the top left of the
    /// viewport, that sends its value in hundredths.
    struct Harness {
        ui: SceneProxy,
        scene: Scene,
        widgets: Widgets<u32>,
        slider: WidgetRef<Slider<u32>>,
    }

    impl Harness {
        fn new(value: f32) -> Harness {
            let mut ui = SceneProxy::new();
            let mut widgets = Widgets::new();
            let root = widgets.add(&mut ui, Stack::new().align(Align::Start, Align::Start));
            let slider =
                Slider::new(value, STYLE).on_change(|value| (value * 100.0).round() as u32);
            let slider = widgets.add(&mut ui, slider);
            widgets.set_sizing(
                slider,
                Sizing::new(Length::Fixed(200.0 + KNOB_SIZE), Length::Fit),
            );
            widgets.set_children(&mut ui, root, &[slider.id()]);
            widgets.set_root(&mut ui, root);
            let mut harness = Harness {
                ui,
                scene: Scene::new(),
                widgets,
                slider,
            };
            harness.sync();
            harness
        }

        fn sync(&mut self) {
            self.widgets.layout(&mut self.ui);
            if let Some(transaction) = self.ui.take_transaction() {
                self.scene
                    .apply(&transaction, 0.0)
                    .expect("display rejected");
            }
        }

        fn pointer(&mut self, phase: PointerPhase, x: f32) -> Vec<u32> {
            let y = KNOB_SIZE / 2.0;
            let event = PointerEvent {
                phase,
                pointer_id: 1,
                x,
                y,
                layer: self.scene.hit_test(x, y, 0.0).and_then(LayerId::from_wire),
            };
            let mut messages = self.widgets.pointer(&mut self.ui, &event);
            // The display drags the gesture value and reports it after the
            // pointer event.
            self.display_pointer(phase, x);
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
        fn display_pointer(&mut self, phase: PointerPhase, x: f32) {
            let y = KNOB_SIZE / 2.0;
            let layer = self.scene.hit_test(x, y, 0.0);
            let phase = match phase {
                PointerPhase::Down => DisplayPhase::Down,
                PointerPhase::Up => DisplayPhase::Up,
                PointerPhase::Cancel => DisplayPhase::Cancel,
                PointerPhase::Move => DisplayPhase::Move,
                PointerPhase::Leave => DisplayPhase::Leave,
            };
            self.scene.pointer(phase, 1, layer, (x, y), 0.0);
        }

        fn value(&self) -> f32 {
            self.widgets.widget(self.slider).value()
        }

        /// Where the display draws the knob's left edge: the knob is the
        /// only white layer.
        fn knob_x(&self) -> f32 {
            let mut commands = Vec::new();
            self.scene.draw(0.0, &mut commands);
            commands
                .iter()
                .find_map(|command| match command {
                    DrawCommand::Fill { quad, color, .. } if color.red == 1.0 => {
                        Some(quad.transform.apply(0.0, 0.0, 0.0)[0])
                    }
                    _ => None,
                })
                .expect("the knob")
        }
    }

    #[test]
    fn the_knob_starts_at_the_value() {
        let harness = Harness::new(0.25);
        assert_eq!(harness.knob_x(), 50.0);
    }

    #[test]
    fn pressing_the_track_moves_the_knob_there() {
        let mut harness = Harness::new(0.0);
        // The knob's center follows the pointer: 14 + 150 is three quarters.
        let messages = harness.pointer(PointerPhase::Down, KNOB_SIZE / 2.0 + 150.0);
        assert_eq!(messages, vec![75]);
        assert_eq!(harness.value(), 0.75);
        assert_eq!(harness.knob_x(), 150.0);
        assert!(
            harness
                .pointer(PointerPhase::Up, KNOB_SIZE / 2.0 + 150.0)
                .is_empty()
        );
    }

    #[test]
    fn dragging_follows_the_pointer_even_outside_the_slider() {
        let mut harness = Harness::new(0.5);
        let start = KNOB_SIZE / 2.0 + 100.0;
        assert!(harness.pointer(PointerPhase::Down, start).is_empty());
        assert_eq!(harness.pointer(PointerPhase::Move, start + 20.0), vec![60]);
        // Far past the end, the value stops at 1.
        assert_eq!(harness.pointer(PointerPhase::Move, 1000.0), vec![100]);
        assert_eq!(harness.knob_x(), 200.0);
        assert!(harness.pointer(PointerPhase::Up, 1000.0).is_empty());
        assert!(!harness.widgets.widget(harness.slider).is_dragging());
    }

    #[test]
    fn the_knob_follows_the_finger_before_the_app_hears_it() {
        let mut harness = Harness::new(0.0);
        harness.display_pointer(PointerPhase::Down, KNOB_SIZE / 2.0 + 50.0);
        assert_eq!(harness.knob_x(), 50.0);
        harness.display_pointer(PointerPhase::Move, KNOB_SIZE / 2.0 + 120.0);
        assert_eq!(harness.knob_x(), 120.0);
        assert_eq!(harness.value(), 0.0, "the app has not heard yet");
    }

    #[test]
    fn the_app_cannot_move_the_knob_from_under_the_finger() {
        let mut harness = Harness::new(0.0);
        harness.pointer(PointerPhase::Down, KNOB_SIZE / 2.0 + 50.0);
        harness
            .widgets
            .get(&mut harness.ui, harness.slider)
            .set_value(1.0);
        harness.sync();
        assert_eq!(harness.knob_x(), 50.0);
        // The release reports where the finger left it, which is a change
        // from the value the app set.
        let messages = harness.pointer(PointerPhase::Up, KNOB_SIZE / 2.0 + 50.0);
        assert_eq!(messages, vec![25]);
        assert_eq!(harness.value(), 0.25);
        assert!(!harness.widgets.widget(harness.slider).is_dragging());
    }

    #[test]
    fn setting_the_value_moves_the_knob_without_a_message() {
        let mut harness = Harness::new(0.0);
        harness
            .widgets
            .get(&mut harness.ui, harness.slider)
            .set_value(2.0);
        harness.sync();
        assert_eq!(harness.value(), 1.0);
        assert_eq!(harness.knob_x(), 200.0);
    }

    /// A slider whose value the app sets, gliding to it.
    struct Gliding(f32);

    impl crate::App for Gliding {
        type Message = f32;

        fn update(&mut self, value: f32, _: &mut crate::widgets::Commands<f32>) {
            self.0 = value;
        }

        fn view(&self) -> impl crate::widgets::View<f32> + use<> {
            use crate::widgets::ViewExt;
            Slider::new(self.0, STYLE)
                .on_change(|value| value)
                .animate(Transition::new(1000, crate::easing::LINEAR))
        }
    }

    #[test]
    fn an_animated_view_glides_the_knob_to_the_value_the_app_sets() {
        use crate::SceneGraphApp;
        use crate::widgets::{ImperativeAdapter, ViewAdapter};
        let mut ui = SceneProxy::new();
        let mut scene = Scene::new();
        let mut app = ImperativeAdapter::new(ViewAdapter::new(Gliding(0.0)));
        app.start(&mut ui);
        scene.apply(&ui.take_transaction().unwrap(), 0.0).unwrap();
        let knob_x = |scene: &Scene, now: f64| {
            let mut commands = Vec::new();
            scene.draw(now, &mut commands);
            commands
                .iter()
                .find_map(|command| match command {
                    DrawCommand::Fill { quad, color, .. } if color.red == 1.0 => {
                        Some(quad.transform.apply(0.0, 0.0, 0.0)[0])
                    }
                    _ => None,
                })
                .expect("the knob")
        };
        assert_eq!(knob_x(&scene, 0.0), 0.0);

        app.app_mut().app_mut().0 = 1.0;
        app.tick(&mut ui);
        scene.apply(&ui.take_transaction().unwrap(), 0.0).unwrap();
        let end = knob_x(&scene, 1000.0);
        assert!(end > 0.0);
        assert!((knob_x(&scene, 500.0) - end / 2.0).abs() < 0.5);
    }
}
