# Widgets, layers, and the scene graph

**Status:** Draft; describes what is implemented, with open points at the end\
**Date:** 2026-12-21

This document is the overview of how a ViewWire UI is built and drawn: what
the scene graph (i.e., tree of layers) is, how the app changes it, how the
display renders and hit-tests it, and how widgets sit on top of it. The
details live elsewhere, and this document links to them:

- [protocol.md](protocol.md): every layer property and message, exactly.
- [widgets.md](widgets.md): the widget design, layout, and input.
- [offscreen-subtrees.md](offscreen-subtrees.md): subtree effects such as
  the glass lens.

## Three levels

A UI exists at three levels. Each level is built from the one below it,
and only the lowest one crosses the network.

```mermaid
flowchart LR
    subgraph app["App"]
        direction TB
        widgets["Widgets<br/>rows, labels, buttons, icons"]
        proxy["SceneProxy<br/>stands in for the scene graph:<br/>its structure, and changes to send"]
        widgets -- "each owns a root layer" --> proxy
    end
    subgraph display["Display"]
        direction TB
        scene["Scene<br/>the scene graph, validated,<br/>with running animations"]
        renderer["Renderer<br/>WebGPU or WebGL 2"]
        scene -- "draw commands" --> renderer
    end
    proxy -- "transactions" --> scene
    scene -- "pointer events" --> proxy
```

| Level | Where | Knows about | Code |
|---|---|---|---|
| Widgets | App | Layout, input routing, messages, which layers form one control | The widgets of the TypeScript package `viewwire`, in `ts/src/widgets` |
| Layers | App and display | Rectangles in a tree with properties and animations | `SceneProxy`, in TypeScript in `viewwire` and in Rust in `viewwire_sdk`; `viewwire_display::Scene` |
| Draw commands | Display only | Quads in 3D, fills, gradients, text, offscreen images | `viewwire_display::DrawCommand`, `viewwire-web` |

The display knows only layers. It has no idea which layers form a button,
which app made them, or how they were laid out. So a new widget, a new
layout, or an app running inside another app never needs a new display.

In the other direction, the app knows nothing about draw commands. They
are not part of the protocol: they are the interface between this display's
core and its renderer, and another display, such as a native one, may render
the same layers in any way that produces the same pixels. The protocol
defines only layers, properties, animations, and input.

