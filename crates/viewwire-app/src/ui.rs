use std::collections::HashMap;

use viewwire_protocol::v1::{
    self, LayerList, LayerProperties, Operation, RemoveLayer, SetLayer, SetRoot, operation::Kind,
};

use crate::{Color, CubicBezier, Light, Rect, Shadow, Text, Transform};

/// Identifies a layer. Assigned by [`Ui::create_layer`]; never 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LayerId(u32);

impl LayerId {
    /// The ID as it appears on the wire.
    pub fn get(self) -> u32 {
        self.0
    }

    /// Converts a wire ID, mapping 0 to `None`.
    pub fn from_wire(id: u32) -> Option<LayerId> {
        (id != 0).then_some(LayerId(id))
    }
}

/// Layer properties to set or animate. Only the fields that are `Some` are
/// sent.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Props {
    pub frame: Option<Rect>,
    pub opacity: Option<f32>,
    pub background_color: Option<Color>,
    /// Text drawn in the frame. Text with empty content removes it. Cannot
    /// be animated.
    pub text: Option<Text>,
    pub text_color: Option<Color>,
    pub transform: Option<Transform>,
    /// Distance of the eye for the children; 0 means no perspective.
    pub child_perspective: Option<f32>,
    /// Whether the layer's own content shows when its back faces the viewer.
    /// Cannot be animated.
    pub backface_visible: Option<bool>,
    pub shadow: Option<Shadow>,
    /// Light for the descendants; [`Light::NONE`] removes it. Animates only
    /// between two lights.
    pub child_light: Option<Light>,
}

impl Props {
    pub fn new() -> Self {
        Props::default()
    }

    pub fn frame(mut self, frame: Rect) -> Self {
        self.frame = Some(frame);
        self
    }

    pub fn opacity(mut self, opacity: f32) -> Self {
        self.opacity = Some(opacity);
        self
    }

    pub fn background_color(mut self, color: Color) -> Self {
        self.background_color = Some(color);
        self
    }

    pub fn text(mut self, text: Text) -> Self {
        self.text = Some(text);
        self
    }

    pub fn text_color(mut self, color: Color) -> Self {
        self.text_color = Some(color);
        self
    }

    pub fn transform(mut self, transform: Transform) -> Self {
        self.transform = Some(transform);
        self
    }

    pub fn child_perspective(mut self, distance: f32) -> Self {
        self.child_perspective = Some(distance);
        self
    }

    pub fn backface_visible(mut self, visible: bool) -> Self {
        self.backface_visible = Some(visible);
        self
    }

    pub fn shadow(mut self, shadow: Shadow) -> Self {
        self.shadow = Some(shadow);
        self
    }

    pub fn child_light(mut self, light: Light) -> Self {
        self.child_light = Some(light);
        self
    }

    fn into_message(self) -> LayerProperties {
        LayerProperties {
            frame: self.frame,
            opacity: self.opacity,
            background_color: self.background_color,
            text: self.text.map(Text::into_message),
            text_color: self.text_color,
            transform: self.transform.map(Transform::to_message),
            child_perspective: self.child_perspective,
            backface_visible: self.backface_visible,
            shadow: self.shadow.map(Shadow::to_message),
            child_light: self.child_light.map(Light::to_message),
        }
    }
}

/// Timing of an animation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transition {
    pub duration_ms: u32,
    pub delay_ms: u32,
    /// Linear if `None`.
    pub easing: Option<CubicBezier>,
}

impl Transition {
    pub fn new(duration_ms: u32, easing: CubicBezier) -> Self {
        Transition {
            duration_ms,
            delay_ms: 0,
            easing: Some(easing),
        }
    }

    pub fn delay(mut self, delay_ms: u32) -> Self {
        self.delay_ms = delay_ms;
        self
    }
}

#[derive(Debug, Default)]
struct Node {
    parent: Option<LayerId>,
    children: Vec<LayerId>,
}

