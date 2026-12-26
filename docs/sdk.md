# The SDK: writing an app

This document is what a person, or a language model, needs to write a
ViewWire app, with nothing else at hand. The SDK is the TypeScript
package `viewwire`, in [`ts/`](../ts): widgets, layout, views, and what
runs them. The Rust crate `viewwire-sdk` is what remains in Rust on the
app's side, layers, sessions, and embedding apps in apps, and is not
what this document describes.

Every block of TypeScript here is compiled: it is, to the letter, an
example in [`ts/test/docs`](../ts/test/docs), and the apps among them
run in the tests. For each widget and its options, see the
[widget reference](widget-reference.md); for why the widgets are
designed as they are, see [Widgets](widgets.md).

## What an app is

An app is a process. It draws nothing itself: it sends the display a
scene graph, a tree of layers, and the display draws it, animates it,
and reports where the user presses. The app never sees pixels, and the
display never sees the app's code.

What starts the app, such as the WireOS launcher, gives it one end of a
Unix domain socket as its standard input. The app reads and writes the
protocol's messages on that one descriptor. Its standard output and
standard error stay free for logs.

`serveOnStdin(app)` does all of this. Its promise is fulfilled when the
other end closes the socket, and rejected if standard input is not a
socket, as when the program is started from a shell, or if the app
throws. So an app is not tried by running it in a terminal: it is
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
returns one widget, which is given exactly the viewport, whatever its
sizing. A `Label` is a widget, and a widget is a view of itself.

## State, messages, and update

An app made of views holds its state in its own fields, and has two
methods:

- `update(message, commands)` changes the state for a message.
- `view()` returns the widgets for the state, as a `View<Msg>`.

`view` is called at the start, and again after every message and every
tick. The library compares each new view with the last one and changes
only the widgets that differ, and so only those layers. The app never
changes a widget, so the screen cannot fall out of step with the state.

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

And its main module, `src/main.ts`, which is all that knows the app is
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

- **A message is a plain value.** The message type is usually a union
  of objects told apart by `kind`. Each widget is given the message it
  sends, such as `onTap: { kind: "add", amount: 1 }`, or a function
  that makes it from the widget's new value, such as a slider's
  `onChange: (value) => ({ kind: "volume", value })`. No widget takes a
  callback that changes state.
- **`update` handles every kind.** A `switch` over `message.kind` ends
  in `default: unreachable(message)`: a kind without a `case` is then a
  type error. `unreachable` throws if it is reached all the same.
- **`view` only reads the state.** It builds the whole description
  every time. That is cheap: a view is a few small objects, and only
  what differs reaches the display.
- **The state is the app's.** A field changed outside `update` and
  `tick` is not shown until the next message or tick; see
  [messages from outside](#messages-from-outside-the-display).

The message type can be anything. The calculator's is its engine's
`Key`; a union of strings works for an app with a few buttons.

