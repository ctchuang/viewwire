use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use viewwire_protocol::v1::{self, operation::Kind};

use crate::animation::{Animation, displayed};
use crate::matrix::Mat4;
use crate::value::{Perspective, Properties, Transform};
use crate::{Color, CubicBezier, Error, Rect, Text};

/// The default text color: opaque black.
const BLACK: Color = Color {
    red: 0.0,
    green: 0.0,
    blue: 0.0,
    alpha: 1.0,
};

#[derive(Clone, Debug)]
struct Layer {
    frame: Rect,
    opacity: f32,
    background_color: Color,
    text: Option<Rc<Text>>,
    text_color: Color,
    transform: Transform,
    child_perspective: Perspective,
    backface_visible: bool,
    frame_animation: Option<Animation<Rect>>,
    opacity_animation: Option<Animation<f32>>,
    background_color_animation: Option<Animation<Color>>,
    text_color_animation: Option<Animation<Color>>,
    transform_animation: Option<Animation<Transform>>,
    child_perspective_animation: Option<Animation<Perspective>>,
    parent: Option<u32>,
    children: Vec<u32>,
}

impl Default for Layer {
    fn default() -> Self {
        Layer {
            frame: Rect::default(),
            opacity: 1.0,
            background_color: Color::default(),
            text: None,
            text_color: BLACK,
            transform: Transform::default(),
            child_perspective: Perspective::default(),
            backface_visible: true,
            frame_animation: None,
            opacity_animation: None,
            background_color_animation: None,
            text_color_animation: None,
            transform_animation: None,
            child_perspective_animation: None,
            parent: None,
            children: Vec::new(),
        }
    }
}

impl Layer {
    /// Sets the properties present in `properties`, cancelling any animation
    /// running on each of them.
    fn set(&mut self, properties: &Properties) {
        if let Some(frame) = properties.frame {
            self.frame = frame;
            self.frame_animation = None;
        }
        if let Some(opacity) = properties.opacity {
            self.opacity = opacity;
            self.opacity_animation = None;
        }
        if let Some(color) = properties.background_color {
            self.background_color = color;
            self.background_color_animation = None;
        }
        if let Some(text) = &properties.text {
            self.text = text.clone();
        }
        if let Some(color) = properties.text_color {
            self.text_color = color;
            self.text_color_animation = None;
        }
        if let Some(transform) = properties.transform {
            self.transform = transform;
            self.transform_animation = None;
        }
        if let Some(perspective) = properties.child_perspective {
            self.child_perspective = perspective;
            self.child_perspective_animation = None;
        }
        if let Some(visible) = properties.backface_visible {
            self.backface_visible = visible;
        }
    }

    fn is_animating(&self, now: f64) -> bool {
        self.frame_animation.is_some_and(|a| a.is_running(now))
            || self.opacity_animation.is_some_and(|a| a.is_running(now))
            || self
                .background_color_animation
                .is_some_and(|a| a.is_running(now))
            || self.text_color_animation.is_some_and(|a| a.is_running(now))
            || self.transform_animation.is_some_and(|a| a.is_running(now))
            || self
                .child_perspective_animation
                .is_some_and(|a| a.is_running(now))
    }
}

/// Where a layer's content goes on screen: its own rectangle, from (0, 0) to
/// (`width`, `height`) in the layer's coordinates, mapped by `transform` to
/// homogeneous coordinates in logical pixels relative to the top-left corner
/// of the drawing area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quad {
    pub transform: Mat4,
    pub width: f32,
    pub height: f32,
}

/// Something to draw. Colors are straight-alpha, with the accumulated opacity
/// of the layer and its ancestors already multiplied into `alpha`.
#[derive(Clone, Debug, PartialEq)]
pub enum DrawCommand {
    /// Fill the quad with a color.
    Fill { quad: Quad, color: Color },
    /// Draw a line of text laid out in the quad and clipped to it.
    Text {
        quad: Quad,
        text: Rc<Text>,
        color: Color,
    },
}

/// A displayed layer as found by [`Scene::walk`].
struct Placed<'a> {
    id: u32,
    layer: &'a Layer,
    quad: Quad,
    /// Accumulated opacity, greater than 0.
    opacity: f32,
    /// Whether the layer's own background and text are shown, which they are
    /// not if the layer faces away and hides its back.
    shows_content: bool,
}

/// The layer tree as the viewer currently knows it.
#[derive(Debug, Default)]
pub struct Scene {
    layers: HashMap<u32, Layer>,
    root: Option<u32>,
}

impl Scene {
    pub fn new() -> Self {
        Scene::default()
    }

