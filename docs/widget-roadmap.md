# Improving the widgets

What current UI frameworks suggest for ViewWire's widgets, and what to do
next, in order. This is a survey and a proposal: the decisions it calls
for go in [design decisions](design-decisions.md) when they are made, and
the questions it raises are in [open questions](open-questions.md). It
builds on [Widgets](widgets.md), which describes the widget tree as it
is.

## Where the widgets stand

Most apps describe their widgets as views of their state, in
`App::view`; after each message, the new view is reconciled with the
last, and only what differs changes in a retained tree of widgets
([design decision 16](design-decisions.md#16-apps-describe-their-widgets-as-views-reconciled-with-the-widget-tree)).
An app can still build and change that tree itself, as an
`ImperativeApp`. Layout measures within constraints and
places children, as Flutter and Compose do. Looks and gesture values let
the display respond to presses, drags, flings, and the wheel by itself.

Its weaknesses, roughly by how much they cost app authors and users, as
the survey found them before views; the first is now mostly solved:

1. **Building a screen is verbose, and keeping it in step is manual.** The
   Controls app spends about 70 lines on one panel, and the tree's shape
   is spread over separate calls. Whatever depends on the app's state
   must be set again by hand in each branch of `update`; forgetting one
   leaves the screen out of date, the bug declarative frameworks remove.
2. **Nothing removes changes that change nothing.** `SceneProxy::set`
   always sends an operation, so sending only differences depends on the
   app.
3. **Text has no measured size** ([widgets, open question 1](widgets.md#open-questions)),
   so every layout that depends on content, such as wrapping or buttons
   as wide as the widest, is approximate.
4. **Every change of layout climbs to the root**: there are no layout
   boundaries.
5. **A scroll view holds all its rows.** The List demo mounts 60 buttons;
   a list of thousands would cost thousands of layers in each session.
6. **Not designed yet**: focus and the keyboard, text input,
   accessibility, themes, animated layout, and transitions for widgets
   that appear and disappear (the last two since built, as
   [design decision 20](design-decisions.md#20-a-layout-widget-owns-its-childrens-frames-and-animates-them) decided).
7. **Every container costs a layer**, even a row that only places its
   children.

## What other frameworks do

Only what bears on ViewWire, whose app is far from its display, runs many
sessions per server, and was written in Rust when this was surveyed;
the widgets are in TypeScript now, and the Rust names below are those
of the time.

- **SwiftUI.** Observation invalidates only the views that read a changed
  property
  ([WWDC23](https://developer.apple.com/videos/play/wwdc2023/10149/)).
  The `Layout` protocol proposes sizes, including "ideal" and "as large as
  possible", which `ViewThatFits` uses to choose the first child that fits
  ([Layout](https://developer.apple.com/documentation/swiftui/layout)).
  Scroll views snap to targets, scroll to an item by identity, report
  which items are visible, and drive effects from the scroll position on
  the rendering side, as gesture value bindings do
  ([scroll views](https://developer.apple.com/documentation/swiftui/scroll-views)).
  The environment passes theme values down implicitly.
- **Jetpack Compose.** Recomposition runs again only the scopes that read
  changed state, at the cost of a compiler plugin. One ordered chain of
  modifiers carries padding, background, input, semantics, and data for
  the parent, such as a row's weight
  ([Modifier.Node](https://developer.android.com/develop/ui/compose/custom-modifiers-node)).
  `LazyColumn` builds rows as they come into view, keyed, reused by
  content type, and prefetched within a configurable window
  ([lists](https://developer.android.com/develop/ui/compose/lists)).
  Intrinsic sizes answer "as wide as the widest" without measuring twice.
  One semantics tree serves both screen readers and tests
  ([testing](https://developer.android.com/develop/ui/compose/testing)).
- **Flutter.** Constraints go down and sizes up, as in ViewWire, with
  relayout boundaries where a child's size cannot change its parent's
  ([constraints](https://docs.flutter.dev/ui/layout/constraints)).
  Slivers give scrolling content the offset and the extent to fill, and
  fixed or prototype row heights give the scroll range without building
  rows ([slivers](https://docs.flutter.dev/ui/layout/scrolling/slivers)).
  Flutter's framework is apart from its platform side, as ViewWire's app
  is from its display: it sends semantics updates, which the web build
  mirrors into hidden ARIA elements
  ([accessibility](https://docs.flutter.dev/ui/accessibility-and-internationalization/accessibility)),
  and text editing is a protocol in which the platform holds the editing
  state ([TextInputClient](https://api.flutter.dev/flutter/services/TextInputClient-class.html)).
  Both are templates for
  [open question 6](open-questions.md#6-how-does-the-display-show-editable-text)
  and accessibility.
- **Xilem and Masonry** (Rust). Each change builds a short-lived, typed
  view tree, which is compared with the previous one to change a retained
  widget tree ([Xilem](https://github.com/linebender/xilem),
  [architecture](https://raphlinus.github.io/rust/gui/2022/05/07/ui-architecture.html)).
  This is the split ViewWire has since taken, with views over `Widgets`
  (design decision 16). Events reach handlers by a path of IDs, and handlers get the
  app's state mutably, which avoids shared ownership in closures. Its
  authors found a tree that owns all widgets in one arena a large win,
  as `Widgets` does, and styling the largest gap left
  ([2025 post-mortem](https://poignardazur.github.io/2025/03/24/plan-for-linebender-post-mortem)).
- **GPUI** (Zed). Views are entities the app owns; notifying one renders
  again only its subtree ([ownership](https://zed.dev/blog/gpui-ownership)),
  a middle way between comparing whole trees and signals. Styling is a
  chain of short methods over Taffy, and `uniform_list` makes a list of
  equal rows cheap.
- **Iced.** The Elm architecture: `update` and a pure `view`. ViewWire had
  `update` and lacked only `view`, which design decision 16 added. Because messages are plain values, iced
  0.14 can record and replay them, for debugging
  ([releases](https://github.com/iced-rs/iced/releases)).
- **Slint.** Properties bound declaratively, with dependencies tracked
  automatically and cheaply enough for microcontrollers
  ([reactivity](https://docs.slint.dev/latest/docs/slint/guide/language/concepts/reactivity/)).
- **Leptos, Dioxus, and SolidJS.** Components run once, and signals update
  only what reads them ([Leptos](https://book.leptos.dev/reactivity/)).
  Dioxus LiveView and Phoenix LiveView run the UI on a server per session
  and send changes over a WebSocket, as ViewWire does; LiveView's streams
  let the server forget list rows once sent, to save memory
  ([streams](https://hexdocs.pm/phoenix_live_view/Phoenix.LiveView.html#stream/4)).
- **React Native's new architecture.** Layout and comparing trees run
  next to the platform, away from the app's thread
  ([architecture](https://reactnative.dev/architecture/landing-page)),
  and containers that only lay out are left out of the platform's views
  ([view flattening](https://reactnative.dev/architecture/view-flattening)).
- **Taffy.** Flexbox and CSS grid in Rust, used by Bevy, GPUI, and Dioxus,
  over the caller's own tree, with a callback to measure text
  ([Taffy](https://github.com/DioxusLabs/taffy)). It compiles to
  WebAssembly, so the same layout could run in the app or on the display.
- **AccessKit.** Accessibility as serializable updates of changed nodes
  and focus, sent from the toolkit to a platform adapter
  ([AccessKit](https://github.com/AccessKit/accesskit)): made for a
  producer apart from the platform, as ViewWire's app is.

## What to do, in order

Near term:

1. **A test harness in the SDK.** Each app's tests copy the same 40 lines
   that apply transactions to a display `Scene`, hit-test, and pass
   gesture events back. Move them into the SDK, with `tap`, `drag`,
   `wheel`, and finders by text, and later by role. Cheap, and every
   later step needs it. (Compose testing, Masonry, iced.)
2. **Building a tree in one expression.** Done as views
   ([design decision 16](design-decisions.md#16-apps-describe-their-widgets-as-views-reconciled-with-the-widget-tree)),
   which came first, since a view that is only built is a builder. As
   first proposed: Builders that take children,
   and a trait for what every widget has:
   `Column::new().gap(18.0).children([...])`, with `.sizing(..)`,
   `.style(..)`, and `.weight(..)`, mounted with one call. It removes most
   of the verbosity while staying retained and explicit. Data that a
   child gives its parent, such as a weight, needs a typed scheme.
   (Compose, GPUI, SwiftUI.)
3. **Dropping changes that change nothing, and layout boundaries.**
   `SceneProxy` remembers the last value it sent of each simple property
   and drops a set that repeats it, forgetting it when an animation
   changes what the display holds; and a widget whose size its constraints
   fix stops its changes from climbing further. The cost is memory per
   layer in each session. (Flutter, LiveView.)
4. **A lazy list.** A list that takes a count, a key per row, a function
   that builds a row, and a row height, fixed or estimated, and holds only
   the rows near the view: reusing their widgets and layers for new rows,
   building rows ahead in the direction of a fling, where the app already
   hears at release that it will stop (design decision 15), and showing
   placeholders on the display for rows not sent yet. Scrolling to a row
   goes by key. It needs a gesture value whose range can change during a
   fling, and anchoring on the first visible row so that the content
   does not jump when estimated heights are corrected. (Compose, Flutter,
   SwiftUI, GPUI, LiveView.)
5. **Measuring text with the display's help.** The app asks the display
   for the sizes of the text it lays out, a whole batch in one message
   ([design decision 21](design-decisions.md#21-the-app-lays-out-widgets);
   how the protocol asks is [open question 5](open-questions.md#5-how-does-the-app-ask-the-display-what-it-has))).
   Wrapping, sizes that fit their text, and choosing what fits depend on
   it.
6. **Semantics on widgets.** Each widget gives a role, a label, a value,
   its actions, and whether it takes focus. The tree sends what changed,
   keyed by layer, and the web display mirrors it into hidden ARIA
   elements. It serves screen readers, tests (item 1), and focus order
   (item 7). Needs a protocol decision. (AccessKit, Flutter, Compose.)
7. **Focus and the keyboard, with a focused look.** The display moves focus
   by an order the app declares, and shows a focused look at once, as it
   shows pressed looks; keys go to the app, to the focused widget first.
   (Flutter, SwiftUI, Compose, Masonry.)

Longer term:

8. **A text field whose editing state the display holds**, with changes
   reported once a frame and numbered, so that an edit by the app made
   before the latest typing is rebased, not lost. (Flutter.)
9. **An environment and themes**: values passed down the tree, such as
   the theme, text scale, and reduced motion, that mark the widgets that
   read them for update when they change. Perhaps colors named in the
   protocol, with light and dark values that the display chooses between.
   (SwiftUI, Compose, Flutter.)
10. **Transitions of layout**: layout widgets that animate their
    children's frames, and transitions for widgets that appear and
    disappear, are built as decided in
    [design decision 20](design-decisions.md#20-a-layout-widget-owns-its-childrens-frames-and-animates-them),
    which also has the app time a removal itself. Still open: moving a
    widget from one place in the tree to another with an animation. (SwiftUI, Compose,
    Flutter.)
11. **Declarative views over `Widgets`.** Built (design decision 16),
    with keys (`Keyed`); skipping unchanged subtrees remains. `App::view` returns a
    view tree, compared with the last one to change the widgets, with keys for
    children and a way to skip unchanged subtrees. It removes the bugs of
    updating by hand while keeping `Widgets` as the retained layer. Its
    cost is the CPU to compare per message in each session; the
    imperative API stays as the escape hatch. Comes after items 2, 3, and
    6. (Xilem, iced, Dioxus LiveView.)
12. **Taffy for rows, columns, and grids**, for wrapping, flexible grid
    tracks, and baselines; and leaving out the layers of containers that
    only lay out. Layout stays in the app
    ([design decision 21](design-decisions.md#21-the-app-lays-out-widgets)).
    (Taffy, React Native.)
