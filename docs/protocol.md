# ViewWire Protocol

This document describes the design of the ViewWire protocol: the model behind
the messages and the reasons for its shape. The exact message definitions are
in [`proto/viewwire/v1/viewwire.proto`](../proto/viewwire/v1/viewwire.proto),
which is the authoritative specification. If this document and the `.proto`
file disagree, the `.proto` file is right and this document needs fixing.

The protocol is at an early stage. It currently covers what a viewer needs to
draw a tree of colored rectangles with single lines of text, and animate
them.

## Messages and transport

Messages are encoded as Protocol Buffers. One transport message carries
exactly one envelope message, with no additional framing. The envelope for
the app-to-viewer direction is `AppToViewer`, and for the viewer-to-app
direction `ViewerToApp`.

## Transactions

Every change the app makes is sent inside a `Transaction`, which holds an
ordered list of operations. The viewer applies the operations in order and
then shows the result. It never displays a state in which only some of the
operations have been applied.

There are four operations:

| Operation | Effect |
|---|---|
| `SetLayer` | Creates a layer, or updates it if it already exists |
| `RemoveLayer` | Removes a layer and all of its descendants |
| `SetRoot` | Selects the layer at the top of the displayed tree |
| `Animate` | Animates properties of a layer to new values |

## Layers

A layer is a rectangle in a tree. It is identified by a 32-bit ID chosen by
the app; ID 0 is not a valid layer.

A layer has five visual properties, grouped in `LayerProperties`:

| Property | Type | Default | Meaning |
|---|---|---|---|
| `frame` | `Rect` (x, y, width, height) | Zero-sized, at the origin | Position and size in the parent's coordinate space |
| `opacity` | float, 0 to 1 | 1 | Multiplied by the opacity of every ancestor |
| `background_color` | `Color` (red, green, blue, alpha) | Fully transparent | Fills the frame |
| `text` | `Text` | None | A line of text drawn in the frame |
| `text_color` | `Color` | Opaque black | Color of the text |

Every property is optional in the message. `SetLayer` uses this to send only
what changed: a property that is absent takes its default when the layer is
created and keeps its current value when the layer is updated.

### Coordinates and color

Coordinates are in logical pixels, which the viewer scales by the pixel
density of the display. The origin is the top-left corner of the parent, with
x increasing to the right and y increasing downward.

Colors are in the sRGB color space with straight (non-premultiplied) alpha,
each component from 0 to 1.

### Design notes

- **A single `frame` describes geometry.** There is no separate bounds,
  position, and anchor point. This is one concept instead of three. When
  transforms are added, the center of rotation and scaling will need its own
  definition.
- **Opacity multiplies down the tree.** A layer is drawn with its own opacity
  times that of its ancestors, so the viewer never needs to render a subtree
  to an offscreen buffer. The visible consequence is that overlapping children
  of a translucent parent show through each other. Changing this later would
  change how existing content looks.

### Text

A layer can show one line of text. The viewer draws a layer's background
color, then its text, then its children.

`Text` holds the content (UTF-8, at most 4096 bytes), a `Font`, and a
horizontal and a vertical alignment. Setting text with empty content removes
it.

| `Font` field | Meaning | If 0 or empty |
|---|---|---|
| `family` | A family name, or `sans-serif`, `serif`, or `monospace` | `sans-serif` |
| `size` | Em size in logical pixels, at most 1024 | 16 |
| `weight` | 1 to 1000; 400 is regular, 700 is bold | 400 |
| `italic` | Italic style | Upright |

The viewer lays the text out inside the frame. The horizontal alignment
places it at the left edge, in the center, or at the right edge. The vertical
alignment places the font's line box (ascent plus descent) at the top, in the
middle, or at the bottom; the middle is the default. Text that does not fit
is clipped to the frame. There is no wrapping.

#### Design notes

- **The viewer shapes and rasterizes text.** Text stays sharp at any pixel
  density (philosophy, principle 3), uses the device's own font rendering,
  and costs a few bytes per string instead of a layer per glyph. The price is
  that the app cannot know the exact size of the text, so it positions text
  by frame and alignment rather than by measuring. Reporting measurements
  back to the app is left for later.
- **Fonts are requests.** The viewer uses the closest font it has and falls
  back to its default. Apps cannot send font files, so they cannot make the
  viewer parse untrusted font data. Family names are restricted to letters,
  digits, spaces, and hyphens so that a viewer can pass them to its text
  engine without escaping.
- **Text is not animated, its color is.** Interpolating between strings or
  fonts has no useful meaning. Keeping the color separate from `Text` lets
  `Animate` reuse `LayerProperties` unchanged, and a viewer can draw text as a
  coverage mask tinted with the color, so a color animation never lays the
  text out again.

## The layer tree

The structure of the tree is defined only by each layer's list of children.
`SetLayer` can carry a `children` list, which replaces the layer's children as
a whole; if the list is absent, the children are unchanged.

- Children are ordered back to front. The viewer draws a layer by filling its
  frame and then drawing its children in order, so later children appear on
  top.
- A layer has at most one parent. Listing a layer under a new parent moves it
  there.
- `SetRoot` selects the root. Only the root and its descendants are drawn.
  Layers that are not reachable from the root still exist and can be attached
  later. If the root layer is removed, the root is cleared and nothing is
  drawn.
