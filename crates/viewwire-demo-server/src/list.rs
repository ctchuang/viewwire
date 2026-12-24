//! A long list of rows in a scroll view, for trying scrolling on the
//! display: a drag, a fling, and the wheel scroll the rows at once, without
//! waiting for the app, and a tap on a row still reaches its button.
//!
//! It is written as a view of its state, the row tapped last. Where the
//! list is scrolled is the scroll view's, so a tap that changes the title
//! leaves the rows where they are.

use viewwire_sdk::widgets::{
    Align, App, Button, ButtonStyle, Column, Commands, Insets, Label, Length, ScrollView, Sizing,
    Stack, Style, View, ViewExt,
};
use viewwire_sdk::{Color, Font, hex, rgba};

/// How many rows the list has.
pub const ROWS: usize = 60;
const PANEL_WIDTH: f32 = 360.0;
const ROW_HEIGHT: f32 = 56.0;
const GAP: f32 = 8.0;
const PADDING: f32 = 16.0;
const CORNER_RADIUS: f32 = 24.0;
const TEXT_COLOR: u32 = 0xe8ecf3;

/// What the list sends: the row that was tapped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tapped(pub usize);

pub struct List {
    /// The row tapped last.
    selected: Option<usize>,
}

impl List {
    pub fn new() -> List {
        List { selected: None }
    }
}

impl Default for List {
    fn default() -> Self {
        List::new()
    }
}

/// The color of row `index`: around the color wheel, once over the list.
fn row_color(index: usize) -> Color {
    let hue = index as f32 / ROWS as f32 * 6.0;
    let x = 1.0 - (hue % 2.0 - 1.0).abs();
    let (r, g, b) = match hue as u32 {
        0 => (1.0, x, 0.0),
        1 => (x, 1.0, 0.0),
        2 => (0.0, 1.0, x),
        3 => (0.0, x, 1.0),
        4 => (x, 0.0, 1.0),
        _ => (1.0, 0.0, x),
    };
    // Muted, so that white text stays readable.
    let mute = |c: f32| 0.25 + 0.45 * c;
    rgba(mute(r), mute(g), mute(b), 1.0)
}

fn title_text(selected: Option<usize>) -> String {
    match selected {
        Some(row) => format!("Row {}", row + 1),
        None => "Tap a row, or scroll".to_owned(),
    }
}

impl App for List {
    type Message = Tapped;

    fn update(&mut self, Tapped(row): Tapped, _: &mut Commands<Tapped>) {
        self.selected = Some(row);
    }

    fn view(&self) -> impl View<Tapped> + use<> {
        let font = Font {
            size: 22.0,
            weight: 600,
            ..Font::default()
        };
        let title = Label::new(&title_text(self.selected))
            .font(font)
            .color(hex(TEXT_COLOR));

        let buttons: Vec<_> = (0..ROWS)
            .map(|index| {
                let style = ButtonStyle {
                    background: row_color(index),
                    pressed_background: hex(0x2a3140),
                    text: hex(0xffffff),
                };
                Button::new(&format!("Row {}", index + 1), style)
                    .on_tap(Tapped(index))
                    .sizing(Sizing::new(Length::Fill, Length::Fixed(ROW_HEIGHT)))
            })
            .collect();
        let rows = Column::new()
            .gap(GAP)
            .padding(Insets::all(PADDING))
            .sizing(Sizing::new(Length::Fill, Length::Fit))
            .children(buttons);
        let view = ScrollView::vertical()
            .sizing(Sizing::FILL)
            .style(
                Style::new()
                    .background_color(hex(0x1a1f29))
                    .corner_radius(CORNER_RADIUS),
            )
            .children(rows);

        let page = Column::new()
            .gap(16.0)
            .align(Align::Center, Align::Start)
            .sizing(Sizing::new(Length::Fixed(PANEL_WIDTH), Length::Fill))
            .children((title, view));
        Stack::new()
            .padding(Insets::all(24.0))
            .style(Style::new().background_color(hex(0x0e1116)))
            .children(page)
    }
}

