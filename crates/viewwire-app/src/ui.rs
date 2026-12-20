use std::collections::HashMap;

use viewwire_protocol::v1::{
    self, LayerList, LayerProperties, Operation, RemoveLayer, SetLayer, SetRoot, operation::Kind,
};

use crate::{
    BlendMode, Color, CubicBezier, Gradient, Light, Rect, Shadow, SubtreeEffect, Text, Transform,
};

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
    /// Radius of the corners; the background, text, shadow, and hit testing
    /// follow it, children do not.
    pub corner_radius: Option<f32>,
    /// Drawn over the background color; [`Gradient::none`] removes it.
    /// Animates only between gradients of the same shape and number of
    /// stops.
    pub background_gradient: Option<Gradient>,
    /// How the layer's own content combines with what is beneath it.
    /// Cannot be animated.
    pub blend_mode: Option<BlendMode>,
    /// Draws the layer and its descendants as one image through an effect;
    /// [`SubtreeEffect::None`] removes it. Animates only between effects of
    /// the same kind.
    pub subtree_effect: Option<SubtreeEffect>,
    /// The path, on the server the session came from, of an image that the
    /// viewer downloads and draws over the background color, covering the
    /// frame; an empty path removes it. Cannot be animated.
    pub background_image: Option<String>,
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

    pub fn corner_radius(mut self, radius: f32) -> Self {
        self.corner_radius = Some(radius);
        self
    }

    pub fn background_gradient(mut self, gradient: Gradient) -> Self {
        self.background_gradient = Some(gradient);
        self
    }

    pub fn blend_mode(mut self, mode: BlendMode) -> Self {
        self.blend_mode = Some(mode);
        self
    }

    /// Sets the background image to the one at `path`, such as
    /// `/images/background.jpg`, on the server the session came from. The
    /// server must serve it over HTTP; an empty path removes it.
    pub fn background_image(mut self, path: impl Into<String>) -> Self {
        self.background_image = Some(path.into());
        self
    }

    pub fn subtree_effect(mut self, effect: SubtreeEffect) -> Self {
        self.subtree_effect = Some(effect);
        self
    }

    fn into_message(self) -> LayerProperties {
        let message = LayerProperties {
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
            corner_radius: self.corner_radius,
            background_gradient: self.background_gradient.as_ref().map(Gradient::to_message),
            blend_mode: self.blend_mode.map(|mode| mode as i32),
            subtree_effect: self.subtree_effect.map(SubtreeEffect::to_message),
            background_image: self.background_image.map(|url| v1::Image { url }),
        };
        crate::checks::props(&message);
        message
    }
}

/// Timing of an animation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transition {
    pub duration_ms: u32,
    pub delay_ms: u32,
    /// Linear if `None`.
    pub easing: Option<CubicBezier>,
    /// How many times it plays, at least 1; `None` is forever.
    pub plays: Option<u32>,
    /// Whether each play goes to the target and back, ending where it
    /// started.
    pub autoreverse: bool,
}

impl Transition {
    pub const fn new(duration_ms: u32, easing: CubicBezier) -> Self {
        Transition {
            duration_ms,
            delay_ms: 0,
            easing: Some(easing),
            plays: Some(1),
            autoreverse: false,
        }
    }

    /// Waits before the first play.
    pub const fn delay(mut self, delay_ms: u32) -> Self {
        self.delay_ms = delay_ms;
        self
    }

    /// Plays `plays` times in all.
    ///
    /// # Panics
    ///
    /// If `plays` is 0.
    pub const fn plays(mut self, plays: u32) -> Self {
        assert!(plays > 0, "an animation plays at least once");
        self.plays = Some(plays);
        self
    }

    /// Plays until it is replaced, or the property is set.
    pub const fn forever(mut self) -> Self {
        self.plays = None;
        self
    }

    /// Goes to the target and back on each play, taking twice the duration;
    /// the layer is left at the start value.
    pub const fn autoreverse(mut self) -> Self {
        self.autoreverse = true;
        self
    }
}

/// Values an animation passes through on its way to its target, making it
/// a timeline, as for a bounce that overshoots and settles.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Keyframes {
    keyframes: Vec<(f32, Props)>,
    easing: Option<CubicBezier>,
}

