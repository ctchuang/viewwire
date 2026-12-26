# Widgets

**Status:** Accepted; implemented, now in TypeScript\
**Date:** 2026-12-21

This document is the design of the widgets: the objects an app builds
its UI from. It sets out what a widget is, the basic widgets and how
they fit together, how widgets are laid out and receive input, how views
describe them, and what was left out of the toolkits this design learns
from.

The widgets are in the TypeScript package `viewwire`, in [`ts/`](../ts)
([WireOS's design decision 11](https://github.com/wireos-dev/wireos/blob/main/docs/design-decisions.md#11-widgets-and-everything-above-them-are-written-in-typescript)).
They were first written in Rust, in `viewwire-sdk`, and this design was
made for those; the Rust widgets are removed, and the design is
unchanged. This document gives the concepts and the rationale. To write
an app, read [The SDK: writing an app](sdk.md), which has the code; for
each widget and its options, the
[widget reference](widget-reference.md).

## Goals

- **Apps are written with widgets.** An app works with labels, buttons,
  rows, and lists, not with layers. Making layers directly is for writing
  a new widget, or for the rare effect that no widget offers: the aim is
  that 99% of app code never names a layer.
- **The display knows only layers.** Widgets live entirely on the app side,
  like embedded apps
  ([design decision 2](design-decisions.md#2-apps-run-inside-other-apps-on-the-app-side)).
  The protocol gains nothing, a widget's layers reach the display as
  ordinary layers, and a new widget never needs a new display.
- **Nothing a layer can do is lost.** Everything the demos draw today, 3D
  cards under perspective and light, glass icons, particles, can be built
  from widgets, and animates on the display as before.
- **Few concepts.** A small set that composes, rather than a large toolkit
  ported from another platform.

## What this design learns from

Android Views, UIKit, Jetpack Compose, SwiftUI, and Flutter differ in
style, but agree on most of what matters. This design keeps what they
agree on, and leaves out what serves needs ViewWire does not have.

### Kept

| Idea | Where it comes from | Here |
|---|---|---|
| One base type for everything on screen | `View`, `UIView`, Flutter's `Widget` | `Widget`; every widget has a frame, a style, and children |
| Composing widgets from smaller ones, not subclassing | Compose, SwiftUI, Flutter | A button is a stack with a label and press behavior |
| One layout pass: constraints go down, sizes come up, the parent places | Compose, Flutter; Android's measure and layout | `measure` and `place` (see [Layout](#layout)) |
| Layout owns the frame; transform and opacity do not affect layout | `UIView.transform`, Compose's `graphicsLayer` | The app animates a widget's transform freely without fighting its layout |
| A pointer stays with the widget it pressed; an ancestor may take it over | UIKit touch delivery, Android's `onInterceptTouchEvent` | Capture and interception (see [Input](#input)) |
| Behavior shared without inheritance | `UIControl`, Compose's `clickable` modifier | `Press`, used by every widget that can be tapped |
| An app as `update` and `view`, with messages as plain values | Elm, [iced](https://github.com/iced-rs/iced) | `App` (see [Views](#views)) |
| An ephemeral tree of views, diffed against the previous one to update a retained tree of widgets | [Xilem](https://github.com/linebender/xilem); React's reconciliation; SwiftUI over UIKit | `View`, reconciled with `Widgets` (see [Views](#views)) |
| Lists that create rows only as they scroll into view | `RecyclerView`, `LazyColumn`, `UITableView` | Planned with scrolling, since layer count is a scaling dimension |

### Left out

| Idea | Why not here |
|---|---|
| Constraint solvers (Auto Layout, `ConstraintLayout`) | Powerful, but costly and hard to predict; rows, columns, grids, and stacks cover nearly every screen. |
| Controllers and lifecycles (`Activity`, `Fragment`, `UIViewController`) | The app is the controller. Apps inside apps already exist as `Embedded`. |
| Layout files and resource systems (XML, storyboards) | Layouts are code; resources such as images are served over HTTP. |
| Data binding and observable state (`LiveData`, `@State`), and compiler plugins that track it (Compose) | They need machinery to track state, which conflicts with keeping the core plain and portable (principle 8). A view is built from the app's state as a whole instead. |
| Callbacks for events (`setOnClickListener`, `onClick = {}`) | A closure that mutates the app's state from inside a widget hides where the state changes; in Rust, which the widgets were first written in, it also fights the borrow checker. Widgets send messages instead (see [Messages](#messages)), as in Elm. |
| Themes, for now | Styles are values passed in. Themes can come once there are enough widgets to share one. |

## Concept

### The widget tree

An app's widgets form a tree, held by a `Widgets<Msg>`, where `Msg` is
the app's message type. As `SceneProxy` holds layers by `LayerId`,
`Widgets` holds widgets by ID, and gives out typed handles, such as a
`WidgetRef<Label>`, so an app that changes its widgets by hand can reach
a widget it made and get back the editor of its own type. An app made of
[views](#views) never holds one.

Every widget owns exactly one **root layer**, and may make more layers
under it for its own drawing. The root layers of a widget's children are
children of its root layer. So the widget tree is a part of the scene
graph, and:

- A child's frame is relative to its parent, like a layer's.
- The layer the display hit belongs to exactly one widget: the nearest one
  whose root layer contains it.
- Any widget, a row included, can be faded, translated, or rotated in 3D
  as a group.

A layout widget therefore costs one layer with no content. The
alternative, layout widgets without layers as in Compose, saves those
layers but requires translating every position and leaves no group to
animate; `GridLayout` stays available as a plain function for code that
places layers itself.

### Style: what every widget has

Every widget has a **style**: the properties of its root layer except
those that others own. The frame belongs to layout, children to the
tree, and text to `Label`. The style holds everything else: background
color, gradient, or image; corner radius; shadow; opacity; transform;
blend mode; back-face visibility; the perspective and light for
children; and a subtree effect.

A view gives a widget its style, and with `animate` a `Transition`: the
style then changes on the display, which runs the animation, exactly as
layers animate. This is how cards turn in 3D and glass icons shine
without the app naming a layer. A property that a later style no longer
names keeps its value. See [Style](sdk.md#style) and
[Animation](sdk.md#animation).

### Sizing

Each widget requests a width and a height, each one of:

- `"fit"`: as large as its content (the default).
- `"fill"`: as large as its parent allows.
- A number: that many logical pixels.

Containers add what only they understand, such as a child's share of the
remaining space in a row: an equal share for each child that fills, or
for each `Spacer`. See
[Sizing, insets, and alignment](sdk.md#sizing-insets-and-alignment).

## The basic widgets

The set covers what the demos and typical screens need. The right-hand
columns name the closest counterparts; the
[widget reference](widget-reference.md) has each widget's options.

| Widget | Does | Android | UIKit | Compose |
|---|---|---|---|---|
| `Stack` | Shows its children on top of each other, aligned within its padding | `FrameLayout` | `UIView` | `Box` |
| `Row`, `Column` | Lays children out horizontally or vertically, with a gap and alignment; children that fill share the remaining space | `LinearLayout` | `UIStackView` | `Row`, `Column` |
| `Grid` | Places children in cells of equal rows and columns, spanning cells | `GridLayout` | | `LazyVerticalGrid`, without laziness |
| `Spacer` | Takes up space in a row or column | `Space` | | `Spacer` |
| `Label` | Shows one line of text | `TextView` | `UILabel` | `Text` |
| `Image` | Shows an image downloaded over HTTP | `ImageView` | `UIImageView` | `Image` |
| `Button` | Shows content and sends a message when tapped | `Button` | `UIButton` | `Button` |
| `Slider` | Chooses a value from 0 to 1 by dragging a knob | `SeekBar` | `UISlider` | `Slider` |
| `Toggle` | A switch that flips when tapped or dragged | `Switch` | `UISwitch` | `Switch` |
| `ScrollView` | Shows part of its child, scrolled by a drag, a fling, or the wheel | `ScrollView` | `UIScrollView` | `verticalScroll` |
| `Particles` | Glowing particles that drift, and burst when the state says so | | | |
| `Layers` | A widget whose layers the app makes itself: the escape hatch | `SurfaceView` | | `AndroidView` |

A plain box needs no widget of its own: any widget has a style, so a
`Stack` with a background and rounded corners is a panel.

Planned, each after what it needs:

| Widget | Needs |
|---|---|
| Lazy lists | The app receiving the scroll offset early enough to send rows (TODO) |
| `TextField` | Keyboard and text input (TODO) |

Running another app inside a widget is not among them: embedding apps
is done at the layer level, in Rust, by WireOS's launcher service, with
`Embedded` and `RemoteApp` (see
[Apps inside apps](scene-graph.md#apps-inside-apps)).

Custom widgets implement the `Widget` interface (see
[The Widget interface](#the-widget-interface)); a custom layout, such as
the cards' cover flow if it were not done with transforms, is a widget
that measures and places its children its own way.

### The apps in widgets

- **Calculator.** A `Column` with a padded, rounded background holds a
  `Stack` for the screen, with a right-aligned `Label`, and a `Grid` of
  round `Button`s. Each button sends its key. The app is a
  [view](#views) of the calculator's state: `update` handles the key, and
  the label's text and the operator buttons' styles follow. No layer is
  named, and no button sees another button's events.
- **Controls.** Also a view: rows of a name, a `Slider`, and a percentage,
  a `Toggle`, and a Reset `Button`, in a `Column` under a swatch. The
  swatch's color and the percentages are computed from the color the
  sliders mix. The sliders' views are animated, so on Reset, when the app
  sets the color itself, the knobs glide back, and so does the swatch's
  color.
- **3D cards.** A `Stack` with perspective and a light for its children
  holds a custom `Card` widget per card, which lays two `Label` faces with
  hidden backs over each other. The cover flow is each card's transform,
  which layout ignores. The app is a view of which card is in front and
  which are flipped: each card's transform animates with `animate`, and
  the cards are `Keyed`, since they are reordered back to front. Tapping
  a card sends a message with its index.
- **Launcher app.** WireOS's home screen is a view of the apps and of
  whether the folder of demos is open, with widgets of its own for the
  glass icons, which light up and wobble under the pointer by
  themselves. It asks the launcher service to open an app; the service,
  written with layers, shows that app in a slot of its own.

## Layout

Layout follows Compose and Flutter:

1. A parent gives each child **constraints**: a minimum and a maximum
   width and height. A maximum may be unbounded, as along a scroll view.
2. The child **measures** itself within them, measuring its own children
   as it needs, and returns its size.
3. The parent **places** each child, which sets the child's frame.

A widget is measured at most once per pass, so a pass is linear in the
number of widgets, regardless of the tree's depth.

Changing a widget's text, sizing, or children marks it, and its
ancestors, as needing layout. The pass runs once at the end of each event
the app handles, so many changes cost one pass. A frame that did not
change sends nothing. The root is constrained to exactly the viewport, so
a viewport change lays out everything again.

The layout widget that places a child owns the child's frame
([design decision 20](design-decisions.md#20-a-layout-widget-owns-its-childrens-frames-and-animates-them)).
Frames change immediately unless it has a transition, given by `animate`
on its view, or by `Widgets.setLayoutTransition`: then its children
slide to their new positions on the display. A widget without a
transition inherits that of its nearest ancestor that has one. A child's
first frame is set immediately, and so is every frame when the viewport
changes. It also decides how its children enter and exit, with
`itemsEnterFrom` and `itemsExitTo` on its view, or
`Widgets.setItemEffects`: it then keeps an item layer of its own around
each child, where the effect plays, so the child's style is never
involved. A child added later starts at the enter style's opacity and
transform; a removed child's widget is removed immediately, and its
layers once the exit has played, which the widget tree times. The app
lays out every widget; the display only renders the frames
([design decision 21](design-decisions.md#21-the-app-lays-out-widgets)).
[Layout that animates](sdk.md#layout-that-animates) shows both in a
view.

Layout computes in double precision, except where an integer number of
pixels or a value the display reports back depends on it: a label's
estimated size, a scroll view's offset, and the particles are computed
in single precision, the precision of the protocol's numbers.

### Text has no measured size yet

The display lays out text with its own fonts, and the app, which has
no fonts (principle 1), cannot know how wide a string will be. A `Label`
whose width is `"fit"` needs that width. For now:

- A label's height is known: one line of its font size.
- A label's `Fit` width is an estimate from the font size and the number
  of characters, which the display's alignment hides when the estimate is
  close. Labels whose width matters, such as the calculator's readout,
  fill their space or take a fixed width instead.

This is the first of the [open questions](#open-questions) below.

## Input

### Pointer capture

The display reports the deepest layer under a pointer. `Widgets` finds the
widget that owns it and offers a **press** to that widget, then to each
ancestor in turn, until one **captures** the pointer. From then on, that
widget alone receives the pointer's movements and its release or
cancellation, wherever they happen, until the pointer is up. Positions
arrive in the widget's own coordinates.

This replaced what apps did by hand before widgets: the calculator
passed every event to every button so that a release reached the button
that was pressed, and the launcher kept its own map from pointers to
targets.

Positions are translated through frames only, not through transforms, as
`Embedded` does now: a widget that is rotated in 3D receives positions
as if it were not.

### Interception

A widget that drags, such as a scroll view, needs a pointer its child
already captured: a press on a button inside a list may become a
scroll. An ancestor can declare that it **intercepts**: it then sees the
movements of pointers its descendants captured, first. When it takes a
pointer over, the descendant receives a cancellation, so the button
unpresses without sending a message. This is Android's
`onInterceptTouchEvent` and UIKit's gesture recognizers cancelling
touches, reduced to one rule.

### Containers let presses through

The display hit-tests a layer by its frame, whether drawn or not, so a
container that covers others, such as a row of buttons laid over a whole
screen, would catch the presses on its empty space. A style with
`pointer_transparent` lets presses pass through the widget's own layer
to what lies beneath, while its children are still hit-tested. Particles
laid over a screen use it.

### Hover

For pointers that are not down, `Widgets` tracks the widget under each
one, and notifies widgets when the pointer **enters** and **leaves**
them, as CSS `:hover` and Compose's enter and exit events do. The
launcher app's icons light up and wobble this way.

### Press behavior

`Press` is the state machine of a tap: pressed by one pointer, released
inside to complete, released outside or cancelled to abandon. `Button`
uses it; so does any widget that can be tapped, such as a launcher icon
or a card.

`Drag` is the state machine of a drag: pressed by one pointer, which
becomes a drag once it moves more than a small slop (4 logical pixels)
from where it went down, so that a tap with a shaking finger stays a tap.
It reports every movement after that, wherever it happens, until the
release or a cancellation. Long presses and swipes come later as more
such behaviors, built on capture and interception.

### Responding on the display

A widget that follows the pointer in the app moves a round trip late.
Two protocol features let the display respond locally instead (see
[direct manipulation](direct-manipulation.md)):

- **Looks**: `Button` gives its layer a pressed look with
  `SceneProxy.setLooks`, which the display shows as soon as the button is
  pressed.
- **Gesture values**: `Slider` puts a gesture value on its layer with
  `SceneProxy.setGestureValue`, bound to its knob and fill. The display
  drags the value, so the knob follows the finger, and reports it; the
  widget tree passes the reports to the widget's `gesture`, and the
  slider sends its message from there. It still captures the pointer on
  the press, so that the widgets around it do not see the drag. `Toggle`
  does the same with a relative gesture value that snaps to off and on,
  and that a tap flips. `ScrollView` clips its content and puts on its
  layer a relative gesture value with momentum that handles the wheel,
  bound to the content's translation. Its offset in logical pixels is
  the value times the content's length beyond the view. A press inside
  goes to the content as usual, and the scroll view intercepts it once
  it moves beyond the slop along the axis, so that a button pressed at
  the start of a scroll does not send its message.

### Messages

A widget reports what the user did by sending one of the app's messages:
a button is given the message to send when tapped, such as one that
names a key. The app handles each message in one place, `update`, with
its whole state at hand, and its `view` then shows the new readout (see
[State, messages, and update](sdk.md#state-messages-and-update)).

Messages are plain values: in TypeScript, a discriminated union of
objects, tagged by `kind`. They need no shared ownership and nothing
specific to one language (principle 8), so they can be recorded,
compared in a test, and replayed. A widget that reports a value, such as
a slider, is given a function that maps the value to a message.

### Keyboard and focus

Keyboard input is not in the protocol yet. When it is, the tree gains
one **focused** widget, which receives keys, and a tab order for moving
the focus.

## The app's side

An app can be written at three levels. Each is an interface, and each
runs as the one below it:

| Interface | The app writes | For |
|---|---|---|
| `App` | `update`, which changes its state, and `view`, which describes its widgets for that state (see [Views](#views)) | Most apps |
| `ImperativeApp` | `start`, which builds its widgets, and `update`, which changes them itself | What views cannot describe yet |
| `SceneGraphApp` | The layers of the scene graph, through `SceneProxy`, and raw pointer events | Frameworks, and apps that draw everything themselves; a `Session` runs one |

The names say how the app is written
([design decision 17](design-decisions.md#17-app-imperativeapp-and-scenegraphapp-name-how-an-app-is-written)).
`serveOnStdin` and `Session` take an `App` or a `SceneGraphApp`; an
`ImperativeApp` is wrapped in its adapter first.

`ViewAdapter` runs an `App` as an `ImperativeApp`, and
`ImperativeAdapter` runs an `ImperativeApp` as a `SceneGraphApp`. That
adapter owns the `Widgets`, routes pointer events through capture and
hover, calls `update` for each message, and runs layout before the
transaction is sent. The app never handles raw pointer events or layout
passes, and cannot forget one; a viewport change lays the widgets out
again by itself, and `viewportChanged` is only for what the app places
by hand. An app that changes its widgets itself gets a `Cx`, which gives
access to the widgets and, for the escape hatch, to the `SceneProxy`;
see
[Changing widgets by hand](widget-reference.md#changing-widgets-by-hand).

`SceneGraphApp`, `SceneProxy`, and `Props` remain beneath: they are the
layer level that widgets are written with, and exist in TypeScript and
in Rust (see [Widgets, layers, and the scene graph](scene-graph.md) and
[Drawing with layers](sdk.md#drawing-with-layers)). Apps of all three
kinds end up as a `SceneGraphApp` with one `SceneProxy`.

## Views

Changing widgets by hand has a cost: whatever the UI shows of the app's
state must be set again in each branch of `update`, and a branch that
forgets leaves the UI stale. An app made of **views** does not mutate
widgets at all
([design decision 16](design-decisions.md#16-apps-describe-their-widgets-as-views-reconciled-with-the-widget-tree)).
It implements `App`, with `update`, which changes the app's state and
may ask for commands, and `view`, which describes the widgets for that
state; [The smallest app](sdk.md#the-smallest-app) is one.

A view is a description of widgets, rebuilt after every message and
discarded once used. The first view is **built**: its widgets are added
to the widget tree. Each later view is **reconciled** with the previous
one: the two are diffed, and only what differs changes in the widgets,
so a count that goes from 1 to 2 sends the display one operation, the
label's text. The widgets stay, with their layers and their state, so
what the display does by itself, such as a pressed look or a slider
being dragged, is not disturbed.

What a view can be, a widget, an `element` that gives it children, a
sizing, a style, and transitions, an array, nothing, a `Keyed` list, or
a view in a grid's cell, is in [Views](sdk.md#views). Two rules decide
which widget a later view reuses:

- In an array, a view reuses the widget of the view at its index.
- In a `Keyed` list, a view reuses the widget of the view that had its
  key, wherever it was, so items can be inserted, removed, and
  reordered, and keep their state. A new key creates a new widget, so
  that it enters again.

A view whose widget is of a different class than the previous one
replaces it.

State that the display changes by itself stays in the widget. A slider
takes the value in the app's state, which follows the display with each
message; a scroll view sends no messages, so its view describes only its
axis, and its scroll offset stays as the display left it.

### Commands

What `update` cannot do by changing the state, it asks for with
**commands**, as Elm's `update` returns a `Cmd`. The framework executes
them after `update` returns. `commands.after(delayMs, message)` sends
the message after the delay: an app that starts an animation, which the
display plays, can act once its duration has passed, without the display
reporting that it ended. `commands.scrollTo(id, offset)` scrolls a
scroll view, and `commands.glideTo(id, offset, transition)` lets the
display move it there: the scroll offset is the display's state, not the
app's, so the app can only request a change. The app creates a
`ScrollId`, keeps it in its state, and passes it to the scroll view's
view and to the command, which runs once the widgets are reconciled with
the new state, so the offset can lie in content that the same update
added. An effect that state can describe is not a command: particles
burst because the state says they are scattered
([design decision 18](design-decisions.md#18-an-update-asks-for-commands-and-effects-are-state-where-they-can-be)).
The app holds no timer, so a test can fire the timers immediately
(`ViewAdapter.expireTimers`). A message for something that can be
cancelled first, such as closing an app that the user opens again before
it is gone, identifies which one it is for, so that a stale one is
ignored.

### The loop

An app made of views is a loop, as in Elm or React, split across the
network. The app holds the state and describes the UI; the display
renders it and reports input. The
[README](../README.md#how-an-app-works) has the short form.

```mermaid
flowchart TB
    subgraph server["Server: the app"]
        direction TB
        state["State"]
        view["view<br/>describes the widgets for the state"]
        widgets["Widget tree<br/>layout, and which widget an input is for"]
        layers["Layers<br/>the app's side of the scene graph"]
        update["update<br/>changes the state"]
        state --> view
        view -- "reconcile: only what differs" --> widgets
        widgets -- "only what changed" --> layers
        widgets -- "message, such as Key(7)" --> update
        update --> state
    end
    subgraph device["User's device: the display"]
        direction TB
        scene["Scene graph"]
        gpu["Drawn on the GPU<br/>animations play here"]
        input["Pointer and wheel"]
        scene --> gpu
        input -- "responds at once: pressed looks,<br/>drags, flings, scrolling" --> scene
    end
    layers == "transaction: the layers that changed" ==> scene
    input == "pointer events, and values the user moved" ==> widgets
```

1. `view` describes the widgets for the app's state, such as a column
   with a label and a button.
2. The description is reconciled with the widget tree: only the widgets
   that differ change. Layout then gives each widget its frame.
3. Each widget is made of layers. Only the layers that changed go to the
   display, as one transaction: a new number on the calculator is one
   operation, the label's text.
4. The display applies the transaction to its scene graph and renders
   it. Animations play on the display, on its own clock.
5. Input is sent back raw: where the pointer went down and which layer
   it hit, or the value a slider was dragged to. The display has already
   responded to what it can show by itself, such as a pressed look or a
   knob that follows the finger.
6. The widget tree finds the widget the input is for, and the widget
   maps it to one of the app's messages, which `update` handles by
   changing the state. Then the loop starts again.

Messages never cross the network. The display knows nothing of widgets or
of an app's messages: it receives layers and sends input, the same for
every app ([protocol](protocol.md)).

#### Compared with MVC

The loop is the Elm architecture, model, view, and update, and its parts
only partly match those of MVC:

| MVC | Here |
|---|---|
| Model | The app's state |
| View | `view` and the widgets, which decide what is on the screen and where |
| Controller | Split in two: a widget turns input into a message, and `update` decides how a message changes the state. No object stands between the view and the model |

The display is none of the three. It knows layers, not widgets or the
app's data, so it is not MVC's view but the renderer beneath it, as an
X11 server or a browser's rendering engine is. MVC's three parts all run
on the server; what the network separates is only rendering and raw
input.

#### Compared with reducers

Web frameworks such as Redux and React's `useReducer` change state
through a **reducer**, `(state, action) => newState`: the only place
state changes, given the action that asks for it. `update` is that
reducer, and Elm's `update`, which Redux followed, is the common
ancestor. A message is an action.

| | Reducer in a web framework | `update` here |
|---|---|---|
| The only place state changes | Yes | Yes |
| What it is given | The state and an action | The app, whose fields it changes, and a message |
| What it returns | A new state; the old one is not mutated | Nothing; it mutates the state in place |
| How the UI learns of a change | It detects that the state is a new object | `view` runs after every message, and reconciliation finds what differs |
| Recording and replaying actions | Yes, since actions are values | Yes, since messages are values |
| Going back to an earlier state | Free: old states are kept | Needs a state that can be cloned |
| Splitting the state | `combineReducers`, one reducer per slice | Not yet (see below) |

The reason for the difference is what is compared. A reducer returns a
new object because a web framework detects a change by comparing states.
Nothing compares states here: `view` runs after every message, and views
are diffed instead, so `update` mutates the state in place and copies
nothing. The design was made in Rust, where `&mut self` guarantees that
nothing else touches the state while `update` runs; in TypeScript the
same holds by convention, since an app keeps its state in private fields
that only `update` changes.

What is missing is **splitting**. A large app wants parts, each with its
own state, its own message type, its own `update`, and its own `view`,
as Elm does with `Html.map` and Redux with `combineReducers`. The state
and `update` half needs nothing new: a part is a class with an `update`
of its own, and one kind of the app's message wraps the part's message,
which `update` hands down. The `view` half needs a view that turns the
messages of the part's widgets into the app's, as `Html.map` does, which
views do not offer yet.

### Making a widget a view

A widget becomes a view by implementing `WidgetView`: how to make the
widget, and how to change one to match a newer description. Usually one
class is both the description and, made again, the widget. Views are a
layer over the widget tree, which stays available.

`Particles` shows how an effect is state: the particles burst when its
view says they are scattered and gather back when it says they are not,
so a burst is a change of state, not a command.

Not yet: memoization, which skips views whose inputs did not change.

## The Widget interface

A widget measures itself within constraints, measuring its children
through a context, and places them within the size it gave. It may
handle a pointer event offered to it, or one it captured, returning that
it ignored it, handled it, or captures the pointer; it is notified when
a pointer enters or leaves it, when the display changed a gesture value
on one of its layers, and, if it asks, periodically. It is given its
root layer to fill when it is mounted, and notified when it is
unmounted. The pointer events it gets name the layer the display hit, so
a widget can tell its own layers apart.
[Writing a widget](sdk.md#writing-a-widget) lists the methods and builds
a widget.

The contexts let a widget make and change its own layers, measure and
place its children, send messages, and request layout. The tree creates
each widget's root layer and keeps the root layer's children in sync
with the widget's children, so a widget cannot get its place in the
scene graph wrong. While a widget handles an event, the tree refuses a
reentrant call to the same widget, which would see its state half
changed.

A widget's setters are on its editor, a class that extends `WidgetMut`
and that the widget's `edit` returns, so a widget defined outside the
library, like the demo apps' own, has an editor like any other.

## History

The widgets were built in Rust, in `viewwire-sdk`, in steps: the tree,
`Style`, and layout with `Stack` and `Label`; capture, hover, `Press`,
messages, and `Button`; the other layout widgets and `Image`;
`ImperativeApp`, and the calculator written with it; `Layers`, and the
cards; an `AppView` widget, which ran another app, `Particles`, and the
launcher. Views came after
([design decision 16](design-decisions.md#16-apps-describe-their-widgets-as-views-reconciled-with-the-widget-tree)),
and design decisions 17 to 21 record what followed. All of it was then
ported to TypeScript and audited against the Rust widgets, and the Rust
widgets were removed; `AppView` was not ported, since the launcher
service embeds apps with layers. The Rust widgets are in the
repository's history, last in version 0.3.0.

## Open questions

1. **Text measurement.** How should the app learn how large text is?
   Options: (a) the app chooses fonts that it also serves to the display
   over HTTP, and measures with a font shaper of its own; but the
   protocol does not let apps send fonts, so that untrusted font data
   never reaches the display's text engine; (b) the app asks the display,
   which has the fonts, through a general query mechanism, either for the
   size of each string or for a font's metrics once
   ([open question 5](open-questions.md#5-how-does-the-app-ask-the-display-what-it-has));
   (c) no sizes from text: labels fill the space they are given. This
   design starts with (c) plus estimates;
   [design decision 21](design-decisions.md#21-the-app-lays-out-widgets)
   has since chosen (b), asking for a whole batch of text in one
   message, which is not built yet.
2. **Positions under transforms.** Should pointer positions be
   translated through 3D transforms, so a rotated card gets positions on
   its own surface? The display hit-tests through transforms already; it
   could report the position within the hit layer.
3. **Accessibility.** Unlike layers, widgets know what they are: a
   button is a button. Those semantics could be sent to the display, for
   screen readers, as a few fields on layers. Widgets are the place to
   collect them; the protocol part is a separate decision.
4. **Themes.** When there are enough widgets, should they share a theme,
   with colors and fonts in one place?