#[cfg(test)]
mod tests {
    use viewwire_display::{GesturePhase as DisplayGesturePhase, PointerPhase, Scene};
    use viewwire_sdk::widgets::{ImperativeAdapter, ViewAdapter, WidgetId, WidgetRef};
    use viewwire_sdk::{GestureEvent, GesturePhase, LayerId, SceneGraphApp, SceneProxy};

    use super::*;

    /// The list, running against a display scene.
    struct Harness {
        app: ImperativeAdapter<ViewAdapter<List>>,
        ui: SceneProxy,
        scene: Scene,
    }

    impl Harness {
        fn new() -> Harness {
            let mut harness = Harness {
                app: ImperativeAdapter::new(ViewAdapter::new(List::new())),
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
                    .expect("display rejected");
            }
        }

        /// Reports pointer events at their times to the display's scene and
        /// to the app, and the gesture values they change to the app.
        fn pointer(&mut self, events: &[(PointerPhase, f32, f32, f64)]) {
            for &(phase, x, y, now) in events {
                let layer = self.scene.hit_test(x, y, now);
                self.scene.pointer(phase, 1, layer, (x, y), now);
                let event = viewwire_sdk::PointerEvent {
                    phase: match phase {
                        PointerPhase::Down => viewwire_sdk::PointerPhase::Down,
                        PointerPhase::Move => viewwire_sdk::PointerPhase::Move,
                        PointerPhase::Up => viewwire_sdk::PointerPhase::Up,
                        PointerPhase::Cancel => viewwire_sdk::PointerPhase::Cancel,
                        PointerPhase::Leave => viewwire_sdk::PointerPhase::Leave,
                    },
                    pointer_id: 1,
                    x,
                    y,
                    layer: layer.and_then(LayerId::from_wire),
                };
                self.app.pointer(&mut self.ui, &event);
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
                self.sync();
            }
        }

        /// The title and the scroll view.
        fn page(&self) -> &[WidgetId] {
            let widgets = self.app.widgets();
            let page = widgets.children(widgets.root().unwrap())[0];
            widgets.children(page)
        }

        fn title(&self) -> String {
            let widgets = self.app.widgets();
            let title = widgets.cast::<Label>(self.page()[0]);
            widgets.widget(title).text().to_owned()
        }

        fn view(&self) -> WidgetRef<ScrollView> {
            self.app.widgets().cast(self.page()[1])
        }
    }

    #[test]
    fn a_tap_selects_a_row_and_a_drag_scrolls() {
        let mut harness = Harness::new();
        let view = harness.view();
        let frame = harness.app.widgets().frame_in_viewport(view);
        // The first row's middle.
        let x = frame.x + frame.width / 2.0;
        let y = frame.y + PADDING + ROW_HEIGHT / 2.0;
        harness.pointer(&[
            (PointerPhase::Down, x, y, 0.0),
            (PointerPhase::Up, x, y, 10.0),
        ]);
        assert_eq!(harness.title(), "Row 1");

        // Dragging up by two rows, then holding still, scrolls by as much
        // and selects nothing.
        let rows = 2.0 * (ROW_HEIGHT + GAP);
        harness.pointer(&[
            (PointerPhase::Down, x, y + rows, 100.0),
            (PointerPhase::Move, x, y + rows / 2.0, 110.0),
            (PointerPhase::Move, x, y, 120.0),
            (PointerPhase::Up, x, y, 600.0),
        ]);
        assert_eq!(harness.title(), "Row 1");
        let offset = harness.app.widgets().widget(view).offset();
        assert!((offset - rows).abs() < 1e-3, "{offset}");
        // The third row is where the first was.
        harness.pointer(&[
            (PointerPhase::Down, x, y, 700.0),
            (PointerPhase::Up, x, y, 710.0),
        ]);
        assert_eq!(harness.title(), "Row 3");
        // Showing the new title left the rows where they were.
        assert_eq!(harness.app.widgets().widget(view).offset(), offset);
    }
}
