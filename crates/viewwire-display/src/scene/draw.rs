//! Drawing the scene graph: what is displayed at a time, as draw commands,
//! and which layer a press hits.

use std::sync::Arc;

use crate::animation::displayed;
use crate::matrix::Mat4;
use crate::value::{BlendMode, Gradient, Light, SubtreeEffect};
use crate::{Color, Rect, Text};

use super::{Layer, Scene};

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
    /// What the quad is clipped to, innermost first: the frames of the
    /// nearest ancestors that clip their descendants.
    pub clips: [Option<Clip>; MAX_CLIPS],
}

impl Quad {
    /// Whether the point (`x`, `y`) of the layer's coordinates lies in the
    /// rounded rectangle. The left and top edges are inside, the right and
    /// bottom edges are not.
    pub fn contains(&self, x: f32, y: f32) -> bool {
        rounded_rect_contains(self.width, self.height, self.corner_radius, x, y)
    }

    /// Whether the point (`x`, `y`) of the layer's coordinates is inside
    /// every clip.
    pub fn clips_contain(&self, x: f32, y: f32) -> bool {
        self.clips
            .iter()
            .flatten()
            .all(|clip| clip.map(x, y).is_some_and(|(cx, cy)| clip.contains(cx, cy)))
    }
}

/// The most clips a quad carries. A layer inside more clipping layers is
/// clipped only by the innermost of them, unless an outer one does not
/// clip anything that an inner one does not.
pub const MAX_CLIPS: usize = 2;

/// A rounded rectangle that a quad is clipped to: the frame of a layer that
/// clips its descendants, from (0, 0) to (`width`, `height`) in that
/// layer's coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clip {
    /// From the coordinates of the quad to those of the clipping layer, in
    /// which only x, y, and w of a point are used.
    pub transform: Mat4,
    pub width: f32,
    pub height: f32,
    /// Radius of the corners, at most half the shorter side.
    pub corner_radius: f32,
}

impl Clip {
    /// The point (`x`, `y`) of the quad's coordinates in the clipping
    /// layer's, or `None` if it is behind the eye.
    pub fn map(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        let [cx, cy, _, w] = self.transform.project(x, y);
        (w > 0.0).then_some((cx / w, cy / w))
    }

    /// Whether the point (`x`, `y`) of the clipping layer's coordinates is
    /// inside, as for [`Quad::contains`].
    pub fn contains(&self, x: f32, y: f32) -> bool {
        rounded_rect_contains(self.width, self.height, self.corner_radius, x, y)
    }
}

/// Whether the point (`x`, `y`) lies in the rectangle from the origin to
/// (`width`, `height`) with corners of radius `r`, its left and top edges
/// included.
fn rounded_rect_contains(width: f32, height: f32, r: f32, x: f32, y: f32) -> bool {
    if !(x >= 0.0 && x < width && y >= 0.0 && y < height) {
        return false;
    }
    // The distance past the straight part of the edges, toward the
    // nearest corner.
    let dx = (r - x).max(x - (width - r)).max(0.0);
    let dy = (r - y).max(y - (height - r)).max(0.0);
    dx * dx + dy * dy <= r * r
}

/// Drops the z coordinate of a point: what a layer that clips its
/// descendants does to them, so that they lie in its plane.
const FLATTEN: Mat4 = Mat4([
    1.0, 0.0, 0.0, 0.0, //
    0.0, 1.0, 0.0, 0.0, //
    0.0, 0.0, 0.0, 0.0, //
    0.0, 0.0, 0.0, 1.0, //
]);

