import { expect, test } from "bun:test";
import { SceneProxy } from "../../src/index.ts";
import { type Size, size } from "../../src/widgets/layout.ts";
import { Widgets } from "../../src/widgets/tree.ts";
import type { Widget } from "../../src/widgets/widget.ts";
import { Leaf } from "./harness.ts";

/** Has no size, and nothing in common with a leaf. */
class Other implements Widget<never> {
  measure(): Size {
    return size(0, 0);
  }
}

test("a widget and the layers can be borrowed together", () => {
  const ui = new SceneProxy();
  const widgets = new Widgets<undefined>();
  const leaf = widgets.get(ui, widgets.add(ui, new Leaf(10, 10)));
  const layer = leaf.layer;
  leaf.widget.size = size(20, 20);
  const dot = leaf.ui.createLayer();
  leaf.ui.setChildren(layer, [dot]);
  expect(leaf.widget.size).toEqual(size(20, 20));
  expect(leaf.ui.isWithin(dot, layer)).toBe(true);
});

test("an ID casts to a reference of its widget's type", () => {
  const ui = new SceneProxy();
  const widgets = new Widgets<undefined>();
  const leaf = widgets.add(ui, new Leaf(10, 10));
  const id: number = leaf;
  expect(widgets.cast(Leaf, leaf)).toBe(leaf);
  expect(widgets.widget(widgets.cast(Leaf, leaf)).size.width).toBe(10);
  expect(id).toBe(1);
});

test("casting to another type throws", () => {
  const ui = new SceneProxy();
  const widgets = new Widgets<undefined>();
  const leaf = widgets.add(ui, new Leaf(10, 10));
  expect(() => widgets.cast(Other, leaf)).toThrow(
    "a widget reference has its widget's type",
  );
});

test("a widget is found by its class and what it holds", () => {
  const ui = new SceneProxy();
  const widgets = new Widgets<undefined>();
  expect(widgets.isEmpty).toBe(true);
  const narrow = widgets.add(ui, new Leaf(10, 10));
  const wide = widgets.add(ui, new Leaf(90, 10));
  widgets.add(ui, new Other());
  expect(widgets.find(Leaf, (leaf) => leaf.size.width > 50)).toBe(wide);
  expect(widgets.find(Leaf, (leaf) => leaf.size.width > 99)).toBeUndefined();
  expect(widgets.length).toBe(3);
  expect(widgets.exists(narrow)).toBe(true);
  expect(ui.exists(widgets.layer(narrow))).toBe(true);
});

test("a widget is added once", () => {
  const ui = new SceneProxy();
  const widgets = new Widgets<never>();
  const leaf = new Leaf(10, 10);
  const id = widgets.add(ui, leaf);
  expect(() => widgets.add(ui, leaf)).toThrow(
    "a widget is added to a tree once",
  );
  // Not to another tree either, and the refusal makes no layer.
  expect(() => new Widgets<never>().add(ui, leaf)).toThrow("once");
  expect([widgets.length, ui.layerCount]).toEqual([1, 1]);
  // A widget that was removed is in no tree.
  widgets.remove(ui, id);
  expect(widgets.exists(widgets.add(ui, leaf))).toBe(true);
});
