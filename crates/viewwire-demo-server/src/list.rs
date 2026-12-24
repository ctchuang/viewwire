//! A long list of rows in a scroll view, for trying scrolling on the
//! display: a drag, a fling, and the wheel scroll the rows at once, without
//! waiting for the app, and a tap on a row still reaches its button.
//!
//! A tap removes the row, and Add puts a new one at the top, for trying
//! animated layout: the column that holds the rows slides them to their
//! new places, and lets a row grow in and shrink away.
//!
//! It is written as a view of its state, the rows it has. Where the list
//! is scrolled is the scroll view's, so a change to the rows leaves the
//! others where they are.

use viewwire_sdk::widgets::{
    Align, App, Button, ButtonStyle, Column, Commands, Insets, Keyed, Label, Length, Row, ScrollId,
    ScrollView, Sizing, Stack, Style, View, ViewExt,
};
use viewwire_sdk::{Color, Font, Transform, Transition, easing, hex, rgba};

/// How many rows the list starts with.
pub const ROWS: usize = 60;
const PANEL_WIDTH: f32 = 360.0;
const ROW_HEIGHT: f32 = 56.0;
const GAP: f32 = 8.0;
const PADDING: f32 = 16.0;
const CORNER_RADIUS: f32 = 24.0;
const TEXT_COLOR: u32 = 0xe8ecf3;
const ADD_WIDTH: f32 = 72.0;
const ADD_HEIGHT: f32 = 40.0;
/// How the rows slide, and how one comes and goes.
const SLIDE: Transition = Transition::new(260, easing::EASE_OUT);
/// How small a row is when it starts to grow in, and when it has shrunk
/// away.
const SMALL: f32 = 0.85;

/// What the list's buttons send.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Msg {
    /// The row with this number was tapped: it goes.
    Remove(usize),
    /// A new row comes, at the top.
    Add,
}

pub struct List {
    /// The numbers of the rows, from the top. A number is never used
    /// again, so it is the row's key.
    rows: Vec<usize>,
    /// The number of the next row that is added.
    next: usize,
    /// The row removed last.
    removed: Option<usize>,
    /// Names the scroll view, to scroll it back to the top.
    scroll: ScrollId,
}