The layer level exists on the app's side in two languages. Apps are
written in TypeScript, with the package `viewwire`, which has the
widgets and, beneath them, `SceneProxy` and `SceneGraphApp`
([Drawing with layers](sdk.md#drawing-with-layers)). The Rust crate
`viewwire-sdk` has the layer level only, the same `SceneProxy` and
`SceneGraphApp`, with `Embedded` and `RemoteApp`, which run apps inside
an app: WireOS's launcher service is written with it. Widgets are in
TypeScript only.

## The scene graph

### Layers

A **layer** is a rectangle in a tree. The app chooses its ID, a non-zero
32-bit number; `SceneProxy` assigns them so they never collide.

Its properties fall into a few groups (the full table is in
[protocol.md](protocol.md#layers)):

| Group | Properties | Applies to |
|---|---|---|
| Geometry | `frame`, `transform` | The layer and its whole subtree |
| Own content | `background_color`, `background_gradient`, `background_image`, `text`, `text_color`, `corner_radius`, `shadow`, `blend_mode`, `backface_visible` | The layer alone; children are not affected |
| For the children | `child_perspective`, `child_light` | The descendants, not the layer itself |
| Group | `opacity` (multiplied down), `subtree_effect` | The layer and its subtree |
| Input | `pointer_transparent` | The layer alone; children are still hit |
| Clipping | `clips_children` | The descendants, drawn and hit only inside the frame |

A layer's content is drawn in this order: shadow, background color,
background image, gradient, text. Then its children are drawn on top of it.

### The tree

- Each layer has an ordered list of **children**, back to front: the
  first child is drawn first, at the bottom, and the last on top. A layer
  has at most one parent.
- The order is the order of that list, and only of the list. It is not
  the order in which the children were created or attached, and there is
  no z-index property. The app sends a parent's whole list whenever it
  changes (`SetLayer.children`, or `SceneProxy::set_children`), so
  bringing a layer to the front means sending the list again with that
  layer last.
  Widgets work the same way: `set_children` of a widget lists its
  children in drawing order.
- One layer is the **root**. Only the root and its descendants are drawn
  and can be hit. Other layers exist and can be attached later.
- A child's **frame** is in its parent's coordinates: logical pixels, the
  origin at the parent's top-left corner, y pointing down.
- A layer is not clipped by its parent: a child can draw, and be hit,
  outside its parent's frame, unless an ancestor sets `clips_children`.
  A subtree effect clips what is drawn to its layer's frame, but not
  what is hit.

### Coordinate spaces in 3D

`transform` moves, turns, and scales a layer and everything under it, on
top of its frame, about an anchor (its center by default).
`child_perspective` on a parent gives all its children one vanishing
point. Transforms multiply down the tree, and nothing is flattened: the two
faces of a card turn with the card.

There is no depth buffer. Layers are drawn in tree order, so the app keeps
children ordered back to front, as the cards demo does when a card turns.

## Changing the scene graph

### Transactions

The app never sends a single change. During one call into the app, such as
handling one press, `SceneProxy` collects every change into one
**transaction**: create or update a layer (`SetLayer`), remove one, set the
root, or start an animation. The display applies a transaction atomically,
so it never shows a half-updated UI.

`SceneProxy` is the app-side proxy of the display's scene graph, but it
records only the structure of the tree: which layers exist, and their
parents and children, not their property values. The app can therefore
tell, for example, which widget a hit layer belongs to, without asking the
display.

`SetLayer` sends only the properties that changed. A property that is never
set keeps its default.

### Animations run on the display

An animation is declared once: the layer, the target values, a duration,
an easing curve, and optionally keyframes, a delay, and repeats. The display
plays it against its own clock, every frame, with no further messages from
the app.

Each animated property therefore has two values:

- The **model value**: the value the animation ends at. The layer takes it
  the moment the transaction is applied. It is what the app last sent.
- The **presentation value**: what is on screen right now, between the
  start and the end. Only the display knows it.

A new animation of a property starts from its presentation value, so an
interrupted animation continues smoothly. This is why hit testing must
happen on the display: only the display knows where a moving layer is.

## Drawing

### The frame loop

The display draws a frame only when something changed: a transaction
arrived, an animation is running, the window was resized, or an image
finished downloading. In pseudo code, the web display's frame, run on every
screen refresh, is:

```
on every screen refresh:
    if nothing changed and nothing is animating:
        return                                  # the last frame stays
    now = display clock
    commands = scene.draw(now)                  # display core, no GPU
    renderer.render(commands)                   # WebGPU or WebGL 2
    animating = some visible layer is still animating at now
```

### From layers to draw commands

`scene.draw` walks the tree depth-first, from the root, parents before
children, children in list order. Each layer's values are taken as
displayed at `now`, so a running animation is just a value that depends on
the time:

```
draw(layer, inherited):
    opacity = inherited.opacity * layer.opacity(now)
    if opacity == 0:
        return                                  # skips the whole subtree

    # Geometry: where the layer's rectangle is on screen.
    local     = translate(layer.frame(now).origin) * layer.transform(now)
    to_screen = inherited.to_screen * local
    light     = inherited.light                 # from the nearest ancestor

    # Own content, back to front, unless it faces away and hides its back.
    emit Shadow   (to_screen, layer.shadow,           opacity)

    if layer.subtree_effect:                    # the shadow stays outside
        emit BeginOffscreen(size of frame)      # draw into an image instead
        to_screen = identity                    # in the layer's own space
        opacity   = 1                           # applied to the image later

    emit Fill     (to_screen, layer.background_color, opacity, light)
    emit Image    (to_screen, layer.background_image, opacity, light)
    emit Gradient (to_screen, layer.background_gradient, opacity, light)
    emit Text     (to_screen, layer.text, layer.text_color, opacity, light)

    # Children, on top, in list order.
    for child in layer.children:
        draw(child, {
            to_screen: to_screen * perspective(layer.child_perspective),
            opacity:   opacity,
            light:     layer.child_light or light,
        })

    if layer.subtree_effect:
        emit EndOffscreen(effect, the layer's quad on screen, its opacity)
```

Commands with nothing to show, such as a fully transparent background, are
not emitted. Each command carries a **quad**: the layer's rectangle and
corner radius with the full matrix that maps it to the screen. The renderer
needs nothing else, and knows nothing about layers.

For example, this small tree, with each layer's children from left to
right in drawing order:

```mermaid
flowchart TD
    root["root<br/>background: dark blue"]
    card["card<br/>background: white, shadow<br/>transform: rotate_y 30°"]
    badge["badge<br/>background: red, opacity 0.5"]
    title["title<br/>text: #quot;Hello#quot;"]
    root --> card
    root --> badge
    card --> title
```

becomes this list, drawn in order, each item over the ones before it:

```
1. Fill      root   dark blue
2. Shadow    card   under the turned card
3. Fill      card   white, turned 30°
4. Text      title  "Hello", turned 30° with its parent
5. Fill      badge  red at half opacity, on top of everything
```

The title turns because its matrix includes the card's; the badge is on top
because it is the root's last child.

### Offscreen images for subtree effects

Most layers are drawn straight onto the screen. A layer with a
`subtree_effect` is the exception: the walk emits `BeginOffscreen`, then
the layer's own content and its whole subtree, then `EndOffscreen` with the
effect. The renderer turns this into render passes:

1. Draw the subtree into an offscreen texture the size of the layer's
   frame, in the layer's own coordinates.
2. Draw the texture onto the screen as one quad, with the layer's
   transform and opacity, through the effect. The lens, for example,
   samples the texture closer to the center the nearer to the center a
   pixel is, which magnifies it.

The effect sees only that subtree, never what was drawn behind the layer.
So the launcher's glass magnifies the icon's own face, but cannot bend the
photo behind the icon. See [offscreen-subtrees.md](offscreen-subtrees.md).

## Input: from a press to a widget

A press goes through two steps, one on each side.

1. **The display hit-tests.** It finds the topmost layer under the pointer,
   as displayed at that moment, with animations and 3D transforms applied:
   the pointer is mapped back onto each layer's plane. A layer is hit
   anywhere within its frame and rounded corners, whether or not it draws
   anything there, unless it is `pointer_transparent`, faces away while
   hiding its back, or is inside a subtree whose opacity is 0. The display
   sends the layer's ID with the position.
2. **The app routes.** It finds the widget that owns the hit layer: the
   nearest widget whose root layer contains it. The press is offered to
   that widget, then to its ancestors, until one captures the pointer.
   From then on, that widget alone receives the pointer's movements and
   release. The widget also learns which of its own layers was hit.

Positions reach a widget in its own coordinates, translated through
frames only, not through transforms: a widget turned in 3D receives
positions as if it were not. Subtree effects do not change hit testing
either: presses hit the layers where they are, not where a lens shows
them.

Since the hit layer can be any layer inside a widget, a widget never needs
an extra layer just to receive presses. It needs one only for a hit area
that differs from what it draws, such as a touch target larger than a
small icon.

## Widgets on top of layers

### A widget owns a root layer

Every widget owns exactly one **root layer**. Under it, a widget either
draws with layers of its own, as an icon does, or has child widgets, whose
root layers become the children of its root layer, as a row's do. So the
widget tree is part of the scene graph, and any widget, a row included, can
be moved, faded, or turned in 3D as a group.

Each property of a widget's root layer has one owner:

| Property | Owned by |
|---|---|
| `frame` | Layout: the parent widget places its children |
| Children | The widget tree, or the widget's own drawing layers |
| `text`, `text_color` | Widgets that show text, such as `Label` |
| Everything else | The widget's **style**, set or animated by the app |

Layout changes only frames. Transform and opacity do not affect layout,
so an app can animate them freely, as the cards do.

### Apps inside apps

An app can run inside another app's layer, the slot, with `Embedded`,
in Rust's `viewwire-sdk`. The embedded app gets its own root, which
becomes the slot's only child, and sees the slot's size as its viewport.
All apps share one `SceneProxy`, so the display still sees one app and
one scene graph
([design decision 2](design-decisions.md#2-apps-run-inside-other-apps-on-the-app-side)).
With `RemoteApp`, the embedded app runs in its own process, which
is how WireOS's launcher service shows every app. There is no widget for
it: the host places the slot with layers.

### Escape hatches

A widget is written with layers: `mount` creates its drawing layers
through `SceneProxy`. An app that needs an effect no widget offers puts its
own layers in a `Layers` widget. Both are meant to be rare: apps are written
with widgets.

## Example: a launcher icon

One icon of WireOS's launcher app, with the widget that owns it, and each layer's
children from left to right in drawing order:

```mermaid
flowchart TD
    subgraph icon["Icon widget"]
        direction TB
        root["root layer<br/>frame set by the home screen's layout"]
        tile["tile<br/>opacity; scaled when the icon wobbles"]
        label["label<br/>the app's name"]
        face["face<br/>the app's color and symbol<br/>subtree effect: lens"]
        rim["rim<br/>gradient: the glass's edge"]
        caustic["caustic<br/>gradient, additive:<br/>light focused by the dome"]
        dome["dome<br/>gradient: the reflection<br/>of the pointer's light"]
        shine["shine<br/>gradient band, additive,<br/>sweeping every 30 s"]
        root --> tile
        root --> label
        tile --> face
        tile --> rim
        tile --> caustic
        tile --> dome
        tile --> shine
    end
```

- **Drawing.** The face is drawn into an offscreen texture and shown
  through the lens. The rim, caustic, dome, and shine are drawn on top
  of it, straight onto the screen, undistorted, as reflections on glass
  are.
- **A press** anywhere on the tile or the label hits one of these layers.
  The app maps it to the `Icon` widget, which captures the pointer, dims
  the tile, and on release sends the message that opens the app.
- **Hover.** As the mouse moves over the icon, the widget animates the
  dome's and the caustic's gradients toward the pointer over 120 ms, so
  the light glides between reports. The display runs the animations.
- **Layout** placed the root layer; nothing else in the icon moves when the
  home screen is laid out again.

## Open points

- **Which widgets let presses through by default.** A layer is hit
  whether or not it draws anything, so a container that covers others
  intercepts their presses unless it is `pointer_transparent`. Today each
  widget sets it explicitly. Whether to derive a default from what a widget
  does (handles input, shows a surface such as glass, or only arranges or
  decorates) is undecided.
- **Animated layout.** Layout widgets slide their children to new
  frames, and let them enter and leave on item layers of their own
  ([design decision 20](design-decisions.md#20-a-layout-widget-owns-its-childrens-frames-and-animates-them)).
  A widget that places layers of its own inside its root layer keeps
  them in sync with a frame that animates by setting their frames with
  `cx.setFrame` in `place`. What a gesture value moves cannot follow: a
  slider's track and knob are placed at once, so a slider whose width
  animates draws at its new width from the start. So does an embedded
  app, which is told its new viewport at once.
- **Positions through transforms.** Widgets receive positions translated
  through frames only. A widget turned in 3D that needs to know where on
  itself a press landed has to map the position itself.
- **Effects that see behind a layer**, such as glass that bends the
  background, need what was drawn before the layer, unlike subtree
  effects. They are in [TODO.md](../TODO.md) at low priority.
