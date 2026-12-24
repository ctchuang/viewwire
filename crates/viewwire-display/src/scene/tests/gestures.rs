//! Gesture values and their bindings.

use super::*;

fn translate_x(x: f32) -> v1::LayerProperties {
    v1::LayerProperties {
        transform: Some(v1::Transform {
            translate_x: x,
            ..Default::default()
        }),
        ..Default::default()
    }
}

/// A gesture value on layer 1, from x = 10 to x = 90 in its coordinates,
/// that moves layer 2 from 0 to 80 to the right.
fn gesture(value: f32, bindings: Vec<v1::GestureBinding>) -> v1::Operation {
    v1::Operation {
        kind: Some(Kind::SetGestureValue(v1::SetGestureValue {
            layer_id: 1,
            axis: v1::set_gesture_value::Axis::X.into(),
            start: 10.0,
            end: 90.0,
            value,
            bindings,
            ..Default::default()
        })),
    }
}

/// The gesture value of [`gesture`] as a toggle's: relative, settling on 0
/// or 1 in 100 ms, and flipped by a tap.
fn switch(value: f32) -> v1::Operation {
    let mut op = gesture(value, vec![knob()]);
    if let Some(Kind::SetGestureValue(op)) = &mut op.kind {
        op.relative = true;
        op.snap_points = vec![1.0, 0.0];
        op.tap = v1::set_gesture_value::Tap::NextSnapPoint.into();
        op.transition_ms = 100;
    }
    op
}

fn switch_tree(value: f32) -> Scene {
    let mut scene = small_tree();
    scene.apply(&tx(vec![switch(value)]), 0.0).unwrap();
    scene
}

/// Where layer 2 is drawn at `now`.
fn x_of_2_at(scene: &Scene, now: f64) -> f32 {
    draw(scene, now)
        .into_iter()
        .find(|(rect, _)| rect.y == 11.0)
        .map(|(rect, _)| rect.x)
        .expect("layer 2 is drawn")
}

fn knob() -> v1::GestureBinding {
    v1::GestureBinding {
        layer_id: 2,
        at_start: Some(translate_x(0.0)),
        at_end: Some(translate_x(80.0)),
    }
}

/// Where layer 2 is drawn: it is the fill that is 5 wide and at y = 11.
fn x_of_2(scene: &Scene) -> f32 {
    x_of_2_at(scene, 0.0)
}

fn sliding_tree(value: f32) -> Scene {
    let mut scene = small_tree();
    scene
        .apply(&tx(vec![gesture(value, vec![knob()])]), 0.0)
        .unwrap();
    scene
}

#[test]
fn a_bound_layer_shows_the_value_the_app_sets() {
    let mut scene = sliding_tree(0.25);
    assert_eq!(x_of_2(&scene), 11.0 + 20.0);
    scene
        .apply(&tx(vec![gesture(1.0, vec![knob()])]), 0.0)
        .unwrap();
    assert_eq!(x_of_2(&scene), 11.0 + 80.0);
}

#[test]
fn dragging_the_handle_changes_the_value_and_reports_it() {
    let mut scene = sliding_tree(0.0);
    // Layer 1 is at x = 10 on screen, so x = 60 is 50 in its coordinates.
    assert!(scene.pointer(PointerPhase::Down, 1, Some(1), (60.0, 50.0), 0.0));
    assert_eq!(x_of_2(&scene), 11.0 + 40.0);
    // Far past the end, the value stops at 1.
    assert!(scene.pointer(PointerPhase::Move, 1, None, (500.0, 50.0), 0.0));
    assert_eq!(x_of_2(&scene), 11.0 + 80.0);
    // Moving on beyond the end changes nothing.
    assert!(!scene.pointer(PointerPhase::Move, 1, None, (600.0, 50.0), 0.0));
    scene.pointer(PointerPhase::Up, 1, None, (600.0, 50.0), 0.0);
    let events = scene.take_gesture_events();
    let phases: Vec<_> = events
        .iter()
        .map(|event| (event.phase, event.value))
        .collect();
    assert_eq!(
        phases,
        [
            (GesturePhase::Began, 0.5),
            (GesturePhase::Changed, 1.0),
            (GesturePhase::Ended, 1.0)
        ]
    );
    assert!(events.iter().all(|event| event.layer == 1));
    // The pointer no longer drags it.
    scene.pointer(PointerPhase::Move, 1, None, (20.0, 50.0), 0.0);
    assert!(scene.take_gesture_events().is_empty());
}

