use viewwire_protocol::v1::{self, operation::Kind};

use super::draw::lit;
use super::*;
use crate::Error;

mod animation;
mod clipping;
mod content;
mod effects;
mod gestures;
mod looks;
mod space;
mod tree;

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

fn command_quad(command: &DrawCommand) -> Option<Quad> {
    command.clone().quad_mut().map(|quad| *quad)
}

fn image(url: &str) -> Option<v1::Image> {
    Some(v1::Image {
        url: url.to_owned(),
    })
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

fn rounded(radius: f32) -> v1::LayerProperties {
    v1::LayerProperties {
        corner_radius: Some(radius),
        ..Default::default()
    }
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

fn opacity(value: f32) -> v1::LayerProperties {
    v1::LayerProperties {
        opacity: Some(value),
        ..Default::default()
    }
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
