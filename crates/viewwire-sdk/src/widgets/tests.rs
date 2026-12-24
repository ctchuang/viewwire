//! Tests of the basic widgets together, against a real display scene.

use viewwire_display::{DrawCommand, Scene};

use super::*;
use crate::{Font, HorizontalAlignment, SceneProxy, Transition, easing, hex, rect};

struct Harness {
    ui: SceneProxy,
    scene: Scene,
    widgets: Widgets<()>,
}

impl Harness {
    /// A harness whose root is `root`.
    fn new(root: Stack) -> (Harness, WidgetRef<Stack>) {
        let mut harness = Harness {
            ui: SceneProxy::new(),
            scene: Scene::new(),
            widgets: Widgets::new(),
        };
        let root = harness.add(root);
        harness.widgets.set_root(&mut harness.ui, root);
        (harness, root)
    }

    fn add<T: Widget<()>>(&mut self, widget: T) -> WidgetRef<T> {
        self.widgets.add(&mut self.ui, widget)
    }

    fn set_children(&mut self, parent: impl Into<WidgetId>, children: &[WidgetId]) {
        self.widgets.set_children(&mut self.ui, parent, children);
    }

    fn sync(&mut self) {
        self.widgets.layout(&mut self.ui);
        if let Some(transaction) = self.ui.take_transaction() {
            self.scene
                .apply(&transaction, 0.0)
                .expect("display rejected");
        }
    }

    fn texts(&self) -> Vec<String> {
        let mut commands = Vec::new();
        self.scene.draw(0.0, &mut commands);
        commands
            .into_iter()
            .filter_map(|command| match command {
                DrawCommand::Text { text, .. } => Some(text.content.clone()),
                _ => None,
            })
            .collect()
    }
}

#[test]
fn a_stack_centers_a_label_that_fits_one_line() {
    let (mut harness, root) = Harness::new(Stack::new());
    let label = harness.add(Label::new("Hello").font(Font::new("sans-serif", 20.0)));
    harness.set_children(root, &[label.id()]);
    harness.sync();
    // Five characters of an estimated 11 pixels, in a line 25 high.
    assert_eq!(harness.widgets.frame(label), rect(372.5, 287.5, 55.0, 25.0));
    assert_eq!(harness.texts(), ["Hello"]);
    let hit = harness.scene.hit_test(400.0, 300.0, 0.0);
    assert_eq!(hit, Some(harness.widgets.layer(label).get()));
}

#[test]
fn a_fitting_stack_wraps_its_child_and_padding() {
    let (mut harness, root) = Harness::new(Stack::new().align(Align::Start, Align::Start));
    let panel = harness.add(Stack::new().padding(Insets::all(8.0)));
    let child = harness.add(Stack::new());
    harness.widgets.set_sizing(child, Sizing::fixed(40.0, 20.0));
    harness.set_children(panel, &[child.id()]);
    harness.set_children(root, &[panel.id()]);
    harness.sync();
    assert_eq!(harness.widgets.frame(panel), rect(0.0, 0.0, 56.0, 36.0));
    assert_eq!(harness.widgets.frame(child), rect(8.0, 8.0, 40.0, 20.0));
}

#[test]
fn a_filling_child_takes_the_space_inside_the_padding() {
    let (mut harness, root) = Harness::new(Stack::new().padding(Insets::symmetric(10.0, 20.0)));
    let child = harness.add(Stack::new());
    harness.widgets.set_sizing(child, Sizing::FILL);
    harness.set_children(root, &[child.id()]);
    harness.sync();
    assert_eq!(harness.widgets.frame(child), rect(10.0, 20.0, 780.0, 560.0));
}

#[test]
fn children_align_to_the_end() {
    let (mut harness, root) = Harness::new(Stack::new().align(Align::End, Align::Start));
    let child = harness.add(Stack::new());
    harness
        .widgets
        .set_sizing(child, Sizing::fixed(100.0, 50.0));
    harness.set_children(root, &[child.id()]);
    harness.sync();
    assert_eq!(harness.widgets.frame(child), rect(700.0, 0.0, 100.0, 50.0));
    harness
        .widgets
        .get(&mut harness.ui, root)
        .set_align(Align::Center, Align::End);
    harness.sync();
    assert_eq!(
        harness.widgets.frame(child),
        rect(350.0, 550.0, 100.0, 50.0)
    );
}

#[test]
fn new_text_resizes_the_label_and_its_panel() {
    let (mut harness, root) = Harness::new(Stack::new().align(Align::Start, Align::Start));
    let panel = harness.add(Stack::new().padding(Insets::all(4.0)));
    let label = harness.add(Label::new("7"));
    harness.set_children(panel, &[label.id()]);
    harness.set_children(root, &[panel.id()]);
    harness.sync();
    let narrow = harness.widgets.frame(panel).width;
    harness.widgets.get(&mut harness.ui, label).set_text("1234");
    harness.sync();
    assert!(harness.widgets.frame(panel).width > narrow);
    assert_eq!(harness.texts(), ["1234"]);
}

#[test]
fn a_label_changes_its_look() {
    let (mut harness, root) = Harness::new(Stack::new());
    let label = harness.add(Label::new("=").color(hex(0xffffff)));
    harness.set_children(root, &[label.id()]);
    harness.sync();
    let mut label = harness.widgets.get(&mut harness.ui, label);
    label.set_alignment(HorizontalAlignment::Right);
    label.set_font(Font::new("monospace", 30.0));
    label.set_color(hex(0x00ff00));
    label.animate_color(hex(0xff0000), Transition::new(100, easing::LINEAR));
    assert_eq!(label.widget().text(), "=");
    harness.sync();
    assert_eq!(harness.texts(), ["="]);
}
