// Widgets as descriptions: each makes a widget like itself, and makes one
// match a newer description by changing only what differs.

import { expect, test } from "bun:test";
import { SceneProxy, hex } from "../../src/index.ts";
import { Button } from "../../src/widgets/button.ts";
import { Cell, Grid } from "../../src/widgets/grid.ts";
import { Image } from "../../src/widgets/image.ts";
import { Label } from "../../src/widgets/label.ts";
import { Insets } from "../../src/widgets/layout.ts";
import { Column, Row, Spacer } from "../../src/widgets/linear.ts";
import { Stack } from "../../src/widgets/stack.ts";
import { Widgets } from "../../src/widgets/tree.ts";
import type { Widget, WidgetView } from "../../src/widgets/widget.ts";
import { A_SECOND } from "./harness.ts";

const STYLE = {
  background: hex(0x333333),
  pressedBackground: hex(0x666666),
  text: hex(0xffffff),
};

/** Makes the widget of `first`, makes it match `second`, and returns it
 * with the number of operations each of the two took. */
function follow<T extends WidgetView<string>>(
  first: T,
  second: T,
  transition = false,
): [widget: Widget<string>, built: number, changed: number] {
  const ui = new SceneProxy();
  const widgets = new Widgets<string>();
  const made = first.makeWidget();
  expect(made).not.toBe(first);
  expect(made).toBeInstanceOf(first.constructor);
  const id = widgets.add(ui, made);
  const built = ui.takeTransaction()?.operations.length ?? 0;
  const editor = widgets.get(ui, id);
  const moving = transition ? A_SECOND : undefined;
  second.reconcileWidget(first as never, editor as never, moving);
  return [made, built, ui.takeTransaction()?.operations.length ?? 0];
}

test("a label follows its description", () => {
  const plain = new Label("a", { color: hex(0x111111) });
  expect(follow(plain, new Label("a", { color: hex(0x111111) }))[2]).toBe(0);
  const [label, , changed] = follow(plain, new Label("b", { font: {} }));
  expect(changed).toBe(2);
  expect(label).toMatchObject({ text: "b", color: hex(0x000000) });
  // With a transition, the color is animated.
  const animated = follow(
    plain,
    new Label("a", { color: hex(0xff0000) }),
    true,
  );
  expect(animated[2]).toBe(1);
});

test("a button follows its description", () => {
  const plain = new Button("a", STYLE, { onTap: "tap" });
  const same = new Button("a", STYLE, { onTap: "tap" });
  expect(follow(plain, same)[2]).toBe(0);
  const padded = new Button<string>("b", STYLE, { padding: Insets.all(1) });
  const [button, , changed] = follow(plain, padded);
  expect(changed).toBe(1);
  expect(button).toMatchObject({
    text: "b",
    padding: Insets.all(1),
    onTap: [],
  });
  const [sending] = follow(padded, plain, true);
  expect(sending).toMatchObject({ onTap: ["tap"] });
});

test("stacks, rows, columns, and spacers follow their descriptions", () => {
  const [stack] = follow(new Stack(), new Stack({ padding: Insets.all(2) }));
  expect(stack).toMatchObject({ padding: Insets.all(2), vertical: "center" });
  const [row] = follow(new Row({ gap: 1 }), new Row({ horizontal: "end" }));
  expect(row).toBeInstanceOf(Row);
  expect(row).toMatchObject({ gap: 0, horizontal: "end", vertical: "center" });
  const [column] = follow(new Column(), new Column({ gap: 3 }));
  expect(column).toBeInstanceOf(Column);
  expect(column).toMatchObject({ gap: 3, horizontal: "center" });
  expect(follow(new Spacer(), new Spacer())).toEqual([new Spacer(), 1, 0]);
});

test("an image and a grid follow their descriptions", () => {
  const [image, , changed] = follow(new Image("/a.png"), new Image("/b.png"));
  expect([(image as Image).path, changed]).toEqual(["/b.png", 1]);
  const padded = new Grid(2, 3, 4, { padding: Insets.all(1) });
  const [grid] = follow(new Grid(1, 1, 0), padded);
  expect(grid).toMatchObject({ layout: padded.layout, padding: Insets.all(1) });
});

test("a grid takes the cells its children ask for", () => {
  const ui = new SceneProxy();
  const widgets = new Widgets<never>();
  const view = new Grid(2, 2, 0);
  const grid = widgets.add(ui, view.makeWidget());
  const [a, b] = [widgets.add(ui, new Spacer()), widgets.add(ui, new Spacer())];
  widgets.setChildren(ui, grid, [a, b]);
  widgets.setRoot(ui, grid);
  const cells = () => [...widgets.widget(grid).cells];
  const place = (cell: Cell | undefined) => {
    view.setCells(widgets.get(ui, grid), [
      [a, cell],
      [b, undefined],
    ]);
    widgets.layout(ui);
    return ui.takeTransaction() !== undefined;
  };
  expect(place(Cell.at(1, 1))).toBe(true);
  expect(cells()).toEqual([[a, Cell.at(1, 1)]]);
  expect(widgets.frame(a)).toMatchObject({ x: 600, y: 450 });
  // The same cells again change nothing.
  expect(place(Cell.at(1, 1))).toBe(false);
  expect(place(undefined)).toBe(true);
  expect(cells()).toEqual([]);
  expect(() => place(Cell.at(2, 0))).toThrow("outside the grid");
});
