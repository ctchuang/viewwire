// The examples of docs/sdk.md, each between a `#region` comment with its
// name and an `#endregion` comment. docs.test.ts checks that the document
// shows them as they are here, so that nothing in it is code the
// compiler has not seen, and runs the apps among them.
//
// A fragment that cannot stand alone is inside a function, with the
// region around the fragment only.

import {
  Button,
  type ButtonStyle,
  Cell,
  Column,
  Grid,
  Image,
  Insets,
  Keyed,
  Label,
  Row,
  Sizing,
  Spacer,
  Stack,
  type View,
  element,
  hex,
  linearGradient,
  rgba,
  shadow,
} from "viewwire";

const BUTTON: ButtonStyle = {
  background: hex(0x2f6fed),
  pressedBackground: hex(0x1f4fb5),
  text: hex(0xffffff),
};

/** Something to do, in the fragments about views. */
interface Task {
  readonly id: number;
  readonly title: string;
}

/** What the widgets of the fragments about views send. */
type Msg =
  | { readonly kind: "add" }
  | { readonly kind: "clear" }
  | { readonly kind: "remove"; readonly id: number };

/** A widget with children, a sizing, and a style. */
export function panel(): View<Msg> {
  // #region element
  const panel: View<Msg> = element(new Column({ gap: 12 }), {
    sizing: { width: 320, height: "fit" },
    style: { backgroundColor: hex(0x1a1f29), cornerRadius: 16 },
    children: [
      new Label("Tasks", { color: hex(0xffffff) }),
      new Button("Add", BUTTON, { onTap: { kind: "add" } }),
    ],
  });
  // #endregion
  return panel;
}

/** Views that are there only sometimes. */
export function sometimes(tasks: readonly Task[]): View<Msg> {
  // #region sometimes
  const children: View<Msg> = [
    new Label(`${tasks.length} tasks`),
    tasks.length === 0 && new Label("Nothing to do"),
    tasks.length > 0
      ? new Button("Clear", BUTTON, { onTap: { kind: "clear" } })
      : undefined,
  ];
  // #endregion
  return element(new Column(), { children });
}

/** Views with keys. */
export function keyed(tasks: readonly Task[]): View<Msg> {
  // #region keyed
  const rows = new Keyed<Msg>(
    tasks.map((task) => [
      task.id,
      new Button(task.title, BUTTON, {
        onTap: { kind: "remove", id: task.id },
      }),
    ]),
  );
  const list: View<Msg> = element(new Column({ gap: 8 }), { children: rows });
  // #endregion
  return list;
}

/** A view in a cell of a grid. */
export function cells(): View<Msg> {
  // #region cell
  const wide = Cell.span(Cell.at(1, 0), 1, 3);
  const grid: View<Msg> = element(new Grid(2, 3, 8), {
    children: [
      new Label("1"),
      new Label("2"),
      new Label("3"),
      Cell.with(wide, new Label("A whole row")),
    ],
  });
  // #endregion
  return grid;
}

/** A view kept in a variable says which messages its widgets send. */
export function named(): View<Msg> {
  // #region message-type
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
  // #endregion
  return [wrong, add, clear, title];
}

// #region helper
/** A row of the page: a name, and what belongs to it. */
function row(name: string, children: View<Msg>): View<Msg> {
  return element(new Row({ gap: 12 }), {
    sizing: { width: "fill", height: "fit" },
    children: [new Label(name), new Spacer(), children],
  });
}
// #endregion

/** Sizing, insets, and alignment. */
export function header(): View<Msg> {
  // #region sizing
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
  // #endregion
  return row("Header", header);
}

/** A style. */
export function card(): View<Msg> {
  // #region style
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
  // #endregion
  return card;
}

/** The fragments about views, in one view, for the test that builds
 * them. */
export function fragments(tasks: readonly Task[]): View<Msg> {
  return element(new Column(), {
    sizing: Sizing.FILL,
    children: [
      panel(),
      sometimes(tasks),
      keyed(tasks),
      cells(),
      named(),
      header(),
      card(),
    ],
  });
}
