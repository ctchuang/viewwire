//! The scene graph, a tree of layers, as the display knows it: [`Scene`]
//! holds the layers, `transaction` applies what the app sends, `looks`
//! follows the pointers to show hover and pressed looks, and `draw`
//! turns what is displayed into draw commands and hit tests presses.

use std::collections::HashMap;
use std::sync::Arc;

use crate::animation::{Animation, displayed};
use crate::value::{
    BlendMode, Gradient, Light, Perspective, Properties, Shadow, SubtreeEffect, Transform,
};
use crate::{Color, Rect, Text};
use gestures::{Binding, Gesture};
use looks::{Looks, Pointers};

mod draw;
mod gestures;
mod looks;
mod transaction;

#[cfg(test)]
mod tests;

pub use draw::{Clip, DrawCommand, Eye, Highlight, MAX_CLIPS, Quad};
pub use gestures::{GestureEvent, GesturePhase, MAX_BINDINGS, MAX_SNAP_POINTS};
pub use looks::PointerPhase;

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
    text: Option<Arc<Text>>,
    text_color: Color,
    transform: Transform,
    child_perspective: Perspective,
    backface_visible: bool,
    shadow: Shadow,
    /// `None` passes on the ancestors' light.
    child_light: Option<Light>,
    corner_radius: f32,
    /// `None` for no gradient.
    background_gradient: Option<Gradient>,
    blend_mode: BlendMode,
    subtree_effect: Option<SubtreeEffect>,
    /// The image's path on the session's origin.
    background_image: Option<Arc<str>>,
    /// Whether presses pass through the layer itself.
    pointer_transparent: bool,
    clips_children: bool,
    frame_animation: Option<Animation<Rect>>,
    opacity_animation: Option<Animation<f32>>,
    background_color_animation: Option<Animation<Color>>,
    text_color_animation: Option<Animation<Color>>,
    transform_animation: Option<Animation<Transform>>,
    child_perspective_animation: Option<Animation<Perspective>>,
    shadow_animation: Option<Animation<Shadow>>,
    child_light_animation: Option<Animation<Light>>,
    corner_radius_animation: Option<Animation<f32>>,
    background_gradient_animation: Option<Animation<Gradient>>,
    subtree_effect_animation: Option<Animation<SubtreeEffect>>,
    /// The hover and pressed looks, if the layer has any.
    looks: Option<Box<Looks>>,
    /// The gesture value the layer is the handle of, if any.
    gesture: Option<Box<Gesture>>,
    /// The gesture value the layer is bound to, if any.
    binding: Option<Box<Binding>>,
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
            shadow: Shadow::default(),
            child_light: None,
            corner_radius: 0.0,
            background_gradient: None,
            blend_mode: BlendMode::Normal,
            subtree_effect: None,
            background_image: None,
            pointer_transparent: false,
            clips_children: false,
            frame_animation: None,
            opacity_animation: None,
            background_color_animation: None,
            text_color_animation: None,
            transform_animation: None,
            child_perspective_animation: None,
            shadow_animation: None,
            child_light_animation: None,
            corner_radius_animation: None,
            background_gradient_animation: None,
            subtree_effect_animation: None,
            looks: None,
            gesture: None,
            binding: None,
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
        if let Some(image) = &properties.background_image {
            self.background_image = image.clone();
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
        if let Some(transparent) = properties.pointer_transparent {
            self.pointer_transparent = transparent;
        }
        if let Some(clips) = properties.clips_children {
            self.clips_children = clips;
        }
        if let Some(shadow) = properties.shadow {
            self.shadow = shadow;
            self.shadow_animation = None;
        }
        if let Some(light) = properties.child_light {
            self.child_light = light;
            self.child_light_animation = None;
        }
        if let Some(radius) = properties.corner_radius {
            self.corner_radius = radius;
            self.corner_radius_animation = None;
        }
        if let Some(gradient) = properties.background_gradient {
            self.background_gradient = gradient;
            self.background_gradient_animation = None;
        }
        if let Some(mode) = properties.blend_mode {
            self.blend_mode = mode;
        }
        if let Some(effect) = properties.subtree_effect {
            self.subtree_effect = effect;
            self.subtree_effect_animation = None;
        }
    }

    fn is_animating(&self, now: f64) -> bool {
        self.looks
            .as_ref()
            .is_some_and(|looks| looks.is_running(now))
            || self
                .frame_animation
                .as_ref()
                .is_some_and(|a| a.is_running(now))
            || self
                .opacity_animation
                .as_ref()
                .is_some_and(|a| a.is_running(now))
            || self
                .background_color_animation
                .as_ref()
                .is_some_and(|a| a.is_running(now))
            || self
                .text_color_animation
                .as_ref()
                .is_some_and(|a| a.is_running(now))
            || self
                .transform_animation
                .as_ref()
                .is_some_and(|a| a.is_running(now))
            || self
                .child_perspective_animation
                .as_ref()
                .is_some_and(|a| a.is_running(now))
            || self
                .shadow_animation
                .as_ref()
                .is_some_and(|a| a.is_running(now))
            || self
                .child_light_animation
                .as_ref()
                .is_some_and(|a| a.is_running(now))
            || self
                .corner_radius_animation
                .as_ref()
                .is_some_and(|a| a.is_running(now))
            || self
                .background_gradient_animation
                .as_ref()
                .is_some_and(|a| a.is_running(now))
            || self
                .subtree_effect_animation
                .as_ref()
                .is_some_and(|a| a.is_running(now))
    }

    /// The subtree effect as displayed at `now`.
    fn displayed_effect(&self, now: f64) -> Option<SubtreeEffect> {
        let effect = self.subtree_effect?;
        Some(displayed(effect, &self.subtree_effect_animation, now))
    }

    /// The light this layer gives its descendants, as displayed at `now`.
    fn displayed_light(&self, now: f64) -> Option<Light> {
        let light = self.child_light?;
        Some(displayed(light, &self.child_light_animation, now))
    }

    /// The background gradient as displayed at `now`.
    fn displayed_gradient(&self, now: f64) -> Option<Gradient> {
        let gradient = self.background_gradient?;
        Some(displayed(
            gradient,
            &self.background_gradient_animation,
            now,
        ))
    }
}

