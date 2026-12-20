# ViewWire Open Questions

This document lists design questions that have been raised but not decided.
When a question is settled, record the outcome in
[design-decisions.md](design-decisions.md) and remove the question from this
file.

Each question is numbered and dated with the day it was raised.

## 1. How does an app describe custom drawing inside a layer?

**Raised:** 2026-12-20

### Question

The protocol can fill a layer with a solid color or a gradient
([design decision 3](design-decisions.md#3-gradients-and-additive-blending-are-layer-properties))
and draw a line of text in it. Real UIs need arbitrary vector content:
paths, strokes, icons, and gradients along them. How should an app describe
what is drawn inside a layer?

One idea is a small functional drawing language in the spirit of PostScript,
sent to the viewer and evaluated there. It must be much less powerful than
JavaScript, so that it cannot become a security problem.

### Why this is hard

The philosophy states that the viewer treats the layer stream as data to
draw, never as code to execute (principle 6), and lists executing
app-supplied code on the device as a non-goal. A drawing language sits
exactly on that line. The question is how much expressiveness can be added
before "data" becomes "code".

Properties any answer needs:

- **Bounded cost.** The viewer must be able to bound the time and memory a
  piece of content can consume before or while evaluating it. A hostile or
  buggy app must not be able to hang or exhaust the viewer.
- **No ambient capability.** Content can produce drawing output and nothing
  else: no network, no storage, no access to other layers, no clock.
- **Small and auditable.** The evaluator is part of the viewer's trusted
  code, so it must stay small (principle 6).
- **Portable.** It must be practical to implement in each viewer, including a
  future Rattle implementation (principle 8).
- **Resolution independent.** Output must stay sharp at any pixel density
  (principle 3).

### Options

1. **Display list.** A flat sequence of drawing commands from a fixed
   vocabulary (move, line, curve, fill, stroke, set color, draw text). No
   variables, no control flow. Cost is proportional to message size. PDF
   content streams take this approach: they keep PostScript's imaging model
   and drop its programming language.
2. **Restricted language.** A display list plus limited abstraction, such as
   named reusable procedures and parameters, with no loops and no recursion,
   so that evaluation always terminates and its cost can be computed in
   advance.
3. **General-purpose language.** A full PostScript-like language with loops
   and recursion. Most expressive and most compact, but termination cannot be
   guaranteed, so it needs step and memory limits enforced at run time, and
   it is the largest attack surface.
4. **Rasterize in the app.** The app renders content to bitmaps and sends
   them as images. Simple for the viewer, but it requires a rasterizer on the
   app side, loses resolution independence, and moves back toward sending
   pixels.

### Related questions

- Should parameters of the drawing content be animatable by the viewer (for
  example a path that morphs), or is content static between transactions?
- Can content be defined once and shared by many layers, to keep the cost of
  a large number of layers low?
- Plain text is sent as strings and shaped by the viewer, using its own
  fonts (see [protocol.md](protocol.md)). Should drawing content be able to
  include text too, and should apps ever be able to supply fonts?

## 2. How does the viewer download large content over HTTP?

**Raised:** 2026-12-20

### Question

Images, video, and other large content (blobs) should not travel in the
session. The intended direction is for the viewer to download them over
HTTP, while the session carries only references to them. Sending them as
binary data in the session is acceptable for prototyping only. How should
a layer refer to such content, and what may a viewer download?

### Why HTTP

- **Caching.** Browsers and proxies cache HTTP responses, and a CDN can
  serve them close to the user. Content shared by many sessions is
  downloaded once.
- **The session stays light.** A large download would delay the
  transactions queued behind it on the same connection, and with them the
  UI's responsiveness.
- **Streaming.** Range requests and adaptive streaming formats exist for
  HTTP, which video needs.
- **Platform decoders.** A browser decodes images and video from HTTP
  responses with its own, hardened decoders.

### Why this is hard

- **Trust (principle 6).** If an app can make the viewer fetch any URL, it
  can make the user's device contact third parties, which exposes the
  user's address and allows tracking, and it can probe the user's local
  network. The viewer needs a rule for which origins it may fetch from,
  for example only the origin the session came from.
- **Authentication.** Content may be private to the user. The viewer must
  prove that it may fetch it, for example with short-lived URLs signed by
  the app, without the app's credentials reaching the device.
- **Bounded cost.** A viewer must limit how much it downloads, decodes,
  and keeps in memory, and should accept only formats it can decode
  safely.
- **Transport independence (principle 7).** HTTP becomes a second channel
  beside the session transport. It must stay replaceable, and a viewer
  should know what to do when content cannot be downloaded.
- **Video.** Playback adds state that the layer model does not have yet:
  playing, paused, position, looping, audio, and how playback relates to
  the viewer's animation clock.

### Options

1. **URLs in the protocol.** A layer names its content by URL, and the
   viewer fetches only from allowed origins.
2. **Content IDs resolved by the viewer.** A layer names content by an ID,
   for example a hash of its bytes, and the viewer turns it into a URL on a
   base the session gives it. Hashes make caching and deduplication exact,
   and the viewer can check what it received.
3. **Binary data in the session.** Simplest, needs no second channel, and
   works on any transport. For prototyping only.

### Related questions

- Should font files come the same way? The protocol currently does not let
  apps send fonts (see [protocol.md](protocol.md)), so that untrusted font
  data never reaches the viewer's text engine.
- Should drawing content (open question 1) be downloadable and shared by
  many layers the same way?
- Should the viewer tell the app when content has loaded or failed to load?

## 3. How does the protocol express HDR and wide-gamut color?

**Raised:** 2026-12-20

### Question

Colors in the protocol are sRGB with components from 0 to 1, so nothing can
be brighter than the display's standard (SDR) white, and nothing more
saturated than sRGB. Many displays can show more: high dynamic range (HDR)
for highlights brighter than white, and wide gamuts such as Display P3 for
more saturated colors. How should colors carry that, and what should a
viewer on a standard display do with it?

### Why now

Values outside 0 to 1 are invalid today. Once the protocol is public,
allowing them, or adding a color space, must stay backward compatible, and
an older viewer must still show something reasonable.

### Considerations

- **Two separate things.** HDR is about brightness above SDR white; wide
  gamut is about saturation. A viewer may support one and not the other.
- **Extended range.** One option lets components exceed 1, meaning brighter
  than SDR white (extended-range sRGB, as macOS and the web's extended tone
  mapping use). Additive glows and specular highlights then add up past
  white naturally.
- **SDR displays.** A viewer that cannot show HDR must map such colors down,
  by clipping or by tone mapping. The protocol should say which, or leave
  it to the viewer.
- **Interpolation and blending.** Animations and gradients interpolate
  color components, and additive blending adds them, so the color space
  they work in affects how everything looks, not only the extreme values.
- **Viewer support is uneven.** On the web, HDR output currently needs
  WebGPU and works in Chromium-based browsers; WebGL can use Display P3 but
  not HDR output. Native viewers, such as a Mac viewer with Metal, support
  both well.

### Options

1. **Extended-range sRGB.** Keep sRGB primaries and allow components above
   1 (and perhaps below 0 for colors outside the sRGB gamut). One color
   type, no color space field.
2. **A color space per color.** Each color names its space (sRGB, Display
   P3, and so on), with an optional brightness above SDR white.
3. **A color space per session.** The app declares once which space all its
   colors use, and the viewer converts.
