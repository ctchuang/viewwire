# ViewWire

ViewWire is a remote UI framework: a headless app in the cloud sends a tree of
layers to a viewer on the user's device, which renders it locally. See
[docs/philosophy.md](docs/philosophy.md) for the design principles; read it
before making design decisions. Decisions already made, with their rationale,
are recorded in [docs/design-decisions.md](docs/design-decisions.md); add new
ones there. Questions that are raised but not yet decided go in
[docs/open-questions.md](docs/open-questions.md).

## Language

All documentation and all code comments must be written in English. This
applies regardless of the language used in the conversation. It also covers
commit messages, identifiers, and log and error messages.

## Implementation

- Rust, with WebAssembly as a target for the web viewer.
- The web viewer (WebGL) is the first client to implement.
- WebSocket is the first transport. Keep the protocol transport-agnostic.
- The protocol is defined in proto3 and encoded as Protocol Buffers (`prost`).
  The schema is in `proto/viewwire/v1/viewwire.proto` and its design is
  described in [docs/protocol.md](docs/protocol.md). Keep the two in sync.
