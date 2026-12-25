import { expect, test } from "bun:test";
import { Align, Insets, Size, size } from "../../src/widgets/layout.ts";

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