impl List {
    pub fn new() -> List {
        List {
            rows: (0..ROWS).collect(),
            next: ROWS,
            removed: None,
            scroll: ScrollId::new(),
        }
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

fn title_text(removed: Option<usize>) -> String {
    match removed {
        Some(row) => format!("Removed row {}", row + 1),
        None => "Tap a row to remove it".to_owned(),
    }
}

impl App for List {
    type Message = Msg;

    fn update(&mut self, message: Msg, commands: &mut Commands<Msg>) {
        match message {
            Msg::Remove(row) => {
                self.rows.retain(|&other| other != row);
                self.removed = Some(row);
            }
            Msg::Add => {
                self.rows.insert(0, self.next);
                self.next += 1;
                // The new row is at the top: show it.
                commands.glide_to(self.scroll, 0.0, SLIDE);
            }
        }
    }

    fn view(&self) -> impl View<Msg> + use<> {
        let font = Font {
            size: 22.0,
            weight: 600,
            ..Font::default()
        };
        let title = Label::new(&title_text(self.removed))
            .font(font)
            .color(hex(TEXT_COLOR))
            .sizing(Sizing::new(Length::Fill, Length::Fit));
        let add_style = ButtonStyle {
            background: hex(0x2f6fed),
            pressed_background: hex(0x1f4fb5),
            text: hex(0xffffff),
        };
        let add = Button::new("Add", add_style)
            .on_tap(Msg::Add)
            .sizing(Sizing::fixed(ADD_WIDTH, ADD_HEIGHT));
        let header = Row::new()
            .gap(GAP)
            .sizing(Sizing::new(Length::Fill, Length::Fit))
            .children((title, add));

        let buttons = self.rows.iter().map(|&index| {
            let style = ButtonStyle {
                // The colors go around again for the rows added later.
                background: row_color(index % ROWS),
                pressed_background: hex(0x2a3140),
                text: hex(0xffffff),
            };
            let button = Button::new(&format!("Row {}", index + 1), style)
                .on_tap(Msg::Remove(index))
                .sizing(Sizing::new(Length::Fill, Length::Fixed(ROW_HEIGHT)));
            (index, button)
        });
        // The column owns its rows' frames: it slides them when one comes
        // or goes, and the rows have keys, so each keeps its widget.
        let small = Style::new()
            .opacity(0.0)
            .transform(Transform::new().scale(SMALL, SMALL));
        let rows = Column::new()
            .gap(GAP)
            .padding(Insets::all(PADDING))
            .sizing(Sizing::new(Length::Fill, Length::Fit))
            .animate(SLIDE)
            .items_enter_from(small.clone())
            .items_exit_to(small)
            .children(Keyed::new(buttons));
        let view = ScrollView::vertical()
            .id(self.scroll)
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
            .children((header, view));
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
            let header = widgets.children(self.page()[0]);
            let title = widgets.cast::<Label>(header[0]);
            widgets.widget(title).text().to_owned()
        }

        /// The text of each row's button, from the top.
        fn rows(&self) -> Vec<String> {
            let widgets = self.app.widgets();
            let column = widgets.children(self.view())[0];
            (widgets.children(column).iter())
                .map(|&row| {
                    widgets
                        .widget(widgets.cast::<Button<Msg>>(row))
                        .text()
                        .to_owned()
                })
                .collect()
        }

        fn view(&self) -> WidgetRef<ScrollView> {
            self.app.widgets().cast(self.page()[1])
        }
    }

    #[test]
    fn a_tap_removes_a_row_and_a_drag_scrolls() {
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
        assert_eq!(harness.title(), "Removed row 1");
        assert_eq!(harness.rows().len(), ROWS - 1);
        assert_eq!(harness.rows()[0], "Row 2");

        // Dragging up by two rows, then holding still, scrolls by as much
        // and removes nothing.
        let rows = 2.0 * (ROW_HEIGHT + GAP);
        harness.pointer(&[
            (PointerPhase::Down, x, y + rows, 100.0),
            (PointerPhase::Move, x, y + rows / 2.0, 110.0),
            (PointerPhase::Move, x, y, 120.0),
            (PointerPhase::Up, x, y, 600.0),
        ]);
        assert_eq!(harness.title(), "Removed row 1");
        let offset = harness.app.widgets().widget(view).offset();
        assert!((offset - rows).abs() < 1e-3, "{offset}");
        // The third of the rows that are left, row 4, is where the first
        // was.
        harness.pointer(&[
            (PointerPhase::Down, x, y, 700.0),
            (PointerPhase::Up, x, y, 710.0),
        ]);
        assert_eq!(harness.title(), "Removed row 4");
        // Removing it left the list scrolled as it was.
        assert_eq!(harness.app.widgets().widget(view).offset(), offset);
    }

    #[test]
    fn the_rows_slide_when_one_goes_and_a_new_one_grows_in() {
        let mut harness = Harness::new();
        let view = harness.view();
        let frame = harness.app.widgets().frame_in_viewport(view);
        let x = frame.x + frame.width / 2.0;
        let y = frame.y + PADDING + ROW_HEIGHT / 2.0;
        let layers = harness.ui.layer_count();
        let top = |harness: &Harness, now: f64| harness.scene.hit_test(x, y, now);
        let row = |harness: &Harness, index: usize| {
            let widgets = harness.app.widgets();
            let column = widgets.children(harness.view())[0];
            Some(widgets.layer(widgets.children(column)[index]).get())
        };
        let second = row(&harness, 1);

        // Row 1 goes: its widget at once, its layers when it has shrunk
        // away, and row 2 slides up into its place meanwhile.
        harness.pointer(&[
            (PointerPhase::Down, x, y, 0.0),
            (PointerPhase::Up, x, y, 0.0),
        ]);
        assert_eq!(row(&harness, 0), second);
        assert_ne!(top(&harness, 0.0), second);
        assert_eq!(top(&harness, f64::from(SLIDE.duration_ms)), second);
        assert_eq!(harness.ui.layer_count(), layers);
        harness.app.expire_exits();
        harness.app.tick(&mut harness.ui);
        harness.sync();
        assert!(harness.ui.layer_count() < layers);
        assert_eq!(harness.app.tick_interval(), None);

        // Add puts a new row at the top, which grows in.
        let add = {
            let widgets = harness.app.widgets();
            widgets.frame_in_viewport(widgets.children(harness.page()[0])[1])
        };
        let (add_x, add_y) = (add.x + add.width / 2.0, add.y + add.height / 2.0);
        harness.pointer(&[
            (PointerPhase::Down, add_x, add_y, 1000.0),
            (PointerPhase::Up, add_x, add_y, 1000.0),
        ]);
        assert_eq!(harness.rows()[..2], ["Row 61", "Row 2"]);
        assert_eq!(harness.rows().len(), ROWS);
        let new = row(&harness, 0);
        assert_eq!(top(&harness, 1000.0 + f64::from(SLIDE.duration_ms)), new);
    }

    #[test]
    fn adding_a_row_glides_back_to_the_top() {
        let mut harness = Harness::new();
        let view = harness.view();
        let frame = harness.app.widgets().frame_in_viewport(view);
        let x = frame.x + frame.width / 2.0;
        let y = frame.y + PADDING + ROW_HEIGHT / 2.0;
        let rows = 2.0 * (ROW_HEIGHT + GAP);
        harness.pointer(&[
            (PointerPhase::Down, x, y + rows, 0.0),
            (PointerPhase::Move, x, y + rows / 2.0, 10.0),
            (PointerPhase::Move, x, y, 20.0),
            (PointerPhase::Up, x, y, 500.0),
        ]);
        assert!(harness.app.widgets().widget(view).offset() > 0.0);
        let third = harness.scene.hit_test(x, y, 500.0);

        let add = {
            let widgets = harness.app.widgets();
            widgets.frame_in_viewport(widgets.children(harness.page()[0])[1])
        };
        let (add_x, add_y) = (add.x + add.width / 2.0, add.y + add.height / 2.0);
        harness.pointer(&[
            (PointerPhase::Down, add_x, add_y, 1000.0),
            (PointerPhase::Up, add_x, add_y, 1000.0),
        ]);
        assert_eq!(harness.app.widgets().widget(view).offset(), 0.0);
        // The display moves there: the new row is at the top only when the
        // transition has played.
        let widgets = harness.app.widgets();
        let column = widgets.children(view)[0];
        let new = Some(widgets.layer(widgets.children(column)[0]).get());
        assert_ne!(third, new);
        // The harness applies every transaction at time 0.
        assert_ne!(harness.scene.hit_test(x, y, 0.0), new);
        let after = f64::from(SLIDE.duration_ms);
        assert_eq!(harness.scene.hit_test(x, y, after), new);
    }
}
