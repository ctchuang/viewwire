//! Layers that clip their descendants.

use super::*;

fn clipping(on: bool) -> v1::LayerProperties {
    v1::LayerProperties {
        clips_children: Some(on),
        ..Default::default()
    }
}

/// The clips of every fill drawn at `now`.
fn fill_clips(scene: &Scene, now: f64) -> Vec<[Option<Clip>; MAX_CLIPS]> {
    let mut out = Vec::new();
    scene.draw(now, &mut out);
    out.iter()
        .filter_map(|command| match command {
            DrawCommand::Fill { quad, .. } => Some(quad.clips),
            _ => None,
        })
        .collect()
}

/// Where the point (`x`, `y`) of a quad's coordinates is in its clip's.
fn in_clip(clip: &Clip, x: f32, y: f32) -> (f32, f32) {
    clip.map(x, y).expect("in front of the eye")
}

#[test]
fn a_clipping_layer_clips_its_descendants_but_not_itself() {
    let mut scene = small_tree();
    scene
        .apply(&tx(vec![set_props(1, clipping(true))]), 0.0)
        .unwrap();
    let clips = fill_clips(&scene, 0.0);
    // Layer 1 itself, then its children, which carry its frame.
    assert_eq!(clips[0], [None, None]);
    for (child, (x, y)) in [(1, (1.0, 1.0)), (2, (2.0, 2.0))] {
        let clip = clips[child][0].expect("clipped");
        assert_eq!((clip.width, clip.height), (100.0, 100.0));
        assert_eq!(in_clip(&clip, 0.0, 0.0), (x, y));
        assert_eq!(clips[child][1], None);
    }

    scene
        .apply(&tx(vec![set_props(1, clipping(false))]), 0.0)
        .unwrap();
    assert!(
        fill_clips(&scene, 0.0)
            .iter()
            .all(|clips| clips == &[None, None])
    );
}

#[test]
fn presses_outside_a_clip_miss_what_it_clips() {
    let mut scene = small_tree();
    // Layer 3 reaches past the bottom right of layer 2, which clips it.
    scene
        .apply(
            &tx(vec![
                set_layer(3, rect(3.0, 3.0, 5.0, 5.0), None),
                set_layer(2, rect(1.0, 1.0, 5.0, 5.0), Some(vec![3])),
                set_layer(1, rect(10.0, 10.0, 100.0, 100.0), Some(vec![2])),
            ]),
            0.0,
        )
        .unwrap();
    assert_eq!(scene.hit_test(17.5, 17.5, 0.0), Some(3));
    scene
        .apply(&tx(vec![set_props(2, clipping(true))]), 0.0)
        .unwrap();
    assert_eq!(scene.hit_test(15.5, 15.5, 0.0), Some(3));
    assert_eq!(scene.hit_test(17.5, 17.5, 0.0), Some(1));
}

#[test]
fn a_clip_follows_rounded_corners() {
    let mut scene = small_tree();
    scene
        .apply(
            &tx(vec![
                set_layer(2, rect(0.0, 0.0, 100.0, 100.0), None),
                set_layer(1, rect(10.0, 10.0, 100.0, 100.0), Some(vec![2])),
                set_props(
                    1,
                    v1::LayerProperties {
                        corner_radius: Some(20.0),
                        clips_children: Some(true),
                        ..Default::default()
                    },
                ),
                set_props(
                    2,
                    v1::LayerProperties {
                        pointer_transparent: Some(false),
                        ..Default::default()
                    },
                ),
            ]),
            0.0,
        )
        .unwrap();
    // Layer 2 is square, but its corners are cut off with layer 1's.
    assert_eq!(scene.hit_test(50.0, 50.0, 0.0), Some(2));
    assert_eq!(scene.hit_test(12.0, 12.0, 0.0), None);
}

