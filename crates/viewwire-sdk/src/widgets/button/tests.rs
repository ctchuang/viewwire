use viewwire_display::{DrawCommand, PointerPhase as DisplayPhase, Scene};

use super::*;
use crate::widgets::{Stack, WidgetRef, Widgets};
use crate::{PointerEvent, PointerPhase, hex, rect};

const STYLE: ButtonStyle = ButtonStyle {
    background: hex(0x333333),
    pressed_background: hex(0x666666),
    text: hex(0xffffff),
};

/// A button that sends 7, centered in the viewport.
struct Harness {
    ui: SceneProxy,
    scene: Scene,
    widgets: Widgets<u32>,
    button: WidgetRef<Button<u32>>,
    now: f64,
}

impl Harness {
    fn new() -> Harness {
        let mut ui = SceneProxy::new();
        let mut widgets = Widgets::new();
        let root = widgets.add(&mut ui, Stack::new());
        let button = widgets.add(&mut ui, Button::new("7", STYLE).on_tap(7));
        widgets.set_children(&mut ui, root, &[button.id()]);
        widgets.set_root(&mut ui, root);
        let mut harness = Harness {
            ui,
            scene: Scene::new(),
            widgets,
            button,
            now: 0.0,
        };
        harness.sync();
        harness
    }

    /// Lays out, applies the changes, and lets a second pass.
    fn sync(&mut self) {
        self.widgets.layout(&mut self.ui);
        if let Some(transaction) = self.ui.take_transaction() {
            self.scene
                .apply(&transaction, self.now)
                .expect("display rejected");
        }
        self.now += 1000.0;
    }

    fn pointer(&mut self, phase: PointerPhase, pointer_id: u32, (x, y): (f32, f32)) -> Vec<u32> {
        let event = PointerEvent {
            phase,
            pointer_id,
            x,
            y,
            layer: self
                .scene
                .hit_test(x, y, self.now)
                .and_then(LayerId::from_wire),
        };
        // The display reports each event to its scene too, which shows
        // looks.
        let looks_phase = match phase {
            PointerPhase::Down => DisplayPhase::Down,
            PointerPhase::Up => DisplayPhase::Up,
            PointerPhase::Cancel => DisplayPhase::Cancel,
            PointerPhase::Move => DisplayPhase::Move,
            PointerPhase::Leave => DisplayPhase::Leave,
        };
        self.scene.pointer(
            looks_phase,
            pointer_id,
            event.layer.map(LayerId::get),
            (x, y),
            self.now,
        );
        let messages = self.widgets.pointer(&mut self.ui, &event);
        self.sync();
        messages
    }

    /// The red of the button's background, which tells the test colors
    /// apart.
    fn background(&self) -> f32 {
        let mut commands = Vec::new();
        self.scene.draw(self.now, &mut commands);
        commands
            .iter()
            .find_map(|command| match command {
                DrawCommand::Fill { color, .. } => Some(color.red),
                _ => None,
            })
            .expect("the button's background")
    }

    fn is_pressed(&mut self) -> bool {
        self.widgets
            .get(&mut self.ui, self.button)
            .widget()
            .is_pressed()
    }
}

const CENTER: (f32, f32) = (400.0, 300.0);
const OUTSIDE: (f32, f32) = (10.0, 10.0);

#[test]
fn a_button_fits_its_text_and_padding() {
    let harness = Harness::new();
    // A character of an estimated 9 by 20, and padding of 16 by 8.
    assert_eq!(
        harness.widgets.frame(harness.button),
        rect(379.5, 282.0, 41.0, 36.0)
    );
}

#[test]
fn a_tap_sends_the_message_and_shows_the_press() {
    let mut harness = Harness::new();
    assert!(harness.pointer(PointerPhase::Down, 1, CENTER).is_empty());
    assert!(harness.is_pressed());
    assert_eq!(harness.background(), STYLE.pressed_background.red);
    assert_eq!(harness.pointer(PointerPhase::Up, 1, CENTER), [7]);
    assert!(!harness.is_pressed());
    assert_eq!(harness.background(), STYLE.background.red);
}

#[test]
fn a_release_elsewhere_or_a_cancellation_sends_nothing() {
    let mut harness = Harness::new();
    harness.pointer(PointerPhase::Down, 1, CENTER);
    assert!(harness.pointer(PointerPhase::Up, 1, OUTSIDE).is_empty());
    assert!(!harness.is_pressed());
    harness.pointer(PointerPhase::Down, 1, CENTER);
    assert!(harness.pointer(PointerPhase::Cancel, 1, CENTER).is_empty());
    assert_eq!(harness.background(), STYLE.background.red);
}

#[test]
fn a_second_pointer_does_not_tap_a_pressed_button() {
    let mut harness = Harness::new();
    harness.pointer(PointerPhase::Down, 1, CENTER);
    harness.pointer(PointerPhase::Down, 2, CENTER);
    assert!(harness.pointer(PointerPhase::Up, 2, CENTER).is_empty());
    assert!(harness.is_pressed());
    assert_eq!(harness.pointer(PointerPhase::Up, 1, CENTER), [7]);
}

#[test]
fn new_style_and_text_reach_the_display() {
    let mut harness = Harness::new();
    let selected = ButtonStyle {
        background: hex(0xff9500),
        ..STYLE
    };
    let mut button = harness.widgets.get(&mut harness.ui, harness.button);
    button.set_style(selected);
    button.set_text("1234");
    assert_eq!(button.widget().text(), "1234");
    harness.sync();
    assert_eq!(harness.background(), selected.background.red);
    assert!(harness.widgets.frame(harness.button).width > 41.0);
}

#[test]
fn font_padding_and_message_can_change() {
    let mut harness = Harness::new();
    let before = harness.widgets.frame(harness.button);
    let mut button = harness.widgets.get(&mut harness.ui, harness.button);
    button.set_padding(Insets::symmetric(40.0, 20.0));
    button.set_on_tap(Some(8));
    harness.sync();
    let padded = harness.widgets.frame(harness.button);
    assert_eq!(padded.width, before.width + 48.0);
    assert_eq!(padded.height, before.height + 24.0);

    let mut button = harness.widgets.get(&mut harness.ui, harness.button);
    button.set_font(Font {
        size: Font::default().size * 2.0,
        ..Font::default()
    });
    harness.sync();
    assert!(harness.widgets.frame(harness.button).height > padded.height);

    harness.pointer(PointerPhase::Down, 1, CENTER);
    assert_eq!(harness.pointer(PointerPhase::Up, 1, CENTER), [8]);
}
