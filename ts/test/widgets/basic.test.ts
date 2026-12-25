// Tests of the basic widgets together, against the display's scene.

import { expect, test } from "bun:test";
import { HorizontalAlignment, easing, hex, rect } from "../../src/index.ts";
import { Label } from "../../src/widgets/label.ts";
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

test("a stack centers a label that fits one line", () => {
  const [harness, root] = rooted();
  const font = { family: "sans-serif", size: 20 };
  const label = harness.add(new Label("Hello", { font }));
  harness.setChildren(root, [label]);
  harness.sync();
  // Five characters of an estimated 11 pixels, in a line 25 high.
  expect(harness.widgets.frame(label)).toEqual(rect(372.5, 287.5, 55, 25));
  expect(harness.display.texts(0)).toEqual(["Hello"]);
  const hit = harness.display.hitTest(400, 300, 0);
  expect(hit).toBe(harness.widgets.layer(label));
});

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

test("new text resizes the label and its panel", () => {
  const [harness, root] = rooted(TOP_LEFT);
  const panel = harness.add(new Stack({ padding: Insets.all(4) }));
  const label = harness.add(new Label("7"));
  harness.setChildren(panel, [label]);
  harness.setChildren(root, [panel]);
  harness.sync();
  const narrow = harness.widgets.frame(panel).width;
  harness.widgets.get(harness.ui, label).setText("1234");
  harness.sync();
  expect(harness.widgets.frame(panel).width).toBeGreaterThan(narrow);
  expect(harness.display.texts(0)).toEqual(["1234"]);
});

test("a label changes its look", () => {
  const [harness, root] = rooted();
  const id = harness.add(new Label("=", { color: hex(0xffffff) }));
  harness.setChildren(root, [id]);
  harness.sync();
  const label = harness.widgets.get(harness.ui, id);
  label.setAlignment(HorizontalAlignment.RIGHT);
  label.setFont({ family: "monospace", size: 30 });
  label.setColor(hex(0x00ff00));
  label.animateColor(hex(0xff0000), { durationMs: 100, easing: easing.LINEAR });
  expect(label.widget.text).toBe("=");
  harness.sync();
  expect(harness.display.texts(0)).toEqual(["="]);
  const [text] = harness.display.draw(50);
  expect(text).toMatchObject({ fontSize: 30, color: [0.5, 0.5, 0, 1] });
  // Thirty pixels of a line 38 high, estimated 17 wide.
  expect(harness.widgets.frame(id)).toMatchObject({ width: 17, height: 38 });
});

test("a font that leaves out a default is the same font", () => {
  const [harness, root] = rooted();
  const id = harness.add(new Label("="));
  harness.setChildren(root, [id]);
  harness.sync();
  harness.widgets.get(harness.ui, id).setFont({ size: 16, weight: 400 });
  expect(harness.sync()).toBe(false);
});
