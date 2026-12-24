use viewwire_display::{GesturePhase as DisplayGesturePhase, PointerPhase as DisplayPhase, Scene};

use super::*;
use crate::widgets::{
    Button, ButtonStyle, Column, Sizing, WidgetId, WidgetRef, WidgetView, Widgets,
};
use crate::{GesturePhase, PointerEvent, hex};

const STYLE: ButtonStyle = ButtonStyle {
    background: hex(0x333333),
    pressed_background: hex(0x222222),
    text: hex(0xffffff),
};

/// A view 200 high at the top left of the viewport, showing ten buttons
/// 50 high, numbered from 0, that send their numbers: it scrolls by 300.
struct Harness {
    ui: SceneProxy,
    scene: Scene,
    widgets: Widgets<usize>,
    view: WidgetRef<ScrollView>,
    buttons: Vec<WidgetId>,
}

impl Harness {
    fn new() -> Harness {
        let mut ui = SceneProxy::new();
        let mut widgets = Widgets::new();
        let view = widgets.add(&mut ui, ScrollView::vertical());
        widgets.set_sizing(view, Sizing::fixed(100.0, 200.0));
        let column = widgets.add(&mut ui, Column::new());
        let buttons: Vec<_> = (0..10)
            .map(|i| {
                let button = widgets.add(&mut ui, Button::new(&i.to_string(), STYLE).on_tap(i));
                widgets.set_sizing(button, Sizing::fixed(100.0, 50.0));
                button.id()
            })
            .collect();
        widgets.set_children(&mut ui, column, &buttons);
        let buttons = buttons.clone();
        widgets.set_children(&mut ui, view, &[column.id()]);
        let root = widgets.add(
            &mut ui,
            crate::widgets::Stack::new()
                .align(crate::widgets::Align::Start, crate::widgets::Align::Start),
        );
        widgets.set_children(&mut ui, root, &[view.id()]);
        widgets.set_root(&mut ui, root);
        let mut harness = Harness {
            ui,
            scene: Scene::new(),
            widgets,
            view,
            buttons,
        };
        harness.sync(0.0);
        harness
    }

    fn sync(&mut self, now: f64) {
        self.widgets.layout(&mut self.ui);
        if let Some(transaction) = self.ui.take_transaction() {
            self.scene
                .apply(&transaction, now)
                .expect("display rejected");
        }
    }

    /// Reports a pointer event at `now` as the display does: to its scene,
    /// then to the widgets, then the gesture values that changed.
    fn pointer(&mut self, phase: PointerPhase, (x, y): (f32, f32), now: f64) -> Vec<usize> {
        let layer = self.scene.hit_test(x, y, now);
        let display_phase = match phase {
            PointerPhase::Down => DisplayPhase::Down,
            PointerPhase::Up => DisplayPhase::Up,
            PointerPhase::Cancel => DisplayPhase::Cancel,
            PointerPhase::Move => DisplayPhase::Move,
            PointerPhase::Leave => DisplayPhase::Leave,
        };
        self.scene.pointer(display_phase, 1, layer, (x, y), now);
        let event = PointerEvent {
            phase,
            pointer_id: 1,
            x,
            y,
            layer: layer.and_then(LayerId::from_wire),
        };
        let mut messages = self.widgets.pointer(&mut self.ui, &event);
        messages.extend(self.gestures());
        self.sync(now);
        messages
    }

    fn gestures(&mut self) -> Vec<usize> {
        let mut messages = Vec::new();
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
            messages.extend(self.widgets.gesture(&mut self.ui, &event));
        }
        messages
    }

    fn offset(&self) -> f32 {
        self.widgets.widget(self.view).offset()
    }

    /// The number of the button the display finds at (50, `y`) at `now`.
    fn button_at(&self, y: f32, now: f64) -> Option<usize> {
        let layer = LayerId::from_wire(self.scene.hit_test(50.0, y, now)?)?;
        self.buttons
            .iter()
            .position(|&button| self.ui.is_within(layer, self.widgets.layer(button)))
    }
}

#[test]
fn its_range_is_the_content_beyond_the_view() {
    let harness = Harness::new();
    assert_eq!(harness.widgets.widget(harness.view).range(), 300.0);
    assert_eq!(harness.button_at(25.0, 0.0), Some(0));
    // The content below the view is clipped away.
    assert_eq!(harness.button_at(225.0, 0.0), None);
}

#[test]
fn a_drag_scrolls_the_content_on_the_display() {
    let mut harness = Harness::new();
    harness.pointer(PointerPhase::Down, (50.0, 150.0), 0.0);
    harness.pointer(PointerPhase::Move, (50.0, 50.0), 10.0);
    // The display has moved the content: button 2 is under y = 25 now.
    assert_eq!(harness.button_at(25.0, 10.0), Some(2));
    // Held still, then released: no momentum.
    let messages = harness.pointer(PointerPhase::Up, (50.0, 50.0), 500.0);
    assert!(messages.is_empty(), "no button was tapped");
    assert!((harness.offset() - 100.0).abs() < 1e-3);
}

