//! Apps made of widgets.

use std::time::Duration;

use super::{Sizing, Style, Widget, WidgetId, WidgetMut, WidgetRef, Widgets};
use crate::{GestureEvent, PointerEvent, Rect, SceneGraphApp, SceneProxy, Transition};

/// An app that builds its widgets and changes them itself, run as a
/// [`SceneGraphApp`] by [`ImperativeAdapter`].
///
/// The app builds its widgets in `start` and changes them in `update`, in
/// answer to the messages its widgets send. Pointer events, viewport
/// changes, and layout are handled for it. Most apps describe their
/// widgets as views instead, which keeps them in step with the app's state;
/// this is for what views cannot describe yet.
pub trait ImperativeApp: Send + 'static {
    /// What the app's widgets send it, such as which key was tapped.
    type Message: Send + 'static;

    /// Builds the widgets, and returns the one that fills the viewport.
    fn start(&mut self, cx: &mut Cx<'_, Self::Message>) -> WidgetId;

    /// Handles a message a widget sent.
    fn update(&mut self, cx: &mut Cx<'_, Self::Message>, message: Self::Message);

    /// Called when the viewport changes size, before the widgets are laid
    /// out again.
    fn viewport_changed(&mut self, _cx: &mut Cx<'_, Self::Message>) {}

    /// How often [`ImperativeApp::tick`] should be called, if at all.
    fn tick_interval(&self) -> Option<Duration> {
        None
    }

    /// Called every [`ImperativeApp::tick_interval`], and as often as any widget
    /// asks to be ticked.
    fn tick(&mut self, _cx: &mut Cx<'_, Self::Message>) {}
}

/// What an app made of widgets works with: its widgets, and for the rare
/// need, the layers beneath them.
pub struct Cx<'a, M> {
    widgets: &'a mut Widgets<M>,
    ui: &'a mut SceneProxy,
}

impl<'a, M: 'static> Cx<'a, M> {
    pub fn new(widgets: &'a mut Widgets<M>, ui: &'a mut SceneProxy) -> Cx<'a, M> {
        Cx { widgets, ui }
    }

    /// Adds a widget, with no parent.
    pub fn add<T: Widget<M>>(&mut self, widget: T) -> WidgetRef<T> {
        self.widgets.add(self.ui, widget)
    }

    /// The widget, to read or change it.
    pub fn get<T: Widget<M>>(&mut self, widget: WidgetRef<T>) -> WidgetMut<'_, T, M> {
        self.widgets.get(self.ui, widget)
    }

    /// See [`Widgets::set_children`].
    pub fn set_children(&mut self, parent: impl Into<WidgetId>, children: &[WidgetId]) {
        self.widgets.set_children(self.ui, parent, children);
    }

    /// Makes `id` the widget that fills the viewport, in place of the one
    /// [`ImperativeApp::start`] returned.
    pub fn set_root(&mut self, id: impl Into<WidgetId>) {
        self.widgets.set_root(self.ui, id);
    }

    /// Removes a widget and its descendants.
    pub fn remove(&mut self, id: impl Into<WidgetId>) {
        self.widgets.remove(self.ui, id);
    }

    pub fn set_sizing(&mut self, id: impl Into<WidgetId>, sizing: Sizing) {
        self.widgets.set_sizing(id, sizing);
    }

    pub fn set_style(&mut self, id: impl Into<WidgetId>, style: Style) {
        self.widgets.set_style(self.ui, id, style);
    }

    pub fn animate(&mut self, id: impl Into<WidgetId>, to: Style, transition: Transition) {
        self.widgets.animate(self.ui, id, to, transition);
    }

    pub fn animate_from(
        &mut self,
        id: impl Into<WidgetId>,
        from: Style,
        to: Style,
        transition: Transition,
    ) {
        self.widgets.animate_from(self.ui, id, from, to, transition);
    }

    /// See [`Widgets::set_item_effects`].
    pub fn set_item_effects(
        &mut self,
        id: impl Into<WidgetId>,
        enter: Option<Style>,
        exit: Option<Style>,
    ) {
        self.widgets.set_item_effects(self.ui, id, enter, exit);
    }

    /// The frame layout last gave the widget, relative to its parent.
    pub fn frame(&self, id: impl Into<WidgetId>) -> Rect {
        self.widgets.frame(id)
    }

    /// The size of the display's drawing area.
    pub fn viewport(&self) -> (f32, f32) {
        self.ui.viewport()
    }

    pub fn widgets(&mut self) -> &mut Widgets<M> {
        self.widgets
    }

    /// The layers beneath the widgets, for what no widget offers.
    pub fn ui(&mut self) -> &mut SceneProxy {
        self.ui
    }
}

/// Runs an [`ImperativeApp`] as a [`SceneGraphApp`]: it passes pointer
/// events to the widgets, hands their messages to the app, and lays the
/// widgets out after every change.
pub struct ImperativeAdapter<A: ImperativeApp> {
    app: A,
    widgets: Widgets<A::Message>,
}

impl<A: ImperativeApp> ImperativeAdapter<A> {
    pub fn new(app: A) -> ImperativeAdapter<A> {
        ImperativeAdapter {
            app,
            widgets: Widgets::new(),
        }
    }

