use std::sync::{Arc, Mutex};

use viewwire_display::Scene;

use super::*;
use crate::widgets::{Constraints, LayoutCx, WidgetRef};

type Log = Arc<Mutex<Vec<String>>>;

/// Logs what it receives, and places its children at (`offset`, `offset`).
struct Probe {
    name: &'static str,
    size: Size,
    offset: f32,
    on_press: Response,
    /// Takes pointers that move further right than this.
    take_past: Option<f32>,
    /// Sends its name when a pointer it captured is released.
    message: bool,
    log: Log,
}

impl Probe {
    fn new(name: &'static str, size: f32, log: &Log) -> Probe {
        Probe {
            name,
            size: Size::new(size, size),
            offset: 100.0,
            on_press: Response::Handled,
            take_past: None,
            message: false,
            log: log.clone(),
        }
    }

    fn record(&self, entry: String) {
        self.log.lock().unwrap().push(entry);
    }
}

impl Widget<&'static str> for Probe {
    fn measure(&mut self, cx: &mut LayoutCx<'_, &'static str>, _c: Constraints) -> Size {
        for child in cx.children() {
            cx.measure(child, Constraints::loose(self.size));
        }
        self.size
    }

    fn place(&mut self, cx: &mut LayoutCx<'_, &'static str>, _size: Size) {
        for child in cx.children() {
            cx.place(child, self.offset, self.offset);
        }
    }

    fn pointer(&mut self, cx: &mut EventCx<'_, &'static str>, event: &WidgetPointer) -> Response {
        let WidgetPointer {
            phase,
            x,
            y,
            inside,
            ..
        } = *event;
        self.record(format!("{} {phase:?} {x} {y} {inside}", self.name));
        match phase {
            PointerPhase::Down => self.on_press,
            PointerPhase::Up if self.message => {
                cx.send(self.name);
                Response::Handled
            }
            _ => Response::Handled,
        }
    }

    fn hover(&mut self, _cx: &mut EventCx<'_, &'static str>, inside: bool) {
        let what = if inside { "enters" } else { "leaves" };
        self.record(format!("{} {what}", self.name));
    }

    fn intercept(&mut self, _cx: &mut EventCx<'_, &'static str>, event: &WidgetPointer) -> bool {
        let takes =
            event.phase == PointerPhase::Move && self.take_past.is_some_and(|x| event.x > x);
        if takes {
            self.record(format!("{} takes", self.name));
        }
        takes
    }
}

/// A root probe filling the viewport, with a 50 by 50 child at (100, 100).
struct Harness {
    ui: SceneProxy,
    scene: Scene,
    widgets: Widgets<&'static str>,
    child: WidgetRef<Probe>,
    log: Log,
}

impl Harness {
    fn new(root: impl FnOnce(Probe) -> Probe, child: impl FnOnce(Probe) -> Probe) -> Harness {
        let log = Log::default();
        let mut ui = SceneProxy::new();
        let mut widgets = Widgets::new();
        let root = widgets.add(&mut ui, root(Probe::new("root", 800.0, &log)));
        let child = widgets.add(&mut ui, child(Probe::new("child", 50.0, &log)));
        widgets.set_children(&mut ui, root, &[child.id()]);
        widgets.set_root(&mut ui, root);
        widgets.layout(&mut ui);
        let mut scene = Scene::new();
        scene
            .apply(&ui.take_transaction().unwrap(), 0.0)
            .expect("valid");
        Harness {
            ui,
            scene,
            widgets,
            child,
            log,
        }
    }

    /// Sends a pointer event at (`x`, `y`), hit-tested by the display.
    fn pointer(&mut self, phase: PointerPhase, x: f32, y: f32) -> Vec<&'static str> {
        let layer = match phase {
            PointerPhase::Leave => None,
            _ => self.scene.hit_test(x, y, 0.0).and_then(LayerId::from_wire),
        };
        let event = PointerEvent {
            phase,
            pointer_id: 1,
            x,
            y,
            layer,
        };
        self.widgets.pointer(&mut self.ui, &event)
    }

    fn log(&self) -> Vec<String> {
        std::mem::take(&mut *self.log.lock().unwrap())
    }
}

#[test]
fn a_captured_pointer_stays_with_its_widget_wherever_it_goes() {
    let mut harness = Harness::new(
        |root| Probe {
            on_press: Response::Ignored,
            ..root
        },
        |child| Probe {
            on_press: Response::Capture,
            ..child
        },
    );
    harness.pointer(PointerPhase::Down, 110.0, 120.0);
    harness.pointer(PointerPhase::Move, 500.0, 500.0);
    harness.pointer(PointerPhase::Up, 500.0, 500.0);
    assert_eq!(
        harness.log(),
        [
            "child Down 10 20 true",
            "child Move 400 400 false",
            "child Up 400 400 false",
        ]
    );
}

#[test]
fn an_ignored_press_goes_to_the_parent() {
    let mut harness = Harness::new(
        |root| Probe {
            on_press: Response::Capture,
            ..root
        },
        |child| Probe {
            on_press: Response::Ignored,
            ..child
        },
    );
    harness.pointer(PointerPhase::Down, 110.0, 120.0);
    harness.pointer(PointerPhase::Up, 110.0, 120.0);
    assert_eq!(
        harness.log(),
        [
            "child Down 10 20 true",
            "root Down 110 120 true",
            "root Up 110 120 true",
        ]
    );
}

