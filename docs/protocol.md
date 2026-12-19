# ViewWire Protocol

This document describes the design of the ViewWire protocol: the model behind
the messages and the reasons for its shape. The exact message definitions are
in [`proto/viewwire/v1/viewwire.proto`](../proto/viewwire/v1/viewwire.proto),
which is the authoritative specification. If this document and the `.proto`
file disagree, the `.proto` file is right and this document needs fixing.

The protocol is at an early stage. It currently covers what a viewer needs to
draw a tree of colored rectangles and animate them.

## Messages and transport

Messages are encoded as Protocol Buffers. One transport message carries
exactly one envelope message, with no additional framing. The envelope for
the app-to-viewer direction is `AppToViewer`. The viewer-to-app direction is
not defined yet.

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

A layer has three visual properties, grouped in `LayerProperties`:

| Property | Type | Default | Meaning |
|---|---|---|---|
| `frame` | `Rect` (x, y, width, height) | Zero-sized, at the origin | Position and size in the parent's coordinate space |
| `opacity` | float, 0 to 1 | 1 | Multiplied by the opacity of every ancestor |
| `background_color` | `Color` (red, green, blue, alpha) | Fully transparent | Fills the frame |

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
frame; red, green, blue, and alpha for a color.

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
- Animating a layer that does not exist, or an `Animate` whose `to` contains
  no properties

An operation of a kind the viewer does not recognize is not invalid: the
viewer ignores it, and likewise an envelope whose body it does not recognize.
This lets an app built against a newer protocol version still drive an older
viewer, at the cost of features the viewer does not have.

## Not yet in the protocol

The following are deliberately left out of this first version:

- Transforms, corner radius, borders, shadows, and clipping
- Image and text content, and custom drawing (see
  [open-questions.md](open-questions.md))
- Repeating and auto-reversing animations, and keyframes
- Notification to the app when an animation finishes
- The viewer-to-app direction: display size, pixel density, and input events
