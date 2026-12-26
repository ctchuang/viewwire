# Widget reference

The widgets of the `viewwire` package, from the most general to the
most specialized, and how an app uses each one in its view. To write an
app, start with [the SDK](sdk.md); for why the widgets are designed as
they are, see [Widgets](widgets.md). Every block of code here is an
example in [`ts/test/docs`](../ts/test/docs), which the compiler checks
and a test draws.

A widget is made with `new`, from what it must have and an options
object for the rest: `new Column({ gap: 8 })`. Every option may be left
out, and so may the object. The tables give each option with its
default, what the widget sends, and the setters of its editor, the
`…Mut` class that an app that
[changes widgets by hand](#changing-widgets-by-hand) gets from
`cx.get`. An app made of views never calls them: its views are
compared, and the library calls them.

## What every widget can be given

A widget in a view is its own description, such as `new Label("Hi")`.
[`element(widget, options)`](sdk.md#views) gives any of them more:

| Option | Default | Effect |
|---|---|---|
| `children` | None | The widget's children: one view, an array of views, `undefined` or `false` for none, a `Keyed`, or a view in a cell |
| `sizing` | `Sizing.FIT` | How large the widget is along each axis: `"fit"` its content, `"fill"` the space it is given, or a number of pixels; `Sizing.FIT` and `Sizing.FILL` for both, `Sizing.fixed(width, height)` |
| `style` | `{}` | Its root layer's look: opacity, background color, gradient, or image, corner radius, shadow, transform, and [more](sdk.md#style). A property a later view no longer names keeps its value |
| `animate` | None | A `Transition`: changes to its style, to its own colors and values listed below, and to its children's frames animate on the display instead of happening at once |
| `enterFrom` | None | When the widget is built, the properties this style names start from its values and animate to those of `style`; give the view a new key to make it enter again |
| `itemsEnterFrom` | None | Each child added later enters from this style's opacity and transform, with the transition given as `animate`; see [Layout](#layout) |
| `itemsExitTo` | None | Each child removed leaves to this style's opacity and transform before its layers go |

```ts
const badge = element(new Label("New", { color: hex(0xffffff) }), {
  sizing: { width: 64, height: "fit" },
  style: { backgroundColor: hex(0xd7263d), cornerRadius: 8, opacity: 1 },
  animate: { durationMs: 250, easing: easing.EASE_OUT },
  enterFrom: { opacity: 0 },
});
```

Lists of views: an array matches its views to the widgets by position,
and `new Keyed([[key, view], ...])` by key, so that a row keeps its
widget, and its state, when rows are inserted or reordered. `Cell.with`
puts a view in a cell of a grid.

## Layout

Widgets that place their children. A layout widget owns its children's
frames
([design decision 20](design-decisions.md#20-a-layout-widget-owns-its-childrens-frames-and-animates-them)):
with `animate` on its view, its children slide to their new places when
one is added, removed, or resized, and the layout widgets inside it
slide theirs the same way unless they have a transition of their own.
Without it, frames change at once. A child's first frame is always set
at once, and so is every frame when the viewport changes. To make rows
slide when they are reordered, give them keys with `Keyed`.

A layout widget also decides how its children enter and leave. With
`itemsEnterFrom`, a child added after the widget was built starts at
the style's opacity and transform, such as faded and shrunk, and
animates to its own look; with `itemsExitTo`, a removed child animates
to the style before its layers go, while the others already slide into
its place. Both use the transition given as `animate`, and play on an
item layer that the layout widget keeps around each child, so the
child's own style is free to animate too. A child that is leaving no
longer takes presses.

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

Line their children up, left to right or top to bottom, with a gap
between them. A child that fills along the axis, or a `Spacer`, takes
an equal share of the space left over. A row or column fits its
children, or fills along its axis if one of them does.

| | |
|---|---|
| View | `new Row(options)`, `new Column(options)` |
| `gap` | Space between neighboring children; 0 |
| `padding` | `Insets`; `Insets.ZERO` |
| `horizontal` | `Align`. In a row, where the children go together when width is left over; `"start"`. In a column, where each child goes across; `"center"` |
| `vertical` | `Align`. In a row, where each child goes across; `"center"`. In a column, where the children go together when height is left over; `"start"` |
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

Empty space that takes a share of what is left over in a row or a
column, pushing its neighbors apart.

| | |
|---|---|
| View | `new Spacer()`; it has no options and no editor |

### Grid

Places its children in cells of equal rows and columns, each centered in
its cell. Children fill the cells in order, a row at a time, unless a
view asks for a cell: `Cell.with(Cell.at(row, column), view)`, or
`Cell.with(Cell.span(Cell.at(row, column), rows, columns), view)` for
one that spans several. A grid that fills its space divides it; one
that fits its content makes every row as high, and every column as
wide, as the largest child.

| | |
|---|---|
| View | `new Grid(rows, columns, gap, options)` |
| `padding` | `Insets`; `Insets.ZERO` |
| Throws | If `rows` or `columns` is not a whole number above 0, and if a cell is outside the grid or spans less than one row or column |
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

`GridLayout` is the grid's arithmetic alone, for code that places
layers itself. It holds no layers.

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
| `animate` | The text color changes gradually; text, font, and alignment change at once |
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

A picture that the display downloads over HTTP from the server the
session came from, and stretches over the widget. It fills the space it
is given unless its sizing says otherwise, since the app does not know
the picture's size.

| | |
|---|---|
| View | `new Image(path)`, such as `new Image("/images/photo.jpg")`; a view with another path shows the other picture |
| Editor | `ImageMut`: `setPath(path)` |

```ts
const photo = element(new Image("/images/photo.jpg"), {
  sizing: Sizing.fixed(160, 90),
  style: { cornerRadius: 12 },
});
```

## Controls

Widgets that the user presses or drags. The display shows the pressed
look, and moves a knob with the finger, by itself, without waiting for
the app ([design decisions 11 to 13](design-decisions.md#11-the-display-shows-hover-and-pressed-looks-by-itself)).

### Button

A label on a background, which sends a message when tapped.

| | |
|---|---|
| View | `Button::new(text, ButtonStyle { background, pressed_background, text }).font(Font).padding(Insets).on_tap(message)` |
| Sends | The `on_tap` message, when a press is released over it |
| `.animate` | New colors change with the view's transition; without it, with the button's own short one |

### Slider

Chooses a value from 0 to 1 by dragging a knob along a track, or by
pressing the track where the value should be.

| | |
|---|---|
| View | `Slider::new(value, SliderStyle { track, fill, knob }).on_change(\|value\| message)` |
| Sends | `on_change(value)` each time the value changes |
| `.animate` | The knob glides to a value the app sets, and new colors change gradually; a drag still moves the knob at once |

The view always takes the value in the app's state, which follows the
display with each message.

### Toggle

A switch that is on or off, which flips when tapped, and whose knob can
be dragged across.

| | |
|---|---|
| View | `Toggle::new(on, ToggleStyle { off, on, knob }).on_change(\|on\| message)` |
| Sends | `on_change(on)` each time it flips |
| `.animate` | The knob slides with the view's transition instead of the toggle's own 200 ms, for taps as well as values the app sets, and the knob's color changes gradually; the track's colors change at once |

## Containers with behavior

### ScrollView

Shows a part of its one child, which a finger, a mouse, or a wheel
scrolls along one axis, with momentum after a fling. Dragged or flung
beyond an end, the child follows on a rubber band and springs back, all
on the display. It clips the child to its frame.

| | |
|---|---|
| View | `ScrollView::vertical()` or `ScrollView::horizontal()`, with one child; `.id(scroll_id)` names it for commands |
| Notes | The view describes only the axis and the ID. Where it is scrolled is the display's, not the app's state, so the app moves it with a command: `commands.scroll_to(id, offset)` at once, or `commands.glide_to(id, offset, transition)`, with a `ScrollId` the app made and gave the view; an app that changes its widgets by hand calls `scroll_to` or `glide_to` on the widget ([design decision 18](design-decisions.md#18-an-update-asks-for-commands-and-effects-are-state-where-they-can-be)) |

## Specialized

### Particles

Glowing particles that drift and breathe over the widget's area, for a
background; presses pass through them. They can burst off the area and
gather back.

| | |
|---|---|
| View | `Particles::new(count, &palette, seed).scattered(bool).gather_ms(ms)` |
| Notes | They burst when `scattered` becomes true, and gather back over `gather_ms` when it becomes false |

### AppView

Runs another app inside it, as if that app had a display the widget's
size. It has no widget children, since the app's layers take their
place.

| | |
|---|---|
| View | `AppView::running(\|\| MyApp::new())` runs the app from when its widget is built until it is removed; a new key starts another |
| Sends | `.on_exit(message)`: the app ended by itself, as an app in another process (`RemoteApp`) does when its process exits |
| Notes | The app gets the pointer events on the widget, its ticks, and a new viewport when the widget's size changes |

### Layers

The escape hatch: a widget whose layers the app makes itself, for what
no widget offers. It has no widget children.

| | |
|---|---|
| View | `Layers::new().layer(props).layer(props)`: the widget makes one layer for each, in order, with frames in its own coordinates. A later view changes the properties that differ, with the transition of `.animate` if it has one, and adds or removes layers at the end |
| By hand | `cx.add(Layers::new())`, then `add_layer(props)` or `set_layers` with layers the app created |

## Writing a widget

A new widget implements `Widget`, which measures and places it and
handles its input, and `WidgetView`, which makes it from a view and
changes it to match a newer one; see
[the widget trait](widgets.md#widget-trait) and
[making a widget a view](widgets.md#making-a-widget-a-view). The demo
apps' own widgets, such as the cards and the launcher's icons, are
examples.

A widget that makes layers of its own inside its root layer gives them
their frames in `place` with `cx.set_frame(layer, frame)`: when the
widget's own frame slides or grows with its parent's layout transition,
its layers change with it, and otherwise at once. `cx.transition()` is
that transition, for what `set_frame` does not cover.