impl Keyframes {
    pub fn new() -> Self {
        Keyframes::default()
    }

    /// Adds the values at `offset` along the timeline, from 0 at the start
    /// value to 1 at the target. Each keyframe must set exactly the
    /// properties that the target sets.
    ///
    /// # Panics
    ///
    /// If `offset` is not greater than the last keyframe's, or is not
    /// between 0 and 1, exclusive.
    pub fn at(mut self, offset: f32, props: Props) -> Self {
        let last = self.keyframes.last().map_or(0.0, |(last, _)| *last);
        assert!(
            offset > last && offset < 1.0,
            "keyframe offsets increase strictly between 0 and 1"
        );
        self.keyframes.push((offset, props));
        self
    }

    /// Eases every segment between neighboring keyframes with `easing`;
    /// segments are linear otherwise. The transition's easing still maps
    /// time to progress through the whole timeline.
    pub fn ease_each(mut self, easing: CubicBezier) -> Self {
        self.easing = Some(easing);
        self
    }
}

/// Panics if `props` sets a property that cannot be animated.
fn assert_animatable(props: &Props) {
    assert!(props.text.is_none(), "text cannot be animated");
    assert!(
        props.backface_visible.is_none(),
        "backface visibility cannot be animated"
    );
    assert!(props.blend_mode.is_none(), "blend mode cannot be animated");
    assert!(
        props.background_image.is_none(),
        "background image cannot be animated"
    );
}

/// Which properties a message sets.
fn present(props: &LayerProperties) -> [bool; 15] {
    [
        props.frame.is_some(),
        props.opacity.is_some(),
        props.background_color.is_some(),
        props.text.is_some(),
        props.text_color.is_some(),
        props.transform.is_some(),
        props.child_perspective.is_some(),
        props.backface_visible.is_some(),
        props.shadow.is_some(),
        props.child_light.is_some(),
        props.corner_radius.is_some(),
        props.background_gradient.is_some(),
        props.blend_mode.is_some(),
        props.subtree_effect.is_some(),
        props.background_image.is_some(),
    ]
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
    /// Set while an embedded app is running in a layer of its host.
    embedding: Option<Embedding>,
}

