use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use viewwire_protocol::v1::{self, operation::Kind};

use crate::animation::{Animation, Repeat, Timeline, displayed};
use crate::matrix::Mat4;
use crate::value::{
    BlendMode, Gradient, Light, Perspective, Properties, Shadow, SubtreeEffect, Transform,
};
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
    shadow: Shadow,
    /// `None` passes on the ancestors' light.
    child_light: Option<Light>,
    corner_radius: f32,
    /// `None` for no gradient.
    background_gradient: Option<Gradient>,
    blend_mode: BlendMode,
    subtree_effect: Option<SubtreeEffect>,
    /// The image's path on the session's origin.
    background_image: Option<Rc<str>>,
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
        self.frame_animation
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

/// Where a layer's content goes on screen: its own rectangle, from (0, 0) to
/// (`width`, `height`) in the layer's coordinates, with rounded corners,
/// mapped by `transform` to homogeneous coordinates in logical pixels
/// relative to the top-left corner of the drawing area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quad {
    pub transform: Mat4,
    pub width: f32,
    pub height: f32,
    /// Radius of the corners, at most half the shorter side.
    pub corner_radius: f32,
}

impl Quad {
    /// Whether the point (`x`, `y`) of the layer's coordinates lies in the
    /// rounded rectangle. The left and top edges are inside, the right and
    /// bottom edges are not.
    pub fn contains(&self, x: f32, y: f32) -> bool {
        if !(x >= 0.0 && x < self.width && y >= 0.0 && y < self.height) {
            return false;
        }
        let r = self.corner_radius;
        // The distance past the straight part of the edges, toward the
        // nearest corner.
        let dx = (r - x).max(x - (self.width - r)).max(0.0);
        let dy = (r - y).max(y - (self.height - r)).max(0.0);
        dx * dx + dy * dy <= r * r
    }
}

/// Where the eye is, in the scene's 3D space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Eye {
    /// At a point, set by an ancestor's perspective.
    Point([f32; 3]),
    /// Infinitely far away in the +z direction: no perspective.
    Infinite,
}

/// A light's highlight on a layer, which the renderer computes at every
/// point: [`Highlight::at`] is the reference for the formula.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Highlight {
    /// From the layer's coordinates to the scene's 3D space.
    pub to_space: Mat4,
    /// Unit normal of the side of the layer that faces the viewer.
    pub normal: [f32; 3],
    /// Unit vector toward the light. Its dot product with `normal` is
    /// positive: a layer the light does not reach gets no highlight.
    pub light: [f32; 3],
    pub eye: Eye,
    /// Greater than 0.
    pub strength: f32,
    pub shininess: f32,
    /// How bright the highlight gets, as a multiple of SDR white: the
    /// highlight is multiplied by it, and colors are clamped to it. A
    /// renderer that cannot show colors brighter than SDR white uses 1.
    pub brightness: f32,
}

impl Highlight {
    /// The vector from the point (`x`, `y`) of the layer toward the eye, not
    /// normalized. It is affine in the point, so it can be interpolated
    /// across the layer before normalizing.
    pub fn toward_eye(&self, x: f32, y: f32) -> [f32; 3] {
        match self.eye {
            Eye::Point(eye) => {
                let [px, py, pz, _] = self.to_space.project(x, y);
                [eye[0] - px, eye[1] - py, eye[2] - pz]
            }
            Eye::Infinite => [0.0, 0.0, 1.0],
        }
    }

    /// The highlight at the point (`x`, `y`) of the layer, before it is
    /// multiplied by the brightness and added to the red, green, and blue
    /// components.
    pub fn at(&self, x: f32, y: f32) -> f32 {
        let Some(toward_eye) = normalize(self.toward_eye(x, y)) else {
            return 0.0;
        };
        let Some(half) = normalize(add(self.light, toward_eye)) else {
            return 0.0;
        };
        self.strength * dot(self.normal, half).max(0.0).powf(self.shininess)
    }
}

/// Something to draw. Colors are straight-alpha, with the accumulated opacity
/// of the layer and its ancestors already multiplied into `alpha` and flat
/// lighting already applied. A highlight is added by the renderer. `blend`
/// says how the result is combined with what is drawn before it.
#[derive(Clone, Debug, PartialEq)]
pub enum DrawCommand {
    /// Fill `rect`, in the quad's coordinates, with a color whose coverage
    /// falls off as a Gaussian with standard deviation `sigma` at the edges,
    /// except inside the quad itself: the shadow is only seen outside the
    /// layer's frame.
    Shadow {
        quad: Quad,
        rect: Rect,
        sigma: f32,
        color: Color,
        blend: BlendMode,
    },
    /// Fill the quad with a color.
    Fill {
        quad: Quad,
        color: Color,
        highlight: Option<Highlight>,
        blend: BlendMode,
    },
    /// Fill the quad with a gradient, whose stops' colors are lit and carry
    /// the opacity like any other color.
    Gradient {
        quad: Quad,
        gradient: Gradient,
        highlight: Option<Highlight>,
        blend: BlendMode,
    },
    /// Draw the image downloaded from `url`, a path on the session's origin,
    /// scaled to cover the quad and clipped to it, with its colors
    /// multiplied by `tint`: the layer's light and opacity. Nothing is drawn
    /// until the image has loaded.
    Image {
        quad: Quad,
        url: Rc<str>,
        tint: Color,
        highlight: Option<Highlight>,
        blend: BlendMode,
    },
    /// Draw a line of text laid out in the quad and clipped to it.
    Text {
        quad: Quad,
        text: Rc<Text>,
        color: Color,
        highlight: Option<Highlight>,
        blend: BlendMode,
    },
    /// Start drawing into an image, cleared to transparent, of `width` by
    /// `height` units of a layer's coordinates, until the matching
    /// [`DrawCommand::EndOffscreen`]. The commands in between are in those
    /// coordinates, and may nest. One unit covers at most `scale` logical
    /// pixels on screen, so an image with that many pixels per unit is as
    /// sharp as drawing without it.
    BeginOffscreen { width: f32, height: f32, scale: f32 },
    /// Finish the image begun by the matching [`DrawCommand::BeginOffscreen`]
    /// and draw it on `quad`, clipped to its rounded corners, through
    /// `effect`, with its colors multiplied by `opacity`.
    EndOffscreen {
        quad: Quad,
        opacity: f32,
        effect: SubtreeEffect,
        blend: BlendMode,
    },
}

impl DrawCommand {
    /// The quad this command draws on, if any.
    fn quad_mut(&mut self) -> Option<&mut Quad> {
        match self {
            DrawCommand::Shadow { quad, .. }
            | DrawCommand::Fill { quad, .. }
            | DrawCommand::Gradient { quad, .. }
            | DrawCommand::Image { quad, .. }
            | DrawCommand::Text { quad, .. }
            | DrawCommand::EndOffscreen { quad, .. } => Some(quad),
            DrawCommand::BeginOffscreen { .. } => None,
        }
    }

    /// `commands` without their offscreen images: what is drawn into each
    /// image is placed where the image goes, ignoring its effect, clipping,
    /// and opacity. For tests and tools that look for where things are on
    /// screen.
    pub fn flatten_offscreen(commands: &[DrawCommand]) -> Vec<DrawCommand> {
        // The commands of the screen, then of each open image.
        let mut stack: Vec<Vec<DrawCommand>> = vec![Vec::new()];
        for command in commands {
            match command {
                DrawCommand::BeginOffscreen { .. } => stack.push(Vec::new()),
                DrawCommand::EndOffscreen { quad, .. } if stack.len() > 1 => {
                    let image = stack.pop().expect("an open image");
                    let parent = stack.last_mut().expect("the screen");
                    parent.extend(image.into_iter().map(|mut inner| {
                        if let Some(inner_quad) = inner.quad_mut() {
                            inner_quad.transform = quad.transform.mul(&inner_quad.transform);
                        }
                        inner
                    }));
                }
                other => stack.last_mut().expect("the screen").push(other.clone()),
            }
        }
        while stack.len() > 1 {
            let image = stack.pop().expect("an open image");
            stack.last_mut().expect("the screen").extend(image);
        }
        stack.pop().expect("the screen")
    }
}

/// A displayed layer as found by [`Scene::walk`].
#[derive(Clone, Copy)]
struct Placed<'a> {
    id: u32,
    layer: &'a Layer,
    /// Where the layer is on screen.
    quad: Quad,
    /// Where the layer's own content is drawn in the image it is drawn into:
    /// the screen, or an ancestor's subtree image, or its own.
    drawn: Quad,
    /// Accumulated opacity in the image it is drawn into, greater than 0.
    opacity: f32,
    /// Whether the layer's own background and text are shown, which they are
    /// not if the layer faces away and hides its back.
    shows_content: bool,
    /// What the layer's background and text colors are multiplied by.
    light_factor: f32,
    highlight: Option<Highlight>,
    /// For a layer with a subtree effect, how its image is drawn.
    composite: Option<Composite>,
}

