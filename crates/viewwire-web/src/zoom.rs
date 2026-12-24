//! Keeps the browser from zooming the page.
//!
//! The display draws at a fixed scale (see [`crate::scale`]), so zooming the
//! page would only enlarge the debug overlay and the status line. The
//! display stops the ways a user zooms by accident: Ctrl with the mouse
//! wheel, a pinch on a trackpad, which browsers report as a wheel event
//! with Ctrl held or, in Safari, as gesture events, and Ctrl or Cmd with
//! plus, minus, or zero. Zooming from the browser's menu still works, and
//! changes nothing the app sees.

use wasm_bindgen::prelude::*;
use web_sys::{AddEventListenerOptions, Event, KeyboardEvent, WheelEvent, Window};

/// Whether a key pressed with these modifiers zooms the page: Ctrl (or Cmd
/// on a Mac) with plus, minus, or zero, with or without Shift.
pub fn is_zoom_key(key: &str, ctrl: bool, meta: bool) -> bool {
    (ctrl || meta) && matches!(key, "+" | "=" | "-" | "_" | "0")
}

/// Stops the browser from zooming the page in `window`.
pub fn block(window: &Window) -> Result<(), JsValue> {
    // A listener that cancels an event must not be passive, which wheel
    // listeners on the window are by default.
    let options = AddEventListenerOptions::new();
    options.set_passive(false);

    let on_wheel = Closure::<dyn FnMut(WheelEvent)>::new(|event: WheelEvent| {
        if event.ctrl_key() {
            event.prevent_default();
        }
    });
    window.add_event_listener_with_callback_and_add_event_listener_options(
        "wheel",
        on_wheel.as_ref().unchecked_ref(),
        &options,
    )?;
    // The listeners live as long as the page.
    on_wheel.forget();

    let on_key = Closure::<dyn FnMut(KeyboardEvent)>::new(|event: KeyboardEvent| {
        if is_zoom_key(&event.key(), event.ctrl_key(), event.meta_key()) {
            event.prevent_default();
        }
    });
    window.add_event_listener_with_callback("keydown", on_key.as_ref().unchecked_ref())?;
    on_key.forget();

    // Safari reports a pinch as gesture events, which web-sys has no type
    // for.
    for name in ["gesturestart", "gesturechange", "gestureend"] {
        let on_gesture = Closure::<dyn FnMut(Event)>::new(|event: Event| event.prevent_default());
        window.add_event_listener_with_callback_and_add_event_listener_options(
            name,
            on_gesture.as_ref().unchecked_ref(),
            &options,
        )?;
        on_gesture.forget();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ctrl_or_cmd_with_plus_minus_or_zero_zooms() {
        for key in ["+", "=", "-", "_", "0"] {
            assert!(is_zoom_key(key, true, false), "Ctrl {key}");
            assert!(is_zoom_key(key, false, true), "Cmd {key}");
        }
    }

    #[test]
    fn other_keys_and_bare_keys_do_not() {
        assert!(!is_zoom_key("0", false, false));
        assert!(!is_zoom_key("+", false, false));
        assert!(!is_zoom_key("c", true, false));
        assert!(!is_zoom_key("1", false, true));
    }
}