/// The app's handle on the viewer's layer tree.
///
/// Every change is recorded as an operation and sent to the viewer as part of
/// the next transaction. `Ui` also mirrors the structure of the tree, so that
/// the app can tell which widget a hit layer belongs to.
///
/// Referring to a layer that does not exist is a bug in the app and panics,
/// because the viewer would reject the whole transaction anyway.
#[derive(Debug)]
pub struct Ui {
    next_id: u32,
    nodes: HashMap<LayerId, Node>,
    operations: Vec<Operation>,
    viewport: (f32, f32),
}

impl Default for Ui {
    fn default() -> Self {
        Ui::new()
    }
}

impl Ui {
    /// The viewport assumed until the viewer reports its own.
    pub const DEFAULT_VIEWPORT: (f32, f32) = (800.0, 600.0);

    pub fn new() -> Self {
        Ui {
            next_id: 1,
            nodes: HashMap::new(),
            operations: Vec::new(),
            viewport: Self::DEFAULT_VIEWPORT,
        }
    }

    /// Size of the viewer's drawing area in logical pixels.
    pub fn viewport(&self) -> (f32, f32) {
        self.viewport
    }

    pub(crate) fn set_viewport(&mut self, width: f32, height: f32) {
        self.viewport = (width, height);
    }

    /// Creates a layer with the given properties and no parent.
    pub fn create_layer(&mut self, props: Props) -> LayerId {
        let id = LayerId(self.next_id);
        self.next_id = self.next_id.checked_add(1).expect("layer IDs exhausted");
        self.nodes.insert(id, Node::default());
        self.push(Kind::SetLayer(SetLayer {
            id: id.0,
            properties: Some(props.into_message()),
            children: None,
        }));
        id
    }

    /// Sets properties immediately, cancelling their animations.
    pub fn set(&mut self, id: LayerId, props: Props) {
        self.node(id);
        self.push(Kind::SetLayer(SetLayer {
            id: id.0,
            properties: Some(props.into_message()),
            children: None,
        }));
    }

    /// Animates properties to the values in `to`.
    ///
    /// # Panics
    ///
    /// If `to` contains text or backface visibility, which cannot be
    /// animated.
    pub fn animate(&mut self, id: LayerId, to: Props, transition: Transition) {
        self.node(id);
        assert!(to.text.is_none(), "text cannot be animated");
        assert!(
            to.backface_visible.is_none(),
            "backface visibility cannot be animated"
        );
        self.push(Kind::Animate(v1::Animate {
            layer_id: id.0,
            to: Some(to.into_message()),
            from: None,
            duration_ms: transition.duration_ms,
            delay_ms: transition.delay_ms,
            easing: transition.easing,
        }));
    }

    /// Replaces the children of `parent`, back to front. A child that has
    /// another parent moves here.
    pub fn set_children(&mut self, parent: LayerId, children: &[LayerId]) {
        self.node(parent);
        for child in children {
            self.node(*child);
        }
        assert!(
            !children.iter().any(|&child| self.is_within(parent, child)),
            "set_children would create a cycle"
        );

        let previous = std::mem::replace(&mut self.node_mut(parent).children, children.to_vec());
        for id in previous {
            if !children.contains(&id) {
                self.node_mut(id).parent = None;
            }
        }
        for &child in children {
            let old_parent = self.node(child).parent;
            if old_parent == Some(parent) {
                continue;
            }
            if let Some(old_parent) = old_parent {
                self.node_mut(old_parent).children.retain(|&id| id != child);
            }
            self.node_mut(child).parent = Some(parent);
        }
        self.push(Kind::SetLayer(SetLayer {
            id: parent.0,
            properties: None,
            children: Some(LayerList {
                ids: children.iter().map(|id| id.0).collect(),
            }),
        }));
    }

