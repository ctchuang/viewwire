use std::sync::Arc;
use std::time::Duration;

use super::{
    Constraints, EventCx, LayoutCx, OneWidget, Response, Size, Widget, WidgetMut, WidgetPointer,
    WidgetView,
};
use crate::{
    Embedded, GestureEvent, IntoSceneGraphApp, LayerId, PointerEvent, PointerPhase, SceneGraphApp,
    SceneProxy, rect,
};

/// Makes the app that an [`AppView`] runs when it is mounted.
type Start = Arc<dyn Fn() -> Box<dyn SceneGraphApp> + Send + Sync>;

/// Runs another app inside it, as if that app had a display the widget's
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
///
/// As a view, `AppView::running(start)` runs the app that `start` makes
/// from when its widget is built until it is removed; to run another app,
/// give the view a new key.
///
/// An app can end by itself, as one in another process does when its
/// process exits. The view then sends the message given to
/// [`AppView::on_exit`], once, and keeps what the app last drew until the
/// view is removed.
pub struct AppView<M> {
    app: Option<Embedded>,
    /// What to run when the widget is mounted.
    start: Option<Start>,
    size: Size,
    /// The pointers over the app that are not down, which it is told about
    /// when they leave.
    hovering: Vec<u32>,
    /// What to send when the app ends by itself.
    on_exit: Option<M>,
    /// Whether the running app has been seen to have ended.
    exited: bool,
}

impl<M> Default for AppView<M> {
    fn default() -> AppView<M> {
        AppView {
            app: None,
            start: None,
            size: Size::default(),
            hovering: Vec::new(),
            on_exit: None,
            exited: false,
        }
    }
}

impl<M> AppView<M> {
    /// A view running nothing yet.
    pub fn new() -> AppView<M> {
        AppView::default()
    }

    /// Sends `message` when the app ends by itself.
    pub fn on_exit(mut self, message: M) -> AppView<M> {
        self.on_exit = Some(message);
        self
    }

    /// A view that runs the app `start` makes as soon as it is mounted.
    pub fn running<A: IntoSceneGraphApp>(
        start: impl Fn() -> A + Send + Sync + 'static,
    ) -> AppView<M> {
        AppView {
            start: Some(Arc::new(move || start().into_scene_graph_app())),
            ..AppView::default()
        }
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

impl<M: Clone + 'static> AppView<M> {
    /// Tells the host, once, if the app has ended.
    fn notice_exit(&mut self, cx: &mut EventCx<'_, M>) {
        let ended = self.app.as_ref().is_some_and(Embedded::finished);
        if ended && !self.exited {
            self.exited = true;
            if let Some(message) = &self.on_exit {
                cx.send(message.clone());
            }
        }
    }
}

impl<M: Clone + Send + 'static> Widget<M> for AppView<M> {
    fn mount(&mut self, ui: &mut SceneProxy, layer: LayerId) {
        if let Some(start) = self.start.take() {
            // Layout gives the app its size.
            self.app = Some(Embedded::start(
                start(),
                ui,
                layer,
                rect(0.0, 0.0, 0.0, 0.0),
            ));
        }
    }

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
        self.notice_exit(cx);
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
        self.notice_exit(cx);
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
        self.notice_exit(cx);
    }

    fn unmount(&mut self, ui: &mut SceneProxy) {
        if let Some(app) = self.app.take() {
            app.stop(ui);
        }
    }
}

impl<M: Send + 'static> OneWidget for AppView<M> {}

impl<M: Clone + Send + 'static> WidgetView<M> for AppView<M> {
    type Widget = AppView<M>;

    fn make_widget(&self) -> AppView<M> {
        AppView {
            start: self.start.clone(),
            on_exit: self.on_exit.clone(),
            ..AppView::default()
        }
    }

    /// The app keeps running: another one needs another widget.
    fn reconcile_widget(&self, _previous: &Self, widget: &mut WidgetMut<'_, AppView<M>, M>) {
        widget.widget().on_exit = self.on_exit.clone();
    }
}

impl<M: Clone + Send + 'static> WidgetMut<'_, AppView<M>, M> {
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
        self.widget().exited = false;
        if let Some(app) = self.widget().app.take() {
            app.stop(self.ui());
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use viewwire_display::Scene;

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

    /// Ends at its first tick.
    #[derive(Default)]
    struct Quitter {
        ended: bool,
    }

    impl SceneGraphApp for Quitter {
        fn start(&mut self, _ui: &mut SceneProxy) {}

        fn tick_interval(&self) -> Option<Duration> {
            (!self.ended).then_some(Duration::from_millis(16))
        }

        fn tick(&mut self, _ui: &mut SceneProxy) {
            self.ended = true;
        }

        fn finished(&self) -> bool {
            self.ended
        }
    }

    #[test]
    fn the_host_is_told_once_when_the_app_ends() {
        let mut ui = SceneProxy::new();
        let mut widgets: Widgets<&str> = Widgets::new();
        let view = widgets.add(&mut ui, AppView::new().on_exit("ended"));
        widgets.set_root(&mut ui, view);
        widgets.layout(&mut ui);
        let quitter: Box<dyn SceneGraphApp> = Box::new(Quitter::default());
        widgets.get(&mut ui, view).start(quitter);
        assert_eq!(widgets.tick(&mut ui), ["ended"]);
        // The app no longer ticks, and a press on it says nothing new.
        assert_eq!(widgets.tick_interval(), None);
        assert!(widgets.widget(view).is_running());

        // Another app in the same view is watched anew.
        let quitter: Box<dyn SceneGraphApp> = Box::new(Quitter::default());
        widgets.get(&mut ui, view).start(quitter);
        assert_eq!(widgets.tick(&mut ui), ["ended"]);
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

    /// Shows an app view, which runs an app, while `shown`.
    struct Host {
        shown: bool,
        log: Arc<Mutex<Vec<String>>>,
    }

    impl crate::App for Host {
        type Message = ();

        fn update(&mut self, (): (), _: &mut crate::widgets::Commands<()>) {}

        fn view(&self) -> impl crate::widgets::View<()> + use<> {
            use crate::widgets::ViewExt;
            let log = self.log.clone();
            Stack::new()
                .sizing(Sizing::FILL)
                .children(self.shown.then(|| {
                    AppView::running(move || {
                        Box::new(Recorder {
                            root: None,
                            log: log.clone(),
                        }) as Box<dyn SceneGraphApp>
                    })
                    .sizing(Sizing::FILL)
                }))
        }
    }

    #[test]
    fn a_view_runs_its_app_while_it_is_shown() {
        use crate::widgets::{ImperativeAdapter, ViewAdapter};
        let mut ui = SceneProxy::new();
        ui.set_viewport(200.0, 100.0);
        let log = Arc::new(Mutex::new(Vec::new()));
        let mut app = ImperativeAdapter::new(ViewAdapter::new(Host {
            shown: true,
            log: log.clone(),
        }));
        app.start(&mut ui);
        let mut scene = Scene::new();
        scene
            .apply(&ui.take_transaction().unwrap(), 0.0)
            .expect("valid");
        // Started at no size, then laid out.
        assert_eq!(*log.lock().unwrap(), ["viewport 0 0", "viewport 200 100"]);
        let layers = scene.layer_count();
        assert!(app.tick_interval().is_some());

        // Hiding the view stops the app and removes its layers.
        app.app_mut().app_mut().shown = false;
        app.tick(&mut ui);
        scene
            .apply(&ui.take_transaction().unwrap(), 0.0)
            .expect("valid");
        assert!(scene.layer_count() < layers);
        assert_eq!(app.tick_interval(), None);
    }
}
