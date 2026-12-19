# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/). Before
1.0, a minor version may contain breaking changes.

## [Unreleased]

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
- `Transform` and the new properties in `viewwire-app`.
- Cards example app at `/?app=cards`: a cover flow of cards that flip over.
- README with the design in brief and an architecture diagram.

## [0.1.1] - 2026-12-20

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
- `viewwire-app` crate, the app-side framework: `Ui` for building and
  changing the layer tree, a transport-independent `Session` that validates
  input from the viewer, an `App` trait, `Text` and `Font`, and widgets:
  `Button` and `GridLayout`.
- Calculator example app, served at `/` by default.
- `scripts/check.sh`, which runs rustfmt, clippy for the native and
  WebAssembly targets, and all tests; a GitHub Actions workflow that runs it;
  and workspace lint settings.
- This changelog.

### Changed

- The demo server runs apps through `viewwire-app` sessions and selects the
  app with the `app` query parameter. The animation demo moved to
  `/?app=demo`.

## [0.1.0] - 2026-12-20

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

[Unreleased]: https://github.com/ctchuang/viewwire/compare/v0.1.1...HEAD
[0.1.1]: https://github.com/ctchuang/viewwire/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/ctchuang/viewwire/releases/tag/v0.1.0
