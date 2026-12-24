//! A 3D cards demo: a cover flow of cards under perspective, lit from the
//! upper left and casting soft shadows. Tapping a side card brings it to the
//! front; tapping the front card flips it over. Each card has two faces that
//! hide their backs, so a flip shows the other face. Every other card is
//! glass: its faces are translucent, so the cards behind show through.
//!
//! It is written as a view of its state: which card is in front, and which
//! are flipped. Each card's transform animates to its place on the display,
//! and the cards are keyed, since they are reordered back to front.

use viewwire_sdk::widgets::{
    Align, App, Commands, Constraints, Element, EventCx, Insets, Keyed, Label, LayoutCx, Length,
    OneWidget, Press, PressChange, Response, Size, Sizing, Stack, Style, View, ViewExt, Widget,
    WidgetMut, WidgetPointer, WidgetView,
};
use viewwire_sdk::{
    Color, Font, HorizontalAlignment, Light, Shadow, Transform, Transition, easing, hex,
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
/// The height of the hint at the bottom, and its distance from the bottom.
const HINT_HEIGHT: f32 = 40.0;
const HINT_MARGIN: f32 = 20.0;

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
/// HDR screens it flashes brighter than white.
fn light() -> Light {
    Light::new(-1.0, -0.2, 1.4)
        .diffuse(0.8)
        .ambient(0.25)
        .specular(0.6, 40.0)
        .highlight_brightness(HIGHLIGHT_BRIGHTNESS)
}

/// How much brighter than SDR white the highlight gets on HDR screens.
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

/// A card: two faces, back to back, that it lays over each other. It sends
/// [`Msg::Tap`] when tapped. The cover flow turns and moves it with its
/// transform, which layout ignores.
struct Card {
    index: usize,
    press: Press,
}

impl Widget<Msg> for Card {
    fn measure(&mut self, cx: &mut LayoutCx<'_, Msg>, _constraints: Constraints) -> Size {
        let size = Size::new(CARD_WIDTH, CARD_HEIGHT);
        for face in cx.children() {
            cx.measure(face, Constraints::tight(size));
        }
        size
    }

    fn place(&mut self, cx: &mut LayoutCx<'_, Msg>, _size: Size) {
        for face in cx.children() {
            cx.place(face, 0.0, 0.0);
        }
    }

    fn pointer(&mut self, cx: &mut EventCx<'_, Msg>, event: &WidgetPointer) -> Response {
        match self.press.pointer(event) {
            Some(PressChange::Pressed) => Response::Capture,
            Some(PressChange::Released { tapped }) => {
                if tapped {
                    cx.send(Msg::Tap(self.index));
                }
                Response::Handled
            }
            None if self.press.is_pressed() => Response::Handled,
            None => Response::Ignored,
        }
    }
}

impl OneWidget for Card {}

impl WidgetView<Msg> for Card {
    type Widget = Card;

    fn make_widget(&self) -> Card {
        Card {
            index: self.index,
            press: Press::new(),
        }
    }

    fn reconcile_widget(&self, _previous: &Card, widget: &mut WidgetMut<'_, Card, Msg>) {
        widget.widget().index = self.index;
    }
}

/// What the cards' widgets send.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Msg {
    /// Card `index` was tapped.
    Tap(usize),
}

pub struct Cards {
    /// The card in front.
    selected: usize,
    /// Which cards show their backs.
    flipped: [bool; CARD_COUNT],
}

impl Cards {
    pub fn new() -> Self {
        Cards {
            selected: CARD_COUNT / 2,
            flipped: [false; CARD_COUNT],
        }
    }

