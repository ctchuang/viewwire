//! A calculator app built from widgets. All of its logic and layout runs in
//! the app; the viewer only draws layers and reports presses.

mod engine;

use engine::{Engine, Key, Operator};
use viewwire_app::widgets::{
    Button, ButtonStyle, Cell, Column, Cx, Grid, Insets, Label, Sizing, Stack, Style, WidgetApp,
    WidgetId, WidgetRef,
};
use viewwire_app::{Font, HorizontalAlignment, hex};

const PADDING: f32 = 20.0;
const BODY_CORNER_RADIUS: f32 = 28.0;
const SCREEN_CORNER_RADIUS: f32 = 14.0;
const KEY_SIZE: f32 = 72.0;
const KEY_GAP: f32 = 12.0;
const SCREEN_HEIGHT: f32 = 100.0;
const SCREEN_GAP: f32 = 16.0;
const SCREEN_INSET: f32 = 16.0;
const GRID_WIDTH: f32 = KEY_SIZE * 4.0 + KEY_GAP * 3.0;
const GRID_HEIGHT: f32 = KEY_SIZE * 5.0 + KEY_GAP * 4.0;
const KEY_FONT_SIZE: f32 = 28.0;
const DISPLAY_FONT_SIZE: f32 = 56.0;
/// Width of a digit as a fraction of the font size. The viewer's font is
/// unknown, so this is a generous estimate used to shrink long numbers.
const DIGIT_WIDTH: f32 = 0.62;
const DISPLAY_COLOR: u32 = 0xf5f7fa;

fn key_font() -> Font {
    Font::new("sans-serif", KEY_FONT_SIZE).weight(500)
}

/// The display font, shrunk so that `text` fits in the screen.
fn display_font(text: &str) -> Font {
    let available = GRID_WIDTH - 2.0 * SCREEN_INSET;
    let estimated = text.chars().count() as f32 * DIGIT_WIDTH * DISPLAY_FONT_SIZE;
    let size = if estimated > available {
        (DISPLAY_FONT_SIZE * available / estimated).floor()
    } else {
        DISPLAY_FONT_SIZE
    };
    Font::new("sans-serif", size).weight(300)
}

const fn cell(row: u32, column: u32) -> Cell {
    Cell {
        row,
        column,
        row_span: 1,
        column_span: 1,
    }
}

/// Every key with its label and place on the grid.
const KEYS: [(Key, &str, Cell); 19] = [
    (Key::Clear, "C", cell(0, 0)),
    (Key::Negate, "\u{00b1}", cell(0, 1)),
    (Key::Percent, "%", cell(0, 2)),
    (Key::Operator(Operator::Divide), "\u{00f7}", cell(0, 3)),
    (Key::Digit(7), "7", cell(1, 0)),
    (Key::Digit(8), "8", cell(1, 1)),
    (Key::Digit(9), "9", cell(1, 2)),
    (Key::Operator(Operator::Multiply), "\u{00d7}", cell(1, 3)),
    (Key::Digit(4), "4", cell(2, 0)),
    (Key::Digit(5), "5", cell(2, 1)),
    (Key::Digit(6), "6", cell(2, 2)),
    (Key::Operator(Operator::Subtract), "\u{2212}", cell(2, 3)),
    (Key::Digit(1), "1", cell(3, 0)),
    (Key::Digit(2), "2", cell(3, 1)),
    (Key::Digit(3), "3", cell(3, 2)),
    (Key::Operator(Operator::Add), "+", cell(3, 3)),
    (
        Key::Digit(0),
        "0",
        Cell {
            row: 4,
            column: 0,
            row_span: 1,
            column_span: 2,
        },
    ),
    (Key::Point, ".", cell(4, 2)),
    (Key::Equals, "=", cell(4, 3)),
];

const ACCENT: u32 = 0x269e94;

const DIGIT_STYLE: ButtonStyle = ButtonStyle {
    background: hex(0x2a3140),
    pressed_background: hex(0x465066),
    text: hex(0xe8ecf3),
};

