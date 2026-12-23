//! An app of sliders that mix a color, and a toggle that inverts it, for
//! trying the viewer's direct manipulation: each knob follows the finger
//! on the viewer, while the swatch, which the app colors as it hears the
//! values, follows a round trip later.

use viewwire_sdk::widgets::{
    Align, Column, Cx, Insets, Label, Length, Row, Sizing, Slider, SliderStyle, Spacer, Stack,
    Style, Toggle, ToggleStyle, WidgetApp, WidgetId, WidgetRef,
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
    swatch: Option<WidgetId>,
    toggle: Option<WidgetRef<Toggle<Msg>>>,
    sliders: Vec<WidgetRef<Slider<Msg>>>,
    values: Vec<WidgetRef<Label>>,
}

impl Controls {
    pub fn new() -> Controls {
        Controls {
            color: [0.2, 0.6, 0.8],
            inverted: false,
            swatch: None,
            toggle: None,
            sliders: Vec::new(),
            values: Vec::new(),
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

fn label(
    cx: &mut Cx<'_, Msg>,
    text: &str,
    width: f32,
    align: HorizontalAlignment,
) -> WidgetRef<Label> {
    let label = cx.add(
        Label::new(text)
            .font(font())
            .align(align)
            .color(hex(TEXT_COLOR)),
    );
    cx.set_sizing(label, Sizing::new(Length::Fixed(width), Length::Fit));
    label
}

fn percent(value: f32) -> String {
    format!("{}%", (value * 100.0).round())
}

impl WidgetApp for Controls {
    type Message = Msg;

    fn start(&mut self, cx: &mut Cx<'_, Msg>) -> WidgetId {
        let background = cx.add(Stack::new());
        cx.set_style(background, Style::new().background_color(hex(0x0e1116)));
        let panel = cx.add(Column::new().gap(GAP).padding(Insets::all(PADDING)));
        cx.set_sizing(panel, Sizing::new(Length::Fixed(PANEL_WIDTH), Length::Fit));
        let panel_style = Style::new()
            .background_color(hex(0x1a1f29))
            .corner_radius(CORNER_RADIUS);
        cx.set_style(panel, panel_style);

        let swatch = cx.add(Stack::new());
        cx.set_sizing(
            swatch,
            Sizing::new(Length::Fill, Length::Fixed(SWATCH_HEIGHT)),
        );
        let swatch_style = Style::new()
            .background_color(self.swatch_color())
            .corner_radius(CORNER_RADIUS / 2.0);
        cx.set_style(swatch, swatch_style);
        let mut rows = vec![swatch.id()];
        for (channel, name, fill) in CHANNELS {
            let row = cx.add(Row::new().gap(12.0).align(Align::Start, Align::Center));
            cx.set_sizing(row, Sizing::new(Length::Fill, Length::Fit));
            let name = label(cx, name, NAME_WIDTH, HorizontalAlignment::Left);
            let value = self.color[Controls::index(channel)];
            let style = SliderStyle {
                track: hex(0x3a4254),
                fill: hex(fill),
                knob: hex(0xffffff),
            };
            let slider =
                cx.add(Slider::new(value, style).on_change(move |value| Msg::Mix(channel, value)));
            cx.set_sizing(slider, Sizing::new(Length::Fill, Length::Fit));
            let shown = label(cx, &percent(value), VALUE_WIDTH, HorizontalAlignment::Right);
            cx.set_children(row, &[name.id(), slider.id(), shown.id()]);
            self.sliders.push(slider);
            self.values.push(shown);
            rows.push(row.id());
        }
        let row = cx.add(Row::new().gap(12.0).align(Align::Start, Align::Center));
        cx.set_sizing(row, Sizing::new(Length::Fill, Length::Fit));
        let name = label(cx, "Invert", NAME_WIDTH, HorizontalAlignment::Left);
        let space = cx.add(Spacer::new());
        let style = ToggleStyle {
            off: hex(0x3a4254),
            on: hex(0x32d74b),
            knob: hex(0xffffff),
        };
        let toggle = cx.add(Toggle::new(self.inverted, style).on_change(Msg::Invert));
        cx.set_children(row, &[name.id(), space.id(), toggle.id()]);
        self.toggle = Some(toggle);
        rows.push(row.id());
        cx.set_children(panel, &rows);
        cx.set_children(background, &[panel.id()]);
        self.swatch = Some(swatch.id());
        background.id()
    }

    fn update(&mut self, cx: &mut Cx<'_, Msg>, msg: Msg) {
        match msg {
            Msg::Mix(channel, value) => {
                let index = Controls::index(channel);
                self.color[index] = value;
                cx.get(self.values[index]).set_text(&percent(value));
            }
            Msg::Invert(inverted) => self.inverted = inverted,
        }
        let color = self.swatch_color();
        cx.set_style(
            self.swatch.expect("started"),
            Style::new().background_color(color),
        );
    }
}

#[cfg(test)]
mod tests {
    use viewwire_sdk::widgets::{AppAdapter, KNOB_SIZE};
    use viewwire_sdk::{App, GestureEvent, GesturePhase, LayerId, SceneProxy};
    use viewwire_viewer::{GesturePhase as ViewerGesturePhase, PointerPhase, Scene};

    use super::*;

    /// The controls, running against a viewer scene.
    struct Harness {
        app: AppAdapter<Controls>,
        ui: SceneProxy,
        scene: Scene,
    }

    impl Harness {
        fn new() -> Harness {
            let mut harness = Harness {
                app: AppAdapter::new(Controls::new()),
                ui: SceneProxy::new(),
                scene: Scene::new(),
            };
            harness.app.start(&mut harness.ui);
            harness.sync();
            harness
        }

        fn sync(&mut self) {
            if let Some(transaction) = self.ui.take_transaction() {
                self.scene
                    .apply(&transaction, 0.0)
                    .expect("viewer rejected");
            }
        }

        /// Reports pointer events to the viewer's scene, and the gesture
        /// values they change to the app.
        fn pointer(&mut self, events: &[(PointerPhase, f32, f32)]) {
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
            self.sync();
        }
    }

    #[test]
    fn dragging_a_slider_sets_its_channel() {
        let mut harness = Harness::new();
        let slider = harness.app.app().sliders[1];
        let frame = harness.app.widgets().frame_in_viewport(slider);
        let y = frame.y + frame.height / 2.0;
        let end = frame.x + frame.width - KNOB_SIZE / 2.0;
        harness.pointer(&[
            (PointerPhase::Down, frame.x + 1.0, y),
            (PointerPhase::Up, end, y),
        ]);
        assert_eq!(harness.app.app().color, [0.2, 1.0, 0.8]);
        let label = harness.app.app().values[1];
        assert_eq!(harness.app.widgets().widget(label).text(), "100%");
    }

    #[test]
    fn tapping_the_toggle_inverts_the_color() {
        let mut harness = Harness::new();
        let toggle = harness.app.app().toggle.expect("started");
        let frame = harness.app.widgets().frame_in_viewport(toggle);
        let (x, y) = (frame.x + 10.0, frame.y + frame.height / 2.0);
        harness.pointer(&[(PointerPhase::Down, x, y), (PointerPhase::Up, x, y)]);
        assert!(harness.app.app().inverted);
        assert!(harness.app.widgets().widget(toggle).is_on());
    }
}
