# TODO

Planned work, grouped by area. `[x]` marks a done item, `[ ]` an open one.
Priorities: `(P1)` next, `(P2)` later, `(P3)` only if time allows.

## Input

- [x] Pointer movement events, coalesced to one per frame, and leaving the
  drawing area. (P1)
- [x] Dragging and scrolling, built on pointer movement (`Drag`,
  `ScrollView`). (P1)
- [ ] Swipes and long presses. (P2)
- [ ] Keyboard input: key down and up first; text input with an input
  method editor later. (P1)
- [ ] Editable text fields: decide open question 6 first. (P2)
- [x] Hover, reported as movement while no pointer is down. (P2)
- [ ] Cursor shape. (P2)
- [x] Hover and pressed looks that the display shows by itself
  (`SetLooks`), used by `Button`. (P1)
- [x] Gesture values that the display drags by itself
  (`SetGestureValue`), used by `Slider`. (P1)
- [x] Snap points and taps on gesture values, used by `Toggle`. (P1)
- [x] Respond to more input on the display without a round trip, so that
  scrolling follows the finger: steps 1 to 4 of the
  [direct manipulation proposal](docs/direct-manipulation.md). (P1)

## Rendering

- [x] Clipping: a layer clips its children to its frame, following its
  rounded corners (design decision 14). (P1)
- [x] Background images downloaded by the display with HTTP GET from the
  session's own origin (design decision 9). (P2)
- [ ] The rest of large content over HTTP: private content, content IDs,
  video, fonts, and reporting loads to the app, which open question 2
  still leaves open. (P2)
- [x] Timelines: animations through keyframes, for wobbles and bounces.
  (P1)
- [x] Linear and radial gradient fills, additive blending, and repeating
  animations. (P1)
- [ ] Custom drawing (paths, strokes, icons): decide open question 1
  first. (P2)
- [ ] Multi-line text, and text measurement reported to the app. (P2)
- [ ] Borders. (P2)
- [x] Subtree effects rendered offscreen
  ([design](docs/offscreen-subtrees.md)): the lens effect first, used for
  glass app icons with a shine that sweeps across and a highlight that
  follows the mouse. (P1)
- [ ] Blur subtree effect, for frosted glass. (P2)
- [ ] Glass that bends what lies behind it, such as the launcher's
  background photo under an icon, and not only its own subtree. A subtree
  effect reads only the subtree's own image, so this needs a way to read
  the backdrop. (P3)
- [x] WebGPU renderer, with WebGL 2 where WebGPU is not available. (P2)
- [x] HDR: colors brighter than SDR white, shown by the WebGPU renderer on
  HDR screens. (P2)
- [x] Recover from a lost WebGPU device or WebGL context (for example
  after a GPU driver restart) by setting up the renderer again. (P2)
- [ ] Wide-gamut color (Display P3) in the web display; depends on open
  question 3. (P2)
- [ ] Switch the WebGPU canvas between HDR and SDR when the window moves to
  a screen with a different range, without a reload. (P2)
- [x] Draw at a fixed two device pixels per logical pixel, whatever the
  browser's zoom, and keep the browser from zooming the page. (P1)
- [ ] Choose the web display's scale for the screen instead of always two
  device pixels per logical pixel, so that a low-density screen does not
  show everything at half size; the protocol does not report pixel
  density to the app yet. (P2)

## Widgets

- [x] Widgets ([design](docs/widgets.md)): a widget tree with layout,
  pointer capture, hover, and messages; stacks, rows, columns, grids,
  labels, images, buttons, particles, app views, and layers. (P1)
