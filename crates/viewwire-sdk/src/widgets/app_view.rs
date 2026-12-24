use std::time::Duration;

use super::{Constraints, EventCx, LayoutCx, Response, Size, Widget, WidgetMut, WidgetPointer};
use crate::{
    Embedded, GestureEvent, IntoSceneGraphApp, PointerEvent, PointerPhase, SceneProxy, rect,
};

/// Runs another app inside it, as if that app had a viewer the widget's
/// size: the widget form of [`Embedded`].
///
/// The app gets the pointer events on the widget, its ticks, and a new
/// viewport when the widget's size changes, and is stopped when the widget
/// is removed or another app starts in it. Like an image, the widget fills
/// the space it is given unless its sizing says otherwise. It has no widget
/// children, since the app's layers take their place.
///
/// Positions reach the app through frames only, as for any widget, so they
/// are right while the widget has no transform; a host may animate one, for
/// example to grow the app out of an icon, as long as it ends at the
/// identity.
#[derive(Default)]
pub struct AppView {
    app: Option<Embedded>,
    size: Size,
    /// The pointers over the app that are not down, which it is told about
    /// when they leave.
    hovering: Vec<u32>,
}

impl AppView {
    /// A view running nothing yet.
    pub fn new() -> AppView {
        AppView::default()
    }

    pub fn is_running(&self) -> bool {
        self.app.is_some()
    }

    fn pass(&mut self, ui: &mut SceneProxy, event: &WidgetPointer, phase: PointerPhase) {
        if let Some(app) = &mut self.app {
            let event = PointerEvent {
                phase,
                pointer_id: event.pointer_id,
                x: event.x,
                y: event.y,
                layer: event.layer,
            };
            app.pointer(ui, &event);
        }
    }
}

impl<M: 'static> Widget<M> for AppView {
    fn measure(&mut self, cx: &mut LayoutCx<'_, M>, constraints: Constraints) -> Size {
        assert!(
            cx.children().is_empty(),
            "an AppView has an app instead of widget children"
        );
        let bounded = |max: f32| if max.is_finite() { max } else { 0.0 };
        Size::new(
            bounded(constraints.max.width),
            bounded(constraints.max.height),
        )
    }

    fn place(&mut self, cx: &mut LayoutCx<'_, M>, size: Size) {
        self.size = size;
        if let Some(app) = &mut self.app {
            app.set_frame(cx.ui(), rect(0.0, 0.0, size.width, size.height));
        }
    }

    fn pointer(&mut self, cx: &mut EventCx<'_, M>, event: &WidgetPointer) -> Response {
        if self.app.is_none() {
            return Response::Ignored;
        }
        self.pass(cx.ui(), event, event.phase);
        match event.phase {
            PointerPhase::Down => Response::Capture,
            PointerPhase::Move if !self.hovering.contains(&event.pointer_id) => {
                // Not down, since a captured pointer's movements reach only
                // the widget that captured it, and down pointers are not
                // offered here.
                self.hovering.push(event.pointer_id);
                Response::Handled
            }
            _ => Response::Handled,
        }
    }

    fn gesture(&mut self, cx: &mut EventCx<'_, M>, event: &GestureEvent) {
        if let Some(app) = &mut self.app {
            app.gesture(cx.ui(), event);
        }
    }

    fn hover(&mut self, cx: &mut EventCx<'_, M>, inside: bool) {
        if inside {
            return;
        }
        // The pointer that left is not known, so every one that hovered is
        // told; one that is still over the app is told it entered again
        // with its next movement.
        for pointer_id in std::mem::take(&mut self.hovering) {
            let leave = WidgetPointer {
                phase: PointerPhase::Leave,
                pointer_id,
                x: 0.0,
                y: 0.0,
                inside: false,
                layer: None,
            };
            self.pass(cx.ui(), &leave, PointerPhase::Leave);
        }
    }

    fn tick_interval(&self) -> Option<Duration> {
        self.app.as_ref()?.tick_interval()
    }

    fn tick(&mut self, cx: &mut EventCx<'_, M>) {
        if let Some(app) = &mut self.app {
            app.tick(cx.ui());
        }
    }

    fn unmount(&mut self, ui: &mut SceneProxy) {
        if let Some(app) = self.app.take() {
            app.stop(ui);
        }
    }
}

impl<M: 'static> WidgetMut<'_, AppView, M> {
    /// Starts `app` in the view, at the size layout last gave it, stopping
    /// any app already running there.
    pub fn start(&mut self, app: impl IntoSceneGraphApp) {
        self.stop();
        let layer = self.layer();
        let size = self.widget().size;
        let frame = rect(0.0, 0.0, size.width, size.height);
        let embedded = Embedded::start(app, self.ui(), layer, frame);
        self.widget().app = Some(embedded);
    }

