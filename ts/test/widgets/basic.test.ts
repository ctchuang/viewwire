// Tests of the basic widgets together, against the display's scene.

import { expect, test } from "bun:test";
import { rect } from "../../src/index.ts";
import { Insets, Sizing } from "../../src/widgets/layout.ts";
import { Stack, type StackOptions } from "../../src/widgets/stack.ts";
import type { WidgetRef } from "../../src/widgets/widget.ts";
import { Harness } from "./harness.ts";

/** A harness whose root is a stack made with `options`. */
function rooted(options: StackOptions = {}): [Harness, WidgetRef<Stack>] {
  const harness = new Harness();
  const root = harness.add(new Stack(options));
  harness.widgets.setRoot(harness.ui, root);
  return [harness, root];
}

const TOP_LEFT: StackOptions = { horizontal: "start", vertical: "start" };

test("a fitting stack wraps its child and padding", () => {
  const [harness, root] = rooted(TOP_LEFT);
  const panel = harness.add(new Stack({ padding: Insets.all(8) }));
  const child = harness.add(new Stack());
  harness.widgets.setSizing(child, Sizing.fixed(40, 20));
  harness.setChildren(panel, [child]);
  harness.setChildren(root, [panel]);
  harness.sync();
  expect(harness.widgets.frame(panel)).toEqual(rect(0, 0, 56, 36));
  expect(harness.widgets.frame(child)).toEqual(rect(8, 8, 40, 20));
});

test("a filling child takes the space inside the padding", () => {
  const [harness, root] = rooted({ padding: Insets.symmetric(10, 20) });
  const child = harness.add(new Stack());
  harness.widgets.setSizing(child, Sizing.FILL);
  harness.setChildren(root, [child]);
  harness.sync();
  expect(harness.widgets.frame(child)).toEqual(rect(10, 20, 780, 560));
});

test("children align to the end", () => {
  const [harness, root] = rooted({ horizontal: "end", vertical: "start" });
  const child = harness.add(new Stack());
  harness.widgets.setSizing(child, Sizing.fixed(100, 50));
  harness.setChildren(root, [child]);
  harness.sync();
  expect(harness.widgets.frame(child)).toEqual(rect(700, 0, 100, 50));
  harness.widgets.get(harness.ui, root).setAlign("center", "end");
  harness.sync();
  expect(harness.widgets.frame(child)).toEqual(rect(350, 550, 100, 50));
});

test("new padding lays a stack out again", () => {
  const [harness, root] = rooted(TOP_LEFT);
  const child = harness.add(new Stack());
  harness.widgets.setSizing(child, Sizing.fixed(100, 50));
  harness.setChildren(root, [child]);
  harness.sync();
  harness.widgets.get(harness.ui, root).setPadding(Insets.all(5));
  expect(harness.sync()).toBe(true);
  expect(harness.widgets.frame(child)).toEqual(rect(5, 5, 100, 50));
  // The same padding again changes nothing.
  harness.widgets.get(harness.ui, root).setPadding(Insets.all(5));
  expect(harness.sync()).toBe(false);
});
