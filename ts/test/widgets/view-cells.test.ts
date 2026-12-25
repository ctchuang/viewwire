import { expect, test } from "bun:test";
import { SceneProxy, hex } from "../../src/index.ts";
import { Cx } from "../../src/widgets/app.ts";
import { Button } from "../../src/widgets/button.ts";
import { Cell, Grid } from "../../src/widgets/grid.ts";
import { Label } from "../../src/widgets/label.ts";
import { Widgets } from "../../src/widgets/tree.ts";
import { Keyed, View, element } from "../../src/widgets/view.ts";
import type { WidgetId } from "../../src/widgets/widget.ts";

const STYLE = { background: hex(0), pressedBackground: hex(0), text: hex(0) };

/** A grid of two by two, with a label in the given cell between two
 * others. */
function grid(row: number, column: number, wrapped = true): View<never> {
  const corner = new Label("corner");
  return element(new Grid(2, 2, 0), {
    children: [
      new Label("first"),
      wrapped ? Cell.with(Cell.at(row, column), corner) : corner,
      new Label("last"),
    ],
  });
}

test("a view asks for a cell for each of its widgets", () => {
  const cell = Cell.at(1, 0);
  const view: View<never> = [
    new Label("a"),
    Cell.with(cell, [new Label("b"), false, new Label("c")]),
    new Keyed([["k", Cell.with(Cell.at(0, 1), new Label("d"))]]),
    Cell.with(Cell.at(1, 1), Cell.with(cell, new Label("e"))),
  ];
  const wanted: (Cell | undefined)[] = [];
  View.cells(view, wanted);
  const expected = [undefined, cell, cell, Cell.at(0, 1), Cell.at(1, 1)];
  expect(wanted).toEqual(expected);
  expect(View.count(view)).toBe(5);
});

test("a grid's children take the cells their views ask for", () => {
  const cx = new Cx<never>(new Widgets(), new SceneProxy());
  const ids: WidgetId[] = [];
  View.build(grid(1, 1), cx, ids);
  const root = ids[0] as WidgetId;
  cx.setRoot(root);
  const children = cx.widgets.children(root);
  const show = (view: View<never>, previous: View<never>) => {
    View.reconcile(view, previous, cx, [root][Symbol.iterator](), []);
    cx.widgets.layout(cx.ui);
    const { x, y } = cx.frame(children[1] as WidgetId);
    return [x >= 400, y >= 300];
  };
  // The first and the last take the cells in their order among the
  // children; the other has the cell it asks for.
  expect(show(grid(1, 1), grid(1, 1))).toEqual([true, true]);
  expect(cx.frame(children[2] as WidgetId).y).toBeGreaterThan(300);
  expect(show(grid(0, 1), grid(1, 1))).toEqual([true, false]);
  // Without a cell, the widget stays, and takes its place in order.
  expect(show(grid(0, 0, false), grid(0, 1))).toEqual([true, false]);
  expect(show(grid(1, 0), grid(0, 0, false))).toEqual([false, true]);
  expect(cx.widgets.children(root)).toEqual([...children]);
  expect(() => show(grid(2, 0), grid(1, 0))).toThrow("outside the grid");
});

test("a view in a cell sends only messages its app takes", () => {
  const cell = Cell.at(0, 0);
  const fits: View<"more"> = Cell.with(
    cell,
    new Button("+", STYLE, { onTap: "more" }),
  );
  const other: View<"more"> = Cell.with(
    cell,
    // @ts-expect-error: this button would send a message the app lacks.
    new Button("-", STYLE, { onTap: "less" }),
  );
  expect([View.count(fits), View.count(other)]).toEqual([1, 1]);
});