#[test]
fn changes_the_app_has_not_heard_are_reported_once() {
    let mut scene = sliding_tree(0.0);
    scene.pointer(PointerPhase::Down, 1, Some(1), (20.0, 50.0), 0.0);
    scene.pointer(PointerPhase::Move, 1, None, (30.0, 50.0), 0.0);
    scene.pointer(PointerPhase::Move, 1, None, (70.0, 50.0), 0.0);
    let events = scene.take_gesture_events();
    let phases: Vec<_> = events
        .iter()
        .map(|event| (event.phase, event.value))
        .collect();
    assert_eq!(
        phases,
        [(GesturePhase::Began, 0.0), (GesturePhase::Changed, 0.625)]
    );
}

#[test]
fn a_press_on_a_descendant_starts_the_gesture() {
    let mut scene = sliding_tree(0.0);
    scene.pointer(PointerPhase::Down, 1, Some(3), (20.0, 50.0), 0.0);
    assert_eq!(scene.take_gesture_events()[0].phase, GesturePhase::Began);
    // A second pointer cannot take a handle that is being dragged.
    scene.pointer(PointerPhase::Down, 2, Some(1), (90.0, 50.0), 0.0);
    scene.pointer(PointerPhase::Move, 2, Some(1), (95.0, 50.0), 0.0);
    assert!(scene.take_gesture_events().is_empty());
}

#[test]
fn the_app_cannot_move_a_value_that_is_being_dragged() {
    let mut scene = sliding_tree(0.0);
    scene.pointer(PointerPhase::Down, 1, Some(1), (60.0, 50.0), 0.0);
    scene
        .apply(&tx(vec![gesture(1.0, vec![knob()])]), 0.0)
        .unwrap();
    assert_eq!(x_of_2(&scene), 11.0 + 40.0);
    // The drag goes on with the new gesture value.
    scene.pointer(PointerPhase::Move, 1, None, (20.0, 50.0), 0.0);
    assert_eq!(x_of_2(&scene), 11.0);
    scene.pointer(PointerPhase::Up, 1, None, (20.0, 50.0), 0.0);
    scene
        .apply(&tx(vec![gesture(1.0, vec![knob()])]), 0.0)
        .unwrap();
    assert_eq!(x_of_2(&scene), 11.0 + 80.0);
}

#[test]
fn removing_the_handle_or_the_binding_restores_the_layers_values() {
    let mut scene = sliding_tree(1.0);
    scene
        .apply(&tx(vec![gesture(1.0, Vec::new())]), 0.0)
        .unwrap();
    assert_eq!(x_of_2(&scene), 11.0, "unbound");
    let mut scene = sliding_tree(1.0);
    // Layer 2 leaves layer 1, which is then removed.
    let tree = tx(vec![
        set_layer(4, rect(0.0, 0.0, 200.0, 200.0), Some(vec![2])),
        remove(1),
        set_root(4),
    ]);
    scene.apply(&tree, 0.0).unwrap();
    assert!(scene.layers[&2].binding.is_none());
}

