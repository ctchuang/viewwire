# Performance

How fast ViewWire must be, where the time and the bytes go, how they are
measured, and what the measurements show. The numbers here are a record of
one machine at one revision; rerun the benchmark to get current ones.

## Where the cost is

An app's change travels this path before it is seen:

```mermaid
flowchart LR
    subgraph App
        A1[Update the scene proxy] --> A2[Encode the transaction]
    end
    subgraph Display
        V1[Decode] --> V2[Apply to the scene graph]
        V2 --> F1
        subgraph Each frame
            F1[Draw walk: animate and list draw commands] --> F2[Build vertices]
            F2 --> F3[GPU draws]
        end
    end
    A2 -- network --> V1
```

Three kinds of cost follow from it:

- **Per change**, paid once for each transaction: the app's time to build
  and encode it, its size on the network, and the display's time to decode
  and apply it.
- **Per frame**, paid by the display for every frame it draws while
  something changes or animates: the draw walk over the scene graph,
  building vertices, and the GPU's drawing. Text is rasterized only when it
  first appears or changes, and is then cached.
- **Per input**, paid for each press, and for each movement once per frame:
  the display's hit test, the message to the app, and the app's handling.

Two properties of the design keep the per-change cost low:

- A transaction carries only what changed, so its size depends on the
  change, not on the size of the scene graph.
- Animations run on the display. Once a transition is sent, every frame of
  it costs no message, only the display's per-frame work.

## Budgets

- **Frames.** At 60 frames per second the display has 16.7 ms for each
  frame, which it shares with the browser and the GPU. The display's own
  work, the draw walk and building vertices, should stay under 4 ms on a
  typical laptop, so that a frame is never late because of it.
- **Scene sizes.** A typical screen has 100 to 1,000 layers, and must stay
  smooth at 1,000. 10,000 layers is the stress level: a screen that holds
  that many, such as a long list without lazy loading, may drop frames.
- **Messages.** A typical interaction, such as a tap that changes a few
  layers, sends a few hundred bytes. A whole first screen of 1,000 layers
  should arrive in about 100 KB.
- **Input.** The app should handle a typical input in under 1 ms, so that
  the round trip is the network's, not the app's.

## How it is measured

`crates/viewwire-sdk/examples/perf.rs` builds a synthetic scene and
measures each step of the path above that runs in Rust outside the
browser:

```sh
cargo run --release -p viewwire-sdk --example perf
```

The scene is a root with groups of 10 tiles, so about one layer in 11 is
a group. Each tile has a frame, a color, and rounded corners, and every
other tile has a short text. It is built with 100, 1,000, and 10,000 tiles.
For each, the tool measures:

1. The app building the scene and encoding it, and the size of the
   message.
2. The display decoding the message and applying it to an empty scene.
3. A draw walk, and a hit test at the center.
4. The message that changes one tile's color.
5. Moving every tile: the app's time to encode it, its size, and the
   display's time to apply it.
6. Animating every tile: the message's size, and a draw walk halfway
   through the animation.

Times are medians of 15 runs, in native code built with the release
profile, which optimizes for size (`opt-level = "s"`) as the WebAssembly
display does.

Not measured yet (see [TODO](../TODO.md)):

- **The display in the browser.** The web display runs the same display core
  compiled to WebAssembly, which is slower than native code by a factor that
  is still to be measured. Building vertices, rasterizing text, and the
  GPU's time are not in the native measurements at all. Measuring them needs
  a demo app that shows many layers and the frame time split by step in the
  debug overlay, on real GPUs: the headless browser of
  `scripts/screenshots.py`, in the `wireos` repository, renders in software,
  so its frame times are not representative of any real device.
- **The demo apps' real messages**, such as the launcher's first screen
  and its particles.

## Results

Measured on 2026-12-23 at revision 6a80e26, on a cloud VM with two vCPUs
of an AMD EPYC 7B13, with Rust 1.100.1.

| | 100 tiles (111 layers) | 1,000 tiles (1,101 layers) | 10,000 tiles (11,001 layers) |
|---|---|---|---|
| App: build and encode the scene | 0.05 ms | 0.53 ms | 5.7 ms |
| Message creating the scene | 7.1 KB | 74 KB | 743 KB |
| Display: decode it | 0.06 ms | 0.30 ms | 3.1 ms |
| Display: apply it | 0.20 ms | 4.7 to 5.8 ms | 25 to 31 ms |
| Display: draw walk | 0.05 ms | 0.51 ms | 5.9 to 6.3 ms |
| Display: draw walk, mid-animation | 0.08 ms | 0.78 ms | 9.8 ms |
| Display: hit test | 0.04 ms | 0.45 ms | 4.7 ms |
| Message changing one tile's color | 22 B | 22 B | 22 B |
| Message moving every tile | 3.0 KB | 30 KB | 305 KB |
| App: encode moving every tile | 0.02 ms | 0.20 ms | 2.1 ms |
| Display: apply moving every tile | 0.20 ms | 0.49 ms | 10 ms |
| Message animating every tile | 5.5 KB | 56 KB | 560 KB |

## Findings

1. **Messages scale with the change.** Changing one tile costs 22 bytes,
   whatever the size of the scene. Creating a layer costs about 67 bytes,
   half of it the text, moving one costs 28, and animating one costs 51.
   A first screen of 1,000 layers is 74 KB, within the budget.
2. **The draw walk is linear in the number of layers**, at about 0.5 µs
   a layer natively, and 0.7 to 0.9 µs mid-animation, where each layer's
   animated values are computed. 1,000 layers take well under 1 ms. 10,000
   take 6 to 10 ms natively, before the WebAssembly factor and building
   vertices: a scene that size will not hold 60 frames per second while it
   animates.
3. **The hit test walks the whole scene graph** at about 0.4 µs a layer,
   for every press, and for every frame in which the pointer moves. This
   is fine at 1,000 layers, and about 5 ms at 10,000.
4. **Applying a large first scene takes a while.** A 10,000-layer scene
   takes 25 to 31 ms to apply, so one or two frames are late once, when
   it arrives. Per layer, 1,000 layers cost more (4 to 5 µs) than 10,000
   (2 to 3 µs), across runs; why is not known yet.
5. **The app's side is cheap.** Building and encoding cost about 0.5 µs a
   layer, and are far below the network's time for the same message.

## Ideas

Not done yet; each is to be benchmarked before and after with the tool
above.

- **Cull what is not visible.** The draw walk and the hit test visit every
  layer, including those outside the viewport or clipped away. Skipping
  subtrees whose bounds are outside would make both proportional to what
  is on screen.
- **Walk only what changed.** Between frames, only animating or changed
  layers differ; the draw commands of unchanged subtrees could be cached.
- **Lazy lists**, planned after the scroll view, so that a long list holds
  the layers on screen rather than all of them.
- **Compress large messages**, for example with WebSocket's
  permessage-deflate, for first screens far beyond 100 KB.
- **Find why applying 1,000 layers costs more per layer than applying
  10,000.**