/// What an embedded app sees in place of the whole viewer.
#[derive(Debug)]
pub(crate) struct Embedding {
    /// The host's layer that the app's root goes into.
    pub(crate) slot: LayerId,
    /// The size of the slot, which the app sees as its viewport.
    pub(crate) viewport: (f32, f32),
    /// Every layer the app created while embedded.
    pub(crate) created: Vec<LayerId>,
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
            embedding: None,
        }
    }

    /// Size of the viewer's drawing area in logical pixels; for an embedded
    /// app, the size of the layer it runs in.
    pub fn viewport(&self) -> (f32, f32) {
        match &self.embedding {
            Some(embedding) => embedding.viewport,
            None => self.viewport,
        }
    }

    /// Runs `f` as an embedded app would see the UI, then restores the
    /// previous view. Returns what `f` returned, and the layers it created.
    pub(crate) fn embedded<R>(
        &mut self,
        slot: LayerId,
        viewport: (f32, f32),
        f: impl FnOnce(&mut Ui) -> R,
    ) -> (R, Vec<LayerId>) {
        self.node(slot);
        let outer = self.embedding.replace(Embedding {
            slot,
            viewport,
            created: Vec::new(),
        });
        let result = f(self);
        let inner = std::mem::replace(&mut self.embedding, outer).expect("set above");
        if let Some(outer) = &mut self.embedding {
            // Layers of a nested app belong to the app around it too.
            outer.created.extend(&inner.created);
        }
        (result, inner.created)
    }

    pub(crate) fn set_viewport(&mut self, width: f32, height: f32) {
        self.viewport = (width, height);
    }

    /// Creates a layer with the given properties and no parent.
    pub fn create_layer(&mut self, props: Props) -> LayerId {
        let id = LayerId(self.next_id);
        self.next_id = self.next_id.checked_add(1).expect("layer IDs exhausted");
        self.nodes.insert(id, Node::default());
        if let Some(embedding) = &mut self.embedding {
            embedding.created.push(id);
        }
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
    /// If `to` sets no properties, or sets text, backface visibility, blend
    /// mode, or a background image, which cannot be animated.
    pub fn animate(&mut self, id: LayerId, to: Props, transition: Transition) {
        self.animate_from(id, Props::new(), to, transition);
    }

    /// Animates properties from the values in `from` to those in `to`. A
    /// property animated without a value in `from` starts from what the
    /// viewer is showing.
    ///
    /// # Panics
    ///
    /// If `to` sets no properties, or `from` or `to` sets text, backface
    /// visibility, blend mode, or a background image, which cannot be
    /// animated.
    pub fn animate_from(&mut self, id: LayerId, from: Props, to: Props, transition: Transition) {
        self.animate_through(id, from, Keyframes::new(), to, transition);
    }

    /// Animates properties from the values in `from`, through `keyframes`,
    /// to those in `to`. A property animated without a value in `from`
    /// starts from what the viewer is showing.
    ///
    /// # Panics
    ///
    /// If `to` sets no properties, `from`, `to`, or a keyframe sets text,
    /// backface visibility, blend mode, or a background image, which cannot
    /// be animated, or a keyframe does not set exactly the properties that
    /// `to` sets.
    pub fn animate_through(
        &mut self,
        id: LayerId,
        from: Props,
        keyframes: Keyframes,
        to: Props,
        transition: Transition,
    ) {
        self.node(id);
        assert_animatable(&from);
        assert_animatable(&to);
        for (_, props) in &keyframes.keyframes {
            assert_animatable(props);
        }
        let from = from.into_message();
        let from = (from != v1::LayerProperties::default()).then_some(from);
        let to = to.into_message();
        assert!(
            to != v1::LayerProperties::default(),
            "an animation needs a target"
        );
        let keyframe_easings = match keyframes.easing {
            Some(easing) if !keyframes.keyframes.is_empty() => {
                vec![easing; keyframes.keyframes.len() + 1]
            }
            _ => Vec::new(),
        };
        let keyframes: Vec<v1::Keyframe> = keyframes
            .keyframes
            .into_iter()
            .map(|(offset, props)| {
                let values = props.into_message();
                assert!(
                    present(&values) == present(&to),
                    "a keyframe sets exactly the properties of the target"
                );
                v1::Keyframe {
                    offset,
                    values: Some(values),
                }
            })
            .collect();
        self.push(Kind::Animate(v1::Animate {
            layer_id: id.0,
            to: Some(to),
            from,
            duration_ms: transition.duration_ms,
            delay_ms: transition.delay_ms,
            easing: transition.easing,
            repeat_count: transition.plays.map_or(0, |plays| plays - 1),
            repeat_forever: transition.plays.is_none(),
            autoreverse: transition.autoreverse,
            keyframes,
            keyframe_easings,
        }));
    }

    /// Replaces the children of `parent`, back to front. A child that has
    /// another parent moves here.
    ///
    /// # Panics
    ///
    /// If a child is listed twice or is `parent` or one of its ancestors.
    pub fn set_children(&mut self, parent: LayerId, children: &[LayerId]) {
        self.node(parent);
        for (index, child) in children.iter().enumerate() {
            self.node(*child);
            assert!(
                !children[..index].contains(child),
                "set_children lists layer {} twice",
                child.0
            );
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

    /// Makes `id` the root of the displayed tree. For an embedded app, it
    /// becomes the only child of the layer the app runs in.
    pub fn set_root(&mut self, id: LayerId) {
        self.node(id);
        match &self.embedding {
            Some(embedding) => {
                let slot = embedding.slot;
                self.set_children(slot, &[id]);
            }
            None => self.push(Kind::SetRoot(SetRoot { id: id.0 })),
        }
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
    #[should_panic(expected = "twice")]
    fn rejects_a_child_listed_twice() {
        let mut ui = Ui::new();
        let parent = ui.create_layer(Props::new());
        let child = ui.create_layer(Props::new());
        ui.set_children(parent, &[child, child]);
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
                .corner_radius(12.0)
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
            Props::new()
                .shadow(Shadow::new(hex(0x000000), 0.0, 30.0, 60.0))
                .corner_radius(50.0),
            soon,
        );
        ui.set(stage, Props::new().child_light(Light::NONE));
        apply(&mut ui, &mut scene);
    }

    #[test]
    fn viewer_accepts_gradients_blending_and_repeats() {
        let mut ui = Ui::new();
        let mut scene = Scene::new();
        let glow = |alpha| {
            Gradient::radial([0.5, 0.5], [0.5, 0.5])
                .stop(0.0, hex(0xffffff))
                .stop(0.3, crate::rgba(0.4, 0.7, 1.0, alpha))
                .stop(1.0, crate::rgba(0.4, 0.7, 1.0, 0.0))
        };
        let root = ui.create_layer(
            Props::new()
                .frame(rect(0.0, 0.0, 400.0, 300.0))
                .background_gradient(
                    Gradient::linear([0.0, 0.0], [0.0, 1.0])
                        .stop(0.0, hex(0x000000))
                        .stop(1.0, hex(0x223344)),
                ),
        );
        let particle = ui.create_layer(
            Props::new()
                .frame(rect(100.0, 100.0, 40.0, 40.0))
                .background_gradient(glow(0.8))
                .blend_mode(crate::BlendMode::Add),
        );
        ui.set_children(root, &[particle]);
        ui.set_root(root);
        ui.animate(
            particle,
            Props::new().background_gradient(glow(0.2)).opacity(0.3),
            Transition::new(2000, crate::easing::EASE_IN_OUT)
                .forever()
                .autoreverse(),
        );
        ui.animate(
            particle,
            Props::new().frame(rect(120.0, 90.0, 40.0, 40.0)),
            Transition::new(5000, crate::easing::EASE_IN_OUT)
                .plays(3)
                .delay(500),
        );
        apply(&mut ui, &mut scene);
        assert!(scene.draw(1e7, &mut Vec::new()), "breathes forever");
        ui.set(root, Props::new().background_gradient(Gradient::none()));
        apply(&mut ui, &mut scene);
    }

    #[test]
    fn viewer_accepts_keyframes() {
        let mut ui = Ui::new();
        let mut scene = Scene::new();
        let layer = ui.create_layer(
            Props::new()
                .frame(rect(0.0, 0.0, 100.0, 100.0))
                .background_color(hex(0x3366ff)),
        );
        ui.set_root(layer);
        let scale = |s| Props::new().transform(Transform::new().scale(s, s));
        ui.animate_through(
            layer,
            Props::new(),
            Keyframes::new()
                .at(0.3, scale(1.1))
                .at(0.6, scale(0.95))
                .ease_each(crate::easing::EASE_IN_OUT),
            scale(1.0),
            Transition::new(100, crate::easing::LINEAR),
        );
        apply(&mut ui, &mut scene);
        // At the first keyframe the layer is 10% larger.
        let mut commands = Vec::new();
        scene.draw(30.0, &mut commands);
        let width = commands
            .iter()
            .find_map(|command| match command {
                viewwire_viewer::DrawCommand::Fill { quad, .. } => {
                    let left = quad.transform.project(0.0, 0.0);
                    let right = quad.transform.project(quad.width, 0.0);
                    Some(right[0] / right[3] - left[0] / left[3])
                }
                _ => None,
            })
            .unwrap();
        assert!((width - 110.0).abs() < 1e-3, "{width}");
    }

    #[test]
    #[should_panic(expected = "a keyframe sets exactly the properties of the target")]
    fn keyframes_set_the_properties_of_the_target() {
        let mut ui = Ui::new();
        let layer = ui.create_layer(Props::new());
        ui.animate_through(
            layer,
            Props::new(),
            Keyframes::new().at(0.5, Props::new().opacity(0.5)),
            Props::new().corner_radius(4.0),
            Transition::new(100, crate::easing::LINEAR),
        );
    }

    #[test]
    fn viewer_accepts_subtree_effects() {
        let mut ui = Ui::new();
        let mut scene = Scene::new();
        let root = ui.create_layer(Props::new().frame(rect(0.0, 0.0, 400.0, 300.0)));
        let glass = ui.create_layer(
            Props::new()
                .frame(rect(100.0, 100.0, 80.0, 80.0))
                .background_color(hex(0x3366ff))
                .subtree_effect(crate::SubtreeEffect::lens(0.2)),
        );
        ui.set_children(root, &[glass]);
        ui.set_root(root);
        ui.animate(
            glass,
            Props::new().subtree_effect(crate::SubtreeEffect::Lens {
                strength: 0.5,
                radius: [0.4, 0.3],
            }),
            Transition::new(100, crate::easing::LINEAR),
        );
        apply(&mut ui, &mut scene);
        let mut commands = Vec::new();
        scene.draw(0.0, &mut commands);
        assert!(
            commands.iter().any(|command| matches!(
                command,
                viewwire_viewer::DrawCommand::BeginOffscreen { .. }
            ))
        );
        ui.set(
            glass,
            Props::new().subtree_effect(crate::SubtreeEffect::None),
        );
        apply(&mut ui, &mut scene);
        commands.clear();
        scene.draw(0.0, &mut commands);
        assert!(
            !commands.iter().any(|command| matches!(
                command,
                viewwire_viewer::DrawCommand::BeginOffscreen { .. }
            ))
        );
    }

    #[test]
    fn viewer_draws_background_images() {
        let mut ui = Ui::new();
        let mut scene = Scene::new();
        let root = ui.create_layer(
            Props::new()
                .frame(rect(0.0, 0.0, 400.0, 300.0))
                .background_image("/images/background.jpg"),
        );
        ui.set_root(root);
        apply(&mut ui, &mut scene);
        let mut commands = Vec::new();
        scene.draw(0.0, &mut commands);
        assert!(commands.iter().any(|command| matches!(
            command,
            viewwire_viewer::DrawCommand::Image { url, .. } if &**url == "/images/background.jpg"
        )));
    }

    #[test]
    #[should_panic(expected = "background image cannot be animated")]
    fn rejects_animated_background_images() {
        let mut ui = Ui::new();
        let layer = ui.create_layer(Props::new());
        ui.animate(
            layer,
            Props::new().background_image("/a.png"),
            Transition::new(100, crate::easing::LINEAR),
        );
    }

    #[test]
    #[should_panic(expected = "an animation needs a target")]
    fn rejects_animations_without_a_target() {
        let mut ui = Ui::new();
        let layer = ui.create_layer(Props::new());
        ui.animate(
            layer,
            Props::new(),
            Transition::new(100, crate::easing::LINEAR),
        );
    }

    #[test]
    #[should_panic(expected = "background image cannot be animated")]
    fn rejects_keyframes_with_background_images() {
        let mut ui = Ui::new();
        let layer = ui.create_layer(Props::new());
        ui.animate_through(
            layer,
            Props::new(),
            Keyframes::new().at(0.5, Props::new().opacity(0.5).background_image("/a.png")),
            Props::new().opacity(1.0),
            Transition::new(100, crate::easing::LINEAR),
        );
    }

    #[test]
    #[should_panic(expected = "blend mode cannot be animated")]
    fn rejects_animated_blend_mode() {
        let mut ui = Ui::new();
        let layer = ui.create_layer(Props::new());
        ui.animate(
            layer,
            Props::new().blend_mode(crate::BlendMode::Add),
            Transition::new(100, crate::easing::LINEAR),
        );
    }

    #[test]
    fn animations_can_start_from_given_values() {
        let mut ui = Ui::new();
        let mut scene = Scene::new();
        let root = ui.create_layer(Props::new().frame(rect(0.0, 0.0, 400.0, 300.0)));
        let layer = ui.create_layer(Props::new().frame(rect(0.0, 0.0, 100.0, 100.0)));
        ui.set_children(root, &[layer]);
        ui.set_root(root);
        apply(&mut ui, &mut scene);
        ui.animate_from(
            layer,
            Props::new().frame(rect(200.0, 0.0, 100.0, 100.0)),
            Props::new().frame(rect(0.0, 200.0, 100.0, 100.0)),
            Transition::new(100, crate::easing::LINEAR),
        );
        apply(&mut ui, &mut scene);
        // It starts from the given frame, not from where it was.
        assert_eq!(scene.hit_test(250.0, 50.0, 0.0), Some(layer.get()));
        assert_eq!(scene.hit_test(50.0, 250.0, 100.0), Some(layer.get()));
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
