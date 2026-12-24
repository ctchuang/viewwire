//! Debug-build checks that the app sends only values the display accepts.
//!
//! The display rejects a whole transaction for one invalid value, and
//! `SceneProxy` has already recorded the transaction by then, so the app and
//! the display fall out of step until the display reconnects. Catching the value where
//! the app makes it, with a message that names it, is far easier to debug.
//! The limits follow the Validation section of docs/protocol.md; the display
//! stays the authority, and release builds check nothing here.

use viewwire_protocol::v1;

const MAX_MAGNITUDE: f32 = 1e6;
const MAX_COLOR_COMPONENT: f32 = 16.0;
const MAX_SHADOW_RADIUS: f32 = 1000.0;
const MAX_LIGHT_STRENGTH: f32 = 10.0;
const MAX_SHININESS: f32 = 1000.0;
const MAX_GRADIENT_STOPS: usize = 8;
const MAX_LENS_STRENGTH: f32 = 0.9;
const MAX_TEXT_BYTES: usize = 4096;
const MAX_FAMILY_BYTES: usize = 64;
const MAX_FONT_SIZE: f32 = 1024.0;
const MAX_FONT_WEIGHT: u32 = 1000;
const MAX_IMAGE_URL_BYTES: usize = 2048;

/// Panics, in debug builds, if `props` holds a value the display would
/// reject.
pub(crate) fn props(props: &v1::LayerProperties) {
    if !cfg!(debug_assertions) {
        return;
    }
    if let Some(frame) = &props.frame {
        numbers("frame", &[frame.x, frame.y, frame.width, frame.height]);
        assert!(
            frame.width >= 0.0 && frame.height >= 0.0,
            "frame {frame:?} has a negative size"
        );
    }
    if let Some(opacity) = props.opacity {
        within("opacity", opacity, 0.0, 1.0);
    }
    for (what, color) in [
        ("background color", &props.background_color),
        ("text color", &props.text_color),
    ] {
        if let Some(color) = color {
            self::color(what, color);
        }
    }
    if let Some(text) = &props.text {
        self::text(text);
    }
    if let Some(t) = &props.transform {
        numbers(
            "transform",
            &[
                t.translate_x,
                t.translate_y,
                t.translate_z,
                t.rotate_x,
                t.rotate_y,
                t.rotate_z,
                t.scale_x.unwrap_or(1.0),
                t.scale_y.unwrap_or(1.0),
                t.anchor_x.unwrap_or(0.5),
                t.anchor_y.unwrap_or(0.5),
            ],
        );
    }
    if let Some(distance) = props.child_perspective {
        within("child perspective", distance, 0.0, MAX_MAGNITUDE);
    }
    if let Some(shadow) = &props.shadow {
        numbers("shadow offset", &[shadow.offset_x, shadow.offset_y]);
        within("shadow radius", shadow.radius, 0.0, MAX_SHADOW_RADIUS);
        if let Some(color) = &shadow.color {
            self::color("shadow color", color);
        }
    }
    if let Some(light) = &props.child_light {
        self::light(light);
    }
    if let Some(radius) = props.corner_radius {
        within("corner radius", radius, 0.0, MAX_MAGNITUDE);
    }
    if let Some(gradient) = &props.background_gradient {
        self::gradient(gradient);
    }
    if let Some(effect) = &props.subtree_effect {
        match &effect.kind {
            Some(v1::subtree_effect::Kind::Lens(lens)) => {
                within("lens strength", lens.strength, 0.0, MAX_LENS_STRENGTH);
                for radius in [lens.radius_x, lens.radius_y].into_iter().flatten() {
                    within("lens radius", radius, 0.0, 1.0);
                }
            }
            None => {}
        }
    }
    if let Some(image) = &props.background_image {
        let path = image.url.as_str();
        let allowed = |c: char| c.is_ascii_graphic() && c != '\\';
        assert!(
            path.is_empty()
                || (path.starts_with('/')
                    && !path.starts_with("//")
                    && path.len() <= MAX_IMAGE_URL_BYTES
                    && path.chars().all(allowed)),
            "background image {path:?} is not a path on the session's origin"
        );
    }
}

fn numbers(what: &str, values: &[f32]) {
    for &value in values {
        assert!(
            value.is_finite() && value.abs() <= MAX_MAGNITUDE,
            "{what} has {value}, which is not finite or above {MAX_MAGNITUDE} in magnitude"
        );
    }
}

fn within(what: &str, value: f32, min: f32, max: f32) {
    assert!(
        (min..=max).contains(&value),
        "{what} is {value}, outside {min} to {max}"
    );
}

