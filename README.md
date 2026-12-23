# ViewWire

An experimental remote UI framework. The app runs headless on a server
and sends its UI to the user's device as a scene graph (i.e., a tree of
layers). The device draws the layers and sends input back. No video is
streamed or compressed across the network.

Think of it as X11 blended with modern elements, such as GPU
acceleration, 60fps animation, HDR, anti-aliasing, etc.

```mermaid
flowchart LR
    subgraph server["Server (headless)"]
        direction TB
        logic["App logic"] --> widgets["Widgets and layout"] --> tree["Scene graph"]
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
- **Smooth on any network.** The app sends animation data once; the
  device plays it on its own clock.
- **Secure.** Code, data, credentials, and the libraries the app uses
  stay on the server. The device only renders the output on screen.
  The viewer draws what an app sends, text included, on the GPU and
  never turns it into HTML or JavaScript, so it cannot inject a script
  into the page: there is no cross-site scripting (XSS).
- **A small viewer.** Even when an app has gigabytes of data on the
  server, the browser only needs to download the web viewer, once: a
  WebAssembly module and its JavaScript glue, about 145 KB compressed
  with gzip or zstd. It is the same for every app, so an app adds no
  code to download, only its scene graph.

More in [docs/philosophy.md](docs/philosophy.md).

## Try it

Requires Rust, the `wasm32-unknown-unknown` target, and the `wasm-bindgen`
CLI at the version pinned in `crates/viewwire-web/Cargo.toml`.

```sh
./scripts/build-web.sh
cargo run -p viewwire-demo-server -- --listen 0.0.0.0:8080
```

Open `http://localhost:8080/`: a launcher with a calculator and 3D cards.
From another machine, a plain `http://` address is not a secure context,
so the browser offers no WebGPU and the viewer draws with WebGL 2; see
[Troubleshooting](docs/troubleshooting.md#not-webgpu-insecure-context).

The demos look best on an HDR display, in a browser that shows HDR
through WebGPU, such as Chrome: highlights and glows can then be brighter
than white. On other displays they are clipped to white; see
[Troubleshooting](docs/troubleshooting.md#hdr-off) if HDR stays off.

## Keep in mind

ViewWire is not RESTful. An app keeps a live session with each viewer
connected to it: the scene graph, the app's state, and the connection stay
in the server's memory for as long as the viewer is open, even when the
user does nothing. A server therefore needs resources for every open
viewer, as for a game server or a remote desktop, and does not scale like
a stateless web service that forgets each request once it has answered.

## Learn more

- [Widgets, layers, and the scene graph](docs/scene-graph.md): how a UI
  is built, drawn, and pressed, from widgets down to draw commands
- [Protocol](docs/protocol.md), defined in
  [`proto/viewwire/v1/viewwire.proto`](proto/viewwire/v1/viewwire.proto)
- [Design decisions](docs/design-decisions.md) and
  [open questions](docs/open-questions.md)
- [Offscreen subtrees and subtree effects](docs/offscreen-subtrees.md),
  such as the glass lens on the launcher's icons
- [Security](docs/security.md): what the viewer guarantees against a
  hostile app, and what is left to the app
- [Direct manipulation](docs/direct-manipulation.md): a proposal for
  moving layers with the finger on the viewer, without a round trip
- [Performance](docs/performance.md): budgets, measurements, and what
  scenes with many layers cost
- [Robustness](docs/robustness.md): how the viewer recovers when the GPU,
  the connection, or a download fails
- [Troubleshooting](docs/troubleshooting.md)
- [Changelog](CHANGELOG.md)

Early development: the protocol may still change incompatibly.
Licensed under [MIT](LICENSE).