#[test]
fn rejects_invalid_gesture_values() {
    let mut scene = small_tree();
    let mut empty_range = gesture(0.0, Vec::new());
    if let Some(Kind::SetGestureValue(op)) = &mut empty_range.kind {
        op.end = op.start;
    }
    assert_eq!(
        scene.apply(&tx(vec![empty_range]), 0.0),
        Err(Error::OutOfRange("gesture value range"))
    );
    let mismatched = v1::GestureBinding {
        at_end: Some(v1::LayerProperties {
            opacity: Some(1.0),
            ..Default::default()
        }),
        ..knob()
    };
    assert_eq!(
        scene.apply(&tx(vec![gesture(0.0, vec![mismatched])]), 0.0),
        Err(Error::MismatchedBinding(2))
    );
    let unknown = v1::GestureBinding {
        layer_id: 9,
        ..knob()
    };
    assert_eq!(
        scene.apply(&tx(vec![gesture(0.0, vec![unknown])]), 0.0),
        Err(Error::UnknownLayer(9))
    );
    let many = vec![knob(); MAX_BINDINGS + 1];
    assert_eq!(
        scene.apply(&tx(vec![gesture(0.0, many)]), 0.0),
        Err(Error::OutOfRange("number of bindings"))
    );
    assert_eq!(
        scene.apply(&tx(vec![gesture(1.5, Vec::new())]), 0.0),
        Err(Error::OutOfRange("value"))
    );
}

#[test]
fn a_relative_value_moves_from_where_it_is() {
    let mut scene = sliding_tree(0.5);
    if let Some(Kind::SetGestureValue(op)) = &mut gesture(0.5, vec![knob()]).kind {
        op.relative = true;
        let set = v1::Operation {
            kind: Some(Kind::SetGestureValue(op.clone())),
        };
        scene.apply(&tx(vec![set]), 0.0).unwrap();
    }
    // A press at the start does not move it there.
    scene.pointer(PointerPhase::Down, 1, Some(1), (20.0, 50.0), 0.0);
    assert_eq!(x_of_2(&scene), 11.0 + 40.0);
    // 20 to the right is a quarter of the range.
    scene.pointer(PointerPhase::Move, 1, None, (40.0, 50.0), 0.0);
    assert_eq!(x_of_2(&scene), 11.0 + 60.0);
    // It still stops at the end.
    scene.pointer(PointerPhase::Move, 1, None, (400.0, 50.0), 0.0);
    assert_eq!(x_of_2(&scene), 11.0 + 80.0);
}

#[test]
fn a_release_settles_on_the_nearest_snap_point() {
    let mut scene = switch_tree(0.0);
    scene.pointer(PointerPhase::Down, 1, Some(1), (20.0, 50.0), 0.0);
    scene.pointer(PointerPhase::Move, 1, None, (70.0, 50.0), 0.0);
    scene.take_gesture_events();
    scene.pointer(PointerPhase::Up, 1, None, (70.0, 50.0), 0.0);
    let ended = scene.take_gesture_events();
    assert_eq!((ended[0].phase, ended[0].value), (GesturePhase::Ended, 1.0));
    // It moves there with the transition, from 50 of 80 to 80.
    assert_eq!(x_of_2_at(&scene, 0.0), 11.0 + 50.0);
    let mut out = Vec::new();
    assert!(scene.draw(50.0, &mut out), "still moving");
    assert_eq!(x_of_2_at(&scene, 50.0), 11.0 + 65.0);
    assert_eq!(x_of_2_at(&scene, 100.0), 11.0 + 80.0);
    assert!(!scene.draw(100.0, &mut out));
}

#[test]
fn a_tap_moves_to_the_next_snap_point() {
    let mut scene = switch_tree(0.0);
    for (expected, now) in [(1.0, 0.0), (0.0, 200.0)] {
        // A tap may move a little.
        scene.pointer(PointerPhase::Down, 1, Some(1), (20.0, 50.0), now);
        scene.pointer(PointerPhase::Move, 1, None, (23.0, 50.0), now);
        scene.pointer(PointerPhase::Up, 1, None, (23.0, 50.0), now);
        let events = scene.take_gesture_events();
        let ended = events.last().expect("an end");
        assert_eq!((ended.phase, ended.value), (GesturePhase::Ended, expected));
    }
    assert_eq!(x_of_2_at(&scene, 300.0), 11.0);
}

