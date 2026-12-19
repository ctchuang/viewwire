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
   tag plus the value, and numeric arrays such as transform matrices are
   packed.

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
  binary message, and is referenced by ID.
- **The build must not depend on a system-installed `protoc`.** Use a
  pure-Rust compiler such as `protox`, or check in the generated code.

### Consequences

- `prost` allocates while decoding; it is not zero-copy.
- proto3 scalar fields do not distinguish "unset" from "set to the default
  value" unless declared `optional`. Property updates that send only what
  changed must use `optional` fields, which is a natural fit for that design.
- Generated code adds to the size of the WebAssembly viewer. The increase is
  expected to be modest.
