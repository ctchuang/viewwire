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

**Raised:** 2026-12-20\
**Partly answered:** 2026-12-21, by
[design decision 9](design-decisions.md): background images are named by
their path on the session's origin and downloaded with HTTP GET. Private
content, content IDs, video, fonts, and reporting loads to the app are
still open.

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

## 3. How does the protocol express wide-gamut color?

**Raised:** 2026-12-20

### Question

Colors in the protocol are sRGB, so nothing can be more saturated than
sRGB, though many displays can show wider gamuts such as Display P3. How
should colors carry that, and what should a viewer on an sRGB display do
with it?

Brightness above SDR white (HDR), which this question first covered too,
is decided:
[design decision 5](design-decisions.md#5-hdr-colors-are-extended-range-srgb)
lets red, green, and blue go above 1.

### Why now

Negative components are invalid today. Once the protocol is public,
allowing them, or adding a color space, must stay backward compatible, and
an older viewer must still show something reasonable.

### Considerations

- **Extended range already exists upward.** Extended-range sRGB, which HDR
  uses, also expresses colors outside the sRGB gamut, with components below
  0. That would need no new field, but such values are hard to write by
  hand.
- **Narrow displays.** A viewer on an sRGB display must map such colors
  into its gamut: by clipping, or by a gamut mapping that keeps hue.
- **Interpolation and blending.** Animations and gradients interpolate
  color components, so the color space they work in affects how everything
  looks, not only the extreme values.
- **Viewer support.** WebGL can draw in Display P3
  (`drawingBufferColorSpace`), and WebGPU canvases can be configured for it;
  native viewers, such as a Mac viewer with Metal, support wide gamuts well.

### Options

1. **Extended-range sRGB, downward too.** Allow components below 0 for
   colors outside the sRGB gamut. One color type, no color space field.
2. **A color space per color.** Each color names its space (sRGB, Display
   P3, and so on).
3. **A color space per session.** The app declares once which space all its
   colors use, and the viewer converts.

## 4. Should the viewer respond to input without a round trip?

**Raised:** 2026-12-20

### Question

Everything the user does goes to the app, and the app's answer comes back
over the network. A hover effect that follows the pointer, such as light on
an icon's glass, therefore lags it by one round trip
([design decision 7](design-decisions.md#7-pointer-movement-is-reported-coalesced-to-one-per-frame)).
Should an app be able to tell the viewer how to respond to some input
itself, so that the response is immediate?

### Why this is hard

Principle 5 already moves animation to the viewer so that it does not
depend on the network, and immediate input response is the same argument
applied to input. But principle 6 and the non-goals say the viewer does not
execute app-supplied code. Any answer must stay on the data side of that
line, with the same properties as content in question 1: bounded cost, no
ambient capability, small and auditable, portable.

### Options

1. **Round trip only.** Apps smooth the lag by animating toward each
   position they receive. Simplest, and enough when latency is low.
2. **Declarative bindings.** An app binds an input to a property, for
   example "while the pointer is over layer A, set the center of B's
   gradient to the pointer's position in A, mapped linearly", or "while
   layer A is pressed, use these properties". A fixed vocabulary of
   bindings, like CSS `:hover` and scroll-linked animations, is data, not
   code.
3. **Restricted expressions.** Bindings whose mapping is a small expression
   language without loops, sharing its evaluator with option 2 of question
   1.
4. **General scripting on the viewer.** Most expressive, but it is
   executing app-supplied code, which the philosophy rules out.

[direct-manipulation.md](direct-manipulation.md) (2026-12-23) develops
option 2 for dragging and scrolling: gesture values, numbers on the viewer
that gestures drive, with bounds, clamping or rubber banding at the edges,
momentum, snap points, and layer properties bound to them by linear maps.
A slider's knob, a toggle, and a scroll view built on them follow the
finger without a round trip. It raises more that is hard:

- **Rubber banding and momentum** are defined by formulas and springs
  whose feel depends on several parameters together; it is not clear that
  a fixed set of parametric models covers every widget apps need.
- **Competing gestures**, such as a slider inside a scroll view, must be
  resolved on the viewer within the first few pixels of movement.
- **The app's state** must follow what the viewer did, and lazy content
  must arrive before it is scrolled into view.

### Related questions

- How does the app learn what the viewer did on its own, if it needs to?
- Would declarative press feedback (option 2) remove the round trip from
  button presses too? It does: hover and pressed looks (design decision
  11) are option 2 for presses and hovers.

## 5. How does the app ask the viewer what it has?

**Raised:** 2026-12-21

### Question

Some facts only the viewer knows: which fonts it has and how large text
set in them is, its largest texture, whether it shows HDR, what input it
has (touch, mouse, keyboard), and which protocol features it supports.
Viewers differ, a browser from a Mac viewer, and so does one viewer on
different devices. How does the app learn these facts? The intended
direction is one general mechanism: the app sends a query, and the viewer
answers it, so a new kind of fact is a new kind of query rather than a new
mechanism.

The first need is layout: widgets cannot size a label to its text without
knowing how wide the text is ([widgets.md](widgets.md#open-questions)).

### Why this is hard

- **Answers come a round trip later.** An app that lays out its first
  screen before the answers arrive either guesses and lays out again, so
  the screen changes after it is shown, or waits, so the first screen comes
  later. Facts that nearly every app needs could come unasked when the
  connection opens, as the viewport does now.
- **Answers are untrusted input (principle 6).** The app must check and
  bound every answer. A viewer that lies can spoil only its own display.
- **Privacy.** A list of installed fonts helps identify a device, which is
  why browsers limit font enumeration. Asking whether the viewer has a
  given font reveals less than asking for all of them, and the viewer may
  decline to answer.
- **What to ask for text.** The viewer can measure whole strings, which is
  exact, including kerning and complex scripts, but needs a round trip for
  each new string; or it can send a font's metrics, such as the advance of
  each character, once, so the app measures any string itself, exactly for
  simple scripts and approximately otherwise.
- **Bounded cost.** A query must not make the viewer do unbounded work, so
  each kind has limits, such as the number of strings measured at once
  (design decision 10).
- **Version negotiation** (TODO) is the same exchange: the viewer's
  features are answers sent when the connection opens.

### Options

1. **A handshake only.** The viewer sends a fixed set of facts once, when
   the connection opens.
2. **Queries.** The app sends a query with an ID and one of a fixed list of
   kinds, and the viewer answers with the same ID.
3. **Both.** The viewer sends the facts every app needs when the
   connection opens, and the app queries for the rest, such as fonts and
   text sizes.

### Related questions

- Should the viewer tell the app when a fact changes, such as when the
  window moves to a display without HDR?
- Should the app be able to send fonts after all (open question 2), so
  that a font it needs is one the viewer has?

## 6. How does the viewer show editable text?

**Raised:** 2026-12-22

### Question

Text fields and editors need what the viewer's renderers cannot draw:
input method composition, spell checking, selection, copy and paste,
context menus, and accessibility. The platform has controls that do all
this, such as a `<textarea>` in a browser or an `NSTextView` on a Mac, but
neither WebGPU nor WebGL can draw a live DOM element into a canvas, and
Metal cannot draw an `NSView` into a texture. How should the viewer show
editable text, and how should the protocol describe it?

### Why this is hard

- **Editing must happen on the viewer.** Typing that waits for a round
  trip to the app lags visibly. As with animation (principle 5), the
  viewer must apply keystrokes itself and report the result, the text and
  the selection, to the app, which question 4 also touches.
- **Compositing.** A platform control is composited by the platform, not
  drawn by the renderer. It cannot take part in tree order, so a layer
  that comes after it in the scene graph cannot cover it, and subtree
  effects, lighting, and blending do not apply to it.
- **Drawing it ourselves is a lot of work.** Line breaking, bidirectional
  text, selection, the position of the input method's candidate window,
  scrolling, and accessibility all fall to the viewer, in every viewer
  (principle 8).
- **Same pixels.** Platform controls look different on each platform and
  browser, while the rest of the scene graph looks the same everywhere.

### Options

1. **A platform control over the canvas.** The viewer places a real
   control at the layer's position, with a CSS `matrix3d` transform that
   follows the layer's matrix, so it can turn in 3D too. Simplest, and
   input, accessibility, and clipboard are the platform's. But the control
   is always above (or below) the whole canvas.
2. **Split canvases.** As option 1, but the scene graph is split at each
   control and drawn on several stacked canvases, so layers after the
   control can cover it. Tree order is kept, at the cost of more canvases
   and more complex rendering. Subtree effects still do not apply to the
   control.
3. **Draw the text with layers, take only input from the platform.** The
   viewer draws text, caret, and selection itself, and a hidden platform
   control, or `NSTextInputClient` on a Mac, receives keys, input method
   composition, and accessibility queries. Everything fits into the scene
   graph, but it is the most work.
4. **Draw the platform control into a texture.** The experimental
   HTML-in-Canvas proposal (WICG) would let a canvas draw its DOM children
   while keeping them interactive. It would combine the advantages of
   options 1 and 3, but it cannot be relied on yet.

Whichever option a viewer uses, the protocol can describe only what is
editable, such as a layer marked as a text field with its text and
selection, and not how the viewer implements it. A web viewer could then
start with option 1 and move to option 3 later without changing apps.

### Related questions

- Is a full editor, such as a code editor or rich text, in scope, or only
  single-line and plain multi-line fields?
- Should other platform controls, such as video players or maps, be
  embedded the same way?
- How do focus and keyboard input reach a text field, given that keyboard
  input is not specified yet?

## 7. Should the web viewer keep drawing the same pixels with WebGL 2?

**Raised:** 2026-12-23

### Question

The web viewer renders with WebGPU, and with WebGL 2 where WebGPU is
missing, and both renderers must draw the same pixels
([design decision 4](design-decisions.md#4-the-web-viewer-renders-with-webgpu-and-with-webgl-2-as-a-fallback)).
Is that still worth what it costs, and for how long?

### Where WebGL 2 is still needed

As of mid-2026, and to be checked again before deciding:

- iPhones and iPads that cannot run iOS 26, since Safari offers WebGPU
  from version 26 and every browser on iOS uses Safari's engine. This is
  probably the largest group.
- Firefox on Linux and Android, where WebGPU had not shipped yet.
- Chrome on Linux, where WebGPU shipped later and only for some GPUs and
  drivers.
- Older Android devices and GPUs whose drivers browsers block.
- Some embedded browsers, such as web views, TVs, and cars, and managed
  computers where policy turns WebGPU off.

A machine without a GPU does not need WebGL 2: Chrome runs WebGPU in
software, as `scripts/screenshots.py` does.

### What it costs

- Two shaders to keep in step. The vertices are built once for both, so
  what is duplicated is the shaders and the GPU setup, about a thousand
  lines. Differences still slip in: rounded corners narrower than a pixel
  were antialiased differently until the slider scene showed it.
- Every change to what the viewer draws is checked with both renderers.
- Features WebGL 2 cannot provide hold back the rule: HDR output already
  works only with WebGPU.

### What it gives

- ViewWire's promise is that any device can be a viewer. The devices that
  lack WebGPU, such as older iPhones, are those that gain most from an app
  that runs elsewhere.
- More places to test the viewer, such as Firefox.

### Options

1. **Keep the rule**: both renderers draw the same pixels, for every
   feature.
2. **Degrade on WebGL 2**: the core, such as layers, text, transforms,
   shadows, and gradients, still draws the same pixels, but new features
   may come to WebGPU first or only, and show a simpler form on WebGL 2,
   as HDR does. The screenshots compare the renderers only on the core.
3. **Drop WebGL 2** once few enough viewers lack WebGPU, for example when
   nearly all iPhones run iOS 26 or later.

Option 2 now, and option 3 later, seems the best balance: it keeps old
devices working without letting them shape new features.

### Related questions

- What share of viewers is "few enough" for option 3, and how would it be
  measured without tracking users?
- Should a viewer tell the app which renderer it uses, so that an app can
  avoid a feature that would only degrade? This ties into open question 5.

## 8. How should app code declare its widgets?

**Raised:** 2026-12-24

### Question

An app builds its widget tree once and changes it by hand in `update`
([widgets](widgets.md)). That is explicit and cheap, but verbose, and a
change that `update` forgets leaves the screen out of date. What should
apps write instead, given that one server runs many sessions and pays for
each one's memory and CPU?

### Options

1. **Retained, with builders**: keep the tree and `update`, and build
   subtrees in one expression ([widget roadmap](widget-roadmap.md), item
   2). Cheapest, but keeping the screen in step stays manual.
2. **Declarative views compared with the last**: a `view` function
   returns a short-lived tree, compared with the previous one to change
   the retained widgets, as Xilem and iced do. Removes the manual updates;
   costs CPU per message, proportional to the tree unless subtrees are
   skipped.
3. **Fine-grained signals**: widgets bind to signals, and a change updates
   only what reads it, as in Leptos and Slint. The least CPU per message,
   but a reactive graph per session, and ownership that is harder in
   Rust.

Option 1 now and option 2 on top of it later seems the best path: each
step keeps the one before as the escape hatch.

### Related questions

- Are handlers messages only, as now, or also closures over the app's
  state?
- How are children keyed, so that a row keeps its widget when the list
  is reordered?

## 9. Should the viewer lay out widgets?

**Raised:** 2026-12-24

### Question

The app lays out widgets and sends frames. It cannot measure text
exactly, and a resize or a rotation waits a round trip before the layout
follows. Should the viewer run layout instead, for some subtrees or for
all, given styles such as flexbox and grid?

### Options

1. **The app lays out**, with font metrics from the viewer for text
   ([open question 5](#5-how-does-the-app-ask-the-viewer-what-it-has)).
   The viewer stays a renderer of layers.
2. **The viewer lays out** subtrees the app sends as styles, with Taffy,
   as React Native's new architecture runs layout next to the platform.
   Text is measured exactly and resizing needs no round trip, but the app
   no longer knows frames when it needs them, for lazy lists, pointer
   positions, and transitions between places; and every viewer needs a
   layout engine.
3. **Both**: the app lays out, and the viewer stretches or lays out a
   provisional frame on resize until the app answers.

Option 1 is the current design. The question is worth deciding before
layout grows further, since moving it later would change the protocol.

### Related questions

- What does a viewer show between a resize and the app's new layout?
- Should containers that only lay out stop owning layers?
