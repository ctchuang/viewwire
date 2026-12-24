//! Running an app inside a layer of another app.

use std::time::Duration;

use crate::{
    GestureEvent, IntoSceneGraphApp, LayerId, PointerEvent, Rect, SceneGraphApp, SceneProxy,
};

/// An app running inside a layer of its host, the slot.
///
/// The embedded app is written as if it had the whole display: its root
/// becomes the slot's only child, and its viewport is the slot's size. The
/// host passes on the events it wants the app to have, and [`Embedded::stop`]
/// removes everything the app created.
///
/// The host must call [`Embedded::stop`] before it removes the slot or one
/// of its ancestors: once the slot is gone, every other call panics.
///
/// The embedded app is trusted like its host: nothing stops it from
/// changing the host's layers if it learns their IDs.
pub struct Embedded {
    app: Box<dyn SceneGraphApp>,
    slot: LayerId,
    /// The slot's frame in the display's drawing area. Pointer positions are
    /// translated by its origin only, so they are right while the slot's
    /// transform is the identity. A host may animate the transform, for
    /// example to grow the app out of an icon, as long as it ends at the
    /// identity: until then positions are those the app will have.
    frame: Rect,
    /// Every layer the app created.
    layers: Vec<LayerId>,
}

impl Embedded {
    /// Starts `app` in `slot`, whose frame in the display's drawing area is
    /// `frame`. The slot should have no children of its own.
    pub fn start(
        app: impl IntoSceneGraphApp,
        ui: &mut SceneProxy,
        slot: LayerId,
        frame: Rect,
    ) -> Embedded {
        let mut app = app.into_scene_graph_app();
        let ((), layers) = ui.embedded(slot, (frame.width, frame.height), |ui| app.start(ui));
        Embedded {
            app,
            slot,
            frame,
            layers,
        }
    }

    /// Tells the app that the slot moved or changed size.
    pub fn set_frame(&mut self, ui: &mut SceneProxy, frame: Rect) {
        let resized = (frame.width, frame.height) != (self.frame.width, self.frame.height);
        self.frame = frame;
        if resized {
            self.run(ui, |app, ui| app.viewport_changed(ui));
        }
    }

    /// Passes a pointer event to the app, in its own coordinates.
    pub fn pointer(&mut self, ui: &mut SceneProxy, event: &PointerEvent) {
        let event = PointerEvent {
            x: event.x - self.frame.x,
            y: event.y - self.frame.y,
            ..*event
        };
        self.run(ui, |app, ui| app.pointer(ui, &event));
    }

    /// Passes a gesture event to the app, if its handle is one of the app's
    /// layers. Returns whether it was.
    pub fn gesture(&mut self, ui: &mut SceneProxy, event: &GestureEvent) -> bool {
        if !self.layers.contains(&event.layer) {
            return false;
        }
        self.run(ui, |app, ui| app.gesture(ui, event));
        true
    }

    /// Whether the app has ended by itself; see
    /// [`SceneGraphApp::finished`].
    pub fn finished(&self) -> bool {
        self.app.finished()
    }

    pub fn tick_interval(&self) -> Option<Duration> {
        self.app.tick_interval()
    }

    pub fn tick(&mut self, ui: &mut SceneProxy) {
        self.run(ui, |app, ui| app.tick(ui));
    }

    /// Removes every layer the app created.
    pub fn stop(self, ui: &mut SceneProxy) {
        // Removing a layer removes its descendants, so some may be gone
        // already.
        for id in self.layers {
            if ui.exists(id) {
                ui.remove(id);
            }
        }
    }

    fn run(
        &mut self,
        ui: &mut SceneProxy,
        f: impl FnOnce(&mut dyn SceneGraphApp, &mut SceneProxy),
    ) {
        let viewport = (self.frame.width, self.frame.height);
        let app = &mut *self.app;
        let ((), created) = ui.embedded(self.slot, viewport, |ui| f(app, ui));
        self.layers.extend(created);
        // Forget layers the app removed, so the list does not grow forever.
        self.layers.retain(|&id| ui.exists(id));
    }
}

#[cfg(test)]
mod tests {
    use viewwire_display::Scene;

    use super::*;
    use crate::{PointerPhase, Props, hex, rect};

    /// Fills its viewport and records the pointer positions it sees.
    #[derive(Default)]
    struct Panel {
        root: Option<LayerId>,
        seen: std::sync::Arc<std::sync::Mutex<Vec<(f32, f32)>>>,
    }

    impl SceneGraphApp for Panel {
        fn start(&mut self, ui: &mut SceneProxy) {
            let (width, height) = ui.viewport();
            let root = ui.create_layer(
                Props::new()
                    .frame(rect(0.0, 0.0, width, height))
                    .background_color(hex(0x336699)),
            );
            let child = ui.create_layer(Props::new().frame(rect(0.0, 0.0, 10.0, 10.0)));
            ui.set_children(root, &[child]);
            ui.set_root(root);
            self.root = Some(root);
        }

