//! Refuses WebSocket upgrades from pages on other origins.
//!
//! Browsers let any page open a WebSocket to any host, with that host's
//! cookies, and only tell the server which page asked in the `Origin`
//! header. Without this check, another site could open a session in the
//! user's name (cross-site WebSocket hijacking); see docs/security.md.

use axum::http::HeaderMap;
use axum::http::header::{HOST, ORIGIN};

/// Whether a WebSocket upgrade with these request headers may proceed.
///
/// A request without `Origin` does not come from a page in a browser, which
/// always sends it with a WebSocket, so it may. Otherwise the origin's host
/// and port must be those the request was sent to, as `Host` gives them.
/// The scheme is not compared, so that a proxy may terminate TLS in front
/// of the server, as long as it passes `Host` on unchanged.
pub fn allowed(headers: &HeaderMap) -> bool {
    let Some(origin) = headers.get(ORIGIN) else {
        return true;
    };
    let (Ok(origin), Some(Ok(host))) = (origin.to_str(), headers.get(HOST).map(|h| h.to_str()))
    else {
        return false;
    };
    same_authority(origin, host)
}

/// Whether `origin`, such as `https://example.com`, names the host and port
/// in `host`, such as `example.com:443`.
fn same_authority(origin: &str, host: &str) -> bool {
    let Some((scheme, authority)) = origin.split_once("://") else {
        // Includes "null", which sandboxed and file pages send.
        return false;
    };
    let default_port = match scheme.to_ascii_lowercase().as_str() {
        "http" => ":80",
        "https" => ":443",
        _ => return false,
    };
    let normalize = |authority: &str| {
        let authority = authority.to_ascii_lowercase();
        match authority.strip_suffix(default_port) {
            Some(bare) => bare.to_owned(),
            None => authority,
        }
    };
    !authority.is_empty() && normalize(authority) == normalize(host)
}

#[cfg(test)]
mod tests {
    use axum::http::HeaderValue;

    use super::*;

    fn headers(origin: Option<&str>, host: Option<&str>) -> HeaderMap {
        let mut headers = HeaderMap::new();
        if let Some(origin) = origin {
            headers.insert(ORIGIN, HeaderValue::from_str(origin).unwrap());
        }
        if let Some(host) = host {
            headers.insert(HOST, HeaderValue::from_str(host).unwrap());
        }
        headers
    }

    #[test]
    fn allows_the_same_origin() {
        for (origin, host) in [
            ("http://localhost:8080", "localhost:8080"),
            ("https://example.com", "example.com"),
            ("https://example.com", "example.com:443"),
            ("http://example.com:80", "example.com"),
            ("HTTPS://Example.COM", "example.com"),
            ("http://[::1]:8080", "[::1]:8080"),
        ] {
            assert!(
                allowed(&headers(Some(origin), Some(host))),
                "{origin} {host}"
            );
        }
    }

    #[test]
    fn allows_requests_without_an_origin() {
        assert!(allowed(&headers(None, Some("example.com"))));
        assert!(allowed(&headers(None, None)));
    }

    #[test]
    fn refuses_other_origins() {
        for (origin, host) in [
            ("https://evil.example", "example.com"),
            ("https://example.com.evil.example", "example.com"),
            ("https://example.com:8443", "example.com"),
            ("http://example.com", "example.com:443"),
            ("http://localhost:9000", "localhost:8080"),
            ("null", "example.com"),
            ("file://", "example.com"),
            ("ftp://example.com", "example.com"),
            ("example.com", "example.com"),
        ] {
            assert!(
                !allowed(&headers(Some(origin), Some(host))),
                "{origin} {host}"
            );
        }
    }

    #[test]
    fn refuses_an_origin_without_a_host() {
        assert!(!allowed(&headers(Some("https://example.com"), None)));
    }
}
