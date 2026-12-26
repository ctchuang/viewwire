# Security

This document describes what ViewWire protects against, how the web display
does it, and what is still left to the app or not done yet. The design
principle behind it is
[security through placement](philosophy.md#6-security-through-placement).

This document is about one app and one display. What protects the
processes of a whole system from each other, such as the launcher from the
apps it shows, is described in
[WireOS's security document](https://github.com/wireos-dev/wireos/blob/main/docs/security.md),
which covers the sandbox every app is started in, the security
implications of an app's language and dependencies, and what is planned
next.

## Trust model

The trust boundary is the wire between the app and the display. Neither side
trusts the other:

- The display treats the scene graph as data to render, never as code to
  execute. A malicious or buggy app can draw whatever it likes in its own
  display, but it cannot execute code on the user's device, reach other
  sites or the local network through it, or make it hang or run out of
  memory.
- The app treats everything from the display as untrusted input, as a web
  server treats requests: a modified display can send any message.

Code, data, credentials, and the libraries the app uses stay on the server.
A compromised device exposes only what its user could already see and do
through the UI.

## What the display guarantees

### No code from the app runs on the device

The protocol has no way to send code: no scripts, no shaders, no fonts.
Effects such as gradients, shadows, and the lens are fixed in the display,
and the app only sets their parameters, each validated against a range.

### No cross-site scripting

Cross-site scripting (XSS) happens when data reaches a part of the page
that the browser parses as HTML or JavaScript. The web display never passes
anything the app sends to such a sink:

- The scene is drawn on a `<canvas>` with WebGPU or WebGL 2. The page has
  no other elements for the app's content.
- Text is drawn with the 2D canvas's `fillText` into a canvas that is never
  added to the page, then uploaded to the GPU as a texture. Markup in text
  is rendered as literal characters.
- A font family becomes part of the 2D canvas's CSS `font` string, so the
  display accepts only ASCII letters, digits, spaces, and hyphens, up to 64
  bytes. Quotes, semicolons, and commas, which could change the rest of the
  string, are rejected.
- The display's own messages in the page, such as its status and debug
  overlay, are set with `textContent`, which the browser never parses as
  HTML.
- The display has no code that calls `innerHTML`, `eval`, or a similar API
  that turns a string into markup or code. [`clippy.toml`](../clippy.toml)
  bans them, so `./scripts/check.sh` fails if one is added.
- The page's Content Security Policy is defense in depth. It allows scripts,
  styles, and images only from the page's origin, runs no inline script, and
  requires Trusted Types, so the browser itself throws when anything assigns
  a string to `innerHTML` or a similar sink. Its `img-src` and `connect-src`
  also restrict the display to the page's origin, whatever its code does.

### The app cannot make the device contact anyone else

The only thing a display downloads at an app's request is a background
image, and its URL must be a path on the origin the session came from (see
[design decision 9](design-decisions.md#9-images-are-downloaded-over-http-from-the-sessions-own-origin)). A path must
start with a single `/` and contain only printable ASCII other than spaces
and backslashes, up to 2048 bytes, so it cannot name another host, such as
with `//host/` or `\\host\`. An app therefore cannot use the user's device
to track them on other sites or to reach their local network.

Images are decoded by the browser, never added to the page, and rejected if
wider or taller than 8192 pixels.

### Bounded resources

Every transaction is validated before it is applied, and applied whole or
not at all. Limits keep a malicious app from exhausting the display: at most
50,000 layers, nested at most 256 deep, text of at most 4096 bytes, at most
8 gradient stops, and ranges on every effect parameter. Where an animation
curve overshoots, the display clamps the value to what it can draw.

### What the display sends back

The display sends only its viewport (its size), pointer events on the
canvas, and the values of gestures the user moved. It sends no keystrokes, cookies, page URL, or
anything else from the device.

## What the app must do

- **Validate input.** Treat every viewport and pointer event as untrusted:
  a position may be outside the screen, and events may arrive in any
  number and order a modified display chooses.
- **Authenticate users.** The protocol has no authentication yet; an app
  that serves more than a demo must authenticate users, for example with a
  session cookie at the WebSocket upgrade.
- **Check the WebSocket's `Origin`.** Browsers let any web page open a
  WebSocket to any host and send that host's cookies with it. A server
  that authenticates with cookies must reject upgrades whose `Origin`
  header is not its own, or another site can open a session as the user
  (cross-site WebSocket hijacking).
- **Use TLS.** Serve the display over HTTPS and the session over WSS, so
  that nobody on the network can eavesdrop on or tamper with the scene
  graph or the input; see
  [Building and running WireOS](https://github.com/wireos-dev/wireos/blob/main/docs/building-and-running.md#serving-it-over-https).
- **Control what image paths serve.** The display downloads any path on the
  origin that the app names, with the user's cookies for that origin.

## Limits of the model

- **Apps embedded in the same process are not isolated.** An app embedded
  in another with `Embedded` shares its process and its layer IDs, so it
  must trust the app that hosts it and vice versa. An app in another
  process, shown with `RemoteApp`, can only name layers it created, but
  its host must still check the values it sends
  ([design decision 24](design-decisions.md#24-an-app-in-another-process-is-shown-by-an-app-that-stands-in-for-it)).
  ViewWire does not sandbox such a process; that is the host's
  responsibility, and
  [WireOS's sandbox](https://github.com/wireos-dev/wireos/blob/main/docs/security.md#the-sandbox-step-by-step)
  is how WireOS does it.
- **Bundled apps lose the placement.** An app shipped with a display and run
  on the same device keeps the boundary between the two processes, but its
  code and data are on the device.
- **The app owns its pixels.** The display cannot tell a real login form
  from a phishing form that imitates another site. Users must trust the app
  they connect to, as with any website.

## Checks

- [`clippy.toml`](../clippy.toml) bans the APIs that turn strings into
  markup or code, as described above.
- [`deny.toml`](../deny.toml) has `cargo-deny` fail on any RustSec advisory
  against a dependency and on dependencies from anywhere but crates.io.
- Tests check the display's validation of every value an app sends,
  including image paths and font families.

All of them run in `./scripts/check.sh`, and so in CI.

CI also fuzzes the display for two minutes on every push: the `scene`
target in [`fuzz/`](../fuzz) feeds the scene arbitrary messages over time,
as a hostile app could send them, then draws and hit-tests it. A panic, a
hang, or excessive memory use fails the run. To fuzz longer locally,
with nightly Rust and `cargo install --locked cargo-fuzz`:

```sh
cargo +nightly fuzz run scene -- -max_total_time=600
```

## Known gaps

These are not done yet:

- The protocol has no authentication, so an app or the server that runs it
  must authenticate users itself.
- Neither side enforces a message size limit or rate limit beyond the
  defaults of the WebSocket libraries.
