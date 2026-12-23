//! Hover and pressed looks.

use super::*;

fn look(properties: v1::LayerProperties) -> v1::Look {
    v1::Look {
        properties: Some(properties),
        enter_ms: 100,
        enter_easing: None,
        exit_ms: 200,
        exit_easing: None,
    }
}

fn set_looks(layer_id: u32, hover: Option<v1::Look>, pressed: Option<v1::Look>) -> v1::Operation {
    v1::Operation {
        kind: Some(Kind::SetLooks(v1::SetLooks {
            layer_id,
            hover,
            pressed,
        })),
    }
}

fn opacity(value: f32) -> v1::LayerProperties {
    v1::LayerProperties {
        opacity: Some(value),
        ..Default::default()
    }
}

#[test]
fn looks_are_set_and_removed() {
    let mut scene = small_tree();
    scene
        .apply(&tx(vec![set_looks(2, Some(look(opacity(0.5))), None)]), 0.0)
        .unwrap();
    let looks = scene.layers[&2].looks.as_ref().expect("set");
    assert_eq!(looks.hover.as_ref().unwrap().values.opacity, Some(0.5));
    assert!(looks.pressed.is_none());
    scene
        .apply(&tx(vec![set_looks(2, None, None)]), 0.0)
        .unwrap();
    assert!(scene.layers[&2].looks.is_none());
}

#[test]
fn a_look_may_set_only_some_properties() {
    let mut scene = small_tree();
    let radius = v1::LayerProperties {
        corner_radius: Some(4.0),
        ..Default::default()
    };
    let result = scene.apply(
        &tx(vec![
            set_looks(2, Some(look(opacity(0.5))), None),
            set_looks(3, None, Some(look(radius))),
        ]),
        0.0,
    );
    assert_eq!(result, Err(Error::NotALookProperty(3, "corner_radius")));
    // The whole transaction is rolled back.
    assert!(scene.layers[&2].looks.is_none());
}

#[test]
fn looks_need_a_layer_and_valid_values() {
    let mut scene = small_tree();
    let result = scene.apply(&tx(vec![set_looks(9, Some(look(opacity(0.5))), None)]), 0.0);
    assert_eq!(result, Err(Error::UnknownLayer(9)));
    let result = scene.apply(&tx(vec![set_looks(2, Some(look(opacity(2.0))), None)]), 0.0);
    assert_eq!(result, Err(Error::OutOfRange("opacity")));
}

fn color(red: f32, green: f32, blue: f32) -> v1::Color {
    v1::Color {
        red,
        green,
        blue,
        alpha: 1.0,
    }
}

fn background(color: v1::Color) -> v1::LayerProperties {
    v1::LayerProperties {
        background_color: Some(color),
        ..Default::default()
    }
}

/// The color layer 2 is drawn with at `now`: it is the fill at (11, 11).
fn color_of_2(scene: &Scene, now: f64) -> Color {
    draw(scene, now)
        .into_iter()
        .find(|(rect, _)| rect.x == 11.0 && rect.y == 11.0)
        .map(|(_, color)| color)
        .expect("layer 2 is drawn")
}

/// A scene whose layer 2 turns blue when hovered, fading in over 100 ms and
/// out over 200 ms, and green when pressed.
fn looking_tree() -> Scene {
    let mut scene = small_tree();
    let looks = set_looks(
        2,
        Some(look(background(color(0.0, 0.0, 1.0)))),
        Some(look(background(color(0.0, 1.0, 0.0)))),
    );
    scene.apply(&tx(vec![looks]), 0.0).unwrap();
    scene
}