const FUNCTION_STYLE: ButtonStyle = ButtonStyle {
    background: hex(0x5a6378),
    pressed_background: hex(0x7a849b),
    text: hex(0xf5f7fa),
};

const OPERATOR_STYLE: ButtonStyle = ButtonStyle {
    background: hex(ACCENT),
    pressed_background: hex(0x4cc2b8),
    text: hex(0xffffff),
};

/// An operator waiting for its right operand.
const SELECTED_OPERATOR_STYLE: ButtonStyle = ButtonStyle {
    background: hex(0xf5f7fa),
    pressed_background: hex(0xccd1d9),
    text: hex(ACCENT),
};

fn style_for(key: Key) -> ButtonStyle {
    match key {
        Key::Digit(_) | Key::Point => DIGIT_STYLE,
        Key::Clear | Key::Negate | Key::Percent => FUNCTION_STYLE,
        Key::Operator(_) | Key::Equals => OPERATOR_STYLE,
    }
}

#[derive(Default)]
pub struct Calculator {
    engine: Engine,
    /// The number on the screen.
    display: Option<WidgetRef<Label>>,
    keys: Vec<(Key, WidgetRef<Button<Key>>)>,
}

impl Calculator {
    pub fn new() -> Self {
        Calculator::default()
    }

    /// Brings the display and the operator keys up to date with the engine.
    fn refresh(&mut self, cx: &mut Cx<'_, Key>) {
        let text = self.engine.display().to_owned();
        let mut display = cx.get(self.display.expect("started"));
        display.set_text(&text);
        display.set_font(display_font(&text));

        let selected = self.engine.selected_operator();
        for &(key, button) in &self.keys {
            if let Key::Operator(operator) = key {
                let style = if selected == Some(operator) {
                    SELECTED_OPERATOR_STYLE
                } else {
                    OPERATOR_STYLE
                };
                cx.get(button).set_style(style);
            }
        }
    }
}

impl WidgetApp for Calculator {
    type Message = Key;

    fn start(&mut self, cx: &mut Cx<'_, Key>) -> WidgetId {
        let background = cx.add(Stack::new());
        cx.set_style(background, Style::new().background_color(hex(0x0e1116)));
        let body = cx.add(Column::new().gap(SCREEN_GAP).padding(Insets::all(PADDING)));
        let body_style = Style::new()
            .background_color(hex(0x1a1f29))
            .corner_radius(BODY_CORNER_RADIUS);
        cx.set_style(body, body_style);

        let screen = cx.add(Stack::new().padding(Insets::symmetric(SCREEN_INSET, 0.0)));
        cx.set_sizing(screen, Sizing::fixed(GRID_WIDTH, SCREEN_HEIGHT));
        let screen_style = Style::new()
            .background_color(hex(0x0b0e13))
            .corner_radius(SCREEN_CORNER_RADIUS);
        cx.set_style(screen, screen_style);
        let text = self.engine.display();
        let display = cx.add(
            Label::new(text)
                .font(display_font(text))
                .align(HorizontalAlignment::Right)
                .color(hex(DISPLAY_COLOR)),
        );
        cx.set_sizing(display, Sizing::FILL);
        cx.set_children(screen, &[display.id()]);

        let grid = cx.add(Grid::new(5, 4, KEY_GAP));
        cx.set_sizing(grid, Sizing::fixed(GRID_WIDTH, GRID_HEIGHT));
        let mut buttons = Vec::with_capacity(KEYS.len());
        for (key, text, cell) in KEYS {
            let button = cx.add(
                Button::new(text, style_for(key))
                    .font(key_font())
                    .on_tap(key),
            );
            cx.set_sizing(button, Sizing::FILL);
            // Round keys, and a pill-shaped wide one.
            cx.set_style(button, Style::new().corner_radius(KEY_SIZE / 2.0));
            cx.get(grid).set_cell(button, cell);
            buttons.push(button.id());
            self.keys.push((key, button));
        }
        cx.set_children(grid, &buttons);
        cx.set_children(body, &[screen.id(), grid.id()]);
        cx.set_children(background, &[body.id()]);

        self.display = Some(display);
        self.refresh(cx);
        background.id()
    }

