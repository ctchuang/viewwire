use viewwire_display::Scene;

use super::*;
use crate::{hex, rect};

/// Applies the pending changes to a display-side scene, which validates
/// them exactly as a real display would.
fn apply(ui: &mut SceneProxy, scene: &mut Scene) {
    if let Some(transaction) = ui.take_transaction() {
        scene.apply(&transaction, 0.0).expect("display rejected");
    }
}

#[test]
fn assigns_distinct_nonzero_ids() {
    let mut ui = SceneProxy::new();
    let a = ui.create_layer(Props::new());
    let b = ui.create_layer(Props::new());
    assert_ne!(a, b);
    assert_ne!(a.get(), 0);
}

#[test]
fn mirrors_tree_and_display_accepts_it() {
    let mut ui = SceneProxy::new();
    let mut scene = Scene::new();
    let root = ui.create_layer(Props::new().frame(rect(0.0, 0.0, 100.0, 100.0)));
    let a = ui.create_layer(Props::new().background_color(hex(0xff0000)));
    let b = ui.create_layer(Props::new());
    ui.set_children(root, &[a, b]);
    ui.set_children(a, &[b]);
    ui.set_root(root);
    apply(&mut ui, &mut scene);

    assert!(ui.is_within(b, a));
    assert!(ui.is_within(b, root));
    assert!(!ui.is_within(a, b));
    assert_eq!(scene.layer_count(), 3);

    ui.remove(a);
    apply(&mut ui, &mut scene);
    assert!(!ui.exists(b));
    assert_eq!(ui.layer_count(), 1);
    assert_eq!(scene.layer_count(), 1);
}

#[test]
fn is_within_tolerates_unknown_layers() {
    let mut ui = SceneProxy::new();
    let root = ui.create_layer(Props::new());
    assert!(!ui.is_within(LayerId(999), root));
}

#[test]
#[should_panic(expected = "twice")]
fn rejects_a_child_listed_twice() {
    let mut ui = SceneProxy::new();
    let parent = ui.create_layer(Props::new());
    let child = ui.create_layer(Props::new());
    ui.set_children(parent, &[child, child]);
}

#[test]
#[should_panic(expected = "cycle")]
fn rejects_cycles() {
    let mut ui = SceneProxy::new();
    let a = ui.create_layer(Props::new());
    let b = ui.create_layer(Props::new());
    ui.set_children(a, &[b]);
    ui.set_children(b, &[a]);
}

#[test]
fn display_accepts_text() {
    let mut ui = SceneProxy::new();
    let mut scene = Scene::new();
    let text = Text::new("Hello").font(crate::Font::new("serif", 20.0).weight(700));
    let layer = ui.create_layer(Props::new().text(text).text_color(hex(0x123456)));
    ui.set_root(layer);
    ui.animate(
        layer,
        Props::new().text_color(hex(0xffffff)),
        Transition::new(100, crate::easing::LINEAR),
    );
    apply(&mut ui, &mut scene);
}

#[test]
fn display_accepts_transforms() {
    let mut ui = SceneProxy::new();
    let mut scene = Scene::new();
    let stage = ui.create_layer(
        Props::new()
            .frame(rect(0.0, 0.0, 400.0, 300.0))
            .child_perspective(800.0),
    );
    let card = ui.create_layer(
        Props::new()
            .frame(rect(150.0, 100.0, 100.0, 100.0))
            .background_color(hex(0xffffff))
            .backface_visible(false),
    );
    ui.set_children(stage, &[card]);
    ui.set_root(stage);
    ui.animate(
        card,
        Props::new().transform(Transform::new().rotate_y(180.0).translate(0.0, 0.0, -50.0)),
        Transition::new(100, crate::easing::LINEAR),
    );
    apply(&mut ui, &mut scene);
    // At the start of the turn, the card is still where it was placed.
    assert_eq!(scene.hit_test(200.0, 150.0, 0.0), Some(card.get()));
    // Facing away at the end, it hides its back and lets presses through.
    assert_eq!(scene.hit_test(200.0, 150.0, 100.0), Some(stage.get()));
}