- [x] Dragging (`Drag`), with `Slider` and `Toggle`. (P1)
- [ ] Decide which widgets let presses through by default: today each
  widget that covers others sets `pointer_transparent` itself
  ([open points](docs/scene-graph.md#open-points)). (P1)
- [x] Scroll view, after clipping, with momentum and the wheel on the
  display ([direct manipulation](docs/direct-manipulation.md)). (P1)
- [x] Rubber banding at a scroll view's ends, with springs
  ([direct manipulation](docs/direct-manipulation.md), step 5). (P1)
- [ ] A test harness in the SDK that runs widgets against a display
  `Scene`, with taps, drags, and finders
  ([widget roadmap](docs/widget-roadmap.md), item 1). (P1)
- [x] Views: an app describes its widgets for its state, and the widgets
  are reconciled with the description
  ([design decision 16](docs/design-decisions.md#16-apps-describe-their-widgets-as-views-reconciled-with-the-widget-tree)). (P1)
- [x] Views for particles and app views. (P1)
- [x] Views for the remaining widgets: images and layers. (P1)
- [x] Keys for lists of views, so that a row keeps its widget when rows
  are inserted or reordered (`Keyed`). (P1)
- [x] Animate the changes of a view's style (`.animate`). (P1)
- [x] Animations that start from a given value (`.enter_from`), commands
  from `update` (`Commands::after`), and effects described as state,
  such as a burst of particles, which the launcher needed
  ([design decision 18](docs/design-decisions.md#18-an-update-asks-for-commands-and-effects-are-state-where-they-can-be)). (P2)
- [ ] Skip reconciling a view whose inputs did not change. (P2)
- [x] A `scroll_to` command, with which an app made of views scrolls a
  scroll view, for example back to the top, gliding there on the display,
  as `WidgetMut::scroll_to` does for an app that changes widgets by hand. Where it is
  scrolled stays the display's, not the app's state, which would take a
  message for every frame of a scroll
  ([design decision 18](docs/design-decisions.md#18-an-update-asks-for-commands-and-effects-are-state-where-they-can-be)). (P2)
- [ ] Split an app into parts, each with its own state, messages,
  `update`, and `view`: a view that maps the messages of its widgets to
  the app's, such as `part.view().map(Msg::Part)`, as Elm's `Html.map`
  does. `update` is already a reducer and needs nothing new
  ([widgets](docs/widgets.md#compared-with-reducers)). (P2)
- [x] Write the launcher as views, as the calculator, 3D cards, Controls,
  and List apps are. (P2)
- [ ] Drop property sets that repeat what was sent, and stop layout
  changes at widgets whose size is fixed (widget roadmap, item 3). (P2)
- [ ] Lazy lists: rows the app supplies as they come into view (widget
  roadmap, item 4). (P2)
- [ ] Semantics on widgets, for accessibility, tests, and focus (widget
  roadmap, item 6). (P2)
- [x] Layout widgets that own their children's frames: they slide them
  with their view's transition, and let them enter and leave on item
  layers of their own; `Style` still sets no frame
  ([design decision 20](docs/design-decisions.md#20-a-layout-widget-owns-its-childrens-frames-and-animates-them)). (P2)

## Apps

- [x] Build the calculator, the cards, and the launcher from widgets. (P1)

Work on the launcher is planned in
[WireOS's TODO](https://github.com/wireos-dev/wireos/blob/main/TODO.md#launcher), where the launcher lives.

## Languages

Which language apps and widgets are written in is decided for the whole
system, in
[WireOS's design decision 11](https://github.com/wireos-dev/wireos/blob/main/docs/design-decisions.md#11-widgets-and-everything-above-them-are-written-in-typescript):
TypeScript, with the protocol as the boundary between the two languages.
That document is the one to follow; what is planned here comes from it.

- [ ] Write the widgets, layout, and views again in TypeScript, as one
  library that runs on any JavaScript runtime and depends on nothing but
  the runtime of Protocol Buffers. The experiments that come first are in
  [WireOS's TODO](https://github.com/wireos-dev/wireos/blob/main/TODO.md#typescript-apps). (P1)
- [ ] Test that library against the display's scene, with
  `viewwire-display` compiled to WebAssembly. (P1)
- [x] Remove the Rust widgets once the TypeScript ones replace them, so
  that `viewwire-sdk` ends at `SceneGraphApp`. (P2)

## Protocol, before public release

- [ ] Version negotiation: both ends exchange the protocol version and the
  features they support when a connection opens; how finely is
  [open question 10](docs/open-questions.md#10-how-is-the-protocol-versioned). (P1)
- [ ] Queries: the app asks the display about itself, first which fonts it
  has and how large text is, for widget layout, asking for all the text
  of a screen in one message ([design decision 21](docs/design-decisions.md#21-the-app-lays-out-widgets)); later limits such as its
  largest texture. Decide open question 5 first; version negotiation may
  be the same exchange. (P1)
- [ ] Define what happens on reconnection: whether the app starts over or
  resumes the session. (P1)
- [x] Decide whether the app should be told when an animation finishes:
  it is not (design decision 20). (P2)

## Transport and deployment

- [x] Support WSS (WebSocket Secure): serve the demo over HTTPS and WSS
  behind a reverse proxy that terminates TLS, documented in
  [Building and running WireOS](https://github.com/wireos-dev/wireos/blob/main/docs/building-and-running.md#serving-it-over-https).
  (P2)
- [x] Move the demo server and its launcher to the
  [wireos](https://github.com/wireos-dev/wireos) repository, and the
  example apps to `builtin-apps` and `demo-apps`, each app running as a
  process of its own. (P1)
- [x] Carry the protocol over a byte stream, such as a Unix domain socket,
  with a length before each message. (P1)
- [x] Embed an app that runs in another process (`RemoteApp`). (P1)
- [ ] Wake an app when a message for it arrives from outside, so that
  `RemoteApp` need not look for messages every few milliseconds. (P2)

## Native displays and bundled apps

- [ ] macOS display: a native display written in Swift with the macOS SDK,
  rendering with Metal, implementing the protocol from the `.proto`
  file. (P2)
- [ ] Bundled app: an app shipped together with the macOS display and run on
  the same Mac, still as two processes: the display and the headless app.
  They connect over a Unix domain socket instead of a network port, so
  nothing else on the network can reach the app. The socket is a byte
  stream, so each message gets a length prefix. The socket lives in a
  directory only the user can open, and each end can check the other's
  user with `getpeereid`. (P2)

## Quality

- [x] Show an overlay on the web display while it cannot reach the
  server, saying so and that it is trying again: the old scene stays on
  screen but nothing responds, so it looks broken
  ([robustness](docs/robustness.md#losing-the-connection)). (P1)
- [x] Screenshots of the web display from a headless browser, for visual
  checks and regression tests (`scripts/screenshots.py`, now in the
  `wireos` repository). (P2)
- [ ] An example app in this repository, so that the display can be
  drawn and its two renderers compared without the other repositories,
  and the comparison run in this repository's CI. (P2)
- [x] Measure performance with many layers: message sizes and the display
  core's time ([performance](docs/performance.md)). (P2)
- [ ] Measure the web display's frame time in the browser on real GPUs,
  with a demo app of many layers and the frame time split by step in the
  debug overlay. (P2)
- [ ] Skip layers outside the viewport, or clipped away, in the draw walk
  and the hit test. (P2)
- [ ] Find why applying 1,000 layers costs more per layer than applying
  10,000 ([performance](docs/performance.md#findings)). (P3)
- [ ] Accessibility: carry enough meaning in the scene graph for screen
  readers. (P2)