    /// Removes a layer and all of its descendants.
    pub fn remove(&mut self, id: LayerId) {
        if let Some(parent) = self.node(id).parent {
            self.node_mut(parent).children.retain(|&child| child != id);
        }
        let mut pending = vec![id];
        while let Some(id) = pending.pop() {
            if let Some(node) = self.nodes.remove(&id) {
                pending.extend(node.children);
            }
        }
        self.push(Kind::RemoveLayer(RemoveLayer { id: id.0 }));
    }

    /// Makes `id` the root of the displayed tree.
    pub fn set_root(&mut self, id: LayerId) {
        self.node(id);
        self.push(Kind::SetRoot(SetRoot { id: id.0 }));
    }

    /// Whether `layer` is `ancestor` or one of its descendants. Returns false
    /// for a layer that does not exist, so it is safe to call with IDs the
    /// viewer reported.
    pub fn is_within(&self, layer: LayerId, ancestor: LayerId) -> bool {
        let mut current = Some(layer);
        while let Some(id) = current {
            if id == ancestor {
                return true;
            }
            current = self.nodes.get(&id).and_then(|node| node.parent);
        }
        false
    }

    pub fn exists(&self, id: LayerId) -> bool {
        self.nodes.contains_key(&id)
    }

    pub fn layer_count(&self) -> usize {
        self.nodes.len()
    }

    /// Takes the changes made since the last call as one transaction, or
    /// `None` if there are none.
    pub fn take_transaction(&mut self) -> Option<v1::Transaction> {
        if self.operations.is_empty() {
            return None;
        }
        Some(v1::Transaction {
            operations: std::mem::take(&mut self.operations),
        })
    }

    fn push(&mut self, kind: Kind) {
        self.operations.push(Operation { kind: Some(kind) });
    }

    fn node(&self, id: LayerId) -> &Node {
        self.nodes
            .get(&id)
            .unwrap_or_else(|| panic!("layer {} does not exist", id.0))
    }

    fn node_mut(&mut self, id: LayerId) -> &mut Node {
        self.nodes
            .get_mut(&id)
            .unwrap_or_else(|| panic!("layer {} does not exist", id.0))
    }
}

#[cfg(test)]
mod tests {
    use viewwire_viewer::Scene;

    use super::*;
    use crate::{hex, rect};

    /// Applies the pending changes to a viewer-side scene, which validates
    /// them exactly as a real viewer would.
    fn apply(ui: &mut Ui, scene: &mut Scene) {
        if let Some(transaction) = ui.take_transaction() {
            scene.apply(&transaction, 0.0).expect("viewer rejected");
        }
    }

    #[test]
    fn assigns_distinct_nonzero_ids() {
        let mut ui = Ui::new();
        let a = ui.create_layer(Props::new());
        let b = ui.create_layer(Props::new());
        assert_ne!(a, b);
        assert_ne!(a.get(), 0);
    }

    #[test]
    fn mirrors_tree_and_viewer_accepts_it() {
        let mut ui = Ui::new();
        let mut scene = Scene::new();
        let root = ui.create_layer(Props::new().frame(rect(0.0, 0.0, 100.0, 100.0)));
        let a = ui.create_layer(Props::new().background_color(hex(0xff0000)));
        let b = ui.create_layer(Props::new());
        ui.set_children(root, &[a, b]);
        ui.set_children(a, &[b]);
        ui.set_root(root);
        apply(&mut ui, &mut scene);

        assert!(ui.is_within(b, a));
        assert!(ui.is_within(b, root));
        assert!(!ui.is_within(a, b));
        assert_eq!(scene.layer_count(), 3);

        ui.remove(a);
        apply(&mut ui, &mut scene);
        assert!(!ui.exists(b));
        assert_eq!(ui.layer_count(), 1);
        assert_eq!(scene.layer_count(), 1);
    }

    #[test]
    fn is_within_tolerates_unknown_layers() {
        let mut ui = Ui::new();
        let root = ui.create_layer(Props::new());
        assert!(!ui.is_within(LayerId(999), root));
    }