    /// Applies a transaction at time `now` (milliseconds on the viewer's
    /// clock). Either every operation is applied or, if any of them is
    /// invalid, none is and the error is returned.
    pub fn apply(&mut self, transaction: &v1::Transaction, now: f64) -> Result<(), Error> {
        let mut txn = Txn {
            scene: self,
            journal: Journal::default(),
        };
        for operation in &transaction.operations {
            if let Err(error) = txn.apply(operation, now) {
                txn.roll_back();
                return Err(error);
            }
        }
        Ok(())
    }

    /// Visits the displayed tree at time `now` in drawing order: depth-first,
    /// parents before children, children in list order. `animating` is
    /// called for every layer reached, `visit` for every layer whose
    /// accumulated opacity is above 0. A subtree whose accumulated opacity is
    /// 0 is skipped.
    fn walk<'a>(
        &'a self,
        now: f64,
        mut animating: impl FnMut(&Layer),
        mut visit: impl FnMut(Placed<'a>),
    ) {
        let Some(root) = self.root else {
            return;
        };
        // Each entry carries the matrix from the parent's coordinates to the
        // screen, perspective included. An explicit stack keeps a deep tree
        // from overflowing the call stack.
        let mut stack = vec![(root, Mat4::IDENTITY, 1.0_f32)];
        while let Some((id, parent_to_screen, inherited_opacity)) = stack.pop() {
            let layer = &self.layers[&id];
            animating(layer);

            let opacity =
                inherited_opacity * displayed(layer.opacity, &layer.opacity_animation, now);
            if opacity <= 0.0 {
                // Nothing in this subtree can be visible.
                continue;
            }

            let frame = displayed(layer.frame, &layer.frame_animation, now);
            let transform = displayed(layer.transform, &layer.transform_animation, now);
            let to_screen = parent_to_screen
                .mul(&Mat4::translation(frame.x, frame.y, 0.0))
                .mul(&Mat4::from_transform(&transform, frame.width, frame.height));
            let shows_content =
                layer.backface_visible || to_screen.shows_front(frame.width, frame.height);

            let perspective = displayed(
                layer.child_perspective,
                &layer.child_perspective_animation,
                now,
            );
            let children_to_screen = if perspective.0 > 0.0 {
                // The eye is in front of the center of this layer's frame.
                let (cx, cy) = (frame.width / 2.0, frame.height / 2.0);
                to_screen
                    .mul(&Mat4::translation(cx, cy, 0.0))
                    .mul(&Mat4::perspective(perspective.0))
                    .mul(&Mat4::translation(-cx, -cy, 0.0))
            } else {
                to_screen
            };
            for &child in layer.children.iter().rev() {
                stack.push((child, children_to_screen, opacity));
            }

            visit(Placed {
                id,
                layer,
                quad: Quad {
                    transform: to_screen,
                    width: frame.width,
                    height: frame.height,
                },
                opacity,
                shows_content,
            });
        }
    }

    /// Appends what is visible at time `now` to `out`, back to front.
    /// Returns whether any visible layer is animating, in which case the
    /// caller should draw again on the next frame.
    pub fn draw(&self, now: f64, out: &mut Vec<DrawCommand>) -> bool {
        let mut animating = false;
        self.walk(
            now,
            |layer| animating |= layer.is_animating(now),
            |placed| {
                let Placed {
                    layer,
                    quad,
                    opacity,
                    shows_content,
                    ..
                } = placed;
                if !shows_content || quad.width <= 0.0 || quad.height <= 0.0 {
                    return;
                }
                let mut color = displayed(
                    layer.background_color,
                    &layer.background_color_animation,
                    now,
                );
                color.alpha *= opacity;
                if color.alpha > 0.0 {
                    out.push(DrawCommand::Fill { quad, color });
                }
                if let Some(text) = &layer.text {
                    let mut color = displayed(layer.text_color, &layer.text_color_animation, now);
                    color.alpha *= opacity;
                    if color.alpha > 0.0 {
                        out.push(DrawCommand::Text {
                            quad,
                            text: text.clone(),
                            color,
                        });
                    }
                }
            },
        );
        animating
    }

    /// The topmost displayed layer under the point (`x`, `y`) at time `now`,
    /// in logical pixels relative to the drawing area.
    ///
    /// Follows the drawing order: later children are above earlier ones, and
    /// a subtree whose accumulated opacity is 0 is skipped. The point is
    /// mapped back onto each layer's plane through its transform and
    /// perspective. A frame contains its left and top edges but not its right
    /// and bottom edges. Background color does not matter, but a layer that
    /// faces away and hides its back is not hit.
    pub fn hit_test(&self, x: f32, y: f32, now: f64) -> Option<u32> {
        let mut hit = None;
        // The last layer that contains the point is the one drawn on top.
        self.walk(
            now,
            |_| {},
            |placed| {
                if !placed.shows_content {
                    return;
                }
                let Quad {
                    transform,
                    width,
                    height,
                } = placed.quad;
                if let Some((lx, ly)) = transform.unproject(x, y)
                    && lx >= 0.0
                    && lx < width
                    && ly >= 0.0
                    && ly < height
                {
                    hit = Some(placed.id);
                }
            },
        );
        hit
    }

