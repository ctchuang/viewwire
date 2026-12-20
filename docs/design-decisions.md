# ViewWire Design Decisions

This document records significant design decisions, the reasoning behind
them, and the alternatives that were rejected. The principles these decisions
are judged against are in [philosophy.md](philosophy.md).

Each decision is numbered and dated with the day it was made. A decision that is later reversed is not deleted;
it is marked as superseded and linked to the decision that replaces it.

## 1. Protocol Buffers (proto3) as the IDL and wire format

**Status:** Accepted\
**Date:** 2026-12-20

### Context

The app and the viewer exchange messages that describe a layer tree, changes
to it, animations, and user input. The protocol needs a schema language (IDL)
to define those messages and an encoding to put them on the wire.

The choice is constrained by the philosophy:

- One generic viewer displays any ViewWire app, so the two ends will routinely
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
   animation types can be added without breaking older viewers.
2. **The specification is language-neutral.** The `.proto` files are the
   protocol specification, readable without reference to the Rust code.
3. **The wire format is simple enough to implement by hand.** It consists of
   varints, field tags, and four wire types. A decoder is a few hundred lines,
   which keeps a Rattle port feasible without official Rattle support.
4. **Native viewers get code generation for free.** A future Mac or mobile
   viewer written in Swift or Kotlin can use existing protobuf tooling.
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
animations run on the viewer, the message rate is low, and decoding is not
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
  for prototyping. The intended direction is for the viewer to download
  large content, such as images and video, over HTTP; how is
  [open question 2](open-questions.md#2-how-does-the-viewer-download-large-content-over-http).
- **The build must not depend on a system-installed `protoc`.** Use a
  pure-Rust compiler such as `protox`, or check in the generated code.

### Consequences

- `prost` allocates while decoding; it is not zero-copy.
- proto3 scalar fields do not distinguish "unset" from "set to the default
  value" unless declared `optional`. Property updates that send only what
  changed must use `optional` fields, which is a natural fit for that design.
- Generated code adds to the size of the WebAssembly viewer. The increase is
  expected to be modest.

## 2. Apps run inside other apps on the app side

**Status:** Accepted\
**Date:** 2026-12-20

### Context

A launcher shows a home screen and opens apps. Later it should animate
between them, for example by growing an app out of its icon, which needs the
home screen and the app on screen at the same time, in one layer tree.

### Decision

Embedding is an app-side feature of `viewwire-app`, not part of the protocol.
`Embedded` runs an app inside a layer of its host, the slot. While the
embedded app runs, its `Ui` reports the slot's size as the viewport, and its
`set_root` makes its root the slot's only child. The host decides which
events the app receives, translates pointer positions into the slot's
coordinates, and removes every layer the app created when it stops it.

### Rationale

- The viewer still sees one app and one layer tree, so the protocol needs
  no notion of apps, and transitions between apps are ordinary animations
  of the host's layers.
- Apps need no changes to be embedded: an app written for the whole viewer
  runs in a slot as it is.
- All apps share one `Ui`, so layer IDs never collide.

### Alternatives considered

| Alternative | Why not |
|---|---|
| One session per app, switched by the server | Two apps can never be on screen together, so no transition can show both |
| Apps in the protocol (a viewer-side app or scene per app) | Adds a concept to every viewer for something the app side can do alone |

### Consequences

- An embedded app shares the host's layer ID space and must trust the host,
  which runs in the same process.
- The host translates pointer positions by the slot's origin only, so a
  transition may transform the slot but must end with no transform. Presses
  during the transition reach the app at the positions it will have.
- The viewer does not report finished animations, so a host that animates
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
- Repeating on the viewer is principle 5 applied: an endless animation must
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
- A viewer needs per-pixel gradients and a second blend function, both
  cheap on a GPU.
- A scene with an animation that repeats forever never stops redrawing
  while it is shown; apps should hide what is off screen.
