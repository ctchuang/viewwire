# ViewWire

[![CI](https://github.com/wireos-dev/viewwire/actions/workflows/ci.yml/badge.svg)](https://github.com/wireos-dev/viewwire/actions/workflows/ci.yml)

[繁體中文](docs/translations/zh-TW/README.md) · [简体中文](docs/translations/zh-CN/README.md)

An experimental remote UI framework. The app runs headless on a server
and sends its UI to the user's device as a scene graph (i.e., a tree of
layers). The device renders the layers and sends input back. No video is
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
        display["Display<br/>draws layers on the GPU<br/>plays animations"]
    end
    tree -- "layers" --> display
    display -- "input" --> tree
```

## Why

- **Sharp and light.** The display renders at the device's native resolution, so text
  stays crisp, and a change costs a few bytes instead of a video frame.
- **Smooth on any network.** The app sends animation data once; the
  display plays it on its own clock.
- **Secure.** Code, data, credentials, and the libraries the app uses
  stay on the server. The device only renders the output on screen.
  The display renders what an app sends, text included, on the GPU and
  never converts it to HTML or JavaScript, so script injection is
  impossible: there is no cross-site scripting (XSS).
- **A small display.** Even when an app has gigabytes of data on the
  server, the browser only needs to download the web display, once: a
  WebAssembly module and its JavaScript glue, about 145 KB compressed
  with gzip or zstd. It is the same for every app, so an app adds no
  code to download, only its scene graph.

More in [docs/philosophy.md](docs/philosophy.md).

## Try it

The quickest way is the demo at <https://demo.wireos.dev/>.

The demo is [WireOS](https://github.com/wireos-dev/wireos), which runs a launcher and each
app in its own process, all of them ViewWire apps. To run it
yourself, follow [Building and running WireOS](https://github.com/wireos-dev/wireos/blob/main/docs/building-and-running.md); it
builds this repository's web display too. The apps are in
[builtin-apps](https://github.com/wireos-dev/builtin-apps) and
[demo-apps](https://github.com/wireos-dev/demo-apps), and are the best
examples of how an app is written.

From another machine, a plain `http://` address is not a secure context,
so the browser does not expose WebGPU and the display falls back to
WebGL 2; see
[Troubleshooting](docs/troubleshooting.md#not-webgpu-insecure-context).

The demos look best on an HDR screen, in a browser that supports HDR
through WebGPU, such as Chrome: highlights and glows can then be brighter
than white. On other screens they are clipped to white; see
[Troubleshooting](docs/troubleshooting.md#hdr-off) if HDR stays off.

## How an app works

An app is a closed loop, as in Elm, with the network in the middle of
it: the scene graph goes to the display on the user's device, and input
comes back.

```mermaid
block-beta
    columns 6
    block:server:4
        columns 4
        serverTitle["Server"]:4
        app("App state") space:2 widgets("Widgets")
        space:4
        space:3 scene("Scene graph")
        space:4
        message("Message") space:3
    end
    space
    block:device:1
        columns 1
        deviceTitle["User's device"]
        space
        space
        display("Display")
        space
        input("Input")
    end
    app -- "view: build, reconcile" --> widgets
    widgets -- "layers" --> scene
    scene -- "transaction" --> display
    display -- "the user acts" --> input
    input -- "to its widget" --> message
    message -- "update" --> app
    classDef title fill:none,stroke:none,font-weight:bold
    class serverTitle,deviceTitle title
    style server fill:#f8fafc,stroke:#94a3b8,stroke-width:2px
    style device fill:#f8fafc,stroke:#94a3b8,stroke-width:2px
    style app fill:#dbeafe,stroke:#2563eb,stroke-width:3px,color:#111827
    style widgets fill:#d1fae5,stroke:#059669,stroke-width:3px,color:#111827
    style scene fill:#cffafe,stroke:#0891b2,stroke-width:3px,color:#111827
    style display fill:#fee2e2,stroke:#dc2626,stroke-width:3px,color:#111827
    style input fill:#fef3c7,stroke:#d97706,stroke-width:3px,color:#111827
    style message fill:#f3e8ff,stroke:#9333ea,stroke-width:3px,color:#111827
```

- **view**: the app describes its widgets for its state.
- **build**, **reconcile**: the first description is built into widgets;
  each later one is reconciled with them, changing only what differs.
- **layers**: widgets are made of layers, which form the scene graph.
- **transaction**: only the layers that changed go to the display, which
  renders them and plays their animations.
- **input**: the display reports pointer events, and the values the user
  dragged or scrolled, which it has already rendered locally.
- **message**, **update**: the input's target widget maps it to one of
  the app's messages, and `update` changes the state. Then `view` runs
  again. `update` can also request commands, such as a timer, which
  produce messages too.

Messages stay in the app: the display receives layers and sends input,
the same for every app. More in [Widgets](docs/widgets.md#views) and
[Protocol](docs/protocol.md).

## Acknowledgements

ViewWire's widgets learn from other UI frameworks, but use none of their
code. Describing widgets as views that are reconciled with a retained
widget tree follows [Xilem](https://github.com/linebender/xilem); an app
as `update` and `view` with plain messages follows
[iced](https://github.com/iced-rs/iced) and
[Elm](https://elm-lang.org/). The
[design decisions](docs/design-decisions.md) say what each one learns
from.

The layer model, with its styled layers, transactions, and animations
that a separate process plays on its own clock, learns from Apple's
Core Animation, whose render server already renders an app's layers
out of process; ViewWire stretches that split across a network. Some
of the ideas, such as keyframes on a timeline, go back further, to
earlier designs such as Flash. ViewWire uses none of their code.

Long before any of them, MIT's Project Athena let students sit down at
any workstation on campus and find the same environment waiting for
them. Its X Window System ran an app on one machine and showed its UI on
another, and gave UI toolkits the word "widget". ViewWire takes up
those ideas for the cloud and the browser, and keeps the word in their
honor
([design decision 19](docs/design-decisions.md#19-the-ui-objects-an-app-is-built-from-are-called-widgets)).

## Learn more

The [documentation overview](docs/overview.md) lists the main documents,
from the design philosophy to the protocol, and the special topics, such
as security and performance. Changes are recorded in the
[changelog](CHANGELOG.md).

Early development: breaking changes to the protocol are still possible.
Licensed under [MIT](LICENSE).
