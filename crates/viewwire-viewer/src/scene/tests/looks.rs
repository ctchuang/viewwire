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