#[test]
fn display_accepts_shadows_and_lights() {
    let mut ui = SceneProxy::new();
    let mut scene = Scene::new();
    let stage = ui.create_layer(
        Props::new()
            .frame(rect(0.0, 0.0, 400.0, 300.0))
            .child_light(Light::new(-1.0, -1.0, 2.0).specular(0.5, 40.0)),
    );
    let card = ui.create_layer(
        Props::new()
            .frame(rect(100.0, 100.0, 100.0, 100.0))
            .background_color(hex(0xffffff))
            .corner_radius(12.0)
            .shadow(Shadow::new(hex(0x000000), 0.0, 10.0, 20.0)),
    );
    ui.set_children(stage, &[card]);
    ui.set_root(stage);
    let soon = Transition::new(100, crate::easing::LINEAR);
    ui.animate(
        stage,
        Props::new().child_light(Light::new(1.0, 0.0, 1.0)),
        soon,
    );
    ui.animate(
        card,
        Props::new()
            .shadow(Shadow::new(hex(0x000000), 0.0, 30.0, 60.0))
            .corner_radius(50.0),
        soon,
    );
    ui.set(stage, Props::new().child_light(Light::NONE));
    apply(&mut ui, &mut scene);
}

#[test]
fn display_accepts_gradients_blending_and_repeats() {
    let mut ui = SceneProxy::new();
    let mut scene = Scene::new();
    let glow = |alpha| {
        Gradient::radial([0.5, 0.5], [0.5, 0.5])
            .stop(0.0, hex(0xffffff))
            .stop(0.3, crate::rgba(0.4, 0.7, 1.0, alpha))
            .stop(1.0, crate::rgba(0.4, 0.7, 1.0, 0.0))
    };
    let root = ui.create_layer(
        Props::new()
            .frame(rect(0.0, 0.0, 400.0, 300.0))
            .background_gradient(
                Gradient::linear([0.0, 0.0], [0.0, 1.0])
                    .stop(0.0, hex(0x000000))
                    .stop(1.0, hex(0x223344)),
            ),
    );
    let particle = ui.create_layer(
        Props::new()
            .frame(rect(100.0, 100.0, 40.0, 40.0))
            .background_gradient(glow(0.8))
            .blend_mode(crate::BlendMode::Add),
    );
    ui.set_children(root, &[particle]);
    ui.set_root(root);
    ui.animate(
        particle,
        Props::new().background_gradient(glow(0.2)).opacity(0.3),
        Transition::new(2000, crate::easing::EASE_IN_OUT)
            .forever()
            .autoreverse(),
    );
    ui.animate(
        particle,
        Props::new().frame(rect(120.0, 90.0, 40.0, 40.0)),
        Transition::new(5000, crate::easing::EASE_IN_OUT)
            .plays(3)
            .delay(500),
    );
    apply(&mut ui, &mut scene);
    assert!(scene.draw(1e7, &mut Vec::new()), "breathes forever");
    ui.set(root, Props::new().background_gradient(Gradient::none()));
    apply(&mut ui, &mut scene);
}

#[test]
fn display_accepts_keyframes() {
    let mut ui = SceneProxy::new();
    let mut scene = Scene::new();
    let layer = ui.create_layer(
        Props::new()
            .frame(rect(0.0, 0.0, 100.0, 100.0))
            .background_color(hex(0x3366ff)),
    );
    ui.set_root(layer);
    let scale = |s| Props::new().transform(Transform::new().scale(s, s));
    ui.animate_through(
        layer,
        Props::new(),
        Keyframes::new()
            .at(0.3, scale(1.1))
            .at(0.6, scale(0.95))
            .ease_each(crate::easing::EASE_IN_OUT),
        scale(1.0),
        Transition::new(100, crate::easing::LINEAR),
    );
    apply(&mut ui, &mut scene);
    // At the first keyframe the layer is 10% larger.
    let mut commands = Vec::new();
    scene.draw(30.0, &mut commands);
    let width = commands
        .iter()
        .find_map(|command| match command {
            viewwire_display::DrawCommand::Fill { quad, .. } => {
                let left = quad.transform.project(0.0, 0.0);
                let right = quad.transform.project(quad.width, 0.0);
                Some(right[0] / right[3] - left[0] / left[3])
            }
            _ => None,
        })
        .unwrap();
    assert!((width - 110.0).abs() < 1e-3, "{width}");
}

#[test]
#[should_panic(expected = "a keyframe sets exactly the properties of the target")]
fn keyframes_set_the_properties_of_the_target() {
    let mut ui = SceneProxy::new();
    let layer = ui.create_layer(Props::new());
    ui.animate_through(
        layer,
        Props::new(),
        Keyframes::new().at(0.5, Props::new().opacity(0.5)),
        Props::new().corner_radius(4.0),
        Transition::new(100, crate::easing::LINEAR),
    );
}

