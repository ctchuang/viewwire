import { expect, test } from "bun:test";
import { SceneProxy } from "../../src/index.ts";
import { Sizing, size } from "../../src/widgets/layout.ts";
import { Widgets } from "../../src/widgets/tree.ts";
import type { Widget, WidgetId } from "../../src/widgets/widget.ts";
import { Leaf } from "./harness.ts";

/** A tree of three leaves, the first of which is the root. */
function three() {
  const ui = new SceneProxy();
  const widgets = new Widgets<undefined>();
  const leaf = () => widgets.add(ui, new Leaf(10, 10));
  const [root, first, second] = [leaf(), leaf(), leaf()];
  widgets.setRoot(ui, root);
  return { ui, widgets, root, first, second };
}

test("children are drawn in their order, and move between parents", () => {
  const { ui, widgets, root, first, second } = three();
  widgets.setChildren(ui, root, [first, second]);
  expect(widgets.root).toBe(root);
  expect(widgets.children(root)).toEqual([first, second]);
  expect(widgets.parent(second)).toBe(root);
  expect(ui.parent(widgets.layer(second))).toBe(widgets.layer(root));

  // A child that is given to another widget leaves its parent.
  widgets.setChildren(ui, first, [second]);
  expect(widgets.children(root)).toEqual([first]);
  expect(ui.isWithin(widgets.layer(second), widgets.layer(first))).toBe(true);
  // A former child stays, without a parent.
  widgets.setChildren(ui, root, []);
  expect(widgets.parent(first)).toBeUndefined();
  expect(ui.parent(widgets.layer(first))).toBeUndefined();
  expect(widgets.exists(first)).toBe(true);
});

test("the root cannot be a child", () => {
  const { ui, widgets, root, first } = three();
  expect(() => widgets.setChildren(ui, first, [root])).toThrow(
    "the root cannot be a child",
  );
  widgets.setChildren(ui, root, [first]);
  expect(() => widgets.setRoot(ui, first)).toThrow("the root has no parent");
});

test("a child cannot be listed twice", () => {
  const { ui, widgets, root, first } = three();
  expect(() => widgets.setChildren(ui, root, [first, first])).toThrow("twice");
});

test("a widget cannot be its own ancestor", () => {
  const { ui, widgets, first, second } = three();
  widgets.setChildren(ui, first, [second]);
  expect(() => widgets.setChildren(ui, second, [first])).toThrow("cycle");
  expect(() => widgets.children(99 as WidgetId)).toThrow(
    "widget 99 does not exist",
  );
});

test("a refused cycle changes nothing", () => {
  const { ui, widgets, root, first, second } = three();
  widgets.setChildren(ui, root, [first]);
  widgets.setChildren(ui, first, [second]);
  widgets.layout(ui);
  ui.takeTransaction();
  const refused: [WidgetId, WidgetId[]][] = [
    [second, [second]],
    [second, [first]],
    [first, [second, first]],
  ];
  for (const [parent, children] of refused) {
    expect(() => widgets.setChildren(ui, parent, children)).toThrow("cycle");
    expect(widgets.children(root)).toEqual([first]);
    expect(widgets.children(first)).toEqual([second]);
    expect(widgets.children(second)).toEqual([]);
    expect(widgets.parent(first)).toBe(root);
    expect(widgets.parent(second)).toBe(first);
    expect(ui.takeTransaction()).toBeUndefined();
  }
  // The walks to the root still end.
  widgets.setSizing(second, Sizing.FILL);
  widgets.layout(ui);
  expect(widgets.frameInViewport(second).x).toBe(0);
});

test("removal takes a widget's descendants and their layers", () => {
  const { ui, widgets, root, first, second } = three();
  const unmounted: string[] = [];
  const noisy: Widget<never> = {
    measure: () => size(0, 0),
    unmount: () => unmounted.push("noisy"),
  };
  const inner = widgets.add(ui, noisy);
  widgets.setChildren(ui, root, [first, second]);
  widgets.setChildren(ui, first, [inner]);
  widgets.remove(ui, first);
  expect(unmounted).toEqual(["noisy"]);
  expect(widgets.exists(inner)).toBe(false);
  expect(widgets.children(root)).toEqual([second]);
  expect([widgets.length, ui.layerCount]).toEqual([2, 2]);
  widgets.remove(ui, root);
  expect(widgets.root).toBeUndefined();
  expect([widgets.length, ui.layerCount]).toEqual([0, 0]);
});
