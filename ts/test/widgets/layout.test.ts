import { expect, test } from "bun:test";
import {
  Align,
  Constraints,
  Insets,
  Size,
  Sizing,
  size,
} from "../../src/widgets/layout.ts";

const PARENT: Constraints = {
  min: size(10, 0),
  max: size(200, Number.POSITIVE_INFINITY),
};

test("fit keeps the parent's constraints", () => {
  expect(Sizing.apply(Sizing.FIT, PARENT)).toEqual(PARENT);
});

test("fill takes the maximum where it is bounded", () => {
  const filled = Sizing.apply(Sizing.FILL, PARENT);
  expect(filled.min).toEqual(size(200, 0));
  expect(filled.max).toEqual(size(200, Number.POSITIVE_INFINITY));
});

test("fixed sizes stay within the parent's constraints", () => {
  const fixed = Sizing.apply(Sizing.fixed(500, 30), PARENT);
  expect(fixed).toEqual(Constraints.tight(size(200, 30)));
  const small = Sizing.apply(Sizing.fixed(Number.NaN, 5), PARENT);
  expect(small.min).toEqual(size(10, 5));
});

test("constrain clamps and replaces infinite sizes", () => {
  const endless = size(300, Number.POSITIVE_INFINITY);
  expect(Constraints.constrain(PARENT, endless)).toEqual(size(200, 0));
  expect(Constraints.constrain(PARENT, size(1, 7))).toEqual(size(10, 7));
});

test("deflate takes insets off both bounds", () => {
  const inner = Constraints.deflate(PARENT, Insets.symmetric(20, 5));
  expect(inner.min).toEqual(size(0, 0));
  expect(inner.max).toEqual(size(160, Number.POSITIVE_INFINITY));
  expect(Constraints.loosen(PARENT)).toEqual(Constraints.loose(PARENT.max));
});

test("alignment offsets into free space", () => {
  expect(Align.offset("start", 10)).toBe(0);
  expect(Align.offset("center", 10)).toBe(5);
  expect(Align.offset("end", 10)).toBe(10);
  expect(Align.offset("end", -4)).toBe(0);
});

test("insets add up along each axis", () => {
  const insets = Insets.symmetric(20, 5);
  expect(insets).toEqual({ left: 20, top: 5, right: 20, bottom: 5 });
  expect(Insets.horizontal(insets)).toBe(40);
  expect(Insets.vertical(insets)).toBe(10);
  expect(Insets.all(3)).toEqual(Insets.symmetric(3, 3));
  expect(Insets.ZERO).toEqual(Insets.all(0));
  expect(Size.ZERO).toEqual(size(0, 0));
});
