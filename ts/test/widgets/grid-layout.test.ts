import { expect, test } from "bun:test";
import { rect } from "../../src/index.ts";
import { Cell, GridLayout } from "../../src/widgets/grid.ts";

test("places cells with gaps", () => {
  // Two columns of 45 with a gap of 10.
  const grid = new GridLayout(1, 2, 10);
  const area = rect(5, 0, 100, 50);
  expect(grid.frame(area, Cell.at(0, 0))).toEqual(rect(5, 0, 45, 50));
  expect(grid.frame(area, Cell.at(0, 1))).toEqual(rect(60, 0, 45, 50));
});

test("spans include the gaps they cover", () => {
  const grid = new GridLayout(2, 4, 10);
  const area = rect(0, 0, 430, 210);
  // Columns are 100 wide, rows 100 high.
  const cell = Cell.span(Cell.at(1, 0), 1, 2);
  expect(grid.frame(area, cell)).toEqual(rect(0, 110, 210, 100));
});

test("an area too small for the gaps gives no negative sizes", () => {
  const grid = new GridLayout(1, 3, 10);
  const frame = grid.frame(rect(0, 0, 15, 5), Cell.at(0, 2));
  expect([frame.width, frame.height]).toEqual([0, 5]);
});

test("rejects empty spans", () => {
  expect(() => Cell.span(Cell.at(0, 0), 0, 1)).toThrow("at least one row");
});

test("rejects cells past the largest index", () => {
  const grid = new GridLayout(2, 2, 0);
  const area = rect(0, 0, 10, 10);
  expect(() => grid.frame(area, Cell.at(0xffff_ffff, 0))).toThrow(
    "outside the grid",
  );
});

test("rejects cells outside the grid", () => {
  const grid = new GridLayout(2, 2, 0);
  const cell = Cell.span(Cell.at(0, 1), 1, 2);
  expect(() => grid.frame(rect(0, 0, 10, 10), cell)).toThrow(
    "outside the grid",
  );
});

test("a grid needs rows and columns, and whole cells", () => {
  expect(() => new GridLayout(0, 2, 0)).toThrow("needs rows and columns");
  expect(() => new GridLayout(2, 1.5, 0)).toThrow("needs rows and columns");
  const grid = new GridLayout(2, 2, 0);
  expect(() => grid.frame(rect(0, 0, 10, 10), Cell.at(-1, 0))).toThrow(
    "outside the grid",
  );
  expect(Cell.same(Cell.at(1, 0), Cell.at(1, 0))).toBe(true);
  expect(Cell.same(Cell.at(1, 0), Cell.span(Cell.at(1, 0), 2, 1))).toBe(false);
});
