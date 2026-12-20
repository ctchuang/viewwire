//! A 3D cards demo: a cover flow of cards under perspective, lit from the
//! upper left and casting soft shadows. Tapping a side card brings it to the
//! front; tapping the front card flips it over. Each card has two faces that
//! hide their backs, so a flip shows the other face. Every other card is
//! glass: its faces are translucent, so the cards behind show through.

use viewwire_app::{
    App, Color, Font, HorizontalAlignment, LayerId, Light, PointerEvent, PointerPhase, Props,
    Shadow, Text, Transform, Transition, Ui, easing, hex, rect,
};

const CARD_COUNT: usize = 7;
const CARD_WIDTH: f32 = 200.0;
const CARD_HEIGHT: f32 = 280.0;
const CARD_CORNER_RADIUS: f32 = 18.0;
const PERSPECTIVE: f32 = 900.0;
/// Horizontal distance from the front card to its neighbors, and between
/// further cards.
const FIRST_OFFSET: f32 = 210.0;
const NEXT_OFFSET: f32 = 70.0;
const SIDE_ANGLE: f32 = 55.0;
const SIDE_DEPTH: f32 = -220.0;
const FRONT_DEPTH: f32 = 40.0;

const MOVE: Transition = Transition::new(600, easing::EASE_OUT);

const FRONT_COLORS: [u32; CARD_COUNT] = [
    0xe4572e, 0xf3a712, 0x29335c, 0x669bbc, 0x2a9d8f, 0x8e5572, 0x3d5a80,
];
const BACK_COLOR: u32 = 0xf1f3f5;
/// Opacity of the background of a glass card's faces; its text stays opaque.
const GLASS_ALPHA: f32 = 0.45;

/// Whether card `index` is glass. The front card at the start is one.
fn is_glass(index: usize) -> bool {
    index % 2 == 1
}

/// `color` with the alpha of a glass card if card `index` is glass.
fn card_color(index: usize, color: u32) -> Color {
    let mut color = hex(color);
    if is_glass(index) {
        color.alpha = GLASS_ALPHA;
    }
    color
}
const BACK_TEXT_COLOR: u32 = 0x343a40;
const BACKGROUND_COLOR: u32 = 0x2b3140;

/// Strong light from the left, in front of the stage, with little ambient
/// light: cards turned toward it are almost fully lit, cards turned away fall
/// into shade. The strengths keep every factor at or below 1, so no color
/// channel is clipped. The tight highlight flashes across a card as it turns
/// through the angle that reflects the light toward the eye: when a card
/// comes forward from the right, or the back of a flipped card settles. On
/// HDR displays it flashes brighter than white.
fn light() -> Light {
    Light::new(-1.0, -0.2, 1.4)
        .diffuse(0.8)
        .ambient(0.25)
        .specular(0.6, 40.0)
        .highlight_brightness(HIGHLIGHT_BRIGHTNESS)
}

/// How much brighter than SDR white the highlight gets on HDR displays.
const HIGHLIGHT_BRIGHTNESS: f32 = 4.0;

/// A soft shadow below each face, in the face's own plane.
fn shadow() -> Shadow {
    Shadow::new(
        Color {
            red: 0.0,
            green: 0.0,
            blue: 0.0,
            alpha: 0.6,
        },
        0.0,
        24.0,
        48.0,
    )
}

struct Card {
    /// Moves and turns; holds the two faces.
    layer: LayerId,
    /// Turned half a turn so that it shows when the card is flipped. Only
    /// the tests look at it.
    #[cfg_attr(not(test), allow(dead_code))]
    back: LayerId,
    flipped: bool,
}

#[derive(Default)]
pub struct Cards {
    background: Option<LayerId>,
    stage: Option<LayerId>,
    hint: Option<LayerId>,
    cards: Vec<Card>,
    selected: usize,
    /// The pointer that is down and the card it went down on.
    pressed: Option<(u32, usize)>,
}

impl Cards {
    pub fn new() -> Self {
        Cards {
            selected: CARD_COUNT / 2,
            ..Cards::default()
        }
    }