#[test]
fn display_accepts_subtree_effects() {
    let mut ui = SceneProxy::new();
    let mut scene = Scene::new();
    let root = ui.create_layer(Props::new().frame(rect(0.0, 0.0, 400.0, 300.0)));
    let glass = ui.create_layer(
        Props::new()
            .frame(rect(100.0, 100.0, 80.0, 80.0))
            .background_color(hex(0x3366ff))
            .subtree_effect(crate::SubtreeEffect::lens(0.2)),
    );
    ui.set_children(root, &[glass]);
    ui.set_root(root);
    ui.animate(
        glass,
        Props::new().subtree_effect(crate::SubtreeEffect::Lens {
            strength: 0.5,
            radius: [0.4, 0.3],
        }),
        Transition::new(100, crate::easing::LINEAR),
    );
    apply(&mut ui, &mut scene);
    let mut commands = Vec::new();
    scene.draw(0.0, &mut commands);
    assert!(commands.iter().any(|command| matches!(
        command,
        viewwire_display::DrawCommand::BeginOffscreen { .. }
    )));
    ui.set(
        glass,
        Props::new().subtree_effect(crate::SubtreeEffect::None),
    );
    apply(&mut ui, &mut scene);
    commands.clear();
    scene.draw(0.0, &mut commands);
    assert!(!commands.iter().any(|command| matches!(
        command,
        viewwire_display::DrawCommand::BeginOffscreen { .. }
    )));
}

#[test]
fn display_draws_background_images() {
    let mut ui = SceneProxy::new();
    let mut scene = Scene::new();
    let root = ui.create_layer(
        Props::new()
            .frame(rect(0.0, 0.0, 400.0, 300.0))
            .background_image("/images/background.jpg"),
    );
    ui.set_root(root);
    apply(&mut ui, &mut scene);
    let mut commands = Vec::new();
    scene.draw(0.0, &mut commands);
    assert!(commands.iter().any(|command| matches!(
        command,
        viewwire_display::DrawCommand::Image { url, .. } if &**url == "/images/background.jpg"
    )));
}

#[test]
#[should_panic(expected = "background image cannot be animated")]
fn rejects_animated_background_images() {
    let mut ui = SceneProxy::new();
    let layer = ui.create_layer(Props::new());
    ui.animate(
        layer,
        Props::new().background_image("/a.png"),
        Transition::new(100, crate::easing::LINEAR),
    );
}

#[test]
#[should_panic(expected = "an animation needs a target")]
fn rejects_animations_without_a_target() {
    let mut ui = SceneProxy::new();
    let layer = ui.create_layer(Props::new());
    ui.animate(
        layer,
        Props::new(),
        Transition::new(100, crate::easing::LINEAR),
    );
}

#[test]
#[should_panic(expected = "background image cannot be animated")]
fn rejects_keyframes_with_background_images() {
    let mut ui = SceneProxy::new();
    let layer = ui.create_layer(Props::new());
    ui.animate_through(
        layer,
        Props::new(),
        Keyframes::new().at(0.5, Props::new().opacity(0.5).background_image("/a.png")),
        Props::new().opacity(1.0),
        Transition::new(100, crate::easing::LINEAR),
    );
}

#[test]
fn presses_pass_through_pointer_transparent_layers() {
    let mut ui = SceneProxy::new();
    let mut scene = Scene::new();
    let root = ui.create_layer(Props::new().frame(rect(0.0, 0.0, 400.0, 300.0)));
    let cover = ui.create_layer(
        Props::new()
            .frame(rect(0.0, 0.0, 400.0, 300.0))
            .pointer_transparent(true),
    );
    let button = ui.create_layer(Props::new().frame(rect(10.0, 10.0, 50.0, 20.0)));
    ui.set_children(cover, &[button]);
    ui.set_children(root, &[cover]);
    ui.set_root(root);
    apply(&mut ui, &mut scene);
    assert_eq!(scene.hit_test(200.0, 200.0, 0.0), Some(root.get()));
    assert_eq!(scene.hit_test(20.0, 20.0, 0.0), Some(button.get()));
}

#[test]
#[should_panic(expected = "pointer transparency cannot be animated")]
fn rejects_animated_pointer_transparency() {
    let mut ui = SceneProxy::new();
    let layer = ui.create_layer(Props::new());
    ui.animate(
        layer,
        Props::new().pointer_transparent(true),
        Transition::new(100, crate::easing::LINEAR),
    );
}

