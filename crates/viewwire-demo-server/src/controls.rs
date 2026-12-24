//! An app of sliders that mix a color, and a toggle that inverts it, for
//! trying the display's direct manipulation: each knob follows the finger
//! on the display, while the swatch, which the app colors as it hears the
//! values, follows a round trip later.
//!
//! It is written as a view of its state: the swatch and the percentages
//! are computed from the color, so they cannot fall out of step with it.
//! Reset sets the color itself, and the knobs glide back, since their
//! views are animated.

use viewwire_sdk::widgets::{
    Align, App, Button, ButtonStyle, Column, Commands, Element, Insets, Label, Length, Row, Sizing,
    Slider, SliderStyle, Spacer, Stack, Style, Toggle, ToggleStyle, View, ViewExt,
};
use viewwire_sdk::{Color, Font, HorizontalAlignment, Transition, easing, hex, rgba};

const PANEL_WIDTH: f32 = 360.0;
const PADDING: f32 = 24.0;
const GAP: f32 = 18.0;
const CORNER_RADIUS: f32 = 24.0;
const SWATCH_HEIGHT: f32 = 120.0;
const NAME_WIDTH: f32 = 56.0;
const VALUE_WIDTH: f32 = 44.0;
const TEXT_COLOR: u32 = 0xe8ecf3;
const BUTTON_HEIGHT: f32 = 44.0;
/// The color the controls start with, and go back to on Reset.
const START_COLOR: [f32; 3] = [0.2, 0.6, 0.8];
/// How the knobs and the swatch move to a color the app sets.
const GLIDE: Transition = Transition::new(400, easing::EASE_OUT);

/// Which channel a slider sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    Red,
    Green,
    Blue,
}

const CHANNELS: [(Channel, &str, u32); 3] = [
    (Channel::Red, "Red", 0xff453a),
    (Channel::Green, "Green", 0x32d74b),
    (Channel::Blue, "Blue", 0x0a84ff),
];

/// What the controls send.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Msg {
    /// A slider moved: its channel and its value, from 0 to 1.
    Mix(Channel, f32),
    /// The toggle flipped.
    Invert(bool),
    /// Reset was tapped.
    Reset,
}

pub struct Controls {
    /// Red, green, and blue, from 0 to 1.
    color: [f32; 3],
    inverted: bool,
    /// Whether the last change came from the app, not from a drag, so
    /// that the swatch glides to it rather than following the finger.
    glide: bool,
}

impl Controls {
    pub fn new() -> Controls {
        Controls {
            color: START_COLOR,
            inverted: false,
            glide: false,
        }
    }

    fn index(channel: Channel) -> usize {
        match channel {
            Channel::Red => 0,
            Channel::Green => 1,
            Channel::Blue => 2,
        }
    }

    fn swatch_color(&self) -> Color {
        let [red, green, blue] = if self.inverted {
            self.color.map(|channel| 1.0 - channel)
        } else {
            self.color
        };
        rgba(red, green, blue, 1.0)
    }
}

fn font() -> Font {
    Font::new("sans-serif", 17.0)
}

/// Text of a fixed width.
fn label(text: &str, width: f32, align: HorizontalAlignment) -> Element<Label, ()> {
    Label::new(text)
        .font(font())
        .align(align)
        .color(hex(TEXT_COLOR))
        .sizing(Sizing::new(Length::Fixed(width), Length::Fit))
}

/// A row of the panel: a name, and what it controls.
fn row<C>(children: C) -> Element<Row, C> {
    Row::new()
        .gap(12.0)
        .align(Align::Start, Align::Center)
        .sizing(Sizing::new(Length::Fill, Length::Fit))
        .children(children)
}

fn percent(value: f32) -> String {
    format!("{}%", (value * 100.0).round())
}

impl App for Controls {
    type Message = Msg;

    fn update(&mut self, msg: Msg, _: &mut Commands<Msg>) {
        self.glide = !matches!(msg, Msg::Mix(..));
        match msg {
            Msg::Mix(channel, value) => self.color[Controls::index(channel)] = value,
            Msg::Invert(inverted) => self.inverted = inverted,
            Msg::Reset => {
                self.color = START_COLOR;
                self.inverted = false;
            }
        }
    }

