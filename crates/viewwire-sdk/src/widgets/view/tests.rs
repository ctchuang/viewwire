use viewwire_viewer::Scene;

use super::*;
use crate::widgets::{
    AppAdapter, Button, ButtonStyle, Column, Label, Length, Row, Spacer, Widgets,
};
use crate::{App, PointerEvent, PointerPhase, SceneProxy, hex};

const STYLE: ButtonStyle = ButtonStyle {
    background: hex(0x333333),
    pressed_background: hex(0x666666),
    text: hex(0xffffff),
};

#[derive(Clone, Debug, PartialEq)]
enum Msg {
    Count,
    Nothing,
    Banner(bool),
    Rows(Vec<&'static str>),
    Wide(bool),
    Text(bool),
}

/// An app whose view has every kind of view in it.
#[derive(Default)]
struct Model {
    count: u32,
    banner: bool,
    rows: Vec<&'static str>,
    wide: bool,
    text: bool,
}

impl ViewApp for Model {
    type Message = Msg;

    fn update(&mut self, message: Msg) {
        match message {
            Msg::Count => self.count += 1,
            Msg::Nothing => {}
            Msg::Banner(banner) => self.banner = banner,
            Msg::Rows(rows) => self.rows = rows,
            Msg::Wide(wide) => self.wide = wide,
            Msg::Text(text) => self.text = text,
        }
    }

    fn view(&self) -> impl View<Msg> + use<> {
        let rows: Vec<Label> = self.rows.iter().map(|row| Label::new(row)).collect();
        let (sizing, color) = if self.wide {
            (Sizing::new(Length::Fill, Length::Fit), 0x112233)
        } else {
            (Sizing::FIT, 0x445566)
        };
        Column::new().gap(4.0).children((
            Label::new(&self.count.to_string()),
            Button::new("+", STYLE).on_tap(Msg::Count),
            self.banner.then(|| Label::new("banner")),
            Row::new()
                .sizing(sizing)
                .style(Style::new().background_color(hex(color)))
                .children(rows),
            if self.text {
                AnyView::new(Label::new("text"))
            } else {
                AnyView::new(Spacer::new())
            },
            Label::new("end"),
        ))
    }
}

/// Runs a [`ViewApp`] against a viewer's scene, which checks every
/// transaction.
struct Harness {
    adapter: ViewAdapter<Model>,
    widgets: Widgets<Msg>,
    ui: SceneProxy,
    scene: Scene,
}

impl Harness {
    fn new() -> Harness {
        let mut harness = Harness {
            adapter: ViewAdapter::new(Model::default()),
            widgets: Widgets::new(),
            ui: SceneProxy::new(),
            scene: Scene::new(),
        };
        let root = harness
            .adapter
            .start(&mut Cx::new(&mut harness.widgets, &mut harness.ui));
        harness.widgets.set_root(&mut harness.ui, root);
        assert!(harness.flush() > 0);
        harness
    }

    /// Lays out, applies what changed to the scene, and returns how many
    /// operations that took.
    fn flush(&mut self) -> usize {
        self.widgets.layout(&mut self.ui);
        let Some(transaction) = self.ui.take_transaction() else {
            return 0;
        };
        self.scene.apply(&transaction, 0.0).expect("valid");
        transaction.operations.len()
    }

    /// Sends the app a message, and returns how many operations it took.
    fn send(&mut self, message: Msg) -> usize {
        self.adapter
            .update(&mut Cx::new(&mut self.widgets, &mut self.ui), message);
        self.flush()
    }

    /// The children of the column.
    fn children(&self) -> Vec<WidgetId> {
        self.widgets.children(self.widgets.root().unwrap()).to_vec()
    }