#[test]
fn a_fling_coasts_and_the_app_hears_where_it_stops() {
    let mut harness = Harness::new();
    harness.pointer(PointerPhase::Down, (50.0, 150.0), 0.0);
    harness.pointer(PointerPhase::Move, (50.0, 130.0), 10.0);
    harness.pointer(PointerPhase::Move, (50.0, 110.0), 20.0);
    harness.pointer(PointerPhase::Up, (50.0, 110.0), 20.0);
    // 2 logical pixels per millisecond carry it to the end.
    assert_eq!(harness.offset(), 300.0);
    // Where it was released, 40 down, it starts.
    assert_eq!(harness.button_at(25.0, 20.0), Some(1));
    assert_eq!(harness.button_at(25.0, 5000.0), Some(6));
}

#[test]
fn a_tap_still_reaches_a_button() {
    let mut harness = Harness::new();
    harness.pointer(PointerPhase::Down, (50.0, 75.0), 0.0);
    harness.pointer(PointerPhase::Move, (50.0, 77.0), 10.0);
    assert_eq!(harness.pointer(PointerPhase::Up, (50.0, 77.0), 20.0), [1]);
}

#[test]
fn the_wheel_scrolls() {
    let mut harness = Harness::new();
    let layer = harness.scene.hit_test(50.0, 75.0, 0.0);
    assert!(harness.scene.wheel(layer, (0.0, 120.0), 0.0));
    harness.gestures();
    assert!((harness.offset() - 120.0).abs() < 1e-3);
}

#[test]
fn the_app_can_scroll_the_content() {
    let mut harness = Harness::new();
    harness
        .widgets
        .get(&mut harness.ui, harness.view)
        .scroll_to(1000.0);
    harness.sync(0.0);
    assert_eq!(harness.offset(), 300.0);
    assert_eq!(harness.button_at(25.0, 0.0), Some(6));
}

#[test]
fn reconciling_keeps_the_offset_unless_the_axis_changes() {
    let mut harness = Harness::new();
    harness.pointer(PointerPhase::Down, (50.0, 150.0), 0.0);
    harness.pointer(PointerPhase::Move, (50.0, 50.0), 10.0);
    harness.pointer(PointerPhase::Up, (50.0, 50.0), 500.0);
    let offset = harness.offset();
    assert!((offset - 100.0).abs() < 1e-3, "{offset}");

    let vertical = ScrollView::vertical();
    let mut view = harness.widgets.get(&mut harness.ui, harness.view);
    vertical.reconcile_widget(&ScrollView::vertical(), &mut view);
    harness.sync(600.0);
    assert_eq!(harness.offset(), offset);
    assert_eq!(harness.button_at(25.0, 600.0), Some(2));

    let mut view = harness.widgets.get(&mut harness.ui, harness.view);
    ScrollView::horizontal().reconcile_widget(&vertical, &mut view);
    harness.sync(700.0);
    assert_eq!(harness.offset(), 0.0);
    // The content no longer scrolls along its length.
    assert_eq!(harness.widgets.widget(harness.view).range(), 0.0);
    assert_eq!(harness.button_at(25.0, 700.0), Some(0));
}

#[test]
fn a_value_measured_before_the_content_changed_keeps_the_offset() {
    let mut harness = Harness::new();
    harness.pointer(PointerPhase::Down, (50.0, 150.0), 0.0);
    harness.pointer(PointerPhase::Move, (50.0, 50.0), 10.0);
    harness.pointer(PointerPhase::Up, (50.0, 50.0), 500.0);
    assert!((harness.offset() - 100.0).abs() < 1e-3);

    // The display reports a value with the length of the track it is
    // measured along, which is the range.
    harness.scene.wheel(
        harness.scene.hit_test(50.0, 25.0, 600.0),
        (0.0, 30.0),
        600.0,
    );
    let events = harness.scene.take_gesture_events();
    let last = *events.last().expect("the wheel moved the value");
    assert_eq!(last.span, 300.0);
    assert!((last.value * last.span - 130.0).abs() < 1e-3);

    // Meanwhile the last button goes, which leaves 250 to scroll. The
    // event, which measures the old range, still means 130 pixels.
    let last_button = harness.buttons.pop().expect("ten buttons");
    harness.widgets.remove(&mut harness.ui, last_button);
    harness.sync(600.0);
    assert_eq!(harness.widgets.widget(harness.view).range(), 250.0);
    let event = GestureEvent {
        phase: GesturePhase::Ended,
        layer: LayerId::from_wire(last.layer).expect("a layer"),
        value: last.value,
        span: last.span,
    };
    harness.widgets.gesture(&mut harness.ui, &event);
    assert!(
        (harness.offset() - 130.0).abs() < 1e-3,
        "{}",
        harness.offset()
    );
}

