# ViewWire Protocol

This document describes the design of the ViewWire protocol: the model behind
the messages and the reasons for its shape. The exact message definitions are
in [`proto/viewwire/v1/viewwire.proto`](../proto/viewwire/v1/viewwire.proto),
which is the authoritative specification. If this document and the `.proto`
file disagree, the `.proto` file is right and this document needs fixing.

The protocol is at an early stage. It currently covers what a display needs to
draw a tree of colored, gradient-filled, or image-filled, optionally rounded
rectangles with single lines of text, place them in 3D with perspective,
light and shadow them, blend them additively, distort a subtree through a
lens, clip a layer's descendants, animate them, once, repeatedly, or
through keyframes, report presses and pointer movement back to the app,
and respond to the pointer by itself with looks and gesture values.

## Messages and transport

Messages are encoded as Protocol Buffers. One transport message carries
exactly one envelope message, with no additional framing. The envelope for
the app-to-display direction is `AppToDisplay`, and for the display-to-app
direction `DisplayToApp`.

A message-oriented transport, such as WebSocket, needs nothing more. Over
a byte stream, such as a Unix domain socket between two
processes on one machine, each envelope is prefixed with its length in
bytes as a 32-bit little-endian integer. A length over 16 MiB (16,777,216) is
invalid, and the receiver closes the stream.

## Transactions

Every change the app makes is sent inside a `Transaction`, which holds an
ordered list of operations. The display applies the operations in order and
then shows the result. It never shows a state in which only some of the
operations have been applied.

There are six operations:

