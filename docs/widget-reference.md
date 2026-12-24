# Widget reference

The widgets of `viewwire-sdk`, from the most general to the most
specialized, and how an app uses each one in its view. For why they are
designed as they are, see [Widgets](widgets.md); for every method, run
`cargo doc -p viewwire-sdk`.

## What every widget can be given

A widget in a view is its own description, such as `Label::new("Hi")`.
[`ViewExt`](widgets.md#views) gives any of them more:

| Call | Effect |
|---|---|
| `.children(views)` | The widget's children: one view, a tuple, a `Vec`, an `Option`, `Keyed`, or `AnyView` |
| `.sizing(Sizing)` | How large the widget is along each axis: `Length::Fit` its content, `Length::Fill` the space it is given, or `Length::Fixed(pixels)`; `Sizing::FIT` and `Sizing::FILL` for both |
| `.style(Style)` | Its root layer's look: opacity, background color, gradient, or image, corner radius, shadow, transform, and more. A property a later view no longer names keeps its value |
| `.animate(Transition)` | Changes to its style, and to its own colors and values listed below, animate on the display instead of happening at once |
| `.enter_from(Style)` | When the widget is built, its style starts from this and animates to its own; give the view a new key to make it enter again |
| `.items_enter_from(Style)` | Each child added later enters from this style's opacity and transform, with the transition given to `.animate`; see [Layout](#layout) |
| `.items_exit_to(Style)` | Each child removed leaves to this style's opacity and transform before its layers go |

Lists of views: a `Vec` matches its views to the widgets by position, and
`Keyed::new([(key, view)])` by key, so that a row keeps its widget, and
its state, when rows are inserted or reordered. `Cell::with` puts a view
in a cell of a grid.

## Layout

Widgets that place their children. A layout widget owns its children's
frames
([design decision 20](design-decisions.md#20-a-layout-widget-owns-its-childrens-frames-and-animates-them)):
with `.animate(transition)` on its view, its children slide to their new
places when one is added, removed, or resized, and the layout widgets
inside it slide theirs the same way unless they have a transition of
their own. Without it, frames change at once. A child's first frame is
always set at once, and so is every frame when the viewport changes. To
make rows slide when they are reordered, give them keys with `Keyed`.

A layout widget also decides how its children enter and leave. With
`.items_enter_from(style)`, a child added after the widget was built
starts at the style's opacity and transform, such as faded and shrunk,
and animates to its own look; with `.items_exit_to(style)`, a removed
child animates to the style before its layers go, while the others
already slide into its place. Both use the transition given to
`.animate`, and play on an item layer that the layout widget keeps
around each child, so the child's own style is free to animate too. A
child that is leaving no longer takes presses.

```rust
Column::new()
    .animate(Transition::new(250, easing::EASE_OUT))
    .items_enter_from(Style::new().opacity(0.0))
    .items_exit_to(Style::new().opacity(0.0))
    .children(Keyed::new(rows))
```

### Stack

Shows its children on top of each other, the last on top, each aligned
within its padding. It fits the largest child. With a background in its
style, a stack is also a panel.

| | |
|---|---|
| View | `Stack::new().padding(Insets).align(horizontal, vertical)` |
| Defaults | No padding; children centered (`Align::Center`) |

### Row and Column

Line their children up, left to right or top to bottom, with a gap
between them, centered across unless aligned otherwise. A child that
fills along the axis, or a `Spacer`, takes an equal share of the space
left over. A row or column fits its children, or fills along its axis if
one of them does.

| | |
|---|---|
| View | `Row::new().gap(pixels).padding(Insets).align(horizontal, vertical)`, and the same for `Column` |

### Spacer

Empty space that takes a share of what is left over in a row or a
column, pushing its neighbors apart.

| | |
|---|---|
| View | `Spacer::new()` |

### Grid

Places its children in cells of equal rows and columns, each centered in
its cell. Children fill the cells in order, a row at a time, unless a
view asks for a cell with `Cell::at(row, column).span(rows, columns).with(view)`.
A grid that fills its space divides it; one that fits its content makes
every row as high, and every column as wide, as the largest child.

| | |
|---|---|
| View | `Grid::new(rows, columns, gap).padding(Insets)` |

## Content

### Label

One line of text.

| | |
|---|---|
| View | `Label::new(text).font(Font).align(HorizontalAlignment).color(Color)` |
| `.animate` | The text color changes gradually; text, font, and alignment change at once |

Its size is estimated from the font, since the display measures text with
its own fonts ([widgets](widgets.md#text-has-no-measured-size-yet)).

### Image

A picture that the display downloads over HTTP from the server the
session came from, and stretches over the widget. It fills the space it
is given unless its sizing says otherwise, since the app does not know
the picture's size.

| | |
|---|---|
| View | `Image::new("/images/photo.jpg")`; a view with another path shows the other picture |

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