#[test]
fn presses_miss_what_a_layer_clips_away() {
    let mut ui = SceneProxy::new();
    let mut scene = Scene::new();
    let root = ui.create_layer(Props::new().frame(rect(0.0, 0.0, 400.0, 300.0)));
    let window = ui.create_layer(
        Props::new()
            .frame(rect(100.0, 100.0, 100.0, 100.0))
            .clips_children(true),
    );
    let content = ui.create_layer(Props::new().frame(rect(0.0, 0.0, 300.0, 300.0)));
    ui.set_children(window, &[content]);
    ui.set_children(root, &[window]);
    ui.set_root(root);
    apply(&mut ui, &mut scene);
    assert_eq!(scene.hit_test(150.0, 150.0, 0.0), Some(content.get()));
    assert_eq!(scene.hit_test(250.0, 250.0, 0.0), Some(root.get()));
}

#[test]
#[should_panic(expected = "clipping cannot be animated")]
fn rejects_animated_clipping() {
    let mut ui = SceneProxy::new();
    let layer = ui.create_layer(Props::new());
    ui.animate(
        layer,
        Props::new().clips_children(true),
        Transition::new(100, crate::easing::LINEAR),
    );
}

#[test]
#[should_panic(expected = "blend mode cannot be animated")]
fn rejects_animated_blend_mode() {
    let mut ui = SceneProxy::new();
    let layer = ui.create_layer(Props::new());
    ui.animate(
        layer,
        Props::new().blend_mode(crate::BlendMode::Add),
        Transition::new(100, crate::easing::LINEAR),
    );
}

#[test]
fn animations_can_start_from_given_values() {
    let mut ui = SceneProxy::new();
    let mut scene = Scene::new();
    let root = ui.create_layer(Props::new().frame(rect(0.0, 0.0, 400.0, 300.0)));
    let layer = ui.create_layer(Props::new().frame(rect(0.0, 0.0, 100.0, 100.0)));
    ui.set_children(root, &[layer]);
    ui.set_root(root);
    apply(&mut ui, &mut scene);
    ui.animate_from(
        layer,
        Props::new().frame(rect(200.0, 0.0, 100.0, 100.0)),
        Props::new().frame(rect(0.0, 200.0, 100.0, 100.0)),
        Transition::new(100, crate::easing::LINEAR),
    );
    apply(&mut ui, &mut scene);
    // It starts from the given frame, not from where it was.
    assert_eq!(scene.hit_test(250.0, 50.0, 0.0), Some(layer.get()));
    assert_eq!(scene.hit_test(50.0, 250.0, 100.0), Some(layer.get()));
}

#[test]
#[should_panic(expected = "text cannot be animated")]
fn rejects_animated_text() {
    let mut ui = SceneProxy::new();
    let layer = ui.create_layer(Props::new());
    ui.animate(
        layer,
        Props::new().text(Text::new("x")),
        Transition::new(100, crate::easing::LINEAR),
    );
}

#[test]
fn take_transaction_drains() {
    let mut ui = SceneProxy::new();
    assert!(ui.take_transaction().is_none());
    ui.create_layer(Props::new());
    assert_eq!(ui.take_transaction().unwrap().operations.len(), 1);
    assert!(ui.take_transaction().is_none());
}

/// The last operation sent, which must be an animation.
fn last_animation(ui: &mut SceneProxy) -> v1::Animate {
    let transaction = ui.take_transaction().expect("a transaction");
    match transaction.operations.last().and_then(|op| op.kind.clone()) {
        Some(Kind::Animate(animate)) => animate,
        other => panic!("not an animation: {other:?}"),
    }
}

#[test]
fn transitions_count_plays_as_repeats() {
    let mut ui = SceneProxy::new();
    let layer = ui.create_layer(Props::new());
    let fade = Transition::new(100, crate::easing::LINEAR);
    ui.animate(layer, Props::new().opacity(0.5), fade.plays(3));
    let animate = last_animation(&mut ui);
    assert_eq!((animate.repeat_count, animate.repeat_forever), (2, false));
    ui.animate(layer, Props::new().opacity(0.5), fade.forever());
    assert!(last_animation(&mut ui).repeat_forever);
}

#[test]
#[should_panic(expected = "plays at least once")]
fn a_transition_plays_at_least_once() {
    let _ = Transition::new(100, crate::easing::LINEAR).plays(0);
}

