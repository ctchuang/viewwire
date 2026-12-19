# ViewWire

ViewWire is a remote UI framework. The app runs headless in the cloud; the
user's device only draws its UI and sends back input. What travels between
them is a description of the UI, a tree of layers, rather than a picture of
it.

## Design in brief

- **The app lives in the cloud and is headless.** It is an ordinary server
  process with no display, GPU, or window system. Its logic, widgets, and
  layout all run there.
- **The device is only a viewer.** It renders the layer tree it receives and
  forwards input. It holds no app logic, and one viewer can show any app.
- **Layers, not pixels.** Unlike VNC or RDP, there is no video in the path:
  the viewer draws layers on its own GPU at the device's native resolution,
  so text and edges stay sharp and a property change costs a few bytes.
- **Animations run on the viewer.** The app declares an animation once, and
  the viewer plays it against its own clock, so smoothness does not depend on
  the network.
- **Security through placement.** Code, credentials, and data stay on the
  server; only what is on screen reaches the device. Each side treats what
  it receives from the other as untrusted data, never as code.
- **The transport is replaceable.** WebSocket comes first; the protocol only
  assumes a two-way message channel.

The full reasoning is in [docs/philosophy.md](docs/philosophy.md).

## Architecture

```
          Server (cloud, headless)                     User's device
 ┌───────────────────────────────────┐        ┌─────────────────────────────┐
 │  App logic                        │        │  Viewer (browser, WebGL 2)  │
 │  e.g. calculator engine           │        │                             │
 │        │                          │        │  Scene: layer tree,         │
 │        ▼                          │        │  validation, animation      │
 │  Widgets & layout                 │        │        │                    │
 │  Button, GridLayout, Text         │        │        ▼                    │
 │        │                          │ layers │  Renderer: GPU compositing, │
 │        ▼                          │ ─────► │  text, 3D transforms        │
 │  Ui: layer tree, transactions     │        │        │                    │
 │        │                          │ input  │        ▼                    │
 │  Session: encodes changes,        │ ◄───── │  Screen                     │
 │  validates input                  │        │                             │
 └───────────────────────────────────┘        │  Pointer and viewport       │
                                              │  (hit-tested on the device) │
        Protocol Buffers over WebSocket       └─────────────────────────────┘
```

Everything to the left of the wire knows what the UI means; everything to
the right only knows how to draw it. The app sends transactions of layer
changes and animations; the viewer sends back its size and pointer events,
already hit-tested against what it displays.

## Repository layout

| Path | Contents |
|---|---|
| `proto/` | The protocol schema (proto3), the authoritative specification |
| `crates/viewwire-protocol` | Rust types generated from the schema |
| `crates/viewwire-app` | App-side framework: `Ui`, `Session`, `App` trait, widgets |
| `crates/viewwire-viewer` | Platform-independent viewer core |
| `crates/viewwire-web` | Web viewer, compiled to WebAssembly |
| `crates/viewwire-demo-server` | Serves the web viewer and runs example apps |
| `docs/` | Philosophy, protocol, design decisions, open questions |

## Try it

Requires Rust, the `wasm32-unknown-unknown` target, and a `wasm-bindgen` CLI
that matches the version in `crates/viewwire-web/Cargo.toml`.

```sh
./scripts/build-web.sh
cargo run -p viewwire-demo-server -- --listen 0.0.0.0:8080
```

Then open `http://localhost:8080/` for the calculator,
`http://localhost:8080/?app=cards` for 3D cards, or
`http://localhost:8080/?app=demo` for an animation demo.

## Status

Early development. The protocol is not yet stable and may change in
incompatible ways. See [CHANGELOG.md](CHANGELOG.md).

## License

MIT. See [LICENSE](LICENSE).