    /// Stops the running app, if any, and removes its layers.
    pub fn stop(&mut self) {
        self.widget().hovering.clear();
        if let Some(app) = self.widget().app.take() {
            app.stop(self.ui());
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use viewwire_viewer::Scene;

    use super::*;
    use crate::SceneGraphApp;
    use crate::widgets::{Align, Insets, Sizing, Stack, Widgets};
    use crate::{LayerId, Props, hex};

    /// Fills its viewport, and records the viewport and the events it sees.
    #[derive(Default)]
    struct Recorder {
        root: Option<LayerId>,
        log: Arc<Mutex<Vec<String>>>,
    }

    impl Recorder {
        fn fill(&self, ui: &mut SceneProxy) {
            let (width, height) = ui.viewport();
            ui.set(
                self.root.unwrap(),
                Props::new().frame(rect(0.0, 0.0, width, height)),
            );
            self.log
                .lock()
                .unwrap()
                .push(format!("viewport {width} {height}"));
        }
    }

    impl SceneGraphApp for Recorder {
        fn start(&mut self, ui: &mut SceneProxy) {
            let root = ui.create_layer(Props::new().background_color(hex(0x336699)));
            ui.set_root(root);
            self.root = Some(root);
            self.fill(ui);
        }

        fn viewport_changed(&mut self, ui: &mut SceneProxy) {
            self.fill(ui);
        }

        fn pointer(&mut self, _ui: &mut SceneProxy, event: &PointerEvent) {
            let PointerEvent { phase, x, y, .. } = *event;
            self.log.lock().unwrap().push(format!("{phase:?} {x} {y}"));
        }

        fn tick_interval(&self) -> Option<Duration> {
            Some(Duration::from_millis(16))
        }

        fn tick(&mut self, _ui: &mut SceneProxy) {
            self.log.lock().unwrap().push("tick".to_owned());
        }
    }

    #[test]
    fn an_app_runs_inside_the_view() {
        let mut ui = SceneProxy::new();
        let mut widgets: Widgets<()> = Widgets::new();
        // The view lies below a 40 pixel bar.
        let root = widgets.add(
            &mut ui,
            Stack::new()
                .align(Align::Start, Align::Start)
                .padding(Insets {
                    top: 40.0,
                    ..Insets::ZERO
                }),
        );
        let view = widgets.add(&mut ui, AppView::new());
        widgets.set_children(&mut ui, root, &[view.id()]);
        widgets.set_root(&mut ui, root);
        widgets.layout(&mut ui);
        let layers = ui.layer_count();
        assert!(!widgets.widget(view).is_running());
        assert_eq!(widgets.tick_interval(), None);

        let recorder = Recorder::default();
        let log = recorder.log.clone();
        widgets
            .get(&mut ui, view)
            .start(Box::new(recorder) as Box<dyn SceneGraphApp>);
        assert!(widgets.widget(view).is_running());
        let mut scene = Scene::new();
        scene
            .apply(&ui.take_transaction().unwrap(), 0.0)
            .expect("valid");

        // A tap reaches the app in its own coordinates, and its release
        // too, wherever it happens.
        let event = |phase, x, y: f32| PointerEvent {
            phase,
            pointer_id: 1,
            x,
            y,
            layer: scene.hit_test(x, y, 0.0).and_then(LayerId::from_wire),
        };
        widgets.pointer(&mut ui, &event(PointerPhase::Down, 100.0, 140.0));
        widgets.pointer(&mut ui, &event(PointerPhase::Up, 100.0, 20.0));
        // A hovering pointer that leaves is reported as leaving.
        widgets.pointer(&mut ui, &event(PointerPhase::Move, 10.0, 50.0));
        widgets.pointer(&mut ui, &event(PointerPhase::Move, 10.0, 20.0));
        assert_eq!(widgets.tick_interval(), Some(Duration::from_millis(16)));
        widgets.tick(&mut ui);
        widgets.set_sizing(view, Sizing::fixed(400.0, 300.0));
        widgets.layout(&mut ui);
        assert_eq!(
            *log.lock().unwrap(),
            [
                "viewport 800 560",
                "Down 100 100",
                "Up 100 -20",
                "Move 10 10",
                "Leave 0 0",
                "tick",
                "viewport 400 300",
            ]
        );

        // Removing the view stops the app, which leaves nothing behind.
        widgets.remove(&mut ui, view);
        assert_eq!(ui.layer_count(), layers - 1);
        scene
            .apply(&ui.take_transaction().unwrap(), 0.0)
            .expect("valid");
        assert_eq!(scene.layer_count(), ui.layer_count());
    }

    #[test]
    fn starting_an_app_stops_the_one_running() {
        let mut ui = SceneProxy::new();
        let mut widgets: Widgets<()> = Widgets::new();
        let view = widgets.add(&mut ui, AppView::new());
        widgets.set_root(&mut ui, view);
        widgets.layout(&mut ui);
        widgets
            .get(&mut ui, view)
            .start(Box::new(Recorder::default()) as Box<dyn SceneGraphApp>);
        let one = ui.layer_count();
        widgets
            .get(&mut ui, view)
            .start(Box::new(Recorder::default()) as Box<dyn SceneGraphApp>);
        assert_eq!(ui.layer_count(), one);
        widgets.get(&mut ui, view).stop();
        assert_eq!(ui.layer_count(), 1);
        assert!(!widgets.widget(view).is_running());
    }
}
