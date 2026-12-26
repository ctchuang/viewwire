# Direct manipulation

How the display can move layers with the user's finger at once, without
waiting for the app, for a slider's knob, a toggle, a scroll view, and the
like. This is the design for option 2 of
[open question 4](open-questions.md#4-should-the-display-respond-to-input-without-a-round-trip).
Steps 1 to 4 below are implemented; the rest is a proposal, and its
questions are open.

## The problem

Widgets run in the app. Without what this document adds, when a finger
drags a slider's knob:

```
finger moves → display sends a pointer event → app's Slider computes the new value
             → app sends a transaction → display moves the knob
```

So the knob trails the finger by a round trip: unnoticeable on a local
network, noticeable at 50 ms, and unusable at 200 ms. The same holds for
every response to touch that the app draws itself: a button darkening when
pressed, a toggle flipping, an icon lighting up on hover, and, worst of
all, scrolling, which must also keep moving after the finger lifts and
bounce at the ends.

Animations already avoid the round trip: the app sends a transition once,
and the display plays it. Direct manipulation needs the same for gestures:
the app describes once **how layers follow the pointer**, and the display
does it, notifying the app of what happened.

## Prior art

The closest model is the browser itself. A browser's main thread runs the
page's scripts and layout, and its compositor thread draws layers. Scrolling,
pinch-zoom, `overscroll-behavior`, `scroll-snap`, and scroll-driven
animations (`animation-timeline: scroll()`) run on the compositor, so they
stay smooth while the main thread is busy; the page is notified
afterwards through scroll events. The app is ViewWire's main thread, and
the display its compositor, with a network between them instead of a
thread boundary.

Native toolkits run gestures in the same process as the app, so they need
no such split, but they define what the gestures should feel like:
deceleration rates for momentum, the rubber-band formula at the edges,
springs for settling, and paging and snap points.

## Principles

- **The display stays generic.** It must not learn what a slider or a
  scroll view is: a new widget must not need a new display. The protocol
  describes values that gestures drive, and how layer properties follow
  them; widgets in the SDK build on that, and apps use widgets.
- **Parameters, not code.** The display runs a small, fixed set of models,
  such as momentum and rubber banding, chosen and tuned by parameters. The
  app does not send code to run on the display.
- **The display acts, the app decides.** The display moves layers
  optimistically, and notifies the app; the app's state follows, and the app
  can correct the display afterwards, as it can stop an animation.

## Proposal: gesture values

A **gesture value** is a number, or a point for two axes, that lives on
the display and that pointer gestures change. The app creates one and
describes:

1. **Its handle**: the layer, with its descendants, whose presses start
   the gesture, and the axes it follows.
2. **Its range**: the bounds of the value, and how a pointer that moves
   on beyond them is treated (see [the edges](#the-edges)).
3. **What happens on release**: stop where it is, keep moving with
   momentum, or settle on the nearest of some **snap points**, with a
   spring.
4. **Bindings**: layer properties that follow the value by a linear map,
   such as a knob's translation, a fill's horizontal scale, or a scroll
   view's content offset. The display applies them every frame in which
   the value changes, without a transaction.
5. **What is reported to the app**: when a gesture begins and ends,
   where the value settles, and, while it changes, the value at most
   once a frame.

The app can set the value, with or without a transition, at any time
except during a gesture, when the display ignores it until the gesture
ends, so that the knob does not jump under the finger.

### The widgets on top

- **Slider**: a value from 0 to 1 along one axis, clamped at the edges,
  stopping where it is released. Its bindings are the knob's translation
  and the fill's scale. A press on the track sets the value there.
- **Toggle**: a value from 0 to 1 with snap points at 0 and 1, where a tap
  moves it to the other end. The knob's translation and the track's color
  are bound to it, so that the knob also follows a drag.
- **Scroll view**: a point, the content offset, bounded by the content's
  size minus the view's, with momentum on release and rubber banding at
  the edges. The content's translation is bound to it. Paging is snap
  points at each page.
- **Pressed and hover looks**, such as a button darkening, are not
  values but a simpler kind of the same idea: properties that the
  display applies to a layer while a pointer is down on it or over it,
  and removes after, with a transition, as CSS's `:active` and `:hover`
  do.

### The edges

At the ends of its range, a value can:

- **Clamp**: stop at the bound, as a slider does.
- **Rubber-band**: follow the pointer beyond the bound, ever more slowly,
  and spring back on release, as a scroll view does.

Rubber banding is the hard part to define, because its feel depends on
several things together. A common model, with the distance `x` that the
pointer has moved beyond the bound, the size `d` of the view along that
axis, and a coefficient `c`:

```
shown offset beyond the bound = (1 - 1 / (x * c / d + 1)) * d
```

It moves 1:1 for a small `x`, and never more than `d`, however far the
pointer goes. A coefficient of about 0.55 feels like iOS. Then:

- **Releasing beyond the bound** springs back to it. The spring needs a
  stiffness and a damping, or, in friendlier terms, a response time and a
  damping ratio; a damping ratio of 1 returns without overshooting.
- **Momentum that reaches the bound** while the value coasts must also
  bounce: the value runs beyond the bound with the speed it had, slowed by
  the same rubber band, and springs back.
- **Momentum** is an exponential decay of the speed, with a deceleration
  rate per millisecond: 0.998 for normal scrolling, 0.99 for fast.
- **Snap points with momentum**: the display projects where the momentum
  would stop, picks the nearest snap point to that, and springs there.

So an edge is described by a small set of parameters: the coefficient,
the spring, and the deceleration rate, with named presets so that apps
need not choose numbers. Whether this set is enough is the first open
question below.

### Gestures that compete

A slider inside a scroll view, or a horizontal pager inside a vertical
list: one press could start either. The display must choose, without the
app, since the choice must be made in the first few pixels of movement.
A rule like this one:

1. A press starts no gesture yet. The pointer must first move beyond a
   slop, 4 logical pixels as in `Drag`.
2. Then the innermost handle whose axis matches the direction of the
   movement takes the pointer; the others, and the app's widgets, get a
   cancellation.
3. A handle that reaches its bound and rubber-bands does not pass the
   gesture to its parent, but a scroll view at its bound could, as nested
   scrolling does in native toolkits.

This replaces the app-side interception of `Widget::intercept` for the
gestures the display runs, and must agree with it for those it does not.

## Open questions

1. **Are parametric models enough?** Clamping, rubber banding, momentum,
   springs, and snap points cover sliders, toggles, scroll views, pagers,
   and pull-to-refresh. A swipe-to-delete row, a sheet pulled up, or a
   map with pinch-zoom may need more. The alternative, a small expression
   language for bindings or physics, would make the display larger and
   harder to keep correct, and is not proposed now.
2. **How do bindings combine with the layer's own values?** A bound
   translation could replace the layer's transform, be added to it as a
   separate component, or apply to a dedicated property, such as an
   offset of a layer's content. A dedicated property is clearest for
   scrolling. Step 2 chose replacement (design decision 12); scrolling
   may still add a dedicated property.
3. **Lazy content.** A scroll view whose content the app supplies as it
   comes into view needs the app to receive the offset early enough to send
   the rows before they are seen, and the display to show something until
   then.
4. **How often a changing value is reported to the app**: each frame,
   which costs messages while scrolling, or only at the start and the
   end, which is too late for lazy content and for values the app shows
   elsewhere. Step 2 reports at most once a frame, like movement (design
   decision 12).
5. **Keyboard and accessibility.** Arrow keys on a focused slider, and
   screen readers changing a value, should move it the same way, which
   ties into keyboard input, not designed yet.

## Steps

Each step is to be designed in detail before it is built, with the
decisions recorded in `docs/design-decisions.md`:

1. Pressed and hover looks applied by the display, used by `Button`:
   `SetLooks` (design decision 11).
2. Gesture values with clamping and bindings, used by `Slider`:
   `SetGestureValue` (design decision 12).
3. Snap points and taps, used by `Toggle`: relative values, snap points,
   taps, and a transition (design decision 13).
4. Momentum, the wheel, and a `ScrollView` widget, after clipping: a
   deceleration rate and `wheel` (design decisions 14 and 15).
5. Rubber banding at the edges: `rubber_band`, with a fixed coefficient
   and spring (design decision 23).
6. Competing gestures, for scroll views that contain sliders or other
   scroll views.
