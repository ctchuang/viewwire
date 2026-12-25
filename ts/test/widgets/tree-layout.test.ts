import { expect, test } from "bun:test";
import { rect } from "../../src/index.ts";
import {
  type Constraints,
  type Size,
  Sizing,
} from "../../src/widgets/layout.ts";
import type { LayoutCx, Widget, WidgetId } from "../../src/widgets/widget.ts";
import { Harness, Leaf, Pile } from "./harness.ts";

test("widgets become layers placed in their parents", () => {
  const harness = new Harness();
  const [pile, [first, second]] = harness.pile([30, 50]);
  harness.sync();
  expect(harness.display.layerCount).toBe(3);
  // The root is given exactly the viewport.
  expect(harness.widgets.frame(pile)).toEqual(rect(0, 0, 800, 600));
  expect(harness.widgets.frame(first!)).toEqual(rect(0, 0, 30, 10));
  expect(harness.widgets.frame(second!)).toEqual(rect(30, 0, 50, 10));
  const hit = harness.display.hitTest(40, 5, 0);
  expect(hit).toBe(harness.widgets.layer(second!));
});

test("layout again without changes sends nothing", () => {
  const harness = new Harness();
  const [, [first]] = harness.pile([30, 50]);
  harness.sync();
  expect(harness.sync()).toBe(false);
  expect(harness.measures(first!)).toBe(1);
});

test("only what changed is measured again", () => {
  const harness = new Harness();
  const [, [first, second, third]] = harness.pile([30, 50, 20]);
  harness.sync();
  const leaf = harness.widgets.get(harness.ui, first!);
  leaf.widget.size = { ...leaf.widget.size, width: 40 };
  leaf.requestLayout();
  expect(harness.sync()).toBe(true);
  expect(harness.measures(first!)).toBe(2);
  expect(harness.measures(second!)).toBe(1);
  // The others moved, without being measured again.
  expect(harness.widgets.frame(third!)).toEqual(rect(90, 0, 20, 10));
});
