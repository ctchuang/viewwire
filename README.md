# ViewWire

A remote UI framework. The app runs headless on a server and sends its UI to
the user's device as a tree of layers. The device draws the layers and sends
input back. No pixels or video cross the network.

```mermaid
flowchart LR
    subgraph server["Server (headless)"]
        direction TB
        logic["App logic"] --> widgets["Widgets and layout"] --> tree["Layer tree"]
    end
    subgraph device["User's device"]
        direction TB
        viewer["Viewer<br/>draws layers on the GPU<br/>runs animations"]
    end
    tree -- "layers" --> viewer
    viewer -- "input" --> tree
```

## Why

- **Sharp and light.** The device renders at its native resolution, so text
  stays crisp, and a change costs a few bytes instead of a video frame.
- **Smooth on any network.** The app sends an animation once; the device
  plays it on its own clock.
- **Secure by placement.** Code, data, and credentials stay on the server.
  The device only ever holds what is on screen.

More in [docs/philosophy.md](docs/philosophy.md).

## Try it

Requires Rust, the `wasm32-unknown-unknown` target, and the `wasm-bindgen`
CLI at the version pinned in `crates/viewwire-web/Cargo.toml`.

```sh
./scripts/build-web.sh
cargo run -p viewwire-demo-server -- --listen 0.0.0.0:8080
```

Open `http://localhost:8080/`: a calculator. Add `?app=cards` for 3D cards or
`?app=demo` for an animation demo.

## Learn more

- [Protocol](docs/protocol.md), defined in
  [`proto/viewwire/v1/viewwire.proto`](proto/viewwire/v1/viewwire.proto)
- [Design decisions](docs/design-decisions.md) and
  [open questions](docs/open-questions.md)
- [Changelog](CHANGELOG.md)

Early development: the protocol may still change incompatibly.
Licensed under [MIT](LICENSE).