    fn update(&mut self, cx: &mut Cx<'_, Key>, key: Key) {
        self.engine.press(key);
        self.refresh(cx);
    }
}

#[cfg(test)]
mod tests {
    use viewwire_app::widgets::AppAdapter;
    use viewwire_app::{App, LayerId, PointerEvent, PointerPhase, SceneProxy, Session};
    use viewwire_viewer::Scene;

    use super::*;

    /// Runs the calculator against a real viewer scene, pressing keys where
    /// they are drawn and letting the viewer hit-test them.
    struct Harness {
        calculator: AppAdapter<Calculator>,
        ui: SceneProxy,
        scene: Scene,
        now: f64,
    }

    impl Harness {
        fn new() -> Self {
            let mut harness = Harness {
                calculator: AppAdapter::new(Calculator::new()),
                ui: SceneProxy::new(),
                scene: Scene::new(),
                now: 0.0,
            };
            harness.calculator.start(&mut harness.ui);
            harness.sync();
            harness
        }

        fn sync(&mut self) {
            if let Some(transaction) = self.ui.take_transaction() {
                self.scene
                    .apply(&transaction, self.now)
                    .expect("viewer rejected transaction");
            }
        }

        /// The center of a key in viewport coordinates.
        fn center(&self, key: Key) -> (f32, f32) {
            let calculator = self.calculator.app();
            let (_, button) = calculator.keys.iter().find(|(k, _)| *k == key).unwrap();
            let frame = self.calculator.widgets().frame_in_viewport(*button);
            (frame.x + frame.width / 2.0, frame.y + frame.height / 2.0)
        }

        fn press(&mut self, key: Key) {
            let (x, y) = self.center(key);
            for phase in [PointerPhase::Down, PointerPhase::Up] {
                let layer = self
                    .scene
                    .hit_test(x, y, self.now)
                    .and_then(LayerId::from_wire);
                let event = PointerEvent {
                    phase,
                    pointer_id: 1,
                    x,
                    y,
                    layer,
                };
                self.calculator.pointer(&mut self.ui, &event);
                self.sync();
                self.now += 100.0;
            }
        }

        /// The text the display shows.
        fn display(&self) -> String {
            let display = self.calculator.app().display.unwrap();
            self.calculator.widgets().widget(display).text().to_owned()
        }
    }

    #[test]
    fn pressing_drawn_keys_calculates() {
        let mut harness = Harness::new();
        for key in [
            Key::Digit(7),
            Key::Operator(Operator::Multiply),
            Key::Digit(6),
            Key::Equals,
        ] {
            harness.press(key);
        }
        assert_eq!(harness.display(), "42");
    }

    #[test]
    fn wide_zero_key_responds_across_its_span() {
        let mut harness = Harness::new();
        harness.press(Key::Digit(5));
        harness.press(Key::Digit(0));
        assert_eq!(harness.display(), "50");
    }

    #[test]
    fn app_and_viewer_agree_on_layers_after_many_presses() {
        let mut harness = Harness::new();
        for _ in 0..3 {
            for digit in 1..=9 {
                harness.press(Key::Digit(digit));
            }
            harness.press(Key::Clear);
        }
        assert_eq!(harness.scene.layer_count(), harness.ui.layer_count());
    }

    #[test]
    fn shrinks_long_numbers() {
        assert_eq!(display_font("42").size, DISPLAY_FONT_SIZE);
        let long = display_font("-123456789");
        assert!(long.size < DISPLAY_FONT_SIZE);
        assert!(10.0 * DIGIT_WIDTH * long.size <= GRID_WIDTH - 2.0 * SCREEN_INSET);
    }

    #[test]
    fn runs_in_a_session() {
        let mut session = Session::new(Box::new(AppAdapter::new(Calculator::new())));
        session.start();
        let bytes = session.take_message().expect("initial UI");
        assert!(!bytes.is_empty());
    }
}
