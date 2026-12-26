# ViewWire

ViewWire is a remote UI framework: a headless app in the cloud sends a tree of
layers to a display on the user's device, which renders it locally. See
[docs/philosophy.md](docs/philosophy.md) for the design principles; read it
before making design decisions. Decisions already made, with their rationale,
are recorded in [docs/design-decisions.md](docs/design-decisions.md); add new
ones there. Questions that are raised but not yet decided go in
[docs/open-questions.md](docs/open-questions.md). List every document in
[docs/overview.md](docs/overview.md), as a main document or a special
topic. Planned work is tracked in [TODO.md](TODO.md), by section, each item
marked `[ ]` or `[x]` and ending with its priority, `(P1)`, `(P2)`, or
`(P3)`.

## Language

All documentation and all code comments must be written in English. This
applies regardless of the language used in the conversation. It also covers
commit messages, identifiers, and log and error messages.

The one exception is the README's translations, in
`docs/translations/zh-TW` (Traditional Chinese, Taiwan) and
`docs/translations/zh-CN` (Simplified Chinese, mainland China). The
English `README.md` is the source of truth: carry a change to it to both
translations in the same commit or the next.

Write in the vocabulary engineers already use. Where a standard term
exists, use it, and not a paraphrase in everyday words: "verified boot",
"read-only rootfs", "reboot", "IPC", "authentication", "upgrade",
"rebase", "end-of-life", not "verifies what it boots", "runs again
after a restart", "messages between processes", "logins", "moves
forward", "is no longer made". A paraphrase makes the reader translate
it back into the term, and reads as written by a machine. Everyday words
are for what has no term.