#[test]
fn a_press_stops_a_settling_value_where_it_is_shown() {
    let mut scene = switch_tree(0.0);
    scene.pointer(PointerPhase::Down, 1, Some(1), (20.0, 50.0), 0.0);
    scene.pointer(PointerPhase::Up, 1, None, (20.0, 50.0), 0.0);
    // Halfway to 1, a press holds it there.
    scene.pointer(PointerPhase::Down, 1, Some(1), (20.0, 50.0), 50.0);
    assert_eq!(x_of_2_at(&scene, 100.0), 11.0 + 40.0);
}

#[test]
fn the_app_moves_a_value_with_its_transition() {
    let mut scene = switch_tree(0.0);
    scene.apply(&tx(vec![switch(1.0)]), 0.0).unwrap();
    assert_eq!(x_of_2_at(&scene, 50.0), 11.0 + 40.0);
    assert_eq!(x_of_2_at(&scene, 100.0), 11.0 + 80.0);
}

#[test]
fn rejects_invalid_snap_points() {
    let mut scene = small_tree();
    let mut op = switch(0.0);
    if let Some(Kind::SetGestureValue(op)) = &mut op.kind {
        op.snap_points = vec![0.5; MAX_SNAP_POINTS + 1];
    }
    assert_eq!(
        scene.apply(&tx(vec![op]), 0.0),
        Err(Error::OutOfRange("number of snap points"))
    );
    let mut op = switch(0.0);
    if let Some(Kind::SetGestureValue(op)) = &mut op.kind {
        op.snap_points = vec![1.5];
    }
    assert_eq!(
        scene.apply(&tx(vec![op]), 0.0),
        Err(Error::OutOfRange("snap point"))
    );
}

#[test]
fn a_value_at_an_end_shows_exactly_what_the_binding_says() {
    let mut scene = small_tree();
    let color = |red: f32| v1::LayerProperties {
        background_color: Some(v1::Color {
            red,
            green: 0.0,
            blue: 0.0,
            alpha: 1.0,
        }),
        ..Default::default()
    };
    let tint = v1::GestureBinding {
        layer_id: 2,
        at_start: Some(color(0.1)),
        at_end: Some(color(0.8)),
    };
    scene
        .apply(&tx(vec![gesture(1.0, vec![tint])]), 0.0)
        .unwrap();
    let drawn = draw(&scene, 0.0);
    let (_, fill) = drawn.iter().find(|(rect, _)| rect.y == 11.0).unwrap();
    assert_eq!(fill.red, 0.8);
}

/// The gesture value of [`gesture`] as a scroll view's: relative, with
/// momentum at `rate`, taking the wheel.
fn scroller(value: f32, rate: f32) -> v1::Operation {
    let mut op = gesture(value, vec![knob()]);
    if let Some(Kind::SetGestureValue(op)) = &mut op.kind {
        op.relative = true;
        op.deceleration_rate = rate;
        op.wheel = true;
    }
    op
}

fn scroller_tree(rate: f32) -> Scene {
    let mut scene = small_tree();
    scene.apply(&tx(vec![scroller(0.0, rate)]), 0.0).unwrap();
    scene
}

/// Drags the value of [`scroller_tree`] 20 to the right in 20 ms, a
/// quarter of its range at 1 logical pixel per millisecond, and releases
/// it. Returns the value it will stop at.
fn flick(scene: &mut Scene) -> f32 {
    scene.pointer(PointerPhase::Down, 1, Some(1), (20.0, 50.0), 0.0);
    scene.pointer(PointerPhase::Move, 1, None, (30.0, 50.0), 10.0);
    scene.pointer(PointerPhase::Move, 1, None, (40.0, 50.0), 20.0);
    scene.pointer(PointerPhase::Up, 1, None, (40.0, 50.0), 20.0);
    let events = scene.take_gesture_events();
    let ended = events.last().expect("an end");
    assert_eq!(ended.phase, GesturePhase::Ended);
    ended.value
}

