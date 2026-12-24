//! Reloads the page when the server offers a newer build of the display, so
//! that a page left open across a server's update does not keep running a
//! display that cannot show what the app now sends.

use wasm_bindgen::JsCast;
use web_sys::{RequestCache, RequestInit, Response, Window};

/// The build this display is, which `scripts/build-web.sh` sets, and writes
/// next to the display as `pkg/build-id`. Builds without it never reload.
pub const BUILD_ID: Option<&str> = option_env!("VIEWWIRE_BUILD_ID");

/// How the overlay and the console name this display's build.
pub fn name() -> &'static str {
    BUILD_ID.unwrap_or("development")
}

/// Where the server's build ID is, relative to the page.
const BUILD_ID_URL: &str = "pkg/build-id";

/// The session storage key that records the build the page last reloaded
/// for, so that a server that keeps offering an older display than its
/// build ID says, such as through a stale cache, cannot reload the page
/// over and over.
const RELOADED_FOR: &str = "viewwire-reloaded-for";

/// Whether a display of build `ours` should reload to get build `served`.
fn should_reload(ours: &str, served: &str, reloaded_for: Option<&str>) -> bool {
    let served = served.trim();
    !served.is_empty() && served != ours && reloaded_for != Some(served)
}

/// Asks the server which build it offers, and reloads the page if it is
/// another one. Called on each connection, since a server that restarted
/// may have a new display.
pub async fn reload_if_outdated(window: Window) {
    let Some(ours) = BUILD_ID else {
        return;
    };
    let served = match fetch_text(&window, BUILD_ID_URL).await {
        Ok(Some(served)) => served,
        // A server without build IDs, or one that cannot be reached now.
        Ok(None) | Err(_) => return,
    };
    let storage = window.session_storage().ok().flatten();
    let reloaded_for = storage
        .as_ref()
        .and_then(|storage| storage.get_item(RELOADED_FOR).ok().flatten());
    if !should_reload(ours, &served, reloaded_for.as_deref()) {
        if served.trim() != ours {
            super::warn("the server offers another display, but reloading did not get it");
        }
        return;
    }
    if let Some(storage) = storage {
        let _ = storage.set_item(RELOADED_FOR, served.trim());
    }
    web_sys::console::info_1(&"ViewWire: reloading for a new display".into());
    let _ = window.location().reload();
}

/// The body of `url`, fetched past any cache, or `None` if the server does
/// not have it.
async fn fetch_text(window: &Window, url: &str) -> Result<Option<String>, wasm_bindgen::JsValue> {
    let init = RequestInit::new();
    init.set_cache(RequestCache::NoStore);
    let response: Response = window
        .fetch_with_str_and_init(url, &init)
        .await?
        .dyn_into()?;
    if !response.ok() {
        return Ok(None);
    }
    Ok(response.text()?.await?.as_string())
}

#[cfg(test)]
mod tests {
    use super::should_reload;

    #[test]
    fn reloads_once_for_each_other_build() {
        assert!(should_reload("a", "b\n", None));
        assert!(!should_reload("a", "a", None), "the same build");
        assert!(!should_reload("a", "", None), "no build ID");
        assert!(
            !should_reload("a", "b", Some("b")),
            "already reloaded for it"
        );
        assert!(should_reload("a", "c", Some("b")));
    }
}