Use the terms defined in [docs/philosophy.md](docs/philosophy.md#terms):
**app** and **display** for the two roles, **server** only for a machine or a
program that runs apps. Do not call the display a viewer or a client, or the app a
backend. The hardware is a **screen**, never a display. To refer to the tree of layers, usually say **scene graph**.

## Implementation

- Rust, with WebAssembly as a target for the web display.
- The web display is the first display to implement. It renders with WebGPU
  and falls back to WebGL 2; the two renderers use ports of the same shader
  and must draw the same pixels. web-sys exposes WebGPU only with
  `--cfg=web_sys_unstable_apis`, which `.cargo/config.toml` sets.
- WebSocket is the first transport. Keep the protocol transport-agnostic.
- The protocol is defined in proto3 and encoded as Protocol Buffers (`prost`).
  The schema is in `proto/viewwire/v1/viewwire.proto` and its design is
  described in [docs/protocol.md](docs/protocol.md). Keep the two in sync.
- ViewWire has not been released publicly yet, so breaking backward
  compatibility of the protocol (renumbering or reusing field numbers,
  changing field types or meanings) is still acceptable. Once it is public,
  it is not: changes must then be backward compatible.

## Layout

| Path | Contents |
|---|---|
| `crates/viewwire-protocol` | Rust types generated from the `.proto` file at build time (`prost` with `protox`, no system `protoc`) |
| `crates/viewwire-display` | Platform-independent display core: scene graph, transaction validation, animation; no GPU or network code |
| `crates/viewwire-web` | Web display, compiled to WebAssembly: WebGPU and WebGL 2 renderers sharing vertex building (text rasterized by a 2D canvas), background images downloaded over HTTP, WebSocket connection, pointer input, debug overlay |
| `crates/viewwire-sdk` | The layer level of the app's side, in Rust, with no widgets: `SceneProxy`, transport-independent `Session`, `SceneGraphApp` for apps written with layers, `serve` for running one on a socket, embedding apps in apps (`Embedded`), also from other processes (`RemoteApp`, over a byte stream with `stream`), text and fonts. WireOS's launcher service is written with it |
| `ts/` | The SDK, the TypeScript package `viewwire` that apps are written with: the layer level, as in `viewwire-sdk`, the widgets, a widget tree with layout and input, views, `serveOnStdin`, and `Bench` for tests (`viewwire/testing`). `ts/test/docs` holds the examples that [docs/sdk.md](docs/sdk.md), [docs/widget-reference.md](docs/widget-reference.md), and `ts/README.md` show |
| `fuzz/` | Fuzz target for the display's scene, run with `cargo +nightly fuzz`; not part of the workspace, which builds on stable |
| `web/` | `index.html`, its stylesheet, script, and icons; `web/pkg/` is generated and not committed |

## Repositories

ViewWire is one of four repositories in the `wireos-dev` organization, all
public and under the MIT license:

| Repository | Contents |
|---|---|
| `viewwire` | This one: the library. The SDK that apps are written with, in `ts/`, stays here |
| `wireos` | The server, the launcher, the documents about the whole system, and the main CI |
| `builtin-apps` | Apps that come with the system: the calculator |
| `demo-apps` | Apps that show what ViewWire can do: 3D cards, controls, list |

Documents about the library live here; documents about the launcher, the
whole system, or its environment live in `wireos` and link here for
detail. This repository's CI covers the library only.

Two decisions about the whole system shape this library, and `wireos`
holds them; link there instead of repeating them here:

- Widgets and everything above them are written in TypeScript, and
  only the protocol, the scene graph, and the display stay in Rust
  ([design decision 11](https://github.com/wireos-dev/wireos/blob/main/docs/design-decisions.md#11-widgets-and-everything-above-them-are-written-in-typescript)).
- Every app is started in a sandbox
  ([security](https://github.com/wireos-dev/wireos/blob/main/docs/security.md)).

## Build and run

Requires the `wasm32-unknown-unknown` target and a `wasm-bindgen` CLI whose
version exactly matches the `wasm-bindgen` crate in
`crates/viewwire-web/Cargo.toml`
(`cargo install --locked wasm-bindgen-cli --version <version>`).

```sh
cargo test --workspace                 # native tests
./scripts/build-web.sh                 # builds web/pkg
```

This repository is the library only. What runs it is in other
repositories of the `wireos-dev` organization: the server and the launcher
in [wireos](https://github.com/wireos-dev/wireos), and the apps in `builtin-apps` and `demo-apps`. The place
to work on this repository is the checkout that `wireos` keeps of it, at
`world/viewwire` there, next to the apps' checkouts in `world/apps/`:
`./scripts/make-world.sh --local` in `wireos` builds all of them as they
are, changes included, into `out/`, and `out/bin/wireos-server --web-dir
out/web` runs the result. Without `--local`, that script builds the
commits that `world.lock` in `wireos` names and refuses checkouts that
differ: after pushing a change here, run `./scripts/bump-world.sh` in
`wireos` to move the lock forward. Either way the server, the launcher,
and every app are compiled with this checkout. Inside `wireos`, Cargo's
output for this repository is in `out/target` there, not in `target/`
here. See
[Building and running WireOS](https://github.com/wireos-dev/wireos/blob/main/docs/building-and-running.md).

`wireos` builds, checks, and cleans every repository through three
scripts that each of them has: `scripts/build.sh DIR`, which here puts
the web display in `DIR/web`; `scripts/check.sh`; and `scripts/clean.sh`.
Keep their names and arguments.

This repository has no version of its own: all repositories carry the
version of the system
([WireOS's design decision 13](https://github.com/wireos-dev/wireos/blob/main/docs/design-decisions.md#13-all-repositories-carry-the-version-of-the-system)).
Never change the version or make a tag here by hand.
`scripts/release-world.sh VERSION` in `wireos` does both, in every
repository at once, by calling `scripts/set-version.sh VERSION` here. It
refuses unless [CHANGELOG.md](CHANGELOG.md) has a section for that
version already: before a release, give what is under `Unreleased` the
heading `## [VERSION] - DATE` and a one-line summary, add its link at the
end of the file, and commit that.

`./scripts/check.sh` runs rustfmt, clippy for the native and WebAssembly
targets with warnings as errors, all tests, and `cargo-deny`, which fails
on known vulnerabilities in the dependencies
(`cargo install --locked cargo-deny`). It then runs
`ts/scripts/check.sh`, the checks of the TypeScript library: the
generated protocol, formatting, lints, types, tests, and `bun audit`.
That needs Bun, at the version `tools.lock` in `wireos` names, which
WireOS's `scripts/check-world.sh` brings; outside CI, a machine without
Bun skips them, and says so. CI runs the same script. It must pass
before committing.

A block of TypeScript in [docs/sdk.md](docs/sdk.md),
[docs/widget-reference.md](docs/widget-reference.md), or `ts/README.md`
must be, to the letter, an example in `ts/test/docs`, between
`// #region name` and `// #endregion`; `ts/test/docs.test.ts` fails
otherwise. Change the example there first, then the document.

New code needs tests. Code that makes layers can be tested against a
real `viewwire_display::Scene`, which validates transactions exactly as
the display does and can hit-test presses; widgets and apps in
TypeScript are tested against the same scene, compiled to WebAssembly
(`crates/viewwire-test-scene`), with `Bench`.

`scripts/screenshots.py` in the `wireos` repository draws a few scenes of
the whole system in headless Chrome, rendering in software, with both
renderers, and checks that WebGPU and WebGL 2 draw the same pixels. Run it
there with `--local` after changing what the display draws, and keep the
screenshots of the unchanged tree to compare with (`--against`). It is
slow (minutes) and needs Playwright and Pillow (see the script).

Record notable changes under `Unreleased` in [CHANGELOG.md](CHANGELOG.md).

## Commits

Keep each commit small, self-contained, and easy to read: most should
change 100 to 300 lines, and only exceptional ones 500 to 1000. Do not
squeeze many changes into one commit; split them along sensible lines, such
as a protocol change, its display implementation, the app API, and a demo
that uses it. Each commit must build and pass `./scripts/check.sh` on its
own.