#[test]
fn a_released_value_coasts_and_slows_down() {
    let mut scene = scroller_tree(0.95);
    let stop = flick(&mut scene);
    // The speed, 1/80 per millisecond, times 1 / -ln(0.95), less the
    // distance it would go below the minimum speed.
    let expected = 0.25 + 0.0125 * (1.0 - 0.02) / -(0.95f32.ln());
    assert!((stop - expected).abs() < 1e-4, "{stop}");
    // It goes on from where it was released, ever more slowly.
    let at = |now| (x_of_2_at(&scene, now) - 11.0) / 80.0;
    assert_eq!(at(20.0), 0.25);
    let (a, b, c) = (at(30.0), at(40.0), at(50.0));
    assert!(0.25 < a && a < b && b < c && c < stop);
    assert!(b - a < a - 0.25);
    let mut out = Vec::new();
    assert!(scene.draw(50.0, &mut out), "still moving");
    assert!((at(200.0) - stop).abs() < 1e-6);
    assert!(!scene.draw(200.0, &mut out));
}

#[test]
fn coasting_stops_at_the_end() {
    let mut scene = scroller_tree(0.998);
    assert_eq!(flick(&mut scene), 1.0);
    assert_eq!(x_of_2_at(&scene, 1000.0), 11.0 + 80.0);
}

#[test]
fn a_value_held_still_before_its_release_does_not_coast() {
    let mut scene = scroller_tree(0.95);
    scene.pointer(PointerPhase::Down, 1, Some(1), (20.0, 50.0), 0.0);
    scene.pointer(PointerPhase::Move, 1, None, (40.0, 50.0), 20.0);
    scene.pointer(PointerPhase::Up, 1, None, (40.0, 50.0), 200.0);
    let events = scene.take_gesture_events();
    assert_eq!(events.last().map(|event| event.value), Some(0.25));
    let mut out = Vec::new();
    assert!(!scene.draw(200.0, &mut out));
}

#[test]
fn momentum_settles_on_the_snap_point_nearest_where_it_would_stop() {
    let mut scene = small_tree();
    let mut op = scroller(0.0, 0.95);
    if let Some(Kind::SetGestureValue(op)) = &mut op.kind {
        op.snap_points = vec![0.0, 0.5, 1.0];
        op.transition_ms = 100;
    }
    scene.apply(&tx(vec![op]), 0.0).unwrap();
    // Released at 0.25, nearer 0, it would coast to about 0.49.
    assert_eq!(flick(&mut scene), 0.5);
    assert_eq!(x_of_2_at(&scene, 200.0), 11.0 + 40.0);
}

#[test]
fn the_app_setting_where_a_value_coasts_to_does_not_stop_it() {
    let mut scene = scroller_tree(0.95);
    let stop = flick(&mut scene);
    let before = x_of_2_at(&scene, 30.0);
    scene.apply(&tx(vec![scroller(stop, 0.95)]), 25.0).unwrap();
    assert_eq!(x_of_2_at(&scene, 30.0), before);
    // A different value does.
    scene.apply(&tx(vec![scroller(0.0, 0.95)]), 30.0).unwrap();
    assert_eq!(x_of_2_at(&scene, 30.0), 11.0);
}

#[test]
fn a_press_stops_a_coasting_value() {
    let mut scene = scroller_tree(0.95);
    flick(&mut scene);
    let shown = x_of_2_at(&scene, 30.0);
    scene.pointer(PointerPhase::Down, 1, Some(1), (60.0, 50.0), 30.0);
    assert_eq!(x_of_2_at(&scene, 300.0), shown);
}

