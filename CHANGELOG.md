# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/). Before
1.0, a minor version may contain breaking changes. Each version opens with
a one-line summary.

## [Unreleased]

## [0.4.0] - 2026-12-27

Widgets and everything above them are written in TypeScript, in `ts/`;
the Rust library ends at the layer level.

### Added

- The layer level of the app-side library in TypeScript, in `ts/`, ported
  from `viewwire-sdk`: `SceneProxy` with properties, animations, looks,
  and gesture values, `Session`, `SceneGraphApp`, and `serveOnStdin`,
  which runs an app on the socket that is its standard input, on Bun or
  Node.
- The core of the widgets in TypeScript, ported from `viewwire-sdk`: the
  widget tree `Widgets` with layout, layout transitions, item effects,
  and pointer input, `Stack`, `Row`, `Column`, `Spacer`, `Label`, and
  `Button`, `Press`, `Commands`, and `ImperativeApp` with
  `ImperativeAdapter`.
- The other widgets in TypeScript: `Grid` with `Cell`, `Image`, `Slider`,
  `Toggle`, `ScrollView`, `Layers`, and `Particles`, and `Drag`. Only
  `AppView`, `Embed`, and the widgets of remote apps are not ported.
- Views in TypeScript: an `App` has an `update` and a `view`, and
  `serveOnStdin(app)` runs it. A widget's constructor is its view, and
  `element` gives it children, a sizing, a style, and transitions; an
  array of views, `undefined`, and `false` are views too, `Keyed` keeps
  widgets by key, and `Cell.with` puts a view in a cell of a grid. A
  view that would send a message its app does not take is a type error,
  and `unreachable` makes a `switch` that misses a kind of message one.
- The scene that the TypeScript tests draw with describes a gradient by
  the color of its first stop, by how it is blended, by where it runs,
  and by how many stops it has, and describes the images drawn
  offscreen, each with its opacity and its lens. The pointer of the
  `Bench` can be cancelled, can leave, and can be one of several, and
  its viewport can change size.
- `connectDescriptor` in TypeScript opens a stream on any socket the
  process inherited, on Bun or Node, as `serveOnStdin` does on standard
  input, so that a library with a connection of its own needs no
  runtime's modules.
- An app in TypeScript can show what happens outside the display, such
  as a message on a connection of its own, without waiting for input:
  `App.connect` gives an app made of views a function that sends it a
  message at any time, and `SceneGraphApp.onWake` gives an app of layers
  one that has it ticked immediately. The `Bench` of `viewwire/testing`
  shows such a message as soon as it is sent.
- [The SDK: writing an app](docs/sdk.md), the guide to the TypeScript
  library, and the [widget reference](docs/widget-reference.md)
  rewritten for it; a test fails unless every TypeScript code block they
  show is an example in `ts/test/docs` that compiles.

### Changed

- `scripts/build-web.sh` uses `VIEWWIRE_BUILD_ID` from the environment
  as the display's build ID when it is set, so that a system the display
  is built into can have it show the system's version.

### Fixed

- In TypeScript, an app made of views that has a property called `start`
  is run as one, not as an app of layers; an object that could be either,
  and an `ImperativeApp` without its `ImperativeAdapter`, are refused with
  an error that says so.
- In TypeScript, `Widgets.add` refuses a widget that is in a tree already,
  where it made a second node that shared the state and the layers of the
  first.
- In TypeScript, `Widgets.setChildren` refuses a cycle before it changes
  anything, where it left parent links that looped and the next layout
  never ended.
- In TypeScript, a transition is validated when it is given, wherever it
  is kept for later: `Widgets.setLayoutTransition`, the `animate` of
  `element`, `Commands.glideTo`, and the methods of sliders, toggles,
  scroll views, buttons, and labels that take one. A bad one used to fail
  in a later layout, or after the widget had already changed.
- In TypeScript, a widget that was removed while a pointer left others is
  not notified that the pointer left it, which threw.
- In TypeScript, a widget that is laid out or given an event from inside
  one of its own methods throws "a widget is laid out inside itself" or "a
  widget handles an event inside itself", as the Rust library panics,
  where it was called again with its state half changed.
- In TypeScript, a widget that is laid out or given an event from inside
  one of its own methods throws "a widget is laid out inside itself" or "a
  widget handles an event inside itself", as the Rust library panics,
  where it was called again with its state half changed.