#[test]
fn nested_clips_keep_the_innermost_two_that_clip() {
    let mut scene = Scene::new();
    // Five nested layers, each clipping its children. Layers 2 and 4 lie
    // within their parents, so their parents' clips are redundant.
    scene
        .apply(
            &tx(vec![
                set_layer(5, rect(-50.0, -50.0, 200.0, 200.0), None),
                set_layer(4, rect(0.0, 0.0, 20.0, 20.0), Some(vec![5])),
                set_layer(3, rect(-10.0, 30.0, 60.0, 20.0), Some(vec![4])),
                set_layer(2, rect(10.0, 10.0, 80.0, 80.0), Some(vec![3])),
                set_layer(1, rect(0.0, 0.0, 100.0, 100.0), Some(vec![2])),
                set_root(1),
            ]),
            0.0,
        )
        .unwrap();
    for id in 1..=4 {
        scene
            .apply(&tx(vec![set_props(id, clipping(true))]), 0.0)
            .unwrap();
    }
    let clips = fill_clips(&scene, 0.0);
    let sizes = |clips: &[Option<Clip>; MAX_CLIPS]| {
        clips
            .iter()
            .map(|clip| clip.map(|clip| (clip.width, clip.height)))
            .collect::<Vec<_>>()
    };
    assert_eq!(sizes(&clips[1]), [Some((100.0, 100.0)), None]);
    // Layer 2 is inside layer 1: only layer 2 clips layer 3.
    assert_eq!(sizes(&clips[2]), [Some((80.0, 80.0)), None]);
    // Layer 3 sticks out of layer 2, so both clip layer 4.
    assert_eq!(sizes(&clips[3]), [Some((60.0, 20.0)), Some((80.0, 80.0))]);
    // Layer 4 is inside layer 3 but not inside layer 2.
    assert_eq!(sizes(&clips[4]), [Some((20.0, 20.0)), Some((80.0, 80.0))]);
    // The clips map layer 5's origin to each clipping layer's coordinates.
    let clip = clips[4][1].expect("clipped");
    assert_eq!(in_clip(&clip, 0.0, 0.0), (-50.0 - 10.0, -50.0 + 30.0));
}

#[test]
fn a_clipping_layer_flattens_its_children() {
    let mut scene = small_tree();
    let tilted = v1::LayerProperties {
        transform: Some(v1::Transform {
            translate_z: 40.0,
            ..Default::default()
        }),
        ..Default::default()
    };
    scene
        .apply(
            &tx(vec![
                set_props(
                    1,
                    v1::LayerProperties {
                        child_perspective: Some(100.0),
                        ..Default::default()
                    },
                ),
                set_props(2, tilted),
                set_layer(2, rect(1.0, 1.0, 5.0, 5.0), Some(vec![3])),
                set_layer(1, rect(10.0, 10.0, 100.0, 100.0), Some(vec![2])),
            ]),
            0.0,
        )
        .unwrap();
    let corner = |scene: &Scene| {
        let mut out = Vec::new();
        scene.draw(0.0, &mut out);
        let quad = command_quad(&out[2]).expect("layer 3");
        let [x, y, _, w] = quad.transform.project(0.0, 0.0);
        (x / w, y / w)
    };
    // Layer 2 is lifted toward the eye, and so is its child.
    let lifted = corner(&scene);
    scene
        .apply(&tx(vec![set_props(2, clipping(true))]), 0.0)
        .unwrap();
    // Clipping by layer 2 flattens layer 3 onto it, which is lifted still.
    assert_eq!(corner(&scene), lifted);
    scene
        .apply(
            &tx(vec![set_props(
                3,
                v1::LayerProperties {
                    transform: Some(v1::Transform {
                        translate_z: 40.0,
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            )]),
            0.0,
        )
        .unwrap();
    // But layer 3's own lift no longer moves it.
    assert_eq!(corner(&scene), lifted);
}

#[test]
fn clips_children_cannot_be_animated() {
    let mut scene = small_tree();
    let animate = v1::Operation {
        kind: Some(Kind::Animate(v1::Animate {
            layer_id: 2,
            to: Some(clipping(true)),
            ..Default::default()
        })),
    };
    assert_eq!(
        scene.apply(&tx(vec![animate]), 0.0),
        Err(Error::NotAnimatable(2, "clips_children"))
    );
}