#[test]
fn a_wheel_moves_a_value_as_dragging_the_other_way_would() {
    let mut scene = scroller_tree(0.95);
    // Wheeling 20 to the left is dragging 20 to the right: a quarter.
    assert!(scene.wheel(Some(3), (-20.0, 0.0), 0.0));
    assert_eq!(x_of_2(&scene), 11.0 + 20.0);
    // Its other axis, and a value that does not take the wheel, do not
    // move.
    assert!(!scene.wheel(Some(3), (0.0, 30.0), 0.0));
    scene.wheel(Some(3), (-20.0, 0.0), 0.0);
    // The app hears the turns it has not heard yet as one gesture.
    let events: Vec<_> = scene
        .take_gesture_events()
        .iter()
        .map(|event| (event.phase, event.value))
        .collect();
    assert_eq!(
        events,
        [(GesturePhase::Began, 0.25), (GesturePhase::Ended, 0.5)]
    );
    // It stops at the end.
    assert!(scene.wheel(Some(1), (-500.0, 0.0), 0.0));
    assert!(!scene.wheel(Some(1), (-500.0, 0.0), 0.0));
    assert_eq!(x_of_2(&scene), 11.0 + 80.0);

    scene
        .apply(&tx(vec![gesture(0.0, vec![knob()])]), 0.0)
        .unwrap();
    assert!(!scene.wheel(Some(1), (-20.0, 0.0), 0.0));
}

#[test]
fn rejects_invalid_deceleration_rates() {
    let mut scene = small_tree();
    assert_eq!(
        scene.apply(&tx(vec![scroller(0.0, f32::NAN)]), 0.0),
        Err(Error::NonFinite("deceleration rate"))
    );
    for rate in [0.5, 1.0, -0.99] {
        assert_eq!(
            scene.apply(&tx(vec![scroller(0.0, rate)]), 0.0),
            Err(Error::OutOfRange("deceleration rate")),
            "{rate}"
        );
    }
}

/// [`scroller_tree`] whose value can be pulled up to 40 beyond its ends.
fn elastic_tree(value: f32, rate: f32) -> Scene {
    let mut op = scroller(value, rate);
    if let Some(Kind::SetGestureValue(op)) = &mut op.kind {
        op.rubber_band = 40.0;
    }
    let mut scene = small_tree();
    scene.apply(&tx(vec![op]), 0.0).unwrap();
    scene
}

/// Where layer 2 is drawn when the value is 1.
const END: f32 = 11.0 + 80.0;

#[test]
fn a_value_is_pulled_beyond_its_end_on_a_rubber_band() {
    let mut scene = elastic_tree(1.0, 0.95);
    scene.pointer(PointerPhase::Down, 1, Some(1), (50.0, 50.0), 0.0);
    // 40 beyond the end, it has followed by 40 * (1 - 1 / 1.55).
    scene.pointer(PointerPhase::Move, 1, None, (90.0, 50.0), 10.0);
    let pulled = x_of_2_at(&scene, 10.0) - END;
    assert!(
        (pulled - 40.0 * (1.0 - 1.0 / 1.55)).abs() < 1e-3,
        "{pulled}"
    );
    // However far the pointer goes, it stays within the band's length.
    scene.pointer(PointerPhase::Move, 1, None, (1050.0, 50.0), 20.0);
    let far = x_of_2_at(&scene, 20.0) - END;
    assert!(pulled < far && far < 40.0, "{far}");
    scene.pointer(PointerPhase::Move, 1, None, (90.0, 50.0), 30.0);

    // Held still and released, it springs back to the end and rests there.
    scene.pointer(PointerPhase::Move, 1, None, (90.0, 50.0), 300.0);
    scene.pointer(PointerPhase::Up, 1, None, (90.0, 50.0), 400.0);
    let at = |now| x_of_2_at(&scene, now) - END;
    assert!((at(400.0) - pulled).abs() < 1e-3);
    let (a, b, c) = (at(450.0), at(500.0), at(600.0));
    assert!(pulled > a && a > b && b > c && c > 0.0, "{a} {b} {c}");
    assert_eq!(at(3000.0), 0.0);
    let mut out = Vec::new();
    assert!(scene.draw(500.0, &mut out), "it is still moving");
    assert!(!scene.draw(3000.0, &mut out));

    // The app hears only where the value rests.
    let events: Vec<_> = (scene.take_gesture_events().iter())
        .map(|event| (event.phase, event.value))
        .collect();
    assert_eq!(
        events,
        [(GesturePhase::Began, 1.0), (GesturePhase::Ended, 1.0)]
    );
}