    pub fn app(&self) -> &A {
        &self.app
    }

    /// The app, to change it outside an event, as tests do.
    pub fn app_mut(&mut self) -> &mut A {
        &mut self.app
    }

    pub fn widgets(&self) -> &Widgets<A::Message> {
        &self.widgets
    }

    /// Makes every layer of a removed widget that is still leaving due, so
    /// that the next tick removes it, as tests do instead of waiting.
    pub fn expire_exits(&mut self) {
        self.widgets.expire_exits();
    }
}

impl<A: ImperativeApp> SceneGraphApp for ImperativeAdapter<A> {
    fn start(&mut self, ui: &mut SceneProxy) {
        let root = self.app.start(&mut Cx::new(&mut self.widgets, ui));
        self.widgets.set_root(ui, root);
        self.widgets.layout(ui);
    }

    fn viewport_changed(&mut self, ui: &mut SceneProxy) {
        self.app
            .viewport_changed(&mut Cx::new(&mut self.widgets, ui));
        // No animation chases a window that is being resized.
        self.widgets.layout_at_once(ui);
    }

    fn pointer(&mut self, ui: &mut SceneProxy, event: &PointerEvent) {
        for message in self.widgets.pointer(ui, event) {
            self.app
                .update(&mut Cx::new(&mut self.widgets, ui), message);
        }
        self.widgets.layout(ui);
    }

    fn gesture(&mut self, ui: &mut SceneProxy, event: &GestureEvent) {
        for message in self.widgets.gesture(ui, event) {
            self.app
                .update(&mut Cx::new(&mut self.widgets, ui), message);
        }
        self.widgets.layout(ui);
    }

    fn tick_interval(&self) -> Option<Duration> {
        let widgets = self.widgets.tick_interval();
        self.app.tick_interval().into_iter().chain(widgets).min()
    }

    fn tick(&mut self, ui: &mut SceneProxy) {
        for message in self.widgets.tick(ui) {
            self.app
                .update(&mut Cx::new(&mut self.widgets, ui), message);
        }
        self.app.tick(&mut Cx::new(&mut self.widgets, ui));
        self.widgets.layout(ui);
    }
}

#[cfg(test)]
mod tests {
    use viewwire_display::Scene;

    use super::*;
    use crate::widgets::{Button, ButtonStyle, Label, Stack};
    use crate::{PointerPhase, Session, hex};

    /// Counts taps on a button, and shows the count.
    #[derive(Default)]
    struct Counter {
        count: u32,
        label: Option<WidgetRef<Label>>,
        ticks: u32,
    }

    impl ImperativeApp for Counter {
        type Message = ();

        fn start(&mut self, cx: &mut Cx<'_, ()>) -> WidgetId {
            let style = ButtonStyle {
                background: hex(0x333333),
                pressed_background: hex(0x666666),
                text: hex(0xffffff),
            };
            let root = cx.add(Stack::new());
            let button = cx.add(Button::new("+", style).on_tap(()));
            let label = cx.add(Label::new("0"));
            cx.set_children(root, &[button.id(), label.id()]);
            self.label = Some(label);
            root.id()
        }

        fn update(&mut self, cx: &mut Cx<'_, ()>, (): ()) {
            self.count += 1;
            let text = self.count.to_string();
            cx.get(self.label.unwrap()).set_text(&text);
        }

        fn tick_interval(&self) -> Option<Duration> {
            Some(Duration::from_secs(1))
        }

        fn tick(&mut self, _cx: &mut Cx<'_, ()>) {
            self.ticks += 1;
        }
    }

    #[test]
    fn an_app_of_widgets_runs_as_an_app() {
        let mut ui = SceneProxy::new();
        let mut app = ImperativeAdapter::new(Counter::default());
        app.start(&mut ui);
        let mut scene = Scene::new();
        scene
            .apply(&ui.take_transaction().unwrap(), 0.0)
            .expect("valid");
        // The label lies over the button at the center, so tap the button
        // at its left edge.
        let button = app.widgets().children(app.widgets().root().unwrap())[0];
        let frame = app.widgets().frame_in_viewport(button);
        let (x, y) = (frame.x + 2.0, frame.y + frame.height / 2.0);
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
        assert_eq!(app.app().count, 1);
        let label = app.app().label.unwrap();
        assert_eq!(app.widgets().widget(label).text(), "1");
        scene
            .apply(&ui.take_transaction().unwrap(), 0.0)
            .expect("valid");

        ui.set_viewport(400.0, 300.0);
        app.viewport_changed(&mut ui);
        assert_eq!(
            app.widgets().frame(app.widgets().root().unwrap()).width,
            400.0
        );
        assert_eq!(app.tick_interval(), Some(Duration::from_secs(1)));
        app.tick(&mut ui);
        assert_eq!(app.app().ticks, 1);
        app.app_mut().ticks = 0;
        assert_eq!(app.app().ticks, 0);
    }

    #[test]
    fn an_app_of_widgets_runs_in_a_session() {
        let mut session = Session::new(ImperativeAdapter::new(Counter::default()));
        session.start();
        assert!(session.take_message().is_some());
    }
}
