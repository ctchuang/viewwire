use super::{Constraints, LayoutCx, Size, Widget, WidgetMut};
use crate::{LayerId, Props};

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
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Layers {
    layers: Vec<LayerId>,
}

impl Layers {
    pub fn new() -> Layers {
        Layers::default()
    }

    /// The layers under the widget, in drawing order.
    pub fn layers(&self) -> &[LayerId] {
        &self.layers
    }
}

impl<M: 'static> Widget<M> for Layers {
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

#[cfg(test)]
mod tests {
    use viewwire_display::Scene;

    use super::*;
    use crate::widgets::{Align, Stack, Widgets};
    use crate::{PointerEvent, PointerPhase, SceneProxy, hex, rect};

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
}