#[test]
fn a_value_that_coasts_into_its_end_bounces() {
    let mut scene = elastic_tree(0.5, 0.97);
    // It would coast beyond the end, so it stops there for the app.
    assert_eq!(flick(&mut scene), 1.0);
    let at = |now: f64| x_of_2_at(&scene, now) - END;
    let peak = (0..200)
        .map(|step| at(20.0 + f64::from(step) * 5.0))
        .fold(f32::MIN, f32::max);
    assert!(1.0 < peak && peak <= 40.0, "{peak}");
    assert_eq!(at(3000.0), 0.0);

    // Without a rubber band, it stops at the end.
    let mut scene = scroller_tree(0.97);
    scene.apply(&tx(vec![scroller(0.5, 0.97)]), 0.0).unwrap();
    flick(&mut scene);
    let peak = (0..200)
        .map(|step| x_of_2_at(&scene, 20.0 + f64::from(step) * 5.0) - END)
        .fold(f32::MIN, f32::max);
    assert_eq!(peak, 0.0);
}

#[test]
fn a_value_caught_while_it_springs_back_stays_under_the_pointer() {
    let mut scene = elastic_tree(1.0, 0.95);
    scene.pointer(PointerPhase::Down, 1, Some(1), (50.0, 50.0), 0.0);
    scene.pointer(PointerPhase::Move, 1, None, (90.0, 50.0), 10.0);
    scene.pointer(PointerPhase::Move, 1, None, (90.0, 50.0), 300.0);
    scene.pointer(PointerPhase::Up, 1, None, (90.0, 50.0), 400.0);
    let caught = x_of_2_at(&scene, 450.0);
    assert!(caught > END + 1.0);
    // It does not jump when it is caught, and gives way again from there.
    scene.pointer(PointerPhase::Down, 1, Some(1), (60.0, 50.0), 450.0);
    assert!((x_of_2_at(&scene, 450.0) - caught).abs() < 1e-3);
    scene.pointer(PointerPhase::Move, 1, None, (62.0, 50.0), 460.0);
    let moved = x_of_2_at(&scene, 460.0) - caught;
    assert!(0.0 < moved && moved < 2.0, "{moved}");
    // Dragged back inside, it follows the pointer 1:1 again.
    scene.pointer(PointerPhase::Move, 1, None, (-100.0, 50.0), 470.0);
    scene.pointer(PointerPhase::Move, 1, None, (-110.0, 50.0), 480.0);
    assert!(x_of_2_at(&scene, 480.0) < END);
}

#[test]
fn rejects_invalid_rubber_bands() {
    let rubber_band = |length: f32| {
        let mut op = scroller(0.0, 0.95);
        if let Some(Kind::SetGestureValue(op)) = &mut op.kind {
            op.rubber_band = length;
        }
        small_tree().apply(&tx(vec![op]), 0.0)
    };
    assert_eq!(rubber_band(f32::NAN), Err(Error::NonFinite("rubber band")));
    assert_eq!(rubber_band(-1.0), Err(Error::OutOfRange("rubber band")));
    assert_eq!(rubber_band(0.0), Ok(()));
}
