use super::{Constraints, LayoutCx, OneWidget, Size, Style, Widget, WidgetMut, WidgetView};
use crate::{LayerId, Props, SceneProxy, Transition};

/// A widget whose layers the app makes itself: the escape hatch for what no
/// widget offers.
///
/// The app creates layers with
/// [`SceneProxy::create_layer`](crate::SceneProxy::create_layer) and puts
/// them under the widget with [`WidgetMut::set_layers`]. It sets their
/// frames itself, in the widget's coordinates; the widget's size is
/// its frame after layout, [`Widgets::frame`](super::Widgets::frame), or its
/// sizing if that is fixed. Like an image, the widget fills the space it is
/// given unless its sizing says otherwise.
///
/// It has no widget children, since its layers take their place.
///
/// As a view, it describes its layers with [`Layers::layer`], since a view
/// cannot create layers: the widget makes one layer for each, in order. A
/// later view changes the properties that differ, with the transition
/// given to `.animate` if there is one, and adds or removes layers at the
/// end. As in a style, a property that a later view no longer names keeps
/// its value.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layers {
    /// The properties of the layers the widget makes itself, which are
    /// the first of its layers.
    described: Vec<Props>,
    layers: Vec<LayerId>,
}

impl Layers {
    pub fn new() -> Layers {
        Layers::default()
    }

    /// Adds a layer with `props` on top of those described so far, which
    /// the widget creates when it joins a tree. Its frame is in the
    /// widget's coordinates.
    pub fn layer(mut self, props: Props) -> Layers {
        self.described.push(props);
        self
    }

    /// The layers under the widget, in drawing order.
    pub fn layers(&self) -> &[LayerId] {
        &self.layers
    }
}

impl<M: 'static> Widget<M> for Layers {
    fn mount(&mut self, ui: &mut SceneProxy, layer: LayerId) {
        if self.described.is_empty() {
            return;
        }
        self.layers = (self.described.iter())
            .map(|props| ui.create_layer(props.clone()))
            .collect();
        ui.set_children(layer, &self.layers);
    }

    fn measure(&mut self, cx: &mut LayoutCx<'_, M>, constraints: Constraints) -> Size {
        assert!(
            cx.children().is_empty(),
            "a Layers widget has layers instead of widget children"
        );
        let bounded = |max: f32| if max.is_finite() { max } else { 0.0 };
        Size::new(
            bounded(constraints.max.width),
            bounded(constraints.max.height),
        )
    }

    fn place(&mut self, _cx: &mut LayoutCx<'_, M>, _size: Size) {}
}

impl<M: 'static> WidgetMut<'_, Layers, M> {
    /// Replaces the layers under the widget, which are drawn in this order,
    /// the last on top. Layers no longer listed stay, without a parent, as
    /// with [`SceneProxy::set_children`](crate::SceneProxy::set_children).
    pub fn set_layers(&mut self, layers: &[LayerId]) {
        let root = self.layer();
        self.ui().set_children(root, layers);
        self.widget().layers = layers.to_vec();
    }

    /// Creates a layer and puts it on top of the widget's other layers.
    pub fn add_layer(&mut self, props: Props) -> LayerId {
        let layer = self.ui().create_layer(props);
        let mut layers = self.widget().layers.clone();
        layers.push(layer);
        self.set_layers(&layers);
        layer
    }
}

