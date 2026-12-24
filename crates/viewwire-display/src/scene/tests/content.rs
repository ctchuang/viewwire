//! What a layer draws of its own: text, images, rounded corners, and gradients.

use super::*;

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
