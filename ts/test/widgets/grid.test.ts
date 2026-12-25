import { expect, test } from "bun:test";
import { type Rect, SceneProxy, rect } from "../../src/index.ts";
import { Cell, Grid } from "../../src/widgets/grid.ts";
import { Insets, Sizing } from "../../src/widgets/layout.ts";
import { Stack } from "../../src/widgets/stack.ts";
import { Widgets } from "../../src/widgets/tree.ts";
import type { WidgetId, WidgetRef } from "../../src/widgets/widget.ts";
import { Display } from "../display.ts";
import { apply } from "../helpers.ts";

/** A grid at the top left of the viewport, holding stacks of the given
 * sizes, or filling their cells for `undefined`. */
class Harness {
  readonly ui = new SceneProxy();
  readonly display = new Display();
  readonly widgets = new Widgets<never>();
  readonly grid: WidgetRef<Grid>;
  readonly children: WidgetId[];

  constructor(
    grid: Grid,
    sizing: Sizing,
    children: ([number, number] | undefined)[],
  ) {
    const { ui, widgets } = this;
    const corner = { horizontal: "start", vertical: "start" } as const;
    const root = widgets.add(ui, new Stack(corner));
    this.grid = widgets.add(ui, grid);
    widgets.setSizing(this.grid, sizing);
    this.children = children.map((wanted) => {
      const child = widgets.add(ui, new Stack());
      widgets.setSizing(child, wanted ? Sizing.fixed(...wanted) : Sizing.FILL);
      return child;
    });
    widgets.setChildren(ui, this.grid, this.children);
    widgets.setChildren(ui, root, [this.grid]);
    widgets.setRoot(ui, root);
    this.sync();
  }

  sync(): void {
    this.widgets.layout(this.ui);
    apply(this.ui, this.display);
  }

  frame(index: number): Rect {
    return this.widgets.frame(this.child(index));
  }

  child(index: number): WidgetId {
    const child = this.children[index];
    if (child === undefined) {
      throw new Error(`no child ${index}`);
    }
    return child;
  }
}

test("a filling grid divides its space and children take cells in order", () => {
  const grid = new Grid(2, 2, 10, { padding: Insets.all(5) });
  const children = [undefined, undefined, undefined];
  const harness = new Harness(grid, Sizing.fixed(220, 120), children);
  // Columns 100 wide and rows 50 high, inside the padding.
  expect(harness.frame(0)).toEqual(rect(5, 5, 100, 50));
  expect(harness.frame(1)).toEqual(rect(115, 5, 100, 50));
  expect(harness.frame(2)).toEqual(rect(5, 65, 100, 50));
});

test("a child can span cells", () => {
  const children = [undefined, undefined];
  const harness = new Harness(
    new Grid(2, 2, 10),
    Sizing.fixed(210, 110),
    children,
  );
  const grid = harness.widgets.get(harness.ui, harness.grid);
  grid.setCell(harness.child(0), Cell.span(Cell.at(0, 0), 1, 2));
  grid.setCell(harness.child(1), Cell.at(1, 1));
  harness.sync();
  expect(harness.frame(0)).toEqual(rect(0, 0, 210, 50));
  expect(harness.frame(1)).toEqual(rect(110, 60, 100, 50));
});

test("a fitting grid makes tracks as large as the largest child", () => {
  const harness = new Harness(new Grid(2, 3, 5), Sizing.FIT, [
    [40, 30],
    [20, 20],
    [30, 40],
  ]);
  expect(harness.widgets.frame(harness.grid)).toEqual(rect(0, 0, 130, 85));
  // Smaller children are centered in their cells.
  expect(harness.frame(0)).toEqual(rect(0, 5, 40, 30));
  expect(harness.frame(1)).toEqual(rect(55, 10, 20, 20));
  expect(harness.frame(2)).toEqual(rect(95, 0, 30, 40));
});

test("a cell outside the grid is refused", () => {
  const harness = new Harness(new Grid(2, 2, 0), Sizing.FILL, [undefined]);
  const grid = harness.widgets.get(harness.ui, harness.grid);
  expect(() => grid.setCell(harness.child(0), Cell.at(2, 0))).toThrow(
    "outside the grid",
  );
});

test("a grid forgets the cells of children that are gone", () => {
  const children = [undefined, undefined];
  const harness = new Harness(
    new Grid(1, 2, 0),
    Sizing.fixed(100, 10),
    children,
  );
  const { ui, widgets } = harness;
  widgets.get(ui, harness.grid).setCell(harness.child(0), Cell.at(0, 1));
  widgets.setChildren(ui, harness.grid, [harness.child(1)]);
  harness.sync();
  expect([...widgets.widget(harness.grid).cells.keys()]).toEqual([]);
  expect(harness.frame(1)).toEqual(rect(0, 0, 50, 10));
});
