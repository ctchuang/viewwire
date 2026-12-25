import { expect, test } from "bun:test";
import { type Transition, easing } from "../../src/index.ts";
import { Sizing } from "../../src/widgets/layout.ts";
import { Harness, Leaf, Pile } from "./harness.ts";

const A_SECOND: Transition = { durationMs: 1000, easing: easing.LINEAR };

test("a widget with a layout transition slides the children it places", () => {
  const harness = new Harness();
  const [pile, [first, second]] = harness.pile([30, 50]);
  harness.widgets.setLayoutTransition(pile, A_SECOND);
  harness.sync();
  const layer = [first!, second!].map((leaf) => harness.widgets.layer(leaf));
  // The first frames are set at once.
  expect(harness.at(40, 0)).toBe(layer[1]!);

  // The first leaf grows to 130 wide, which moves the second from 30 to
  // 130: halfway there, the first is 80 wide and the second starts at 80.
  harness.widgets.setSizing(first!, Sizing.fixed(130, 10));
  harness.sync();
  expect(harness.widgets.frame(second!).x).toBe(130);
  expect(harness.at(40, 0)).toBe(layer[1]!);
  expect(harness.at(75, 500)).toBe(layer[0]!);
  expect(harness.at(85, 500)).toBe(layer[1]!);
  expect(harness.at(125, 1000)).toBe(layer[0]!);
  expect(harness.at(135, 1000)).toBe(layer[1]!);
});

test("a new child takes its first frame at once", () => {
  const harness = new Harness();
  const [pile, [first, second]] = harness.pile([30, 50]);
  harness.widgets.setLayoutTransition(pile, A_SECOND);
  harness.sync();

  const added = harness.add(new Leaf(20, 10));
  harness.setChildren(pile, [first!, added, second!]);
  harness.sync();
  // The new leaf is in its place from the start, under the one after
  // it, which slides from 30 to 50 to make room: halfway, it is at 40.
  const fresh = harness.widgets.layer(added);
  const last = harness.widgets.layer(second!);
  expect(harness.at(31, 500)).toBe(fresh);
  expect(harness.at(45, 500)).toBe(last);
  expect(harness.at(45, 1000)).toBe(fresh);
  expect(harness.at(55, 1000)).toBe(last);
});

test("a widget without a transition takes its ancestor's", () => {
  const harness = new Harness();
  const { widgets } = harness;
  const outer = harness.add(new Pile());
  const inner = harness.add(new Pile());
  const leaves = [harness.add(new Leaf(30, 10)), harness.add(new Leaf(50, 10))];
  const [first, second] = leaves;
  harness.setChildren(inner, leaves);
  harness.setChildren(outer, [inner]);
  widgets.setRoot(harness.ui, outer);
  widgets.setLayoutTransition(outer, A_SECOND);
  expect(widgets.layoutTransition(inner)).toEqual(A_SECOND);
  expect(widgets.layoutTransition(first!)).toEqual(A_SECOND);
  harness.sync();

  widgets.setSizing(first!, Sizing.fixed(130, 10));
  harness.sync();
  expect(harness.at(85, 500)).toBe(widgets.layer(second!));

  // Its own transition comes first, and `undefined` gives the ancestor's
  // back.
  const fast = { durationMs: 100, easing: easing.LINEAR };
  widgets.setLayoutTransition(inner, fast);
  expect(widgets.layoutTransition(inner)).toEqual(fast);
  expect(widgets.layoutTransition(outer)).toEqual(A_SECOND);
  widgets.setLayoutTransition(inner, undefined);
  expect(widgets.layoutTransition(inner)).toEqual(A_SECOND);
});

test("a layout at once moves frames without their transition", () => {
  const harness = new Harness();
  const [pile, [first, second]] = harness.pile([30, 50]);
  harness.widgets.setLayoutTransition(pile, A_SECOND);
  harness.sync();

  harness.widgets.setSizing(first!, Sizing.fixed(130, 10));
  harness.widgets.layoutAtOnce(harness.ui);
  harness.sync();
  const last = harness.widgets.layer(second!);
  expect(harness.at(135, 0)).toBe(last);
  expect(harness.at(85, 0)).not.toBe(last);

  // The next pass animates again.
  harness.widgets.setSizing(first!, Sizing.fixed(30, 10));
  harness.sync();
  expect(harness.at(85, 500)).toBe(last);
});