    /// Where card `index` goes when card `self.selected` is in front.
    fn transform(&self, index: usize) -> Transform {
        let offset = index as f32 - self.selected as f32;
        let distance = offset.abs();
        let flip = if self.flipped[index] { 180.0 } else { 0.0 };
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

    /// Card `index`: its two faces, back to back, turned and moved to its
    /// place, with an animation when it changes.
    fn card(&self, index: usize) -> impl View<Msg> + use<> {
        let color = FRONT_COLORS[index];
        let front = face(
            card_color(index, color),
            &(index + 1).to_string(),
            hex(0xffffff),
            96.0,
            Style::new(),
        );
        let back = face(
            card_color(index, BACK_COLOR),
            &format!("Card {}", index + 1),
            hex(BACK_TEXT_COLOR),
            32.0,
            // Turned half a turn so that it shows when the card is flipped.
            Style::new().transform(Transform::new().rotate_y(180.0)),
        );
        Card {
            index,
            press: Press::new(),
        }
        .style(Style::new().transform(self.transform(index)))
        .animate(MOVE)
        .children((front, back))
    }
}

impl Default for Cards {
    fn default() -> Self {
        Cards::new()
    }
}

/// A face of a card: text on a rounded background, whose back is hidden.
fn face(
    background: Color,
    text: &str,
    text_color: Color,
    size: f32,
    style: Style,
) -> Element<Label, ()> {
    Label::new(text)
        .font(Font::new("sans-serif", size).weight(700))
        .align(HorizontalAlignment::Center)
        .color(text_color)
        .sizing(Sizing::FILL)
        .style(
            style
                .background_color(background)
                .corner_radius(CARD_CORNER_RADIUS)
                .shadow(shadow())
                .backface_visible(false),
        )
}

impl App for Cards {
    type Message = Msg;

    fn update(&mut self, Msg::Tap(index): Msg, _: &mut Commands<Msg>) {
        if index == self.selected {
            self.flipped[index] = !self.flipped[index];
        } else {
            self.selected = index;
        }
    }

    fn view(&self) -> impl View<Msg> + use<> {
        // Layers are drawn in tree order, so the cards go back to front.
        let mut order: Vec<usize> = (0..CARD_COUNT).collect();
        order.sort_by_key(|&index| std::cmp::Reverse(index.abs_diff(self.selected)));
        let cards = Keyed::new(order.into_iter().map(|index| (index, self.card(index))));
        let stage = Stack::new()
            .sizing(Sizing::FILL)
            .style(
                Style::new()
                    .child_perspective(PERSPECTIVE)
                    .child_light(light()),
            )
            .children(cards);

        let hint = Label::new("Tap a card to bring it forward. Tap the front card to flip it.")
            .font(Font::new("sans-serif", 16.0))
            .align(HorizontalAlignment::Center)
            .color(hex(0x8a94a6))
            .sizing(Sizing::new(Length::Fill, Length::Fixed(HINT_HEIGHT)));
        // As tall as the hint and its margin only, so that it does not cover
        // the cards and catch their presses.
        let footer = Stack::new()
            .padding(Insets {
                bottom: HINT_MARGIN,
                ..Insets::default()
            })
            .sizing(Sizing::new(Length::Fill, Length::Fit))
            .children(hint);

        // The footer goes to the bottom; the stage fills the background.
        Stack::new()
            .align(Align::Center, Align::End)
            .sizing(Sizing::FILL)
            .style(Style::new().background_color(hex(BACKGROUND_COLOR)))
            .children((stage, footer))
    }
}

#[cfg(test)]
mod tests {
    use viewwire_display::Scene;
    use viewwire_sdk::widgets::{ImperativeAdapter, ViewAdapter, WidgetId};
    use viewwire_sdk::{LayerId, PointerEvent, PointerPhase, SceneGraphApp, SceneProxy};

    use super::*;

    struct Harness {
        app: ImperativeAdapter<ViewAdapter<Cards>>,
        ui: SceneProxy,
        scene: Scene,
        now: f64,
    }

    impl Harness {
        fn new() -> Self {
            let mut harness = Harness {
                app: ImperativeAdapter::new(ViewAdapter::new(Cards::new())),
                ui: SceneProxy::new(),
                scene: Scene::new(),
                now: 0.0,
            };
            harness.app.start(&mut harness.ui);
            harness.sync();
            harness
        }

        fn cards(&self) -> &Cards {
            self.app.app().app()
        }

        /// The widget of card `index`. The stage holds the cards back to
        /// front, each with its front and back faces.
        fn card(&self, index: usize) -> WidgetId {
            let widgets = self.app.widgets();
            let stage = widgets.children(widgets.root().unwrap())[0];
            *widgets
                .children(stage)
                .iter()
                .find(|&&card| {
                    let front = widgets.cast::<Label>(widgets.children(card)[0]);
                    widgets.widget(front).text() == (index + 1).to_string()
                })
                .expect("the card exists")
        }

