//! The layer tree, transactions and their rollback, and hit testing.

use super::*;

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
fn presses_pass_through_a_pointer_transparent_layer() {
    let mut scene = small_tree();
    let transparent = |on| v1::LayerProperties {
        pointer_transparent: Some(on),
        ..Default::default()
    };
    // Layer 2 lets presses through to layer 1; its child, layer 3, does not.
    scene
        .apply(&tx(vec![set_props(2, transparent(true))]), 0.0)
        .unwrap();
    assert_eq!(scene.hit_test(11.5, 11.5, 0.0), Some(1));
    assert_eq!(scene.hit_test(13.0, 13.0, 0.0), Some(3));
    scene
        .apply(&tx(vec![set_props(2, transparent(false))]), 0.0)
        .unwrap();
    assert_eq!(scene.hit_test(11.5, 11.5, 0.0), Some(2));

    let animate = v1::Operation {
        kind: Some(Kind::Animate(v1::Animate {
            layer_id: 2,
            to: Some(transparent(true)),
            ..Default::default()
        })),
    };
    assert_eq!(
        scene.apply(&tx(vec![animate]), 0.0),
        Err(Error::NotAnimatable(2, "pointer_transparent"))
    );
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
fn rejects_layer_id_zero() {
    let mut scene = small_tree();
    assert_eq!(
        scene.apply(&tx(vec![set_layer(0, rect(0.0, 0.0, 1.0, 1.0), None)]), 0.0),
        Err(Error::ZeroLayerId)
    );
    assert_eq!(scene.layer_count(), 3);
}

#[test]
fn a_rejected_transaction_restores_the_root() {
    let mut scene = small_tree();
    // Selecting another root, then failing.
    let selected = scene.apply(
        &tx(vec![
            set_layer(4, rect(0.0, 0.0, 1.0, 1.0), None),
            set_root(4),
            remove(99),
        ]),
        0.0,
    );
    assert_eq!(selected, Err(Error::UnknownLayer(99)));
    assert_eq!(scene.root, Some(1));
    // Removing the root, then failing.
    let removed = scene.apply(&tx(vec![remove(1), remove(99)]), 0.0);
    assert_eq!(removed, Err(Error::UnknownLayer(99)));
    assert_eq!(scene.root, Some(1));
    assert_eq!(scene.layer_count(), 3);
    assert_eq!(draw(&scene, 0.0).len(), 3);
}

#[test]
fn removing_a_child_leaves_its_parent_and_siblings() {
    let mut scene = small_tree();
    scene.apply(&tx(vec![remove(2)]), 0.0).unwrap();
    assert_eq!(scene.layers[&1].children, [3]);
    assert_eq!(scene.layer_count(), 2);
    assert_eq!(scene.root, Some(1));
    assert_eq!(draw(&scene, 0.0).len(), 2);
}

#[test]
fn a_rejected_animation_leaves_nothing_animating() {
    let mut scene = small_tree();
    // The frame is valid and comes first; the light, which is none, makes
    // the animation invalid.
    let to = v1::LayerProperties {
        frame: Some(rect(0.0, 0.0, 50.0, 50.0)),
        child_light: Some(v1::Light::default()),
        ..Default::default()
    };
    let animate = v1::Operation {
        kind: Some(Kind::Animate(v1::Animate {
            layer_id: 2,
            to: Some(to),
            duration_ms: 100,
            ..Default::default()
        })),
    };
    assert_eq!(
        scene.apply(&tx(vec![animate]), 0.0),
        Err(Error::AnimatedMissingLight(2))
    );
    let layer = &scene.layers[&2];
    assert_eq!(layer.frame.width, 5.0);
    assert!(layer.frame_animation.is_none());
}