/// How the image of a layer's subtree is drawn into the enclosing image.
#[derive(Clone, Copy)]
struct Composite {
    quad: Quad,
    opacity: f32,
    effect: SubtreeEffect,
    /// The most logical pixels on screen that one unit of the layer covers.
    scale: f32,
}

/// What [`Scene::walk`] reports.
enum Visit<'a> {
    /// A layer, before its descendants.
    Layer(Placed<'a>),
    /// A layer with a subtree effect, after its descendants.
    EndEffect(Placed<'a>),
}

/// The most logical pixels on screen that one unit of a layer's coordinates
/// covers, measured along the edges of its frame: how sharp an image of it
/// must be. 1 if part of the frame is behind the eye.
fn screen_scale(to_screen: &Mat4, width: f32, height: f32) -> f32 {
    let mut corners = [[0.0; 2]; 4];
    for (corner, (x, y)) in
        corners
            .iter_mut()
            .zip([(0.0, 0.0), (width, 0.0), (width, height), (0.0, height)])
    {
        let [px, py, _, pw] = to_screen.project(x, y);
        if pw <= 0.0 {
            return 1.0;
        }
        *corner = [px / pw, py / pw];
    }
    let length = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
    let scale = [
        length(corners[0], corners[1]) / width,
        length(corners[3], corners[2]) / width,
        length(corners[0], corners[3]) / height,
        length(corners[1], corners[2]) / height,
    ]
    .into_iter()
    .fold(0.0, f32::max);
    if scale.is_finite() {
        scale.clamp(0.01, 16.0)
    } else {
        1.0
    }
}

/// A light in the common 3D space of the scene: before perspective, with z
/// toward the viewer.
#[derive(Clone, Copy)]
struct SceneLight {
    /// Unit vector toward the light.
    direction: [f32; 3],
    diffuse: f32,
    ambient: f32,
    specular: f32,
    shininess: f32,
    highlight_brightness: f32,
}

impl SceneLight {
    /// The light `light` held by a layer whose coordinates map to the scene
    /// by `to_space`, or `None` if its direction collapses.
    fn new(light: &Light, to_space: &Mat4) -> Option<SceneLight> {
        let [x, y, z] = light.direction;
        let direction = normalize([
            to_space.get(0, 0) * x + to_space.get(0, 1) * y + to_space.get(0, 2) * z,
            to_space.get(1, 0) * x + to_space.get(1, 1) * y + to_space.get(1, 2) * z,
            to_space.get(2, 0) * x + to_space.get(2, 1) * y + to_space.get(2, 2) * z,
        ])?;
        Some(SceneLight {
            direction,
            diffuse: light.diffuse,
            ambient: light.ambient,
            specular: light.specular,
            shininess: light.shininess,
            highlight_brightness: light.highlight_brightness,
        })
    }

    /// The shading factor and highlight of a layer whose coordinates map to
    /// the scene by `to_space`, seen from the front if `front` is true.
    fn shade(&self, to_space: &Mat4, front: bool, eye: Eye) -> (f32, Option<Highlight>) {
        let x_axis = [to_space.get(0, 0), to_space.get(1, 0), to_space.get(2, 0)];
        let y_axis = [to_space.get(0, 1), to_space.get(1, 1), to_space.get(2, 1)];
        let Some(mut normal) = normalize(cross(x_axis, y_axis)) else {
            return (self.ambient, None);
        };
        if !front {
            normal = normal.map(|c| -c);
        }
        let facing = dot(normal, self.direction);
        let highlight = (self.specular > 0.0 && facing > 0.0).then_some(Highlight {
            to_space: *to_space,
            normal,
            light: self.direction,
            eye,
            strength: self.specular,
            shininess: self.shininess,
            brightness: self.highlight_brightness,
        });
        (self.ambient + self.diffuse * facing.max(0.0), highlight)
    }
}

fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn normalize(v: [f32; 3]) -> Option<[f32; 3]> {
    let length = dot(v, v).sqrt();
    (length > 1e-6).then(|| v.map(|c| c / length))
}

/// Multiplies the red, green, and blue components by `factor`. Light does
/// not make a component brighter than SDR white, or than it is unlit if it
/// is brighter than that already (an HDR color).
fn lit(color: Color, factor: f32) -> Color {
    if factor == 1.0 {
        return color;
    }
    let light = |component: f32| (component * factor).min(component.max(1.0));
    Color {
        red: light(color.red),
        green: light(color.green),
        blue: light(color.blue),
        alpha: color.alpha,
    }
}

/// What a layer passes on to its children while walking the tree.
#[derive(Clone, Copy)]
struct Inherited {
    /// From the parent's coordinates to the screen, perspective included.
    to_screen: Mat4,
    /// From the parent's coordinates to the image they are drawn into: the
    /// screen, or the subtree image of the nearest ancestor with an effect
    /// (which may be the parent).
    to_target: Mat4,
    /// From the parent's coordinates to the scene's 3D space, without
    /// perspective, for lighting.
    to_space: Mat4,
    /// Accumulated opacity in the image drawn into.
    opacity: f32,
    light: Option<SceneLight>,
    eye: Eye,
}

/// The layer tree as the viewer currently knows it.
#[derive(Debug, Default)]
pub struct Scene {
    layers: HashMap<u32, Layer>,
    root: Option<u32>,
}

/// The most layers a scene holds, which bounds the memory an app can make
/// the viewer use.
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
    /// accumulated opacity is above 0, and once more after the descendants of
    /// a layer with a subtree effect. A subtree whose accumulated opacity is
    /// 0 is skipped, and so is the subtree of a layer with an effect whose
    /// image cannot be seen: it has no area, or faces away and hides its
    /// back.
    fn walk<'a>(
        &'a self,
        now: f64,
        mut animating: impl FnMut(&Layer),
        mut visit: impl FnMut(Visit<'a>),
    ) {
        enum Step<'a> {
            Enter(u32, Inherited),
            Exit(Placed<'a>),
        }
        let Some(root) = self.root else {
            return;
        };
        // An explicit stack keeps a deep tree from overflowing the call
        // stack.
        let mut stack = vec![Step::Enter(
            root,
            Inherited {
                to_screen: Mat4::IDENTITY,
                to_target: Mat4::IDENTITY,
                to_space: Mat4::IDENTITY,
                opacity: 1.0,
                light: None,
                eye: Eye::Infinite,
            },
        )];
        while let Some(step) = stack.pop() {
            let (id, inherited) = match step {
                Step::Enter(id, inherited) => (id, inherited),
                Step::Exit(placed) => {
                    visit(Visit::EndEffect(placed));
                    continue;
                }
            };
            let layer = &self.layers[&id];
            animating(layer);

            // Clamped: an animation can overshoot.
            let opacity = inherited.opacity
                * displayed(layer.opacity, &layer.opacity_animation, now).clamp(0.0, 1.0);
            if opacity <= 0.0 {
                // Nothing in this subtree can be visible.
                continue;
            }

            let frame = displayed(layer.frame, &layer.frame_animation, now);
            let transform = displayed(layer.transform, &layer.transform_animation, now);
            let local = Mat4::translation(frame.x, frame.y, 0.0).mul(&Mat4::from_transform(
                &transform,
                frame.width,
                frame.height,
            ));
            let to_screen = inherited.to_screen.mul(&local);
            let to_target = inherited.to_target.mul(&local);
            let to_space = inherited.to_space.mul(&local);
            let front = to_screen.shows_front(frame.width, frame.height);
            let shows_content = layer.backface_visible || front;
            let effect = layer.displayed_effect(now);
            if effect.is_some() && (!shows_content || frame.width <= 0.0 || frame.height <= 0.0) {
                continue;
            }
            let corner_radius = displayed(layer.corner_radius, &layer.corner_radius_animation, now)
                .min(frame.width / 2.0)
                .min(frame.height / 2.0)
                .max(0.0);
            let quad = |transform| Quad {
                transform,
                width: frame.width,
                height: frame.height,
                corner_radius,
            };
            // A layer with an effect draws itself and its descendants into
            // its own image, in its own coordinates, starting from full
            // opacity.
            let (drawn, content_opacity, composite) = match effect {
                Some(effect) => (
                    Mat4::IDENTITY,
                    1.0,
                    Some(Composite {
                        quad: quad(to_target),
                        opacity,
                        effect,
                        scale: screen_scale(&to_screen, frame.width, frame.height),
                    }),
                ),
                None => (to_target, opacity, None),
            };
            let (light_factor, highlight) = inherited.light.map_or((1.0, None), |light| {
                light.shade(&to_space, front, inherited.eye)
            });

            let perspective = displayed(
                layer.child_perspective,
                &layer.child_perspective_animation,
                now,
            );
            let (projection, children_eye) = if perspective.0 > 0.0 {
                // The eye is in front of the center of this layer's frame.
                let (cx, cy) = (frame.width / 2.0, frame.height / 2.0);
                let [ex, ey, ez, _] = to_space.apply(cx, cy, perspective.0);
                (
                    Mat4::translation(cx, cy, 0.0)
                        .mul(&Mat4::perspective(perspective.0))
                        .mul(&Mat4::translation(-cx, -cy, 0.0)),
                    Eye::Point([ex, ey, ez]),
                )
            } else {
                (Mat4::IDENTITY, inherited.eye)
            };
            // A light whose direction collapses, halfway through turning
            // around or under a layer scaled to nothing, leaves the light
            // from above, so that its descendants do not flash unlit.
            let children_light = layer
                .displayed_light(now)
                .and_then(|light| SceneLight::new(&light, &to_space))
                .or(inherited.light);
            let placed = Placed {
                id,
                layer,
                quad: quad(to_screen),
                drawn: quad(drawn),
                opacity: content_opacity,
                shows_content,
                light_factor,
                highlight,
                composite,
            };
            if composite.is_some() {
                stack.push(Step::Exit(placed));
            }
            let children = Inherited {
                to_screen: to_screen.mul(&projection),
                to_target: drawn.mul(&projection),
                to_space,
                opacity: content_opacity,
                light: children_light,
                eye: children_eye,
            };
            for &child in layer.children.iter().rev() {
                stack.push(Step::Enter(child, children));
            }
            visit(Visit::Layer(placed));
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
            |visit| {
                let placed = match visit {
                    Visit::Layer(placed) => placed,
                    Visit::EndEffect(placed) => {
                        if let Some(composite) = placed.composite {
                            out.push(DrawCommand::EndOffscreen {
                                quad: composite.quad,
                                opacity: composite.opacity,
                                effect: composite.effect,
                                blend: placed.layer.blend_mode,
                            });
                        }
                        return;
                    }
                };
                let Placed {
                    layer,
                    drawn: quad,
                    opacity,
                    shows_content,
                    light_factor,
                    highlight,
                    composite,
                    ..
                } = placed;
                // A layer with an effect always has an area and shows.
                if !shows_content || quad.width <= 0.0 || quad.height <= 0.0 {
                    return;
                }
                // The shadow goes outside the image of a layer with an
                // effect, where the image itself goes.
                let (shadow_quad, shadow_opacity) =
                    composite.map_or((quad, opacity), |c| (c.quad, c.opacity));
                let shadow = displayed(layer.shadow, &layer.shadow_animation, now);
                if shadow.color.alpha * shadow_opacity > 0.0 {
                    let mut color = shadow.color;
                    color.alpha *= shadow_opacity;
                    out.push(DrawCommand::Shadow {
                        quad: shadow_quad,
                        rect: Rect {
                            x: shadow.offset[0],
                            y: shadow.offset[1],
                            width: quad.width,
                            height: quad.height,
                        },
                        sigma: shadow.radius / 2.0,
                        color,
                        blend: layer.blend_mode,
                    });
                }
                // Inside its own image, a layer's content blends normally:
                // its blend mode applies to the image.
                let blend = match composite {
                    Some(composite) => {
                        out.push(DrawCommand::BeginOffscreen {
                            width: quad.width,
                            height: quad.height,
                            scale: composite.scale,
                        });
                        BlendMode::Normal
                    }
                    None => layer.blend_mode,
                };
                let mut color = displayed(
                    layer.background_color,
                    &layer.background_color_animation,
                    now,
                );
                color.alpha *= opacity;
                if color.alpha > 0.0 {
                    out.push(DrawCommand::Fill {
                        quad,
                        color: lit(color, light_factor),
                        highlight,
                        blend,
                    });
                }
                if let Some(url) = &layer.background_image {
                    let white = Color {
                        red: 1.0,
                        green: 1.0,
                        blue: 1.0,
                        alpha: opacity,
                    };
                    if opacity > 0.0 {
                        out.push(DrawCommand::Image {
                            quad,
                            url: url.clone(),
                            tint: lit(white, light_factor),
                            highlight,
                            blend,
                        });
                    }
                }
                if let Some(gradient) = layer.displayed_gradient(now) {
                    let gradient = gradient.map_colors(|color| {
                        let mut color = lit(color, light_factor);
                        color.alpha *= opacity;
                        color
                    });
                    if gradient.stops().iter().any(|stop| stop.color.alpha > 0.0) {
                        out.push(DrawCommand::Gradient {
                            quad,
                            gradient,
                            highlight,
                            blend,
                        });
                    }
                }
                if let Some(text) = &layer.text {
                    let mut color = lit(
                        displayed(layer.text_color, &layer.text_color_animation, now),
                        light_factor,
                    );
                    color.alpha *= opacity;
                    if color.alpha > 0.0 {
                        out.push(DrawCommand::Text {
                            quad,
                            text: text.clone(),
                            color,
                            highlight,
                            blend,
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
    /// and bottom edges, and not the parts its rounded corners cut off.
    /// Background color does not matter, but a layer that
    /// faces away and hides its back is not hit.
    pub fn hit_test(&self, x: f32, y: f32, now: f64) -> Option<u32> {
        let mut hit = None;
        // The last layer that contains the point is the one drawn on top.
        self.walk(
            now,
            |_| {},
            |visit| {
                let Visit::Layer(placed) = visit else {
                    return;
                };
                if !placed.shows_content {
                    return;
                }
                if let Some((lx, ly)) = placed.quad.transform.unproject(x, y)
                    && placed.quad.contains(lx, ly)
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
            if self.scene.layers.len() >= MAX_LAYERS {
                return Err(Error::TooManyLayers);
            }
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
        let mut ancestors = 0;
        while let Some(id) = ancestor {
            if listed.contains(&id) {
                return Err(Error::Cycle(id));
            }
            if ancestors > MAX_DEPTH {
                return Err(Error::TooDeep(parent));
            }
            ancestors += 1;
            ancestor = self.layer(id)?.parent;
        }

        let previous = std::mem::replace(&mut self.layer_mut(parent)?.children, children.to_vec());
        for id in previous {
            if !listed.contains(&id) {
                self.layer_mut(id)?.parent = None;
            }
        }
        // Children that move here leave their old parents' lists, each list
        // filtered once however many of its children move.
        let mut old_parents = HashSet::new();
        for &child in children {
            let old_parent = self.layer(child)?.parent;
            if old_parent == Some(parent) {
                continue;
            }
            old_parents.extend(old_parent);
            self.layer_mut(child)?.parent = Some(parent);
        }
        for old_parent in old_parents {
            self.layer_mut(old_parent)?
                .children
                .retain(|id| !listed.contains(id));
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
        if to.background_image.is_some() || from.background_image.is_some() {
            return Err(Error::NotAnimatable(op.layer_id, "background_image"));
        }
        if to.backface_visible.is_some() || from.backface_visible.is_some() {
            return Err(Error::NotAnimatable(op.layer_id, "backface_visible"));
        }
        if to.blend_mode.is_some() || from.blend_mode.is_some() {
            return Err(Error::NotAnimatable(op.layer_id, "blend_mode"));
        }
        let easing = op.easing.as_ref().map(CubicBezier::try_from).transpose()?;
        let keyframes = op
            .keyframes
            .iter()
            .map(|keyframe| {
                Ok((
                    keyframe.offset,
                    Properties::from_message(keyframe.values.as_ref())?,
                ))
            })
            .collect::<Result<Vec<(f32, Properties)>, Error>>()?;
        let keyframe_easings = op
            .keyframe_easings
            .iter()
            .map(CubicBezier::try_from)
            .collect::<Result<Vec<_>, _>>()?;
        let mut last_offset = 0.0;
        for (offset, values) in &keyframes {
            // Also rejects offsets that are not finite.
            if !(*offset > last_offset && *offset < 1.0) || values.present() != to.present() {
                return Err(Error::InvalidKeyframes(op.layer_id));
            }
            last_offset = *offset;
        }
        if !keyframe_easings.is_empty() && keyframe_easings.len() != keyframes.len() + 1 {
            return Err(Error::InvalidKeyframes(op.layer_id));
        }
        let offsets: Vec<f32> = keyframes.iter().map(|(offset, _)| *offset).collect();
        let start = now + f64::from(op.delay_ms);
        let duration = f64::from(op.duration_ms);
        let instant = op.delay_ms == 0 && op.duration_ms == 0;
        let repeat = Repeat {
            plays: if op.repeat_forever {
                None
            } else {
                Some(op.repeat_count.saturating_add(1))
            },
            autoreverse: op.autoreverse,
        };
        // With autoreverse the animation ends where it started, so that is
        // the value it leaves.
        let ends_at_start = op.autoreverse && op.duration_ms > 0;

        let layer = self.layer_mut(op.layer_id)?;

        // Builds the animation of one property: it starts from the explicit
        // start value if given, otherwise from what is displayed now, and
        // the layer's own value becomes the value it ends at immediately.
        macro_rules! animate_property {
            ($value:ident, $animation:ident) => {
                if let Some(target) = to.$value {
                    let start_value = from
                        .$value
                        .unwrap_or_else(|| displayed(layer.$value, &layer.$animation, now));
                    let values = keyframes
                        .iter()
                        .map(|(_, values)| values.$value.expect("checked above"))
                        .collect();
                    layer.$value = if ends_at_start { start_value } else { target };
                    layer.$animation = (!instant).then_some(Animation {
                        from: start_value,
                        to: target,
                        timeline: make_timeline(&offsets, values, &keyframe_easings),
                        start,
                        duration,
                        easing,
                        repeat,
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
        animate_property!(shadow, shadow_animation);
        animate_property!(corner_radius, corner_radius_animation);
        if let Some(target) = to.child_light {
            // Lights animate only between two lights.
            let start_value = match from.child_light {
                Some(explicit) => explicit,
                None => layer.displayed_light(now),
            };
            let (Some(start_value), Some(target)) = (start_value, target) else {
                return Err(Error::AnimatedMissingLight(op.layer_id));
            };
            let values = keyframes
                .iter()
                .map(|(_, values)| values.child_light.flatten())
                .collect::<Option<Vec<_>>>()
                .ok_or(Error::AnimatedMissingLight(op.layer_id))?;
            layer.child_light = Some(if ends_at_start { start_value } else { target });
            layer.child_light_animation = (!instant).then_some(Animation {
                from: start_value,
                to: target,
                timeline: make_timeline(&offsets, values, &keyframe_easings),
                start,
                duration,
                easing,
                repeat,
            });
        }
        if let Some(target) = to.background_gradient {
            // Gradients animate only between two of the same kind.
            let start_value = match from.background_gradient {
                Some(explicit) => explicit,
                None => layer.displayed_gradient(now),
            };
            let (Some(start_value), Some(target)) = (start_value, target) else {
                return Err(Error::AnimatedGradientMismatch(op.layer_id));
            };
            if !start_value.matches(&target) {
                return Err(Error::AnimatedGradientMismatch(op.layer_id));
            }
            let values = keyframes
                .iter()
                .map(|(_, values)| values.background_gradient.flatten())
                .collect::<Option<Vec<_>>>()
                .filter(|values| values.iter().all(|value| value.matches(&target)))
                .ok_or(Error::AnimatedGradientMismatch(op.layer_id))?;
            layer.background_gradient = Some(if ends_at_start { start_value } else { target });
            layer.background_gradient_animation = (!instant).then_some(Animation {
                from: start_value,
                to: target,
                timeline: make_timeline(&offsets, values, &keyframe_easings),
                start,
                duration,
                easing,
                repeat,
            });
        }
        if let Some(target) = to.subtree_effect {
            // Effects animate only between two of the same kind.
            let start_value = match from.subtree_effect {
                Some(explicit) => explicit,
                None => layer.displayed_effect(now),
            };
            let (Some(start_value), Some(target)) = (start_value, target) else {
                return Err(Error::AnimatedEffectMismatch(op.layer_id));
            };
            if !start_value.matches(&target) {
                return Err(Error::AnimatedEffectMismatch(op.layer_id));
            }
            let values = keyframes
                .iter()
                .map(|(_, values)| values.subtree_effect.flatten())
                .collect::<Option<Vec<_>>>()
                .filter(|values| values.iter().all(|value| value.matches(&target)))
                .ok_or(Error::AnimatedEffectMismatch(op.layer_id))?;
            layer.subtree_effect = Some(if ends_at_start { start_value } else { target });
            layer.subtree_effect_animation = (!instant).then_some(Animation {
                from: start_value,
                to: target,
                timeline: make_timeline(&offsets, values, &keyframe_easings),
                start,
                duration,
                easing,
                repeat,
            });
        }
        Ok(())
    }
}

/// The timeline of one property, from its value at each keyframe, or `None`
/// for an animation without keyframes.
fn make_timeline<T>(
    offsets: &[f32],
    values: Vec<T>,
    easings: &[CubicBezier],
) -> Option<Rc<Timeline<T>>> {
    (!values.is_empty()).then(|| {
        Rc::new(Timeline {
            keyframes: offsets.iter().copied().zip(values).collect(),
            easings: easings.to_vec(),
        })
    })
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
                ..Default::default()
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
                DrawCommand::Fill { quad, color, .. } => Some((screen_rect(&quad), color)),
                _ => None,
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
    fn rejects_children_set_on_a_layer_with_too_many_ancestors() {
        let empty = |id| set_layer(id, rect(0.0, 0.0, 1.0, 1.0), None);
        let parent_of_next = |id: u32| set_layer(id, rect(0.0, 0.0, 1.0, 1.0), Some(vec![id + 1]));
        // A chain from the top down: layer n has n - 1 ancestors when its
        // children are set, and layer MAX_DEPTH + 1 has the most allowed.
        let last = MAX_DEPTH as u32 + 1;
        let mut ops: Vec<_> = (1..=last + 2).map(empty).collect();
        ops.extend((1..=last).map(parent_of_next));
        Scene::new().apply(&tx(ops.clone()), 0.0).unwrap();
        ops.push(parent_of_next(last + 1));
        assert_eq!(
            Scene::new().apply(&tx(ops), 0.0),
            Err(Error::TooDeep(last + 1))
        );
    }

    #[test]
    fn rejects_layers_beyond_the_most_a_scene_holds() {
        let empty = |id| set_layer(id, rect(0.0, 0.0, 1.0, 1.0), None);
        let mut scene = Scene::new();
        let full: Vec<_> = (1..=MAX_LAYERS as u32).map(empty).collect();
        scene.apply(&tx(full), 0.0).unwrap();
        // Setting a layer that exists is still fine.
        scene.apply(&tx(vec![empty(1)]), 0.0).unwrap();
        assert_eq!(
            scene.apply(&tx(vec![empty(MAX_LAYERS as u32 + 1)]), 0.0),
            Err(Error::TooManyLayers)
        );
    }

    #[test]
    fn an_overshooting_opacity_is_drawn_at_most_opaque() {
        let mut scene = small_tree();
        let mut overshoot = animate_opacity(2, Some(0.5), 1.0, 1000);
        if let Some(Kind::Animate(animate)) = &mut overshoot.kind {
            animate.easing = Some(v1::CubicBezier {
                x1: 0.5,
                y1: 100.0,
                x2: 0.5,
                y2: 1.0,
            });
        }
        scene.apply(&tx(vec![overshoot]), 0.0).unwrap();
        let mut out = Vec::new();
        scene.draw(500.0, &mut out);
        let alphas: Vec<f32> = out
            .iter()
            .filter_map(|command| match command {
                DrawCommand::Fill { color, .. } => Some(color.alpha),
                _ => None,
            })
            .collect();
        assert!(!alphas.is_empty());
        assert!(
            alphas.iter().all(|alpha| (0.0..=1.0).contains(alpha)),
            "{alphas:?}"
        );
    }

    #[test]
    fn a_listed_child_moves_from_its_old_parent() {
        let mut scene = small_tree();
        scene
            .apply(
                &tx(vec![
                    set_layer(4, rect(0.0, 0.0, 1.0, 1.0), None),
                    set_layer(5, rect(0.0, 0.0, 1.0, 1.0), None),
                    set_layer(1, rect(10.0, 10.0, 100.0, 100.0), Some(vec![2, 4, 3, 5])),
                    set_layer(6, rect(0.0, 0.0, 1.0, 1.0), Some(vec![5, 2, 3])),
                ]),
                0.0,
            )
            .unwrap();
        assert_eq!(scene.layers[&1].children, [4]);
        assert_eq!(scene.layers[&6].children, [5, 2, 3]);
        for id in [2, 3, 5] {
            assert_eq!(scene.layers[&id].parent, Some(6));
        }
        assert_eq!(scene.layers[&4].parent, Some(1));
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
                ..Default::default()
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
                DrawCommand::Text {
                    quad, text, color, ..
                } => Some((screen_rect(&quad), text.content.clone(), color)),
                _ => None,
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

    fn command_quad(command: &DrawCommand) -> Option<Quad> {
        command.clone().quad_mut().map(|quad| *quad)
    }

    fn image(url: &str) -> Option<v1::Image> {
        Some(v1::Image {
            url: url.to_owned(),
        })
    }

    #[test]
    fn a_background_image_is_drawn_between_the_color_and_the_gradient() {
        let mut scene = small_tree();
        let props = v1::LayerProperties {
            opacity: Some(0.5),
            background_color: Some(v1::Color {
                red: 1.0,
                green: 0.0,
                blue: 0.0,
                alpha: 1.0,
            }),
            background_image: image("/images/sky.jpg?v=2"),
            background_gradient: Some(v1::Gradient {
                shape: Some(v1::gradient::Shape::Linear(v1::LinearGradient::default())),
                stops: vec![v1::GradientStop {
                    position: 0.0,
                    color: Some(v1::Color {
                        red: 0.0,
                        green: 0.0,
                        blue: 0.0,
                        alpha: 0.5,
                    }),
                }],
            }),
            ..Default::default()
        };
        scene.apply(&tx(vec![set_props(1, props)]), 0.0).unwrap();
        let mut out = Vec::new();
        scene.draw(0.0, &mut out);
        let own: Vec<_> = out
            .iter()
            .filter(|command| command_quad(command).is_some_and(|quad| quad.width == 100.0))
            .collect();
        assert!(matches!(own[0], DrawCommand::Fill { .. }));
        let DrawCommand::Image { url, tint, .. } = own[1] else {
            panic!("expected an image, got {:?}", own[1]);
        };
        assert_eq!(&**url, "/images/sky.jpg?v=2");
        // White, with the layer's opacity.
        assert_eq!((tint.red, tint.alpha), (1.0, 0.5));
        assert!(matches!(own[2], DrawCommand::Gradient { .. }));

        // An empty path removes it.
        let props = v1::LayerProperties {
            background_image: image(""),
            ..Default::default()
        };
        scene.apply(&tx(vec![set_props(1, props)]), 0.0).unwrap();
        out.clear();
        scene.draw(0.0, &mut out);
        assert!(!out.iter().any(|c| matches!(c, DrawCommand::Image { .. })));
    }

    #[test]
    fn image_paths_stay_on_the_sessions_origin() {
        let long = format!("/{}", "a".repeat(crate::value::MAX_IMAGE_URL_BYTES));
        for url in [
            "https://tracker.example/pixel.png",
            "//tracker.example/pixel.png",
            "images/a.png",
            "/a b.png",
            "/a\\b.png",
            "/caf\u{e9}.png",
            "/a\n.png",
            &long,
        ] {
            let mut scene = small_tree();
            let props = v1::LayerProperties {
                background_image: image(url),
                ..Default::default()
            };
            assert_eq!(
                scene.apply(&tx(vec![set_props(1, props)]), 0.0),
                Err(Error::InvalidImageUrl),
                "{url}"
            );
        }
    }

    #[test]
    fn rejects_animated_images() {
        let mut scene = small_tree();
        let op = v1::Operation {
            kind: Some(Kind::Animate(v1::Animate {
                layer_id: 1,
                to: Some(v1::LayerProperties {
                    background_image: image("/a.png"),
                    ..Default::default()
                }),
                ..Default::default()
            })),
        };
        assert_eq!(
            scene.apply(&tx(vec![op]), 0.0),
            Err(Error::NotAnimatable(1, "background_image"))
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

    fn light(x: f32, y: f32, z: f32) -> v1::Light {
        v1::Light {
            direction_x: x,
            direction_y: y,
            direction_z: z,
            ..Default::default()
        }
    }

    /// The red component of each fill drawn at `now`; layers are red.
    fn reds(scene: &Scene, now: f64) -> Vec<f32> {
        let mut out = Vec::new();
        scene.draw(now, &mut out);
        out.iter()
            .filter_map(|command| match command {
                DrawCommand::Fill { color, .. } => Some(color.red),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn shadow_is_drawn_beneath_the_background() {
        let mut scene = small_tree();
        let shadow = v1::LayerProperties {
            shadow: Some(v1::Shadow {
                color: Some(red()),
                offset_x: 3.0,
                offset_y: 4.0,
                radius: 10.0,
            }),
            ..Default::default()
        };
        scene.apply(&tx(vec![set_props(2, shadow)]), 0.0).unwrap();
        let mut out = Vec::new();
        scene.draw(0.0, &mut out);
        assert!(matches!(out[1], DrawCommand::Shadow { .. }));
        assert!(matches!(out[2], DrawCommand::Fill { .. }));
        let DrawCommand::Shadow { rect, sigma, .. } = out[1].clone() else {
            unreachable!();
        };
        assert_eq!((rect.x, rect.y, rect.width, sigma), (3.0, 4.0, 5.0, 5.0));
    }

    #[test]
    fn light_shades_layers_by_their_angle() {
        let mut scene = small_tree();
        // Straight at the layers: their colors stay the same.
        let lit = v1::LayerProperties {
            child_light: Some(light(0.0, 0.0, 1.0)),
            ..Default::default()
        };
        scene.apply(&tx(vec![set_props(1, lit)]), 0.0).unwrap();
        // The root holds the light but is not lit by it.
        assert_eq!(reds(&scene, 0.0), vec![1.0, 1.0, 1.0]);

        // Turned 60 degrees away from the light, a layer gets half the
        // diffuse light: 0.5 + 0.5 * cos 60.
        let turned = v1::LayerProperties {
            transform: Some(rotate_y(60.0)),
            ..Default::default()
        };
        scene.apply(&tx(vec![set_props(3, turned)]), 0.0).unwrap();
        let red = reds(&scene, 0.0)[2];
        assert!((red - 0.75).abs() < 1e-4, "{red}");

        // Seen from behind, the visible side is lit the same way.
        let flipped = v1::LayerProperties {
            transform: Some(rotate_y(180.0)),
            ..Default::default()
        };
        scene.apply(&tx(vec![set_props(3, flipped)]), 0.0).unwrap();
        assert!((reds(&scene, 0.0)[2] - 1.0).abs() < 1e-4);
    }

    #[test]
    fn light_reaches_descendants_until_replaced() {
        let mut scene = small_tree();
        scene
            .apply(
                &tx(vec![
                    set_layer(4, rect(0.0, 0.0, 2.0, 2.0), None),
                    set_layer(2, rect(1.0, 1.0, 5.0, 5.0), Some(vec![4])),
                    // From the side: layers facing the viewer get only the
                    // ambient half.
                    set_props(
                        1,
                        v1::LayerProperties {
                            child_light: Some(light(1.0, 0.0, 0.0)),
                            ..Default::default()
                        },
                    ),
                ]),
                0.0,
            )
            .unwrap();
        // Fills: 1, 2, 4 (grandchild), 3.
        assert_eq!(reds(&scene, 0.0), vec![1.0, 0.5, 0.5, 0.5]);

        let own_light = v1::LayerProperties {
            child_light: Some(light(0.0, 0.0, 1.0)),
            ..Default::default()
        };
        scene
            .apply(&tx(vec![set_props(2, own_light)]), 0.0)
            .unwrap();
        assert_eq!(reds(&scene, 0.0), vec![1.0, 0.5, 1.0, 0.5]);
    }

    #[test]
    fn a_light_whose_direction_collapses_leaves_the_light_from_above() {
        let mut scene = small_tree();
        let turning = v1::Animate {
            layer_id: 2,
            from: Some(v1::LayerProperties {
                child_light: Some(light(0.0, 0.0, 1.0)),
                ..Default::default()
            }),
            to: Some(v1::LayerProperties {
                child_light: Some(light(0.0, 0.0, -1.0)),
                ..Default::default()
            }),
            duration_ms: 100,
            ..Default::default()
        };
        scene
            .apply(
                &tx(vec![
                    set_layer(4, rect(0.0, 0.0, 2.0, 2.0), None),
                    set_layer(2, rect(1.0, 1.0, 5.0, 5.0), Some(vec![4])),
                    // From the side: the ambient half.
                    set_props(
                        1,
                        v1::LayerProperties {
                            child_light: Some(light(1.0, 0.0, 0.0)),
                            ..Default::default()
                        },
                    ),
                    v1::Operation {
                        kind: Some(Kind::Animate(turning)),
                    },
                ]),
                0.0,
            )
            .unwrap();
        // Fills: 1, 2, 4 (grandchild), 3. At the start layer 2's light
        // shines straight at layer 4; halfway its direction is all zeros,
        // and layer 4 is lit from above, from the side.
        assert_eq!(reds(&scene, 0.0), vec![1.0, 0.5, 1.0, 0.5]);
        assert_eq!(reds(&scene, 50.0), vec![1.0, 0.5, 0.5, 0.5]);
    }

    #[test]
    fn light_turns_with_the_layer_that_holds_it() {
        // The root is turned 30 degrees and its light shines straight at it
        // in its own coordinates. Its children lie in its plane, so they face
        // the light exactly and keep their colors. A light fixed to the
        // screen instead would give them 0.5 + 0.5 * cos 30.
        let mut scene = small_tree();
        let props = v1::LayerProperties {
            child_light: Some(light(0.0, 0.0, 1.0)),
            transform: Some(rotate_y(30.0)),
            ..Default::default()
        };
        scene.apply(&tx(vec![set_props(1, props)]), 0.0).unwrap();
        let reds = reds(&scene, 0.0);
        assert!((reds[1] - 1.0).abs() < 1e-4, "{reds:?}");
        assert!((reds[2] - 1.0).abs() < 1e-4, "{reds:?}");
    }

    #[test]
    fn light_animates_only_between_lights() {
        let mut scene = small_tree();
        let animate = |to: v1::Light| v1::Operation {
            kind: Some(Kind::Animate(v1::Animate {
                layer_id: 1,
                to: Some(v1::LayerProperties {
                    child_light: Some(to),
                    ..Default::default()
                }),
                duration_ms: 100,
                ..Default::default()
            })),
        };
        assert_eq!(
            scene.apply(&tx(vec![animate(light(0.0, 0.0, 1.0))]), 0.0),
            Err(Error::AnimatedMissingLight(1))
        );
        let set = set_props(
            1,
            v1::LayerProperties {
                child_light: Some(light(1.0, 0.0, 0.0)),
                ..Default::default()
            },
        );
        scene
            .apply(&tx(vec![set, animate(light(0.0, 0.0, 1.0))]), 0.0)
            .unwrap();
        let mut out = Vec::new();
        assert!(scene.draw(50.0, &mut out));
        let red = reds(&scene, 50.0)[1];
        assert!(red > 0.5 && red < 1.0, "{red}");
    }

    /// The highlight of each fill drawn at `now`.
    fn highlights(scene: &Scene, now: f64) -> Vec<Option<Highlight>> {
        let mut out = Vec::new();
        scene.draw(now, &mut out);
        out.iter()
            .filter_map(|command| match command {
                DrawCommand::Fill { highlight, .. } => Some(*highlight),
                _ => None,
            })
            .collect()
    }

    fn glossy(x: f32, y: f32, z: f32) -> v1::Light {
        v1::Light {
            specular: Some(0.8),
            shininess: Some(20.0),
            ..light(x, y, z)
        }
    }

    #[test]
    fn highlight_needs_specular() {
        let mut scene = small_tree();
        let props = v1::LayerProperties {
            child_light: Some(light(0.0, 0.0, 1.0)),
            ..Default::default()
        };
        scene.apply(&tx(vec![set_props(1, props)]), 0.0).unwrap();
        assert_eq!(highlights(&scene, 0.0), vec![None, None, None]);
    }

    #[test]
    fn highlight_without_perspective_is_even() {
        let mut scene = small_tree();
        let props = v1::LayerProperties {
            child_light: Some(glossy(0.0, 0.0, 1.0)),
            ..Default::default()
        };
        scene.apply(&tx(vec![set_props(1, props)]), 0.0).unwrap();
        let highlight = highlights(&scene, 0.0)[1].expect("lit");
        assert_eq!(highlight.eye, Eye::Infinite);
        // The light, the normal, and the direction to the eye all coincide.
        assert!((highlight.at(0.0, 0.0) - 0.8).abs() < 1e-5);
        assert!((highlight.at(5.0, 5.0) - 0.8).abs() < 1e-5);
    }

    #[test]
    fn highlight_peaks_under_the_eye() {
        let mut scene = small_tree();
        let props = v1::LayerProperties {
            child_perspective: Some(100.0),
            child_light: Some(glossy(0.0, 0.0, 1.0)),
            ..Default::default()
        };
        scene
            .apply(
                &tx(vec![
                    set_props(1, props),
                    set_layer(2, rect(0.0, 0.0, 100.0, 100.0), None),
                ]),
                0.0,
            )
            .unwrap();
        let highlight = highlights(&scene, 0.0)[1].expect("lit");
        // The eye is 100 in front of the center of the root, which is at
        // (10, 10) on the screen.
        assert_eq!(highlight.eye, Eye::Point([60.0, 60.0, 100.0]));
        let center = highlight.at(50.0, 50.0);
        let corner = highlight.at(0.0, 0.0);
        assert!((center - 0.8).abs() < 1e-5, "{center}");
        assert!(corner < 0.5 * center, "{corner} {center}");
    }

    #[test]
    fn highlight_needs_the_layer_to_face_the_light() {
        let mut scene = small_tree();
        let props = v1::LayerProperties {
            child_light: Some(glossy(0.0, 0.0, 1.0)),
            ..Default::default()
        };
        let turned = v1::LayerProperties {
            transform: Some(rotate_y(120.0)),
            backface_visible: Some(true),
            ..Default::default()
        };
        let away = v1::LayerProperties {
            child_light: Some(glossy(1.0, 0.0, 0.0)),
            ..Default::default()
        };
        // Seen from behind, the back faces the light that shines from the
        // front: it is lit.
        scene
            .apply(&tx(vec![set_props(1, props), set_props(2, turned)]), 0.0)
            .unwrap();
        assert!(highlights(&scene, 0.0)[1].is_some());
        // A light along the layer's plane does not reach its face.
        scene.apply(&tx(vec![set_props(1, away)]), 0.0).unwrap();
        assert_eq!(highlights(&scene, 0.0)[2], None);
    }

    fn rounded(radius: f32) -> v1::LayerProperties {
        v1::LayerProperties {
            corner_radius: Some(radius),
            ..Default::default()
        }
    }

    #[test]
    fn rounded_corners_are_not_hit() {
        let mut scene = small_tree();
        // The root is 100 by 100 at (10, 10) with children near its top-left
        // corner; move them away so that they do not cover it.
        scene
            .apply(
                &tx(vec![
                    set_props(1, rounded(20.0)),
                    set_layer(2, rect(50.0, 50.0, 5.0, 5.0), None),
                    set_layer(3, rect(60.0, 60.0, 5.0, 5.0), None),
                ]),
                0.0,
            )
            .unwrap();
        // Just inside the corner of the frame, but outside the arc.
        assert_eq!(scene.hit_test(12.0, 12.0, 0.0), None);
        // On the diagonal, inside the arc: the arc's center is at (30, 30)
        // on the screen, so (17, 17) is about 18.4 from it.
        assert_eq!(scene.hit_test(17.0, 17.0, 0.0), Some(1));
        // Along the straight part of an edge.
        assert_eq!(scene.hit_test(60.0, 10.0, 0.0), Some(1));
    }

    #[test]
    fn corner_radius_is_limited_to_half_the_shorter_side() {
        let mut scene = small_tree();
        scene
            .apply(&tx(vec![set_props(2, rounded(100.0))]), 0.0)
            .unwrap();
        let mut out = Vec::new();
        scene.draw(0.0, &mut out);
        let DrawCommand::Fill { quad, .. } = &out[1] else {
            panic!("{out:?}");
        };
        assert_eq!(quad.corner_radius, 2.5);
        assert_eq!(
            scene.apply(&tx(vec![set_props(2, rounded(-1.0))]), 0.0),
            Err(Error::OutOfRange("corner_radius"))
        );
    }

    #[test]
    fn rejects_numbers_beyond_the_largest_magnitude() {
        let mut scene = small_tree();
        let far = crate::MAX_MAGNITUDE * 2.0;
        assert_eq!(
            scene.apply(&tx(vec![set_layer(2, rect(far, 0.0, 1.0, 1.0), None)]), 0.0),
            Err(Error::OutOfRange("x"))
        );
        assert_eq!(
            scene.apply(&tx(vec![set_layer(2, rect(0.0, 0.0, far, 1.0), None)]), 0.0),
            Err(Error::OutOfRange("width"))
        );
        // The largest is allowed.
        let largest = crate::MAX_MAGNITUDE;
        scene
            .apply(
                &tx(vec![set_layer(2, rect(-largest, 0.0, largest, 1.0), None)]),
                0.0,
            )
            .unwrap();
    }

    #[test]
    fn corner_radius_animates() {
        let mut scene = small_tree();
        let animate = v1::Operation {
            kind: Some(Kind::Animate(v1::Animate {
                layer_id: 1,
                to: Some(rounded(40.0)),
                duration_ms: 100,
                ..Default::default()
            })),
        };
        scene.apply(&tx(vec![animate]), 0.0).unwrap();
        let mut out = Vec::new();
        assert!(scene.draw(50.0, &mut out));
        let DrawCommand::Fill { quad, .. } = &out[0] else {
            panic!("{out:?}");
        };
        assert!(quad.corner_radius > 0.0 && quad.corner_radius < 40.0);
    }

    fn radial(stops: &[(f32, f32)]) -> v1::LayerProperties {
        v1::LayerProperties {
            background_gradient: Some(v1::Gradient {
                shape: Some(v1::gradient::Shape::Radial(v1::RadialGradient {
                    center_x: 0.5,
                    center_y: 0.5,
                    radius_x: 0.5,
                    radius_y: 0.5,
                })),
                stops: stops
                    .iter()
                    .map(|&(position, alpha)| v1::GradientStop {
                        position,
                        color: Some(v1::Color {
                            red: 1.0,
                            green: 0.5,
                            blue: 0.0,
                            alpha,
                        }),
                    })
                    .collect(),
            }),
            ..Default::default()
        }
    }

    fn gradients(scene: &Scene, now: f64) -> Vec<(Gradient, BlendMode)> {
        let mut out = Vec::new();
        scene.draw(now, &mut out);
        out.into_iter()
            .filter_map(|command| match command {
                DrawCommand::Gradient {
                    gradient, blend, ..
                } => Some((gradient, blend)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn gradient_is_drawn_over_the_background_with_opacity() {
        let mut scene = small_tree();
        let mut props = radial(&[(0.0, 1.0), (1.0, 0.0)]);
        props.opacity = Some(0.5);
        props.blend_mode = Some(v1::BlendMode::Add as i32);
        scene.apply(&tx(vec![set_props(2, props)]), 0.0).unwrap();
        let mut out = Vec::new();
        scene.draw(0.0, &mut out);
        let kinds: Vec<_> = out
            .iter()
            .map(|command| match command {
                DrawCommand::Fill { .. } => "fill",
                DrawCommand::Gradient { .. } => "gradient",
                _ => "other",
            })
            .collect();
        // Layer 2's background, then its gradient, then layer 3.
        assert_eq!(kinds, ["fill", "fill", "gradient", "fill"]);
        let [(gradient, blend)] = gradients(&scene, 0.0)[..] else {
            panic!();
        };
        assert_eq!(blend, BlendMode::Add);
        assert_eq!(gradient.stops()[0].color.alpha, 0.5);
        assert_eq!(gradient.stops().len(), 2);

        // A gradient without stops removes it.
        scene
            .apply(&tx(vec![set_props(2, radial(&[]))]), 0.0)
            .unwrap();
        assert!(gradients(&scene, 0.0).is_empty());
    }

    #[test]
    fn invalid_gradients_are_rejected() {
        let mut scene = small_tree();
        let mut reject = |props, error| {
            assert_eq!(scene.apply(&tx(vec![set_props(2, props)]), 0.0), Err(error));
        };
        reject(
            radial(&[(0.0, 1.0); 9]),
            Error::OutOfRange("gradient stops"),
        );
        reject(
            radial(&[(0.6, 1.0), (0.4, 1.0)]),
            Error::OutOfRange("gradient stop position"),
        );
        reject(
            radial(&[(1.5, 1.0)]),
            Error::OutOfRange("gradient stop position"),
        );
        let mut no_shape = radial(&[(0.0, 1.0)]);
        no_shape.background_gradient.as_mut().unwrap().shape = None;
        reject(no_shape, Error::OutOfRange("gradient shape"));
    }

    fn animate_props(id: u32, to: v1::LayerProperties, animate: v1::Animate) -> v1::Operation {
        v1::Operation {
            kind: Some(Kind::Animate(v1::Animate {
                layer_id: id,
                to: Some(to),
                duration_ms: 100,
                ..animate
            })),
        }
    }

    #[test]
    fn gradients_animate_only_between_matching_gradients() {
        let mut scene = small_tree();
        scene
            .apply(
                &tx(vec![set_props(2, radial(&[(0.0, 1.0), (1.0, 0.0)]))]),
                0.0,
            )
            .unwrap();
        let fade = animate_props(2, radial(&[(0.0, 0.0), (1.0, 0.0)]), Default::default());
        scene.apply(&tx(vec![fade]), 0.0).unwrap();
        let [(gradient, _)] = gradients(&scene, 50.0)[..] else {
            panic!();
        };
        assert_eq!(gradient.stops()[0].color.alpha, 0.5);

        let more_stops = animate_props(2, radial(&[(0.0, 1.0); 3]), Default::default());
        assert_eq!(
            scene.apply(&tx(vec![more_stops]), 0.0),
            Err(Error::AnimatedGradientMismatch(2))
        );
        let from_none = animate_props(3, radial(&[(0.0, 1.0)]), Default::default());
        assert_eq!(
            scene.apply(&tx(vec![from_none]), 0.0),
            Err(Error::AnimatedGradientMismatch(3))
        );
    }

    #[test]
    fn blend_mode_cannot_be_animated() {
        let mut scene = small_tree();
        let animate = animate_props(
            2,
            v1::LayerProperties {
                blend_mode: Some(v1::BlendMode::Add as i32),
                ..Default::default()
            },
            Default::default(),
        );
        assert_eq!(
            scene.apply(&tx(vec![animate]), 0.0),
            Err(Error::NotAnimatable(2, "blend_mode"))
        );
    }

    fn opacity(value: f32) -> v1::LayerProperties {
        v1::LayerProperties {
            opacity: Some(value),
            ..Default::default()
        }
    }

    #[test]
    fn autoreverse_ends_at_the_start_value() {
        let mut scene = small_tree();
        let breathe = animate_props(
            2,
            opacity(0.0),
            v1::Animate {
                repeat_count: 1,
                autoreverse: true,
                ..Default::default()
            },
        );
        scene.apply(&tx(vec![breathe]), 0.0).unwrap();
        // Two plays, there and back, take 400 ms.
        let alpha = |scene: &Scene, now| draw(scene, now)[1].1.alpha;
        assert_eq!(alpha(&scene, 50.0), 0.5);
        assert_eq!(alpha(&scene, 150.0), 0.5);
        assert_eq!(alpha(&scene, 250.0), 0.5);
        assert!(scene.draw(399.0, &mut Vec::new()));
        assert!(!scene.draw(400.0, &mut Vec::new()));
        assert_eq!(alpha(&scene, 400.0), 1.0, "back where it started");
    }

    #[test]
    fn an_animation_repeating_forever_keeps_the_scene_animating() {
        let mut scene = small_tree();
        let pulse = animate_props(
            2,
            opacity(0.0),
            v1::Animate {
                repeat_forever: true,
                ..Default::default()
            },
        );
        scene.apply(&tx(vec![pulse]), 0.0).unwrap();
        let mut out = Vec::new();
        assert!(scene.draw(1e9 + 50.0, &mut out));
        assert_eq!(draw(&scene, 1e9 + 50.0)[1].1.alpha, 0.5);
        // Setting the property stops it.
        scene
            .apply(&tx(vec![set_props(2, opacity(1.0))]), 0.0)
            .unwrap();
        assert!(!scene.draw(1e9, &mut out));
    }

    #[test]
    fn light_brightens_up_to_sdr_white_but_keeps_hdr_colors() {
        let color = |red, green| Color {
            red,
            green,
            blue: 0.5,
            alpha: 1.0,
        };
        let brightened = lit(color(0.9, 3.0), 1.5);
        assert_eq!((brightened.red, brightened.green), (1.0, 3.0));
        assert_eq!(brightened.blue, 0.75);
        let dimmed = lit(color(0.9, 3.0), 0.5);
        assert_eq!((dimmed.red, dimmed.green), (0.45, 1.5));
    }

    fn lens(strength: f32) -> v1::SubtreeEffect {
        v1::SubtreeEffect {
            kind: Some(v1::subtree_effect::Kind::Lens(v1::LensEffect {
                strength,
                ..Default::default()
            })),
        }
    }

    fn with_lens(strength: f32) -> v1::LayerProperties {
        v1::LayerProperties {
            subtree_effect: Some(lens(strength)),
            ..Default::default()
        }
    }

    /// The draw commands as short descriptions: fills by their position in
    /// the image they are drawn into and their alpha, and the offscreen
    /// ranges.
    fn outline(scene: &Scene, now: f64) -> Vec<String> {
        let mut out = Vec::new();
        scene.draw(now, &mut out);
        out.into_iter()
            .filter_map(|command| match command {
                DrawCommand::Fill { quad, color, .. } => {
                    let r = screen_rect(&quad);
                    Some(format!("fill {},{} {}", r.x, r.y, color.alpha))
                }
                DrawCommand::BeginOffscreen {
                    width,
                    height,
                    scale,
                } => Some(format!("begin {width}x{height} at {scale}")),
                DrawCommand::EndOffscreen {
                    quad,
                    opacity,
                    effect: SubtreeEffect::Lens(lens),
                    ..
                } => {
                    let r = screen_rect(&quad);
                    Some(format!(
                        "end {},{} {opacity} lens {}",
                        r.x, r.y, lens.strength
                    ))
                }
                _ => None,
            })
            .collect()
    }

    #[test]
    fn an_effect_draws_its_subtree_offscreen_in_its_own_coordinates() {
        let mut scene = small_tree();
        scene
            .apply(
                &tx(vec![set_props(
                    1,
                    v1::LayerProperties {
                        opacity: Some(0.5),
                        ..with_lens(0.25)
                    },
                )]),
                0.0,
            )
            .unwrap();
        assert_eq!(
            outline(&scene, 0.0),
            [
                "begin 100x100 at 1",
                // The layer itself and its children, at full opacity.
                "fill 0,0 1",
                "fill 1,1 1",
                "fill 2,2 1",
                // The image goes where the layer is, with its opacity.
                "end 10,10 0.5 lens 0.25",
            ]
        );
        // Presses still hit the layers where they are without the effect.
        assert_eq!(scene.hit_test(11.5, 11.5, 0.0), Some(2));
        assert_eq!(scene.hit_test(12.5, 12.5, 0.0), Some(3));
    }

    #[test]
    fn flattening_places_what_an_image_holds_on_screen() {
        let mut scene = small_tree();
        scene
            .apply(
                &tx(vec![
                    set_props(1, with_lens(0.25)),
                    set_props(3, with_lens(0.5)),
                ]),
                0.0,
            )
            .unwrap();
        let mut out = Vec::new();
        scene.draw(0.0, &mut out);
        let flat: Vec<Rect> = DrawCommand::flatten_offscreen(&out)
            .iter()
            .filter_map(|command| match command {
                DrawCommand::Fill { quad, .. } => Some(screen_rect(quad)),
                _ => None,
            })
            .collect();
        assert_eq!(
            flat,
            draw(&small_tree(), 0.0)
                .into_iter()
                .map(|(rect, _)| rect)
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn effects_nest() {
        let mut scene = small_tree();
        scene
            .apply(
                &tx(vec![
                    set_props(1, with_lens(0.25)),
                    set_props(3, with_lens(0.5)),
                ]),
                0.0,
            )
            .unwrap();
        assert_eq!(
            outline(&scene, 0.0),
            [
                "begin 100x100 at 1",
                "fill 0,0 1",
                "fill 1,1 1",
                "begin 5x5 at 1",
                "fill 0,0 1",
                "end 2,2 1 lens 0.5",
                "end 10,10 1 lens 0.25",
            ]
        );
    }

    #[test]
    fn an_image_is_as_sharp_as_the_layer_on_screen() {
        let mut scene = small_tree();
        scene
            .apply(
                &tx(vec![set_props(
                    3,
                    v1::LayerProperties {
                        transform: Some(v1::Transform {
                            scale_x: Some(3.0),
                            scale_y: Some(2.0),
                            ..Default::default()
                        }),
                        ..with_lens(0.25)
                    },
                )]),
                0.0,
            )
            .unwrap();
        let mut out = Vec::new();
        scene.draw(0.0, &mut out);
        let scales: Vec<f32> = out
            .iter()
            .filter_map(|command| match command {
                DrawCommand::BeginOffscreen { scale, .. } => Some(*scale),
                _ => None,
            })
            .collect();
        // The larger of the two scales.
        assert_eq!(scales, [3.0]);
    }

    #[test]
    fn an_effect_with_no_area_hides_its_subtree() {
        let mut scene = small_tree();
        let no_area = rect(10.0, 10.0, 0.0, 100.0);
        // Without an effect, a parent with no area still has visible
        // children: layer 3 covers (12, 12) to (17, 17).
        scene
            .apply(&tx(vec![set_props(1, frame_only(no_area))]), 0.0)
            .unwrap();
        assert_eq!(scene.hit_test(13.0, 13.0, 0.0), Some(3));
        scene
            .apply(
                &tx(vec![set_props(
                    1,
                    v1::LayerProperties {
                        frame: Some(no_area),
                        ..with_lens(0.25)
                    },
                )]),
                0.0,
            )
            .unwrap();
        // With one, nothing of the subtree is drawn or hit.
        assert!(outline(&scene, 0.0).is_empty());
        assert_eq!(scene.hit_test(13.0, 13.0, 0.0), None);
    }

    fn frame_only(frame: v1::Rect) -> v1::LayerProperties {
        v1::LayerProperties {
            frame: Some(frame),
            ..Default::default()
        }
    }

    fn keyframe(offset: f32, values: v1::LayerProperties) -> v1::Keyframe {
        v1::Keyframe {
            offset,
            values: Some(values),
        }
    }

    #[test]
    fn a_timeline_passes_through_its_keyframes_and_ends_at_the_target() {
        let mut scene = small_tree();
        // Layer 2 widens to 15 halfway, then comes back to 5.
        scene
            .apply(
                &tx(vec![animate_props(
                    2,
                    frame_only(rect(1.0, 1.0, 5.0, 5.0)),
                    v1::Animate {
                        keyframes: vec![keyframe(0.5, frame_only(rect(1.0, 1.0, 15.0, 5.0)))],
                        ..Default::default()
                    },
                )]),
                0.0,
            )
            .unwrap();
        let width = |now| {
            draw(&scene, now)
                .into_iter()
                .find(|(rect, _)| rect.x == 11.0)
                .map(|(rect, _)| rect.width)
                .unwrap()
        };
        assert_eq!(width(25.0), 10.0);
        assert_eq!(width(50.0), 15.0);
        assert_eq!(width(75.0), 10.0);
        assert_eq!(width(100.0), 5.0);
        assert!(!scene.draw(100.0, &mut Vec::new()));
    }

    #[test]
    fn rejects_invalid_keyframes() {
        let to = frame_only(rect(1.0, 1.0, 5.0, 5.0));
        let wide = |offset| keyframe(offset, frame_only(rect(1.0, 1.0, 15.0, 5.0)));
        let linear = v1::CubicBezier {
            x1: 0.0,
            y1: 0.0,
            x2: 1.0,
            y2: 1.0,
        };
        let cases = [
            // A keyframe that sets other properties than the target.
            v1::Animate {
                keyframes: vec![keyframe(
                    0.5,
                    v1::LayerProperties {
                        opacity: Some(0.5),
                        ..Default::default()
                    },
                )],
                ..Default::default()
            },
            // Offsets out of order, at the ends, or not finite.
            v1::Animate {
                keyframes: vec![wide(0.6), wide(0.4)],
                ..Default::default()
            },
            v1::Animate {
                keyframes: vec![wide(0.0)],
                ..Default::default()
            },
            v1::Animate {
                keyframes: vec![wide(1.0)],
                ..Default::default()
            },
            v1::Animate {
                keyframes: vec![wide(f32::NAN)],
                ..Default::default()
            },
            // One keyframe makes two segments, so two easings or none.
            v1::Animate {
                keyframes: vec![wide(0.5)],
                keyframe_easings: vec![linear],
                ..Default::default()
            },
        ];
        for animate in cases {
            let mut scene = small_tree();
            assert_eq!(
                scene.apply(&tx(vec![animate_props(2, to.clone(), animate)]), 0.0),
                Err(Error::InvalidKeyframes(2))
            );
        }
        // Easings for every segment are fine.
        let mut scene = small_tree();
        let animate = v1::Animate {
            keyframes: vec![wide(0.5)],
            keyframe_easings: vec![linear, linear],
            ..Default::default()
        };
        assert!(
            scene
                .apply(&tx(vec![animate_props(2, to, animate)]), 0.0)
                .is_ok()
        );
    }

    #[test]
    fn gradient_keyframes_must_match_the_target() {
        let mut scene = small_tree();
        scene
            .apply(
                &tx(vec![set_props(2, radial(&[(0.0, 1.0), (1.0, 0.0)]))]),
                0.0,
            )
            .unwrap();
        let animate = v1::Animate {
            keyframes: vec![keyframe(0.5, radial(&[(0.0, 1.0), (0.5, 0.5), (1.0, 0.0)]))],
            ..Default::default()
        };
        assert_eq!(
            scene.apply(
                &tx(vec![animate_props(
                    2,
                    radial(&[(0.0, 0.0), (1.0, 1.0)]),
                    animate
                )]),
                0.0
            ),
            Err(Error::AnimatedGradientMismatch(2))
        );
    }

    #[test]
    fn effects_animate_only_between_effects_of_the_same_kind() {
        let mut scene = small_tree();
        // From no effect.
        assert_eq!(
            scene.apply(
                &tx(vec![animate_props(
                    1,
                    with_lens(0.5),
                    v1::Animate::default()
                )]),
                0.0
            ),
            Err(Error::AnimatedEffectMismatch(1))
        );
        scene
            .apply(&tx(vec![set_props(1, with_lens(0.0))]), 0.0)
            .unwrap();
        scene
            .apply(
                &tx(vec![animate_props(
                    1,
                    with_lens(0.5),
                    v1::Animate::default(),
                )]),
                0.0,
            )
            .unwrap();
        let end = outline(&scene, 50.0).pop().unwrap();
        assert!(end.starts_with("end 10,10 1 lens 0."), "{end}");
        assert_ne!(end, "end 10,10 1 lens 0");
        assert_eq!(
            outline(&scene, 100.0).pop().unwrap(),
            "end 10,10 1 lens 0.5"
        );
        // An effect with no kind removes it.
        scene
            .apply(
                &tx(vec![set_props(
                    1,
                    v1::LayerProperties {
                        subtree_effect: Some(v1::SubtreeEffect { kind: None }),
                        ..Default::default()
                    },
                )]),
                100.0,
            )
            .unwrap();
        assert_eq!(outline(&scene, 100.0).len(), 3);
    }

    #[test]
    fn rejects_lenses_out_of_range() {
        let mut scene = small_tree();
        let reject = |scene: &mut Scene, effect: v1::LensEffect, what| {
            let properties = v1::LayerProperties {
                subtree_effect: Some(v1::SubtreeEffect {
                    kind: Some(v1::subtree_effect::Kind::Lens(effect)),
                }),
                ..Default::default()
            };
            assert_eq!(
                scene.apply(&tx(vec![set_props(1, properties)]), 0.0),
                Err(Error::OutOfRange(what))
            );
        };
        reject(
            &mut scene,
            v1::LensEffect {
                strength: 0.95,
                ..Default::default()
            },
            "lens strength",
        );
        reject(
            &mut scene,
            v1::LensEffect {
                strength: 0.5,
                radius_y: Some(-0.1),
                ..Default::default()
            },
            "lens radius",
        );
        reject(
            &mut scene,
            v1::LensEffect {
                strength: 0.5,
                radius_x: Some(1.5),
                ..Default::default()
            },
            "lens radius",
        );
    }
}