        fn viewport_changed(&mut self, ui: &mut SceneProxy) {
            let (width, height) = ui.viewport();
            ui.set(
                self.root.unwrap(),
                Props::new().frame(rect(0.0, 0.0, width, height)),
            );
        }

        fn pointer(&mut self, ui: &mut SceneProxy, event: &PointerEvent) {
            self.seen.lock().unwrap().push((event.x, event.y));
            // A layer created later is cleaned up too.
            ui.create_layer(Props::new());
        }

        /// Records a gesture's value as a position at x = -1.
        fn gesture(&mut self, _ui: &mut SceneProxy, event: &GestureEvent) {
            self.seen.lock().unwrap().push((-1.0, event.value));
        }
    }

    struct Host {
        ui: SceneProxy,
        scene: Scene,
        slot: LayerId,
    }

    impl Host {
        fn new() -> Host {
            let mut ui = SceneProxy::new();
            let root = ui.create_layer(Props::new().frame(rect(0.0, 0.0, 800.0, 600.0)));
            let slot = ui.create_layer(Props::new().frame(rect(0.0, 40.0, 800.0, 560.0)));
            ui.set_children(root, &[slot]);
            ui.set_root(root);
            let mut host = Host {
                ui,
                scene: Scene::new(),
                slot,
            };
            host.sync();
            host
        }

        fn sync(&mut self) {
            if let Some(transaction) = self.ui.take_transaction() {
                self.scene
                    .apply(&transaction, 0.0)
                    .expect("display rejected");
            }
        }
    }

    #[test]
    fn embedded_app_runs_in_its_slot() {
        let mut host = Host::new();
        let panel = Panel::default();
        let seen = panel.seen.clone();
        let mut embedded = Embedded::start(
            Box::new(panel) as Box<dyn SceneGraphApp>,
            &mut host.ui,
            host.slot,
            rect(0.0, 40.0, 800.0, 560.0),
        );
        host.sync();
        // The app's root fills the slot, below the host's bar.
        let hit = host
            .scene
            .hit_test(400.0, 300.0, 0.0)
            .and_then(LayerId::from_wire);
        assert_ne!(hit, Some(host.slot));
        assert!(host.ui.is_within(hit.unwrap(), host.slot));
        assert_eq!(host.scene.hit_test(400.0, 20.0, 0.0), Some(1));

        let event = PointerEvent {
            phase: PointerPhase::Down,
            pointer_id: 1,
            x: 100.0,
            y: 140.0,
            layer: hit,
        };
        embedded.pointer(&mut host.ui, &event);
        assert_eq!(*seen.lock().unwrap(), vec![(100.0, 100.0)]);
        embedded.set_frame(&mut host.ui, rect(0.0, 40.0, 400.0, 560.0));
        host.sync();
        assert_eq!(
            host.scene.hit_test(600.0, 300.0, 0.0),
            Some(host.slot.get())
        );

        embedded.stop(&mut host.ui);
        host.sync();
        assert_eq!(host.ui.layer_count(), 2);
        assert_eq!(host.scene.layer_count(), 2);
    }

    #[test]
    fn gestures_reach_the_app_whose_layer_is_the_handle() {
        let mut host = Host::new();
        let panel = Panel::default();
        let seen = panel.seen.clone();
        let mut embedded = Embedded::start(
            Box::new(panel) as Box<dyn SceneGraphApp>,
            &mut host.ui,
            host.slot,
            rect(0.0, 40.0, 800.0, 560.0),
        );
        let mut event = GestureEvent {
            phase: crate::GesturePhase::Began,
            layer: host.slot,
            value: 0.5,
            span: 100.0,
        };
        assert!(!embedded.gesture(&mut host.ui, &event), "the host's layer");
        event.layer = embedded.layers[0];
        assert!(embedded.gesture(&mut host.ui, &event));
        assert_eq!(*seen.lock().unwrap(), [(-1.0, 0.5)]);
    }

    #[test]
    #[should_panic(expected = "does not exist")]
    fn a_call_after_the_slot_is_removed_panics() {
        let mut host = Host::new();
        let mut embedded = Embedded::start(
            Box::new(Panel::default()) as Box<dyn SceneGraphApp>,
            &mut host.ui,
            host.slot,
            rect(0.0, 40.0, 800.0, 560.0),
        );
        // The host forgot to stop the app first.
        host.ui.remove(host.slot);
        embedded.tick(&mut host.ui);
    }

    #[test]
    fn nested_layers_belong_to_the_outer_app() {
        let mut ui = SceneProxy::new();
        let outer = ui.create_layer(Props::new());
        let ((), created) = ui.embedded(outer, (10.0, 10.0), |ui| {
            let inner = ui.create_layer(Props::new());
            let ((), nested) = ui.embedded(inner, (5.0, 5.0), |ui| {
                assert_eq!(ui.viewport(), (5.0, 5.0));
                ui.create_layer(Props::new());
            });
            assert_eq!(nested.len(), 1);
            assert_eq!(ui.viewport(), (10.0, 10.0));
        });
        assert_eq!(created.len(), 2);
        assert_eq!(ui.viewport(), SceneProxy::DEFAULT_VIEWPORT);
    }
}