#[test]
fn keyframe_offsets_increase_strictly_between_0_and_1() {
    let at = |offsets: &[f32]| {
        std::panic::catch_unwind(|| {
            offsets.iter().fold(Keyframes::new(), |keyframes, &offset| {
                keyframes.at(offset, Props::new().opacity(0.5))
            })
        })
        .is_ok()
    };
    assert!(at(&[0.25, 0.75]));
    assert!(!at(&[0.0]));
    assert!(!at(&[1.0]));
    assert!(!at(&[f32::NAN]));
    assert!(!at(&[0.5, 0.5]));
    assert!(!at(&[0.5, 0.25]));
}

#[test]
fn eased_segments_number_one_more_than_the_keyframes() {
    let mut ui = SceneProxy::new();
    let layer = ui.create_layer(Props::new());
    let linear = Transition::new(100, crate::easing::LINEAR);
    let through = |keyframes: Keyframes| keyframes.ease_each(crate::easing::EASE_IN_OUT);
    ui.animate_through(
        layer,
        Props::new(),
        through(
            Keyframes::new()
                .at(0.3, Props::new().opacity(0.2))
                .at(0.6, Props::new().opacity(0.8)),
        ),
        Props::new().opacity(1.0),
        linear,
    );
    assert_eq!(last_animation(&mut ui).keyframe_easings.len(), 3);
    // Without keyframes there are no segments to ease.
    ui.animate_through(
        layer,
        Props::new(),
        through(Keyframes::new()),
        Props::new().opacity(1.0),
        linear,
    );
    assert!(last_animation(&mut ui).keyframe_easings.is_empty());
}

#[test]
fn a_child_moved_away_survives_its_old_parent() {
    let mut ui = SceneProxy::new();
    let mut scene = Scene::new();
    let (a, b, c) = (
        ui.create_layer(Props::new()),
        ui.create_layer(Props::new()),
        ui.create_layer(Props::new()),
    );
    let root = ui.create_layer(Props::new());
    ui.set_children(root, &[a, b]);
    ui.set_root(root);
    ui.set_children(a, &[c]);
    ui.set_children(b, &[c]);
    ui.remove(a);
    apply(&mut ui, &mut scene);
    assert!(ui.exists(c));
    assert!(ui.is_within(c, b));
    assert_eq!(scene.layer_count(), ui.layer_count());
    // A child dropped from a list stays, without a parent.
    ui.set_children(b, &[]);
    apply(&mut ui, &mut scene);
    assert!(ui.exists(c));
    assert!(!ui.is_within(c, b));
}

#[test]
fn looks_reach_the_display() {
    let mut ui = SceneProxy::new();
    let mut scene = Scene::new();
    let layer = ui.create_layer(Props::new().frame(rect(0.0, 0.0, 10.0, 10.0)));
    ui.set_root(layer);
    let quick = Transition::new(50, crate::easing::EASE_OUT);
    let pressed = Look::new(Props::new().opacity(0.5), quick, quick);
    ui.set_looks(layer, None, Some(pressed));
    let transaction = ui.take_transaction().expect("a transaction");
    match transaction.operations.last().and_then(|op| op.kind.clone()) {
        Some(Kind::SetLooks(looks)) => {
            assert_eq!(looks.layer_id, layer.get());
            assert!(looks.hover.is_none());
            assert_eq!(looks.pressed.expect("pressed").enter_ms, 50);
        }
        other => panic!("not looks: {other:?}"),
    }
    scene.apply(&transaction, 0.0).expect("display rejected");
}

#[test]
fn gesture_values_reach_the_display() {
    let mut ui = SceneProxy::new();
    let mut scene = Scene::new();
    let handle = ui.create_layer(Props::new().frame(rect(0.0, 0.0, 100.0, 10.0)));
    let knob = ui.create_layer(Props::new().frame(rect(0.0, 0.0, 10.0, 10.0)));
    ui.set_children(handle, &[knob]);
    ui.set_root(handle);
    let gesture = GestureValue::vertical(0.0, 100.0, 2.0).bind(
        knob,
        Props::new().opacity(0.0),
        Props::new().opacity(1.0),
    );
    ui.set_gesture_value(handle, gesture);
    let transaction = ui.take_transaction().expect("a transaction");
    match transaction.operations.last().and_then(|op| op.kind.clone()) {
        Some(Kind::SetGestureValue(op)) => {
            assert_eq!(op.layer_id, handle.get());
            assert_eq!(op.axis(), v1::set_gesture_value::Axis::Y);
            assert_eq!(op.value, 1.0, "clamped");
            assert_eq!(op.bindings[0].layer_id, knob.get());
        }
        other => panic!("not a gesture value: {other:?}"),
    }
    scene.apply(&transaction, 0.0).expect("display rejected");
}

