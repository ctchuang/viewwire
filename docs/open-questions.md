# ViewWire Open Questions

This document lists design questions that have been raised but not decided.
When a question is settled, record the outcome in
[design-decisions.md](design-decisions.md) and remove the question from this
file.

Each question is numbered and dated with the day it was raised.

## 1. How does an app describe custom drawing inside a layer?

**Raised:** 2026-12-20

### Question

The protocol can fill a layer with a solid color and draw a line of text in
it. Real UIs need arbitrary vector content: paths, strokes, gradients,
icons. How should an app describe what is drawn inside a layer?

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