    fn face(ui: &mut Ui, background: Color, text: &str, text_color: Color, size: f32) -> LayerId {
        ui.create_layer(
            Props::new()
                .frame(rect(0.0, 0.0, CARD_WIDTH, CARD_HEIGHT))
                .background_color(background)
                .corner_radius(CARD_CORNER_RADIUS)
                .text(
                    Text::new(text)
                        .font(Font::new("sans-serif", size).weight(700))
                        .align(HorizontalAlignment::Center),
                )
                .text_color(text_color)
                .shadow(shadow())
                .backface_visible(false),
        )
    }

    /// Where card `index` goes when card `self.selected` is in front.
    fn transform(&self, index: usize) -> Transform {
        let offset = index as f32 - self.selected as f32;
        let distance = offset.abs();
        let flip = if self.cards[index].flipped {
            180.0
        } else {
            0.0
        };
        if distance == 0.0 {
            return Transform::new()
                .translate(0.0, 0.0, FRONT_DEPTH)
                .rotate_y(flip);
        }
        let x = offset.signum() * (FIRST_OFFSET + (distance - 1.0) * NEXT_OFFSET);
        // Side cards turn toward the middle: the edge nearer the front card
        // recedes.
        let angle = -offset.signum() * SIDE_ANGLE;
        Transform::new()
            .translate(x, 0.0, SIDE_DEPTH)
            .rotate_y(angle + flip)
    }

    /// Moves every card to its place, animated or not, and orders them back
    /// to front, since layers are drawn in tree order.
    fn arrange(&mut self, ui: &mut Ui, animated: bool) {
        for index in 0..self.cards.len() {
            let props = Props::new().transform(self.transform(index));
            if animated {
                ui.animate(self.cards[index].layer, props, MOVE);
            } else {
                ui.set(self.cards[index].layer, props);
            }
        }
        let mut order: Vec<usize> = (0..self.cards.len()).collect();
        order.sort_by_key(|&index| std::cmp::Reverse(index.abs_diff(self.selected)));
        let layers: Vec<LayerId> = order.iter().map(|&index| self.cards[index].layer).collect();
        ui.set_children(self.stage.expect("started"), &layers);
    }

    /// Sizes the background and stage to the viewport and centers the cards.
    fn layout(&mut self, ui: &mut Ui) {
        let (width, height) = ui.viewport();
        let full = rect(0.0, 0.0, width, height);
        ui.set(self.background.expect("started"), Props::new().frame(full));
        ui.set(self.stage.expect("started"), Props::new().frame(full));
        let x = ((width - CARD_WIDTH) / 2.0).round();
        let y = ((height - CARD_HEIGHT) / 2.0).round();
        for card in &self.cards {
            ui.set(
                card.layer,
                Props::new().frame(rect(x, y, CARD_WIDTH, CARD_HEIGHT)),
            );
        }
        ui.set(
            self.hint.expect("started"),
            Props::new().frame(rect(0.0, height - 60.0, width, 40.0)),
        );
    }

    /// The card that contains `layer`, if any.
    fn card_at(&self, ui: &Ui, layer: Option<LayerId>) -> Option<usize> {
        let layer = layer?;
        self.cards
            .iter()
            .position(|card| ui.is_within(layer, card.layer))
    }

    fn tap(&mut self, ui: &mut Ui, index: usize) {
        if index == self.selected {
            self.cards[index].flipped = !self.cards[index].flipped;
        } else {
            self.selected = index;
        }
        self.arrange(ui, true);
    }
}

impl App for Cards {
    fn start(&mut self, ui: &mut Ui) {
        let background = ui.create_layer(Props::new().background_color(hex(BACKGROUND_COLOR)));
        let stage = ui.create_layer(
            Props::new()
                .child_perspective(PERSPECTIVE)
                .child_light(light()),
        );
        let hint = ui.create_layer(
            Props::new()
                .text(
                    Text::new("Tap a card to bring it forward. Tap the front card to flip it.")
                        .font(Font::new("sans-serif", 16.0))
                        .align(HorizontalAlignment::Center),
                )
                .text_color(hex(0x8a94a6)),
        );
        for (index, &color) in FRONT_COLORS.iter().enumerate() {
            let front = Self::face(
                ui,
                card_color(index, color),
                &(index + 1).to_string(),
                hex(0xffffff),
                96.0,
            );
            let back = Self::face(
                ui,
                card_color(index, BACK_COLOR),
                &format!("Card {}", index + 1),
                hex(BACK_TEXT_COLOR),
                32.0,
            );
            ui.set(
                back,
                Props::new().transform(Transform::new().rotate_y(180.0)),
            );
            let layer = ui.create_layer(Props::new());
            ui.set_children(layer, &[front, back]);
            self.cards.push(Card {
                layer,
                back,
                flipped: false,
            });
        }
        ui.set_children(background, &[stage, hint]);
        ui.set_root(background);
        self.background = Some(background);
        self.stage = Some(stage);
        self.hint = Some(hint);

        self.layout(ui);
        self.arrange(ui, false);
    }