fn color(what: &str, color: &v1::Color) {
    for component in [color.red, color.green, color.blue] {
        within(what, component, 0.0, MAX_COLOR_COMPONENT);
    }
    within(what, color.alpha, 0.0, 1.0);
}

fn text(text: &v1::Text) {
    assert!(
        text.content.len() <= MAX_TEXT_BYTES,
        "text of {} bytes is longer than {MAX_TEXT_BYTES}",
        text.content.len()
    );
    let Some(font) = &text.font else {
        return;
    };
    let allowed = |c: char| c.is_ascii_alphanumeric() || c == ' ' || c == '-';
    assert!(
        font.family.len() <= MAX_FAMILY_BYTES && font.family.chars().all(allowed),
        "font family {:?} is too long or has a character other than ASCII letters, digits, \
         spaces, and hyphens",
        font.family
    );
    within("font size", font.size, 0.0, MAX_FONT_SIZE);
    assert!(
        font.weight <= MAX_FONT_WEIGHT,
        "font weight {} is above {MAX_FONT_WEIGHT}",
        font.weight
    );
}

fn light(light: &v1::Light) {
    numbers(
        "light direction",
        &[light.direction_x, light.direction_y, light.direction_z],
    );
    for (what, strength) in [
        ("light diffuse", light.diffuse),
        ("light ambient", light.ambient),
        ("light specular", light.specular),
    ] {
        if let Some(strength) = strength {
            within(what, strength, 0.0, MAX_LIGHT_STRENGTH);
        }
    }
    if let Some(shininess) = light.shininess {
        within("light shininess", shininess, 1.0, MAX_SHININESS);
    }
    if let Some(brightness) = light.highlight_brightness {
        within(
            "light highlight brightness",
            brightness,
            1.0,
            MAX_COLOR_COMPONENT,
        );
    }
}

fn gradient(gradient: &v1::Gradient) {
    assert!(
        gradient.stops.len() <= MAX_GRADIENT_STOPS,
        "a gradient has {} stops, more than {MAX_GRADIENT_STOPS}",
        gradient.stops.len()
    );
    match &gradient.shape {
        Some(v1::gradient::Shape::Linear(linear)) => numbers(
            "gradient",
            &[linear.start_x, linear.start_y, linear.end_x, linear.end_y],
        ),
        Some(v1::gradient::Shape::Radial(radial)) => {
            numbers("gradient center", &[radial.center_x, radial.center_y]);
            within("gradient radius", radial.radius_x, 0.0, MAX_MAGNITUDE);
            within("gradient radius", radial.radius_y, 0.0, MAX_MAGNITUDE);
        }
        None => {}
    }
    let mut previous = 0.0;
    for stop in &gradient.stops {
        within("gradient stop position", stop.position, previous, 1.0);
        previous = stop.position;
        if let Some(color) = &stop.color {
            self::color("gradient stop color", color);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{Gradient, Props, SceneProxy, SubtreeEffect, rect, rgba};

    // Each case the display would reject panics in a debug build before the
    // transaction is sent.

    #[test]
    #[should_panic(expected = "opacity is 1.5")]
    fn an_opacity_above_one() {
        SceneProxy::new().create_layer(Props::new().opacity(1.5));
    }

    #[test]
    #[should_panic(expected = "negative size")]
    fn a_negative_frame() {
        SceneProxy::new().create_layer(Props::new().frame(rect(0.0, 0.0, -1.0, 1.0)));
    }

    #[test]
    #[should_panic(expected = "9 stops")]
    fn too_many_gradient_stops() {
        let gradient = (0..9).fold(Gradient::linear([0.0; 2], [1.0; 2]), |gradient, _| {
            gradient.stop(0.5, rgba(1.0, 1.0, 1.0, 1.0))
        });
        SceneProxy::new().create_layer(Props::new().background_gradient(gradient));
    }

    #[test]
    #[should_panic(expected = "gradient stop position")]
    fn gradient_stops_out_of_order() {
        let gradient = Gradient::linear([0.0; 2], [1.0; 2])
            .stop(0.6, rgba(1.0, 1.0, 1.0, 1.0))
            .stop(0.4, rgba(1.0, 1.0, 1.0, 1.0));
        SceneProxy::new().create_layer(Props::new().background_gradient(gradient));
    }

    #[test]
    #[should_panic(expected = "lens strength")]
    fn a_lens_too_strong() {
        SceneProxy::new().create_layer(Props::new().subtree_effect(SubtreeEffect::lens(0.95)));
    }

    #[test]
    #[should_panic(expected = "background color")]
    fn a_color_too_bright() {
        SceneProxy::new().create_layer(Props::new().background_color(rgba(17.0, 0.0, 0.0, 1.0)));
    }
}