/// The clips of the children of a layer of `width` by `height` with
/// corners of `corner_radius` that clips them, from `clips`, the layer's
/// own, and `to_layer`, which maps the children's coordinates to the
/// layer's. A clip of the layer's that contains its whole frame clips
/// nothing more and is dropped; past [`MAX_CLIPS`], so are the outermost.
fn children_clips(
    clips: &[Option<Clip>; MAX_CLIPS],
    width: f32,
    height: f32,
    corner_radius: f32,
    to_layer: &Mat4,
) -> [Option<Clip>; MAX_CLIPS] {
    let corners = [(0.0, 0.0), (width, 0.0), (width, height), (0.0, height)];
    let mut out = [None; MAX_CLIPS];
    out[0] = Some(Clip {
        transform: *to_layer,
        width,
        height,
        corner_radius,
    });
    let to_layer = FLATTEN.mul(to_layer);
    let kept = clips.iter().flatten().filter(|clip| {
        !corners.iter().all(|&(x, y)| {
            clip.map(x, y).is_some_and(|(cx, cy)| {
                // Closed: a clip exactly the size of the layer is redundant.
                let slack = 1e-3;
                let r = clip.corner_radius;
                let (x, y) = (cx.clamp(0.0, clip.width), cy.clamp(0.0, clip.height));
                (cx - x).abs() <= slack && (cy - y).abs() <= slack && {
                    let dx = (r - x).max(x - (clip.width - r)).max(0.0);
                    let dy = (r - y).max(y - (clip.height - r)).max(0.0);
                    (dx * dx + dy * dy).sqrt() <= r + slack
                }
            })
        })
    });
    for (slot, clip) in out[1..].iter_mut().zip(kept) {
        *slot = Some(Clip {
            transform: clip.transform.mul(&to_layer),
            ..*clip
        });
    }
    out
}

