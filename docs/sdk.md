# The SDK: writing an app

This document is self-contained: it is all a person, or a language
model, needs to write a ViewWire app. The SDK is the TypeScript package
`viewwire`, in [`ts/`](../ts): widgets, layout, views, and their
runtime. The Rust crate `viewwire-sdk` holds what remains in Rust on the
app's side: layers, sessions, and embedding apps in apps. This document
does not cover it.

Every TypeScript code block here is compiled: it is, verbatim, an
example in [`ts/test/docs`](../ts/test/docs), and the apps among them
run in the tests. For each widget and its options, see the
[widget reference](widget-reference.md); for the rationale of their
design, see [Widgets](widgets.md).

## What an app is

An app is a process. It renders nothing itself: it sends the display a
scene graph, a tree of layers, and the display renders it, animates it,
and reports where the user presses. The app never sees pixels, and the
display never sees the app's code.

The app's parent process, such as the WireOS launcher, passes it one end
of a Unix domain socket as its standard input. The app reads and writes
the protocol's messages on that one file descriptor. Its standard output
and standard error stay free for logs.

`serveOnStdin(app)` does all of this. Its promise resolves when the peer
closes the socket, and rejects if standard input is not a socket, as
when the program is started from a shell, or if the app throws. So an
app cannot be tried by running it in a terminal: it is
[tested on a bench](#testing), or run in WireOS.

An app can be written at three levels. Nearly every app is written at
the first.

| Level | The app implements | It has |
|---|---|---|
| Views | `App<Msg>` | `update`, which changes its state, and `view`, which describes its widgets for that state |
| Widgets by hand | `ImperativeApp<Msg>` | `start`, which builds its widgets, and `update`, which changes them itself; see the [widget reference](widget-reference.md#changing-widgets-by-hand) |
| Layers | `SceneGraphApp` | `start`, which builds layers, and `pointer`; see [Drawing with layers](#drawing-with-layers) |

All lengths and positions are in logical pixels, x to the right and y
down. All times are in milliseconds.

## The smallest app

```ts
import { type App, Label, type View, serveOnStdin } from "viewwire";

class Hello implements App<never> {
  update(): void {}

  view(): View<never> {
    return new Label("Hello");
  }
}

await serveOnStdin(new Hello());
```

`App<never>` is an app whose widgets send it no messages. Its `view`
returns one widget, which is given exactly the viewport, regardless of
its sizing. A `Label` is a widget, and a widget is a view of itself.

## State, messages, and update

An app made of views holds its state in its own fields, and has two
methods:

- `update(message, commands)` changes the state for a message.
- `view()` returns the widgets for the state, as a `View<Msg>`.

`view` is called at the start, and again after every message and every
tick. The library diffs each new view against the previous one and
updates only the widgets that differ, and so only those layers. The app
never mutates a widget, so the UI cannot go out of sync with the state.

A counter, in `src/counter.ts`:

```ts
import {
  type App,
  Button,
  type ButtonStyle,
  Column,
  Label,
  Stack,
  type View,
  element,
  hex,
  unreachable,
} from "viewwire";

/** What the counter's buttons send. */
export type Msg =
  | { readonly kind: "add"; readonly amount: number }
  | { readonly kind: "reset" };

const BUTTON: ButtonStyle = {
  background: hex(0x2f6fed),
  pressedBackground: hex(0x1f4fb5),
  text: hex(0xffffff),
};

export class Counter implements App<Msg> {
  private count = 0;

  update(message: Msg): void {
    switch (message.kind) {
      case "add":
        this.count += message.amount;
        break;
      case "reset":
        this.count = 0;
        break;
      default:
        unreachable(message);
    }
  }

  view(): View<Msg> {
    const column: View<Msg> = element(new Column({ gap: 8 }), {
      children: [
        new Label(String(this.count), { color: hex(0xffffff) }),
        new Button("+1", BUTTON, { onTap: { kind: "add", amount: 1 } }),
        new Button("+10", BUTTON, { onTap: { kind: "add", amount: 10 } }),
        this.count > 0 &&
          new Button("Reset", BUTTON, { onTap: { kind: "reset" } }),
      ],
    });
    // The root widget fills the viewport: a stack centers the column.
    return element(new Stack(), {
      style: { backgroundColor: hex(0x0e1116) },
      children: column,
    });
  }
}
```

Its entry point, `src/main.ts`, is the only module that knows the app is
a process. The class is in a file of its own so that a test can import
it without serving it.

```ts
import { serveOnStdin } from "viewwire";
import { Counter } from "./counter.ts";

try {
  await serveOnStdin(new Counter());
} catch (error) {
  console.error(error instanceof Error ? error.message : String(error));
  process.exit(1);
}
```

The rules that make this work:

- **A message is a plain value.** The message type is usually a
  discriminated union of objects, tagged by `kind`. Each widget is given
  the message it sends, such as `onTap: { kind: "add", amount: 1 }`, or
  a function that builds it from the widget's new value, such as a
  slider's `onChange: (value) => ({ kind: "volume", value })`. No widget
  takes a callback that mutates state.
- **`update` handles every kind.** A `switch` over `message.kind` ends
  in `default: unreachable(message)`: a kind without a `case` is then a
  type error. `unreachable` throws if it is reached anyway.
- **`view` only reads the state.** It builds the whole description
  every time. That is cheap: a view is a few small objects, and only
  what differs reaches the display.
- **The app owns its state.** A field changed outside `update` and
  `tick` is not rendered until the next message or tick; see
  [messages from outside](#messages-from-outside-the-display).

The message type can be anything. The calculator's is its engine's
`Key`; a union of strings works for an app with a few buttons.

## Views

A `View<Msg>` describes zero, one, or several widgets, which send
messages of type `Msg`:

| A view | Describes |
|---|---|
| A widget, such as `new Label("Hi")` | That widget, as large as its content, with no children |
| `element(widget, options)` | The widget with children, a sizing, a style, and transitions |
| An array of views | The widgets of its views, one after another |
| `undefined` or `false` | No widget, so that `shown && view` is a view |
| `new Keyed([[key, view], ...])` | The widgets of its views, each matched to its predecessor by key |
| `Cell.with(cell, view)` | The widgets of the view, each in that cell of a grid |

`element` takes a widget and its options. All are optional:

| Option | Type | Effect |
|---|---|---|
| `children` | `View<Msg>` | The widget's children: one view, or an array |
| `sizing` | `Sizing` | The size the widget requests; defaults to `Sizing.FIT`. See [Sizing](#sizing-insets-and-alignment) |
| `style` | `Style` | The look of the widget's root layer. See [Style](#style) |
| `animate` | `Transition` | Changes that would be immediate are animated. See [Animation](#animation) |
| `enterFrom` | `Style` | The widget appears from this style |
| `itemsEnterFrom`, `itemsExitTo` | `Style` | How children added and removed later enter and exit |

```ts
const panel: View<Msg> = element(new Column({ gap: 12 }), {
  sizing: { width: 320, height: "fit" },
  style: { backgroundColor: hex(0x1a1f29), cornerRadius: 16 },
  children: [
    new Label("Tasks", { color: hex(0xffffff) }),
    new Button("Add", BUTTON, { onTap: { kind: "add" } }),
  ],
});
```

A view is immutable. The library keeps the view that `view` returned, to
diff the next one against, so an app that appends to an array of
children it kept, and returns it again, would have mutated the old view
too, and the widgets would not update. Make a new array for a new state:
`[...rows, row]`, not `rows.push(row)`. To catch the mistake, what
`element`, `Keyed`, and `Cell.with` return is frozen, with the options
and the arrays of views passed to them, so mutating one throws a
`TypeError`. A view that is still valid may be cached and returned
again.

### Views that come and go

When a view is diffed against the previous one, each view in an array is
matched by index and reuses the widget of the view at that index. The
widget is kept if both describe a widget of the same class, and is
replaced by a new one otherwise. So a conditional view leaves `false` or
`undefined` at its index, and the views after it keep their widgets:

```ts
const children: View<Msg> = [
  new Label(`${tasks.length} tasks`),
  tasks.length === 0 && new Label("Nothing to do"),
  tasks.length > 0
    ? new Button("Clear", BUTTON, { onTap: { kind: "clear" } })
    : undefined,
];
```

### Keys

In an array, an item added or removed in the middle changes every widget
after it. `Keyed` matches views by key instead: a row keeps its widget,
and the widget's state, wherever it moves. A key is a string or a
number. Duplicate keys throw.

```ts
const rows = new Keyed<Msg>(
  tasks.map((task) => [
    task.id,
    new Button(task.title, BUTTON, {
      onTap: { kind: "remove", id: task.id },
    }),
  ]),
);
const list: View<Msg> = element(new Column({ gap: 8 }), { children: rows });
```

Use `Keyed` for every list whose items are inserted, removed, or
reordered, and always when the list animates.

### Cells

The children of a `Grid` fill its cells in order, a row at a time.
`Cell.with` places a view in an explicit cell, which may span several:
`Cell.at(row, column)`, and `Cell.span(cell, rows, columns)`. A cell
outside the grid throws.

```ts
const wide = Cell.span(Cell.at(1, 0), 1, 3);
const grid: View<Msg> = element(new Grid(2, 3, 8), {
  children: [
    new Label("1"),
    new Label("2"),
    new Label("3"),
    Cell.with(wide, new Label("A whole row")),
  ],
});
```

### Saying which messages a view sends

`element` does not infer the message type from its arguments. TypeScript
infers it from the context the view is used in: the value that `view`
returns, or the children of an element whose type is known. A view
assigned to a variable has no such context, so its message type is
`never`. That is correct for widgets that send nothing, since a `Label`
fits every app, and a type error for one that sends a message. The same
holds for a widget assigned to a variable without `element`: there
TypeScript widens the message to `{ kind: string }`, which is not
assignable to `Msg`.

**Annotate every variable that holds a view whose widgets send messages
as `View<Msg>`:**

```ts
// @ts-expect-error: nothing says which messages this button sends.
const wrong = element(new Button("Add", BUTTON, { onTap: { kind: "add" } }));

// The variable's type says it.
const add: View<Msg> = element(
  new Button("Add", BUTTON, { onTap: { kind: "add" } }),
  { sizing: Sizing.fixed(72, 40) },
);
const clear: View<Msg> = new Button("Clear", BUTTON, {
  onTap: { kind: "clear" },
});

// A widget that sends nothing needs no type.
const title = element(new Label("Tasks"), { sizing: Sizing.FILL });
```

A function that returns a view declares it in its return type:

```ts
/** A row of the page: a name, and what belongs to it. */
function row(name: string, children: View<Msg>): View<Msg> {
  return element(new Row({ gap: 12 }), {
    sizing: { width: "fill", height: "fit" },
    children: [new Label(name), new Spacer(), children],
  });
}
```

Such a function is also how an app makes a reusable component. It needs
no class and no new widget.

Where no variable or return type can declare it, pass the type argument
explicitly: `element<Msg>(...)`, `new Button<Msg>(...)`, or
`new Keyed<Msg>(...)`.

## Sizing, insets, and alignment

A widget requests a width and a height, each a `Length`:

| `Length` | Meaning |
|---|---|
| `"fit"` | As large as its content. The default |
| `"fill"` | As large as its parent allows. Where that is unbounded, as along a scroll view, the same as `"fit"` |
| A number | That many logical pixels, if the parent allows it |

A `Sizing` is `{ width, height }`. `Sizing.FIT` and `Sizing.FILL`
request the same along both axes, and `Sizing.fixed(width, height)` for
a fixed size.

- The app's root widget is given exactly the viewport.
- In a `Row` or a `Column`, a child that fills along the axis, or a
  `Spacer`, takes an equal share of the remaining space.
- `Image`, `Particles`, and `Layers` have no intrinsic size, and fill
  the space they are given unless their sizing says otherwise.
- A `Label`'s width is an estimate, since only the display has the
  fonts. A label whose width matters fills its space, or has a fixed
  width, and aligns its text within it:
  `new Label(text, { alignment: HorizontalAlignment.RIGHT })`.

`Insets` are the space kept free inside each edge, as a widget's
`padding`: `Insets.all(16)`, `Insets.symmetric(horizontal, vertical)`,
`Insets.ZERO`, or `{ left, top, right, bottom }`.

An `Align` is `"start"`, `"center"`, or `"end"`. `Stack`, `Row`, and
`Column` take a `horizontal` and a `vertical` one:

| Widget | `horizontal` | `vertical` |
|---|---|---|
| `Stack` | Each child within the padding; `"center"` | The same; `"center"` |
| `Row` | The children as a group, when width remains; `"start"` | Each child on the cross axis; `"center"` |
| `Column` | Each child on the cross axis; `"center"` | The children as a group, when height remains; `"start"` |

```ts
const title = element(new Label("Inbox"), {
  // As wide as the row allows, and as high as a line of text.
  sizing: { width: "fill", height: "fit" },
});
const photo = element(new Image("/images/me.jpg"), {
  sizing: Sizing.fixed(48, 48),
});
const header = element(
  new Row({ gap: 12, padding: Insets.symmetric(16, 8), vertical: "end" }),
  { sizing: { width: "fill", height: 64 }, children: [photo, title] },
);
```

## Style

A `Style` is a plain object with the properties of the widget's root
layer that neither layout nor the widget owns. All are optional:

| Property | Value |
|---|---|
| `backgroundColor` | A `Color`: `hex(0x2f6fed)`, `rgba(red, green, blue, alpha)` with components from 0 to 1, `TRANSPARENT`. `brighter(color, 3)` is brighter than white on an HDR screen |
| `backgroundGradient` | `linearGradient(start, end, ...stops)` or `radialGradient(center, radius, ...stops)`, in fractions of the frame, each stop `[position, color]`, at most 8. Drawn over the background color. `GRADIENT_NONE` removes it |
| `backgroundImage` | The path of an image on the server the session came from, such as `"/images/photo.jpg"`. An empty path removes it |
| `cornerRadius` | The radius of the corners. Children are not clipped by it unless `clipsChildren` is set |
| `shadow` | `shadow(color, offsetX, offsetY, radius)` |
| `opacity` | From 0 to 1, for the widget and its subtree |
| `transform` | `{ translate: [x, y, z], rotateX, rotateY, rotateZ, scale: [x, y], anchor: [x, y] }`, angles in degrees, the anchor in fractions of the frame; omitted fields default to those of `IDENTITY` |
| `childPerspective` | The perspective distance for the children, which gives their 3D transforms depth; 0 for none |
| `childLight` | A `Light` for the descendants: `{ direction: [x, y, z], diffuse, ambient, specular, shininess, highlightBrightness }`. `LIGHT_NONE` removes it |
| `backfaceVisible` | Whether the layer shows when its back faces the screen |
| `blendMode` | `BlendMode.NORMAL` or `BlendMode.ADD` |
| `subtreeEffect` | Renders the widget and its subtree offscreen as one image, through an effect, such as `lens(0.5)`; see [offscreen subtrees](offscreen-subtrees.md). `SUBTREE_EFFECT_NONE` removes it |
| `pointerTransparent` | Presses pass through the widget's own layer to what lies beneath; its children are still hit-tested |
| `clipsChildren` | The layer clips its descendants to its frame and corners |

```ts
const card = element(new Stack({ padding: Insets.all(16) }), {
  style: {
    backgroundColor: hex(0x1f4fb5),
    backgroundGradient: linearGradient(
      [0, 0],
      [0, 1],
      [0, hex(0x2f6fed)],
      [1, rgba(0.18, 0.44, 0.93, 0)],
    ),
    cornerRadius: 16,
    shadow: shadow(rgba(0, 0, 0, 0.4), 0, 8, 24),
    transform: { rotateZ: -2, scale: [1.05, 1.05] },
  },
  children: new Label("Hello", { color: hex(0xffffff) }),
});
```

- Only the properties a style names are set. A property that a later
  view no longer names keeps its value: to reset it, name it with its
  default, such as `opacity: 1`.
- The transform and the opacity do not affect layout. A widget can be
  translated, rotated, or faded without its neighbors moving.
- A style cannot set the frame, which layout owns, or text, which
  `Label` and `Button` own.

## Animation

Animations run on the display. The app specifies a value's target and
the duration; it sends nothing while the animation plays.

A `Transition` is a plain object:

```ts
const FADE: Transition = { durationMs: 250, easing: easing.EASE_OUT };
```

| Field | Meaning |
|---|---|
| `durationMs` | The duration of one iteration, an integer number of milliseconds |
| `delayMs` | The delay before it starts; defaults to 0 |
| `easing` | A `CubicBezier`; defaults to linear. `easing.LINEAR`, `EASE_IN`, `EASE_OUT`, `EASE_IN_OUT`, and `EASE_OUT_BACK`, which overshoots, or `{ x1, y1, x2, y2 }` |
| `plays` | The iteration count, or `"forever"`; defaults to 1 |
| `autoreverse` | Whether each iteration plays forward and then in reverse |

Given to `element` as `animate`, a transition animates what would
otherwise change immediately when a later view differs:

- **The style.** Opacity, background color, transform, child
  perspective, shadow, and corner radius animate. The other properties
  are still set immediately, and so is the first view's style.
- **The widget's own values**, such as a slider's knob gliding to a
  value the app set, or a label's color. The
  [widget reference](widget-reference.md) lists what each widget
  animates.
- **The frames of its children**: see [below](#layout-that-animates).

```ts
const banner = element(new Stack({ padding: Insets.all(12) }), {
  style: {
    backgroundColor: selected ? hex(0x2f6fed) : hex(0x2a3140),
    opacity: 1,
    transform: { translate: [0, 0, 0] },
  },
  // A later view with another color fades to it.
  animate: FADE,
  // The widget appears from above, fading in.
  enterFrom: { opacity: 0, transform: { translate: [0, -20, 0] } },
  children: new Label("Saved", { color: hex(0xffffff) }),
});
```

`enterFrom` makes a new widget appear: the properties it names start at
its values and animate to those of `style`, with the transition given
as `animate`. Only properties that `style` names too animate, which is
why the example names an opacity of 1. To make a widget appear again,
give its view a new key, so that a new widget is built.

To animate only some changes, set `animate` conditionally:
`animate: this.fromApp ? GLIDE : undefined`.

The app is not notified when an animation ends. If it must act then, it
schedules a message after the transition's duration with
[`commands.after`](#commands-timers-and-ticks).

### Layout that animates

A widget that lays out children, a `Stack`, `Row`, `Column`, or `Grid`,
owns their frames. With `animate` on its view, its children slide to
their new positions when one is added, removed, or resized. A layout
widget inside it that has no transition of its own slides its children
the same way. A child's first frame is set immediately, and so is every
frame when the viewport changes.

`itemsEnterFrom` makes each child that is added later enter from a
style, and `itemsExitTo` makes each child that is removed exit to one,
both with the transition given as `animate`, while the others slide.
Only the style's opacity and transform are used. The children the widget
is built with do not enter. A child that is exiting no longer receives
presses.

```ts
const list: View<Msg> = element(new Column({ gap: 8 }), {
  // The rows slide to their new places.
  animate: FADE,
  // A row that is added grows in, and one that is removed fades away.
  itemsEnterFrom: { opacity: 0, transform: { scale: [0.85, 0.85] } },
  itemsExitTo: { opacity: 0 },
  children: new Keyed(
    tasks.map((task): [number, View<Msg>] => [
      task.id,
      new Button(task.title, BUTTON, {
        onTap: { kind: "remove", id: task.id },
      }),
    ]),
  ),
});
```

The rows need keys: in a plain array a view reuses the widget at its
index, so nothing would move.

## Commands, timers, and ticks

`update` gets a second argument, `commands`, for side effects besides
changing the state:

| Command | Effect |
|---|---|
| `commands.after(delayMs, message)` | Sends the app `message` after the delay, up to 10 ms late |
| `commands.scrollTo(id, offset)` | Scrolls a scroll view; see [Scrolling](#scrolling) |
| `commands.glideTo(id, offset, transition)` | The same, with a transition |

The app holds no timer itself. A message for something that may be
superseded identifies which one it is for, so that a stale one can be
detected:

```ts
type SaverMsg =
  | { readonly kind: "save" }
  /** The notice of save number `save` has been shown long enough. */
  | { readonly kind: "hide"; readonly save: number };

export class Saver implements App<SaverMsg> {
  /** How many times Save was tapped, and whether the notice shows. */
  private saves = 0;
  private notice = false;

  update(message: SaverMsg, commands: Commands<SaverMsg>): void {
    switch (message.kind) {
      case "save":
        this.saves += 1;
        this.notice = true;
        commands.after(2000, { kind: "hide", save: this.saves });
        break;
      case "hide":
        // A later save keeps the notice until its own timer is due.
        if (message.save === this.saves) {
          this.notice = false;
        }
        break;
      default:
        unreachable(message);
    }
  }

  view(): View<SaverMsg> {
    return element(new Column({ gap: 8 }), {
      children: [
        new Button("Save", BUTTON, { onTap: { kind: "save" } }),
        this.notice && new Label("Saved"),
      ],
    });
  }
}
```

An app that changes with time by itself has a `tickInterval`, in
milliseconds, and a `tick`, which changes the state. `view` is called
again after every tick. Return `undefined` from `tickInterval` while
there is nothing to do, so that the app stays idle.

```ts
export class Stopwatch implements App<never> {
  private seconds = 0;

  update(): void {}

  tickInterval(): number {
    return 1000;
  }

  tick(): void {
    this.seconds += 1;
  }

  view(): View<never> {
    return new Label(`${this.seconds} s`);
  }
}
```

Do not animate with ticks: give the display a transition instead. A
tick is for state that changes, such as a clock's.

### Messages from outside the display

Anything that does not come from a widget or a timer, such as the
response to a request or a line on the app's own connection, reaches the
app through `connect`. The library calls it once, before the first
`view`, with `send`. A message sent at any time is handled like a
widget's: `update` runs, the widgets are reconciled with the new view,
and the display is updated immediately. Messages are handled in FIFO
order, and a queued one is handled before a message that a widget sends
later.

```ts
type QuoteMsg =
  | { readonly kind: "load" }
  | { readonly kind: "loaded"; readonly text: string };

export class Quote implements App<QuoteMsg> {
  private text = "";
  private send: (message: QuoteMsg) => void = () => {};

  /** `load` fetches a quote from wherever the app keeps them. */
  constructor(private readonly load: () => Promise<string>) {}

  connect(send: (message: QuoteMsg) => void): void {
    this.send = send;
  }

  update(message: QuoteMsg): void {
    switch (message.kind) {
      case "load":
        // The answer comes later, as a message of its own.
        void this.load().then((text) => this.send({ kind: "loaded", text }));
        break;
      case "loaded":
        this.text = message.text;
        break;
      default:
        unreachable(message);
    }
  }

  view(): View<QuoteMsg> {
    return element(new Column({ gap: 8 }), {
      children: [
        new Label(this.text),
        new Button("Another", BUTTON, { onTap: { kind: "load" } }),
      ],
    });
  }
}
```

An app also has an optional `viewportChanged(viewport)`, called with
`[width, height]` at the start, before `connect` and so before any
message, and whenever the size changes. Layout
fits the widgets without it; it is only for an app that computes
something from the size itself.

## Scrolling

A `ScrollView` shows a part of its one child, along one axis,
`"vertical"` or `"horizontal"`, and clips it. The display scrolls it
locally, with momentum and rubber-banding at the ends, for touch, a
mouse, or a wheel. A press on the content still reaches its widgets,
unless the pointer moves along the axis first.

The scroll offset is the display's state, not the app's, and the view
does not describe it. The app changes it with a command. For that it
creates a `ScrollId`, keeps it in its state, and passes it to the view
and to the command:

```ts
type LogMsg = { readonly kind: "top" };

export class Log implements App<LogMsg> {
  /** Names the scroll view, for the command that scrolls it. */
  private readonly scroll = ScrollId.create();
  private readonly lines = Array.from({ length: 100 }, (_, n) => `Line ${n}`);

  update(_message: LogMsg, commands: Commands<LogMsg>): void {
    commands.glideTo(this.scroll, 0, FADE);
  }

  view(): View<LogMsg> {
    const lines = element(new Column({ gap: 4, horizontal: "start" }), {
      sizing: { width: "fill", height: "fit" },
      children: this.lines.map((line) => new Label(line)),
    });
    return element(new Column({ gap: 8 }), {
      sizing: Sizing.FILL,
      children: [
        new Button("Top", BUTTON, { onTap: { kind: "top" } }),
        element(new ScrollView("vertical", { id: this.scroll }), {
          sizing: Sizing.FILL,
          children: lines,
        }),
      ],
    });
  }
}
```

The offset is in logical pixels from the start, and is clamped to the
scrollable range. A command applies to the content as it is after the
update, so it can scroll to a row the same update adds. It is ignored
while a touch holds the content.

Give the scroll view a size, such as `Sizing.FILL`, and let its child
fill across the axis and fit along it.

## Writing a widget

Most new parts of a UI are functions that return a view. A new widget is
for what views cannot express: drawing with layers of its own, a layout
no widget offers, or handling the pointer itself.

A widget implements `Widget<Msg>`, and `WidgetView<Msg>` to be used in
a view. Only `measure`, `makeWidget`, and `reconcileWidget` are
required:

| Method | Called |
|---|---|
| `mount(ui, layer)` | Once, when the widget joins the tree, with its root layer: the time to create its own layers under it |
| `measure(cx, constraints)` | To get the widget's size within `constraints`; it measures its children with `cx.measure(child, constraints)` |
| `place(cx, size)` | With the size `measure` gave, to place its children with `cx.place(child, x, y)` and its own layers with `cx.setFrame(layer, frame)` |
| `pointer(cx, event)` | For a press or a movement over the widget, and every event of a pointer it captured. It returns `"ignored"`, to offer the event to the parent, `"handled"`, or `"capture"`, for a press, to get the pointer's later events wherever they happen |
| `intercept(cx, event)` | Before a descendant sees a press, or a movement of a pointer it captured; returning true takes the pointer, as a scroll view does |
| `hover(cx, inside)` | When a pointer that is not down enters or leaves |
| `gesture(cx, event)` | When the display changed a gesture value on one of the widget's layers |
| `tickInterval()`, `tick(cx)` | Periodically, while `tickInterval` returns an interval |
| `unmount(ui)` | When the widget is removed, before its layers are |
| `flexible()` | Once: whether it takes a share of the remaining space in a row or a column, as a `Spacer` does |
| `edit(borrowed)` | To get the widget's editor, a class that extends `WidgetMut` |
| `makeWidget()` | For a view: makes the widget that joins the tree |
| `reconcileWidget(previous, widget, transition)` | For a view: changes `widget`, the editor of a widget that matches `previous`, to match this description |

```ts
/** What a meter is made with, besides its value and its color. */
export interface MeterOptions<Msg> {
  /** The message the meter sends when tapped, if any. */
  readonly onTap?: Msg;
}

/** A bar that is filled as far as its value says, from 0 to 1, and may
 * send a message when tapped. */
export class Meter<Msg> implements WidgetView<Msg> {
  readonly value: number;
  readonly color: Color;
  readonly options: MeterOptions<Msg>;
  private readonly press = new Press();
  /** The layer of the filled part, made when the widget is mounted. */
  private fill: LayerId | undefined;

  constructor(value: number, color: Color, options: MeterOptions<Msg> = {}) {
    this.value = Math.min(Math.max(value, 0), 1);
    this.color = color;
    this.options = options;
  }

  mount(ui: SceneProxy, layer: LayerId): void {
    ui.set(layer, { backgroundColor: rgba(1, 1, 1, 0.15), cornerRadius: 4 });
    this.fill = ui.createLayer({
      backgroundColor: this.color,
      cornerRadius: 4,
      pointerTransparent: true,
    });
    ui.setChildren(layer, [this.fill]);
  }

  measure(_cx: LayoutCx, constraints: Constraints): Size {
    // 200 by 8, unless the parent or the sizing allows only another size.
    return Constraints.constrain(constraints, size(200, 8));
  }

  place(cx: LayoutCx, size: Size): void {
    if (this.fill !== undefined) {
      const filled = rect(0, 0, size.width * this.value, size.height);
      cx.setFrame(this.fill, filled);
    }
  }

  pointer(cx: EventCx<Msg>, event: WidgetPointer): Response {
    const change = this.press.pointer(event);
    if (change?.kind === "pressed") {
      return "capture";
    }
    const { onTap } = this.options;
    if (change?.kind === "released" && change.tapped && onTap !== undefined) {
      cx.send(onTap);
    }
    return change || this.press.isPressed ? "handled" : "ignored";
  }

  edit(borrowed: Borrowed<Meter<Msg>>): MeterMut<Msg> {
    return new MeterMut(borrowed);
  }

  makeWidget(): Meter<Msg> {
    return new Meter(this.value, this.color, this.options);
  }

  reconcileWidget(_previous: Meter<Msg>, widget: MeterMut<Msg>): void {
    widget.setValue(this.value);
    widget.setOptions(this.options);
  }
}

/** A meter borrowed from its tree, to change it. */
export class MeterMut<Msg> extends WidgetMut<Meter<Msg>> {
  setValue(value: number): void {
    if (this.widget.value !== value) {
      this.state.value = value;
      // Layout places the filled part again.
      this.requestLayout();
    }
  }

  setOptions(options: MeterOptions<Msg>): void {
    this.state.options = options;
  }
}
```

What the example shows:

- **A description is not the widget.** The object an app makes in `view`
  is only diffed; `makeWidget` makes the instance that joins the tree.
  So a widget's internal state, such as its layers and its `Press`,
  belongs to that instance, and `reconcileWidget` copies over everything
  the description specifies.
- **`reconcileWidget` runs after every message**, for every widget. It
  changes only what differs, through the editor's setters, which
  compare first.
- **The editor is how a widget changes.** It extends `WidgetMut<T>`:
  `this.widget` is the widget, `this.state` the same with its `readonly`
  properties writable, `this.ui` the layers, and `this.layer` the root
  layer. A setter that may change the widget's size or its layers'
  frames calls `this.requestLayout()`.
- **Frames are set in `place`** with `cx.setFrame`, which changes the
  widget's own layers as the widget's frame changes: with the layout
  transition of its parent, or at once. `cx.transition` is that
  transition.
- **Messages go out through `cx.send(message)`.** A widget that sends
  none implements `WidgetView<never>` and fits every app.
- **`Press` tracks a tap** and `Drag` a drag, for any widget: pass them
  each pointer event, capture the pointer when they report `"pressed"`,
  and act on what they report.

A widget's root layer is also what the view's `style` is set on, so a
widget that draws on its root layer, as the meter gives it a
background, shares it with the style.

In a view, it is used like any other widget:

```ts
type DownloadMsg = { readonly kind: "pause" };

export function download(done: number): View<DownloadMsg> {
  return element(new Meter(done, hex(0x32d74b), { onTap: { kind: "pause" } }), {
    sizing: { width: "fill", height: 8 },
    // The filled part grows with the layout transition.
    animate: FADE,
  });
}
```

A widget with widget children measures and places them and leaves the
rest to the views: the cards demo's `Card` lays its two faces over each
other, and the faces are labels given to it as `children`.

## Drawing with layers

Everything a widget shows is made of layers: rectangles in a tree, each
with a frame in its parent's coordinates, a background, text, a
transform, and more.
[Widgets, layers, and the scene graph](scene-graph.md) describes them,
and how they are rendered and hit-tested. An app uses them in three
places.

### Layers in a view

`Layers` is a widget whose layers the app describes itself, for what no
widget draws. It takes the `Props` of one layer each, the last on top,
with frames in the widget's coordinates. `Props` are a style's
properties and three more: `frame`, `text`, and `textColor`.

```ts
const white = hex(0xffffff);
const glow = element(
  new Layers([
    { frame: rect(0, 0, 120, 120), backgroundColor: hex(0x101420) },
    {
      frame: rect(20, 20, 80, 80),
      opacity: lit ? 1 : 0.2,
      // Brighter than white on an HDR screen, and fading out to nothing.
      backgroundGradient: radialGradient(
        [0.5, 0.5],
        [0.5, 0.5],
        [0, brighter(white, 3)],
        [1, rgba(1, 1, 1, 0)],
      ),
    },
  ]),
  { sizing: Sizing.fixed(120, 120), animate: FADE },
);
```

A later view changes the properties that differ, with the transition
given as `animate` if there is one, and adds or removes layers at the
end.

### Layers in a widget

A widget's `mount` gets the `SceneProxy` and creates layers under its
root layer, as the meter above does.

### An app of layers

A `SceneGraphApp` has no widgets, no layout, and no messages. It builds
layers and handles pointer events. It is for an app that is one drawing,
and every other kind of app runs as one.

```ts
const PRESS: Transition = { durationMs: 50 };
const RELEASE: Transition = { durationMs: 250, easing: easing.EASE_OUT };
const TURN: Transition = { durationMs: 400, easing: easing.EASE_OUT_BACK };

/** A square that dims while it is pressed, and turns when tapped. */
export class Square implements SceneGraphApp {
  private square: LayerId | undefined;
  private turned = false;

  start(ui: SceneProxy): void {
    const [width, height] = ui.viewport;
    const root = ui.createLayer({
      frame: rect(0, 0, width, height),
      backgroundColor: hex(0x0e1116),
    });
    const square = ui.createLayer({
      frame: rect(width / 2 - 60, height / 2 - 60, 120, 120),
      backgroundColor: hex(0x2f6fed),
      cornerRadius: 16,
    });
    // The display dims the square by itself, as soon as it is pressed.
    ui.setLooks(square, undefined, new Look({ opacity: 0.6 }, PRESS, RELEASE));
    ui.setChildren(root, [square]);
    ui.setRoot(root);
    this.square = square;
  }

  viewportChanged(ui: SceneProxy): void {
    // The simplest way to fit a new size: build everything again.
    this.start(ui);
  }

  pointer(ui: SceneProxy, event: PointerEvent): void {
    const { square } = this;
    if (event.phase !== "up" || square === undefined) {
      return;
    }
    if (event.layer === undefined || !ui.isWithin(event.layer, square)) {
      return;
    }
    this.turned = !this.turned;
    const transform = { rotateZ: this.turned ? 90 : 0 };
    ui.animate(square, { transform }, TURN);
  }
}
```

Every method gets the `SceneProxy`, a proxy for the scene graph. All
changes an app makes during one call reach the display as one
transaction.

| `SceneProxy` | Effect |
|---|---|
| `viewport` | The size of the drawing area, `[width, height]` |
| `createLayer(props)` | Creates a layer, with no parent, and returns its `LayerId` |
| `set(layer, props)` | Sets properties immediately |
| `animate(layer, to, transition)` | Animates properties to new values. Text, a background image, the blend mode, and boolean properties cannot be animated, and throw |
| `animateFrom(layer, from, to, transition)` | The same, from given values |
| `animateThrough(layer, from, keyframes, to, transition)` | The same, through keyframes |
| `setChildren(parent, children)` | Replaces a layer's children, back to front |
| `setRoot(layer)` | Makes a layer the root of what is shown |
| `remove(layer)` | Removes a layer and its descendants |
| `setLooks(layer, hover, pressed)` | What the display shows by itself while a pointer hovers over the layer or presses it |
| `setGestureValue(handle, gesture)` | A value the display drags by itself |
| `isWithin(layer, ancestor)` | Whether a layer is another or inside it; safe with the IDs the display reports |

| `SceneGraphApp` | Called |
|---|---|
| `start(ui)` | Once, to build the UI. Required |
| `viewportChanged(ui)` | When the drawing area changed size |
| `pointer(ui, event)` | For each pointer event: its `phase`, `"down"`, `"move"`, `"up"`, `"cancel"`, or `"leave"`, its position, and the deepest `layer` under it |
| `gesture(ui, event)` | When a pointer changed a gesture value |
| `tickInterval()`, `tick(ui)` | Periodically |
| `onWake(wake)` | Once, before `start`, with a callback the app calls to be ticked immediately |

A `Look` is how the display renders a layer while a pointer is on it,
without a round trip to the app: values that override the layer's own,
and the transitions to and from them. It may set only opacity,
background color, text color, transform, and shadow. A button's pressed
color is one.

A `GestureValue` is a number from 0 to 1 that the display changes by
itself while a pointer drags on a layer, its handle, and that bound
layers follow: a slider's knob, a toggle, and a scroll view's content
are all moved by one. [Direct manipulation](direct-manipulation.md)
explains them.

```ts
/** A knob that the display moves along a track with the finger. */
export class Knob implements SceneGraphApp {
  /** Where the knob is, from 0 to 1, as the display last said. */
  value = 0;

  start(ui: SceneProxy): void {
    const track = ui.createLayer({
      frame: rect(40, 40, 240, 40),
      backgroundColor: hex(0x2a3140),
      cornerRadius: 20,
    });
    const knob = ui.createLayer({
      frame: rect(0, 0, 40, 40),
      backgroundColor: hex(0xffffff),
      cornerRadius: 20,
    });
    ui.setChildren(track, [knob]);
    ui.setRoot(track);
    // The knob's center follows the pointer from x = 20 to x = 220 in the
    // track, and settles on the nearer end when released.
    const gesture = GestureValue.horizontal(20, 220, this.value)
      .snapPoints([0, 1])
      .transition(RELEASE)
      .bind(
        knob,
        { transform: { translate: [0, 0, 0] } },
        { transform: { translate: [200, 0, 0] } },
      );
    ui.setGestureValue(track, gesture);
  }

  gesture(_ui: SceneProxy, event: GestureEvent): void {
    this.value = event.value;
  }
}
```

| `GestureValue` | Effect |
|---|---|
| `GestureValue.horizontal(start, end, value)`, `.vertical(...)` | The value follows the pointer's x, or y, in the handle's coordinates: 0 at `start`, 1 at `end` |
| `.bind(layer, atStart, atEnd)` | The layer shows `atStart` at 0 and `atEnd` at 1, and interpolates in between. Both set the same properties, of those a look may set |
| `.relative()` | The value moves as far as the pointer moves, instead of jumping to it |
| `.snapPoints(points)` | It settles on the nearest point when released |
| `.tapToNextSnapPoint()` | A tap moves it to the next point, as a toggle flips |
| `.transition(transition)` | How it moves when no pointer drags it |
| `.momentum(Deceleration.NORMAL)` | It moves on when released while moving, as scrolling does |
| `.wheel()` | A wheel moves it |
| `.rubberBand(length)` | It can be dragged beyond its ends, and springs back |

Each method returns a new value. `Keyframes` are the values an
animation passes through on its way, by their offsets from 0 to 1:

```ts
const scale = (by: number) => ({ transform: { scale: [by, by] } }) as const;
const through = new Keyframes().at(0.6, scale(1.2)).at(0.8, scale(0.95));
ui.animateThrough(layer, scale(0), through, scale(1), { durationMs: 500 });
```

## Testing

`Bench`, from `viewwire/testing`, runs an app on the display's real
scene, the code the web display runs, compiled to WebAssembly. It
validates everything the app sends exactly as a display does, hit-tests
presses, moves gesture values, and reports what is drawn. A test taps
what the user would tap and reads what the user would read:

```ts
import { expect, test } from "bun:test";
import { Bench } from "viewwire/testing";
import { Counter } from "./counter.ts";

test("the counter counts taps, and resets", () => {
  const bench = new Bench(new Counter());
  expect(bench.texts()).toEqual(["0", "+1", "+10"]);

  bench.tapText("+10");
  bench.tapText("+1");
  expect(bench.texts()).toEqual(["11", "+1", "+10", "Reset"]);

  bench.tapText("Reset");
  expect(bench.texts()[0]).toBe("0");
});

test("the count is drawn above the buttons, in the middle", () => {
  const bench = new Bench(new Counter(), 400, 300);
  const [x, y, width] = bench.rectOf("0");
  expect(x + width / 2).toBe(200);
  expect(y).toBeLessThan(bench.rectOf("+1")[1]);
});
```

| `Bench` | Effect |
|---|---|
| `new Bench(app, width, height)` | Starts the app; the viewport defaults to 800 by 600 |
| `texts()` | The texts drawn now, in drawing order |
| `rectOf(text)` | Where the first such text is drawn, `[x, y, width, height]`; throws if it is not |
| `draw()` | Everything drawn, in order: each a `Drawn` with a `kind`, `"fill"`, `"gradient"`, `"text"`, `"image"`, `"shadow"`, and its `rect`, `color`, `text`, `opacity`, and more |
| `tapText(text)`, `tap(x, y)` | Presses and releases |
| `drag(from, to)` | Presses, moves, and releases, slowly enough that nothing is flung |
| `pointer(phase, x, y, pointerId)` | One pointer event |
| `now` | The display's time, in milliseconds: add to it to let animations play |
| `tick()` | Ticks the app once |
| `expire()` | Fires the timers scheduled with `commands.after`, removes exiting widgets, and ticks |
| `resize(width, height)` | Gives the display another viewport |
| `display.layerCount` | How many layers the display holds: the same before and after means nothing leaked |
| `operationCount` | How many operations the app has sent: the difference across an event is how much it changed |

A widget that has just entered with `enterFrom` or `itemsEnterFrom` is
still transparent at the same `now`: add to `now` before reading what
is drawn.

Keep what can be tested without a display, such as the calculator's
arithmetic, in a module that imports nothing from `viewwire`, and test
it directly.

## Packages and building

An app has no dependency but `viewwire`, and needs none: no framework,
no bundler configuration. Its toolchain is [Bun](https://bun.sh), at the
version WireOS pins, and the TypeScript compiler for type checking.

An app is a directory in a repository of apps:

```
calculator/
  package.json     "type": "module"; devDependencies: typescript and @types/bun only
  tsconfig.json    strict, module nodenext, noEmit, allowImportingTsExtensions
  src/main.ts      await serveOnStdin(new Calculator())
  src/calculator.ts
  test/calculator.test.ts
```

`viewwire` is not installed from a registry. The app resolves it through
a symlink, `node_modules/viewwire`, to the `ts` directory of a checkout
of this repository. The library's `package.json` exports TypeScript
source, so nothing is built first. In a repository of apps,
`scripts/typescript.sh` creates the symlink for every app, to the
ViewWire in `VIEWWIRE_DIR`, after running the library's
`ts/scripts/prepare.sh`, which installs the library's one dependency;
with `--testing`, it also builds the scene that `viewwire/testing`
needs. By hand:

```sh
"$VIEWWIRE_DIR/ts/scripts/prepare.sh" --testing
mkdir -p calculator/node_modules
ln -sfn "$VIEWWIRE_DIR/ts" calculator/node_modules/viewwire
```

Import paths include the file extension, `./counter.ts`, and types are
imported with `type`, as the examples do.

| Import | Holds |
|---|---|
| `viewwire` | Everything in this document |
| `viewwire/testing` | `Bench` |
| `viewwire/protocol` | The protocol's messages, which an app does not need |

An app is checked and built with:

```sh
bun fmt --check src test
bun lint src test
bun run tsc
bun test
bun build --compile --minify src/main.ts --outfile "$DIR/bin/calculator"
```

`bun build --compile` produces a single executable that bundles Bun and
the app's code, so that nothing but the binary needs to be in the app's
sandbox. The repository's `scripts/check.sh` and `scripts/build.sh DIR`
run these for every app, and WireOS's `scripts/make-world.sh` calls
them; see `builtin-apps` for a repository to copy.

## For those who knew the Rust API

The widgets were written in Rust first, in `viewwire-sdk`. They were
removed after version 0.3.0, once the TypeScript ones had replaced them
(see `Unreleased` in the [changelog](../CHANGELOG.md)); the crate keeps
the layer level. The design is the same, and is described in
[Widgets](widgets.md). For someone reading code written with the Rust
widgets, what differs:

| Rust | TypeScript |
|---|---|
| Builders: `Column::new().gap(8.0)` | Options objects: `new Column({ gap: 8 })` |
| `ViewExt`: `.children(...).sizing(...).style(...)` | `element(widget, { children, sizing, style })` |
| A tuple, a `Vec`, or an `Option` of views; `AnyView` | An array; `undefined` or `false`; no type erasure is needed |
| `Style::new().opacity(0.5)`, `Transform`, `Color` as structs with methods | Plain objects: `{ opacity: 0.5 }`, `{ rotateZ: 90 }`, `hex(0xff0000)` |
| `Transition::new(250, easing::EASE_OUT)`, and `Duration` for a timer's delay | `{ durationMs: 250, easing: easing.EASE_OUT }`; every time is a number of milliseconds |
| Enums: `Length::Fill`, `Align::Center`, `Response::Capture` | Strings: `"fill"`, `"center"`, `"capture"` |
| `enum Msg` with `match` | A union of objects with `kind`, and `switch` ending in `unreachable` |
| Panics on values the display would reject | Thrown errors, where the value is given |
| `on_change(\|value\| Msg::Volume(value))` | `onChange: (value) => ({ kind: "volume", value })` |
| `snake_case` methods, `scroll_to` | `camelCase`, `scrollTo` |
| `impl WidgetView`, whose `type Widget` is what `make_widget` makes | `implements WidgetView<Msg>`: usually one class is the description and, made again by `makeWidget`, the widget; `makeWidget` may also make a widget of another class |
| `impl WidgetMut<'_, Label, M>` for a widget's setters | An editor class that extends `WidgetMut`, returned by the widget's `edit` |
| `AppView`, a widget that ran another app | Removed, and not in TypeScript: running an app inside another is done with layers, with `Embedded` and `RemoteApp`, which stay in Rust for WireOS's launcher service |
| A message type is inferred | A view kept in a variable is given the type `View<Msg>` |

Layout computes in double precision where the Rust widgets computed in
single precision, so a frame may differ from theirs by one ULP of an
`f32`.