- `RemoveLayer` removes a layer together with all of its descendants.

## Animation

`Animate` animates one or more properties of one layer:

| Field | Meaning |
|---|---|
| `layer_id` | The layer to animate |
| `to` | Target values; each property present here is animated |
| `from` | Optional explicit start values |
| `duration_ms` | Length of the animation |
| `delay_ms` | Time to wait before it starts |
| `easing` | Optional cubic Bezier curve; linear if absent |

The rules:

1. **The layer's value changes immediately.** When the transaction is applied,
   the layer's value for each animated property becomes the value in `to`. For
   the duration of the animation the viewer displays an interpolated value
   instead, and when the animation ends it displays the layer's value. The app
   sends nothing when an animation finishes.
2. **The default start value is what is on screen.** If `from` does not give a
   start value for a property, the animation starts from the value the viewer
   is displaying when the transaction is applied, even if the animation has
   a delay.
3. **A new animation replaces the old one.** Starting an animation on a
   property replaces any animation already running on that property of the
   same layer. Combined with rule 2, an interrupted animation continues
   smoothly from where it was.
4. **Setting a property cancels its animation.** A `SetLayer` that sets a
   property stops any animation running on it.
5. **Time is the viewer's.** Time is measured on the viewer's clock, starting
   when the transaction is applied. The app and viewer clocks are never
   compared.

Interpolation is linear and per component: x, y, width, and height for a
frame; red, green, blue, and alpha for a color. `text` cannot be animated;
`text_color` can.

### Design notes

- **`to` and `from` reuse `LayerProperties`.** There is no enumeration of
  property names and no variant type for values. Making a new property
  animatable means adding a field to `LayerProperties`.
- **Animations have no identity.** Because rules 3 and 4 cover replacement and
  cancellation, an animation needs no ID and there is no operation to remove
  one.
- **Easing has one mechanism.** A cubic Bezier curve expresses linear,
  ease-in, ease-out, and ease-in-out. Named presets are constants in the app
  library, and the viewer implements a single function.
- **Color is interpolated on straight-alpha sRGB values.** This is the
  simplest rule to implement. A fade from fully transparent passes through
  slightly darker intermediate colors than premultiplied interpolation would
  give.

## Validation

The viewer treats everything it receives as untrusted (philosophy,
principle 6). If any operation in a transaction is invalid, the viewer rejects
the whole transaction and leaves its state unchanged.

The following are invalid:

- A floating-point value that is NaN or infinite
- A negative width or height
- An opacity or color component outside the range 0 to 1
- An easing curve with x1 or x2 outside the range 0 to 1
- A children list that names a layer that does not exist, names the same
  layer twice, or would make a layer its own ancestor
- Removing a layer that does not exist
- Selecting a root layer that does not exist
- Animating a layer that does not exist, an `Animate` whose `to` contains no
  properties, or an `Animate` whose `to` or `from` contains text
- Text content longer than 4096 bytes
- A font family name longer than 64 bytes or containing anything other than
  ASCII letters, digits, spaces, and hyphens
- A font size below 0 or above 1024, or a font weight above 1000

An operation of a kind the viewer does not recognize is not invalid: the
viewer ignores it, and likewise an envelope whose body it does not recognize.
An alignment value the viewer does not recognize is treated as the default.
This lets an app built against a newer protocol version still drive an older
viewer, at the cost of features the viewer does not have.

## Input

The viewer reports two things to the app.

**`Viewport`** is the size of the drawing area in logical pixels. The viewer
sends it as the first message on every connection, so the app can lay out
its first transaction for the right size, and again whenever the size
changes.

**`PointerEvent`** reports a pointer going down, going up, or being cancelled,
with its position and the layer under it. Movement is not reported yet. Once
a pointer goes down, the viewer reports the matching up or cancel even if the
pointer has left the drawing area. A `pointer_id` tells simultaneous touches
apart.

### Hit testing happens on the viewer

Each pointer event carries `layer_id`, the topmost layer under the pointer as
displayed at that moment. The viewer does the hit test because only it knows
where an animating layer actually is on screen; the app knows only the target
values.

The rules follow drawing: only the root and its descendants are considered,
later children are above earlier ones, and a subtree whose accumulated opacity
is 0 is skipped. A frame contains a point on its left or top edge but not on
its right or bottom edge. The background color does not matter, so a fully
transparent layer can be hit, and a layer can be hit outside its parent's
frame because there is no clipping.

The app receives the deepest layer and decides which of its ancestors should
handle the event, for example the button that contains a label.

### The app validates input

The trust boundary runs both ways (philosophy, principle 6). The app must
treat everything from the viewer as untrusted: positions can be non-finite,
and `layer_id` can name a layer that was just removed or never existed.

## Not yet in the protocol

The following are deliberately left out of this first version:

- Transforms, corner radius, borders, shadows, and clipping
- Images, custom drawing (see [open-questions.md](open-questions.md)), and
  multi-line or rich text
- Text measurement reported to the app, and font files sent by the app
- Repeating and auto-reversing animations, and keyframes
- Notification to the app when an animation finishes
- Pointer movement, hover, scrolling, keyboard input, and pixel density