/// `clips` mapped onto a layer whose coordinates map by `local` to those
/// they apply to.
fn clips_in(clips: &[Option<Clip>; MAX_CLIPS], local: &Mat4) -> [Option<Clip>; MAX_CLIPS] {
    clips.map(|clip| {
        clip.map(|clip| Clip {
            transform: clip.transform.mul(local),
            ..clip
        })
    })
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
    /// Unit normal of the side of the layer that faces the display.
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
        url: Arc<str>,
        tint: Color,
        highlight: Option<Highlight>,
        blend: BlendMode,
    },
    /// Draw a line of text laid out in the quad and clipped to it.
    Text {
        quad: Quad,
        text: Arc<Text>,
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
    pub(super) fn quad_mut(&mut self) -> Option<&mut Quad> {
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
pub(super) struct Placed<'a> {
    pub id: u32,
    layer: &'a Layer,
    /// Where the layer is on screen.
    pub quad: Quad,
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
pub(super) enum Visit<'a> {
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
/// toward the display.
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
pub(super) fn lit(color: Color, factor: f32) -> Color {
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
    /// What the children are clipped to, from the parent's coordinates.
    clips: [Option<Clip>; MAX_CLIPS],
}

impl Scene {
    /// Visits the displayed tree at time `now` in drawing order: depth-first,
    /// parents before children, children in list order. `animating` is
    /// called for every layer reached, `visit` for every layer whose
    /// accumulated opacity is above 0, and once more after the descendants of
    /// a layer with a subtree effect. A subtree whose accumulated opacity is
    /// 0 is skipped, and so is the subtree of a layer with an effect whose
    /// image cannot be seen: it has no area, or faces away and hides its
    /// back.
    pub(super) fn walk<'a>(
        &'a self,
        now: f64,
        mut animating: impl FnMut(&Layer),
        mut visit: impl FnMut(Visit<'a>),
    ) {
        enum Step<'a> {
            /// A layer, and the index of what it inherits.
            Enter(u32, usize),
            // Boxed: only layers with an effect are exited, and a placed
            // layer is large.
            Exit(Box<Placed<'a>>),
        }
        let Some(root) = self.root else {
            return;
        };
        // An explicit stack keeps a deep tree from overflowing the call
        // stack.
        // What each parent passes on, shared by its children.
        let mut inherits = vec![Inherited {
            to_screen: Mat4::IDENTITY,
            to_target: Mat4::IDENTITY,
            to_space: Mat4::IDENTITY,
            opacity: 1.0,
            light: None,
            eye: Eye::Infinite,
            clips: [None; MAX_CLIPS],
        }];
        let mut stack = vec![Step::Enter(root, 0)];
        while let Some(step) = stack.pop() {
            let (id, inherited) = match step {
                Step::Enter(id, inherited) => (id, inherits[inherited]),
                Step::Exit(placed) => {
                    visit(Visit::EndEffect(*placed));
                    continue;
                }
            };
            let layer = &self.layers[&id];
            animating(layer);

            // Clamped: an animation can overshoot.
            let opacity = inherited.opacity
                * self
                    .shown(
                        layer,
                        displayed(layer.opacity, &layer.opacity_animation, now),
                        |look| look.opacity,
                        now,
                    )
                    .clamp(0.0, 1.0);
            if opacity <= 0.0 {
                // Nothing in this subtree can be visible.
                continue;
            }

            let frame = displayed(layer.frame, &layer.frame_animation, now);
            let transform = self.shown(
                layer,
                displayed(layer.transform, &layer.transform_animation, now),
                |look| look.transform,
                now,
            );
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
            let clips = clips_in(&inherited.clips, &local);
            let quad = |transform| Quad {
                transform,
                width: frame.width,
                height: frame.height,
                corner_radius,
                clips,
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
                stack.push(Step::Exit(Box::new(placed)));
            }
            // A layer that clips its children flattens them into its plane.
            let (children_clips, flatten) = if layer.clips_children {
                let clips = children_clips(
                    &clips,
                    frame.width,
                    frame.height,
                    corner_radius,
                    &projection,
                );
                (clips, FLATTEN)
            } else {
                (clips, Mat4::IDENTITY)
            };
            let children = Inherited {
                to_screen: to_screen.mul(&flatten).mul(&projection),
                to_target: drawn.mul(&flatten).mul(&projection),
                to_space,
                opacity: content_opacity,
                light: children_light,
                eye: children_eye,
                clips: children_clips,
            };
            // Nothing shows inside a clip without an area.
            let clipped_away = layer.clips_children && (frame.width <= 0.0 || frame.height <= 0.0);
            if !clipped_away && !layer.children.is_empty() {
                inherits.push(children);
                let children = inherits.len() - 1;
                for &child in layer.children.iter().rev() {
                    stack.push(Step::Enter(child, children));
                }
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
            |layer| animating |= layer.is_animating(now) || self.bound_value_moves(layer, now),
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
                let shadow = self.shown(
                    layer,
                    displayed(layer.shadow, &layer.shadow_animation, now),
                    |look| look.shadow,
                    now,
                );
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
                let mut color = self.shown(
                    layer,
                    displayed(
                        layer.background_color,
                        &layer.background_color_animation,
                        now,
                    ),
                    |look| look.background_color,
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
                // The walk skips layers whose opacity is 0, so an image is
                // always visible.
                if let Some(url) = &layer.background_image {
                    let white = Color {
                        red: 1.0,
                        green: 1.0,
                        blue: 1.0,
                        alpha: opacity,
                    };
                    out.push(DrawCommand::Image {
                        quad,
                        url: url.clone(),
                        tint: lit(white, light_factor),
                        highlight,
                        blend,
                    });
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
                        self.shown(
                            layer,
                            displayed(layer.text_color, &layer.text_color_animation, now),
                            |look| look.text_color,
                            now,
                        ),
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
    /// Background color does not matter, but a layer that faces away and
    /// hides its back is not hit, nor is a pointer-transparent one, nor the
    /// part of a layer that is clipped away.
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
                if !placed.shows_content || placed.layer.pointer_transparent {
                    return;
                }
                if let Some((lx, ly)) = placed.quad.transform.unproject(x, y)
                    && placed.quad.contains(lx, ly)
                    && placed.quad.clips_contain(lx, ly)
                {
                    hit = Some(placed.id);
                }
            },
        );
        hit
    }
}
