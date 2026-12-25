// Grids: equal rows and columns.

import { type Rect, rect } from "../values.ts";
import {
  Constraints,
  Insets,
  type Size,
  larger,
  size,
  smaller,
} from "./layout.ts";
import { InCell, type View } from "./view.ts";
import {
  type Borrowed,
  type CellOf,
  type LayoutCx,
  type WidgetId,
  WidgetMut,
  type WidgetView,
} from "./widget.ts";

/** A position in a grid, possibly spanning several rows or columns. */
export interface Cell {
  readonly row: number;
  readonly column: number;
  readonly rowSpan: number;
  readonly columnSpan: number;
}

export const Cell = {
  /** A cell one row high and one column wide. */
  at(row: number, column: number): Cell {
    return { row, column, rowSpan: 1, columnSpan: 1 };
  },

  /**
   * Makes the cell span `rows` rows and `columns` columns.
   *
   * Throws if either is not a whole number above 0.
   */
  span(cell: Cell, rows: number, columns: number): Cell {
    if (!(isCount(rows) && isCount(columns))) {
      throw new Error("a cell spans at least one row and column");
    }
    return { ...cell, rowSpan: rows, columnSpan: columns };
  },

  /** A view of the widgets of `view`, each in this cell of a grid. */
  with<Msg = never>(cell: Cell, view: View<NoInfer<Msg>>): InCell<Msg> {
    return new InCell(cell, view);
  },

  /** Whether two cells are the same place in a grid. */
  same(a: Cell, b: Cell): boolean {
    return (
      a.row === b.row &&
      a.column === b.column &&
      a.rowSpan === b.rowSpan &&
      a.columnSpan === b.columnSpan
    );
  },
} as const;

/** Whether `value` counts something there is at least one of. */
function isCount(value: number): boolean {
  return Number.isInteger(value) && value > 0;
}

/** The size of each of `count` tracks sharing `extent`, with `gap`
 * between them; never below 0. */
export function track(extent: number, count: number, gap: number): number {
  const size = (extent - gap * (count - 1)) / count;
  return Number.isNaN(size) ? 0 : Math.max(size, 0);
}

/** The extent of `span` tracks of `size`, with the gaps between them. */
export function spanned(size: number, span: number, gap: number): number {
  return size * span + gap * (span - 1);
}

/**
 * Divides an area into equal rows and columns separated by a gap.
 *
 * The layout computes frames; the caller applies them to its widgets. It
 * holds no layers, so it costs nothing on the wire.
 */
export class GridLayout {
  /** Throws if `rows` or `columns` is not a whole number above 0. */
  constructor(
    readonly rows: number,
    readonly columns: number,
    readonly gap: number,
  ) {
    if (!(isCount(rows) && isCount(columns))) {
      throw new Error("a grid needs rows and columns");
    }
  }

  /**
   * The frame of `cell` within `area`, in the same coordinates as `area`.
   * In an area too small for the gaps, rows and columns have no size.
   *
   * Throws if the cell is outside the grid.
   */
  frame(area: Rect, cell: Cell): Rect {
    const endsWithin = (start: number, span: number, count: number) =>
      Number.isInteger(start) &&
      start >= 0 &&
      isCount(span) &&
      start + span <= count;
    if (
      !endsWithin(cell.row, cell.rowSpan, this.rows) ||
      !endsWithin(cell.column, cell.columnSpan, this.columns)
    ) {
      throw new Error(`cell ${JSON.stringify(cell)} is outside the grid`);
    }
    const columnWidth = track(area.width, this.columns, this.gap);
    const rowHeight = track(area.height, this.rows, this.gap);
    return rect(
      area.x + cell.column * (columnWidth + this.gap),
      area.y + cell.row * (rowHeight + this.gap),
      spanned(columnWidth, cell.columnSpan, this.gap),
      spanned(rowHeight, cell.rowSpan, this.gap),
    );
  }
}

/** What a grid is made with, besides its rows, columns, and gap. */
export interface GridOptions {
  readonly padding?: Insets;
}

/**
 * Places its children in the cells of equal rows and columns, each
 * centered in its cell. Children fill the cells in order, a row at a
 * time, unless given a cell with `GridMut.setCell`, which may span
 * several.
 *
 * A grid that fills its space divides it into the rows and columns; one
 * that fits its content makes every row as high, and every column as
 * wide, as the largest child needs.
 */
export class Grid implements WidgetView<never> {
  readonly layout: GridLayout;
  readonly padding: Insets;
  /** The cells that children were given. Only for the library's own
   * use. */
  readonly cells = new Map<WidgetId, Cell>();

  /** Throws if `rows` or `columns` is not a whole number above 0. */
  constructor(
    rows: number,
    columns: number,
    gap: number,
    options: GridOptions = {},
  ) {
    this.layout = new GridLayout(rows, columns, gap);
    this.padding = options.padding ?? Insets.ZERO;
  }

