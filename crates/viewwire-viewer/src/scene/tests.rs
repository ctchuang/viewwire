use viewwire_protocol::v1::{self, operation::Kind};

use super::draw::lit;
use super::*;
use crate::Error;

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