    fn view(&self) -> impl View<Msg> + use<> {
        let mut swatch = Stack::new()
            .sizing(Sizing::new(Length::Fill, Length::Fixed(SWATCH_HEIGHT)))
            .style(
                Style::new()
                    .background_color(self.swatch_color())
                    .corner_radius(CORNER_RADIUS / 2.0),
            );
        if self.glide {
            swatch = swatch.animate(GLIDE);
        }
        let channels = CHANNELS.map(|(channel, name, fill)| {
            let value = self.color[Controls::index(channel)];
            let style = SliderStyle {
                track: hex(0x3a4254),
                fill: hex(fill),
                knob: hex(0xffffff),
            };
            row((
                label(name, NAME_WIDTH, HorizontalAlignment::Left),
                // A drag moves the knob on the display, and the value the app
                // hears is the knob's, so only a value the app sets glides.
                Slider::new(value, style)
                    .on_change(move |value| Msg::Mix(channel, value))
                    .sizing(Sizing::new(Length::Fill, Length::Fit))
                    .animate(GLIDE),
                label(&percent(value), VALUE_WIDTH, HorizontalAlignment::Right),
            ))
        });
        let style = ToggleStyle {
            off: hex(0x3a4254),
            on: hex(0x32d74b),
            knob: hex(0xffffff),
        };
        let invert = row((
            label("Invert", NAME_WIDTH, HorizontalAlignment::Left),
            Spacer::new(),
            Toggle::new(self.inverted, style).on_change(Msg::Invert),
        ));
        let reset = Button::new(
            "Reset",
            ButtonStyle {
                background: hex(0x2c3343),
                pressed_background: hex(0x3a4254),
                text: hex(TEXT_COLOR),
            },
        )
        .font(font())
        .on_tap(Msg::Reset)
        .sizing(Sizing::new(Length::Fill, Length::Fixed(BUTTON_HEIGHT)))
        .style(Style::new().corner_radius(BUTTON_HEIGHT / 4.0));
        let panel = Column::new()
            .gap(GAP)
            .padding(Insets::all(PADDING))
            .sizing(Sizing::new(Length::Fixed(PANEL_WIDTH), Length::Fit))
            .style(
                Style::new()
                    .background_color(hex(0x1a1f29))
                    .corner_radius(CORNER_RADIUS),
            )
            .children((swatch, Vec::from(channels), invert, reset));
        Stack::new()
            .style(Style::new().background_color(hex(0x0e1116)))
            .children(panel)
    }
}

#[cfg(test)]
mod tests {
    use viewwire_display::{GesturePhase as DisplayGesturePhase, PointerPhase, Scene};
    use viewwire_sdk::widgets::{ImperativeAdapter, KNOB_SIZE, ViewAdapter, WidgetId};
    use viewwire_sdk::{GestureEvent, GesturePhase, LayerId, SceneGraphApp, SceneProxy};

    use super::*;

    /// The controls, running against a display scene.
    struct Harness {
        app: ImperativeAdapter<ViewAdapter<Controls>>,
        ui: SceneProxy,
        scene: Scene,
    }

    impl Harness {
        fn new() -> Harness {
            let mut harness = Harness {
                app: ImperativeAdapter::new(ViewAdapter::new(Controls::new())),
                ui: SceneProxy::new(),
                scene: Scene::new(),
            };
            harness.app.start(&mut harness.ui);
            harness.sync();
            harness
        }

        /// Applies what the app changed to the scene, and returns how many
        /// operations that took.
        fn sync(&mut self) -> usize {
            let Some(transaction) = self.ui.take_transaction() else {
                return 0;
            };
            self.scene
                .apply(&transaction, 0.0)
                .expect("display rejected");
            transaction.operations.len()
        }

        /// The children of a row of the panel; the swatch is row 0.
        fn row(&self, index: usize) -> &[WidgetId] {
            let widgets = self.app.widgets();
            let panel = widgets.children(widgets.root().unwrap())[0];
            widgets.children(widgets.children(panel)[index])
        }

        /// Reports pointer events to the display's scene, and the gesture
        /// values they change to the app.
        fn pointer(&mut self, events: &[(PointerPhase, f32, f32)]) -> usize {
            for &(phase, x, y) in events {
                let layer = self.scene.hit_test(x, y, 0.0);
                self.scene.pointer(phase, 1, layer, (x, y), 0.0);
            }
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
                self.app.gesture(&mut self.ui, &event);
            }
            self.sync()
        }