  /** The children with their cells. */
  private placed(children: readonly WidgetId[]): [WidgetId, Cell][] {
    const { columns } = this.layout;
    return children.map((child, index) => {
      const next = Cell.at(Math.floor(index / columns), index % columns);
      return [child, this.cells.get(child) ?? next];
    });
  }

  measure(cx: LayoutCx, constraints: Constraints): Size {
    const children = cx.children;
    for (const child of [...this.cells.keys()]) {
      if (!children.includes(child)) {
        this.cells.delete(child);
      }
    }
    const { rows, columns, gap } = this.layout;
    const inner = Constraints.deflate(constraints, this.padding);
    // An axis the grid must fill gives fixed tracks; along another the
    // tracks fit the children.
    const fixed = (min: number, max: number, count: number) =>
      Number.isFinite(max) && min >= max ? track(max, count, gap) : undefined;
    const fixedWidth = fixed(inner.min.width, inner.max.width, columns);
    const fixedHeight = fixed(inner.min.height, inner.max.height, rows);
    let [widest, tallest] = [0, 0];
    for (const [child, cell] of this.placed(children)) {
      const limit = size(
        fixedWidth === undefined
          ? inner.max.width
          : spanned(fixedWidth, cell.columnSpan, gap),
        fixedHeight === undefined
          ? inner.max.height
          : spanned(fixedHeight, cell.rowSpan, gap),
      );
      const measured = cx.measure(child, Constraints.loose(limit));
      widest = larger(widest, track(measured.width, cell.columnSpan, gap));
      tallest = larger(tallest, track(measured.height, cell.rowSpan, gap));
    }
    const fit = (content: number, max: number, count: number) =>
      smaller(content, track(max, count, gap));
    const columnWidth = fixedWidth ?? fit(widest, inner.max.width, columns);
    const rowHeight = fixedHeight ?? fit(tallest, inner.max.height, rows);
    return size(
      spanned(columnWidth, columns, gap) + Insets.horizontal(this.padding),
      spanned(rowHeight, rows, gap) + Insets.vertical(this.padding),
    );
  }

  place(cx: LayoutCx, size: Size): void {
    const { padding } = this;
    const area = rect(
      padding.left,
      padding.top,
      size.width - Insets.horizontal(padding),
      size.height - Insets.vertical(padding),
    );
    for (const [child, cell] of this.placed(cx.children)) {
      const frame = this.layout.frame(area, cell);
      const childSize = cx.size(child);
      cx.place(
        child,
        frame.x + (frame.width - childSize.width) / 2,
        frame.y + (frame.height - childSize.height) / 2,
      );
    }
  }

  edit(borrowed: Borrowed<Grid>): GridMut {
    return new GridMut(borrowed);
  }

  makeWidget(): Grid {
    const { rows, columns, gap } = this.layout;
    return new Grid(rows, columns, gap, { padding: this.padding });
  }

  reconcileWidget(_previous: Grid, widget: GridMut): void {
    widget.setLayout(this.layout, this.padding);
  }

  /** Throws if a cell is outside the grid. */
  setCells(widget: GridMut, children: readonly CellOf[]): void {
    for (const [, cell] of children) {
      // Throws if the cell is outside.
      this.layout.frame(rect(0, 0, 0, 0), cell ?? Cell.at(0, 0));
    }
    widget.setCells(children);
  }
}

/** A grid borrowed from its tree, to change it. */
export class GridMut extends WidgetMut<Grid> {
  /**
   * Puts a child in `cell`, instead of the next free one in order.
   *
   * Throws if the cell is outside the grid.
   */
  setCell(child: WidgetId, cell: Cell): void {
    // Throws if the cell is outside.
    this.widget.layout.frame(rect(0, 0, 0, 0), cell);
    this.widget.cells.set(child, cell);
    this.requestLayout();
  }

  /** Divides the grid as `layout` does, inside `padding`. */
  setLayout(layout: GridLayout, padding: Insets): void {
    const old = this.widget.layout;
    const same =
      old.rows === layout.rows &&
      old.columns === layout.columns &&
      old.gap === layout.gap;
    if (!same || !Insets.same(this.widget.padding, padding)) {
      this.state.layout = layout;
      this.state.padding = padding;
      this.requestLayout();
    }
  }

  /** Puts the children that have a cell in it, and the others in the
   * next free one in order. The cells must be inside the grid. */
  setCells(children: readonly CellOf[]): void {
    const { cells } = this.widget;
    const wanted = children.filter(([, cell]) => cell !== undefined);
    const same =
      wanted.length === cells.size &&
      wanted.every(([child, cell]) => {
        const old = cells.get(child);
        return old !== undefined && cell !== undefined && Cell.same(old, cell);
      });
    if (same) {
      return;
    }
    cells.clear();
    for (const [child, cell] of wanted) {
      if (cell !== undefined) {
        cells.set(child, cell);
      }
    }
    this.requestLayout();
  }
}
