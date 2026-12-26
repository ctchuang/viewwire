# Offscreen subtrees and subtree effects

**Status:** Lens implemented; blur planned\
**Date:** 2026-12-20

This document specifies how a layer can have its subtree rendered into an
offscreen texture first, and then drawn with an effect, such as a convex
glass lens that magnifies an icon. Rendering a group to a texture and
compositing the texture is a common technique in 3D UI; this design brings
it into the layer model while keeping the protocol declarative.
[Design decision 6](design-decisions.md) records the decision; this
document holds the details.

## Motivation

- **Effects that need the pixels of a group.** A glass dome over an app
  icon distorts what is under it. A frosted panel blurs it. Neither can be
  drawn layer by layer: both read the finished image of a group of layers.
- **Group opacity.** The protocol multiplies opacity down the tree, so
  overlapping translucent children show through each other (see
  [protocol.md](protocol.md)). Fading a group as one image needs the same
  mechanism.
- **Without code from the app.** Apps must not send shaders: they would be
  a security risk, would tie the protocol to one shading language, and
  would make every native display implement arbitrary code. A fixed list of
  effects with bounded parameters keeps every display able to draw every
  app, the same way gradients and shadows do.

## Concept

A layer with a **subtree effect** is drawn in two steps:

1. Its own content and all its descendants are rendered into an offscreen
   texture, in the layer's own 2D coordinates.
2. The texture is drawn where the subtree would have been, through the
   effect.

The effect sees only the layer's subtree, never what other layers drew
before it. Its result depends on the tree alone, not on drawing order or on
what happens to be behind the layer.

### The glass icon

The effect distorts the layer's own content as well as its descendants, so
the face, which holds the icon's background and symbol, carries the lens
itself. A reflection on the glass surface must not be distorted, so it is a
sibling drawn after the face:

```
icon                      the icon's frame and corner radius
├── face                  the icon's background and symbol; subtree
│                         effect: lens
├── rim                   radial gradient: lighter toward the edge, where
│                         glass reflects more
├── caustic               radial gradient, additive: the light the dome
│                         focuses, on the far side from the highlight
├── dome                  radial gradient: a small, sharp reflection of the
│                         light, darker at the far rim
└── shine                 linear gradient band, additive, animated
                          across every 30 seconds
```

Without a mouse over the icon, the reflection and the focused light are
clear, so only the rim and the passing band show. When a mouse hovers over
the icon, the app shines a light on the glass from the pointer. The light
comes in from the pointer's side of the icon's center, at a lower angle the
further the pointer is from it. The app moves the dome's reflection to
where a dome would reflect that light, and the focused light to the
opposite side. The lighting following the pointer shows that the glass is
a curved surface rather than part of a static picture.

## Protocol

`LayerProperties` has:

```proto
// Draws the layer and its descendants as one image, through an effect.
SubtreeEffect subtree_effect = 14;

message SubtreeEffect {
  oneof kind {
    LensEffect lens = 1;
    // Planned: BlurEffect blur = 2;
  }
}
```

A `SubtreeEffect` with no kind removes the effect. The schema and
[protocol.md](protocol.md#subtree-effects) are the reference; this section
explains them.

### Rules

1. **What is rendered.** The layer's own content (shadow excluded, see
   below) with normal blending, since the layer's blend mode applies to
   the image, and its descendants, with their transforms, opacity, lights,
   gradients, and blend modes as they would be drawn without the effect.
2. **Flattening.** The subtree becomes one flat image in the layer's plane.
   Descendants keep their 3D transforms, projected by the layer's
   `child_perspective` as usual, but they no longer interleave in depth
   with layers outside the subtree: the image is then transformed with the
   layer, as one quad.
3. **Clipping.** The image is clipped to the layer's frame and corner
   radius. A descendant reaching outside the layer is clipped there.
4. **Compositing.** The image is drawn with the layer's transform, its
   opacity applied once to the whole image (group opacity), and its blend
   mode. Inside the subtree, descendants' opacities multiply down from the
   layer as usual, starting from 1.
5. **Shadow.** The layer's own shadow is drawn outside the image, as
   without an effect, so that it is not clipped away.
6. **Animation.** Effect parameters animate between effects of the same
   kind. Changing the kind, or setting or clearing the effect, takes
   effect at once.
7. **Hit testing** is unchanged: presses hit the undistorted, unclipped
   layers. An effect that moves content far, such as a strong lens, makes
   what the user sees and what a press hits differ near the rim; apps
   should keep such distortions small on pressable content.
