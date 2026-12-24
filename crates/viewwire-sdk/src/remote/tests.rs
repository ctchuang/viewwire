use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use viewwire_display::Scene;
use viewwire_protocol::v1::{self, Operation, Transaction};

use super::*;
use crate::{Embedded, GestureValue, Props, Rect, Session, hex, rect};

type Log = Arc<Mutex<Vec<String>>>;

/// The app at the far end: fills its viewport, has a small handle with a
/// gesture value, and records what it is told.
struct Panel {
    root: Option<LayerId>,
    log: Log,
}

impl SceneGraphApp for Panel {
    fn start(&mut self, ui: &mut SceneProxy) {
        let (width, height) = ui.viewport();
        self.log.lock().unwrap().push(format!("{width}x{height}"));
        let root = ui.create_layer(
            Props::new()
                .frame(rect(0.0, 0.0, width, height))
                .background_color(hex(0x336699)),
        );
        let handle = ui.create_layer(Props::new().frame(rect(0.0, 0.0, 10.0, 10.0)));
        ui.set_children(root, &[handle]);
        ui.set_root(root);
        let value = GestureValue::horizontal(0.0, 90.0, 0.0).bind(
            handle,
            Props::new().opacity(1.0),
            Props::new().opacity(0.5),
        );
        ui.set_gesture_value(handle, value);
        self.root = Some(root);
    }

    fn viewport_changed(&mut self, ui: &mut SceneProxy) {
        let (width, height) = ui.viewport();
        let frame = rect(0.0, 0.0, width, height);
        ui.set(self.root.unwrap(), Props::new().frame(frame));
    }

    fn pointer(&mut self, _ui: &mut SceneProxy, event: &PointerEvent) {
        let layer = event.layer.map(LayerId::get);
        let line = format!("pointer {},{} on {layer:?}", event.x, event.y);
        self.log.lock().unwrap().push(line);
    }

    fn gesture(&mut self, _ui: &mut SceneProxy, event: &GestureEvent) {
        let line = format!("gesture {} on {}", event.value, event.layer.get());
        self.log.lock().unwrap().push(line);
    }
}

/// A link to a session in this process, and to messages a test wrote
/// itself.
struct Loopback {
    session: Session,
    written: Written,
    failure: Log,
}

/// Messages a test wrote, as the app's bytes.
type Written = Arc<Mutex<VecDeque<Vec<u8>>>>;

fn message(operations: Vec<Operation>) -> Vec<u8> {
    let body = app_to_display::Body::Transaction(Transaction { operations });
    AppToDisplay { body: Some(body) }.encode_to_vec()
}

impl Link for Loopback {
    fn send(&mut self, message: Vec<u8>) {
        self.session.handle_message(&message).expect("valid");
        self.session.start();
    }

    fn receive(&mut self) -> Option<Vec<u8>> {
        let written = self.written.lock().unwrap().pop_front();
        written.or_else(|| self.session.take_message())
    }

    fn failed(&mut self, error: &RemoteError) {
        self.failure.lock().unwrap().push(error.to_string());
    }
}

const SLOT: Rect = Rect {
    x: 0.0,
    y: 40.0,
    width: 800.0,
    height: 560.0,
};

/// A host with a root and a slot below a bar, a display showing it, and a
/// remote panel in the slot, which first sends `written`.
struct Host {
    ui: SceneProxy,
    scene: Scene,
    slot: LayerId,
    app: Embedded,
    written: Written,
    log: Log,
    failure: Log,
}

impl Host {
    fn new(written: Vec<Vec<Operation>>) -> Host {
        let mut ui = SceneProxy::new();
        let root = ui.create_layer(Props::new().frame(rect(0.0, 0.0, 800.0, 600.0)));
        let slot = ui.create_layer(Props::new().frame(SLOT));
        ui.set_children(root, &[slot]);
        ui.set_root(root);

        let (log, failure) = (Log::default(), Log::default());
        let panel: Box<dyn SceneGraphApp> = Box::new(Panel {
            root: None,
            log: log.clone(),
        });
        let written: Written = Arc::new(Mutex::new(written.into_iter().map(message).collect()));
        let link = Loopback {
            session: Session::new(panel),
            written: written.clone(),
            failure: failure.clone(),
        };
        let remote: Box<dyn SceneGraphApp> = Box::new(RemoteApp::new(link));
        let app = Embedded::start(remote, &mut ui, slot, SLOT);
        let mut host = Host {
            ui,
            scene: Scene::new(),
            slot,
            app,
            written,
            log,
            failure,
        };
        host.sync();
        host
    }

    /// Shows the host's changes, which the display must accept.
    fn sync(&mut self) {
        if let Some(transaction) = self.ui.take_transaction() {
            self.scene
                .apply(&transaction, 0.0)
                .expect("display rejected");
        }
    }

