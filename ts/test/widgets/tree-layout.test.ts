import { expect, test } from "bun:test";
import { easing, hex, rect } from "../../src/index.ts";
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

test("the root follows the viewport", () => {
  const harness = new Harness();
  const [pile, [leaf]] = harness.pile([30]);
  harness.sync();
  harness.ui.setViewport(400, 300);
  expect(harness.sync()).toBe(true);
  expect(harness.widgets.frame(pile)).toEqual(rect(0, 0, 400, 300));
  expect(harness.widgets.frame(leaf!)).toEqual(rect(0, 0, 30, 10));
});

test("sizing narrows what a widget may be", () => {
  const harness = new Harness();
  const [, [first, second]] = harness.pile([30, 50]);
  harness.widgets.setSizing(first!, Sizing.fixed(70, 5));
  harness.widgets.setSizing(second!, { width: "fit", height: "fill" });
  expect(harness.widgets.sizing(first!)).toEqual(Sizing.fixed(70, 5));
  harness.sync();
  expect(harness.widgets.frame(first!)).toEqual(rect(0, 0, 70, 5));
  expect(harness.widgets.frame(second!)).toEqual(rect(70, 0, 50, 600));
});

test("a child moves between parents and removal takes its layers", () => {
  const harness = new Harness();
  const [root, [leaf]] = harness.pile([30]);
  const inner = harness.add(new Pile());
  harness.setChildren(inner, [leaf!]);
  harness.setChildren(root, [inner]);
  harness.sync();
  expect(harness.widgets.parent(leaf!)).toBe(inner);
  expect(harness.widgets.frame(inner)).toEqual(rect(0, 0, 30, 10));
  expect(harness.display.layerCount).toBe(3);

  harness.widgets.remove(harness.ui, inner);
  harness.sync();
  expect(harness.widgets.exists(leaf!)).toBe(false);
  expect(harness.widgets.length).toBe(1);
  expect(harness.display.layerCount).toBe(1);
  expect(harness.widgets.children(root)).toEqual([]);
});

test("a frame in the viewport adds the frames of the ancestors", () => {
  const harness = new Harness();
  const [root, [first, moved]] = harness.pile([30, 50]);
  const inner = harness.add(new Pile());
  harness.setChildren(inner, [moved!]);
  harness.setChildren(root, [first!, inner]);
  harness.sync();
  expect(harness.widgets.frame(moved!)).toEqual(rect(0, 0, 50, 10));
  expect(harness.widgets.frameInViewport(moved!)).toEqual(rect(30, 0, 50, 10));
});

/** Measures a widget that is not its child. */
class Thief implements Widget<never> {
  constructor(private readonly victim: WidgetId) {}

  measure(cx: LayoutCx, constraints: Constraints): Size {
    return cx.measure(this.victim, constraints);
  }
}

test("a widget cannot lay out another widget's child", () => {
  const harness = new Harness();
  const pile = harness.add(new Pile());
  const leaf = harness.add(new Leaf(30, 10));
  harness.setChildren(pile, [leaf]);
  const thief = harness.add(new Thief(leaf));
  harness.widgets.setRoot(harness.ui, thief);
  expect(() => harness.sync()).toThrow("lays out only its own children");
});

test("styles reach the root layer", () => {
  const harness = new Harness();
  const [pile] = harness.pile([]);
  const { ui, widgets } = harness;
  widgets.setStyle(ui, pile, { backgroundColor: hex(0xff0000) });
  const fade = { durationMs: 100, easing: easing.LINEAR };
  widgets.animate(ui, pile, { opacity: 0 }, fade);
  harness.sync();
  const fill = harness.display.draw(50).find((drawn) => drawn.kind === "fill");
  expect(fill?.color).toEqual([1, 0, 0, 0.5]);

  widgets.animateFrom(ui, pile, { opacity: 0.5 }, { opacity: 1 }, fade);
  harness.sync();
  const [again] = harness.display.draw(0);
  expect(again?.color).toEqual([1, 0, 0, 0.5]);
});
