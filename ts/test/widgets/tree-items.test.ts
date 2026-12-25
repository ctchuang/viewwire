import { expect, test } from "bun:test";
import { rect } from "../../src/index.ts";
import { A_SECOND, Harness, Leaf } from "./harness.ts";

test("a child added later enters on an item layer", () => {
  const harness = new Harness();
  const [pile, [first, second]] = harness.fadingPile([30, 50]);
  harness.sync();
  // Each leaf has an item layer around it. The children the pile started
  // with do not enter, and presses still reach them.
  expect(harness.display.layerCount).toBe(5);
  expect(harness.alpha(0x0000ff, 0)).toBe(1);
  expect(harness.at(40, 0)).toBe(harness.widgets.layer(second!));
  expect(harness.widgets.frame(second!)).toEqual(rect(30, 0, 50, 10));

  const added = harness.add(new Leaf(20, 10));
  harness.paint(added, 0xff0000);
  harness.setChildren(pile, [first!, second!, added]);
  harness.sync();
  expect(harness.display.layerCount).toBe(7);
  // Fully faded, it is not drawn at all.
  expect(harness.alpha(0xff0000, 0)).toBeUndefined();
  expect(harness.alpha(0xff0000, 500)).toBe(0.5);
  expect(harness.alpha(0xff0000, 1000)).toBe(1);
  // It is in its place from the start, though not hit while it cannot
  // be seen, and the other leaves are untouched.
  expect(harness.at(85, 0)).toBe(harness.widgets.layer(pile));
  expect(harness.at(85, 1)).toBe(harness.widgets.layer(added));
  expect(harness.alpha(0x0000ff, 500)).toBe(1);
});

test("effects given later wrap the children already there", () => {
  const harness = new Harness();
  const [pile, [, second]] = harness.pile([30, 50]);
  harness.sync();
  expect(harness.display.layerCount).toBe(3);
  harness.widgets.setLayoutTransition(pile, A_SECOND);
  harness.widgets.setItemEffects(harness.ui, pile, undefined, { opacity: 0 });
  harness.sync();
  expect(harness.display.layerCount).toBe(5);
  // The leaves are where they were, at once.
  expect(harness.at(40, 0)).toBe(harness.widgets.layer(second!));
});