    fn hit(&self, x: f32, y: f32) -> Option<LayerId> {
        self.scene.hit_test(x, y, 0.0).and_then(LayerId::from_wire)
    }

    fn log(&self) -> Vec<String> {
        std::mem::take(&mut self.log.lock().unwrap())
    }
}

fn operation(kind: Kind) -> Operation {
    Operation { kind: Some(kind) }
}

fn set_children(id: u32, children: &[u32]) -> Operation {
    operation(Kind::SetLayer(v1::SetLayer {
        id,
        properties: None,
        children: Some(v1::LayerList {
            ids: children.to_vec(),
        }),
    }))
}

#[test]
fn a_remote_app_is_shown_in_its_slot() {
    let mut host = Host::new(Vec::new());
    // The app was told the slot's size, and its two layers are the host's
    // third and fourth.
    assert_eq!(host.log(), ["800x560"]);
    assert_eq!(host.ui.layer_count(), 4);
    assert_eq!(host.hit(400.0, 20.0).map(LayerId::get), Some(1));
    let root = host.hit(400.0, 300.0).unwrap();
    let handle = host.hit(5.0, 45.0).unwrap();
    assert_eq!((root.get(), handle.get()), (3, 4));
    assert!(host.ui.is_within(handle, host.slot));

    // Events reach the app in its own coordinates, with its own IDs.
    let mut event = PointerEvent {
        phase: PointerPhase::Down,
        pointer_id: 1,
        x: 100.0,
        y: 140.0,
        layer: Some(root),
    };
    host.app.pointer(&mut host.ui, &event);
    event.layer = Some(host.slot);
    host.app.pointer(&mut host.ui, &event);
    let gesture = GestureEvent {
        phase: GesturePhase::Changed,
        layer: handle,
        value: 0.5,
        span: 90.0,
    };
    assert!(host.app.gesture(&mut host.ui, &gesture));
    assert_eq!(
        host.log(),
        [
            "pointer 100,100 on Some(1)",
            "pointer 100,100 on None",
            "gesture 0.5 on 2"
        ]
    );

    // A slot half as wide: the app made its root fit.
    let narrow = rect(0.0, 40.0, 400.0, 560.0);
    host.app.set_frame(&mut host.ui, narrow);
    host.sync();
    assert_eq!(host.hit(600.0, 300.0), Some(host.slot));

    assert!(host.failure.lock().unwrap().is_empty());
    let Host {
        app,
        mut ui,
        mut scene,
        ..
    } = host;
    app.stop(&mut ui);
    scene.apply(&ui.take_transaction().unwrap(), 0.0).unwrap();
    assert_eq!(ui.layer_count(), 2);
    assert_eq!(scene.layer_count(), 2);
}

#[test]
fn a_remote_app_cannot_name_its_hosts_layers() {
    // The slot is the host's layer 2, which the app has not created.
    let remove = operation(Kind::RemoveLayer(v1::RemoveLayer { id: 2 }));
    let mut host = Host::new(vec![vec![remove]]);
    assert_eq!(*host.failure.lock().unwrap(), ["layer 2 does not exist"]);
    // Nothing more is shown, not even what the app sent next.
    assert_eq!(host.ui.layer_count(), 2);
    assert_eq!(host.app.tick_interval(), None);
    host.app.tick(&mut host.ui);
    assert_eq!(host.ui.layer_count(), 2);
}

#[test]
fn children_the_display_would_reject_are_refused() {
    let create = |id| {
        operation(Kind::SetLayer(v1::SetLayer {
            id,
            properties: None,
            children: None,
        }))
    };
    let cycle = vec![
        create(7),
        create(8),
        set_children(7, &[8]),
        set_children(8, &[7]),
    ];
    let host = Host::new(vec![cycle]);
    assert_eq!(
        *host.failure.lock().unwrap(),
        ["invalid children: a layer would be its own ancestor"]
    );

    let twice = vec![create(7), create(8), set_children(7, &[8, 8])];
    let host = Host::new(vec![twice]);
    assert_eq!(
        *host.failure.lock().unwrap(),
        ["invalid children: a layer is listed twice"]
    );

    let host = Host::new(vec![vec![create(0)]]);
    assert_eq!(*host.failure.lock().unwrap(), ["layer 0 does not exist"]);
}

#[test]
fn an_app_that_clears_its_root_leaves_the_slot_empty() {
    let mut host = Host::new(Vec::new());
    let clear = operation(Kind::SetRoot(v1::SetRoot { id: 0 }));
    host.written.lock().unwrap().push_back(message(vec![clear]));
    host.app.tick(&mut host.ui);
    host.sync();
    assert_eq!(host.hit(400.0, 300.0), Some(host.slot));
    // The app's layers are still there, for it to show again.
    assert_eq!(host.ui.layer_count(), 4);
    assert!(host.failure.lock().unwrap().is_empty());
}
