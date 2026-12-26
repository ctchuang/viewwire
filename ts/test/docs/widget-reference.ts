// The examples of docs/widget-reference.md, each between a `#region`
// comment with its name and an `#endregion` comment. docs.test.ts checks
// that the document shows them as they are here, and
// widget-reference.test.ts draws them.

import {
  Button,
  type ButtonStyle,
  Cell,
  Column,
  Grid,
  GridLayout,
  HorizontalAlignment,
  Image,
  Insets,
  type Key,
  Keyed,
  Label,
  type Rect,
  Row,
  Sizing,
  Spacer,
  Stack,
  type View,
  easing,
  element,
  hex,
  rect,
} from "viewwire";

/** What the widgets of the examples send. */
export type Msg =
  | { readonly kind: "save" }
  | { readonly kind: "volume"; readonly value: number }
  | { readonly kind: "mute"; readonly on: boolean };

const BUTTON: ButtonStyle = {
  background: hex(0x2f6fed),
  pressedBackground: hex(0x1f4fb5),
  text: hex(0xffffff),
};

export function common(): View<Msg> {
  // #region common
  const badge = element(new Label("New", { color: hex(0xffffff) }), {
    sizing: { width: 64, height: "fit" },
    style: { backgroundColor: hex(0xd7263d), cornerRadius: 8, opacity: 1 },
    animate: { durationMs: 250, easing: easing.EASE_OUT },
    enterFrom: { opacity: 0 },
  });
  // #endregion
  return badge;
}

export function layout(rows: readonly (readonly [Key, View<Msg>])[]) {
  // #region layout
  const list: View<Msg> = element(new Column({ gap: 8 }), {
    animate: { durationMs: 250, easing: easing.EASE_OUT },
    itemsEnterFrom: { opacity: 0 },
    itemsExitTo: { opacity: 0 },
    children: new Keyed(rows),
  });
  // #endregion
  return list;
}

export function stack(): View<Msg> {
  // #region stack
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
  // #endregion
  return panel;
}

export function linear(): View<Msg> {
  // #region linear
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
  // #endregion
  return toolbar;
}

export function grid(): View<Msg> {
  // #region grid
  const grid = element(new Grid(2, 2, 8, { padding: Insets.all(8) }), {
    sizing: Sizing.fixed(200, 120),
    children: [
      new Label("A"),
      new Label("B"),
      Cell.with(Cell.span(Cell.at(1, 0), 1, 2), new Label("Below both")),
    ],
  });
  // #endregion
  return grid;
}

export function gridLayout(): Rect {
  // #region grid-layout
  const layout = new GridLayout(2, 2, 8);
  const frame = layout.frame(rect(0, 0, 208, 108), Cell.at(1, 1));
  // frame is { x: 108, y: 58, width: 100, height: 50 }
  // #endregion
  return frame;
}

export function label(): View<Msg> {
  // #region label
  const total = element(
    new Label("Total", {
      font: { size: 22, weight: 600 },
      alignment: HorizontalAlignment.RIGHT,
      color: hex(0xe8ecf3),
    }),
    { sizing: { width: "fill", height: "fit" } },
  );
  // #endregion
  return total;
}

export function image(): View<Msg> {
  // #region image
  const photo = element(new Image("/images/photo.jpg"), {
    sizing: Sizing.fixed(160, 90),
    style: { cornerRadius: 12 },
  });
  // #endregion
  return photo;
}