#[test]
fn a_handled_press_is_not_captured() {
    let mut harness = Harness::new(|root| root, |child| child);
    harness.pointer(PointerPhase::Down, 110.0, 120.0);
    harness.pointer(PointerPhase::Up, 110.0, 120.0);
    assert_eq!(harness.log(), ["child Down 10 20 true"]);
}

#[test]
fn a_pointer_that_is_not_down_enters_and_leaves_widgets() {
    let mut harness = Harness::new(|root| root, |child| child);
    harness.pointer(PointerPhase::Move, 110.0, 110.0);
    assert_eq!(
        harness.log(),
        ["root enters", "child enters", "child Move 10 10 true"]
    );
    harness.pointer(PointerPhase::Move, 300.0, 300.0);
    assert_eq!(harness.log(), ["child leaves", "root Move 300 300 true"]);
    harness.pointer(PointerPhase::Leave, 0.0, 0.0);
    assert_eq!(harness.log(), ["root leaves"]);
}

#[test]
fn an_ancestor_takes_over_a_captured_pointer() {
    let mut harness = Harness::new(
        |root| Probe {
            take_past: Some(200.0),
            ..root
        },
        |child| Probe {
            on_press: Response::Capture,
            ..child
        },
    );
    harness.pointer(PointerPhase::Down, 110.0, 110.0);
    harness.pointer(PointerPhase::Move, 140.0, 110.0);
    harness.pointer(PointerPhase::Move, 250.0, 110.0);
    harness.pointer(PointerPhase::Up, 250.0, 110.0);
    assert_eq!(
        harness.log(),
        [
            "child Down 10 10 true",
            "child Move 40 10 true",
            "root takes",
            "child Cancel 150 10 false",
            "root Up 250 110 true",
        ]
    );
}

#[test]
fn widgets_send_messages_to_the_app() {
    let mut harness = Harness::new(
        |root| root,
        |child| Probe {
            on_press: Response::Capture,
            message: true,
            ..child
        },
    );
    assert!(harness.pointer(PointerPhase::Down, 110.0, 110.0).is_empty());
    assert_eq!(harness.pointer(PointerPhase::Up, 110.0, 110.0), ["child"]);
}

#[test]
fn a_removed_widget_loses_its_pointers() {
    let mut harness = Harness::new(
        |root| root,
        |child| Probe {
            on_press: Response::Capture,
            message: true,
            ..child
        },
    );
    harness.pointer(PointerPhase::Move, 110.0, 110.0);
    harness.pointer(PointerPhase::Down, 110.0, 110.0);
    harness.widgets.remove(&mut harness.ui, harness.child);
    harness.log();
    assert!(harness.pointer(PointerPhase::Up, 110.0, 110.0).is_empty());
    harness.pointer(PointerPhase::Leave, 0.0, 0.0);
    assert_eq!(harness.log(), ["root leaves"]);
}

/// Remembers the layer of each event it gets.
struct Layered(Arc<Mutex<Vec<Option<LayerId>>>>);

impl Widget<()> for Layered {
    fn mount(&mut self, ui: &mut SceneProxy, layer: LayerId) {
        let inner = ui.create_layer(crate::Props::new().frame(crate::rect(0.0, 0.0, 10.0, 10.0)));
        ui.set_children(layer, &[inner]);
    }

    fn measure(&mut self, _cx: &mut LayoutCx<'_, ()>, _c: Constraints) -> Size {
        Size::new(100.0, 100.0)
    }

    fn place(&mut self, _cx: &mut LayoutCx<'_, ()>, _size: Size) {}

    fn pointer(&mut self, _cx: &mut EventCx<'_, ()>, event: &WidgetPointer) -> Response {
        self.0.lock().unwrap().push(event.layer);
        Response::Capture
    }
}

#[test]
fn a_widget_sees_which_of_its_layers_was_hit() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let mut ui = SceneProxy::new();
    let mut widgets = Widgets::new();
    let widget = widgets.add(&mut ui, Layered(seen.clone()));
    widgets.set_root(&mut ui, widget);
    widgets.layout(&mut ui);
    let mut scene = Scene::new();
    scene
        .apply(&ui.take_transaction().unwrap(), 0.0)
        .expect("valid");
    for (phase, x) in [(PointerPhase::Down, 5.0), (PointerPhase::Up, 50.0)] {
        let event = PointerEvent {
            phase,
            pointer_id: 1,
            x,
            y: 5.0,
            layer: scene.hit_test(x, 5.0, 0.0).and_then(LayerId::from_wire),
        };
        widgets.pointer(&mut ui, &event);
    }
    let root = widgets.layer(widget);
    let seen = seen.lock().unwrap();
    assert_eq!(seen.len(), 2);
    assert_ne!(seen[0], Some(root));
    assert!(ui.is_within(seen[0].unwrap(), root));
    assert_eq!(seen[1], Some(root));
}
