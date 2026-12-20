//! A calculator app built from widgets. All of its logic and layout runs in
//! the app; the viewer only draws layers and reports presses.

mod engine;

use engine::{Engine, Key, Operator};
use viewwire_app::widgets::{ButtonStyle, Cell, GridLayout, LayerButton};
use viewwire_app::{
    App, Font, HorizontalAlignment, LayerId, PointerEvent, Props, Text, Ui, hex, rect,
};

const PADDING: f32 = 20.0;
const BODY_CORNER_RADIUS: f32 = 28.0;
const SCREEN_CORNER_RADIUS: f32 = 14.0;
const KEY_SIZE: f32 = 72.0;
const KEY_GAP: f32 = 12.0;
const SCREEN_HEIGHT: f32 = 100.0;
const SCREEN_GAP: f32 = 16.0;
const SCREEN_INSET: f32 = 16.0;
const GRID: GridLayout = GridLayout {
    rows: 5,
    columns: 4,
    gap: KEY_GAP,
};
const GRID_WIDTH: f32 = KEY_SIZE * 4.0 + KEY_GAP * 3.0;
const GRID_HEIGHT: f32 = KEY_SIZE * 5.0 + KEY_GAP * 4.0;
const BODY_WIDTH: f32 = PADDING * 2.0 + GRID_WIDTH;
const BODY_HEIGHT: f32 = PADDING * 2.0 + SCREEN_HEIGHT + SCREEN_GAP + GRID_HEIGHT;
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
    view: Option<View>,
}

/// The layers and widgets, created in [`App::start`].
struct View {
    background: LayerId,
    body: LayerId,
    /// A right-aligned text layer inside the screen.
    display: LayerId,
    /// The text the display shows.
    display_text: String,
    keys: Vec<(Key, LayerButton)>,
}

impl Calculator {
    pub fn new() -> Self {
        Calculator::default()
    }

    fn view(&mut self) -> &mut View {
        self.view.as_mut().expect("started")
    }

    /// Positions the calculator in the middle of the viewport.
    fn layout(&mut self, ui: &mut Ui) {
        let (width, height) = ui.viewport();
        let view = self.view();
        ui.set(
            view.background,
            Props::new().frame(rect(0.0, 0.0, width, height)),
        );
        let x = ((width - BODY_WIDTH) / 2.0).max(0.0).round();
        let y = ((height - BODY_HEIGHT) / 2.0).max(0.0).round();
        ui.set(
            view.body,
            Props::new().frame(rect(x, y, BODY_WIDTH, BODY_HEIGHT)),
        );
    }

    /// Brings the display and the operator keys up to date with the engine.
    fn refresh(&mut self, ui: &mut Ui) {
        let text = self.engine.display().to_owned();
        let selected = self.engine.selected_operator();
        let view = self.view();

        if text != view.display_text {
            let content = Text::new(&text)
                .font(display_font(&text))
                .align(HorizontalAlignment::Right);
            ui.set(view.display, Props::new().text(content));
            view.display_text = text;
        }

        for (key, button) in &mut view.keys {
            if let Key::Operator(operator) = *key {
                let style = if selected == Some(operator) {
                    SELECTED_OPERATOR_STYLE
                } else {
                    OPERATOR_STYLE
                };
                button.set_style(ui, style);
            }
        }
    }
}

impl App for Calculator {
    fn start(&mut self, ui: &mut Ui) {
        let background = ui.create_layer(Props::new().background_color(hex(0x0e1116)));
        let body = ui.create_layer(
            Props::new()
                .background_color(hex(0x1a1f29))
                .corner_radius(BODY_CORNER_RADIUS),
        );
        let screen = ui.create_layer(
            Props::new()
                .frame(rect(PADDING, PADDING, GRID_WIDTH, SCREEN_HEIGHT))
                .background_color(hex(0x0b0e13))
                .corner_radius(SCREEN_CORNER_RADIUS),
        );
        let display = ui.create_layer(
            Props::new()
                .frame(rect(
                    SCREEN_INSET,
                    0.0,
                    GRID_WIDTH - 2.0 * SCREEN_INSET,
                    SCREEN_HEIGHT,
                ))
                .text_color(hex(DISPLAY_COLOR)),
        );
        ui.set_children(screen, &[display]);

        let grid_area = rect(
            PADDING,
            PADDING + SCREEN_HEIGHT + SCREEN_GAP,
            GRID_WIDTH,
            GRID_HEIGHT,
        );
        let mut keys = Vec::with_capacity(KEYS.len());
        let mut children = vec![screen];
        for (key, text, cell) in KEYS {
            let mut button = LayerButton::new(ui, text, style_for(key), key_font());
            let frame = GRID.frame(grid_area, cell);
            button.set_frame(ui, frame);
            // Round keys, and pill-shaped wide ones.
            ui.set(
                button.layer(),
                Props::new().corner_radius(frame.width.min(frame.height) / 2.0),
            );
            children.push(button.layer());
            keys.push((key, button));
        }
        ui.set_children(body, &children);
        ui.set_children(background, &[body]);
        ui.set_root(background);

        self.view = Some(View {
            background,
            body,
            display,
            display_text: String::new(),
            keys,
        });
        self.layout(ui);
        self.refresh(ui);
    }

    fn viewport_changed(&mut self, ui: &mut Ui) {
        self.layout(ui);
    }

    fn pointer(&mut self, ui: &mut Ui, event: &PointerEvent) {
        let mut clicked = None;
        // Every button sees every event, so that a release reaches the
        // button that was pressed even if it lands elsewhere.
        for (key, button) in &mut self.view().keys {
            if button.handle_pointer(ui, event) {
                clicked = Some(*key);
            }
        }
        if let Some(key) = clicked {
            self.engine.press(key);
            self.refresh(ui);
        }
    }
}

#[cfg(test)]
mod tests {
    use viewwire_app::{PointerPhase, Session};
    use viewwire_viewer::Scene;

    use super::*;

    /// Runs the calculator against a real viewer scene, pressing keys where
    /// they are drawn and letting the viewer hit-test them.
    struct Harness {
        calculator: Calculator,
        ui: Ui,
        scene: Scene,
        now: f64,
    }

    impl Harness {
        fn new() -> Self {
            let mut harness = Harness {
                calculator: Calculator::new(),
                ui: Ui::new(),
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
            let (width, height) = self.ui.viewport();
            let body_x = ((width - BODY_WIDTH) / 2.0).max(0.0).round();
            let body_y = ((height - BODY_HEIGHT) / 2.0).max(0.0).round();
            let view = self.calculator.view.as_ref().unwrap();
            let (_, button) = view.keys.iter().find(|(k, _)| *k == key).unwrap();
            let frame = button.frame();
            (
                body_x + frame.x + frame.width / 2.0,
                body_y + frame.y + frame.height / 2.0,
            )
        }

        fn press(&mut self, key: Key) {
            let (x, y) = self.center(key);
            for phase in [PointerPhase::Down, PointerPhase::Up] {
                let layer = self
                    .scene
                    .hit_test(x, y, self.now)
                    .and_then(viewwire_app::LayerId::from_wire);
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

        fn display(&self) -> String {
            self.calculator.view.as_ref().unwrap().display_text.clone()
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
        let mut session = Session::new(Box::new(Calculator::new()));
        session.start();
        let bytes = session.take_message().expect("initial UI");
        assert!(!bytes.is_empty());
    }
}
