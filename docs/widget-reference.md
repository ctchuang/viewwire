# Widget reference

The widgets of the `viewwire` package, from the most general to the most
specialized, and how an app uses each one in its view. To write an app,
start with [the SDK](sdk.md); for the rationale of their design, see
[Widgets](widgets.md). Every code block here is an example in
[`ts/test/docs`](../ts/test/docs), which the compiler checks and a test
renders.

A widget is constructed with `new`, from its required arguments and an
options object for the rest: `new Column({ gap: 8 })`. Every option is
optional, and so is the object. The tables give each option with its
default, what the widget sends, and the setters of its editor, the
`…Mut` class that an app that
[changes widgets by hand](#changing-widgets-by-hand) gets from `cx.get`.
An app made of views never calls them: its views are diffed, and the
library calls them.

## What every widget can be given

A widget in a view is its own description, such as `new Label("Hi")`.
[`element(widget, options)`](sdk.md#views) gives any of them more:

| Option | Default | Effect |
|---|---|---|
| `children` | None | The widget's children: one view, an array of views, `undefined` or `false` for none, a `Keyed`, or a view in a cell |
| `sizing` | `Sizing.FIT` | How large the widget is along each axis: `"fit"` its content, `"fill"` the space it is given, or a number of pixels; `Sizing.FIT` and `Sizing.FILL` for both, `Sizing.fixed(width, height)` |
| `style` | `{}` | Its root layer's look: opacity, background color, gradient, or image, corner radius, shadow, transform, and [more](sdk.md#style). A property a later view no longer names keeps its value |
| `animate` | None | A `Transition`: changes to its style, to its own colors and values listed below, and to its children's frames animate on the display instead of immediately |
| `enterFrom` | None | When the widget is built, the properties this style names start from its values and animate to those of `style`; give the view a new key to make it enter again |
| `itemsEnterFrom` | None | Each child added later enters from this style's opacity and transform, with the transition given as `animate`; see [Layout](#layout) |
| `itemsExitTo` | None | Each child removed exits to this style's opacity and transform before its layers are removed |

```ts
const badge = element(new Label("New", { color: hex(0xffffff) }), {
  sizing: { width: 64, height: "fit" },
  style: { backgroundColor: hex(0xd7263d), cornerRadius: 8, opacity: 1 },
  animate: { durationMs: 250, easing: easing.EASE_OUT },
  enterFrom: { opacity: 0 },
});
```

Lists of views: an array matches its views to the widgets by index, and
`new Keyed([[key, view], ...])` by key, so that a row keeps its widget,
and its state, when rows are inserted or reordered. `Cell.with` places a
view in a cell of a grid.

## Layout

Widgets that lay out their children. A layout widget owns its children's
frames
([design decision 20](design-decisions.md#20-a-layout-widget-owns-its-childrens-frames-and-animates-them)):
with `animate` on its view, its children slide to their new positions
when one is added, removed, or resized, and the layout widgets inside it
slide theirs the same way unless they have a transition of their own.
Without it, frames change immediately. A child's first frame is always
set immediately, and so is every frame when the viewport changes. To
make rows slide when they are reordered, give them keys with `Keyed`.

A layout widget also decides how its children enter and exit. With
`itemsEnterFrom`, a child added after the widget was built starts at the
style's opacity and transform, such as faded and shrunk, and animates to
its own look; with `itemsExitTo`, a removed child animates to the style
before its layers are removed, while the others already slide into its
place. Both use the transition given as `animate`, and play on an item
layer that the layout widget keeps around each child, so the child's own
style is free to animate too. A child that is exiting no longer receives
presses.

```ts
const list: View<Msg> = element(new Column({ gap: 8 }), {
  animate: { durationMs: 250, easing: easing.EASE_OUT },
  itemsEnterFrom: { opacity: 0 },
  itemsExitTo: { opacity: 0 },
  children: new Keyed(rows),
});
```

An `Align` is `"start"`, `"center"`, or `"end"`. `Insets` are
`Insets.all(space)`, `Insets.symmetric(horizontal, vertical)`,
`Insets.ZERO`, or `{ left, top, right, bottom }`.

### Stack

Shows its children on top of each other, the last on top, each aligned
within its padding. It fits the largest child and the padding. With a
background in its style, a stack is also a panel.

| | |
|---|---|
| View | `new Stack(options)` |
| `padding` | `Insets`; `Insets.ZERO` |
| `horizontal`, `vertical` | `Align`, where each child goes; `"center"` for both |
| Editor | `StackMut`: `setPadding(padding)`, `setAlign(horizontal, vertical)` |

```ts
const panel = element(
  new Stack({
    padding: Insets.all(16),
    horizontal: "start",
    vertical: "end",
  }),
  {
    sizing: Sizing.fixed(320, 180),
    style: { backgroundColor: hex(0x1a1f29), cornerRadius: 16 },
    children: [
      new Image("/images/photo.jpg"),
      new Label("Caption", { color: hex(0xffffff) }),
    ],
  },
);
```

### Row and Column

Lay their children out, left to right or top to bottom, with a gap
between them. A child that fills along the axis, or a `Spacer`, takes an
equal share of the remaining space. A row or column fits its children,
or fills along its axis if one of them does.

| | |
|---|---|
| View | `new Row(options)`, `new Column(options)` |
| `gap` | Space between neighboring children; 0 |
| `padding` | `Insets`; `Insets.ZERO` |
| `horizontal` | `Align`. In a row, where the children go as a group when width remains; `"start"`. In a column, where each child goes on the cross axis; `"center"` |
| `vertical` | `Align`. In a row, where each child goes on the cross axis; `"center"`. In a column, where the children go as a group when height remains; `"start"` |
| Editor | `LinearMut`: `setGap(gap)`, `setPadding(padding)`, `setAlign(horizontal, vertical)` |

```ts
const toolbar: View<Msg> = element(
  new Row({ gap: 8, padding: Insets.symmetric(12, 8) }),
  {
    sizing: { width: "fill", height: "fit" },
    children: [
      new Label("Draft"),
      new Spacer(),
      new Button("Save", BUTTON, { onTap: { kind: "save" } }),
    ],
  },
);
```

### Spacer

Empty space that takes a share of the remaining space in a row or a
column, pushing its neighbors apart.

| | |
|---|---|
| View | `new Spacer()`; it has no options and no editor |

### Grid

Places its children in cells of equal rows and columns, each centered in
its cell. Children fill the cells in order, a row at a time, unless a
view specifies a cell: `Cell.with(Cell.at(row, column), view)`, or
`Cell.with(Cell.span(Cell.at(row, column), rows, columns), view)` for
one that spans several. A grid that fills its space divides it; one that
fits its content makes every row as high, and every column as wide, as
the largest child.

| | |
|---|---|
| View | `new Grid(rows, columns, gap, options)` |
| `padding` | `Insets`; `Insets.ZERO` |
| Throws | If `rows` or `columns` is not a positive integer, and if a cell is outside the grid or spans less than one row or column |
| Editor | `GridMut`: `setCell(child, cell)`, `setLayout(layout, padding)` with a `GridLayout` |

```ts
const grid = element(new Grid(2, 2, 8, { padding: Insets.all(8) }), {
  sizing: Sizing.fixed(200, 120),
  children: [
    new Label("A"),
    new Label("B"),
    Cell.with(Cell.span(Cell.at(1, 0), 1, 2), new Label("Below both")),
  ],
});
```

`GridLayout` is the grid's geometry alone, for code that places layers
itself. It holds no layers.

```ts
const layout = new GridLayout(2, 2, 8);
const frame = layout.frame(rect(0, 0, 208, 108), Cell.at(1, 1));
// frame is { x: 108, y: 58, width: 100, height: 50 }
```

## Content

### Label

One line of text.

| | |
|---|---|
| View | `new Label(text, options)` |
| `font` | A `Font`, `{ family, size, weight, italic }`, each optional; `DEFAULT_FONT`: `"sans-serif"`, 16, 400, upright |
| `alignment` | `HorizontalAlignment.LEFT`, `CENTER`, or `RIGHT`, within the label's frame; `LEFT` |
| `color` | A `Color`; black, `hex(0x000000)` |
| `animate` | The text color is animated; text, font, and alignment change immediately |
| Editor | `LabelMut`: `setText(text)`, `setFont(font)`, `setAlignment(alignment)`, `setColor(color)`, `animateColor(color, transition)` |

Its height fits one line, 1.25 times the font size. Its width, when it
fits its content, is estimated from the number of characters, since the
display measures text with its own fonts
([widgets](widgets.md#text-has-no-measured-size-yet)): a label whose
width matters fills its space or has a fixed width, and is aligned
within it. The text is centered vertically and clipped to the frame.

```ts
const total = element(
  new Label("Total", {
    font: { size: 22, weight: 600 },
    alignment: HorizontalAlignment.RIGHT,
    color: hex(0xe8ecf3),
  }),
  { sizing: { width: "fill", height: "fit" } },
);
```

### Image

An image that the display downloads over HTTP from the server the
session came from, and stretches over the widget. It fills the space it
is given unless its sizing says otherwise, since the app does not know
the image's size.

| | |
|---|---|
| View | `new Image(path)`, such as `new Image("/images/photo.jpg")`; a view with another path shows the other image |
| Editor | `ImageMut`: `setPath(path)` |

```ts
const photo = element(new Image("/images/photo.jpg"), {
  sizing: Sizing.fixed(160, 90),
  style: { cornerRadius: 12 },
});
```

## Controls

Widgets that the user presses or drags. The display shows the pressed
look, and moves a knob with the finger, locally, without a round trip to
the app
([design decisions 11 to 13](design-decisions.md#11-the-display-shows-hover-and-pressed-looks-by-itself)).

### Button

Centered text on a background, which sends a message when tapped. It is
one layer; its shape comes from its style, such as a corner radius.

| | |
|---|---|
| View | `new Button(text, style, options)` |
| `style` | A `ButtonStyle`, required: `{ background, pressedBackground, text }`, three colors |
| `font` | A `Font`; `DEFAULT_FONT` |
| `padding` | Space between the text and the edges; `Insets.symmetric(16, 8)` |
| `onTap` | The message to send; if omitted, the button sends none |
| Sends | The `onTap` message, when a press is released over it |
| `animate` | New colors change with the view's transition; without it, with the button's own of 150 ms |
| Editor | `ButtonMut`: `setText(text)`, `setFont(font)`, `setPadding(padding)`, `setStyle(style)`, `animateStyle(style, transition)`, `setOnTap(message)`, `clearOnTap()` |

```ts
const style: ButtonStyle = {
  background: hex(0x2f6fed),
  pressedBackground: hex(0x1f4fb5),
  text: hex(0xffffff),
};
const save: View<Msg> = element(
  new Button("Save", style, {
    font: { size: 17, weight: 600 },
    padding: Insets.symmetric(24, 12),
    onTap: { kind: "save" },
  }),
  { style: { cornerRadius: 12 } },
);
```

### Slider

Chooses a value from 0 to 1 by dragging a knob along a track, or by
pressing the track where the value should be. It is 200 wide unless its
sizing says otherwise, and 28 high, `KNOB_SIZE`.

| | |
|---|---|
| View | `new Slider(value, style, options)`; a value outside 0 to 1 is clamped |
| `style` | A `SliderStyle`, required: `{ track, fill, knob }`, the colors of the track right of the knob, the track left of it, and the knob |
| `onChange` | `(value: number) => Msg`, which builds the message; if omitted, the slider sends none |
| Sends | `onChange(value)` each time the value changes |
| `animate` | The knob glides to a value the app sets, and new colors are animated; a drag still moves the knob immediately |
| Editor | `SliderMut`: `setValue(value)`, `animateValue(value, transition)`, `setStyle(style)`, `animateStyle(style, transition)`, `setOnChange(onChange)`; none of them sends a message |

The view always takes the value in the app's state, which follows the
display with each message.

```ts
const colors = {
  track: hex(0x3a4254),
  fill: hex(0x2f6fed),
  knob: hex(0xffffff),
};
const slider: View<Msg> = element(
  new Slider(volume, colors, {
    onChange: (value) => ({ kind: "volume", value }),
  }),
  { sizing: { width: "fill", height: "fit" }, animate: GLIDE },
);
```

### Toggle

A switch that is on or off, which flips when tapped, and whose knob can
be dragged across. It is 52 by 32.

| | |
|---|---|
| View | `new Toggle(on, style, options)` |
| `style` | A `ToggleStyle`, required: `{ off, on, knob }`, the colors of the track when off and when on, and of the knob |
| `onChange` | `(on: boolean) => Msg`, which builds the message; if omitted, the toggle sends none |
| Sends | `onChange(on)` each time it flips |
| `animate` | The knob slides with the view's transition instead of the toggle's own 200 ms, for taps as well as values the app sets, and the knob's color is animated; the track's colors change immediately |
| Editor | `ToggleMut`: `setOn(on)`, `animateOn(on, transition)`, `setStyle(style)`, `animateStyle(style, transition)`, `setOnChange(onChange)`; none of them sends a message |

```ts
const colors = { off: hex(0x3a4254), on: hex(0x32d74b), knob: hex(0xffffff) };
const toggle: View<Msg> = new Toggle(muted, colors, {
  onChange: (on) => ({ kind: "mute", on }),
});
```

## Containers with behavior

### ScrollView

Shows a part of its one child, which touch, a mouse, or a wheel scrolls
along one axis, with momentum after a fling. Dragged or flung beyond an
end, the child rubber-bands and springs back, all on the display. It
clips the child to its frame.

| | |
|---|---|
| View | `new ScrollView(axis, options)`, with `"vertical"` or `"horizontal"`, and one child |
| `id` | A `ScrollId` from `ScrollId.create()`, which identifies the view for commands; none |
| Throws | If it has more than one child |
| Editor | `ScrollViewMut`: `scrollTo(offset)`, `glideTo(offset, transition)` |
| Notes | The view describes only the axis and the ID. The scroll offset is the display's state, not the app's, so the app changes it with a command: `commands.scrollTo(id, offset)` immediately, or `commands.glideTo(id, offset, transition)`, with a `ScrollId` the app created, keeps in its state, and passed to the view ([design decision 18](design-decisions.md#18-an-update-asks-for-commands-and-effects-are-state-where-they-can-be)). A view with another axis scrolls back to the start |

```ts
// In the app's state: const scroll = ScrollId.create();
const feed = element(new ScrollView("vertical", { id: scroll }), {
  sizing: Sizing.FILL,
  children: element(new Column({ gap: 8 }), {
    sizing: { width: "fill", height: "fit" },
    children: lines.map((line) => new Label(line)),
  }),
});
// In update, at once or with a transition:
commands.scrollTo(scroll, 0);
commands.glideTo(scroll, 0, GLIDE);
```

## Specialized

### Particles

Glowing particles that drift and breathe over the widget's area, for a
background; presses pass through them. They can burst off the area and
gather back. The widget fills the space it is given unless its sizing
says otherwise.

| | |
|---|---|
| View | `new Particles(count, palette, seed, options)`: `count` particles, whose halos take the colors of `palette` in turn; `seed`, an integer, determines their sizes, positions, and timing, deterministically |
| `scattered` | Whether they are scattered off the area; `false`. They burst when it becomes true, and gather back when it becomes false |
| `gatherMs` | The duration of the fade-in when they gather back; 400 |
| Throws | If `palette` is empty |
| Editor | `ParticlesMut`: `burst()`, `gather(fadeMs)` |
| Notes | A later view changes only `scattered`: for another count, palette, or seed, give the view a new key |

```ts
const palette = [hex(0x2f6fed), hex(0xd7263d), hex(0xf3a712)];
const sparks = element(
  new Particles(24, palette, 7, { scattered, gatherMs: 600 }),
  { sizing: Sizing.FILL },
);
```

### AppView

There is no widget that runs another app. The Rust widgets had one,
`AppView`, which was removed with them: embedding apps is done with
layers, in Rust, by WireOS's launcher service
([Apps inside apps](scene-graph.md#apps-inside-apps)).

### Layers

The escape hatch: a widget whose layers the app makes itself, for what
no widget offers. It has no widget children, and fills the space it is
given unless its sizing says otherwise.

| | |
|---|---|
| View | `new Layers(described)`, with the `Props` of one layer each, the last on top: the widget makes one layer for each, with frames in its own coordinates. defaults to `[]` |
| `animate` | A later view changes the properties that differ, with the transition if there is one, and adds or removes layers at the end. A property a later view no longer names keeps its value |
| Throws | If it is given widget children |
| Editor | `LayersMut`: `addLayer(props)`, which returns the new layer, and `setLayers(layers)` with layers the app created with `cx.ui.createLayer` |

```ts
const rule = element(
  new Layers([
    { frame: rect(0, 0, 200, 1), backgroundColor: hex(0x3a4254) },
    { frame: rect(0, 0, 40, 1), backgroundColor: hex(0x2f6fed) },
  ]),
  { sizing: Sizing.fixed(200, 1) },
);
```

## Changing widgets by hand

An app that implements `ImperativeApp<Msg>` instead of `App<Msg>` builds
its widgets in `start` and changes them itself in `update`. It is for
what views cannot describe; whatever such an app forgets to update stays
stale in the UI. `cx.add(widget)` adds a widget and returns a
`WidgetRef`, which carries the widget's class as its type, and
`cx.get(ref)` returns the widget's editor.

```ts
/** An app that changes its widgets by hand. Its one message is "greet". */
export class Greeter implements ImperativeApp<"greet"> {
  private label: WidgetRef<Label> | undefined;

  start(cx: Cx<"greet">): WidgetId {
    this.label = cx.add(new Label("Hello"));
    const button = cx.add(
      new Button<"greet">("Greet", BUTTON, { onTap: "greet" }),
    );
    const column = cx.add(new Column({ gap: 8 }));
    cx.setChildren(column, [this.label, button]);
    return column;
  }

  update(cx: Cx<"greet">): void {
    if (this.label !== undefined) {
      // A LabelMut: the label, borrowed from the tree.
      cx.get(this.label).setText("Hello again");
    }
  }
}
```

| `Cx` | Effect |
|---|---|
| `add(widget)` | Adds a widget, with no parent, and returns its `WidgetRef` |
| `get(ref)` | The widget's editor; `.widget` on it is the widget, to read |
| `setChildren(parent, children)` | Gives a widget its children, in drawing order |
| `setRoot(id)`, `remove(id)` | Makes a widget the one that fills the viewport; removes a widget and its descendants |
| `setSizing(id, sizing)`, `setStyle(id, style)` | What `element` gives a view |
| `animate(id, to, transition)`, `animateFrom(id, from, to, transition)` | Animates a widget's style |
| `setItemEffects(id, enter, exit)` | What `itemsEnterFrom` and `itemsExitTo` give a view |
| `frame(id)`, `viewport` | The frame layout last gave a widget; the size of the drawing area |
| `ui` | The `SceneProxy`, for the layers beneath the widgets |
| `widgets` | The widget tree, a `Widgets`, for the rest, such as `cx.widgets.setLayoutTransition(id, transition)`, which is what `animate` gives a layout widget |

Such an app is not a `SceneGraphApp` by itself: run it as
`serveOnStdin(new ImperativeAdapter(new Greeter()))`.

## Writing a widget

A new widget implements `WidgetView<Msg>`: it measures and places
itself, handles its input, makes the instance that joins the tree, and
reconciles one with a newer description. See
[Writing a widget](sdk.md#writing-a-widget), which builds one. The demo
apps' own widgets, such as the cards, are examples.

A widget that makes layers of its own inside its root layer gives them
their frames in `place` with `cx.setFrame(layer, frame)`: when the
widget's own frame slides or grows with its parent's layout transition,
its layers animate with it, and otherwise change immediately.
`cx.transition` is that transition, for what `setFrame` does not cover.