    #[test]
    #[should_panic(expected = "cycle")]
    fn rejects_cycles() {
        let mut ui = Ui::new();
        let a = ui.create_layer(Props::new());
        let b = ui.create_layer(Props::new());
        ui.set_children(a, &[b]);
        ui.set_children(b, &[a]);
    }

    #[test]
    fn viewer_accepts_text() {
        let mut ui = Ui::new();
        let mut scene = Scene::new();
        let text = Text::new("Hello").font(crate::Font::new("serif", 20.0).weight(700));
        let layer = ui.create_layer(Props::new().text(text).text_color(hex(0x123456)));
        ui.set_root(layer);
        ui.animate(
            layer,
            Props::new().text_color(hex(0xffffff)),
            Transition::new(100, crate::easing::LINEAR),
        );
        apply(&mut ui, &mut scene);
    }

    #[test]
    fn viewer_accepts_transforms() {
        let mut ui = Ui::new();
        let mut scene = Scene::new();
        let stage = ui.create_layer(
            Props::new()
                .frame(rect(0.0, 0.0, 400.0, 300.0))
                .child_perspective(800.0),
        );
        let card = ui.create_layer(
            Props::new()
                .frame(rect(150.0, 100.0, 100.0, 100.0))
                .background_color(hex(0xffffff))
                .backface_visible(false),
        );
        ui.set_children(stage, &[card]);
        ui.set_root(stage);
        ui.animate(
            card,
            Props::new().transform(Transform::new().rotate_y(180.0).translate(0.0, 0.0, -50.0)),
            Transition::new(100, crate::easing::LINEAR),
        );
        apply(&mut ui, &mut scene);
        // At the start of the turn, the card is still where it was placed.
        assert_eq!(scene.hit_test(200.0, 150.0, 0.0), Some(card.get()));
        // Facing away at the end, it hides its back and lets presses through.
        assert_eq!(scene.hit_test(200.0, 150.0, 100.0), Some(stage.get()));
    }

    #[test]
    fn viewer_accepts_shadows_and_lights() {
        let mut ui = Ui::new();
        let mut scene = Scene::new();
        let stage = ui.create_layer(
            Props::new()
                .frame(rect(0.0, 0.0, 400.0, 300.0))
                .child_light(Light::new(-1.0, -1.0, 2.0).specular(0.5, 40.0)),
        );
        let card = ui.create_layer(
            Props::new()
                .frame(rect(100.0, 100.0, 100.0, 100.0))
                .background_color(hex(0xffffff))
                .shadow(Shadow::new(hex(0x000000), 0.0, 10.0, 20.0)),
        );
        ui.set_children(stage, &[card]);
        ui.set_root(stage);
        let soon = Transition::new(100, crate::easing::LINEAR);
        ui.animate(
            stage,
            Props::new().child_light(Light::new(1.0, 0.0, 1.0)),
            soon,
        );
        ui.animate(
            card,
            Props::new().shadow(Shadow::new(hex(0x000000), 0.0, 30.0, 60.0)),
            soon,
        );
        ui.set(stage, Props::new().child_light(Light::NONE));
        apply(&mut ui, &mut scene);
    }

    #[test]
    #[should_panic(expected = "text cannot be animated")]
    fn rejects_animated_text() {
        let mut ui = Ui::new();
        let layer = ui.create_layer(Props::new());
        ui.animate(
            layer,
            Props::new().text(Text::new("x")),
            Transition::new(100, crate::easing::LINEAR),
        );
    }

    #[test]
    fn take_transaction_drains() {
        let mut ui = Ui::new();
        assert!(ui.take_transaction().is_none());
        ui.create_layer(Props::new());
        assert_eq!(ui.take_transaction().unwrap().operations.len(), 1);
        assert!(ui.take_transaction().is_none());
    }
}
