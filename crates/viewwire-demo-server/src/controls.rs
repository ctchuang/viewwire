//! An app of sliders that mix a color, and a toggle that inverts it, for
//! trying the viewer's direct manipulation: each knob follows the finger
//! on the viewer, while the swatch, which the app colors as it hears the
//! values, follows a round trip later.
//!
//! It is written as a view of its state: the swatch and the percentages
//! are computed from the color, so they cannot fall out of step with it.

use viewwire_sdk::widgets::{
    Align, App, Column, Commands, Element, Insets, Label, Length, Row, Sizing, Slider, SliderStyle,
    Spacer, Stack, Style, Toggle, ToggleStyle, View, ViewExt,
};
use viewwire_sdk::{Color, Font, HorizontalAlignment, hex, rgba};

const PANEL_WIDTH: f32 = 360.0;
const PADDING: f32 = 24.0;
const GAP: f32 = 18.0;
const CORNER_RADIUS: f32 = 24.0;
const SWATCH_HEIGHT: f32 = 120.0;
const NAME_WIDTH: f32 = 56.0;
const VALUE_WIDTH: f32 = 44.0;
const TEXT_COLOR: u32 = 0xe8ecf3;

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
}

pub struct Controls {
    /// Red, green, and blue, from 0 to 1.
    color: [f32; 3],
    inverted: bool,
}

impl Controls {
    pub fn new() -> Controls {
        Controls {
            color: [0.2, 0.6, 0.8],
            inverted: false,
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
        match msg {
            Msg::Mix(channel, value) => self.color[Controls::index(channel)] = value,
            Msg::Invert(inverted) => self.inverted = inverted,
        }
    }

    fn view(&self) -> impl View<Msg> + use<> {
        let swatch = Stack::new()
            .sizing(Sizing::new(Length::Fill, Length::Fixed(SWATCH_HEIGHT)))
            .style(
                Style::new()
                    .background_color(self.swatch_color())
                    .corner_radius(CORNER_RADIUS / 2.0),
            );
        let channels = CHANNELS.map(|(channel, name, fill)| {
            let value = self.color[Controls::index(channel)];
            let style = SliderStyle {
                track: hex(0x3a4254),
                fill: hex(fill),
                knob: hex(0xffffff),
            };
            row((
                label(name, NAME_WIDTH, HorizontalAlignment::Left),
                Slider::new(value, style)
                    .on_change(move |value| Msg::Mix(channel, value))
                    .sizing(Sizing::new(Length::Fill, Length::Fit)),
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
        let panel = Column::new()
            .gap(GAP)
            .padding(Insets::all(PADDING))
            .sizing(Sizing::new(Length::Fixed(PANEL_WIDTH), Length::Fit))
            .style(
                Style::new()
                    .background_color(hex(0x1a1f29))
                    .corner_radius(CORNER_RADIUS),
            )
            .children((swatch, Vec::from(channels), invert));
        Stack::new()
            .style(Style::new().background_color(hex(0x0e1116)))
            .children(panel)
    }
}

#[cfg(test)]
mod tests {
    use viewwire_sdk::widgets::{ImperativeAdapter, KNOB_SIZE, ViewAdapter, WidgetId};
    use viewwire_sdk::{GestureEvent, GesturePhase, LayerId, SceneGraphApp, SceneProxy};
    use viewwire_viewer::{GesturePhase as ViewerGesturePhase, PointerPhase, Scene};

    use super::*;

    /// The controls, running against a viewer scene.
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
                .expect("viewer rejected");
            transaction.operations.len()
        }

        /// The children of a row of the panel; the swatch is row 0.
        fn row(&self, index: usize) -> &[WidgetId] {
            let widgets = self.app.widgets();
            let panel = widgets.children(widgets.root().unwrap())[0];
            widgets.children(widgets.children(panel)[index])
        }

        /// Reports pointer events to the viewer's scene, and the gesture
        /// values they change to the app.
        fn pointer(&mut self, events: &[(PointerPhase, f32, f32)]) -> usize {
            for &(phase, x, y) in events {
                let layer = self.scene.hit_test(x, y, 0.0);
                self.scene.pointer(phase, 1, layer, (x, y), 0.0);
            }
            for event in self.scene.take_gesture_events() {
                let event = GestureEvent {
                    phase: match event.phase {
                        ViewerGesturePhase::Began => GesturePhase::Began,
                        ViewerGesturePhase::Changed => GesturePhase::Changed,
                        ViewerGesturePhase::Ended => GesturePhase::Ended,
                    },
                    layer: LayerId::from_wire(event.layer).expect("a layer"),
                    value: event.value,
                };
                self.app.gesture(&mut self.ui, &event);
            }
            self.sync()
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
        // The knob is the viewer's; the app answers a move with the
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
}
