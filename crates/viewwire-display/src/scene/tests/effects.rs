//! Subtree effects: offscreen images, flattening, and lenses.

use super::*;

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