impl Layers {
    /// Makes the layers that `previous` described match this description.
    fn follow<M: 'static>(
        &self,
        previous: &Layers,
        widget: &mut WidgetMut<'_, Layers, M>,
        transition: Option<Transition>,
    ) {
        if self.described == previous.described {
            return;
        }
        let root = widget.layer();
        let (layers, ui) = widget.widget_and_ui();
        let kept = self.described.len().min(previous.described.len());
        for (index, props) in self.described.iter().enumerate().take(kept) {
            let layer = layers.layers[index];
            let (animated, set) = Style::of(props.clone())
                .changes_from(&Style::of(previous.described[index].clone()));
            let (animated, set): (Props, Props) = (animated.into(), set.into());
            let set = match transition {
                Some(transition) => {
                    if animated != Props::new() {
                        ui.animate(layer, animated, transition);
                    }
                    set
                }
                None => merge(set, animated),
            };
            if set != Props::new() {
                ui.set(layer, set);
            }
        }
        // Layers the app added by hand stay on top of those described.
        let mut rest = layers.layers.split_off(previous.described.len());
        for layer in layers.layers.drain(kept..) {
            ui.remove(layer);
        }
        for props in &self.described[kept..] {
            layers.layers.push(ui.create_layer(props.clone()));
        }
        layers.layers.append(&mut rest);
        layers.described.clone_from(&self.described);
        if self.described.len() != previous.described.len() {
            ui.set_children(root, &layers.layers);
        }
    }
}

/// The properties of `a`, and those of `b` that `a` does not name.
fn merge(a: Props, b: Props) -> Props {
    macro_rules! both {
        ($($field:ident),+) => {
            Props { $($field: a.$field.or(b.$field)),+ }
        };
    }
    both!(
        frame,
        opacity,
        background_color,
        text,
        text_color,
        transform,
        child_perspective,
        backface_visible,
        shadow,
        child_light,
        corner_radius,
        background_gradient,
        blend_mode,
        subtree_effect,
        background_image,
        pointer_transparent,
        clips_children
    )
}

impl OneWidget for Layers {}

impl<M: 'static> WidgetView<M> for Layers {
    type Widget = Layers;

    fn make_widget(&self) -> Layers {
        Layers {
            described: self.described.clone(),
            layers: Vec::new(),
        }
    }

    fn reconcile_widget(&self, previous: &Layers, widget: &mut WidgetMut<'_, Layers, M>) {
        self.follow(previous, widget, None);
    }

    fn reconcile_widget_animated(
        &self,
        previous: &Layers,
        widget: &mut WidgetMut<'_, Layers, M>,
        transition: Transition,
    ) {
        self.follow(previous, widget, Some(transition));
    }
}

#[cfg(test)]
mod tests {
    use viewwire_display::Scene;

    use super::*;
    use crate::widgets::{
        Align, App, Commands, ImperativeAdapter, Stack, View, ViewAdapter, ViewExt, Widgets,
    };
    use crate::{PointerEvent, PointerPhase, SceneGraphApp, SceneProxy, hex, rect};

    #[test]
    fn the_app_draws_with_its_own_layers() {
        let mut ui = SceneProxy::new();
        let mut widgets: Widgets<()> = Widgets::new();
        let root = widgets.add(&mut ui, Stack::new().align(Align::Start, Align::Start));
        let canvas = widgets.add(&mut ui, Layers::new());
        widgets.set_children(&mut ui, root, &[canvas.id()]);
        widgets.set_root(&mut ui, root);
        widgets.layout(&mut ui);
        assert_eq!(widgets.frame(canvas), rect(0.0, 0.0, 800.0, 600.0));

        let mut layers = widgets.get(&mut ui, canvas);
        let dot = layers.add_layer(
            Props::new()
                .frame(rect(10.0, 20.0, 4.0, 4.0))
                .background_color(hex(0xff0000)),
        );
        let bar = layers.add_layer(Props::new().frame(rect(0.0, 100.0, 50.0, 2.0)));
        assert_eq!(layers.widget().layers(), [dot, bar]);
        assert!(ui.is_within(dot, widgets.layer(canvas)));

        let mut scene = Scene::new();
        scene
            .apply(&ui.take_transaction().unwrap(), 0.0)
            .expect("valid");
        assert_eq!(scene.layer_count(), ui.layer_count());
        // A press on one of its layers reaches the widget, which ignores it.
        let messages = widgets.pointer(
            &mut ui,
            &PointerEvent {
                phase: PointerPhase::Down,
                pointer_id: 1,
                x: 11.0,
                y: 21.0,
                layer: scene.hit_test(11.0, 21.0, 0.0).and_then(LayerId::from_wire),
            },
        );
        assert!(messages.is_empty());

        // Layout leaves the layers alone.
        widgets.get(&mut ui, canvas).set_layers(&[bar]);
        widgets.layout(&mut ui);
        scene
            .apply(&ui.take_transaction().unwrap(), 0.0)
            .expect("valid");
        assert_eq!(widgets.widget(canvas).layers(), [bar]);
        assert!(!ui.is_within(dot, widgets.layer(canvas)));
    }