#[test]
fn the_app_can_let_the_content_glide() {
    let mut harness = Harness::new();
    let glide = Transition::new(1000, crate::easing::LINEAR);
    harness
        .widgets
        .get(&mut harness.ui, harness.view)
        .glide_to(200.0, glide);
    harness.sync(0.0);
    assert_eq!(harness.offset(), 200.0);
    // Halfway there, the third button is at the top; then the fifth.
    assert_eq!(harness.button_at(25.0, 500.0), Some(2));
    assert_eq!(harness.button_at(25.0, 1000.0), Some(4));

    // A later scroll is at once again.
    harness
        .widgets
        .get(&mut harness.ui, harness.view)
        .scroll_to(0.0);
    harness.sync(2000.0);
    assert_eq!(harness.button_at(25.0, 2000.0), Some(0));
}

/// A list that scrolls to its end when told to, adding a row first.
struct Log {
    /// The view's ID, and the ID its commands name.
    scroll: ScrollId,
    named: ScrollId,
    rows: usize,
}

impl crate::widgets::App for Log {
    type Message = bool;

    fn update(&mut self, glide: bool, commands: &mut crate::widgets::Commands<bool>) {
        self.rows += 1;
        if glide {
            let glide = Transition::new(1000, crate::easing::LINEAR);
            commands.glide_to(self.named, f32::INFINITY, glide);
        } else {
            commands.scroll_to(self.named, f32::INFINITY);
        }
    }

    fn view(&self) -> impl crate::widgets::View<bool> + use<> {
        use crate::widgets::ViewExt;
        let rows: Vec<_> = (0..self.rows)
            .map(|_| crate::widgets::Spacer::new().sizing(Sizing::fixed(100.0, 50.0)))
            .collect();
        crate::widgets::Stack::new().children(
            ScrollView::vertical()
                .id(self.scroll)
                .sizing(Sizing::fixed(100.0, 200.0))
                .children(Column::new().children(rows)),
        )
    }
}

#[test]
fn a_command_scrolls_the_view_with_its_id() {
    use crate::widgets::{Cx, ImperativeApp, ViewAdapter};

    let scroll = ScrollId::new();
    let log = Log {
        scroll,
        named: scroll,
        rows: 6,
    };
    let mut ui = SceneProxy::new();
    let mut widgets = Widgets::new();
    let mut app = ViewAdapter::new(log);
    let root = app.start(&mut Cx::new(&mut widgets, &mut ui));
    widgets.set_root(&mut ui, root);
    widgets.layout(&mut ui);
    let mut scene = Scene::new();
    scene
        .apply(&ui.take_transaction().unwrap(), 0.0)
        .expect("valid");
    let view = widgets.cast::<ScrollView>(widgets.children(root)[0]);
    assert_eq!(widgets.widget(view).offset(), 0.0);

    // The row that the update adds counts: 7 rows of 50 in a view of 200.
    for (glide, offset) in [(false, 150.0), (true, 200.0)] {
        app.update(&mut Cx::new(&mut widgets, &mut ui), glide);
        widgets.layout(&mut ui);
        scene
            .apply(&ui.take_transaction().unwrap(), 0.0)
            .expect("valid");
        assert_eq!(widgets.widget(view).offset(), offset);
    }

    // No two IDs are equal, and a command for an ID that no view has
    // scrolls nothing.
    app.app_mut().named = ScrollId::new();
    assert_ne!(app.app().named, scroll);
    app.update(&mut Cx::new(&mut widgets, &mut ui), false);
    widgets.layout(&mut ui);
    assert_eq!(widgets.widget(view).offset(), 200.0);
}

#[test]
fn content_dragged_beyond_its_start_stretches_and_springs_back() {
    let mut harness = Harness::new();
    // Dragged 100 down at the top, the content follows by about 43: the
    // first button no longer reaches the top of the view.
    harness.pointer(PointerPhase::Down, (50.0, 50.0), 0.0);
    harness.pointer(PointerPhase::Move, (50.0, 100.0), 10.0);
    harness.pointer(PointerPhase::Move, (50.0, 150.0), 20.0);
    assert_eq!(harness.button_at(40.0, 20.0), None);
    assert_eq!(harness.button_at(45.0, 20.0), Some(0));
    // For the app, it is still at the start.
    assert_eq!(harness.offset(), 0.0);

    // Released after holding still, it returns, and nothing was tapped.
    harness.pointer(PointerPhase::Move, (50.0, 150.0), 300.0);
    let messages = harness.pointer(PointerPhase::Up, (50.0, 150.0), 400.0);
    assert!(messages.is_empty());
    assert_eq!(harness.button_at(40.0, 400.0), None);
    assert_eq!(harness.button_at(1.0, 3000.0), Some(0));
    assert_eq!(harness.offset(), 0.0);
}