- In TypeScript, an interval from `tickInterval` that is NaN, negative, or
  infinite is an error, which ends an app that is served, and one longer
  than a timer can wait is shortened to that: each used to become a timer
  that fired every millisecond.
- In TypeScript, `serve` sends the first transaction also when the stream
  delivers the viewport before `connect` has returned; it was taken and
  never written.
- In TypeScript, a message from the display in which a known field carries
  another wire type than the protocol declares is dropped as a decode
  error, as prost drops it; protobuf-es read the field by its declared
  type and the rest from the wrong place. Unknown fields are still
  skipped, and groups are refused.
- In TypeScript, an app made of views receives its viewport before
  `connect` and so before the messages sent while it connects, and what
  those messages asked to scroll is scrolled in the first view. A message
  from outside the display that is still queued is handled before a later
  message of a widget and before a change of the viewport, and without
  anything to wake, `ViewAdapter.tickInterval` requests a tick immediately
  while one is queued.
- In TypeScript, a `WidgetView` whose `makeWidget` makes a widget of
  another class than its own is reconciled with that widget, where the
  first reconciliation threw.
- In TypeScript, what `element`, `Keyed`, and `Cell.with` return is
  frozen, with the options and the arrays of views given to them: an app
  that mutated a view it had already returned, such as by appending to an
  array of children it kept, broke reconciliation silently, and now gets a
  `TypeError`. The guide says that a view is immutable.
- In TypeScript, a slider keeps and compares its value in single
  precision, as the protocol carries it, so setting the value the display
  just reported, such as 0.3, sends nothing; `Slider.value` returns that
  number. A scroll view computes its offset from a gesture in single
  precision, which gives 210 where it gave 209.9999964.
- In TypeScript, a `Layers` widget whose described layers the app replaced
  by hand throws when a view describes other layers, as the Rust library
  panics; it restyled or removed the app's own layers instead.
- In TypeScript, a `Look`, the bindings, snap points, and transition of a
  `GestureValue`, and `Keyframes` keep frozen copies of what they are made
  of, so that mutating the objects afterwards cannot bypass the validation
  done when they were given.
- In TypeScript, `Particles` computes where its particles rest, drift, and
  burst to step by step in single precision, which gives the numbers of
  the Rust library; computed in double precision, they could differ by one
  step.

### Removed

- The Rust widgets: the module `viewwire_sdk::widgets`, with the widget
  tree `Widgets`, layout, `Style`, every widget, `Press`, `Drag`,
  `GridLayout`, views, `App`, `ImperativeApp`, their adapters, `Commands`,
  and `AppView`, and `viewwire_sdk::App` at the crate's root. Widgets and
  everything above them are in the TypeScript package `viewwire`, which
  the Rust ones were ported to and audited against. `viewwire-sdk` keeps
  the layer level: `SceneProxy`, `SceneGraphApp`, `Session`, `serve`,
  `stream`, `Embedded`, and `RemoteApp`. `AppView` has no replacement: a
  host embeds an app in a layer with `Embedded`.
- `viewwire_sdk::IntoSceneGraphApp`: `Session::new`, `Embedded::start`,
  `serve::serve`, and `serve::serve_on_stdin` take a
  `Box<dyn SceneGraphApp>`, which is what a caller without widgets
  already passed.

## [0.3.0] - 2026-12-26