    #[test]
    #[should_panic(expected = "layers instead of widget children")]
    fn it_has_no_widget_children() {
        let mut ui = SceneProxy::new();
        let mut widgets: Widgets<()> = Widgets::new();
        let canvas = widgets.add(&mut ui, Layers::new());
        let child = widgets.add(&mut ui, Stack::new());
        widgets.set_children(&mut ui, canvas, &[child.id()]);
        widgets.set_root(&mut ui, canvas);
        widgets.layout(&mut ui);
    }

    /// Draws a bar as wide as its state says, and a dot if the bar is
    /// wider than 100.
    struct Chart(f32, bool);

    impl App for Chart {
        type Message = ();

        fn update(&mut self, (): (), _: &mut Commands<()>) {}

        fn view(&self) -> impl View<()> + use<> {
            let mut layers = Layers::new().layer(
                Props::new()
                    .frame(rect(0.0, 0.0, self.0, 10.0))
                    .background_color(hex(0x0000ff)),
            );
            if self.0 > 100.0 {
                layers = layers.layer(Props::new().frame(rect(0.0, 20.0, 4.0, 4.0)));
            }
            let layers = layers.element();
            Stack::new().children(if self.1 {
                layers.animate(Transition::new(1000, crate::easing::LINEAR))
            } else {
                layers
            })
        }
    }

    #[test]
    fn layers_follow_their_view() {
        let mut ui = SceneProxy::new();
        let mut app = ImperativeAdapter::new(ViewAdapter::new(Chart(50.0, false)));
        app.start(&mut ui);
        let mut scene = Scene::new();
        scene
            .apply(&ui.take_transaction().unwrap(), 0.0)
            .expect("valid");
        let canvas = app.widgets().children(app.widgets().root().unwrap())[0];
        let canvas = app.widgets().cast::<Layers>(canvas);
        let bar = app.widgets().widget(canvas).layers()[0];
        // The bar is hit as far as it reaches.
        let on_bar = |scene: &Scene, x: f32, now: f64| {
            scene.hit_test(x, 5.0, now).and_then(LayerId::from_wire) == Some(bar)
        };
        assert!(on_bar(&scene, 49.0, 0.0) && !on_bar(&scene, 51.0, 0.0));

        // The same view changes nothing.
        app.tick(&mut ui);
        assert!(ui.take_transaction().is_none());

        // A wider bar is the same layer, and a second layer joins it.
        *app.app_mut().app_mut() = Chart(200.0, false);
        app.tick(&mut ui);
        scene
            .apply(&ui.take_transaction().unwrap(), 0.0)
            .expect("valid");
        let layers = app.widgets().widget(canvas).layers().to_vec();
        assert_eq!(layers.len(), 2);
        assert_eq!(layers[0], bar);
        assert!(on_bar(&scene, 199.0, 0.0) && !on_bar(&scene, 201.0, 0.0));
        assert!(ui.is_within(layers[1], app.widgets().layer(canvas)));

        // With a transition, the bar shrinks gradually, and the layer no
        // longer described is removed.
        *app.app_mut().app_mut() = Chart(100.0, true);
        app.tick(&mut ui);
        scene
            .apply(&ui.take_transaction().unwrap(), 0.0)
            .expect("valid");
        assert_eq!(app.widgets().widget(canvas).layers(), [bar]);
        assert!(!ui.exists(layers[1]));
        assert_eq!(scene.layer_count(), ui.layer_count());
        assert!(on_bar(&scene, 149.0, 500.0) && !on_bar(&scene, 151.0, 500.0));
        assert!(on_bar(&scene, 99.0, 1000.0) && !on_bar(&scene, 101.0, 1000.0));
    }
}
