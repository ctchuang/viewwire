# ViewWire

ViewWire is a remote UI framework: a headless app in the cloud sends a tree of
layers to a display on the user's device, which renders it locally. See
[docs/philosophy.md](docs/philosophy.md) for the design principles; read it
before making design decisions. Decisions already made, with their rationale,
are recorded in [docs/design-decisions.md](docs/design-decisions.md); add new
ones there. Questions that are raised but not yet decided go in
[docs/open-questions.md](docs/open-questions.md). List every document in
[docs/overview.md](docs/overview.md), as a main document or a special
topic. Planned work is tracked in [TODO.md](TODO.md), by section, each item
marked `[ ]` or `[x]` and ending with its priority, `(P1)`, `(P2)`, or
`(P3)`.

## Language

All documentation and all code comments must be written in English. This
applies regardless of the language used in the conversation. It also covers
commit messages, identifiers, and log and error messages.

Use the terms defined in [docs/philosophy.md](docs/philosophy.md#terms):
**app** and **display** for the two roles, **server** only for a machine or a
program that runs apps. Do not call the display a viewer or a client, or the app a
backend. The hardware is a **screen**, never a display. To refer to the tree of layers, usually say **scene graph**.

## Implementation

- Rust, with WebAssembly as a target for the web display.
- The web display is the first display to implement. It renders with WebGPU
  and falls back to WebGL 2; the two renderers use ports of the same shader
  and must draw the same pixels. web-sys exposes WebGPU only with
  `--cfg=web_sys_unstable_apis`, which `.cargo/config.toml` sets.
- WebSocket is the first transport. Keep the protocol transport-agnostic.
- The protocol is defined in proto3 and encoded as Protocol Buffers (`prost`).
  The schema is in `proto/viewwire/v1/viewwire.proto` and its design is
  described in [docs/protocol.md](docs/protocol.md). Keep the two in sync.
- ViewWire has not been released publicly yet, so breaking backward
  compatibility of the protocol (renumbering or reusing field numbers,
  changing field types or meanings) is still acceptable. Once it is public,
  it is not: changes must then be backward compatible.

## Layout

| Path | Contents |
|---|---|
| `crates/viewwire-protocol` | Rust types generated from the `.proto` file at build time (`prost` with `protox`, no system `protoc`) |
| `crates/viewwire-display` | Platform-independent display core: scene graph, transaction validation, animation; no GPU or network code |
| `crates/viewwire-web` | Web display, compiled to WebAssembly: WebGPU and WebGL 2 renderers sharing vertex building (text rasterized by a 2D canvas), background images downloaded over HTTP, WebSocket connection, pointer input, debug overlay |
| `crates/viewwire-sdk` | App-side framework: `SceneProxy`, transport-independent `Session`, the `App` trait for apps written as views reconciled with the widget tree, `ImperativeApp` for apps that change widgets themselves, `SceneGraphApp` for apps written with layers, embedding apps in apps (`Embedded`), also from other processes (`RemoteApp`, over a byte stream with `stream`), commands, text and fonts, and widgets: a widget tree with layout and input, and stacks, rows, columns, grids, spacers, labels, images, buttons, sliders, toggles, scroll views, particles, app views, and layers |
| `crates/viewwire-demo-server` | Test server: serves `web/` and starts a launcher process for each WebSocket connection, which starts each example app (calculator, 3D cards, controls, list) as a child process of its own, at `/ws` on the same port; downloads, scales, and serves the launcher's background photo |
| `fuzz/` | Fuzz target for the display's scene, run with `cargo +nightly fuzz`; not part of the workspace, which builds on stable |
| `web/` | `index.html`, its stylesheet, script, and icons; `web/pkg/` is generated and not committed |

## Build and run

Requires the `wasm32-unknown-unknown` target and a `wasm-bindgen` CLI whose
version exactly matches the `wasm-bindgen` crate in
`crates/viewwire-web/Cargo.toml`
(`cargo install --locked wasm-bindgen-cli --version <version>`).

```sh
cargo test --workspace                 # native tests
./scripts/build-web.sh                 # builds web/pkg
cargo run -p viewwire-demo-server -- --listen 0.0.0.0:8080
```

Then open `http://<host>:8080/` for the launcher, which opens the example
apps.

`./scripts/check.sh` runs rustfmt, clippy for the native and WebAssembly
targets with warnings as errors, all tests, and `cargo-deny`, which fails
on known vulnerabilities in the dependencies
(`cargo install --locked cargo-deny`). CI runs the same script. It must
pass before committing.

New code needs tests. Widgets and apps can be tested against a real
`viewwire_display::Scene`, which validates transactions exactly as the display
does and can hit-test presses.

`./scripts/screenshots.py` draws a few scenes of the demo in headless
Chrome, rendering in software, with both renderers, and checks that WebGPU
and WebGL 2 draw the same pixels; with `--baseline <rev>` it also compares
against that revision. Run it after changing what the display draws; it is
slow (minutes), so it is not part of `check.sh`. It needs Playwright and
Pillow (see the script). Screenshots go to `target/screenshots/` and are
never committed.

Record notable changes under `Unreleased` in [CHANGELOG.md](CHANGELOG.md).

## Commits

Keep each commit small, self-contained, and easy to read: most should
change 100 to 300 lines, and only exceptional ones 500 to 1000. Do not
squeeze many changes into one commit; split them along sensible lines, such
as a protocol change, its display implementation, the app API, and a demo
that uses it. Each commit must build and pass `./scripts/check.sh` on its
own.
