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

## How an app works

An app is a loop, as in Elm or React, cut in two by the network. The app
holds the state and describes the UI; the viewer draws it and reports
input.

```mermaid
flowchart TB
    subgraph server["Server: the app"]
        direction TB
        state["State"]
        view["view<br/>describes the widgets for the state"]
        widgets["Widget tree<br/>layout, and which widget an input is for"]
        layers["Layers<br/>the app's side of the scene graph"]
        update["update<br/>changes the state"]
        state --> view
        view -- "reconcile: only what differs" --> widgets
        widgets -- "only what changed" --> layers
        widgets -- "message, such as Key(7)" --> update
        update --> state
    end
    subgraph device["User's device: the viewer"]
        direction TB
        scene["Scene graph"]
        gpu["Drawn on the GPU<br/>animations play here"]
        input["Pointer and wheel"]
        scene --> gpu
        input -- "responds at once: pressed looks,<br/>drags, flings, scrolling" --> scene
    end
    layers == "transaction: the layers that changed" ==> scene
    input == "pointer events, and values the user moved" ==> widgets
```

1. `view` describes the widgets for the app's state, such as a column
   with a label and a button.
2. The description is reconciled with the widget tree: only the widgets
   that differ change. Layout then gives each widget its frame.
3. Each widget is made of layers. Only the layers that changed go to the
   viewer, as one transaction: a new number on the calculator is one
   operation, the label's text.
4. The viewer applies the transaction to its scene graph and draws it.
   Animations play on the viewer, on its own clock.
5. Input goes back as it is: where the pointer went down and which layer
   it hit, or the value a slider was dragged to. The viewer has already
   responded to what it can show by itself, such as a pressed look or a
   knob that follows the finger.
6. The widget tree finds the widget the input is for, and the widget
   turns it into one of the app's messages, which `update` handles by
   changing the state. Then the loop starts again.

Messages never cross the network. The viewer knows nothing of widgets or
of an app's messages: it receives layers and sends input, the same for
every app. More in [Widgets](docs/widgets.md#views) and
[Protocol](docs/protocol.md).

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

## Acknowledgements

ViewWire's widgets learn from other UI frameworks, and use none of their
code. Describing widgets as views that are reconciled with a retained
widget tree follows [Xilem](https://github.com/linebender/xilem); an app
as `update` and `view` with plain messages follows
[iced](https://github.com/iced-rs/iced) and
[Elm](https://elm-lang.org/). The
[design decisions](docs/design-decisions.md) say what each one learns
from.

## Learn more

The [documentation overview](docs/overview.md) lists the main documents,
from the design philosophy to the protocol, and the special topics, such
as security and performance. Changes are recorded in the
[changelog](CHANGELOG.md).

Early development: the protocol may still change incompatibly.
Licensed under [MIT](LICENSE).