| Operation | Effect |
|---|---|
| `SetLayer` | Creates a layer, or updates it if it already exists |
| `RemoveLayer` | Removes a layer and all of its descendants |
| `SetRoot` | Selects the layer at the top of the displayed tree |
| `Animate` | Animates properties of a layer to new values |
| `SetLooks` | Sets the looks a layer takes while hovered or pressed ([Looks](#looks)) |
| `SetGestureValue` | Sets a value on a layer that the pointer drags ([Gesture values](#gesture-values)) |

## Layers

A layer is a rectangle in a tree. It is identified by a 32-bit ID chosen by
the app; ID 0 is not a valid layer.

A layer has sixteen visual properties and one for input, grouped in
`LayerProperties`:

| Property | Type | Default | Meaning |
|---|---|---|---|
| `frame` | `Rect` (x, y, width, height) | Zero-sized, at the origin | Position and size in the parent's coordinate space |
| `opacity` | float, 0 to 1 | 1 | Multiplied by the opacity of every ancestor |
| `background_color` | `Color` (red, green, blue, alpha) | Fully transparent | Fills the frame, with its rounded corners |
| `text` | `Text` | None | A line of text drawn in the frame |
| `text_color` | `Color` | Opaque black | Color of the text |
| `transform` | `Transform` | Identity | 3D transform of the layer and its subtree |
| `child_perspective` | float, 0 or more | 0 (none) | Perspective given to the children |
| `backface_visible` | bool | true | Whether the layer's own content shows from behind |
| `shadow` | `Shadow` | None | A blurred copy of the frame's shape drawn beneath the layer |
| `child_light` | `Light` | None | A directional light for the layer's descendants |
| `corner_radius` | float, 0 or more | 0 | Radius of the layer's rounded corners |
| `background_gradient` | `Gradient` | None | A linear or radial gradient drawn over the background color |
| `blend_mode` | `BlendMode` | Normal | How the layer's own content combines with what is beneath it |
| `subtree_effect` | `SubtreeEffect` | None | Draws the layer and its descendants as one image, through an effect such as a lens |
| `background_image` | `Image` | None | An image the display downloads over HTTP, drawn over the background color |
| `pointer_transparent` | bool | false | Whether presses pass through the layer itself to the layers beneath |
| `clips_children` | bool | false | Whether the layer clips its descendants to its frame and rounded corners |

Every property is optional in the message. `SetLayer` uses this to send only
what changed: a property that is absent takes its default when the layer is
created and keeps its current value when the layer is updated.

### Coordinates and color

Coordinates are in logical pixels, which the display scales by the device
pixel ratio. The origin is the top-left corner of the parent, with
x increasing to the right and y increasing downward.

Colors are in the sRGB color space with straight (non-premultiplied) alpha.
Alpha is from 0 to 1. Red, green, and blue are from 0 to 16: up to 1 is the
standard dynamic range (SDR), with 1 being SDR white, and above 1 is
brighter, for high dynamic range (HDR) screens. This is extended-range
sRGB: the values above 1 continue the sRGB curve. A display that cannot show
a component above 1 clamps it to 1, after blending.

### Design notes

- **HDR is brightness past 1, not a separate color type.** An app makes a
  glow or a highlight brighter than white by going past 1, and the same
  color is still valid on an SDR screen: it is clamped to 1 there.
  Interpolation, opacity, and additive blending work on extended values as
  on any other. See [design decision 5](design-decisions.md). Colors more
  saturated than sRGB (wide gamut) are not expressible yet; that part of
  [open question 3](open-questions.md) is still open.
- **A single `frame` describes geometry.** There is no separate bounds and
  position. The point that rotation and scaling keep fixed is part of the
  transform (its anchor), since only a transform needs it.
- **Opacity multiplies down the tree.** A layer is drawn with its own opacity
  times that of its ancestors, so an ordinary subtree is drawn in one pass,
  without an offscreen buffer. The visible consequence is that overlapping
  children of a translucent parent show through each other. Changing this
  later would change how existing content looks. Only a layer with a
  [subtree effect](#subtree-effects) is drawn offscreen, and its opacity
  then applies to the subtree as a whole.

### Text

A layer can show one line of text. The display draws a layer's shadow, then
its background color, then its background image, then its background
gradient, then its text, then its children.

`Text` holds the content (UTF-8, at most 4096 bytes), a `Font`, and a
horizontal and a vertical alignment. Setting text with empty content removes
it.

| `Font` field | Meaning | If 0 or empty |
|---|---|---|
| `family` | A family name, or `sans-serif`, `serif`, or `monospace` | `sans-serif` |
| `size` | Em size in logical pixels, at most 1024 | 16 |
| `weight` | 1 to 1000; 400 is regular, 700 is bold | 400 |
| `italic` | Italic style | Upright |

The display lays the text out inside the frame. The horizontal alignment
places it at the left edge, in the center, or at the right edge. The vertical
alignment places the font's line box (ascent plus descent) at the top, in the
middle, or at the bottom; the middle is the default. Text that does not fit
is clipped to the frame. There is no wrapping.

#### Design notes

- **The display shapes and rasterizes text.** Text stays sharp at any pixel
  density (philosophy, principle 3), uses the device's own font rendering,
  and costs a few bytes per string instead of a layer per glyph. The trade-off
  is that the app cannot know the exact size of the text, so it positions text
  by frame and alignment rather than by measuring. Reporting measurements
  back to the app is left for later.
- **Fonts are requests.** The display uses the closest font it has and falls
  back to its default. Apps cannot send font files, so they cannot make the
  display parse untrusted font data. Family names are restricted to letters,
  digits, spaces, and hyphens so that a display can pass them to its text
  engine without escaping.
- **Text is not animated, its color is.** Interpolating between strings or
  fonts has no useful meaning. Keeping the color separate from `Text` lets
  `Animate` reuse `LayerProperties` unchanged, and a display can draw text as a
  coverage mask tinted with the color, so a color animation never triggers
  text layout.

### Transforms

`transform` moves, rotates, and scales a layer in 3D on top of the position
given by its frame. It is made of components rather than a matrix:

| Field | Default | Meaning |
|---|---|---|
| `translate_x`, `translate_y`, `translate_z` | 0 | Offset in logical pixels; z points toward the display |
| `rotate_x`, `rotate_y`, `rotate_z` | 0 | Angles in degrees |
| `scale_x`, `scale_y` | 1 | Scale factors |
| `anchor_x`, `anchor_y` | 0.5 | The point that stays fixed, as a fraction of the frame's size |

About the anchor, the layer is scaled, then rotated about z, then y, then x,
then translated. Positive `rotate_z` turns clockwise on screen, positive
`rotate_y` makes the right edge recede, and positive `rotate_x` brings the
bottom edge closer. These match CSS transforms.

`child_perspective` on a layer gives its children perspective, as seen by an
eye at that distance in front of the center of the layer's frame. Children
share one vanishing point, which is what a row of cards turning in 3D needs.

`backface_visible` set to false hides the layer's own content (shadow,
background, image, gradient, and text) while its back faces the display, and
excludes it from hit testing. Two such layers back
to back, one turned half a turn, make a card with two faces.

`pointer_transparent` set to true lets presses pass through the layer
itself to whatever lies beneath it; its children are still hit. A
container that covers the screen, such as one that only positions a
button at the bottom, then does not intercept the presses meant for the
layers beneath it.

`clips_children` set to true clips the layer's descendants to its frame,
following its rounded corners: they are drawn, and hit, only inside it.
The layer's own content and shadow are not clipped, but its descendants'
shadows are. Clipping flattens the descendants into the layer's plane, as
a subtree effect does, without drawing them into an image: their
transforms and the layer's `child_perspective` still place them, but none
stands out of the plane toward the eye or away from it. Clips nest. A
display keeps at least the innermost two around each layer, and drops an
outer clip that contains a whole inner one, so that only deeper nesting
of clips that cross can lose an outer clip (design decision 14).

#### Design notes

- **Components, not matrices.** Interpolating matrices distorts a layer in
  the middle of a rotation and collapses it at half a turn. Components are
  interpolated one by one, so a flip is `rotate_y` going from 0 to 180, and
  an animation from 0 to 360 turns a layer once.
- **Nothing is flattened.** Transforms and perspective multiply down the
  tree, so a layer's children stay in 3D with it, and the faces of a card
  turn with the card. Flattening a subtree would need an offscreen buffer,
  which ordinary layers avoid, as with opacity. A subtree effect does
  flatten its subtree into an image.
- **Drawing order is still tree order.** There is no depth buffer and no
  sorting: the app orders children back to front. Depth testing and
  translucency do not mix well, and an explicit order is predictable.
- **Perspective belongs to the parent.** A per-layer perspective would give
  each layer its own vanishing point, which looks wrong when layers are
  arranged together. It is interpolated on the reciprocal of the distance,
  so animating it to or from 0 (no perspective) is smooth.

### Shadows and light

`shadow` draws a blurred copy of the layer's frame, with its rounded corners,
beneath its background,
with a color, an offset, and a blur radius (the Gaussian's standard deviation
is half the radius). The shadow lies in the layer's own plane, so it turns
with the layer, and it is hidden with the layer's content when the layer
hides its back. It is drawn only outside the frame, as CSS's `box-shadow`
is, so a translucent background does not show its own shadow through it. It
is drawn even when the background is transparent.

`child_light` lights the layer's descendants with a directional light, until
a descendant sets a light of its own. A `Light` has a direction toward the
light, in the coordinates of the layer that holds it, and two strengths:

```
factor = ambient + diffuse * max(0, dot(normal, direction))
```

`normal` is the unit normal of the side of a layer that faces the display.
Each lit layer is shaded flat: the red, green, and blue components of its
background and text colors are multiplied by the factor and clamped to 1,
or to the unlit component if that is above 1 (an HDR color), so light never
makes a color brighter than SDR white or than it already is.
With the default strengths of 0.5 each, a layer that faces the light keeps
its colors, and one turned edge-on to it is drawn at half brightness. A light
whose direction is all zeros means none. One whose direction only comes out
as zero while it is drawn, halfway through turning around or under a layer
scaled to nothing, gives way to the light from above, so that what it lights
does not flash unlit.

A light can also add a white highlight, `specular` strong (default 0, none),
computed at every point of a layer rather than flat (Blinn-Phong):

```
highlight = specular * max(0, dot(normal, half)) ^ shininess
half      = normalize(direction + toward_eye)
```

`toward_eye` is the unit vector from the point toward the eye: the eye of the
nearest ancestor with `child_perspective`, at its distance in front of the
center of that ancestor's frame, or, without one, infinitely far away in the
+z direction of the screen. `shininess` (1 to 1000, default 32) makes the
highlight smaller and sharper. A layer the light does not reach
(`dot(normal, direction) <= 0`) gets none. The highlight is added to the red,
green, and blue components after the factor, before the same clamping.

`highlight_brightness` (1 to 16, default 1) makes the highlight brighter
than SDR white on HDR screens: the highlight is multiplied by it, and the
clamping is to it instead of to 1:

```
color = min(color + highlight * highlight_brightness,
            max(color, highlight_brightness))
```

A display that cannot show colors brighter than SDR white uses 1, so on an
SDR screen the highlight looks exactly as without it. Clipping the brighter
highlight there would instead turn a larger spot white.

#### Design notes

- **Both are computed, not rendered in passes.** A Gaussian-blurred rectangle
  has a closed form, and a blurred rounded rectangle a close and cheap
  approximation, so a display can draw a shadow in one pass without blurring
  an offscreen image. Flat shading is one factor per layer.
- **Shadows are drop shadows, not cast shadows.** The app sets each shadow's
  offset; it does not follow the light. Shadows cast by one layer onto
  another would need the display to render depth from the light's point of
  view, which conflicts with drawing in tree order.
- **The light lives in a layer's coordinates.** Turning the layer that holds
  the light turns the light with it, so a lit group can be moved as a whole.
  Lights are inherited down the tree like perspective.
- **The highlight uses the perspective eye.** With an eye at a finite
  distance, the direction toward it differs across a layer, so a highlight
  forms a spot and slides over a layer as it turns, which is what makes a
  surface look glossy. The direction toward the eye is affine in the layer's
  coordinates, so a GPU can interpolate it exactly and compute the highlight
  per pixel. The highlight is white: lights have no color yet.
- **Lights animate only between lights.** "None" has no direction to
  interpolate from, so an animation that starts or ends without a light is
  invalid; the app sets a light first and then animates it.

### Corner radius

`corner_radius` rounds the four corners of the layer with circular arcs of
the same radius. The rounded shape is the shape of the layer's own content:
the background is filled with it, the text is clipped to it, the shadow
takes it (blurred), and hit testing follows it. Children are not clipped
unless the layer sets `clips_children`, which follows the corners. A
radius larger than half the shorter side of the frame is clamped to half that
side, so a square with a large radius is a circle and a wide layer a pill.

#### Design notes

- **One radius for all corners, as a single float.** It covers buttons,
  cards, icons, and pills. Separate radii per corner, or elliptical corners,
  can be added later as new fields without changing this one.
- **Circular arcs, not continuous curvature.** The corners of some platforms'
  app icons follow a smoother curve. A circular arc is what every drawing
  API has, and a display can draw it exactly from a signed distance; a corner
  style can be added later as a new field.
- **Too large a radius is clamped, not rejected.** The frame can animate
  while the radius stays, so a radius that is valid for one size must not
  become an error at another. Clamping to half the shorter side makes
  circles and pills easy to ask for.
- **Hit testing follows the corners.** A press in a cut-off corner should
  reach what is visible there, as it does in CSS.
- **Not a clip.** Clipping children is a separate property,
  `clips_children`; the radius alone only shapes the layer's own content.

### Gradients

`background_gradient` fills the layer, in the same rounded shape as the
background color and over it, with a gradient of up to 8 color stops. Its
geometry is in fractions of the frame, so it follows the frame as the frame
changes:

| Shape | Fields | The parameter t at a point |
|---|---|---|
| `LinearGradient` | `start`, `end` | 0 at start, 1 at end, constant along lines perpendicular to the line between them (in logical pixels) |
| `RadialGradient` | `center`, `radius_x`, `radius_y` | The distance from the center, in units of the ellipse with these radii (fractions of the width and height) |

Each stop has a position from 0 to 1, positions do not decrease, and the
color at t is interpolated between the stops around it, in premultiplied
alpha. Before the first stop and after the last, the color is that stop's.
A gradient with no stops removes it. The stops' colors are lit and take the
layer's opacity like any other color.

A gradient animates per component (shape and every stop's position and
color), but only to a gradient of the same shape with the same number of
stops.

#### Design notes

- **Gradients are fills, not drawing.** Arbitrary drawing inside a layer is
  still an open question ([open question 1](open-questions.md)), but a
  gradient fill is as bounded as a color: a fixed amount of data, evaluated
  per pixel in one pass. Keeping it next to `background_color`, as CSS keeps
  `background-image`, gives buttons, highlights, and glows their shading
  without waiting for a drawing language.
- **Premultiplied interpolation.** A fade from a color to transparent stays
  that color as it fades, instead of passing through a darker one, which
  matters most for glows and soft edges.
- **At most 8 stops.** It covers soft glows and multi-color bands, and lets
  a display keep a gradient's stops in a fixed-size buffer.
- **Animating needs matching gradients.** Interpolating between different
  shapes or numbers of stops has no single obvious meaning, so, as with
  lights, the app first sets a gradient of the right form and then animates
  it.

### Background images

`background_image` names an image by its path on the origin the session
came from, such as `/images/background.jpg`; the display downloads it over
HTTP GET. The path starts with a single `/` and holds only printable ASCII
other than spaces and backslashes, up to 2048 bytes, with an optional
query. An empty path removes the image.

The image is drawn over the background color and under the gradient,
scaled to cover the frame while keeping its aspect ratio, centered, and
cropped, and clipped to the frame's rounded corners. Its colors are lit and
take the layer's opacity like any other color. Until it has loaded, and if
it cannot be loaded or decoded, nothing is drawn for it: the background
color shows. Displays decode at least PNG and JPEG, and draw images up to
8192 pixels on a side, enough to cover a 6K or 8K screen at its native
resolution; they may refuse larger images, and images that the device
cannot hold. The image cannot be animated, and setting it again to the same
path does not download it again.

#### Design notes

- **Downloaded, not sent.** Images travel over HTTP beside the session,
  not in it, so they are cached by the browser, proxies, and CDNs, and a
  large download does not block the transactions behind it. See
  [design decision 9](design-decisions.md) and
  [open question 2](open-questions.md).
- **Only the session's own origin.** A path cannot name another host, so an
  app cannot make the display contact third parties, which would reveal the
  user's IP address, or probe the user's local network. The app's server
  decides what each path serves, and can proxy other content if it must.
- **Cover is the only fit.** It fills a background without distortion at
  any size. Other fits, such as contain or tiling, can be added as new
  fields with cover as the default.
- **Nothing is reported back yet.** The app does not learn whether an
  image loaded. A layer should therefore have a background color that
  works without it.

### Blend mode

`blend_mode` is `normal` (the default) or `add`. With `add`, the red, green,
and blue of the layer's content, premultiplied by its alpha, are added to
what is already drawn beneath it, as light adds up, and the sum is clamped
to what the screen can show (1 on SDR screens): black
or transparent content changes nothing, and overlapping glows get brighter.
It applies to the layer's own content (shadow, background color, image,
gradient, and text), not to its children, and it cannot be animated.

#### Design notes

- **Own content only.** Blending a whole subtree as a group needs the
  subtree rendered into an offscreen image first, which plain layers avoid,
  as with opacity; a layer with a subtree effect (below) is blended as one
  image. Blending each layer's content directly onto what
  is beneath it is one change of the blend function on a GPU.
- **Only `add` so far.** Additive blending is what glows, sparks, and light
  effects need. Other modes, such as multiply or screen, can be added as new
  values.

### Subtree effects

A layer with `subtree_effect` is drawn as one image. The display renders the
layer's background, gradient, and text, with normal blending, and all its
descendants, as they would otherwise be drawn, into an offscreen image the
size of the frame, in the layer's own coordinates. Then it draws the image
through the effect, with the layer's transform, opacity, and blend mode.
Pixels never leave the display.

- **Flattened.** Descendants' 3D transforms, with the layer's
  `child_perspective`, are projected into the image, so they no longer
  interleave in depth with layers outside it; the image is transformed with
  the layer as one quad.
- **Clipped.** The image is clipped to the frame and its rounded corners.
- **Group opacity.** The layer's opacity applies once to the whole image;
  inside it, opacities multiply down from 1. The layer's blend mode applies
  to the image.
- **Shadow outside.** The layer's shadow is drawn as usual, outside the
  image.
- **Hit testing is unchanged.** Presses hit the layers where they are
  without the effect, unclipped.
- **Hidden whole.** If the layer has no area, or faces away and hides its
  back, nothing of the subtree is drawn, and nothing of it is hit either:
  what cannot be seen cannot be pressed.

The only effect so far is `lens`, a convex lens like a glass dome. A point
of the frame at offset d from its center, at distance r from it in units of
an ellipse with radii `radius_x` and `radius_y` (fractions of the width and
height, 0 to 1, default 0.5), shows the image at d × (1 − strength ×
(1 − r²)) inside the ellipse and at d outside it. `strength` is from 0 to
0.9; the center is magnified 1 / (1 − strength) times. The mapping is
continuous at the rim, so the lens has no visible edge of its own.

An effect animates only between two effects of the same kind. A
`SubtreeEffect` with no kind removes the effect.

#### Design notes

- **The subtree, not the backdrop.** The effect applies to the layer's own
  descendants, not to whatever was drawn before it, so the result depends
  on the tree alone, not on drawing order or on unrelated layers behind it.
  The layer that distorts is the parent of what it distorts.
- **A fixed list, not shaders.** Apps cannot send shader code: each effect
  is defined here with bounded parameters, so every display can draw every
  app.
- **The cost is opt-in.** Each such layer costs an image as large as the
  layer on screen and one more draw of it. Plain layers stay single-pass.
  The full design is in [offscreen-subtrees.md](offscreen-subtrees.md).

## The scene graph

The scene graph is a tree of layers. Its structure is defined only by each
layer's list of children.
`SetLayer` can carry a `children` list, which replaces the layer's children as
a whole; if the list is absent, the children are unchanged.

- Children are ordered back to front. The display draws a layer's own content
  and then its children in order, so later children appear on top.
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
| `repeat_count` | How many more times it plays after the first |
| `repeat_forever` | Plays until replaced or cancelled |
| `autoreverse` | Each play goes to the target and back, taking twice the duration |
| `keyframes` | Values to pass through on the way to the target, making a timeline |
| `keyframe_easings` | Optional easing of each segment of the timeline |

The rules:

1. **The layer's value changes immediately.** When the transaction is applied,
   the layer's value for each animated property becomes the value the
   animation ends at: the value in `to`, or with `autoreverse` the start
   value. While the animation runs the display shows an interpolated value
   instead, and when it ends it shows the layer's value. The app sends
   nothing when an animation finishes.
2. **The default start value is what is on screen.** If `from` does not give a
   start value for a property, the animation starts from the value the display
   is displaying when the transaction is applied, even if the animation has
   a delay.
3. **A new animation replaces the old one.** Starting an animation on a
   property replaces any animation already running on that property of the
   same layer. Combined with rule 2, an interrupted animation continues
   smoothly from where it was.
4. **Setting a property cancels its animation.** A `SetLayer` that sets a
   property stops any animation running on it.
5. **Time is the display's.** Time is measured on the display's clock, starting
   when the transaction is applied. The app and display clocks are never
   compared.

Interpolation is linear and per component: x, y, width, and height for a
frame; red, green, blue, and alpha for a color; each component of a
transform, shadow, light, or gradient. `text`, `backface_visible`,
`blend_mode`, `background_image`, `pointer_transparent`, and
`clips_children` cannot be animated; `text_color`,
`child_perspective`, `shadow`, `child_light`, `corner_radius`,
`background_gradient`, and `subtree_effect` can, though a light only
between two lights, a gradient
only between two of the same form, and an effect only between two of the
same kind.

An easing curve that overshoots, or a timeline through extreme keyframes,
can carry a value past its valid range: an opacity above 1, a negative
shadow radius, a lens stronger than 0.9. The display clamps every displayed
value to the range its message would be validated against. The app cannot
be trusted to keep its curves in range (philosophy, principle 6), and a value
the display would reject in a message must not reach the renderer through an
animation either.

An animation can repeat: `repeat_count` more times, or forever. With
`autoreverse` each play goes from the start value to the target and back,
following the easing curve backward on the way back. The delay comes once,
before the first play. A repeating animation is still one animation, so
rules 3 and 4 replace and cancel it as usual. An animation with a duration
of 0 does not repeat.

### Timelines

An animation with `keyframes` is a timeline: it passes through each
keyframe's values on its way from the start value to `to`, like a bounce
that overshoots its target and settles. A keyframe has an `offset`, the
fraction of the progress at which it is reached, from 0 at the start value
to 1 at `to`, and `values`, which must set exactly the properties that `to`
sets. Offsets increase strictly and lie between 0 and 1, exclusive.

`easing` still maps elapsed time to progress through the whole timeline.
Between two neighboring points (the start value, the keyframes, and `to`),
progress is mapped by that segment's curve in `keyframe_easings`, which is
either empty, for linear segments, or has one more curve than there are
keyframes. Everything else is the same as for any animation: the layer's
value becomes `to` at once, and a timeline repeats, autoreverses, is
replaced, and is cancelled as one animation.

### Design notes

- **`to` and `from` reuse `LayerProperties`.** There is no enumeration of
  property names and no variant type for values. Making a new property
  animatable means adding a field to `LayerProperties`.
- **Animations have no identity.** Because rules 3 and 4 cover replacement and
  cancellation, an animation needs no ID and there is no operation to remove
  one.
- **Repetition runs on the display.** A breathing glow or a spinner is
  declared once and runs for as long as it is shown, at no cost on the
  network (philosophy, principle 5). An app that had to restart such an
  animation itself would send messages forever, and the motion would
  stutter with the network.
- **Autoreverse leaves the start value.** That is where such an animation
  ends, so the layer shows no jump when it does.
- **Keyframes live in `Animate`.** A timeline is still one animation of
  some properties of one layer, so it gets no operation, identity, or
  property names of its own, and rules 1 to 5 apply unchanged. Keyframes
  reuse `LayerProperties` like `to` and `from`. Requiring every keyframe to
  set the same properties keeps each segment a plain interpolation; a
  property with other keyframes goes in an animation of its own.
- **Easing has one mechanism.** A cubic Bezier curve expresses linear,
  ease-in, ease-out, and ease-in-out. Named presets are constants in the app
  library, and the display implements a single function.
- **Color is interpolated on straight-alpha sRGB values.** This is the
  simplest rule to implement. A fade from fully transparent passes through
  slightly darker intermediate colors than premultiplied interpolation would
  give.

## Looks

`SetLooks` gives a layer looks that the display shows by itself, as soon as
the pointer does something, without a round trip to the app: a button that
darkens while pressed, an icon that lights up while hovered.

| Field | Meaning |
|---|---|
| `layer_id` | The layer |
| `hover` | The look while a pointer that is not down is over the layer or one of its descendants |
| `pressed` | The look while a pointer that went down on the layer or one of its descendants is down and still over them |

A `Look` has `properties`, the values to show, and the transitions to and
from them: `enter_ms` and `enter_easing` when its state begins, `exit_ms`
and `exit_easing` when it ends. Only `opacity`, `background_color`,
`text_color`, `transform`, and `shadow` may be set in a look.

The rules:

1. **A look is shown on top of the layer's own values.** It does not change
   them: what the app sets or animates while a look is shown is displayed
   under it, and shows again once the look fades out. A look and an
   animation of the same property do not cancel each other.
2. **Pressed wins over hover.** The pressed look is applied after the hover
   look, so where both set a property, the pressed value is shown.
3. **A pressed look follows the pointer.** It fades out when the pointer
   that went down moves off the layer and its descendants, and back in if
   it returns, as a button shows that releasing there would not tap it.
4. **Hit testing decides what is under the pointer**, as for the
   `layer_id` of a pointer event, and a look changes what is hit as it
   changes the layer: a pressed look that scales a layer down also shrinks
   the area that hits it.
5. **The app is not notified.** It still receives every pointer event, and
   decides on its own what a press means. The display only changes what it
   shows.
6. **Each `SetLooks` replaces both looks** of the layer; a look that is
   absent removes it at once, and a look replaced while it is shown shows
   its new values at once.

### Design notes

- **Looks are the first step of direct manipulation** (see
  [direct-manipulation.md](direct-manipulation.md)): responses to the
  pointer that the display runs, described by the app as data. They are the
  declarative bindings of open question 4, for presses and hovers.
- **Looks are not properties.** A look is a state of the layer with its own
  transitions, not a value to animate, so it is set by an operation of its
  own rather than by fields of `LayerProperties`, which would make looks
  of looks possible.
- **Few properties.** The five that may be set are those a press or a hover
  usually changes, and all of them can be interpolated without restriction.
  More can be allowed later without breaking anything.
- **Hover is not for touch.** A finger is not over anything before it goes
  down, and when it lifts the browser reports that it left, so a hover look
  only ever shows for a mouse or a pen.

## Gesture values

`SetGestureValue` puts a gesture value on a layer, its handle: a number
from 0 to 1 that the display changes by itself while a pointer drags on the
handle, and that other layers' properties follow. A slider is a gesture
value whose handle is the slider and whose bindings move its knob and
stretch its fill, so that the knob follows the finger without a round
trip.

| Field | Meaning |
|---|---|
| `layer_id` | The handle |
| `axis` | `AXIS_X` or `AXIS_Y`, in the handle's coordinates |
| `start`, `end` | Positions along the axis where the value is 0 and 1 |
| `value` | The value, from 0 to 1 |
| `bindings` | Up to 16 layers, each with the values it shows at 0 (`at_start`) and at 1 (`at_end`) |
| `relative` | Whether the value moves with the pointer from where it is, instead of jumping to the pointer |
| `snap_points` | Up to 16 values from 0 to 1 that the value settles on when released |
| `tap` | `TAP_NEAREST`, or `TAP_NEXT_SNAP_POINT` to move to the next snap point on a tap |
| `transition_ms`, `transition_easing` | How the value moves when no pointer drags it |
| `deceleration_rate` | 0 for no momentum, or the fraction of its speed a released value keeps each millisecond, from 0.9 to below 1 |
| `wheel` | Whether a wheel over the handle moves the value |
| `rubber_band` | 0 to clamp the value at 0 and 1, or how far beyond them a pointer can pull it at most, in logical pixels |

The rules:

1. **A press on the handle starts a gesture.** A pointer that goes down on
   the handle or one of its descendants takes the innermost handle under
   it that no other pointer is dragging. From then until it goes up or is
   cancelled, the value is the pointer's position along the axis, in the
   handle's coordinates as displayed, mapped from `start` and `end` to 0
   and 1, and clamped to 0 to 1, unless it has a rubber band (rule 8).
   The value jumps to the pointer when it
   goes down, as a slider's knob jumps to where its track is pressed. A
   `relative` value instead starts where it is and moves as far as the
   pointer does, as a toggle's knob does. A press on a value that is still
   moving stops it where it is shown.
2. **A release settles the value.** When the pointer goes up or is
   cancelled, a value with snap points moves to the nearest of them, with
   the transition. A tap, a press that goes up within 4 logical pixels of
   where it went down, moves it to the next snap point above the nearest,
   or to the lowest after the highest, if `tap` is
   `TAP_NEXT_SNAP_POINT`: with snap points at 0 and 1, a tap flips it.
   With a `deceleration_rate`, a value released while it moves keeps
   moving with the speed it had over the last 100 milliseconds, slowing
   down exponentially, until it is slower than 0.02 logical pixels per
   millisecond or reaches 0 or 1, where it stops. With snap points too,
   it settles instead on the snap point nearest where it would have
   stopped. A value released after holding still does not move on.
3. **Bound layers follow the value.** A binding makes a layer show the
   values in `at_start` at 0 and those in `at_end` at 1, interpolated in
   between, instead of its own values for those properties; its looks are
   shown on top. A binding sets the same properties at both ends, and only
   the properties a look may set. A layer is bound to at most one value:
   a later binding of the same layer replaces an earlier one.
4. **The app is notified of the value.** The display sends a
   `GestureEvent` when a
   gesture begins, each time the value changes, at most once a frame like
   movement, and when it ends, with the final value: the snap point it
   settles on, or where its momentum will stop it, even while it is still
   moving there. The pointer's own events still go to the app as usual.
5. **A wheel moves a value that takes it.** A wheel, or a trackpad's
   scrolling, over a handle with `wheel` moves its value at once, as
   dragging the pointer as far the other way would, so that content
   bound to it scrolls the way the wheel does. Of the handles under the
   pointer that take the wheel along an axis, and that no pointer drags,
   the innermost moves; a wheel turned along both axes can move two
   values. The app receives each move as a gesture that begins and ends at
   once, and the moves not yet reported as one such gesture.
6. **The app can set the value, but not under the finger.** Each
   `SetGestureValue` replaces the value and the bindings, and the value
   moves to the new one with the transition, at once without one, unless
   a gesture is in progress on the handle, which keeps its value. A value
   the same as before keeps moving as it was, so an app that sends back
   where a fling will stop does not stop it.
7. **Removing the handle removes its gesture value**, and the layers it
   bound show their own values again.
8. **A rubber band lets the value beyond its ends.** With `rubber_band`,
   a length `d`, a pointer that drags the value `x` logical pixels
   beyond 0 or 1 moves it `(1 - 1 / (0.55 * x / d + 1)) * d` beyond:
   as far as the pointer at first, ever less, and never further than
   `d`. Bound layers show a value beyond 0 or 1 by extending the line
   between `at_start` and `at_end`, so scrolled content moves past its
   end. Released beyond an end, the value returns to it as a critically
   damped spring: its distance from the end after `t` milliseconds,
   starting `x0` from it at speed `v0`, is
   `(x0 + (v0 + w * x0) * t) * e^(-w * t)`, with `w` = 0.015 per
   millisecond. A value whose momentum carries it into an end goes on
   beyond it as that spring, with the speed it arrived with, limited so
   that it goes no further than `d`. A value caught while it returns
   stays under the pointer. This holds for a value without snap points;
   one with snap points still stretches, and settles on a snap point
   with the transition. The app never receives a value outside 0 to 1: it
   receives where the value will rest. A wheel does not pull a value beyond
   its ends.

### Design notes

- **This is step 2 of direct manipulation** (see
  [direct-manipulation.md](direct-manipulation.md)), and its smallest
  useful part: clamping and linear bindings, enough for a slider. Step 3
  added relative values, snap points, and taps, for a toggle, and step 4
  momentum and the wheel, for a scroll view. Step 5 added rubber
  banding, with one field (design decision 23).
- **The transition is a curve, not a spring.** A duration and an easing,
  as everywhere else in the protocol, are enough for a toggle. The one
  spring is the rubber band's, which must keep the speed of a fling; the
  app cannot ask for it elsewhere yet.
- **Bindings replace values rather than add to them.** It is the simplest
  rule to state and implement, and it leaves no question of how a bound
  transform combines with the layer's own. A layer that needs both a
  transform of its own and a bound one can be wrapped in another layer.
- **The value is absolute.** The pointer's position sets the value, rather
  than its movement changing it, so that a press on a slider's track moves
  the knob there. A value can be relative instead (`relative`), moving
  with the pointer from where it is, as a toggle and a scroll view need.
- **Bindings use the properties of looks**, which can all be interpolated
  without restriction. A slider's fill is a layer as wide as the whole
  track, bound to a horizontal scale anchored at its left edge.

## Validation

The display treats everything it receives as untrusted (philosophy,
principle 6). If any operation in a transaction is invalid, the display rejects
the whole transaction and leaves its state unchanged.

The following are invalid:

- A floating-point value that is NaN, infinite, or above 1,000,000 in
  magnitude
- A negative width or height
- An opacity or alpha outside the range 0 to 1, or a red, green, or blue
  component outside the range 0 to 16
- An easing curve with x1 or x2 outside the range 0 to 1
- A `SetLayer` with ID 0, or one that would create a layer when the display
  already holds 50,000
- A children list that names a layer that does not exist, names the same
  layer twice, or would make a layer its own ancestor, or that is set on a
  layer with more than 256 ancestors
- Removing a layer that does not exist
- Selecting a root layer that does not exist
- Animating a layer that does not exist, an `Animate` whose `to` contains no
  properties, or an `Animate` whose `to` or `from` contains text,
  `backface_visible`, `blend_mode`, `background_image`,
  `pointer_transparent`, or `clips_children`
- Setting looks on a layer that does not exist, or a look whose
  properties include anything other than `opacity`, `background_color`,
  `text_color`, `transform`, and `shadow`
- A `SetGestureValue` on a layer that does not exist, whose `start` and
  `end` are equal, whose `value` or a snap point is outside 0 to 1, whose
  `deceleration_rate` is neither 0 nor from 0.9 to below 1, whose
  `rubber_band` is negative, with more
  than 16 snap points or bindings, or with a binding of a layer that does not exist, whose ends
  set different properties, or that sets a property a look may not set
- A negative `child_perspective` or `corner_radius`
- A shadow radius outside 0 to 1000, a light strength (diffuse, ambient, or
  specular) outside 0 to 10, a light shininess outside 1 to 1000, or a
  highlight brightness outside 1 to 16
- An `Animate` of `child_light` whose start or target is no light
- A gradient with more than 8 stops, stops but no shape, a stop position
  outside 0 to 1 or below the one before it, or a negative radius
- An `Animate` of `background_gradient` whose start or target is no
  gradient, or whose start and target differ in shape or number of stops
- An `Animate` with a keyframe that does not set exactly the properties of
  `to`, keyframe offsets that do not increase strictly between 0 and 1,
  exclusive, or a number of `keyframe_easings` other than zero or one more
  than the keyframes. A keyframe of `child_light`, `background_gradient`, or
  `subtree_effect` must also follow the rules for animating that property
- An `Animate` whose `to` or `from` contains `blend_mode` or
  `background_image`
- An image path that does not start with a single `/`, is longer than 2048
  bytes, or contains anything other than printable ASCII without spaces and
  backslashes
- A lens strength outside 0 to 0.9, or a lens radius outside 0 to 1
- An `Animate` of `subtree_effect` whose start or target is no effect, or
  whose start and target differ in kind
- Text content longer than 4096 bytes
- A font family name longer than 64 bytes or containing anything other than
  ASCII letters, digits, spaces, and hyphens
- A font size below 0 or above 1024, or a font weight above 1000

An operation of a kind the display does not recognize is not invalid: the
display ignores it, and likewise an envelope whose body it does not recognize.
An alignment or blend mode value the display does not recognize is treated
as the default.
This lets an app built against a newer protocol version still drive an older
display, at the cost of features the display does not have.

## Input

The display reports three things to the app.

**`Viewport`** is the size of the drawing area in logical pixels. The display
sends it as the first message on every connection, so the app can lay out
its first transaction for the right size, and again whenever the size
changes.

**`PointerEvent`** reports a pointer going down, going up, being cancelled,
moving, or leaving the drawing area, with its position and the layer under
it. Once a pointer goes down, the display reports its movement and the
matching up or cancel even if the pointer has left the drawing area. A
`pointer_id` distinguishes simultaneous touches.

**`GestureEvent`** reports a gesture value that a pointer changed (see
[Gesture values](#gesture-values)): when its gesture began, each change,
and when it ended, with the handle, the value, and `span`, the length of
the value's track in logical pixels when the display computed the value.
The app may replace the track at any time, as a scroll view does when
its content grows or shrinks, and an event that was already on its way
still measures the old one: `value * span`, how far the value is from
its start, is what the app can rely on.

Movement is reported while a pointer is down, for dragging, and while it is
not, for hovering with a mouse or a pen. A pointer that is not down and
leaves the drawing area is reported once with `PHASE_LEAVE`, so the app can
end a hover effect.

### Movement is coalesced

A mouse reports movement far more often than a screen shows frames, and each
report crosses the network. So the display sends at most one movement per
pointer for each frame it shows, carrying the latest position, and it may
skip movements while earlier messages are still queued. The app
sees where the pointer is now, not every point along the way. Presses are
never coalesced, and are never reordered with movement: any movement that
happened before a down, up, or cancel is reported before it.

The app responds to movement after a round trip, so a hover effect lags the
pointer by the network latency. An app hides most of the lag by animating
toward each new position over a short time instead of jumping to it; the
display then moves smoothly between the positions it reports. A layer's
hover and pressed looks ([Looks](#looks)) are shown by the display itself,
with no lag, and a layer bound to a gesture value
([Gesture values](#gesture-values)) follows the pointer exactly; effects
that neither can express still lag (see
[direct-manipulation.md](direct-manipulation.md)).

### Hit testing happens on the display

Each pointer event carries `layer_id`, the topmost layer under the pointer as
displayed at that moment. The display does the hit test because only it knows
where an animating layer actually is on screen; the app knows only the target
values.

The rules follow drawing: only the root and its descendants are considered,
later children are above earlier ones, and a subtree whose accumulated opacity
is 0 is skipped. The point is mapped back through each layer's transform and
perspective onto the layer's own plane, so a tilted layer is hit exactly where
it appears; a layer seen exactly edge-on, or one hiding its back, is not hit,
nor is a layer that is `pointer_transparent`, though its children can be.
A frame contains a point on its left or top edge but not on its right or
bottom edge, and not in the parts that rounded corners cut off. The
background color does not matter, so a fully transparent layer can be hit,
and a layer can be hit outside its parent's frame unless an ancestor clips
it there with `clips_children`. A subtree effect changes none of this: presses hit the layers
where they are without it, unless it hides its whole subtree.

The app receives the deepest layer and decides which of its ancestors should
handle the event, for example the button that contains a label.

### The app validates input

The trust boundary runs both ways (philosophy, principle 6). The app must
treat everything from the display as untrusted: positions can be non-finite,
and `layer_id` can name a layer that was just removed or never existed.

## Not yet in the protocol

The following are deliberately left out of this first version:

- Borders, per-corner radii,
  cast shadows, point lights, and colored lights
- Subtree effects other than the lens, such as blur
- Conic gradients, gradients on text, and blend modes other than add
- Images other than backgrounds, video, notification to the app when an
  image loads, custom drawing (see [open-questions.md](open-questions.md)),
  and multi-line or rich text
- Text measurement reported to the app, and font files sent by the app
- Notification to the app when an animation finishes
- Rubber banding at the ends of a scroll, keyboard input, and pixel
  density