        /// Applies pending changes and lets animations finish.
        fn sync(&mut self) {
            if let Some(transaction) = self.ui.take_transaction() {
                self.scene
                    .apply(&transaction, self.now)
                    .expect("display rejected transaction");
            }
            self.now += 1000.0;
        }

        fn hit(&self, x: f32, y: f32) -> Option<LayerId> {
            self.scene
                .hit_test(x, y, self.now)
                .and_then(LayerId::from_wire)
        }

        /// The card that contains `layer`, if any.
        fn card_at(&self, layer: Option<LayerId>) -> Option<usize> {
            let layer = layer?;
            let widgets = self.app.widgets();
            (0..CARD_COUNT).find(|&index| self.ui.is_within(layer, widgets.layer(self.card(index))))
        }

        /// A point on the middle line of the screen where card `index` is
        /// hit, found by asking the display, as a user would by looking.
        fn find(&self, index: usize) -> (f32, f32) {
            let (width, height) = self.ui.viewport();
            let y = height / 2.0;
            (0..width as u32)
                .map(|x| x as f32)
                .find(|&x| self.card_at(self.hit(x, y)) == Some(index))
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
        assert_eq!(harness.cards().selected, 3);
        let point = harness.find(5);
        harness.tap_at(point);
        assert_eq!(harness.cards().selected, 5);
        // It is now in the middle of the screen.
        let (width, height) = harness.ui.viewport();
        let hit = harness.hit(width / 2.0, height / 2.0);
        assert_eq!(harness.card_at(hit), Some(5));
    }

    #[test]
    fn tapping_the_front_card_flips_it() {
        let mut harness = Harness::new();
        let (width, height) = harness.ui.viewport();
        let center = (width / 2.0, height / 2.0);
        harness.tap_at(center);
        assert!(harness.cards().flipped[3]);
        // The back face is now the one facing the display and being hit.
        let widgets = harness.app.widgets();
        let back = widgets.layer(widgets.children(harness.card(3))[1]);
        assert_eq!(harness.hit(center.0, center.1), Some(back));
        harness.tap_at(center);
        assert!(!harness.cards().flipped[3]);
    }

    /// The fill of the front face of card `index`, found by its hue among
    /// the drawn fills: flat lighting scales all three channels alike.
    fn face(
        out: &[viewwire_display::DrawCommand],
        index: usize,
    ) -> (
        viewwire_display::Quad,
        viewwire_display::Color,
        Option<viewwire_display::Highlight>,
    ) {
        let base = hex(FRONT_COLORS[index]);
        out.iter()
            .find_map(|command| match command {
                viewwire_display::DrawCommand::Fill {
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
    fn light_factor(out: &[viewwire_display::DrawCommand], index: usize) -> f32 {
        face(out, index).1.red / hex(FRONT_COLORS[index]).red
    }

    /// The highlight at the center of the front face of card `index`.
    fn highlight_at_center(out: &[viewwire_display::DrawCommand], index: usize) -> f32 {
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
                .any(|command| matches!(command, viewwire_display::DrawCommand::Shadow { .. }))
        );
    }

    #[test]
    fn cards_keep_their_widgets_as_they_are_reordered() {
        let mut harness = Harness::new();
        let before: Vec<WidgetId> = (0..CARD_COUNT).map(|index| harness.card(index)).collect();
        let point = harness.find(5);
        harness.tap_at(point);
        let after: Vec<WidgetId> = (0..CARD_COUNT).map(|index| harness.card(index)).collect();
        assert_eq!(after, before);
        // The front card is drawn last.
        let widgets = harness.app.widgets();
        let stage = widgets.children(widgets.root().unwrap())[0];
        assert_eq!(widgets.children(stage).last(), Some(&harness.card(5)));
    }

    #[test]
    fn app_and_display_agree_on_layers() {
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

        // The card on the right turns from facing left toward the display,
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
        // On HDR screens it flashes brighter than white.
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
                viewwire_display::DrawCommand::Text { color, .. } => Some(color.alpha),
                _ => None,
            })
            .collect();
        assert!(!text_alphas.is_empty());
        assert!(text_alphas.iter().all(|&alpha| alpha == 1.0));
    }
}