Apps can run as processes of their own, and the demo server, its
launcher, and the example apps moved to repositories of their own. From
this version on, ViewWire carries the version of the whole system
([WireOS's design decision 13](https://github.com/wireos-dev/wireos/blob/main/docs/design-decisions.md#13-all-repositories-carry-the-version-of-the-system)),
which is why this is not 0.2.4.

### Changed

- `AppView` takes the type of its host's messages, `AppView<M>`.
- The demo server, its launcher, and the example apps moved out of this
  repository, each app now running as a process of its own: the server and
  the launcher to [wireos](https://github.com/wireos-dev/wireos), the calculator to
  [builtin-apps](https://github.com/wireos-dev/builtin-apps), and the
  cards, the controls, and the list to
  [demo-apps](https://github.com/wireos-dev/demo-apps).
  `scripts/screenshots.py` moved to `wireos` with them.

### Added

- An app can end by itself (`SceneGraphApp::finished`), and
  `AppView::on_exit` tells its host.
- `viewwire_sdk::stream` carries the protocol over a byte stream, such as
  a Unix domain socket, with length-prefixed messages.
- `viewwire_sdk::serve` runs an app as a process of its own, for a host
  at the other end of its standard input.
- `RemoteApp` shows an app that runs in another process, embedded like
  any other app, and confines it to the layers it created (design
  decision 24).

## [0.2.3] - 2026-12-24

Layout widgets animate their children, scroll views stretch at their
ends, and every widget has a view.

### Added

- A layout widget slides its children: `.animate(transition)` on the
  view of a column, a row, a grid, or a stack makes the frames of the
  children it places change with that transition when one is added,
  removed, or resized, and widgets inside it without a transition of
  their own do the same. `Widgets::set_layout_transition` sets it for an
  app that changes its widgets itself. A child's first frame, and every
  frame when the viewport changes, is still set at once
  (design decision 20).
- A layout widget lets its children enter and leave:
  `.items_enter_from(style)` and `.items_exit_to(style)` on its view,
  or `Widgets::set_item_effects`, make a child added later fade or grow
  in, and a removed child leave before its layers go, on an item layer
  that the layout widget keeps around each child.
- `Image` and `Layers` are views, so every widget is: an app made of
  views describes an image by its path, and the layers of a `Layers`
  widget by their properties, `Layers::new().layer(props)`.
- An app made of views scrolls a scroll view with a command:
  `commands.scroll_to(id, offset)`, or
  `commands.glide_to(id, offset, transition)`, which lets the display
  move the content there. The command names the view by a `ScrollId`
  that the app made and gave it with `ScrollView::id`. The widget has
  `glide_to` too, and `Widgets::find` finds a widget by what it holds.
- A widget's own layers can keep up with its frame when a layout widget
  animates it: `LayoutCx::set_frame` changes a layer's frame the way the
  widget's own frame changes in the layout pass, and
  `LayoutCx::transition` tells how.
- Rubber banding on the display: a gesture value with `rubber_band`, a
  new field of `SetGestureValue`, can be pulled beyond its ends, ever
  less the further the pointer goes, and springs back when released; a
  fling that reaches an end bounces. The app still hears only values
  from 0 to 1 (design decision 23).
- A scroll view stretches at its ends: content dragged beyond one
  follows ever less and springs back, and a fling that reaches an end
  bounces, as long as there is something to scroll.
- The List demo shows animated layout: a tap removes a row, which
  shrinks away while the rows below slide up, and Add puts a new row at
  the top, which grows in, and glides the list back to the top to show
  it.
- The launcher keeps the cards, the controls, and the list in a folder,
  Demo, as on a tablet: tapping its icon opens a panel with their icons
  over the dimmed home screen, and a tap outside closes it. The
  calculator's icon shows the four operators.
- The web display shows a message over the scene while its connection
  is lost, and dims the scene, which stays on screen but does not
  respond; the message goes when the display has connected again.

### Changed

- The glass over the launcher's icons bulges less: its lens magnifies
  the middle of an icon by a quarter instead of two thirds.
- A `GestureEvent` also carries `span`, the length of the value's track
  in logical pixels when the display computed the value. This breaks the
  protocol.

### Fixed

- A child that leaves a layout widget is drawn where it was among its
  siblings while its exit plays, instead of under all of them.
- A scroll view whose content grows or shrinks while a gesture event is
  on its way keeps its place: it used to read the event's value along
  the new range, and the content jumped at the next change.

## [0.2.2] - 2026-12-24

The viewer is renamed the display, in the code, the protocol, and the
documents.

### Changed

- The program on the user's device is now called the **display**, not
  the viewer (design decision 22): the crate `viewwire-viewer` is
  `viewwire-display`, the protocol's envelopes are `AppToDisplay` and
  `DisplayToApp`, and `web/viewer.css` is `web/display.css`. The
  hardware is called a screen. Entries below keep the old name.

## [0.2.1] - 2026-12-24

Views: apps describe their widgets for their state, and the framework
changes only what differs; updates ask for commands such as timers, and
animated views glide knobs and colors on the viewer.

### Added

- Views: an app that implements `App` describes its widgets for its
  state in `view`, and after every message the widgets are reconciled
  with the new description, changing only what differs (design decision
  16). Labels, buttons, sliders, toggles, scroll views, stacks, rows,
  columns, grids, and spacers are views; tuples, `Vec`, `Option`, and `AnyView` combine
  them, and `Cell::with` puts a view in a cell of a grid. `Keyed` keeps
  each view's widgets by key when views are reordered, and `.animate`
  animates the changes of a view's style.
- Relative gesture values, snap points, and taps: a value that moves with
  the pointer from where it is, settles on the nearest snap point when
  released, or moves to the next on a tap, with a transition (design
  decision 13). The SDK sets them with `GestureValue::relative`,
  `snap_points`, `tap_to_next_snap_point`, and `transition`.
- `clips_children` on a layer clips its descendants to its frame and
  rounded corners, in drawing and in hit testing, and flattens them into
  its plane (design decision 14). The SDK sets it with
  `Props::clips_children` and `Style::clips_children`.
- Momentum and the wheel for gesture values: a value released while it
  moves coasts on, slowing down at a deceleration rate, and a wheel over
  its handle moves it (design decision 15). The SDK sets them with
  `GestureValue::momentum` and `GestureValue::wheel`.
- `ScrollView`, which clips its child and scrolls it along one axis on the
  viewer, with a drag, a fling, or the wheel.
- A List demo app: a long list of rows in a scroll view.

### Changed

- `Toggle` flips on the viewer as soon as it is tapped, and its knob can
  be dragged across; the app hears where it settled.
- The Controls app has a toggle that inverts the color.
- The launcher, calculator, 3D cards, Controls, and List apps are
  written as views of their state.
- The functions given to `Slider::on_change` and `Toggle::on_change` must
  be `Sync`, since a slider or a toggle is now also a view, which is
  copied into its widget.
- `AppView::running(start)` is a view that runs an app while it is
  shown, and `Particles` is a view whose particles burst and gather back
  as `scattered` changes.
- The Controls app has a Reset button: the knobs glide back to where they
  started, and the swatch's color with them.
- `.animate` on a slider's view glides its knob to a value the app sets,
  through `WidgetView::reconcile_widget_animated`, which a widget with
  values of its own can implement. Labels, buttons, toggles, and sliders
  change their own colors with it too, and a toggle's knob slides with
  it.
- `.enter_from(style)` on a view: a widget that is built animates from
  `style` to its own, so that it can grow or fade in.
- Commands: an `App`'s `update` is given `Commands`, with which it asks
  for work outside its state; `commands.after(delay, message)` sends the
  app a message later (design decision 18). `App::viewport_changed`
  tells an app its viewport, and a test can set the viewport with
  `SceneProxy::set_viewport`.
- The app traits are named after how an app is written (design decision
  17): `App` is now `SceneGraphApp`, the lowest level, written with
  layers; `WidgetApp` is `ImperativeApp`, and `AppAdapter` is
  `ImperativeAdapter`; and `App` is the trait for apps written as views.
  `Session::new`, `Embedded::start`, and `AppView::start` take an `App`
  directly.

## [0.2.0] - 2026-12-24

Basic widgets: apps are built from a widget tree with layout and input,
and the viewer responds to presses and drags by itself, without a round
trip to the app.

### Added

- `SetLooks`, hover and pressed looks: values a layer shows by itself
  while a pointer is over it or pressing it, faded in and out by the
  viewer without a round trip to the app (design decision 11). The SDK
  sets them with `SceneProxy::set_looks` and `Look`, and `Button` shows
  its pressed background through one.
- `SetGestureValue`, gesture values: numbers from 0 to 1 that the viewer
  drags by itself while a pointer drags on a layer, with bindings that
  make other layers follow, reported to the app with `GestureEvent`
  (design decision 12). The SDK sets them with
  `SceneProxy::set_gesture_value` and `GestureValue`, and hears them with
  `App::gesture` and `Widget::gesture`; `Slider`'s knob follows the finger
  through one.
- The web viewer reloads its page when it connects to a server that
  offers another build of it, so that a page left open across an update
  does not keep running a viewer that ignores what the app now sends.
  The debug overlay and the console show which build runs.
- A Controls app in the demo launcher, whose sliders mix a color: the
  knobs follow the finger on the viewer, and the swatch follows a round
  trip later.
- Widgets, which apps are built from instead of layers
  (`docs/widgets.md`). `Widgets` holds an app's widgets as a tree that is
  part of the scene graph, lays them out in one pass, passes pointer
  events to them with capture, interception, and hover, and returns the
  messages they send. The first widgets are `Stack`, `Row`, `Column`,
  `Grid`, `Spacer`, `Label`, `Image`, `Button`, `AppView`, which runs
  another app, and `Layers`, whose layers the app makes itself; every
  widget has a `Style`. Widgets can be ticked and hear when they are
  removed. An app made of widgets implements `WidgetApp`, which
  `AppAdapter` runs as an `App`.
- `pointer_transparent`, a layer property that lets presses pass through
  the layer itself to the layers beneath it, while its children are still
  hit.
- `Slider`, a widget for choosing a value by dragging a knob, and `Drag`,
  which follows a drag past a small slop for any widget that can be
  dragged.
- `Toggle`, a switch that flips when tapped.
- `cargo run --release -p viewwire-sdk --example perf` measures what
  scenes of 100 to 10,000 layers cost: the size of the messages, and the
  time the app and the viewer core take for each step.
- `scripts/screenshots.py` draws scenes of the demo in headless Chrome
  with a clock that moves only when told, so the pixels are the same
  every time, and compares WebGPU with WebGL 2, and a baseline revision
  with the working tree.

### Changed

- When the GPU is reset, the web viewer sets its renderer up again on the
  same canvas, with the same API, and draws again, instead of asking for
  the page to be reloaded.
- The `viewwire-app` crate is renamed `viewwire-sdk`: it is the framework
  that apps are written with, not an app.
- `Ui` in `viewwire-sdk` is renamed `SceneProxy`, after its role: the
  app's stand-in for the viewer's scene graph.
- The calculator, the 3D cards, and the launcher are built from widgets.
- `Particles` is a widget, and presses pass through its particles.
- The web viewer always draws two device pixels per logical pixel,
  whatever the display's density or the browser's zoom, so zooming the
  page no longer changes the viewport or the size of anything on screen.
  The debug overlay shows the scale and the device pixel ratio.
- The web viewer keeps the browser from zooming the page with Ctrl and the
  mouse wheel, a trackpad pinch, or Ctrl or Cmd with plus, minus, or zero.

### Removed

- The layer-based `widgets::Button`; the widget tree's `Button` replaces
  it.

### Fixed

- WebGL 2 antialiased rounded corners narrower than a pixel, as on a
  layer scaled down, differently from WebGPU: it now measures the edge
  the same way.

### Security

- The web viewer's page sets a Content Security Policy: scripts, styles,
  and images only from the page's origin, no inline script, and Trusted
  Types. Its style and script move from `index.html` to `viewer.css` and
  `main.js`.
- The demo server refuses a WebSocket upgrade whose `Origin` is not the
  host it was sent to, so that another site cannot open a session in the
  user's name.

## [0.1.7] - 2026-12-21

Hardening from a review of the whole codebase: the viewer bounds and
clamps what an app sends, and many small fixes and tests.

### Added

- In debug builds, the app framework panics where an app sets a value the
  viewer would reject, naming it, instead of sending a transaction the
  viewer drops whole.
- When the GPU is reset, the web viewer says in its status line that the
  page must be reloaded; it used to stop drawing without a word.
- `build-web.sh` checks the wasm-bindgen CLI's version before building.

### Changed

- The viewer clamps every animated value to its valid range, so an easing
  curve that overshoots or extreme keyframes can no longer display an
  invalid opacity, color, radius, or lens. Design decision 10.
- Every number in a message must be at most 1,000,000 in magnitude, a
  viewer holds at most 50,000 layers, and setting the children of a layer
  with more than 256 ancestors is invalid. Breaking: such messages were
  accepted before.
- A layer with a subtree effect that hides its whole subtree also keeps it
  from being hit; the docs now say so.
- The demo server ends a session whose viewer stops reading for 30
  seconds, and prepares the launcher's photo with a third less memory.
- The web viewer downloads a background image that failed again, after 5
  seconds and then twice as long each time, up to 5 minutes. The demo
  server tries a failed photo download again only after 30 seconds, and
  answers at once in between.
- `Session` calls `viewport_changed` only when the size changes, as
  `Embedded` does.

### Fixed

- WebGPU stopped drawing, and WebGL left out the inner image, when a
  subtree effect was inside another.
- WebGL drew a picture larger than the GPU's texture limit as a black
  rectangle; it is now skipped.
- A light animated to face the other way made everything it lit flash
  unlit halfway.
- On phones, the canvas was taller than the visible area.
- `Ui` sent animations and children lists the viewer rejects: keyframes
  with a background image, animations with no target, and a child listed
  twice. `GridLayout` could compute negative sizes.
- On the calculator, ± before the first digit lost its sign.
- With another mouse button held, the web viewer did not report presses
  of the primary button.
- On the launcher, tapping an icon again while its app was still closing
  did nothing.

## [0.1.6] - 2026-12-21

Glass lenses through subtree effects, timelines, pointer movement, and
background images downloaded over HTTP.

### Added

- The debug overlay shows the bytes downloaded from and uploaded to the
  app per second. WebSocket framing is not counted.
- Subtree effects: a layer's `subtree_effect` draws it and its descendants
  into an offscreen image on the viewer, flattened and clipped to its frame,
  then draws the image through the effect with group opacity. The first
  effect is a lens that magnifies like a glass dome. Both web renderers draw
  images in passes of their own. Design in `docs/offscreen-subtrees.md` and
  design decision 6.
- The launcher's icons are under glass: a lens over each face, a lighter
  rim, and a band of light that sweeps across every 30 seconds, brighter
  than white on HDR displays. A mouse over an icon shines a light on it,
  coming in from the pointer's side of the icon's center: a sharp
  reflection and light focused on the far side move with it. Icons are 80%
  opaque, so the particles behind them show through.
- Timelines: `Animate` has `keyframes`, values an animation passes through
  on its way to its target, and `keyframe_easings`, a curve for each
  segment. Apps use `Keyframes` with `Ui::animate_through`. Design decision
  8.
- A launcher icon swells by a tenth and wobbles back like jelly when the
  mouse enters it.
- Opening an app bursts the launcher's particles: they fly off the screen
  over the opening app along curved paths, growing and fading, and gather
  back when the app closes. A breathing particle now fades as it grows.
- Pointer movement: `PointerEvent` has `PHASE_MOVE`, reported while a
  pointer is down or hovering, at most once per pointer per frame, and
  `PHASE_LEAVE`, when a hovering pointer leaves the drawing area. Apps see
  them as `PointerPhase::Move` and `PointerPhase::Leave`. Design decision 7;
  open question 4 asks whether the viewer should respond to input without a
  round trip.
- `DrawCommand::flatten_offscreen` places what offscreen images hold on
  screen, for tests.
- Background images: a layer's `background_image` names an image by its
  path on the origin the session came from, and the viewer downloads it
  with HTTP GET and draws it over the background color, scaled to cover the
  frame. Apps set it with `Props::background_image`. Design decision 9,
  which partly answers open question 2.
- The launcher's background is the Andromeda galaxy, darkened toward the
  edges. The demo server downloads the photo (CC0, from Wikimedia Commons)
  when it starts, scales it to 6016 pixels wide, enough for a 6K display,
  and serves it to viewers; the repository does not hold it.
- Viewers draw background images up to 8192 pixels on a side.

## [0.1.5] - 2026-12-20

A WebGPU renderer, HDR colors and highlights, and a debug overlay.

### Added

- The web viewer renders with WebGPU when the browser supports it, and
  with WebGL 2 otherwise. Both draw the same vertices with ports of the same
  shader. `renderer=webgpu` or `renderer=webgl` in the page's query string
  forces one. The console says which one draws.
- A translucent debug overlay in the web page's bottom right corner shows
  which renderer draws, why WebGPU is not used (for example, a page served
  over plain HTTP is not a secure context, and browsers offer WebGPU only to
  secure contexts), the viewport, and the frames drawn per second.
- `docs/troubleshooting.md`: why WebGPU may not be used, how to get it on
  a page served over plain HTTP, and why HDR may be off.
- HDR in the protocol: red, green, and blue may go above 1, up to 16, for
  colors brighter than SDR white; viewers that cannot show them clip to 1.
  Light no longer clamps such colors to 1. The WebGPU renderer shows them on
  HDR displays with a half-float canvas and extended tone mapping, and the
  debug overlay says whether HDR is on and, if not, why. `brighter` in
  `viewwire-sdk` scales a color's brightness.
- A light's `highlight_brightness` lets its highlight get brighter than SDR
  white on HDR displays; SDR displays draw the highlight as before.
  `Light::highlight_brightness` in `viewwire-sdk`.
- The centers of the launcher's particles are three times as bright as SDR
  white, and the cards demo's highlight four times, so they shine on HDR
  displays.

### Fixed

- The WebGL renderer multiplied gradient colors by their alpha twice, so
  translucent gradients, such as the launcher's particle halos, were drawn
  too faint.

### Changed

- CI caches the Rust build between runs, and builds the web viewer with the
  wasm-bindgen CLI as well.
- README: what ViewWire is, compared to X11.

## [0.1.4] - 2026-12-20

Gradients, additive blending, repeating animations, and glowing particles
on the launcher.

### Added

- The web page is titled "ViewWire demo" and has a favicon: three stacked
  layers. An `apple-touch-icon` PNG for iOS home screens is generated from it
  by `scripts/make-touch-icon.py`.
- Repeating animations in the protocol: `Animate` can repeat a number of
  times or forever, and autoreverse, ending at its start value. In
  `viewwire-sdk`, `Transition::plays`, `forever`, and `autoreverse`.
- Gradients in the protocol: `background_gradient`, linear or radial with up
  to 8 stops, drawn over the background color and interpolated in
  premultiplied alpha; it animates between gradients of the same form. The
  web viewer computes it per pixel, with the stops in a float texture.
  `Gradient` in `viewwire-sdk`.
- Additive blending in the protocol: `blend_mode` `add` adds a layer's own
  content to what is beneath it. `BlendMode` in `viewwire-sdk`.
- `Particles` widget in `viewwire-sdk`: glowing particles that drift and
  breathe, entirely with animations that repeat on the viewer.
- The launcher's home screen has particles behind the icons.
- `rgba` in `viewwire-sdk` builds a color with alpha.

### Changed

- `Transition`'s builders are `const fn`, so constant transitions can use
  them.

## [0.1.3] - 2026-12-20

A launcher that opens apps with a zoom transition, and rounded corners.

### Added

- `Embedded` in `viewwire-sdk` runs an app inside a layer of another app:
  the embedded app sees the layer's size as its viewport, its root goes into
  the layer, and stopping it removes every layer it created.
- Launcher app: a home screen with a grid of app icons, and a bar with a
  Home button while an app runs.
- `corner_radius` in the protocol: rounds a layer's background, text clip,
  shadow, and hit area with circular corners, limited to half the shorter
  side. The web viewer draws the corners antialiased from a signed distance
  and blurs rounded shadows in the fragment shader. `Props::corner_radius`
  in `viewwire-sdk`; the launcher icons, cards, and calculator are rounded.
- `Ui::animate_from` in `viewwire-sdk` animates from explicit start values.
- Launcher transitions: an app grows out of its icon as the home screen
  zooms past, and shrinks back into the icon on Home before it is removed.

### Changed

- The demo server always runs the launcher at `/`; the `app` query
  parameter is gone.
- The demo server checks the app's tick interval after every event, so it
  can change while the session runs.

### Removed

- The animation demo app.

## [0.1.2] - 2026-12-20

3D transforms, shadows, lighting with highlights, and a cards example.

### Added

- 3D transforms in the protocol: a layer's `transform` translates, rotates,
  and scales it in 3D about an anchor point, animated per component;
  `child_perspective` gives a layer's children a shared perspective; and
  `backface_visible` hides a layer's content when its back faces the viewer.
  Transforms compose down the tree without flattening.
- Viewer core composes transforms into 4 by 4 matrices and hit-tests by
  mapping the pointer back onto each layer's plane.
- Web viewer draws transformed layers with perspective-correct texturing,
  clips text in the fragment shader, and mipmaps text textures.
- `Transform` and the new properties in `viewwire-sdk`.
- Cards example app at `/?app=cards`: a cover flow of cards that flip over.
- Shadows and light in the protocol: a layer's `shadow` draws a blurred
  copy of its frame beneath it, in its own plane; `child_light` lights a
  layer's descendants with a directional light, shading each layer flat by
  its angle to the light. Both can be animated.
- Web viewer draws shadows analytically in the fragment shader, without a
  blur pass.
- Specular highlights: a light's `specular` and `shininess` add a white
  Blinn-Phong highlight, computed per pixel by the web viewer from the
  perspective eye, so it slides across a layer as it turns.
- A shadow is drawn only outside its layer's frame, so it does not show
  through a translucent background.
- `Shadow` and `Light` in `viewwire-sdk`. The cards example is lit, casts
  shadows, flashes a highlight as a card turns toward the light, and has
  glass cards that the cards behind show through.

## [0.1.1] - 2026-12-20

Text, pointer input, the app framework, and a calculator example.

### Added

- Text in the protocol: a layer can show a single line of text, with a font
  request (family, size, weight, italic) and horizontal and vertical
  alignment, laid out and rasterized by the viewer inside the frame. The text
  color is a separate, animatable property.
- Web viewer draws text with the browser's font rendering, cached as
  textures and tinted in the shader, sharp at the device pixel ratio.
- Viewer-to-app direction of the protocol: `ViewerToApp`, carrying `Viewport`
  (the size of the drawing area) and `PointerEvent` (pointer down, up, and
  cancel). The viewer hit-tests each pointer event against what it displays
  and reports the topmost layer.
- Web viewer reports its viewport size and pointer presses, and passes the
  page's query string on to the WebSocket URL.
- `viewwire-sdk` crate, the app-side framework: `Ui` for building and
  changing the layer tree, a transport-independent `Session` that validates
  input from the viewer, an `App` trait, `Text` and `Font`, and widgets:
  `Button` and `GridLayout`.
- Calculator example app, served at `/` by default.
- `scripts/check.sh`, which runs rustfmt, clippy for the native and
  WebAssembly targets, and all tests; a GitHub Actions workflow that runs it;
  and workspace lint settings.
- This changelog.

### Changed

- The demo server runs apps through `viewwire-sdk` sessions and selects the
  app with the `app` query parameter. The animation demo moved to
  `/?app=demo`.

## [0.1.0] - 2026-12-20

First version: the protocol, a viewer core, and a WebGL web viewer.

### Added

- Design documents: philosophy, design decisions (proto3 as the IDL), open
  questions, and the protocol description.
- Protocol version 1 schema: layers with frame, opacity, and background
  color; a layer tree built from children lists; atomic transactions; and
  property animations with delay and cubic Bezier easing.
- `viewwire-viewer`: platform-independent viewer core with validation and
  animation.
- `viewwire-web`: WebAssembly viewer rendering with WebGL 2 over a
  WebSocket, reconnecting when the connection drops.
- `viewwire-demo-server`: serves the viewer and runs an animation demo.

[Unreleased]: https://github.com/wireos-dev/viewwire/compare/v0.4.0...HEAD
[0.4.0]: https://github.com/wireos-dev/viewwire/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/wireos-dev/viewwire/compare/v0.2.3...v0.3.0
[0.2.3]: https://github.com/wireos-dev/viewwire/compare/v0.2.2...v0.2.3
[0.2.2]: https://github.com/wireos-dev/viewwire/compare/v0.2.1...v0.2.2
[0.2.1]: https://github.com/wireos-dev/viewwire/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/wireos-dev/viewwire/compare/v0.1.7...v0.2.0
[0.1.7]: https://github.com/wireos-dev/viewwire/compare/v0.1.6...v0.1.7
[0.1.6]: https://github.com/wireos-dev/viewwire/compare/v0.1.5...v0.1.6
[0.1.5]: https://github.com/wireos-dev/viewwire/compare/v0.1.4...v0.1.5
[0.1.4]: https://github.com/wireos-dev/viewwire/compare/v0.1.3...v0.1.4
[0.1.3]: https://github.com/wireos-dev/viewwire/compare/v0.1.2...v0.1.3
[0.1.2]: https://github.com/wireos-dev/viewwire/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/wireos-dev/viewwire/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/wireos-dev/viewwire/releases/tag/v0.1.0
