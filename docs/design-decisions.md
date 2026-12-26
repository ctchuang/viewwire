# ViewWire Design Decisions

This document records significant design decisions, the reasoning behind
them, and the alternatives that were rejected. The principles these decisions
are judged against are in [philosophy.md](philosophy.md).

Each decision is numbered and dated with the day it was made. A decision that is later reversed is not deleted;
it is marked as superseded and linked to the decision that replaces it.

Decisions 16 to 21 were made when the widgets were written in Rust, and
their code and names, such as `Label::new("Hi")`, `AnyView`, and
`AppView`, are the Rust of that time. The widgets are written in
TypeScript now
([WireOS's design decision 11](https://github.com/wireos-dev/wireos/blob/main/docs/design-decisions.md#11-widgets-and-everything-above-them-are-written-in-typescript)),
and the Rust ones were removed after version 0.3.0. The decisions stand;
for the API as it is, see [The SDK](sdk.md).

## 1. Protocol Buffers (proto3) as the IDL and wire format

**Status:** Accepted\
**Date:** 2026-12-20

### Context

The app and the display exchange messages that describe a scene graph (i.e.,
a tree of layers), changes to it, animations, and user input. The protocol
needs a schema language (IDL) to define those messages and an encoding to
put them on the wire.

The choice is constrained by the philosophy:

- One generic display shows any ViewWire app, so the two ends will routinely
  be built from different versions of the protocol.
- The wire protocol must be specified independently of any implementation
  language (principle 8).
- A rewrite in Rattle is a long-term goal, so the encoding must be practical
  to implement without an existing library.
- Dependencies should stay few.

### Decision

Define the protocol in proto3 `.proto` files and encode messages in the
Protocol Buffers binary wire format. The Rust implementation uses `prost`.

### Rationale

1. **Version skew is the normal case.** Every protobuf field carries a tag,
   and a decoder skips fields it does not recognize. New layer properties and
   animation types can be added without breaking older displays.
2. **The specification is language-neutral.** The `.proto` files are the
   protocol specification, readable without reference to the Rust code.
3. **The wire format is simple enough to implement by hand.** It consists of
   varints, field tags, and four wire types. A decoder is a few hundred lines,
   which keeps a Rattle port feasible without official Rattle support.
4. **Native displays get code generation for free.** A future Mac or mobile
   display written in Swift or Kotlin can use existing protobuf tooling.
5. **The encoding is compact.** A property change costs one or two bytes of
   tag plus the value, and repeated numeric fields are packed.

### Alternatives considered

| Option | Strength | Why it was rejected |
|---|---|---|
| `postcard` / `bincode` (Rust types as the schema) | Simplest to start with; no IDL or code generation | Fields are untagged, so adding a field breaks compatibility; the specification is tied to Rust |
| FlatBuffers / Cap'n Proto | Zero-copy decoding | More complex, less ergonomic in Rust, and costly to port by hand to Rattle |
| CBOR / MessagePack | No schema required | Self-describing encodings are larger, and without a schema the specification exists only in code |
| Custom binary format | Full control and the smallest possible decoder | Compatibility rules, code generation, and tooling would all have to be built in-house |

Zero-copy formats pay off only when decoding is a bottleneck. Because
animations run on the display, the message rate is low, and decoding is not
expected to become one.

### Usage rules

- **One transport message carries one protobuf envelope message**, for example
  a transaction. There is no additional framing layer. The protocol therefore
  assumes only a bidirectional message channel, and the transport stays
  replaceable (principle 7).
- **Large binary payloads are not modeled as protobuf structures.** Content
  such as images and glyph atlases travels in a `bytes` field or in a separate
  binary message, and is referenced by ID.\
  *Amended 2026-12-20:* sending large content over the session is meant only
  for prototyping. The intended direction is for the display to download
  large content, such as images and video, over HTTP; how is
  [open question 2](open-questions.md#2-how-does-the-display-download-large-content-over-http).
- **The build must not depend on a system-installed `protoc`.** Use a
  pure-Rust compiler such as `protox`, or check in the generated code.

### Consequences

- `prost` allocates while decoding; it is not zero-copy.
- proto3 scalar fields do not distinguish "unset" from "set to the default
  value" unless declared `optional`. Property updates that send only what
  changed must use `optional` fields, which is a natural fit for that design.
- Generated code adds to the size of the WebAssembly display. The increase is
  expected to be modest.

## 2. Apps run inside other apps on the app side

**Status:** Accepted\
**Date:** 2026-12-20

### Context

A launcher shows a home screen and opens apps. Later it should animate
between them, for example by growing an app out of its icon, which needs the
home screen and the app on screen at the same time, in one scene graph.

### Decision

Embedding is an app-side feature of `viewwire-sdk`, not part of the protocol.
`Embedded` runs an app inside a layer of its host, the slot. While the
embedded app runs, its `SceneProxy` reports the slot's size as the
viewport, and its `set_root` makes its root the slot's only child. The host
decides which events the app receives, translates pointer positions into
the slot's coordinates, and removes every layer the app created when it
stops it.

### Rationale

- The display still sees one app and one scene graph, so the protocol needs
  no notion of apps, and transitions between apps are ordinary animations
  of the host's layers.
- Apps need no changes to be embedded: an app written for the whole display
  runs in a slot as it is.
- All apps share one `SceneProxy`, so layer IDs never collide.

### Alternatives considered

| Alternative | Why not |
|---|---|
| One session per app, switched by the server | Two apps can never be on screen together, so no transition can show both |
| Apps in the protocol (a display-side app or scene per app) | Adds a concept to every display for something the app side can do alone |

### Consequences

- An embedded app shares the host's layer ID space and must trust the host,
  which runs in the same process.
- The host translates pointer positions by the slot's origin only, so a
  transition may transform the slot but must end with no transform. Presses
  during the transition reach the app at the positions it will have.
- The display does not report finished animations, so a host that animates
  an app away removes the app after the animation's duration on its own
  clock.

## 3. Gradients and additive blending are layer properties

**Status:** Accepted\
**Date:** 2026-12-20

### Context

A launcher background of glowing, breathing particles needs a soft radial
falloff, light that adds up where particles overlap, and animations that
keep running. Gradients were listed under custom drawing in
[open question 1](open-questions.md), which is not decided.

### Decision

- `background_gradient` is a property next to `background_color`: a linear
  or radial gradient with up to 8 stops, in fractions of the frame,
  interpolated in premultiplied alpha.
- `blend_mode` is a property with the values `normal` and `add`, applied to
  the layer's own content only.
- `Animate` can repeat a number of times or forever, and autoreverse.

### Rationale

- A gradient fill has a fixed size and is evaluated per pixel in one pass,
  so it is as safe and bounded as a color. It does not need the drawing
  language that open question 1 is about, and does not decide it.
- Blending each layer's own content, not a subtree, needs no offscreen
  buffer, in keeping with how opacity works.
- Repeating on the display is principle 5 applied: an endless animation must
  not need endless messages.

### Alternatives considered

| Alternative | Why not |
|---|---|
| Wait for custom drawing (open question 1) | Blocks common shading on a hard, undecided question |
| Glow from a circle and its blurred shadow | Works today, but has no bright core, and cannot add light |
| Restart animations from the app on a timer | Costs messages forever, and stutters with the network |

### Consequences

- Open question 1 no longer needs to cover gradient fills, only drawing
  inside a layer.
- A display needs per-pixel gradients and a second blend function, both
  cheap on a GPU.
- A scene with an animation that repeats forever never stops redrawing
  while it is shown; apps should hide what is off screen.

## 4. The web display renders with WebGPU, and with WebGL 2 as a fallback

**Status:** Accepted\
**Date:** 2026-12-20

### Context

The web display rendered with WebGL 2 only. HDR output (see
design decision 5) is only possible on the web
with WebGPU, and WebGPU is the GPU API that browsers are developing. It is
not available in every browser yet.

### Decision

- The web display has two renderers, WebGPU and WebGL 2. It uses WebGPU when
  the browser offers it, and WebGL 2 otherwise. `renderer=webgpu` or
  `renderer=webgl` in the page's query string forces one.
- Both draw the same vertices and batches, built by code shared between
  them, with the same text rasterized by a 2D canvas. Their shaders are
  ports of each other, GLSL and WGSL, and must produce the same pixels.

### Rationale

- One set of draw commands, vertices, and batches keeps the renderers from
  drifting apart; only the GPU calls differ.
- Keeping WebGL 2 keeps the display working in browsers without WebGPU, and
  gives a second implementation to compare against: comparing the two
  found a bug in the WebGL renderer's gradients.
- Choosing the renderer from the query string makes either one easy to test
  in any browser.

### Alternatives considered

| Alternative | Why not |
|---|---|
| WebGPU only | Not yet in every browser |
| `wgpu`, which targets both APIs from one Rust API | A large dependency and a much larger WebAssembly binary for the two code paths this display needs |
| Translate one shader language into the other at build time | Another toolchain for about 300 lines of shader; the WGSL is validated in tests instead |

### Consequences

- Shader changes are made twice, in GLSL and in WGSL. Tests validate the
  WGSL and check that it agrees with the vertex layout.
- web-sys marks its WebGPU bindings unstable, so the workspace builds with
  `--cfg=web_sys_unstable_apis`, and a web-sys update may change them.
- The WebAssembly binary grows by about 100 KB.

## 5. HDR colors are extended-range sRGB

**Status:** Accepted\
**Date:** 2026-12-20

### Context

[Open question 3](open-questions.md) asked how colors express brightness
above the screen's standard (SDR) white, for HDR screens, and wider
gamuts. Glows and highlights look much better on HDR screens, and the web
display's WebGPU renderer can show HDR in browsers with extended tone
mapping.

### Decision

- Red, green, and blue may go above 1, up to 16. Up to 1 is SDR, 1 being
  SDR white; above 1 is brighter. Alpha stays from 0 to 1, and negative
  components stay invalid.
- A display that cannot show a component above 1 shows 1, after blending.
- Light does not make a component brighter than 1, or than it is unlit if
  it is above 1 already.
- A light's `highlight_brightness` (1 to 16, default 1) lets its highlight
  get brighter than SDR white. A display that cannot show HDR uses 1 for it,
  instead of clipping, because a highlight scaled up and then clipped would
  turn a larger spot white: on SDR screens highlights look as before.
- The web display shows HDR with WebGPU when the browser reports an HDR
  screen: a half-float canvas with extended tone mapping. Otherwise it
  draws as before and clips.
- Wide-gamut color is not decided; open question 3 keeps that part.

### Rationale

- One color type, no color space field: an app makes something brighter by
  going past 1, and every existing color keeps its meaning.
- The same scene works on every display. On SDR, clipping a white or gray
  keeps it neutral, so the HDR parts of a design degrade to what SDR
  screens showed before.
- It is how platforms already express HDR: extended-range sRGB on macOS and
  in the web's extended tone mapping.
- Light clamped to SDR white keeps the look of lit layers on SDR screens
  exactly as before, and does not dim HDR colors.
- 16 is far above what screens show today (a few times SDR white) and well
  within half floats.

### Alternatives considered

| Alternative | Why not |
|---|---|
| A brightness field next to each color | Two values to animate and interpolate for one color |
| A color space per color or per session | More than HDR needs; left to the wide-gamut question |
| Tone mapping on SDR screens instead of clipping | Changes every SDR color near white; clipping leaves SDR colors exact |

### Consequences

- A saturated color above 1 shifts toward white on SDR screens, as its
  components clip one by one. Apps should make neutral parts, such as the
  core of a glow, brighter than 1, rather than saturated ones.
- An HDR canvas uses twice the memory of an 8-bit one, so the web display
  uses it only on HDR screens. A window moved to a screen with a
  different range keeps its canvas until the page is reloaded.

## 6. Effects that read pixels apply to a layer's subtree, rendered offscreen

**Status:** Accepted\
**Date:** 2026-12-20

### Context

A glass dome over an app icon that magnifies it, and frosted glass that
blurs what it covers, read the pixels of a group of layers. Layers are
drawn one by one into the canvas, so no property can express them today.

### Decision

- A layer can have a subtree effect: its content and descendants are
  rendered into an offscreen texture on the display, then drawn through the
  effect. Pixels never leave the display.
- The effect applies to the layer's own subtree, not to what was drawn
  before it: the layer that distorts is the parent of what it distorts.
- The effects are a fixed list with bounded parameters, starting with a
  lens, with a blur planned; apps cannot send shaders.
- The details, including flattening, clipping, group opacity, and the
  draw commands, are in [offscreen-subtrees.md](offscreen-subtrees.md).

### Rationale

- Applying to the subtree makes the result depend only on the tree, not on
  drawing order or on unrelated layers behind it.
- Rendering a group into a texture and compositing it is a common
  technique in 3D UI, and the same mechanism later gives group opacity.
- A fixed list keeps every display able to draw every app, and keeps the
  cost of each effect known, as for gradients and shadows.

### Alternatives considered

| Alternative | Why not |
|---|---|
| Backdrop effects on whatever was drawn before the layer | Depend on drawing order and on unrelated layers |
| Shaders sent by the app | Security, portability, and protocol stability |

### Consequences

- An effect layer flattens its subtree into its plane and clips it to its
  frame.
- Each effect layer costs a texture and a pass on the display; a display may
  skip effects when out of texture memory.
- Renderers draw nested ranges of the draw list into textures.

## 7. Pointer movement is reported, coalesced to one per frame

**Status:** Accepted\
**Date:** 2026-12-20

### Context

Hover effects, such as light on an icon's glass that follows the mouse,
and dragging need the pointer's position between presses. A mouse reports
movement far more often than a screen shows frames, and with ViewWire each
report crosses the network to the app.

### Decision

- `PointerEvent` gains two phases: `PHASE_MOVE`, while a pointer is down
  or not, and `PHASE_LEAVE`, when a pointer that is not down leaves the
  drawing area.
- The display sends at most one movement per pointer for each frame it
  shows, with the latest position, and may skip movements while earlier
  messages are still queued for sending.
- Movement is never reordered with presses.
- Every display reports movement to every app; there is no subscription.

### Rationale

- A position nobody sees on screen is worth nothing to the app, so one per
  frame loses no visible information. It bounds the traffic at about one
  small message per frame while the pointer moves, and none while it rests.
- Skipping movements under backpressure keeps a slow network from
  building a queue of stale positions, which would make the lag grow
  instead of staying at one round trip.
- Keeping order with presses lets an app trust that the last movement it
  saw before a release is where the pointer was.

### Alternatives considered

| Alternative | Why not |
|---|---|
| Report every movement | Many times the traffic for positions no one sees |
| Apps subscribe to movement per layer | A new message and state on both sides; can be added later if traffic matters |
| Hover effects declared to the display | Needs logic on the display; see open question 4 |

### Consequences

- Hover effects lag the pointer by one round trip. Apps animate toward each
  new position over a short time to smooth it.
- The display's coalescing is a rule of the protocol, so apps must not rely
  on seeing every position.

## 8. Timelines are keyframes in an animation

**Status:** Accepted\
**Date:** 2026-12-21

### Context

An icon that wobbles like jelly when the mouse enters it overshoots its
size, comes back past it, and settles. One animation goes straight from a
start value to a target along one easing curve, so it cannot pass through
several values. Chaining animations by delay does not work either: a new
animation on a property replaces the one running on it.

### Decision

- `Animate` gains `keyframes`: values the animation passes through on its
  way to `to`, each at an offset between 0 and 1 of its progress, and
  `keyframe_easings`, an optional curve for each segment.
- Every keyframe sets exactly the properties that `to` sets.
- `easing`, repetition, autoreverse, replacement, and cancellation keep
  their meaning for the timeline as a whole.

### Rationale

- A wobble, a bounce, or a pulse is declared once and plays on the display,
  smooth whatever the network does (principle 5).
- Keeping a timeline one animation leaves the rules, and the lack of
  animation identity, unchanged.
- The same properties in every keyframe keep the display's work a plain
  interpolation per segment; properties that need other keyframes go in
  separate animations, which run side by side.

### Alternatives considered

| Alternative | Why not |
|---|---|
| A spring with mass, stiffness, and damping | One kind of motion only; keyframes can approximate it and express others |
| Animations queued one after another | Needs identity or ordering rules that replacement does not have |
| Keyframes that each set any properties | Every property needs its own list of segments; little gain over separate animations |

### Consequences

- The app library offers `Keyframes` and `SceneProxy::animate_through`.
- A spring can be added later as an easing, if keyframes are not enough.

## 9. Images are downloaded over HTTP from the session's own origin

**Status:** Accepted\
**Date:** 2026-12-21

### Context

Glass shows only over something it can bend: over a dark, plain
background, the launcher's lensed icons look flat until a light moves
across them. A textured background needs an image, and the protocol had
none. [Open question 2](open-questions.md) asks how a display should get
large content without carrying it in the session.

### Decision

- A layer's `background_image` names an image by its path on the origin
  the session came from. The display downloads it with HTTP GET and draws
  it over the background color, scaled to cover the frame.
- A path must start with a single `/`, so it cannot name another host.
- Until the image has loaded, or if it cannot be, nothing is drawn for it,
  and the app is not notified.

### Rationale

- HTTP brings caching by browsers, proxies, and CDNs, and keeps large
  downloads from blocking the session's transactions.
- Allowing only the session's origin keeps the trust rule of principle 6:
  an app cannot make the user's device contact third parties or the local
  network. The app's server stays in control of what each path serves.
- A path is the smallest reference that works: a display resolves it
  against an origin it already knows.

### Alternatives considered

| Alternative | Why not yet |
|---|---|
| Any URL | Lets an app track users through third parties and probe their networks |
| Content IDs, such as hashes, resolved on a base the session gives | Exact caching and integrity checking, but needs a way to publish content by hash; can be added as another field |
| Image bytes sent in the session | Large transactions delay everything behind them, and nothing is cached |

### Consequences

- An app that shows images needs its server to serve them over HTTP. An
  image published elsewhere comes through that server, as the WireOS server
  does with the photo behind its launcher: it downloads the photo, scales
  it, and serves it at a path of its own.
- Images private to a user need authentication, which is still open, as
  are other kinds of content such as video.

## 10. The display bounds what an app can make it hold, draw, or compute

**Status:** Accepted\
**Date:** 2026-12-21

### Context

The display validated each value against its range, but a review found
three ways an app could still get past that. An easing curve may overshoot
and keyframes take any valid values, so an animation could show an opacity
of 19.5 or a lens stronger than 0.9. Numbers only had to be finite, so
interpolating between two near the float limit overflowed to infinity.
Nothing limited the number of layers, and one transaction that built a
chain of 40,000 layers blocked the display for almost a minute in its cycle
checks.

### Decision

- Every displayed value is clamped to the range its message is validated
  against, after interpolation.
- Every number in a message is at most 1,000,000 in magnitude.
- A display holds at most 50,000 layers, and setting the children of a
  layer with more than 256 ancestors is invalid.
- A light whose direction comes out as zero while it is drawn gives way to
  the light from above.

### Rationale

- Principle 6: the display cannot trust the app to keep its curves tame or
  its trees reasonable, so it must enforce every bound itself. Clamping
  keeps the expressive overshoots that make motion feel alive, and only
  cuts off values that would mean nothing to draw.
- The magnitude limit is far beyond any layout, and it makes overflow
  impossible rather than checked for.
- The depth limit bounds the walk up the tree that a cycle check needs,
  without the display having to keep depths up to date.

### Alternatives considered

| Alternative | Why not |
|---|---|
| Rejecting easing curves that overshoot | Overshoots are wanted for bounces, and keyframes would still leave the range |
| Leaving range checks to the renderers | Each renderer would need them, and they would differ |
| Limiting the depth of the whole tree | Needs the depth of every subtree kept up to date on each move |

### Consequences

- A deep tree can still be built from the bottom up, but its walks are
  bounded, and drawing visits each layer once.
- The app framework checks the limits on values in debug builds, so an app
  finds its mistake where it makes it.

## 11. The display shows hover and pressed looks by itself

**Status:** Accepted\
**Date:** 2026-12-23

### Context

A button that darkens while pressed, or an icon that lights up while
hovered, waited a round trip for the app to answer the pointer event, so
on a slow connection a press looked unanswered. These are the simplest
case of [direct manipulation](direct-manipulation.md), and of option 2 of
open question 4: a fixed vocabulary of responses to input, sent as data.

### Decision

- A new operation, `SetLooks`, gives a layer a hover look and a pressed
  look: values of opacity, background color, text color, transform, and
  shadow, with a transition in and a transition out.
- The display tracks the pointers itself, and shows a look while its state
  holds: hover while a pointer that is not down is over the layer's
  subtree, pressed while a pointer that went down on it is down and over
  it. Pressed is applied after hover.
- A look is shown on top of the layer's values and never changes them; the
  app is not notified when one begins or ends.

### Rationale

- Principle 5: what the user must see immediately runs on the display,
  as animations do, and the network only carries what changes the app's
  state.
- Principle 6: a look is data within the same bounds as properties, and
  the display runs no app code.
- Keeping looks off the layer's own values means that the app's sets and
  animations need no special rules while a look is shown, and that a look
  fades back to whatever the layer is by then.

### Alternatives considered

| Alternative | Why not |
|---|---|
| Looks as fields of `LayerProperties` | Looks would become animatable and could nest, and setting one would be confused with setting a value |
| Telling the app when a look begins and ends | The app already gets every pointer event; a second report would only be redundant |
| Every property in a look | Text, images, gradients, and effects either cannot be interpolated or only under conditions; five properties cover presses and hovers |
| Animations started by the display on the layer's own properties | A set or an animation by the app would cancel them, and the end value would overwrite the app's |

### Consequences

- `Button` shows its pressed background through a look, and no longer
  animates it when the app receives the press.
- The display core learns about pointers, which it did not before: a display
  must report each pointer event to its scene, as well as to the app.

## 12. Gesture values are dragged by the display and followed by bindings

**Status:** Accepted\
**Date:** 2026-12-23

### Context

A slider's knob followed the finger only after a round trip, since the
`Slider` widget runs in the app. [Direct manipulation](direct-manipulation.md)
proposes gesture values for this and lists open points; step 2 needs the
smallest set that makes a slider work, and must leave room for snap
points, momentum, and rubber banding.

### Decision

- `SetGestureValue` puts a value from 0 to 1 on a handle layer, with an
  axis and the positions along it where the value is 0 and 1.
- A pointer that goes down on the handle drags the value: the value is the
  pointer's position along the axis, clamped to 0 to 1, until it goes up.
- Bindings make up to 16 layers show, for some of the properties a look may
  set, values interpolated between one end and the other. They replace the
  layer's own values for those properties.
- The display reports the value to the app with `GestureEvent`, when the
  gesture begins, as it changes, at most once a frame, and when it ends.
  The app can set the value, except during a gesture.

### Rationale

- Principle 5, as for looks (decision 11): the knob must follow the
  finger immediately.
- Replacing values is the simplest rule for how a bound property combines
  with the layer's own, and wrapping a layer in another gives both when
  they are needed.
- An absolute value, set by the pointer's position, lets a press on a
  track move the knob there; relative values belong with momentum, which
  scrolling needs.
- Reporting at most once a frame keeps the app informed without sending
  more than movement already does.

### Alternatives considered

| Alternative | Why not |
|---|---|
| Bindings added to the layer's own transform | Needs rules for combining every property, and for the order of transforms |
| Values in pixels instead of 0 to 1 | Every binding would need its own range; 0 to 1 keeps the handle's geometry in one place |
| Telling the app only when the gesture ends | The app could not show the value elsewhere while it changes, such as a percentage next to the slider |
| Expressions for bindings | Code on the display, which the philosophy rules out (open question 4) |

### Consequences

- `Slider` moves its knob and fill through bindings, and receives its
  value from the display rather than computing it from pointer events.
- Toggles, scroll views, and pagers will extend `SetGestureValue` with
  snap points, taps, relative values, and edges.

## 13. Toggles are relative gesture values with snap points and taps

**Status:** Accepted\
**Date:** 2026-12-24

### Context

`Toggle` flipped only when the app received the tap, a round trip later,
and its knob could not be dragged. Step 3 of
[direct manipulation](direct-manipulation.md) gives gesture values what a
toggle needs.

### Decision

- A **relative** gesture value starts where it is and moves as far as the
  pointer does, instead of jumping to the pointer.
- **Snap points**, up to 16, are values the gesture value settles on when
  released: the nearest of them.
- A **tap**, a press that goes up within 4 logical pixels of where it went
  down, can move the value to the next snap point instead, wrapping from
  the highest to the lowest.
- One **transition**, a duration and an easing, moves the value when no
  pointer drags it: to a snap point after a release, and to a value the
  app sets.
- The `GestureEvent` that ends a gesture carries the snap point, so the
  app knows the outcome immediately, while the value is still moving
  there.

### Rationale

- A toggle is a value from 0 to 1, snapping to either end, that a tap
  flips and a drag can move; with these three additions, it needs nothing
  of its own on the display.
- Relative values are what scrolling will need too.
- A duration and an easing are how every other transition in the
  protocol is described. Springs can come later with momentum, which
  needs them.

### Alternatives considered

| Alternative | Why not |
|---|---|
| A toggle operation on the display | Each kind of control would need its own operation |
| Springs for settling now | A second way to describe motion, before anything needs it |
| Reporting the end only when the value arrives | The app would learn the outcome a transition later |
| Taps that toggle between two values only | Next snap point covers a toggle and also, for example, a three-way switch |

### Consequences

- `Toggle` flips on the display when tapped, and its knob follows a drag.
- The app can still turn a toggle on or off; the knob slides there with
  the transition.

## 14. Clipping flattens the descendants and clips them in the shader

**Status:** Accepted\
**Date:** 2026-12-24

### Context

A scroll view must hide what is scrolled out of it, and an app that grows
out of a rounded icon must be clipped to the icon's corners. Layers are
drawn in tree order, one quad at a time, and until now only a subtree
effect clipped, by drawing into an offscreen image.

### Decision

- `clips_children` on a layer clips its descendants to its frame and its
  rounded corners. Its own content and shadow are not clipped.
- A clipping layer flattens its descendants into its plane, as a subtree
  effect does, but without an image.
- Each quad carries its clips: for each, a matrix from the quad's
  coordinates to the clipping layer's, and the clip's size and corner
  radius. The vertices carry their position in each clip, and the fragment
  shader multiplies the coverage by how much of the pixel is inside each
  clip, antialiased like rounded corners.
- A quad carries at most two clips, the innermost. A clip that contains a
  whole inner clip is dropped, since it clips nothing more, so only clips
  that cross, nested more than two deep, lose an outer one.
- Hit testing applies the same clips.

### Rationale

- Flattening makes clipping well defined: a descendant lifted toward the
  eye would otherwise be seen beside its clip rather than inside it. CSS
  flattens under `overflow: hidden` for the same reason.
- Clipping in the shader keeps drawing in one pass, in tree order, with
  exact rounded corners, under any transform and perspective, and costs
  nothing where nothing clips. An offscreen image per clip would cost
  memory and a pass for every scroll view.
- Two clips cover a scroll view inside a clipped window, and the common
  deeper nesting, a scroll view inside a scroll view inside a window,
  usually has inner clips inside outer ones.

### Alternatives considered

| Alternative | Why not |
|---|---|
| A stencil buffer | Needs a stencil attachment on every pass and a draw per clip; antialiased rounded corners are hard |
| Scissor rectangles | Only axis-aligned rectangles on screen: no rounded corners, rotation, or perspective |
| An offscreen image per clip | A pass and memory per clip, and a blurrier image under some transforms |
| Clipping in 3D without flattening | A descendant out of the plane has no single place inside the clip |

### Consequences

- Each vertex grows by 12 floats.
- Descendants of a clipping layer lose their own depth; an app that wants
  3D inside a clip puts a layer with `child_perspective` inside it.
- Layers entirely outside their clips are still drawn, invisibly, until
  the draw walk skips them.

## 15. Momentum is an exponential decay known at release, and wheels drag

**Status:** Accepted\
**Date:** 2026-12-24

### Context

A scroll view must keep moving after a fling, on the display, and a mouse
or trackpad user scrolls with the wheel rather than by dragging. Step 4 of
[direct manipulation](direct-manipulation.md) adds both to gesture values.

### Decision

- A gesture value with a `deceleration_rate` keeps the speed it had over
  the last 100 milliseconds of a drag when released, and loses a fixed
  fraction of it each millisecond. It stops when it is slower than 0.02
  logical pixels per millisecond, or at 0 or 1.
- With snap points, momentum chooses the snap point nearest where it
  would stop, and the value moves there with the transition.
- Where it stops is computed at release, and the app receives it in the
  `GestureEvent` that ends the gesture.
- An app that sets the value it already has does not interrupt the
  motion.
- A gesture value with `wheel` moves immediately with the wheel over its
  handle, as a drag the other way would. Each move is reported as a
  gesture that begins and ends, coalesced until the app receives them.

### Rationale

- The exponential decay is what native toolkits use; its rate per
  millisecond is the familiar parameter (0.998 and 0.99 on iOS), and its
  end is known in closed form, so the app learns immediately where
  content will rest, for loading what will be seen there.
- Snap points with momentum are how paging works: the fling picks the
  page.
- Not stopping on a value the app already has lets a widget send its
  state back without fighting the display.
- Moving immediately with the wheel follows trackpads exactly, which
  already send smoothed and decelerating deltas.

### Alternatives considered

| Alternative | Why not |
|---|---|
| Springs for momentum | A spring is for settling on a target, which momentum does not have |
| Reporting only when the motion ends | The app would learn where content rests only after it gets there |
| Sending wheel events to the app | A round trip per wheel turn, the problem direct manipulation solves |
| Animating each wheel notch | Smoother for wheels with notches, but trackpads, which send small deltas, would lag |

### Consequences

- `ScrollView` scrolls on the display, with a finger, a mouse, or a wheel.
- A mouse wheel that moves in notches scrolls in steps. Easing notches is
  left for later.
- Rubber banding and springs, step 5, will change what happens at 0 and
  1: momentum that reaches them will run on, slowed, and spring back.

## 16. Apps describe their widgets as views, reconciled with the widget tree

**Status:** Accepted\
**Date:** 2026-12-24

### Context

An app built its widget tree once and changed it by hand in `update`.
Building was verbose, and a change of state that `update` forgot to show
left the UI stale ([Improving the widgets](widget-roadmap.md)). The
question was what apps should write instead, given that a server runs
many sessions and pays for each one's memory and CPU.

### Decision

- An app may implement `ViewApp` (now `App`, after design decision 17):
  `update` changes its state, and `view`
  returns a description of its widgets for that state, a **view**.
- After every message, the new view is **reconciled** with the last: they
  are diffed, and only what differs changes in the retained widget tree,
  and so in the scene graph.
- A view is a short-lived value. The widgets it describes stay, with
  their layers, their state, and what the display does with them by
  itself, such as looks and gesture values.
- The widgets are their own descriptions: `Label::new("Hi")` is a view of
  a label. A view of one widget can be given children, a sizing, and a
  style. Tuples, `Vec`, and `Option` are views of several widgets, and
  `AnyView` holds views of different types.
- Events stay messages, which are plain values.
- Changing widgets by hand, with `WidgetApp` (now `ImperativeApp`), stays,
  as the layer beneath
  and the escape hatch.
- This is ViewWire's own code. It uses no code of the projects it learns
  from.

### Rationale

- A UI computed from the state cannot miss a change.
- Describing a subtree in one expression removes most of the code that
  built it, so separate builders are not needed.
- Reconciling against the retained tree keeps what ViewWire depends on:
  each change is the few operations it needs, and a widget keeps its
  layers, so the display's own response to input is not disturbed.
- A view costs memory only while it is diffed; what a session keeps is
  one view and the widget tree. The CPU time to build and diff a view
  per message is the price. Views of unchanged state can later be
  skipped.
- Messages as plain values need no shared ownership, and can be recorded
  and replayed.

### Credits

The architecture, a tree of views reconciled with a retained tree of
widgets, with sequences of views as children, follows
[Xilem](https://github.com/linebender/xilem) and its
[design](https://raphlinus.github.io/rust/gui/2022/05/07/ui-architecture.html).
An app as `update` and `view`, with messages as plain values, follows
[iced](https://github.com/iced-rs/iced) and
[Elm](https://guide.elm-lang.org/architecture/). The word "reconcile" is
[React](https://react.dev/learn/preserving-and-resetting-state)'s.

### Before and after

The calculator shows the difference. In
[version 0.2.0](https://github.com/wireos-dev/viewwire/blob/v0.2.0/crates/viewwire-demo-server/src/calculator/mod.rs)
it kept a reference to every widget that could change, and updated them
by hand after each key:

```rust
pub struct Calculator {
    engine: Engine,
    readout: Option<WidgetRef<Label>>,
    keys: Vec<(Key, WidgetRef<Button<Key>>)>,
}

fn refresh(&mut self, cx: &mut Cx<'_, Key>) {
    let text = self.engine.readout().to_owned();
    let mut readout = cx.get(self.readout.expect("started"));
    readout.set_text(&text);
    readout.set_font(readout_font(&text));

    let selected = self.engine.selected_operator();
    for &(key, button) in &self.keys {
        if let Key::Operator(operator) = key {
            let style = if selected == Some(operator) {
                SELECTED_OPERATOR_STYLE
            } else {
                OPERATOR_STYLE
            };
            cx.get(button).set_style(style);
        }
    }
}

fn update(&mut self, cx: &mut Cx<'_, Key>, key: Key) {
    self.engine.press(key);
    self.refresh(cx);
}
```

As a view, its state is the engine alone, `update` only changes it, and
what `refresh` did is part of describing the readout and each key:

```rust
pub struct Calculator {
    engine: Engine,
}

fn update(&mut self, key: Key, _: &mut Commands<Key>) {
    self.engine.press(key);
}

fn view(&self) -> impl View<Key> + use<> {
    let text = self.engine.readout();
    let readout = Label::new(text).font(readout_font(text));
    let selected = self.engine.selected_operator();
    let keys = KEYS.map(|(key, text, cell)| {
        cell.with(Button::new(text, style_for(key, selected)).on_tap(key))
    });
    // ...the screen, the grid, and the body that hold them.
}
```

The code of the app itself, without its constants and tests, went from
80 lines to 56, and that of the Controls app from 92 to 73. Either way,
a key or a move of a slider sends the display the same few operations.

### Compared with Elm

What an app author writes is close to the Elm architecture, which reached
ViewWire through iced; what happens beneath is not.

| | Elm | Here |
|---|---|---|
| Messages | Plain values | The same; widgets already sent messages before this decision |
| `update` | A pure function from a message and the model to a new model | Mutates the app in place (`&mut self`), as iced does |
| `view` | A pure function from the model to a description | The same: it only reads the app |
| Data flow | One way: state, view, message, state | The same |
| How the screen follows | A virtual DOM is built whole and diffed by a general algorithm | Typed views, each diffed against the view at its position, update a retained widget tree, as in Xilem |
| State of a component | None: everything is in the model | Widgets keep state, such as a press, a scroll offset, or a gesture value, and the display moves some of it before the app is notified. This is the opposite of Elm, and what a remote display needs |
| Effects and subscriptions | `Cmd` and `Sub` | Not designed at the time, when an app had only `tick`; [design decision 18](#18-an-update-asks-for-commands-and-effects-are-state-where-they-can-be) later added commands |

### Alternatives considered

| Alternative | Why not |
|---|---|
| Keeping only the retained tree, with builders | Less code to build a screen, but keeping it in sync stays manual |
| Fine-grained signals, as in Leptos and Slint | The least CPU per message, but a reactive graph in every session, and ownership that is harder in Rust |
| Using iced or Masonry as the widgets | Their widgets decide how they look under the pointer in the app and draw every frame, which would put a round trip in every hover, press, drag, and animation |
| Depending on `xilem_core` for the views | It fits, but its generality costs heavy generic types; a version for one widget tree is small |
| Handlers as closures over the app's state | Messages already work, and stay values |

## 17. App, ImperativeApp, and SceneGraphApp name how an app is written

**Status:** Accepted\
**Date:** 2026-12-24

### Context

After design decision 16, an app could be written at three levels: with
views, by changing widgets itself, or with layers. Their traits were
`ViewApp`, `WidgetApp`, and `App`. Those names said what an app was made
of, but an app of views is made of widgets too, so `ViewApp` and
`WidgetApp` did not say how they differ. The shortest name, `App`, went
to the lowest level, which few apps should use. Starting an app of views
took two adapters and a box.

### Decision

| Trait | Was | The app writes |
|---|---|---|
| `App` | `ViewApp` | `update` and `view` |
| `ImperativeApp` | `WidgetApp` | `start` and `update`, changing its widgets itself |
| `SceneGraphApp` | `App` | Layers, through `SceneProxy` |

- The adapters are `ViewAdapter`, which runs an `App` as an
  `ImperativeApp`, and `ImperativeAdapter`, which runs an
  `ImperativeApp` as a `SceneGraphApp` and was `AppAdapter`.
- `Session::new`, `Embedded::start`, and `AppView::start` take anything
  that implements `IntoSceneGraphApp`: an `App`, an `ImperativeAdapter`,
  or a boxed `SceneGraphApp`.
- `App` is exported at the crate's root.

The names are the same in TypeScript, where `Session` and `serveOnStdin`
take an `App` or a `SceneGraphApp`. In Rust only `SceneGraphApp` is
left: with the widgets removed, `Session::new` and `Embedded::start`
take a boxed `SceneGraphApp`, and `IntoSceneGraphApp` and `AppView` are
gone.

### Rationale

- The way most apps should be written gets the shortest name, the one a
  newcomer finds first.
- `ImperativeApp` names the style, not a use: it is the escape hatch for
  whatever views cannot describe, not only animations, though animations
  were why the launcher used it until design decision 18.
- `SceneGraphApp` is long and plainly low level, so it is not chosen by
  accident, and it uses ViewWire's term for the tree of layers.
- Taking an `App` directly means an app author never meets the adapters.

### Alternatives considered

| Alternative | Why not |
|---|---|
| Keeping `App` for the layers, and `ImperativeApp` and `DeclarativeApp` for the others | Clear, but the way most apps should be written would have the longest name |
| A name about animation for `ImperativeApp` | Animation is only why the launcher needs it now; once views can start animations from given values, it may not |
| `Program` or `Component` | An app is ViewWire's term for the role, and a component sounds like part of an app |

## 18. An update asks for commands, and effects are state where they can be

**Status:** Accepted\
**Date:** 2026-12-24

### Context

The launcher was the last demo app that changed its widgets by hand. Its
view needed what changing state alone did not give: an app that grows
out of the icon that was tapped, so an animation that starts from a
given value; particles that burst when an app opens, an effect that
happens once; an app that starts and stops in an app view; and the
removal of a closing app once its animation is over, so the passing of
time.

### Decision

- `App::update` is given `&mut Commands<M>`. A command is work outside
  the app that ends in a message to it. The first is
  `after(delay, message)`, a timer, which the `ViewAdapter` keeps and
  checks every 10 ms; a test fires the timers immediately with
  `expire_timers`.
- What looks like a one-off command is described as state when it can
  be:
  - `Particles::scattered(bool)`: the particles burst when it becomes
    true, and gather back when it becomes false.
  - `AppView::running(start)` runs its app from when its widget is built
    until it is removed.
  - `.enter_from(style)`: a widget that is built animates from `style`
    to its own; a new key makes it appear again.
- A message for something that can be cancelled first identifies which
  one it is for, such as the launcher's `Closed(opening)`, so that a
  stale one is ignored.
- What the display moves continuously by itself, such as a scroll view's
  offset, does not become the app's state: following it would take a
  message for every frame of a scroll. The app moves it with a command
  instead: `commands.scroll_to(id, offset)`, or `glide_to` to move there
  with a transition. The command names the scroll view by a `ScrollId`,
  a value that the app creates and passes to the view, as iced's
  `scrollable::Id` does, so the app still holds no widget. An app that
  changes its widgets by hand has `WidgetMut::scroll_to`.
- `App::viewport_changed` tells the app its viewport, for what it places
  by hand, such as the icon an app grows out of.

### Rationale

- State that describes an effect is reconciled like any other: a view
  that says the same again does nothing, a test reads it from the app,
  and nothing can be fired twice or forgotten. A command is kept for
  what no state can describe, such as time passing.
- As in Elm, where `update` returns a `Cmd`, the app performs no effect
  itself: it asks, and gets the result as a message, so `update` stays
  easy to test.
- A parameter, rather than a return value, means an app that asks for
  nothing writes nothing in each branch of `update`.
- The launcher's opening and closing are still the same choreography,
  and it draws the same pixels as before.

### Alternatives considered

| Alternative | Why not |
|---|---|
| Returning commands from `update`, as Elm's `Cmd` and iced's `Task` | Every branch would have to return one, even where nothing is asked for |
| Handles to widgets in views, to call `burst` or `start` on them | Brings back the bookkeeping of changing widgets by hand that views remove |
| Removal transitions in the framework, keeping a removed widget until its animation ends | Not needed by the launcher; [design decision 20](#20-a-layout-widget-owns-its-childrens-frames-and-animates-them) later gave them to layout widgets |
| A transition per property of an element | The launcher fades its app on a stack around the app view instead, which needs nothing new |


## 19. The UI objects an app is built from are called widgets

**Status:** Accepted\
**Date:** 2026-12-24

### Context

"Widget" also names the small panels of a phone's home screen or a
desktop: iOS's WidgetKit, Android's app widgets, and the widgets of
macOS and Windows. Since a display can run on a phone, the SDK's widgets
could be taken for those. Other frameworks name their UI objects
differently, so the name was weighed against theirs.

| Framework | The short-lived description | The retained object, with state, layout, and input |
|---|---|---|
| ViewWire | View | Widget |
| Flutter | `Widget` | `Element`, with a `RenderObject` for layout |
| SwiftUI, UIKit | `View` | `UIView`, `UIControl` |
| Jetpack Compose, Android | `@Composable` functions | Layout nodes; `View` in the older Android toolkit |
| React | Element, component | DOM node |
| X11 toolkits (Xt, Athena, Motif), Tk, GTK, Qt, egui, iced, Xilem (Masonry) | | Widget |
| WPF, WinUI | | `Control`, `UIElement` |

### Decision

Keep the name: a **widget** is a UI object that an app's UI is built
from, kept in the app with its state, its layout, and its input, and
drawn with layers. A view describes widgets. A feature that shows
ViewWire on a phone's home screen, if one is ever made, takes the
platform's name, such as "home screen widget", and not this one.

### Rationale

- The meaning matches the toolkits that use the word. It spread from
  the X Toolkit Intrinsics (Xt) and MIT's Project Athena in the 1980s,
  where it stood for "window gadget", and Motif, Tk, GTK, Qt, and the
  Rust UI libraries kept it. Home screen widgets came more than twenty
  years later, and are a product feature for users, not a word for
  writing UIs.
- X11 is a remote UI as well, and its split is close to ViewWire's: the
  X display keeps the windows, which the app changes by ID over the
  network, as the display keeps the layers; and a toolkit's widgets live
  in the app and are drawn with windows, as ViewWire's widgets are drawn
  with layers. Motif's **gadgets**, widgets without a window of their
  own that draw in their parent's, are a precedent for widgets that cost
  no layer, a weakness listed in
  [improving the widgets](widget-roadmap.md).
- Every other name is taken by something nearby:

| Alternative | Why not |
|---|---|
| View | ViewWire's views are the short-lived descriptions of widgets |
| Element | Flutter's elements are retained objects like widgets, but React's are descriptions, the opposite; HTML has elements too, and `Element` is already a kind of view |
| Component | In React, a unit of the app's own, with its own state, which is closer to the parts an app may be split into |
| Control | Suggests something to interact with, which a label or a stack is not |
| Node | Would be confused with the layers of the scene graph |

- Renaming would touch the `widgets` module, `Widgets`, `WidgetId`,
  `WidgetRef`, `WidgetMut`, `WidgetView`, and most of the documents,
  for a confusion that the context of an SDK already clears up.

## 20. A layout widget owns its children's frames and animates them

**Status:** Accepted\
**Date:** 2026-12-24

### Context

Layout sets frames: after each message the app handles, one layout pass
places the widgets that changed, and each frame that moved is set
immediately. So when a row is inserted in a column, the rows below it
jump to make room, and a new row appears, and an old one is removed,
without transition. [Widgets](widgets.md#layout) planned a call,
`cx.animate_layout`, that would animate every frame of one pass, as
`UIView.animate` does around a layout change in UIKit. It is a command
given by hand, which views avoid, and it says nothing about who decides
how a widget moves.

The display's part is not in question: it plays the animations it is
given, faithfully, and decides none. The question is which part of the
app decides them, so that two parts never animate the same thing in
different ways.

### Decision

- **The layout widget that places a child owns the child's frame**, as
  [the scene graph](scene-graph.md) already assigns `frame` to layout.
  It alone decides how the frame changes: when a layout pass moves or
  resizes the child, the frame animates with the layout widget's
  transition, or changes immediately if it has none. The child has no
  say: `Style` sets no frame, as it already does not, so nothing else
  can animate one.
- In a view, `.animate(transition)` on a layout widget, such as a column, a row,
  a grid, or a stack, gives it its transition. A layout widget without one
  inherits the transition of its nearest ancestor layout widget that has one, so
  that what is inside a sliding row moves with it; the owner is still the widget
  that places the frame. `Widgets::set_layout_transition` sets it for an app
  that changes its widgets by hand. It replaces `cx.animate_layout`, which was
  never built.
- **A layout widget decides how its children enter and leave.** It puts
  each child in an **item layer** of its own, which it owns, between
  itself and the child's root layer. A child that is added enters from
  the layout widget's enter style, such as faded and shrunk, on its item
  layer; a child that is removed leaves to its exit style there, and is
  removed when the exit has played. The child's own style is untouched,
  so the child's and the container's animations never meet on one
  property.
- A child placed for the first time takes its frame immediately, so it
  enters where it belongs.
- A pass that the viewport caused moves every frame immediately, so that
  resizing a window is not followed by animations chasing it.
- To make rows slide when they are reordered, give their views keys: in
  a `Vec`, a view reuses the widget at its index, so the rows' contents
  change instead and nothing moves.

### Rationale

- One owner per property is what keeps animations from conflicting.
  The layout widget computes the frames, so it is the one that can say
  how they change; letting a child's own `.animate` decide where it
  moves, as a first draft of this decision did, would have given the
  frame two owners.
- Entering and leaving are effects of the container, so the container
  owns the layer they play on. An item layer costs one layer per child;
  the design starts simple and correct, and is optimized only if it
  proves slow.
- **When to change the scene is always the app's decision.** The app
  times what it removes so that the animations it set have played, as
  well as it can: it chose their durations, and the display starts them
  when it applies the transaction, which a later removal reaches with
  the same latency. That is best effort, not a guarantee, and it need
  not be: a layer may be removed before its animation ends, and the
  display simply draws the next frame without it. So the app needs no
  report that an animation ended, and the display needs no notion of
  one.
- The display animates frames already, and a new animation starts from
  where the old one is shown, so a list changed twice in quick
  succession moves smoothly; the app sends one operation per moved
  frame, as before, an animation instead of a set.

### Alternatives considered

| Alternative | Why not |
|---|---|
| The transition of the nearest animated view, the widget itself included | Gives a child a say over a frame its layout widget owns |
| `cx.animate_layout(transition)` for one pass, as `UIView.animate` | A command given by hand, which views avoid; and it animates every frame on the screen, not the part that changed |
| Entering and leaving on the child's own layer, with `.enter_from` | Opacity and transform belong to the child's style, so the container's effect and the child's own animations would share properties |
| Entering and leaving with only what the container owns, such as a frame growing from nothing | Saves the item layers, but cannot fade or zoom; an optimization to consider if item layers prove costly |
| A command that animates everything one `update` changes, as SwiftUI's `withAnimation` | Would compete with each layout widget's own transition |
| Animating layout with transforms instead of frames, as the web's FLIP technique does | The style owns the transform, and an app animates it, as the cards do |
| Animating viewport changes too | A window being resized would be followed by animations that lag behind it |
| Letting the display lay out and animate widgets | See [design decision 21](#21-the-app-lays-out-widgets) |

## 21. The app lays out widgets

**Status:** Accepted\
**Date:** 2026-12-24

### Context

The app lays out widgets and sends frames. It cannot measure text
exactly, since the fonts are on the display, and a resize or a rotation
waits a round trip before the layout follows. Open question 9 asked
whether the display should run layout instead, for some subtrees or for
all, given styles such as flexbox and grid, as React Native's new
architecture runs layout next to the platform.

### Decision

- **The app lays out every widget**, and the display draws the frames it
  is given. No subtree is laid out by the display, and the two are not
  mixed: a frame has one owner, the layout widget that places it
  ([design decision 20](#20-a-layout-widget-owns-its-childrens-frames-and-animates-them)).
- **Text is measured with the display's help.** The app asks the display
  for the sizes of the text it lays out, a whole batch in one message,
  such as every label of a screen, rather than one query per round trip;
  how the protocol asks is
  [open question 5](open-questions.md#5-how-does-the-app-ask-the-display-what-it-has).
  Until then, text sizes are estimated, as now.
- A resize waits a round trip for the new layout, as now.

### Rationale

- That the display plays what it is told does not settle this by itself:
  the display already carries out rules the app declares, such as gesture
  values with snap points and momentum, and could lay out by declared
  rules too. What settles it is that the app needs frames: to hit-test
  in its widgets, to know which rows of a long list are in view, and to
  move a widget from one place to another. With layout on the display, it
  would have to wait for the display to report them.
- One layout engine, in the SDK, lays out the same way for every display.
  Layout on the display would need an identical engine in each, on every
  platform, or the same app would be laid out differently.
- Mixing layout on both sides would give frames two owners, the
  conflict that design decision 20 removes.
- Flutter lays out entirely on its own side, and measures text exactly
  because it knows the fonts; with sizes from the display, ViewWire's
  app can do the same.
- The round trip for text is paid once per batch, and a resize is rare
  next to the messages an app handles; both can be revisited if they
  prove slow, for example with a display that stretches the old layout
  until the new one arrives.

### Alternatives considered

| Alternative | Why not |
|---|---|
| The display lays out subtrees the app sends as styles, with an engine such as Taffy | The app would not know frames when it needs them, and every display would need the same engine |
| The app lays out, but some flexbox rules run on the display | Two owners for frames; kept out to keep the design simple |
| The display stretches or lays out a provisional frame on resize until the app answers | Not needed yet; may come if resizing proves slow |

## 22. The program on the user's device is called the display

**Status:** Accepted\
**Date:** 2026-12-24

### Context

The program that draws the scene graph on the user's device was called
the viewer. The name had three problems:

- It shares its root with **view**, which means something else on the
  app's side: `View`, `App::view`, `ViewAdapter`, `AppView`, and
  `ScrollView`. Two unrelated things were one letter apart.
- It is VNC's word, as in VNC Viewer, for a program that shows a remote
  framebuffer, which is what ViewWire is not (principle 3).
- It says the program only looks. It also reports input, shows pressed
  looks, follows drags, and scrolls, all by itself.

### Decision

- The program is the **display**: the web display, a native display.
  The crate with its core is `viewwire-display`, and the protocol's
  envelopes are `AppToDisplay` and `DisplayToApp`.
- The hardware is a **screen**, never a display: an HDR screen, the
  screen's refresh rate. Display P3 keeps its name, being a color
  space's.
- As a verb, prefer **show** and **draw** where the display is the
  subject: the display shows a value, not "the display displays".
- Released entries of the changelog keep the old name, since they
  record what those versions called it.

### Rationale

- It is the X Window System's word for the same role: the end at the
  user's desk that draws for programs running elsewhere, named by
  `DISPLAY` and opened with `XOpenDisplay`; Wayland's central object is
  `wl_display` too. ViewWire already keeps "widget" from that lineage
  ([design decision 19](#19-the-ui-objects-an-app-is-built-from-are-called-widgets)).
- It has no root in common with view, so `View` and `ScrollView` can
  keep the names every UI framework uses.
- A display is expected to respond to input in front of it, as a touch
  screen does, where a viewer is not.
- The cost is that the word also meant the hardware and the verb. Both
  have plain replacements, screen and show, and the rule above keeps
  them apart.

### Alternatives considered

| Alternative | Why not |
|---|---|
| Keep **viewer** | The three problems above |
| Rename `View` instead | View is the word of Elm, SwiftUI, iced, and Xilem for a description of UI; changing it would cost more and explain less |
| **Terminal**, as an X terminal | Accurate in history, but now means a command line; a "web terminal" suggests a shell in the browser |
| **Player**, as Flash Player | Suggests video, which ViewWire does not send |
| **Compositor**, as in Wayland | Accurate for drawing, but too technical for app authors, and a browser has a compositor of its own |
| **Receiver**, as in Google Cast | Suggests it only receives; it also reports input |
| **Client** | Says who connects, not what the end does; and in X11 the client was the app |


## 23. A rubber band is one length, with a fixed coefficient and spring

**Status:** Accepted\
**Date:** 2026-12-24

### Context

A scroll view stopped dead at its ends, which reads as an unresponsive
display. Step 5 of [direct manipulation](direct-manipulation.md) lets a
gesture value go beyond its ends and come back, on the display. The
proposal listed three sets of parameters for an edge: the rubber band's
coefficient, the spring's stiffness and damping, and the deceleration
rate.

### Decision

- `SetGestureValue` gets one field, `rubber_band`: how far beyond 0 and
  1 a pointer can pull the value at most, in logical pixels. 0 clamps,
  as before. A scroll view sends its own length along its axis.
- The display follows the pointer beyond an end by
  `(1 - 1 / (0.55 * x / d + 1)) * d`. The coefficient, 0.55, is fixed.
- A value released beyond an end returns as a critically damped spring
  with an angular frequency of 0.015 per millisecond, also fixed. It
  starts with the speed of the release.
- Momentum that reaches an end continues as the same spring, from the
  end, with the speed it arrived with, limited so that it goes no
  further than the band's length.
- Bindings extend linearly beyond 0 and 1.
- The app receives values clamped to 0 to 1. A scroll view's offset
  stays within its range, and the app needs no change.
- A wheel still stops at the ends.

### Rationale

- One length is all a scroll view has to say, and the display cannot
  infer it: the handle of another widget need not be as long as what it
  scrolls.
- The coefficient and the spring are what makes every scroll view on a
  device feel the same. Fixing them in the display keeps apps from
  drifting apart, and a native display can later use its platform's own
  values without a protocol change.
- A critically damped spring returns fastest without passing the end
  again, has a closed form, and takes an initial speed, so a fling that
  hits the end keeps its speed instead of stopping and starting.
- Clamping what the app receives keeps the rule that the app learns
  where the value will rest (design decision 15), and no widget has to
  know about values outside its range.
- Trackpads and wheels already send smoothed deltas, and those of
  browsers stop at the ends of what they scroll; pulling beyond with
  them would need the end of the wheel gesture, which the web does not
  report.

### Alternatives considered

| Alternative | Why not |
|---|---|
| A boolean, with the handle's length as the band's | Ties the band to the handle's frame, which is not always the scrolled length |
| Coefficient, stiffness, and damping in the message | No widget needs them yet, and each app choosing its own feel is what a platform avoids; they can be added as optional fields |
| A spring as a general transition | Wider than this step: every animation would take it. It can follow, with the same model |
| Reporting values beyond 0 and 1 to the app | Pull-to-refresh will need how far the content is pulled, but as its own event; widgets today would each have to clamp |


## 24. An app in another process is shown by an app that stands in for it

**Decided:** 2026-12-25

### Context

Apps embedded in a host ran in the host's process
([design decision 2](#2-apps-run-inside-other-apps-on-the-app-side)), so a
crash in one took all of them down, and all had to be written in Rust and
built together. The apps of the demo are to run as processes of their own,
started by the launcher
([WireOS: processes and sandboxes](https://github.com/wireos-dev/wireos/blob/main/docs/multiprocess-sandbox.md)).

### Decision

- An app in another process is an ordinary app: it runs in a `Session` and
  speaks the protocol, over a byte stream with length-prefixed messages
  (`viewwire_sdk::stream`). It does not know it is embedded.
  `viewwire_sdk::serve` runs it on a Unix domain socket that the host
  passed as its standard input.
- In the host, `RemoteApp` is its proxy: a `SceneGraphApp` that forwards
  the events it is given to the remote app, and applies the transactions
  that come back to the host's `SceneProxy`. It is embedded like any other
  app, with `Embedded` or `AppView`, which give it its slot, its viewport,
  and its cleanup. (`AppView`, a widget, was removed with the Rust
  widgets; `Embedded` is what hosts use.)
- The remote app assigns its own layer IDs. `RemoteApp` creates a layer of
  the host's for each and rewrites every ID in every operation, so a
  remote app can only name layers it created. An operation that names
  another layer, or children the display would reject, terminates the app:
  its later messages are ignored.
- `RemoteApp` does no I/O. The host gives it a `Link`, which sends and
  receives whole messages without blocking. Processes and sockets are the
  host's responsibility.
- `RemoteApp` does not validate the values in an operation. A host that
  does not trust the remote app validates its messages in its `Link`,
  with the display's own `Scene`.
- `RemoteApp` polls for messages on its tick, every 8 ms. A way to wake
  an app when a message arrives is to replace this.

### Rationale

- A proxy app reuses everything embedding already does, and needs no
  second kind of `AppView`.
- Rewriting IDs is needed anyway, since two apps both number their layers
  from 1, and it is also what keeps a remote app out of its host's layers.
- Keeping I/O out matches `Session`, and lets a host use threads, an
  event loop, or a test's queue.
- Validating values needs the display's code, which the SDK does not
  depend on, and only a host that runs untrusted apps needs it.

### Alternatives considered

| Alternative | Why not |
|---|---|
| The display connects to each app and composites them | Application logic on the device, and the host can no longer see or check what its apps draw |
| Forwarding the remote app's transactions unchanged, in a reserved range of IDs | The remote app would have to know its range, so it could not be an ordinary app, and a wrong ID would reach the host's layers |
| Validation inside `RemoteApp` | Makes every app depend on the display's core |