        /// Taps (`x`, `y`), passing the press to the app, as a button
        /// needs.
        fn tap(&mut self, x: f32, y: f32) {
            let layer = self.scene.hit_test(x, y, 0.0).and_then(LayerId::from_wire);
            for phase in [
                viewwire_sdk::PointerPhase::Down,
                viewwire_sdk::PointerPhase::Up,
            ] {
                let event = viewwire_sdk::PointerEvent {
                    phase,
                    pointer_id: 1,
                    x,
                    y,
                    layer,
                };
                self.app.pointer(&mut self.ui, &event);
            }
            self.sync();
        }
    }

    #[test]
    fn dragging_a_slider_sets_its_channel() {
        let mut harness = Harness::new();
        let slider = harness.row(2)[1];
        let frame = harness.app.widgets().frame_in_viewport(slider);
        let y = frame.y + frame.height / 2.0;
        let end = frame.x + frame.width - KNOB_SIZE / 2.0;
        harness.pointer(&[
            (PointerPhase::Down, frame.x + 1.0, y),
            (PointerPhase::Up, end, y),
        ]);
        assert_eq!(harness.app.app().app().color, [0.2, 1.0, 0.8]);
        let widgets = harness.app.widgets();
        let label = widgets.cast::<Label>(harness.row(2)[2]);
        assert_eq!(widgets.widget(label).text(), "100%");
        let slider = widgets.cast::<Slider<Msg>>(slider);
        assert_eq!(widgets.widget(slider).value(), 1.0);
    }

    #[test]
    fn a_drag_sends_only_the_swatch_and_the_percentage() {
        let mut harness = Harness::new();
        let frame = harness.app.widgets().frame_in_viewport(harness.row(1)[1]);
        let y = frame.y + frame.height / 2.0;
        harness.pointer(&[
            (PointerPhase::Down, frame.x + 20.0, y),
            (PointerPhase::Move, frame.x + 40.0, y),
        ]);
        // The knob is the display's; the app answers a move with the
        // swatch's color and the label's text.
        assert_eq!(
            harness.pointer(&[(PointerPhase::Move, frame.x + 60.0, y)]),
            2
        );
    }

    #[test]
    fn tapping_the_toggle_inverts_the_color() {
        let mut harness = Harness::new();
        let toggle = harness.row(4)[2];
        let toggle = harness.app.widgets().cast::<Toggle<Msg>>(toggle);
        let frame = harness.app.widgets().frame_in_viewport(toggle);
        let (x, y) = (frame.x + 10.0, frame.y + frame.height / 2.0);
        harness.pointer(&[(PointerPhase::Down, x, y), (PointerPhase::Up, x, y)]);
        assert!(harness.app.app().app().inverted);
        assert!(harness.app.widgets().widget(toggle).is_on());
    }

    #[test]
    fn reset_glides_the_knobs_and_the_swatch_back() {
        let mut harness = Harness::new();
        let slider = harness.row(2)[1];
        let frame = harness.app.widgets().frame_in_viewport(slider);
        let y = frame.y + frame.height / 2.0;
        let end = frame.x + frame.width - KNOB_SIZE / 2.0;
        harness.pointer(&[
            (PointerPhase::Down, frame.x + 1.0, y),
            (PointerPhase::Up, end, y),
        ]);
        assert_eq!(harness.app.app().app().color[1], 1.0);

        // Reset is the panel's last child.
        let widgets = harness.app.widgets();
        let panel = widgets.children(widgets.root().unwrap())[0];
        let reset = *widgets.children(panel).last().unwrap();
        let button = widgets.frame_in_viewport(reset);
        let (x, y) = (button.x + 10.0, button.y + button.height / 2.0);
        harness.tap(x, y);
        assert_eq!(harness.app.app().app().color, START_COLOR);
        let widgets = harness.app.widgets();
        let slider = widgets.cast::<Slider<Msg>>(slider);
        assert_eq!(widgets.widget(slider).value(), START_COLOR[1]);

        // The green knob, the only white fill in its row, is still on its
        // way back halfway through the glide.
        let knob_x = |now: f64| {
            let mut commands = Vec::new();
            harness.scene.draw(now, &mut commands);
            commands
                .iter()
                .filter_map(|command| match command {
                    viewwire_display::DrawCommand::Fill { quad, color, .. }
                        if color.red == 1.0 && color.green == 1.0 && color.blue == 1.0 =>
                    {
                        let [x, y, _, _] = quad.transform.apply(0.0, 0.0, 0.0);
                        Some((x, y))
                    }
                    _ => None,
                })
                .filter(|&(_, knob_y)| (knob_y - frame.y).abs() < 1.0)
                .map(|(x, _)| x)
                .next()
                .expect("the green knob")
        };
        let (start, middle, finish) = (knob_x(0.0), knob_x(200.0), knob_x(400.0));
        assert!(
            finish < middle && middle < start,
            "{start} {middle} {finish}"
        );
    }
}