8. **Hidden whole.** A layer with an effect that has no area, or faces away
   and hides its back, hides its whole subtree, which then cannot be hit
   either: what cannot be seen cannot be pressed.

### Effects

#### Lens

A convex lens over the layer: it magnifies toward the center and
compresses toward the rim, like a glass dome.

| Field | Type | Default | Meaning |
|---|---|---|---|
| `strength` | float, 0 to 0.9 | 0 | Magnification: 1 / (1 - strength) at the center |
| `radius_x`, `radius_y` | float, fractions of the frame, 0 to 1 | 0.5 | The lens's extent, an ellipse around the center |

At a point whose offset from the center is `d`, with `r` its length in
units of the ellipse's radii, the lens shows the image at:

```
d * (1 - strength * (1 - r * r))    for r < 1
d                                   for r >= 1
```

The mapping is continuous at the rim, so the lens has no visible edge of
its own: its shape comes from the layers drawn over it.

#### Blur (planned)

A Gaussian blur of the image, for frosted glass.

| Field | Type | Default | Meaning |
|---|---|---|---|
| `radius` | float, logical pixels, 0 to 100 | 0 | The standard deviation is half the radius, as for shadows |

The image is extended past the frame by the blur's reach before it is
clipped, so that edges fade instead of darkening.

## Rendering

### Draw commands

The display core describes an offscreen subtree in the draw list as a
nested range:

- `BeginOffscreen`: the frame size, and the most logical pixels on screen
  that one unit of the layer covers.
- The subtree's draw commands, in the layer's own coordinates. The layer's
  shadow comes before `BeginOffscreen`, in the enclosing image.
- `EndOffscreen`: the quad to draw the image on (the layer's transform and
  corner radius in the enclosing image), its opacity and blend mode, and
  the effect.

Ranges nest when an effect layer has an effect layer below it. Hit testing
walks the same tree with the real screen transforms, so it ignores the
ranges. For tests and tools, `DrawCommand::flatten_offscreen` places the
contents of each range where its image goes.

The shared frame builder of the web display turns the ranges into render
passes, ordered so that each image's pass comes before the pass that draws
it, and puts every vertex in the clip space of its own pass. A renderer then
draws each pass in one go, into a texture kept between frames, or onto the
screen last.

### Texture size

The texture has as many pixels as the layer covers on screen at most, so
that the image is as sharp as without the effect: the frame size, times
the device pixel ratio, times the largest scale along the edges of the
layer on screen, capped at 4096 in each direction. Text inside is
rasterized at that scale.

### The web display

- **WebGPU:** each image is a render pass into a texture of the canvas's
  format, so the same pipelines draw into it, and HDR colors survive.
- **WebGL 2:** each image is a framebuffer with an 8-bit texture, whose
  first row is at the bottom, so the shader flips v when it samples it.
- Both use ports of the same shader: the image is one more kind of quad,
  which samples its texture through the lens and is clipped to the frame's
  rounded corners.
- A blur, when implemented, is two more passes over the texture, horizontal
  and vertical.

### Cost

An effect layer costs a texture as large as its area on screen, a pass
switch, and one more draw of its area. Tens of icon-sized effects per frame
are cheap on any GPU; screen-sized blurs are not. The protocol does not
limit the number of effect layers; a display that runs out of texture memory
may draw a subtree without its effect, and log it.

### Later optimization

A subtree that did not change since the last frame, and is not animating,
can reuse its texture: only the composite is drawn again. A rotating glass
icon then costs one quad per frame.

## Alternatives considered

| Alternative | Why not |
|---|---|
| Backdrop effects: a layer distorts whatever was drawn before it | The result depends on drawing order and on unrelated layers behind it, such as particles drifting past; harder to predict and to test |
| Shaders sent by the app | Security, portability across displays, and protocol stability |
| Effects on a layer's own content only | Cannot distort the children, which is what a lens is for |
| Fake the lens by scaling the icon's symbol | Works today for one icon, but not for content the app does not control, and shows no rim distortion |

## Open points

- **Group opacity without an effect.** The same mechanism can fade a group
  as one image. It could be an effect with no parameters, or a separate
  property.
- **Hit testing through a lens.** Mapping presses through the effect would
  make what the user sees and what they press agree; it needs the inverse
  mapping in the display core.
- **More effects.** Saturation, tint, and a displacement map from a
  gradient are candidates; each is added only with a use for it.
- **Native displays.** Metal render targets fit this design directly.
