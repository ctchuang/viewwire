//! Layers in 3D, lights, shadows, and highlights.

use super::*;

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
                // From the side: layers facing the display get only the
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