    fn viewport_changed(&mut self, ui: &mut Ui) {
        self.layout(ui);
    }

    fn pointer(&mut self, ui: &mut Ui, event: &PointerEvent) {
        let card = self.card_at(ui, event.layer);
        match event.phase {
            PointerPhase::Down if self.pressed.is_none() => {
                self.pressed = card.map(|index| (event.pointer_id, index));
            }
            PointerPhase::Up | PointerPhase::Cancel => {
                let Some((pointer_id, index)) = self.pressed else {
                    return;
                };
                if pointer_id != event.pointer_id {
                    return;
                }
                self.pressed = None;
                if event.phase == PointerPhase::Up && card == Some(index) {
                    self.tap(ui, index);
                }
            }
            PointerPhase::Down | PointerPhase::Move | PointerPhase::Leave => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use viewwire_viewer::Scene;

    use super::*;

    struct Harness {
        app: Cards,
        ui: Ui,
        scene: Scene,
        now: f64,
    }

    impl Harness {
        fn new() -> Self {
            let mut harness = Harness {
                app: Cards::new(),
                ui: Ui::new(),
                scene: Scene::new(),
                now: 0.0,
            };
            harness.app.start(&mut harness.ui);
            harness.sync();
            harness
        }

        /// Applies pending changes and lets animations finish.
        fn sync(&mut self) {
            if let Some(transaction) = self.ui.take_transaction() {
                self.scene
                    .apply(&transaction, self.now)
                    .expect("viewer rejected transaction");
            }
            self.now += 1000.0;
        }

        fn hit(&self, x: f32, y: f32) -> Option<LayerId> {
            self.scene
                .hit_test(x, y, self.now)
                .and_then(LayerId::from_wire)
        }

        /// A point on the middle line of the screen where card `index` is
        /// hit, found by asking the viewer, as a user would by looking.
        fn find(&self, index: usize) -> (f32, f32) {
            let (width, height) = self.ui.viewport();
            let y = height / 2.0;
            (0..width as u32)
                .map(|x| x as f32)
                .find(|&x| self.app.card_at(&self.ui, self.hit(x, y)) == Some(index))
                .map(|x| (x + 2.0, y))
                .expect("card is visible")
        }

        fn tap_at(&mut self, (x, y): (f32, f32)) {
            for phase in [PointerPhase::Down, PointerPhase::Up] {
                let event = PointerEvent {
                    phase,
                    pointer_id: 1,
                    x,
                    y,
                    layer: self.hit(x, y),
                };
                self.app.pointer(&mut self.ui, &event);
            }
            self.sync();
        }
    }

    #[test]
    fn tapping_a_side_card_brings_it_forward() {
        let mut harness = Harness::new();
        assert_eq!(harness.app.selected, 3);
        let point = harness.find(5);
        harness.tap_at(point);
        assert_eq!(harness.app.selected, 5);
        // It is now in the middle of the screen.
        let (width, height) = harness.ui.viewport();
        let hit = harness.hit(width / 2.0, height / 2.0);
        assert_eq!(harness.app.card_at(&harness.ui, hit), Some(5));
    }

    #[test]
    fn tapping_the_front_card_flips_it() {
        let mut harness = Harness::new();
        let (width, height) = harness.ui.viewport();
        let center = (width / 2.0, height / 2.0);
        harness.tap_at(center);
        assert!(harness.app.cards[3].flipped);
        // The back face is now the one facing the viewer and being hit.
        assert_eq!(
            harness.hit(center.0, center.1),
            Some(harness.app.cards[3].back)
        );
        harness.tap_at(center);
        assert!(!harness.app.cards[3].flipped);
    }

    /// The fill of the front face of card `index`, found by its hue among
    /// the drawn fills: flat lighting scales all three channels alike.
    fn face(
        out: &[viewwire_viewer::DrawCommand],
        index: usize,
    ) -> (
        viewwire_viewer::Quad,
        viewwire_viewer::Color,
        Option<viewwire_viewer::Highlight>,
    ) {
        let base = hex(FRONT_COLORS[index]);
        out.iter()
            .find_map(|command| match command {
                viewwire_viewer::DrawCommand::Fill {
                    quad,
                    color,
                    highlight,
                    ..
                } if (color.green / color.red - base.green / base.red).abs() < 1e-3
                    && (color.blue / color.red - base.blue / base.red).abs() < 1e-3 =>
                {
                    Some((*quad, *color, *highlight))
                }
                _ => None,
            })
            .expect("card is drawn")
    }

    /// How much the light scaled the front face of card `index`.
    fn light_factor(out: &[viewwire_viewer::DrawCommand], index: usize) -> f32 {
        face(out, index).1.red / hex(FRONT_COLORS[index]).red
    }

    /// The highlight at the center of the front face of card `index`.
    fn highlight_at_center(out: &[viewwire_viewer::DrawCommand], index: usize) -> f32 {
        let (quad, _, highlight) = face(out, index);
        highlight.map_or(0.0, |highlight| {
            highlight.at(quad.width / 2.0, quad.height / 2.0)
        })
    }

    #[test]
    fn cards_are_lit_and_cast_shadows() {
        let harness = Harness::new();
        let mut out = Vec::new();
        harness.scene.draw(harness.now, &mut out);
        // The light comes from the left: the cards on the right turn toward
        // it, the cards on the left turn away into the shade.
        let left = light_factor(&out, 2);
        let right = light_factor(&out, 4);
        let front = light_factor(&out, 3);
        assert!(left < front && front < right, "{left} {right} {front}");
        assert!(left < 0.4 && right > 0.9, "{left} {right}");
        assert!(
            out.iter()
                .any(|command| matches!(command, viewwire_viewer::DrawCommand::Shadow { .. }))
        );
    }

    #[test]
    fn app_and_viewer_agree_on_layers() {
        let harness = Harness::new();
        assert_eq!(harness.scene.layer_count(), harness.ui.layer_count());
    }

    #[test]
    fn highlight_flashes_as_a_card_comes_forward() {
        let mut harness = Harness::new();
        let mut out = Vec::new();
        harness.scene.draw(harness.now, &mut out);
        let resting = highlight_at_center(&out, 3);
        assert!(resting < 0.1, "{resting}");

        // The card on the right turns from facing left toward the viewer,
        // through the angle that reflects the light into the eye.
        let start = harness.now;
        let point = harness.find(4);
        harness.tap_at(point);
        let peak = (0..=MOVE.duration_ms)
            .step_by(10)
            .map(|t| {
                out.clear();
                harness.scene.draw(start + f64::from(t), &mut out);
                highlight_at_center(&out, 4)
            })
            .fold(0.0, f32::max);
        assert!(peak > 0.4, "{peak}");
        // On HDR displays it flashes brighter than white.
        let (_, _, highlight) = face(&out, 4);
        assert_eq!(
            highlight.expect("the card faces the light").brightness,
            HIGHLIGHT_BRIGHTNESS
        );
    }

    #[test]
    fn glass_cards_are_translucent() {
        let harness = Harness::new();
        let mut out = Vec::new();
        harness.scene.draw(harness.now, &mut out);
        assert_eq!(face(&out, 3).1.alpha, GLASS_ALPHA);
        assert_eq!(face(&out, 2).1.alpha, 1.0);
        // The text on a glass card stays opaque.
        let text_alphas: Vec<f32> = out
            .iter()
            .filter_map(|command| match command {
                viewwire_viewer::DrawCommand::Text { color, .. } => Some(color.alpha),
                _ => None,
            })
            .collect();
        assert!(!text_alphas.is_empty());
        assert!(text_alphas.iter().all(|&alpha| alpha == 1.0));
    }
}
