use super::{
    Constraints, Drag, DragChange, EventCx, LayoutCx, Response, Size, Widget, WidgetMut,
    WidgetPointer,
};
use crate::{Color, LayerId, Props, SceneProxy, Shadow, rect, rgba};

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

type OnChange<M> = Box<dyn Fn(f32) -> M + Send>;

/// Chooses a value from 0 to 1 by dragging a knob along a track, or by
/// pressing the track where the value should be. Sends a message each time
/// the value changes.
///
/// The knob moves when the app answers, a round trip after the pointer
/// moved, so on a slow connection it trails the finger.
pub struct Slider<M> {
    value: f32,
    style: SliderStyle,
    on_change: Option<OnChange<M>>,
    drag: Drag,
    width: f32,
    layers: Option<Parts>,
}

#[derive(Clone, Copy)]
struct Parts {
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
            drag: Drag::new(),
            width: 0.0,
            layers: None,
        }
    }

    /// The message to send with the new value when the value changes.
    pub fn on_change(mut self, message: impl Fn(f32) -> M + Send + 'static) -> Slider<M> {
        self.on_change = Some(Box::new(message));
        self
    }

    pub fn value(&self) -> f32 {
        self.value
    }

    pub fn is_dragging(&self) -> bool {
        self.drag.is_pressed()
    }

    /// The knob's left edge for the current value.
    fn knob_x(&self) -> f32 {
        self.value * (self.width - KNOB_SIZE).max(0.0)
    }

    /// The value for a pointer at `x`, which the knob's center follows.
    fn value_at(&self, x: f32) -> f32 {
        let travel = self.width - KNOB_SIZE;
        if travel <= 0.0 {
            return self.value;
        }
        ((x - KNOB_SIZE / 2.0) / travel).clamp(0.0, 1.0)
    }

    /// Places the track, the fill, and the knob for the current value.
    fn arrange(&self, ui: &mut SceneProxy) {
        let Some(parts) = self.layers else {
            return;
        };
        let track_y = (KNOB_SIZE - TRACK_HEIGHT) / 2.0;
        let track_width = (self.width - KNOB_SIZE).max(0.0);
        let knob_x = self.knob_x();
        let track = rect(KNOB_SIZE / 2.0, track_y, track_width, TRACK_HEIGHT);
        ui.set(parts.track, Props::new().frame(track));
        let fill = rect(KNOB_SIZE / 2.0, track_y, knob_x, TRACK_HEIGHT);
        ui.set(parts.fill, Props::new().frame(fill));
        let knob = rect(knob_x, 0.0, KNOB_SIZE, KNOB_SIZE);
        ui.set(parts.knob, Props::new().frame(knob));
    }

    fn color(&self, ui: &mut SceneProxy) {
        let Some(parts) = self.layers else {
            return;
        };
        ui.set(parts.track, Props::new().background_color(self.style.track));
        ui.set(parts.fill, Props::new().background_color(self.style.fill));
        ui.set(parts.knob, Props::new().background_color(self.style.knob));
    }

    /// Moves the knob to follow a pointer at `x`, and tells the app.
    fn follow(&mut self, cx: &mut EventCx<'_, M>, x: f32)
    where
        M: 'static,
    {
        let value = self.value_at(x);
        if value == self.value {
            return;
        }
        self.value = value;
        self.arrange(cx.ui());
        if let Some(on_change) = &self.on_change {
            cx.send(on_change(value));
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
        self.layers = Some(Parts { track, fill, knob });
        self.color(ui);
    }

    fn measure(&mut self, _cx: &mut LayoutCx<'_, M>, constraints: Constraints) -> Size {
        constraints.constrain(Size::new(DEFAULT_WIDTH, KNOB_SIZE))
    }

    fn place(&mut self, cx: &mut LayoutCx<'_, M>, size: Size) {
        self.width = size.width;
        self.arrange(cx.ui());
    }

    fn pointer(&mut self, cx: &mut EventCx<'_, M>, event: &WidgetPointer) -> Response {
        match self.drag.pointer(event) {
            Some(DragChange::Pressed { x, .. }) => {
                self.follow(cx, x);
                Response::Capture
            }
            Some(DragChange::Moved { x, .. }) => {
                self.follow(cx, x);
                Response::Handled
            }
            Some(DragChange::Released { .. } | DragChange::Cancelled) => Response::Handled,
            None if self.drag.is_pressed() => Response::Handled,
            None => Response::Ignored,
        }
    }
}

impl<M: Send + 'static> WidgetMut<'_, Slider<M>, M> {
    /// Moves the knob to `value`, from 0 to 1, without sending a message.
    pub fn set_value(&mut self, value: f32) {
        let value = value.clamp(0.0, 1.0);
        let (slider, ui) = self.widget_and_ui();
        if slider.value != value {
            slider.value = value;
            slider.arrange(ui);
        }
    }

    pub fn set_style(&mut self, style: SliderStyle) {
        let (slider, ui) = self.widget_and_ui();
        slider.style = style;
        slider.color(ui);
    }
}

#[cfg(test)]
mod tests {
    use viewwire_viewer::{DrawCommand, Scene};

    use super::*;
    use crate::widgets::{Align, Length, Sizing, Stack, WidgetRef, Widgets};
    use crate::{PointerEvent, PointerPhase, hex};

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
                    .expect("viewer rejected");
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
            let messages = self.widgets.pointer(&mut self.ui, &event);
            self.sync();
            messages
        }

        fn value(&self) -> f32 {
            self.widgets.widget(self.slider).value()
        }

        /// Where the viewer draws the knob's left edge: the knob is the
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
        assert!(harness.pointer(PointerPhase::Up, 200.0).is_empty());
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
}
