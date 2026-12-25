// Grids: equal rows and columns.

import { type Rect, rect } from "../values.ts";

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
