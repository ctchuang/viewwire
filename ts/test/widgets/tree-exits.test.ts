import { expect, test } from "bun:test";
import { Harness, Leaf, Pile } from "./harness.ts";

test("a removed child leaves before its layers go", () => {
  const harness = new Harness();
  const { widgets } = harness;
  const [, [first, second]] = harness.fadingPile([30, 50]);
  harness.paint(first!, 0xff0000);
  harness.sync();
  expect(widgets.tickInterval()).toBeUndefined();

  widgets.remove(harness.ui, first!);
  harness.sync();
  // The widget is gone, and its layers fade while the other leaf slides
  // into its place.
  expect(widgets.length).toBe(2);
  expect(widgets.exists(first!)).toBe(false);
  expect(harness.display.layerCount).toBe(5);
  expect(harness.alpha(0xff0000, 0)).toBe(1);
  expect(harness.alpha(0xff0000, 500)).toBe(0.5);
  expect(widgets.frame(second!).x).toBe(0);
  const last = widgets.layer(second!);
  expect(harness.at(20, 500)).toBe(last);
  expect(harness.at(10, 500)).not.toBe(last);

  // Until the exit has played, the tree asks to be ticked.
  expect(widgets.tickInterval()).toBeDefined();
  widgets.tick(harness.ui);
  expect(harness.sync()).toBe(false);
  widgets.expireExits();
  widgets.tick(harness.ui);
  harness.sync();
  expect(harness.display.layerCount).toBe(3);
  expect(harness.alpha(0xff0000, 0)).toBeUndefined();
  expect(widgets.tickInterval()).toBeUndefined();
});

/** The colors drawn, bottom first, as hex digits: 0xf00 is red. */
function drawn(harness: Harness): number[] {
  const digit = (channel: number) => Math.round(channel * 15);
  return harness.display
    .draw(1)
    .flatMap((command) => (command.kind === "fill" ? [command.color] : []))
    .map(([red = 0, green = 0, blue = 0] = [0, 0, 0, 0]) => {
      return (digit(red) << 8) | (digit(green) << 4) | digit(blue);
    });
}

test("a leaving child is drawn where it was among its siblings", () => {
  const harness = new Harness();
  const [pile, leaves] = harness.fadingPile([10, 10, 10, 10]);
  const colors = [0xff0000, 0x00ff00, 0x0000ff, 0xffff00];
  leaves.forEach((leaf, index) => harness.paint(leaf, colors[index] ?? 0));
  harness.sync();
  expect(drawn(harness)).toEqual([0xf00, 0x0f0, 0x00f, 0xff0]);

  // As a view does: the widget is removed, then the rest are set again.
  const left = [...leaves];
  for (const gone of [1, 1, 0]) {
    for (const leaf of left.splice(gone, 1)) {
      harness.widgets.remove(harness.ui, leaf);
    }
    harness.setChildren(pile, left);
    harness.sync();
    expect(drawn(harness)).toEqual([0xf00, 0x0f0, 0x00f, 0xff0]);
  }
  const yellow = left[0]!;

  // New children go around the last one, and the leaving layers stay
  // before it, in their order.
  const [first, last] = [
    harness.add(new Leaf(5, 5)),
    harness.add(new Leaf(5, 5)),
  ];
  harness.paint(first, 0xff00ff);
  harness.paint(last, 0x00ffff);
  harness.setChildren(pile, [first, yellow, last]);
  harness.sync();
  expect(drawn(harness)).toEqual([0xf00, 0x0f0, 0x00f, 0xf0f, 0xff0, 0x0ff]);

  // When the yellow one moves to the front, what left before it does
  // not follow it.
  harness.setChildren(pile, [yellow, first, last]);
  harness.sync();
  expect(drawn(harness)).toEqual([0xf00, 0x0f0, 0x00f, 0xff0, 0xf0f, 0x0ff]);
});

test("children change while one is leaving", () => {
  const harness = new Harness();
  const [pile, [first, second]] = harness.fadingPile([30, 50]);
  harness.sync();
  harness.widgets.remove(harness.ui, first!);
  // The leaving layers stay while the children are set again.
  const added = harness.add(new Leaf(20, 10));
  harness.setChildren(pile, [added, second!]);
  harness.sync();
  expect(harness.display.layerCount).toBe(7);

  // Removing the parent takes the leaving layers with it.
  harness.widgets.remove(harness.ui, pile);
  harness.widgets.expireExits();
  harness.widgets.tick(harness.ui);
  expect(harness.widgets.isEmpty).toBe(true);
  expect(harness.ui.layerCount).toBe(0);
});

test("an item layer stays with the parent that made it", () => {
  const harness = new Harness();
  const { ui, widgets } = harness;
  const [pile, [first, second]] = harness.fadingPile([30, 50]);
  harness.sync();
  expect(ui.layerCount).toBe(5);

  // A child that moves to a parent without effects loses its item layer,
  // and one that is only taken out does too.
  const plain = harness.add(new Pile());
  harness.setChildren(pile, [second!, plain]);
  harness.setChildren(plain, [first!]);
  harness.sync();
  // The pile, two items, two leaves, and the plain pile.
  expect(ui.layerCount).toBe(6);
  harness.setChildren(pile, []);
  harness.sync();
  expect(ui.layerCount).toBe(4);

  // Without a transition, or with effects that name neither opacity nor
  // transform, children come and go at once.
  widgets.setLayoutTransition(pile, undefined);
  harness.setChildren(pile, [second!]);
  harness.sync();
  widgets.remove(ui, second!);
  expect(widgets.tickInterval()).toBeUndefined();
  expect(ui.layerCount).toBe(3);
});
