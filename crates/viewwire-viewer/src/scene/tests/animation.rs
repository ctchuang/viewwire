//! Animations, repeats, and timelines.

use super::*;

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
