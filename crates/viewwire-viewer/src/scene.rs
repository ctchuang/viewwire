use std::collections::{HashMap, HashSet};

use viewwire_protocol::v1::{self, operation::Kind};

use crate::animation::{Animation, displayed};
use crate::value::Properties;
use crate::{Color, CubicBezier, Error, Rect};

#[derive(Clone, Debug)]
struct Layer {
    frame: Rect,
    opacity: f32,
    background_color: Color,
    frame_animation: Option<Animation<Rect>>,
    opacity_animation: Option<Animation<f32>>,
    background_color_animation: Option<Animation<Color>>,
    parent: Option<u32>,
    children: Vec<u32>,
}

impl Default for Layer {
    fn default() -> Self {
        Layer {
            frame: Rect::default(),
            opacity: 1.0,
            background_color: Color::default(),
            frame_animation: None,
            opacity_animation: None,
            background_color_animation: None,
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
    }

    fn is_animating(&self, now: f64) -> bool {
        self.frame_animation.is_some_and(|a| a.is_running(now))
            || self.opacity_animation.is_some_and(|a| a.is_running(now))
            || self
                .background_color_animation
                .is_some_and(|a| a.is_running(now))
    }
}

/// A filled rectangle to draw, in logical pixels relative to the top-left
/// corner of the drawing area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawRect {
    pub rect: Rect,
    /// Straight-alpha color, with the accumulated opacity of the layer and
    /// its ancestors already multiplied into `alpha`.
    pub color: Color,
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

    /// Appends the visible rectangles at time `now` to `out`, back to front.
    /// Returns whether any visible layer is animating, in which case the
    /// caller should draw again on the next frame.
    pub fn draw(&self, now: f64, out: &mut Vec<DrawRect>) -> bool {
        let Some(root) = self.root else {
            return false;
        };
        let mut animating = false;

        // Depth-first, parents before children, children in list order. An
        // explicit stack keeps a deep tree from overflowing the call stack.
        let mut stack = vec![(root, 0.0_f32, 0.0_f32, 1.0_f32)];
        while let Some((id, origin_x, origin_y, inherited_opacity)) = stack.pop() {
            let layer = &self.layers[&id];
            animating |= layer.is_animating(now);

            let opacity =
                inherited_opacity * displayed(layer.opacity, &layer.opacity_animation, now);
            if opacity <= 0.0 {
                // Nothing in this subtree can be visible.
                continue;
            }

            let frame = displayed(layer.frame, &layer.frame_animation, now);
            let mut color = displayed(
                layer.background_color,
                &layer.background_color_animation,
                now,
            );
            color.alpha *= opacity;

            let x = origin_x + frame.x;
            let y = origin_y + frame.y;
            if color.alpha > 0.0 && frame.width > 0.0 && frame.height > 0.0 {
                out.push(DrawRect {
                    rect: Rect {
                        x,
                        y,
                        width: frame.width,
                        height: frame.height,
                    },
                    color,
                });
            }

            for &child in layer.children.iter().rev() {
                stack.push((child, x, y, opacity));
            }
        }
        animating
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
            background_color: None,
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

    fn draw(scene: &Scene, now: f64) -> Vec<DrawRect> {
        let mut out = Vec::new();
        scene.draw(now, &mut out);
        out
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
        let positions: Vec<_> = rects.iter().map(|r| (r.rect.x, r.rect.y)).collect();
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
        let last = draw(&scene, 0.0).last().copied().unwrap();
        assert_eq!((last.rect.x, last.rect.y), (13.0, 13.0));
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
        let alphas: Vec<_> = draw(&scene, 0.0).iter().map(|r| r.color.alpha).collect();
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
        assert_eq!(out[0].color.alpha, 0.5);

        out.clear();
        assert!(!scene.draw(1100.0, &mut out));
        assert_eq!(out[0].color.alpha, 1.0);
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
        assert_eq!(draw(&scene, 50.0)[0].color.alpha, 0.5);
        assert_eq!(draw(&scene, 100.0)[0].color.alpha, 0.25);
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
                    background_color: None,
                }),
                children: None,
            })),
        };
        scene.apply(&tx(vec![set_opacity]), 10.0).unwrap();
        let mut out = Vec::new();
        assert!(!scene.draw(20.0, &mut out));
        assert_eq!(out[0].color.alpha, 0.3);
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
}