/// The layer tree as the display currently knows it.
#[derive(Debug, Default)]
pub struct Scene {
    layers: HashMap<u32, Layer>,
    root: Option<u32>,
    pointers: Pointers,
    /// The handle each dragging pointer drags.
    dragging: HashMap<u32, u32>,
    /// Changes of gesture values the app has not been told of.
    gesture_events: Vec<GestureEvent>,
    /// The handle whose wheel gesture was queued last, if nothing was
    /// queued after it, so that the next turn of the wheel joins it.
    wheeled: Option<u32>,
}

/// The most layers a scene holds, which bounds the memory an app can make
/// the display use.
pub const MAX_LAYERS: usize = 50_000;

/// The most ancestors a layer can have when its children are set. It bounds
/// the walk up the tree that checks a children list for cycles, which would
/// otherwise make a transaction that builds a long chain take quadratic
/// time.
pub const MAX_DEPTH: usize = 256;

impl Scene {
    pub fn new() -> Self {
        Scene::default()
    }

    /// The number of layers that exist, whether or not they are displayed.
    pub fn layer_count(&self) -> usize {
        self.layers.len()
    }
}

#[cfg(test)]
mod send {
    /// A host that checks an app's transactions keeps a scene wherever its
    /// session runs, which may be another thread from one message to the
    /// next.
    #[test]
    fn a_scene_can_move_between_threads() {
        fn is_send<T: Send>() {}
        is_send::<super::Scene>();
    }
}
