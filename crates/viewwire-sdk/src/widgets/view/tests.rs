use viewwire_display::Scene;

use super::*;
use crate::widgets::{
    Button, ButtonStyle, Column, Commands, Grid, ImperativeAdapter, Label, Length, Row, Slider,
    SliderStyle, Spacer, Stack, Toggle, ToggleStyle, Widgets,
};
use crate::{PointerEvent, PointerPhase, SceneGraphApp, SceneProxy, Transition, hex};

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

impl App for Model {
    type Message = Msg;

    fn update(&mut self, message: Msg, _: &mut Commands<Msg>) {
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

/// Runs a [`App`] against a display's scene, which checks every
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
    let mut app = ImperativeAdapter::new(ViewAdapter::new(Model::default()));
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

impl App for Two {
    type Message = ();

    fn update(&mut self, (): (), _: &mut Commands<()>) {}

    fn view(&self) -> impl View<()> + use<> {
        (Label::new("one"), Label::new("two"))
    }
}

#[test]
#[should_panic(expected = "an app's view describes one widget")]
fn an_apps_view_must_describe_one_widget() {
    let mut ui = SceneProxy::new();
    ImperativeAdapter::new(ViewAdapter::new(Two)).start(&mut ui);
}

/// An app whose whole view changes type.
struct Swap(bool);

impl App for Swap {
    type Message = ();

    fn update(&mut self, (): (), _: &mut Commands<()>) {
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

const SLIDER: SliderStyle = SliderStyle {
    track: hex(0x444444),
    fill: hex(0x3388ff),
    knob: hex(0xffffff),
};

const TOGGLE: ToggleStyle = ToggleStyle {
    off: hex(0x444444),
    on: hex(0x33cc66),
    knob: hex(0xffffff),
};

#[derive(Clone, Debug, PartialEq)]
enum PanelMsg {
    Level(f32),
    On(bool),
    Corner(u32),
}

/// A grid of two by two with a slider, a toggle, and a label whose cell
/// changes.
struct Panel {
    level: f32,
    on: bool,
    corner: u32,
}

impl App for Panel {
    type Message = PanelMsg;

    fn update(&mut self, message: PanelMsg, _: &mut Commands<PanelMsg>) {
        match message {
            PanelMsg::Level(level) => self.level = level,
            PanelMsg::On(on) => self.on = on,
            PanelMsg::Corner(corner) => self.corner = corner,
        }
    }

    fn view(&self) -> impl View<PanelMsg> + use<> {
        Grid::new(2, 2, 0.0).children((
            Slider::new(self.level, SLIDER).on_change(PanelMsg::Level),
            Cell::at(self.corner, 1).with(Label::new("corner")),
            Toggle::new(self.on, TOGGLE).on_change(PanelMsg::On),
        ))
    }
}

#[test]
fn a_grid_a_slider_and_a_toggle_follow_the_view() {
    let mut widgets = Widgets::new();
    let mut ui = SceneProxy::new();
    let mut scene = Scene::new();
    let mut adapter = ViewAdapter::new(Panel {
        level: 0.25,
        on: false,
        corner: 1,
    });
    let grid = adapter.start(&mut Cx::new(&mut widgets, &mut ui));
    widgets.set_root(&mut ui, grid);
    let mut send = |widgets: &mut Widgets<PanelMsg>, message: Option<PanelMsg>| {
        if let Some(message) = message {
            adapter.update(&mut Cx::new(widgets, &mut ui), message);
        }
        widgets.layout(&mut ui);
        if let Some(transaction) = ui.take_transaction() {
            scene.apply(&transaction, 0.0).expect("valid");
        }
    };
    send(&mut widgets, None);

    let children = widgets.children(grid).to_vec();
    let slider = widgets.cast::<Slider<PanelMsg>>(children[0]);
    let toggle = widgets.cast::<Toggle<PanelMsg>>(children[2]);
    // The slider and the toggle take the cells in their order among the
    // children; the label has the cell it asks for.
    let area = widgets.frame(grid);
    let (middle_x, middle_y) = (area.width / 2.0, area.height / 2.0);
    assert!(widgets.frame(slider).x < middle_x && widgets.frame(slider).y < middle_y);
    assert!(widgets.frame(children[1]).x >= middle_x);
    assert!(widgets.frame(children[1]).y >= middle_y);
    assert!(widgets.frame(toggle).x < middle_x && widgets.frame(toggle).y >= middle_y);
    assert_eq!(widgets.widget(slider).value(), 0.25);
    assert!(!widgets.widget(toggle).is_on());

    send(&mut widgets, Some(PanelMsg::Level(0.75)));
    send(&mut widgets, Some(PanelMsg::On(true)));
    send(&mut widgets, Some(PanelMsg::Corner(0)));
    assert_eq!(widgets.children(grid), children);
    assert_eq!(widgets.widget(slider).value(), 0.75);
    assert!(widgets.widget(toggle).is_on());
    assert!(widgets.frame(children[1]).y < middle_y);
}

/// Labels with keys in the order given, each faded by `fade`, which
/// animates.
struct Ordered {
    order: Vec<u32>,
    fade: f32,
}

impl App for Ordered {
    type Message = (Vec<u32>, f32);

    fn update(&mut self, (order, fade): (Vec<u32>, f32), _: &mut Commands<(Vec<u32>, f32)>) {
        self.order = order;
        self.fade = fade;
    }

    fn view(&self) -> impl View<(Vec<u32>, f32)> + use<> {
        let labels = self.order.iter().map(|&key| {
            let label = Label::new(&key.to_string())
                .style(
                    Style::new()
                        .opacity(self.fade)
                        .background_color(hex(0x336699))
                        .backface_visible(self.fade > 0.5),
                )
                .animate(Transition::new(1000, crate::easing::LINEAR));
            (key, label)
        });
        Column::new().children(Keyed::new(labels))
    }
}

#[test]
fn keyed_views_keep_their_widgets_and_style_changes_animate() {
    let mut widgets = Widgets::new();
    let mut ui = SceneProxy::new();
    let mut scene = Scene::new();
    let mut adapter = ViewAdapter::new(Ordered {
        order: vec![1, 2, 3],
        fade: 1.0,
    });
    let column = adapter.start(&mut Cx::new(&mut widgets, &mut ui));
    widgets.set_root(&mut ui, column);
    widgets.layout(&mut ui);
    scene
        .apply(&ui.take_transaction().unwrap(), 0.0)
        .expect("valid");
    let before = widgets.children(column).to_vec();
    let text = |widgets: &Widgets<_>, id: WidgetId| {
        widgets.widget(widgets.cast::<Label>(id)).text().to_owned()
    };

    // 3 moves to the front, 2 goes, 4 comes; 1 and 3 keep their widgets.
    adapter.update(&mut Cx::new(&mut widgets, &mut ui), (vec![3, 1, 4], 0.0));
    widgets.layout(&mut ui);
    let transaction = ui.take_transaction().unwrap();
    scene.apply(&transaction, 0.0).expect("valid");
    let after = widgets.children(column).to_vec();
    assert_eq!(after[0], before[2]);
    assert_eq!(after[1], before[0]);
    assert!(!widgets.exists(before[1]));
    assert_eq!(text(&widgets, after[2]), "4");
    assert_eq!(widgets.len(), 4);

    // The opacity of 1 and 3 animates, while their backface visibility,
    // which cannot be animated, was set at once, or the display would have
    // refused the transaction. The new 4 starts faded.
    let opacity = |now: f64| {
        let mut commands = Vec::new();
        scene.draw(now, &mut commands);
        commands
            .iter()
            .filter_map(|command| match command {
                viewwire_display::DrawCommand::Fill { color, .. } => Some(color.alpha),
                _ => None,
            })
            .fold(0.0, f32::max)
    };
    assert_eq!(opacity(0.0), 1.0);
    assert!((opacity(500.0) - 0.5).abs() < 1e-3, "{}", opacity(500.0));
    assert_eq!(opacity(1000.0), 0.0);
}

#[test]
#[should_panic(expected = "keys are unique")]
fn keys_are_unique() {
    let mut widgets = Widgets::new();
    let mut ui = SceneProxy::new();
    let mut adapter = ViewAdapter::new(Ordered {
        order: vec![1],
        fade: 1.0,
    });
    adapter.start(&mut Cx::new(&mut widgets, &mut ui));
    adapter.update(&mut Cx::new(&mut widgets, &mut ui), (vec![2, 2], 1.0));
}

/// Adds what it is sent, and asks for 10 more a second after a 1.
struct Delayed(u32);

impl App for Delayed {
    type Message = u32;

    fn update(&mut self, amount: u32, commands: &mut Commands<u32>) {
        self.0 += amount;
        if amount == 1 {
            commands.after(Duration::from_secs(1), 10);
        }
    }

    fn view(&self) -> impl View<u32> + use<> {
        Label::new(&self.0.to_string())
    }
}

#[test]
fn a_timer_sends_its_message_when_it_is_due() {
    let mut widgets = Widgets::new();
    let mut ui = SceneProxy::new();
    let mut adapter = ViewAdapter::new(Delayed(0));
    let root = adapter.start(&mut Cx::new(&mut widgets, &mut ui));
    widgets.set_root(&mut ui, root);
    assert_eq!(adapter.tick_interval(), None);
    adapter.update(&mut Cx::new(&mut widgets, &mut ui), 1);
    assert_eq!(adapter.tick_interval(), Some(TIMER_RESOLUTION));
    // Not due yet.
    adapter.tick(&mut Cx::new(&mut widgets, &mut ui));
    assert_eq!(adapter.app().0, 1);
    adapter.expire_timers();
    adapter.tick(&mut Cx::new(&mut widgets, &mut ui));
    assert_eq!(adapter.app().0, 11);
    assert_eq!(adapter.tick_interval(), None);
    let label = widgets.cast::<Label>(widgets.root().expect("root"));
    assert_eq!(widgets.widget(label).text(), "11");
}

/// Shows the width of its viewport.
#[derive(Default)]
struct Measured(f32);

impl App for Measured {
    type Message = ();

    fn update(&mut self, (): (), _: &mut Commands<()>) {}

    fn view(&self) -> impl View<()> + use<> {
        Label::new(&self.0.to_string())
    }

    fn viewport_changed(&mut self, (width, _): (f32, f32)) {
        self.0 = width;
    }
}

#[test]
fn an_app_learns_its_viewport_before_its_view() {
    let mut ui = SceneProxy::new();
    ui.set_viewport(300.0, 200.0);
    let mut app = ImperativeAdapter::new(ViewAdapter::new(Measured::default()));
    app.start(&mut ui);
    let shown = |app: &ImperativeAdapter<ViewAdapter<Measured>>| {
        let widgets = app.widgets();
        let label = widgets.cast::<Label>(widgets.root().expect("root"));
        widgets.widget(label).text().to_owned()
    };
    assert_eq!(shown(&app), "300");
    ui.set_viewport(500.0, 200.0);
    app.viewport_changed(&mut ui);
    assert_eq!(shown(&app), "500");
}

/// A panel that fades in when it appears.
struct Appearing;

impl App for Appearing {
    type Message = ();

    fn update(&mut self, (): (), _: &mut Commands<()>) {}

    fn view(&self) -> impl View<()> + use<> {
        Stack::new()
            .sizing(Sizing::FILL)
            .style(Style::new().background_color(hex(0x336699)).opacity(1.0))
            .animate(Transition::new(1000, crate::easing::LINEAR))
            .enter_from(Style::new().opacity(0.0).corner_radius(8.0))
    }
}

#[test]
fn a_widget_enters_from_the_style_it_is_given() {
    let mut ui = SceneProxy::new();
    let mut scene = Scene::new();
    ui.set_viewport(100.0, 100.0);
    ImperativeAdapter::new(ViewAdapter::new(Appearing)).start(&mut ui);
    scene
        .apply(&ui.take_transaction().unwrap(), 0.0)
        .expect("valid");
    let opacity = |now: f64| {
        let mut commands = Vec::new();
        scene.draw(now, &mut commands);
        commands
            .iter()
            .find_map(|command| match command {
                viewwire_display::DrawCommand::Fill { color, .. } => Some(color.alpha),
                _ => None,
            })
            .unwrap_or(0.0)
    };
    assert_eq!(opacity(0.0), 0.0);
    assert!((opacity(500.0) - 0.5).abs() < 1e-3, "{}", opacity(500.0));
    assert_eq!(opacity(1000.0), 1.0);
}

/// Shows `view(false)`, or `view(true)` once flipped.
struct Flip {
    flipped: bool,
    view: fn(bool) -> AnyView<()>,
}

impl App for Flip {
    type Message = ();

    fn update(&mut self, (): (), _: &mut Commands<()>) {}

    fn view(&self) -> impl View<()> + use<> {
        (self.view)(self.flipped)
    }
}

/// Red, or blue when `blue`.
fn red_or_blue(blue: bool) -> crate::Color {
    hex(if blue { 0x0000ff } else { 0xff0000 })
}

const A_SECOND: Transition = Transition::new(1000, crate::easing::LINEAR);

/// The scene of a `Flip` app halfway through flipping.
fn halfway(view: fn(bool) -> AnyView<()>) -> Scene {
    let mut ui = SceneProxy::new();
    let mut scene = Scene::new();
    let mut app = ImperativeAdapter::new(ViewAdapter::new(Flip {
        flipped: false,
        view,
    }));
    app.start(&mut ui);
    scene.apply(&ui.take_transaction().unwrap(), 0.0).unwrap();
    app.app_mut().app_mut().flipped = true;
    app.tick(&mut ui);
    scene.apply(&ui.take_transaction().unwrap(), 0.0).unwrap();
    scene
}

/// Whether something is drawn halfway between red and blue at `now`.
fn draws_purple(scene: &Scene, now: f64) -> bool {
    let mut commands = Vec::new();
    scene.draw(now, &mut commands);
    commands.iter().any(|command| {
        let color = match command {
            viewwire_display::DrawCommand::Fill { color, .. }
            | viewwire_display::DrawCommand::Text { color, .. } => color,
            _ => return false,
        };
        (color.red - 0.5).abs() < 0.01 && color.green == 0.0 && (color.blue - 0.5).abs() < 0.01
    })
}

#[test]
fn animated_views_change_the_colors_of_labels_buttons_and_sliders_gradually() {
    let views: [fn(bool) -> AnyView<()>; 3] = [
        |blue| AnyView::new(Label::new("Hi").color(red_or_blue(blue)).animate(A_SECOND)),
        |blue| {
            let style = ButtonStyle {
                background: red_or_blue(blue),
                ..STYLE
            };
            AnyView::new(Button::new("Hi", style).animate(A_SECOND))
        },
        |blue| {
            let style = SliderStyle {
                track: red_or_blue(blue),
                fill: hex(0x333333),
                knob: hex(0xffffff),
            };
            AnyView::new(Slider::new(0.5, style).animate(A_SECOND))
        },
    ];
    for (index, view) in views.into_iter().enumerate() {
        let scene = halfway(view);
        assert!(draws_purple(&scene, 500.0), "view {index}");
        assert!(!draws_purple(&scene, 1000.0), "view {index}");
    }
}

#[test]
fn an_animated_toggle_slides_with_the_views_transition() {
    let scene = halfway(|on| {
        let style = ToggleStyle {
            off: hex(0x333333),
            on: hex(0x32d74b),
            knob: hex(0xffffff),
        };
        AnyView::new(Toggle::new(on, style).animate(A_SECOND))
    });
    let knob_x = |now: f64| {
        let mut commands = Vec::new();
        scene.draw(now, &mut commands);
        commands
            .iter()
            .find_map(|command| match command {
                viewwire_display::DrawCommand::Fill { quad, color, .. } if color.red == 1.0 => {
                    Some(quad.transform.apply(0.0, 0.0, 0.0)[0])
                }
                _ => None,
            })
            .expect("the knob")
    };
    let (start, end) = (knob_x(0.0), knob_x(1000.0));
    assert!(end > start);
    // Its own slide takes 200 ms; the view's takes a second.
    let middle = knob_x(500.0);
    assert!(
        (middle - (start + end) / 2.0).abs() < 0.5,
        "{start} {middle} {end}"
    );
}

/// A column of rows with keys, 20 high, which slides them when `animated`.
struct Rows {
    keys: Vec<u32>,
    animated: bool,
}

impl App for Rows {
    type Message = (Vec<u32>, bool);

    fn update(&mut self, (keys, animated): (Vec<u32>, bool), _: &mut Commands<(Vec<u32>, bool)>) {
        self.keys = keys;
        self.animated = animated;
    }

    fn view(&self) -> impl View<(Vec<u32>, bool)> + use<> {
        let rows = self.keys.iter().map(|&key| {
            let row = Stack::new()
                .sizing(Sizing::fixed(100.0, 20.0))
                .style(Style::new().background_color(hex(key)));
            (key, row)
        });
        let column = Column::new().sizing(Sizing::FILL);
        let column = match self.animated {
            true => column
                .animate(A_SECOND)
                .items_enter_from(Style::new().opacity(0.0))
                .items_exit_to(Style::new().opacity(0.0)),
            false => column,
        };
        column.children(Keyed::new(rows))
    }
}

#[test]
fn an_animated_column_slides_its_rows_when_one_is_inserted() {
    let mut ui = SceneProxy::new();
    let mut scene = Scene::new();
    let mut app = ImperativeAdapter::new(ViewAdapter::new(Rows {
        keys: vec![1, 2],
        animated: true,
    }));
    app.start(&mut ui);
    scene
        .apply(&ui.take_transaction().unwrap(), 0.0)
        .expect("valid");
    let column = app.widgets().root().unwrap();
    let rows = app.widgets().children(column).to_vec();
    let layer =
        |app: &ImperativeAdapter<ViewAdapter<Rows>>, row| Some(app.widgets().layer(row).get());
    // The rows are centered across the column, at 350 to 450.
    assert_eq!(scene.hit_test(400.0, 25.0, 0.0), layer(&app, rows[1]));

    // A row inserted between them takes its place at once, under the row
    // after it, which slides down from 20 to 40.
    let mut show =
        |app: &mut ImperativeAdapter<ViewAdapter<Rows>>, scene: &mut Scene, keys, animated| {
            *app.app_mut().app_mut() = Rows { keys, animated };
            app.tick(&mut ui);
            scene
                .apply(&ui.take_transaction().unwrap(), 0.0)
                .expect("valid");
        };
    show(&mut app, &mut scene, vec![1, 3, 2], true);
    let after = app.widgets().children(column).to_vec();
    assert_eq!([after[0], after[2]], [rows[0], rows[1]]);
    assert_eq!(app.widgets().frame(rows[1]).y, 40.0);
    assert_eq!(scene.hit_test(400.0, 25.0, 0.0), layer(&app, rows[1]));
    assert_eq!(scene.hit_test(400.0, 25.0, 500.0), layer(&app, after[1]));
    assert_eq!(scene.hit_test(400.0, 35.0, 500.0), layer(&app, rows[1]));
    assert_eq!(scene.hit_test(400.0, 45.0, 1000.0), layer(&app, rows[1]));

    // Without the transition, a row that goes lets the others jump.
    show(&mut app, &mut scene, vec![1, 2], false);
    assert_eq!(scene.hit_test(400.0, 25.0, 0.0), layer(&app, rows[1]));
}

#[test]
fn an_animated_columns_rows_fade_in_and_out() {
    let mut ui = SceneProxy::new();
    let mut scene = Scene::new();
    let mut app = ImperativeAdapter::new(ViewAdapter::new(Rows {
        keys: vec![1, 2],
        animated: true,
    }));
    app.start(&mut ui);
    scene
        .apply(&ui.take_transaction().unwrap(), 0.0)
        .expect("valid");
    // How opaque the row with `key`, which is its color, is at `now`.
    let alpha = |scene: &Scene, key: u32, now: f64| {
        let mut commands = Vec::new();
        scene.draw(now, &mut commands);
        commands.iter().find_map(|command| match command {
            viewwire_display::DrawCommand::Fill { color, .. } if color.blue == hex(key).blue => {
                Some(color.alpha)
            }
            _ => None,
        })
    };
    let mut show = |app: &mut ImperativeAdapter<ViewAdapter<Rows>>, scene: &mut Scene, keys| {
        *app.app_mut().app_mut() = Rows {
            keys,
            animated: true,
        };
        app.tick(&mut ui);
        if let Some(transaction) = ui.take_transaction() {
            scene.apply(&transaction, 0.0).expect("valid");
        }
    };
    // The rows the column starts with are simply there.
    assert_eq!(alpha(&scene, 1, 0.0), Some(1.0));

    // Row 3 fades in while row 1 fades out, its widget already gone.
    show(&mut app, &mut scene, vec![3, 2]);
    assert_eq!(app.widgets().len(), 3);
    assert_eq!(alpha(&scene, 3, 500.0), Some(0.5));
    assert_eq!(alpha(&scene, 1, 500.0), Some(0.5));
    assert_eq!(alpha(&scene, 2, 500.0), Some(1.0));
    let layers = scene.layer_count();

    // When the exit has played, the layers of row 1 go.
    app.expire_exits();
    show(&mut app, &mut scene, vec![3, 2]);
    assert_eq!(scene.layer_count(), layers - 2);
    assert_eq!(alpha(&scene, 1, 500.0), None);
    assert_eq!(app.tick_interval(), None);
}
