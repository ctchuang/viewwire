// A view is never changed after it is made, and the common ways to do
// so by mistake throw.

import { expect, test } from "bun:test";
import { Cell } from "../../src/widgets/grid.ts";
import { Label } from "../../src/widgets/label.ts";
import { Sizing } from "../../src/widgets/layout.ts";
import { Column } from "../../src/widgets/linear.ts";
import type { App } from "../../src/widgets/view-adapter.ts";
import {
  type ElementOptions,
  Keyed,
  type View,
  element,
} from "../../src/widgets/view.ts";
import { Harness } from "./model.ts";

const READ_ONLY = TypeError;

test("the children a view holds cannot be added to", () => {
  const rows: View<never>[] = [new Label("one")];
  const children = [new Label("title"), rows];
  const options: {
    -readonly [K in keyof ElementOptions<never>]: ElementOptions<never>[K];
  } = { children };
  const column = element(new Column(), options);
  expect(() => children.push(new Label("two"))).toThrow(READ_ONLY);
  // Nor can an array inside them, where a list of rows usually is.
  expect(() => rows.push(new Label("two"))).toThrow(READ_ONLY);
  expect(() => {
    options.sizing = Sizing.FILL;
  }).toThrow(READ_ONLY);
  expect(() => {
    (column as { options: object }).options = {};
  }).toThrow(READ_ONLY);
});

test("keyed views and views in cells cannot be changed", () => {
  const rows: View<never>[] = [new Label("one")];
  const keyed = new Keyed<never>([["rows", rows]]);
  expect(() => rows.push(new Label("two"))).toThrow(READ_ONLY);
  const items = keyed.items as (readonly [string, View<never>])[];
  expect(() => items.push(["more", undefined])).toThrow(READ_ONLY);
  expect(Object.isFrozen(keyed)).toBe(true);

  const cells: View<never>[] = [new Label("one")];
  const inCell = Cell.with(Cell.at(0, 0), cells);
  expect(() => cells.push(new Label("two"))).toThrow(READ_ONLY);
  expect(Object.isFrozen(inCell)).toBe(true);
});

/** An app that keeps the array of its rows, and adds to it. */
class Rows implements App<string> {
  private rows: View<string>[] = [];

  constructor(private readonly kept: boolean) {}

  update(row: string): void {
    if (this.kept) {
      // The mistake: the last view holds this array.
      this.rows.push(new Label(row));
    } else {
      this.rows = [...this.rows, new Label(row)];
    }
  }

  view(): View<string> {
    return element(new Column(), { children: this.rows });
  }
}

test("an app that changes a view it returned hears of it", () => {
  const right = new Harness<string, Rows>(new Rows(false));
  right.send("one");
  expect(right.children().map((id) => right.text(id))).toEqual(["one"]);

  const wrong = new Harness<string, Rows>(new Rows(true));
  expect(() => wrong.send("one")).toThrow(READ_ONLY);
});