    /// The number of layers that exist, whether or not they are displayed.
    pub fn layer_count(&self) -> usize {
        self.layers.len()
    }
}

/// The state needed to undo a partly applied transaction: the original of
/// every layer touched so far (`None` if it did not exist) and the original
/// root.
#[derive(Default)]
struct Journal {
    layers: HashMap<u32, Option<Layer>>,
    root: Option<Option<u32>>,
}

/// A transaction in progress. Every mutation goes through a method that
/// records the original state first, so that rolling back costs time
/// proportional to what the transaction touched, not to the size of the
/// scene.
struct Txn<'a> {
    scene: &'a mut Scene,
    journal: Journal,
}

impl Txn<'_> {
    fn record(&mut self, id: u32) {
        let layers = &self.scene.layers;
        self.journal
            .layers
            .entry(id)
            .or_insert_with(|| layers.get(&id).cloned());
    }

    fn layer(&self, id: u32) -> Result<&Layer, Error> {
        self.scene.layers.get(&id).ok_or(Error::UnknownLayer(id))
    }

    fn layer_mut(&mut self, id: u32) -> Result<&mut Layer, Error> {
        if !self.scene.layers.contains_key(&id) {
            return Err(Error::UnknownLayer(id));
        }
        self.record(id);
        Ok(self.scene.layers.get_mut(&id).expect("checked above"))
    }

    fn insert(&mut self, id: u32, layer: Layer) {
        self.record(id);
        self.scene.layers.insert(id, layer);
    }

    fn remove(&mut self, id: u32) -> Option<Layer> {
        self.record(id);
        self.scene.layers.remove(&id)
    }

    fn set_root(&mut self, root: Option<u32>) {
        self.journal.root.get_or_insert(self.scene.root);
        self.scene.root = root;
    }

    fn roll_back(self) {
        let Txn { scene, journal } = self;
        for (id, original) in journal.layers {
            match original {
                Some(layer) => scene.layers.insert(id, layer),
                None => scene.layers.remove(&id),
            };
        }
        if let Some(root) = journal.root {
            scene.root = root;
        }
    }

    fn apply(&mut self, operation: &v1::Operation, now: f64) -> Result<(), Error> {
        match &operation.kind {
            Some(Kind::SetLayer(op)) => self.set_layer(op),
            Some(Kind::RemoveLayer(op)) => self.remove_layer(op.id),
            Some(Kind::SetRoot(op)) => self.select_root(op.id),
            Some(Kind::Animate(op)) => self.animate(op, now),
            // An operation from a newer protocol version that this viewer
            // does not know.
            None => Ok(()),
        }
    }

    fn set_layer(&mut self, op: &v1::SetLayer) -> Result<(), Error> {
        if op.id == 0 {
            return Err(Error::ZeroLayerId);
        }
        let properties = Properties::from_message(op.properties.as_ref())?;
        if self.scene.layers.contains_key(&op.id) {
            self.layer_mut(op.id)?.set(&properties);
        } else {
            let mut layer = Layer::default();
            layer.set(&properties);
            self.insert(op.id, layer);
        }
        if let Some(children) = &op.children {
            self.set_children(op.id, &children.ids)?;
        }
        Ok(())
    }

    fn set_children(&mut self, parent: u32, children: &[u32]) -> Result<(), Error> {
        let mut listed = HashSet::with_capacity(children.len());
        for &child in children {
            self.layer(child)?;
            if !listed.insert(child) {
                return Err(Error::DuplicateChild(child));
            }
        }

        // A listed layer must not be the parent or one of its ancestors.
        let mut ancestor = Some(parent);
        while let Some(id) = ancestor {
            if listed.contains(&id) {
                return Err(Error::Cycle(id));
            }
            ancestor = self.layer(id)?.parent;
        }

        let previous = std::mem::replace(&mut self.layer_mut(parent)?.children, children.to_vec());
        for id in previous {
            if !listed.contains(&id) {
                self.layer_mut(id)?.parent = None;
            }
        }
        for &child in children {
            let old_parent = self.layer(child)?.parent;
            if old_parent == Some(parent) {
                continue;
            }
            if let Some(old_parent) = old_parent {
                self.layer_mut(old_parent)?
                    .children
                    .retain(|&id| id != child);
            }
            self.layer_mut(child)?.parent = Some(parent);
        }
        Ok(())
    }

    fn remove_layer(&mut self, id: u32) -> Result<(), Error> {
        if let Some(parent) = self.layer(id)?.parent {
            self.layer_mut(parent)?
                .children
                .retain(|&child| child != id);
        }
        let mut pending = vec![id];
        while let Some(id) = pending.pop() {
            if let Some(layer) = self.remove(id) {
                pending.extend(layer.children);
            }
        }
        if self
            .scene
            .root
            .is_some_and(|root| !self.scene.layers.contains_key(&root))
        {
            self.set_root(None);
        }
        Ok(())
    }

    fn select_root(&mut self, id: u32) -> Result<(), Error> {
        if id == 0 {
            self.set_root(None);
        } else {
            self.layer(id)?;
            self.set_root(Some(id));
        }
        Ok(())
    }

    fn animate(&mut self, op: &v1::Animate, now: f64) -> Result<(), Error> {
        let to = Properties::from_message(op.to.as_ref())?;
        if to.is_empty() {
            return Err(Error::EmptyAnimation(op.layer_id));
        }
        let from = Properties::from_message(op.from.as_ref())?;
        if to.text.is_some() || from.text.is_some() {
            return Err(Error::NotAnimatable(op.layer_id, "text"));
        }
        if to.backface_visible.is_some() || from.backface_visible.is_some() {
            return Err(Error::NotAnimatable(op.layer_id, "backface_visible"));
        }
        let easing = op.easing.as_ref().map(CubicBezier::try_from).transpose()?;
        let start = now + f64::from(op.delay_ms);
        let duration = f64::from(op.duration_ms);
        let instant = op.delay_ms == 0 && op.duration_ms == 0;

        let layer = self.layer_mut(op.layer_id)?;

        // Builds the animation of one property: it starts from the explicit
        // start value if given, otherwise from what is displayed now, and
        // the layer's own value becomes the target immediately.
        macro_rules! animate_property {
            ($value:ident, $animation:ident) => {
                if let Some(target) = to.$value {
                    let start_value = from
                        .$value
                        .unwrap_or_else(|| displayed(layer.$value, &layer.$animation, now));
                    layer.$value = target;
                    layer.$animation = (!instant).then_some(Animation {
                        from: start_value,
                        to: target,
                        start,
                        duration,
                        easing,
                    });
                }
            };
        }
        animate_property!(frame, frame_animation);
        animate_property!(opacity, opacity_animation);
        animate_property!(background_color, background_color_animation);
        animate_property!(text_color, text_color_animation);
        animate_property!(transform, transform_animation);
        animate_property!(child_perspective, child_perspective_animation);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f32, y: f32, width: f32, height: f32) -> v1::Rect {
        v1::Rect {
            x,
            y,
            width,
            height,
        }
    }

    fn red() -> v1::Color {
        v1::Color {
            red: 1.0,
            green: 0.0,
            blue: 0.0,
            alpha: 1.0,
        }
    }

    fn set_layer(id: u32, frame: v1::Rect, children: Option<Vec<u32>>) -> v1::Operation {
        v1::Operation {
            kind: Some(Kind::SetLayer(v1::SetLayer {
                id,
                properties: Some(v1::LayerProperties {
                    frame: Some(frame),
                    opacity: None,
                    background_color: Some(red()),
                    ..Default::default()
                }),
                children: children.map(|ids| v1::LayerList { ids }),
            })),
        }
    }

    fn set_root(id: u32) -> v1::Operation {
        v1::Operation {
            kind: Some(Kind::SetRoot(v1::SetRoot { id })),
        }
    }

    fn remove(id: u32) -> v1::Operation {
        v1::Operation {
            kind: Some(Kind::RemoveLayer(v1::RemoveLayer { id })),
        }
    }

    fn animate_opacity(id: u32, from: Option<f32>, to: f32, duration_ms: u32) -> v1::Operation {
        let opacity = |value| v1::LayerProperties {
            frame: None,
            opacity: Some(value),
            ..Default::default()
        };
        v1::Operation {
            kind: Some(Kind::Animate(v1::Animate {
                layer_id: id,
                to: Some(opacity(to)),
                from: from.map(opacity),
                duration_ms,
                delay_ms: 0,
                easing: None,
            })),
        }
    }

    fn tx(operations: Vec<v1::Operation>) -> v1::Transaction {
        v1::Transaction { operations }
    }

    /// The screen rectangle of an untransformed quad.
    fn screen_rect(quad: &Quad) -> Rect {
        let (x, y) = quad.transform.as_translation().expect("plain translation");
        Rect {
            x,
            y,
            width: quad.width,
            height: quad.height,
        }
    }

    /// The fills drawn at `now`, as (rect, color), for untransformed layers.
    fn draw(scene: &Scene, now: f64) -> Vec<(Rect, Color)> {
        let mut out = Vec::new();
        scene.draw(now, &mut out);
        out.into_iter()
            .filter_map(|command| match command {
                DrawCommand::Fill { quad, color } => Some((screen_rect(&quad), color)),
                DrawCommand::Text { .. } => None,
            })
            .collect()
    }

    /// Root 1 at (10, 10) with children 2 and 3.
    fn small_tree() -> Scene {
        let mut scene = Scene::new();
        scene
            .apply(
                &tx(vec![
                    set_layer(2, rect(1.0, 1.0, 5.0, 5.0), None),
                    set_layer(3, rect(2.0, 2.0, 5.0, 5.0), None),
                    set_layer(1, rect(10.0, 10.0, 100.0, 100.0), Some(vec![2, 3])),
                    set_root(1),
                ]),
                0.0,
            )
            .unwrap();
        scene
    }

    #[test]
    fn draws_children_on_top_with_absolute_positions() {
        let rects = draw(&small_tree(), 0.0);
        let positions: Vec<_> = rects.iter().map(|(r, _)| (r.x, r.y)).collect();
        assert_eq!(positions, vec![(10.0, 10.0), (11.0, 11.0), (12.0, 12.0)]);
    }

    #[test]
    fn draws_nothing_without_a_root() {
        let mut scene = small_tree();
        scene.apply(&tx(vec![set_root(0)]), 0.0).unwrap();
        assert!(draw(&scene, 0.0).is_empty());
    }

    #[test]
    fn invalid_transaction_leaves_scene_unchanged() {
        let mut scene = small_tree();
        let before = draw(&scene, 0.0);
        let result = scene.apply(
            &tx(vec![
                set_layer(4, rect(0.0, 0.0, 1.0, 1.0), None),
                set_layer(1, rect(0.0, 0.0, 1.0, 1.0), Some(vec![2, 4])),
                remove(99),
            ]),
            0.0,
        );
        assert_eq!(result, Err(Error::UnknownLayer(99)));
        assert_eq!(draw(&scene, 0.0), before);
        assert_eq!(scene.layer_count(), 3);
    }

    #[test]
    fn rejects_cycles_and_duplicates() {
        let mut scene = small_tree();
        let cycle = scene.apply(
            &tx(vec![set_layer(2, rect(0.0, 0.0, 1.0, 1.0), Some(vec![1]))]),
            0.0,
        );
        assert_eq!(cycle, Err(Error::Cycle(1)));
        let own_child = scene.apply(
            &tx(vec![set_layer(2, rect(0.0, 0.0, 1.0, 1.0), Some(vec![2]))]),
            0.0,
        );
        assert_eq!(own_child, Err(Error::Cycle(2)));
        let duplicate = scene.apply(
            &tx(vec![set_layer(
                1,
                rect(0.0, 0.0, 1.0, 1.0),
                Some(vec![2, 2]),
            )]),
            0.0,
        );
        assert_eq!(duplicate, Err(Error::DuplicateChild(2)));
    }

    #[test]
    fn listing_a_child_under_a_new_parent_moves_it() {
        let mut scene = small_tree();
        scene
            .apply(
                &tx(vec![set_layer(2, rect(1.0, 1.0, 5.0, 5.0), Some(vec![3]))]),
                0.0,
            )
            .unwrap();
        assert_eq!(scene.layers[&1].children, vec![2]);
        assert_eq!(scene.layers[&3].parent, Some(2));
        // Layer 3 is now drawn relative to layer 2: 10 + 1 + 2.
        let (last, _) = draw(&scene, 0.0).last().copied().unwrap();
        assert_eq!((last.x, last.y), (13.0, 13.0));
    }

    #[test]
    fn removing_a_layer_removes_its_subtree_and_clears_the_root() {
        let mut scene = small_tree();
        scene.apply(&tx(vec![remove(1)]), 0.0).unwrap();
        assert_eq!(scene.layer_count(), 0);
        assert_eq!(scene.root, None);
    }

    #[test]
    fn opacity_multiplies_down_the_tree() {
        let mut scene = small_tree();
        scene
            .apply(&tx(vec![animate_opacity(1, None, 0.5, 0)]), 0.0)
            .unwrap();
        scene
            .apply(&tx(vec![animate_opacity(2, None, 0.5, 0)]), 0.0)
            .unwrap();
        let alphas: Vec<_> = draw(&scene, 0.0).iter().map(|(_, c)| c.alpha).collect();
        assert_eq!(alphas, vec![0.5, 0.25, 0.5]);
    }

    #[test]
    fn animation_interpolates_then_settles_on_target() {
        let mut scene = small_tree();
        scene
            .apply(&tx(vec![animate_opacity(1, Some(0.0), 1.0, 100)]), 1000.0)
            .unwrap();

        let mut out = Vec::new();
        assert!(scene.draw(1050.0, &mut out));
        assert_eq!(draw(&scene, 1050.0)[0].1.alpha, 0.5);

        out.clear();
        assert!(!scene.draw(1100.0, &mut out));
        assert_eq!(draw(&scene, 1100.0)[0].1.alpha, 1.0);
    }

    #[test]
    fn interrupted_animation_continues_from_displayed_value() {
        let mut scene = small_tree();
        scene
            .apply(&tx(vec![animate_opacity(1, Some(0.0), 1.0, 100)]), 0.0)
            .unwrap();
        // Halfway through, animate back to 0 without an explicit start.
        scene
            .apply(&tx(vec![animate_opacity(1, None, 0.0, 100)]), 50.0)
            .unwrap();
        assert_eq!(draw(&scene, 50.0)[0].1.alpha, 0.5);
        assert_eq!(draw(&scene, 100.0)[0].1.alpha, 0.25);
    }

    #[test]
    fn setting_a_property_cancels_its_animation() {
        let mut scene = small_tree();
        scene
            .apply(&tx(vec![animate_opacity(1, Some(0.0), 1.0, 100)]), 0.0)
            .unwrap();
        let set_opacity = v1::Operation {
            kind: Some(Kind::SetLayer(v1::SetLayer {
                id: 1,
                properties: Some(v1::LayerProperties {
                    frame: None,
                    opacity: Some(0.3),
                    ..Default::default()
                }),
                children: None,
            })),
        };
        scene.apply(&tx(vec![set_opacity]), 10.0).unwrap();
        let mut out = Vec::new();
        assert!(!scene.draw(20.0, &mut out));
        assert_eq!(draw(&scene, 20.0)[0].1.alpha, 0.3);
    }

    #[test]
    fn rejects_empty_animation() {
        let mut scene = small_tree();
        let op = v1::Operation {
            kind: Some(Kind::Animate(v1::Animate {
                layer_id: 1,
                ..Default::default()
            })),
        };
        assert_eq!(
            scene.apply(&tx(vec![op]), 0.0),
            Err(Error::EmptyAnimation(1))
        );
    }

    #[test]
    fn ignores_unknown_operations() {
        let mut scene = small_tree();
        assert_eq!(
            scene.apply(&tx(vec![v1::Operation { kind: None }]), 0.0),
            Ok(())
        );
    }

    #[test]
    fn hit_test_finds_the_topmost_layer() {
        // Root 1 at (10, 10); child 2 at absolute (11, 11) and child 3 at
        // (12, 12), both 5 by 5, with 3 drawn on top.
        let scene = small_tree();
        assert_eq!(scene.hit_test(13.0, 13.0, 0.0), Some(3));
        assert_eq!(scene.hit_test(11.5, 11.5, 0.0), Some(2));
        assert_eq!(scene.hit_test(50.0, 50.0, 0.0), Some(1));
        assert_eq!(scene.hit_test(5.0, 5.0, 0.0), None);
    }

    #[test]
    fn hit_test_excludes_right_and_bottom_edges() {
        let scene = small_tree();
        assert_eq!(scene.hit_test(10.0, 10.0, 0.0), Some(1));
        assert_eq!(scene.hit_test(110.0, 50.0, 0.0), None);
        assert_eq!(scene.hit_test(50.0, 110.0, 0.0), None);
    }

    #[test]
    fn hit_test_skips_transparent_subtrees() {
        let mut scene = small_tree();
        scene
            .apply(&tx(vec![animate_opacity(3, None, 0.0, 0)]), 0.0)
            .unwrap();
        assert_eq!(scene.hit_test(13.0, 13.0, 0.0), Some(2));
    }

    #[test]
    fn hit_test_uses_displayed_frame_during_animation() {
        let mut scene = small_tree();
        let move_right = v1::Operation {
            kind: Some(Kind::Animate(v1::Animate {
                layer_id: 3,
                to: Some(v1::LayerProperties {
                    frame: Some(rect(52.0, 2.0, 5.0, 5.0)),
                    ..Default::default()
                }),
                from: None,
                duration_ms: 100,
                delay_ms: 0,
                easing: None,
            })),
        };
        scene.apply(&tx(vec![move_right]), 0.0).unwrap();
        // Halfway, layer 3 is at relative x 27, absolute 37.
        assert_eq!(scene.hit_test(38.0, 13.0, 50.0), Some(3));
        assert_eq!(scene.hit_test(63.0, 13.0, 50.0), Some(1));
        assert_eq!(scene.hit_test(63.0, 13.0, 100.0), Some(3));
    }

    #[test]
    fn hit_test_without_root_finds_nothing() {
        assert_eq!(Scene::new().hit_test(0.0, 0.0, 0.0), None);
    }

    fn set_text(id: u32, content: &str) -> v1::Operation {
        v1::Operation {
            kind: Some(Kind::SetLayer(v1::SetLayer {
                id,
                properties: Some(v1::LayerProperties {
                    text: Some(v1::Text {
                        content: content.to_owned(),
                        ..Default::default()
                    }),
                    ..Default::default()
                }),
                children: None,
            })),
        }
    }

    fn texts(scene: &Scene, now: f64) -> Vec<(Rect, String, Color)> {
        let mut out = Vec::new();
        scene.draw(now, &mut out);
        out.into_iter()
            .filter_map(|command| match command {
                DrawCommand::Text { quad, text, color } => {
                    Some((screen_rect(&quad), text.content.clone(), color))
                }
                DrawCommand::Fill { .. } => None,
            })
            .collect()
    }

    #[test]
    fn draws_text_above_background_and_below_children() {
        let mut scene = small_tree();
        scene.apply(&tx(vec![set_text(1, "hello")]), 0.0).unwrap();
        let mut out = Vec::new();
        scene.draw(0.0, &mut out);
        assert!(matches!(out[0], DrawCommand::Fill { .. }));
        assert!(matches!(&out[1], DrawCommand::Text { text, .. } if text.content == "hello"));
        assert_eq!(out.len(), 4);

        let (frame, _, color) = texts(&scene, 0.0)[0].clone();
        assert_eq!((frame.x, frame.y, frame.width), (10.0, 10.0, 100.0));
        // The default text color is opaque black.
        assert_eq!(color, BLACK);
    }

    #[test]
    fn empty_text_removes_text() {
        let mut scene = small_tree();
        scene.apply(&tx(vec![set_text(1, "hello")]), 0.0).unwrap();
        scene.apply(&tx(vec![set_text(1, "")]), 0.0).unwrap();
        assert!(texts(&scene, 0.0).is_empty());
    }

    #[test]
    fn updating_other_properties_keeps_text() {
        let mut scene = small_tree();
        scene.apply(&tx(vec![set_text(1, "hello")]), 0.0).unwrap();
        scene
            .apply(
                &tx(vec![set_layer(1, rect(0.0, 0.0, 50.0, 50.0), None)]),
                0.0,
            )
            .unwrap();
        assert_eq!(texts(&scene, 0.0)[0].1, "hello");
    }

    #[test]
    fn text_color_animates_and_multiplies_opacity() {
        let mut scene = small_tree();
        scene.apply(&tx(vec![set_text(1, "hello")]), 0.0).unwrap();
        let white = v1::Color {
            red: 1.0,
            green: 1.0,
            blue: 1.0,
            alpha: 1.0,
        };
        let animate = v1::Operation {
            kind: Some(Kind::Animate(v1::Animate {
                layer_id: 1,
                to: Some(v1::LayerProperties {
                    text_color: Some(white),
                    ..Default::default()
                }),
                duration_ms: 100,
                ..Default::default()
            })),
        };
        scene.apply(&tx(vec![animate]), 0.0).unwrap();
        scene
            .apply(&tx(vec![animate_opacity(1, None, 0.5, 0)]), 0.0)
            .unwrap();
        let mut out = Vec::new();
        assert!(scene.draw(50.0, &mut out));
        let (_, _, color) = texts(&scene, 50.0)[0].clone();
        assert_eq!((color.red, color.alpha), (0.5, 0.5));
    }

    #[test]
    fn rejects_animated_text() {
        let mut scene = small_tree();
        let op = v1::Operation {
            kind: Some(Kind::Animate(v1::Animate {
                layer_id: 1,
                to: Some(v1::LayerProperties {
                    text: Some(v1::Text {
                        content: "x".to_owned(),
                        ..Default::default()
                    }),
                    ..Default::default()
                }),
                ..Default::default()
            })),
        };
        assert_eq!(
            scene.apply(&tx(vec![op]), 0.0),
            Err(Error::NotAnimatable(1, "text"))
        );
    }

    fn set_props(id: u32, properties: v1::LayerProperties) -> v1::Operation {
        v1::Operation {
            kind: Some(Kind::SetLayer(v1::SetLayer {
                id,
                properties: Some(properties),
                children: None,
            })),
        }
    }

    fn rotate_y(degrees: f32) -> v1::Transform {
        v1::Transform {
            rotate_y: degrees,
            ..Default::default()
        }
    }

    #[test]
    fn rotated_layer_is_hit_where_it_appears() {
        // Layer 3 is 5 by 5 at absolute (12, 12). Scaled 4 times about its
        // center (14.5, 14.5), it covers 4.5 to 24.5.
        let mut scene = small_tree();
        let scaled = v1::Transform {
            scale_x: Some(4.0),
            scale_y: Some(4.0),
            rotate_z: 45.0,
            ..Default::default()
        };
        scene
            .apply(
                &tx(vec![set_props(
                    3,
                    v1::LayerProperties {
                        transform: Some(scaled),
                        ..Default::default()
                    },
                )]),
                0.0,
            )
            .unwrap();
        assert_eq!(scene.hit_test(14.5, 14.5, 0.0), Some(3));
        // Rotated 45 degrees, the square reaches about 14 from its center
        // along the axes, past the corner of the unrotated square.
        assert_eq!(scene.hit_test(14.5, 26.0, 0.0), Some(3));
        // But not at the corner of the unrotated, scaled square.
        assert_eq!(scene.hit_test(23.5, 23.5, 0.0), Some(1));
    }

    #[test]
    fn hidden_back_is_neither_drawn_nor_hit() {
        let mut scene = small_tree();
        let flipped = v1::LayerProperties {
            transform: Some(rotate_y(180.0)),
            backface_visible: Some(false),
            ..Default::default()
        };
        scene.apply(&tx(vec![set_props(3, flipped)]), 0.0).unwrap();
        let mut out = Vec::new();
        scene.draw(0.0, &mut out);
        assert_eq!(out.len(), 2);
        assert_eq!(scene.hit_test(13.0, 13.0, 0.0), Some(2));

        // Its children still decide for themselves.
        scene
            .apply(
                &tx(vec![
                    set_layer(4, rect(0.0, 0.0, 5.0, 5.0), None),
                    set_layer(3, rect(2.0, 2.0, 5.0, 5.0), Some(vec![4])),
                ]),
                0.0,
            )
            .unwrap();
        out.clear();
        scene.draw(0.0, &mut out);
        assert_eq!(out.len(), 3);
    }

    #[test]
    fn child_perspective_projects_children() {
        // Root 1 is 100 by 100 at (10, 10), so its center is (60, 60).
        let mut scene = small_tree();
        let pushed_back = v1::LayerProperties {
            transform: Some(v1::Transform {
                translate_z: -100.0,
                ..Default::default()
            }),
            ..Default::default()
        };
        let perspective = v1::LayerProperties {
            child_perspective: Some(100.0),
            ..Default::default()
        };
        scene
            .apply(
                &tx(vec![set_props(3, pushed_back), set_props(1, perspective)]),
                0.0,
            )
            .unwrap();
        let mut out = Vec::new();
        scene.draw(0.0, &mut out);
        let DrawCommand::Fill { quad, .. } = &out[2] else {
            panic!("expected a fill");
        };
        // Twice as far from the eye, the layer appears half as far from the
        // center and half the size: its corner at (12, 12) moves to (36, 36).
        let [x, y, _, w] = quad.transform.project(0.0, 0.0);
        assert!(((x / w) - 36.0).abs() < 1e-3 && ((y / w) - 36.0).abs() < 1e-3);
        assert_eq!(scene.hit_test(37.0, 37.0, 0.0), Some(3));
        assert_eq!(scene.hit_test(13.0, 13.0, 0.0), Some(2));
    }

    #[test]
    fn transform_animates_per_component() {
        let mut scene = small_tree();
        let turn = v1::Operation {
            kind: Some(Kind::Animate(v1::Animate {
                layer_id: 3,
                to: Some(v1::LayerProperties {
                    transform: Some(v1::Transform {
                        rotate_z: 360.0,
                        ..Default::default()
                    }),
                    ..Default::default()
                }),
                duration_ms: 100,
                ..Default::default()
            })),
        };
        scene.apply(&tx(vec![turn]), 0.0).unwrap();
        let mut out = Vec::new();
        assert!(scene.draw(50.0, &mut out));
        let DrawCommand::Fill { quad, .. } = &out[2] else {
            panic!("expected a fill");
        };
        // Halfway through a full turn, the layer is upside down: its
        // top-left corner (12, 12) is mirrored through the center (14.5,
        // 14.5) to (17, 17).
        let [x, y, _, w] = quad.transform.project(0.0, 0.0);
        assert!(((x / w) - 17.0).abs() < 1e-3 && ((y / w) - 17.0).abs() < 1e-3);
        out.clear();
        assert!(!scene.draw(100.0, &mut out));
    }

    #[test]
    fn rejects_animated_backface_visibility() {
        let mut scene = small_tree();
        let op = v1::Operation {
            kind: Some(Kind::Animate(v1::Animate {
                layer_id: 1,
                to: Some(v1::LayerProperties {
                    backface_visible: Some(false),
                    ..Default::default()
                }),
                ..Default::default()
            })),
        };
        assert_eq!(
            scene.apply(&tx(vec![op]), 0.0),
            Err(Error::NotAnimatable(1, "backface_visible"))
        );
    }
}