    fn text(&self, id: WidgetId) -> &str {
        self.widgets.widget(self.widgets.cast::<Label>(id)).text()
    }
}

#[test]
fn a_view_builds_its_widgets() {
    let harness = Harness::new();
    let children = harness.children();
    // The count, the button, the row, the spacer, and the end.
    assert_eq!(children.len(), 5);
    assert_eq!(harness.text(children[0]), "0");
    assert_eq!(harness.text(children[4]), "end");
    assert_eq!(harness.widgets.len(), 6);
    harness.widgets.cast::<Button<Msg>>(children[1]);
    harness.widgets.cast::<Row>(children[2]);
    harness.widgets.cast::<Spacer>(children[3]);
}

#[test]
fn the_same_view_changes_nothing() {
    let mut harness = Harness::new();
    assert_eq!(harness.send(Msg::Nothing), 0);
}

#[test]
fn a_change_of_state_changes_only_what_differs() {
    let mut harness = Harness::new();
    let before = harness.children();
    // Only the label's text is sent.
    assert_eq!(harness.send(Msg::Count), 1);
    assert_eq!(harness.children(), before);
    assert_eq!(harness.text(before[0]), "1");
}

#[test]
fn an_optional_view_comes_and_goes() {
    let mut harness = Harness::new();
    let before = harness.children();
    harness.send(Msg::Banner(true));
    let with = harness.children();
    assert_eq!(with.len(), 6);
    assert_eq!(harness.text(with[2]), "banner");
    assert_eq!([&with[..2], &with[3..]].concat(), before);

    harness.send(Msg::Banner(false));
    assert_eq!(harness.children(), before);
    assert!(!harness.widgets.exists(with[2]));
    assert_eq!(harness.widgets.len(), 6);
}

#[test]
fn a_list_of_views_grows_and_shrinks() {
    let mut harness = Harness::new();
    let row = harness.children()[2];
    harness.send(Msg::Rows(vec!["a", "b", "c"]));
    let three = harness.widgets.children(row).to_vec();
    assert_eq!(three.len(), 3);
    assert_eq!(harness.text(three[2]), "c");

    harness.send(Msg::Rows(vec!["x"]));
    assert_eq!(harness.widgets.children(row), &three[..1]);
    assert_eq!(harness.text(three[0]), "x");
    assert!(!harness.widgets.exists(three[1]));
    assert!(!harness.widgets.exists(three[2]));

    harness.send(Msg::Rows(Vec::new()));
    assert!(harness.widgets.children(row).is_empty());
    assert_eq!(harness.widgets.len(), 6);
}

#[test]
fn a_view_of_another_type_replaces_the_widget() {
    let mut harness = Harness::new();
    let before = harness.children();
    harness.send(Msg::Text(true));
    let after = harness.children();
    assert!(!harness.widgets.exists(before[3]));
    assert_eq!(harness.text(after[3]), "text");
    assert_eq!(after[..3], before[..3]);
    assert_eq!(after[4], before[4]);
    assert_eq!(harness.widgets.len(), 6);

    // The same type again keeps the widget.
    assert_eq!(harness.send(Msg::Text(true)), 0);
    assert_eq!(harness.children(), after);
}

#[test]
fn sizing_and_style_follow_the_view() {
    let mut harness = Harness::new();
    let row = harness.children()[2];
    assert_eq!(harness.widgets.sizing(row), Sizing::FIT);
    assert_eq!(harness.widgets.frame(row).width, 0.0);
    // The background color, and the frame of the row, now as wide as the
    // column.
    assert_eq!(harness.send(Msg::Wide(true)), 2);
    assert_eq!(
        harness.widgets.sizing(row),
        Sizing::new(Length::Fill, Length::Fit)
    );
    let column = harness.widgets.root().unwrap();
    assert!(harness.widgets.frame(row).width > 0.0);
    assert_eq!(
        harness.widgets.frame(row).width,
        harness.widgets.frame(column).width
    );
}

#[test]
fn a_tap_reaches_update_and_the_view_follows() {
    let mut ui = SceneProxy::new();
    let mut app = AppAdapter::new(ViewAdapter::new(Model::default()));
    app.start(&mut ui);
    let mut scene = Scene::new();
    scene
        .apply(&ui.take_transaction().unwrap(), 0.0)
        .expect("valid");
    let children = app.widgets().children(app.widgets().root().unwrap());
    let (label, button) = (children[0], children[1]);
    let frame = app.widgets().frame_in_viewport(button);
    let (x, y) = (frame.x + frame.width / 2.0, frame.y + frame.height / 2.0);
    for phase in [PointerPhase::Down, PointerPhase::Up] {
        let layer = scene
            .hit_test(x, y, 0.0)
            .and_then(crate::LayerId::from_wire);
        let event = PointerEvent {
            phase,
            pointer_id: 1,
            x,
            y,
            layer,
        };
        app.pointer(&mut ui, &event);
    }
    assert_eq!(app.app().app().count, 1);
    let label = app.widgets().cast::<Label>(label);
    assert_eq!(app.widgets().widget(label).text(), "1");
    scene
        .apply(&ui.take_transaction().unwrap(), 0.0)
        .expect("valid");
}

struct Two;

impl ViewApp for Two {
    type Message = ();

    fn update(&mut self, (): ()) {}

    fn view(&self) -> impl View<()> + use<> {
        (Label::new("one"), Label::new("two"))
    }
}

#[test]
#[should_panic(expected = "an app's view describes one widget")]
fn an_apps_view_must_describe_one_widget() {
    let mut ui = SceneProxy::new();
    AppAdapter::new(ViewAdapter::new(Two)).start(&mut ui);
}

/// An app whose whole view changes type.
struct Swap(bool);

impl ViewApp for Swap {
    type Message = ();

    fn update(&mut self, (): ()) {
        self.0 = !self.0;
    }

    fn view(&self) -> impl View<()> + use<> {
        if self.0 {
            AnyView::new(Column::new().children(Label::new("in a column")))
        } else {
            AnyView::new(Label::new("alone"))
        }
    }

    fn tick(&mut self) {
        self.0 = !self.0;
    }
}

#[test]
fn the_root_can_be_replaced() {
    let mut widgets = Widgets::new();
    let mut ui = SceneProxy::new();
    let mut scene = Scene::new();
    let mut adapter = ViewAdapter::new(Swap(false));
    let label = adapter.start(&mut Cx::new(&mut widgets, &mut ui));
    widgets.set_root(&mut ui, label);
    widgets.layout(&mut ui);
    scene
        .apply(&ui.take_transaction().unwrap(), 0.0)
        .expect("valid");

    adapter.update(&mut Cx::new(&mut widgets, &mut ui), ());
    widgets.layout(&mut ui);
    scene
        .apply(&ui.take_transaction().unwrap(), 0.0)
        .expect("valid");
    let column = widgets.root().unwrap();
    assert!(!widgets.exists(label));
    widgets.cast::<Column>(column);
    assert_eq!(widgets.len(), 2);

    // A tick shows the view again too.
    adapter.tick(&mut Cx::new(&mut widgets, &mut ui));
    assert!(!widgets.exists(column));
    assert_eq!(widgets.len(), 1);
}