#[test]
fn a_hover_look_fades_in_and_out() {
    let mut scene = looking_tree();
    assert!(scene.pointer(PointerPhase::Move, 1, Some(2), (0.0, 0.0), 0.0));
    let halfway = color_of_2(&scene, 50.0);
    assert!((halfway.red - 0.5).abs() < 1e-6 && (halfway.blue - 0.5).abs() < 1e-6);
    assert!(scene.draw(50.0, &mut Vec::new()), "fading keeps drawing");
    assert_eq!(color_of_2(&scene, 100.0).blue, 1.0);
    // Moving within the layer changes nothing.
    assert!(!scene.pointer(PointerPhase::Move, 1, Some(2), (0.0, 0.0), 150.0));
    assert!(scene.pointer(PointerPhase::Move, 1, None, (0.0, 0.0), 1000.0));
    assert!((color_of_2(&scene, 1100.0).blue - 0.5).abs() < 1e-6);
    assert_eq!(color_of_2(&scene, 1200.0).red, 1.0);
    assert!(!scene.draw(1200.0, &mut Vec::new()));
}

#[test]
fn a_pressed_look_follows_the_pointer_and_wins_over_hover() {
    let mut scene = looking_tree();
    scene.pointer(PointerPhase::Move, 1, Some(2), (0.0, 0.0), 0.0);
    scene.pointer(PointerPhase::Down, 1, Some(2), (0.0, 0.0), 1000.0);
    // Pressed, not hovered: green.
    let pressed = color_of_2(&scene, 2000.0);
    assert_eq!((pressed.green, pressed.blue), (1.0, 0.0));
    // Off the layer while down: neither look.
    scene.pointer(PointerPhase::Move, 1, Some(3), (0.0, 0.0), 3000.0);
    assert_eq!(color_of_2(&scene, 4000.0).red, 1.0);
    scene.pointer(PointerPhase::Move, 1, Some(2), (0.0, 0.0), 5000.0);
    assert_eq!(color_of_2(&scene, 6000.0).green, 1.0);
    // Released over it: hovered again.
    scene.pointer(PointerPhase::Up, 1, Some(2), (0.0, 0.0), 7000.0);
    assert_eq!(color_of_2(&scene, 8000.0).blue, 1.0);
    scene.pointer(PointerPhase::Leave, 1, None, (0.0, 0.0), 9000.0);
    assert_eq!(color_of_2(&scene, 10000.0).red, 1.0);
}

#[test]
fn pressing_a_descendant_shows_an_ancestors_look() {
    let mut scene = small_tree();
    let fade_out = v1::LayerProperties {
        opacity: Some(0.0),
        ..Default::default()
    };
    scene
        .apply(&tx(vec![set_looks(1, None, Some(look(fade_out)))]), 0.0)
        .unwrap();
    scene.pointer(PointerPhase::Down, 1, Some(3), (0.0, 0.0), 0.0);
    assert!(
        draw(&scene, 1000.0).is_empty(),
        "the whole subtree faded out"
    );
    // Down on a layer outside the subtree shows nothing.
    scene.pointer(PointerPhase::Up, 1, None, (0.0, 0.0), 2000.0);
    scene.pointer(PointerPhase::Down, 2, None, (0.0, 0.0), 3000.0);
    assert_eq!(draw(&scene, 4000.0).len(), 3);
}

#[test]
fn a_look_shows_over_what_the_app_sets_meanwhile() {
    let mut scene = looking_tree();
    scene.pointer(PointerPhase::Move, 1, Some(2), (0.0, 0.0), 0.0);
    let gray = v1::Operation {
        kind: Some(Kind::SetLayer(v1::SetLayer {
            id: 2,
            properties: Some(background(color(0.5, 0.5, 0.5))),
            children: None,
        })),
    };
    scene.apply(&tx(vec![gray]), 500.0).unwrap();
    assert_eq!(color_of_2(&scene, 600.0).blue, 1.0, "the look stays on top");
    scene.pointer(PointerPhase::Leave, 1, None, (0.0, 0.0), 1000.0);
    assert_eq!(color_of_2(&scene, 2000.0).red, 0.5, "the new value shows");
}

#[test]
fn removing_a_hovered_layer_ends_its_look() {
    let mut scene = looking_tree();
    scene.pointer(PointerPhase::Move, 1, Some(2), (0.0, 0.0), 0.0);
    scene.apply(&tx(vec![remove(2)]), 100.0).unwrap();
    assert!(scene.pointers.hovered.is_empty());
}