#[test]
fn snap_points_and_taps_reach_the_display() {
    let mut ui = SceneProxy::new();
    let mut scene = Scene::new();
    let handle = ui.create_layer(Props::new().frame(rect(0.0, 0.0, 100.0, 10.0)));
    ui.set_root(handle);
    let quick = Transition::new(100, crate::easing::EASE_OUT);
    let gesture = GestureValue::horizontal(0.0, 100.0, 0.0)
        .relative()
        .snap_points(&[0.0, 1.0])
        .tap_to_next_snap_point()
        .transition(quick);
    ui.set_gesture_value(handle, gesture);
    let transaction = ui.take_transaction().expect("a transaction");
    match transaction.operations.last().and_then(|op| op.kind.clone()) {
        Some(Kind::SetGestureValue(op)) => {
            assert!(op.relative);
            assert_eq!(op.snap_points, [0.0, 1.0]);
            assert_eq!(op.tap(), v1::set_gesture_value::Tap::NextSnapPoint);
            assert_eq!(op.transition_ms, 100);
        }
        other => panic!("not a gesture value: {other:?}"),
    }
    scene.apply(&transaction, 0.0).expect("display rejected");
}

#[test]
fn momentum_and_the_wheel_reach_the_display() {
    let mut ui = SceneProxy::new();
    let mut scene = Scene::new();
    let handle = ui.create_layer(Props::new().frame(rect(0.0, 0.0, 100.0, 100.0)));
    ui.set_root(handle);
    let gesture = GestureValue::vertical(0.0, -400.0, 0.0)
        .relative()
        .momentum(crate::Deceleration::NORMAL)
        .wheel()
        .rubber_band(100.0);
    ui.set_gesture_value(handle, gesture);
    let transaction = ui.take_transaction().expect("a transaction");
    match transaction.operations.last().and_then(|op| op.kind.clone()) {
        Some(Kind::SetGestureValue(op)) => {
            assert_eq!(op.deceleration_rate, 0.998);
            assert!(op.wheel);
            assert_eq!(op.rubber_band, 100.0);
        }
        other => panic!("not a gesture value: {other:?}"),
    }
    scene.apply(&transaction, 0.0).expect("display rejected");
    // Wheeling down 100 scrolls a quarter of the way.
    assert!(scene.wheel(Some(handle.get()), (0.0, 100.0), 0.0));
    let events = scene.take_gesture_events();
    assert_eq!(events.last().map(|event| event.value), Some(0.25));
}

#[test]
#[should_panic(expected = "a rubber band's length is not negative")]
fn a_rubber_band_has_a_length() {
    let _ = GestureValue::vertical(0.0, 1.0, 0.0).rubber_band(-1.0);
}

#[test]
#[should_panic(expected = "a deceleration rate is from 0.9 to below 1")]
fn a_deceleration_rate_is_below_1() {
    crate::Deceleration::new(1.0);
}

#[test]
#[should_panic(expected = "snap points are from 0 to 1")]
fn snap_points_are_from_0_to_1() {
    GestureValue::horizontal(0.0, 1.0, 0.0).snap_points(&[2.0]);
}

#[test]
#[should_panic(expected = "the same properties at both ends")]
fn a_binding_sets_the_same_properties_at_both_ends() {
    let mut ui = SceneProxy::new();
    let layer = ui.create_layer(Props::new());
    GestureValue::horizontal(0.0, 1.0, 0.0).bind(
        layer,
        Props::new().opacity(0.0),
        Props::new().background_color(crate::hex(0)),
    );
}

#[test]
#[should_panic(expected = "two different finite ends")]
fn a_gesture_value_needs_two_ends() {
    GestureValue::horizontal(5.0, 5.0, 0.0);
}

#[test]
#[should_panic(expected = "a look sets only")]
fn a_look_cannot_set_other_properties() {
    let quick = Transition::new(50, crate::easing::EASE_OUT);
    Look::new(Props::new().corner_radius(4.0), quick, quick);
}

#[test]
#[should_panic(expected = "without a delay")]
fn a_look_fades_once_without_a_delay() {
    let quick = Transition::new(50, crate::easing::EASE_OUT);
    Look::new(Props::new().opacity(0.5), quick.delay(10), quick);
}
