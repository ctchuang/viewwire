import { expect, test } from "bun:test";
import type { PointerPhase } from "../../src/index.ts";
import { Press } from "../../src/widgets/press.ts";
import type { WidgetPointer } from "../../src/widgets/widget.ts";

function event(
  phase: PointerPhase,
  pointerId: number,
  inside: boolean,
): WidgetPointer {
  return { phase, pointerId, x: 0, y: 0, inside, layer: undefined };
}

test("a release inside taps", () => {
  const press = new Press();
  const down = press.pointer(event("down", 1, true));
  expect(down).toEqual({ kind: "pressed" });
  expect(press.isPressed).toBe(true);
  expect(press.pointer(event("move", 1, false))).toBeUndefined();
  const up = press.pointer(event("up", 1, true));
  expect(up).toEqual({ kind: "released", tapped: true });
  expect(press.isPressed).toBe(false);
});

test("a release outside or a cancellation does not tap", () => {
  const press = new Press();
  press.pointer(event("down", 1, true));
  const up = press.pointer(event("up", 1, false));
  expect(up).toEqual({ kind: "released", tapped: false });
  press.pointer(event("down", 1, true));
  const cancel = press.pointer(event("cancel", 1, true));
  expect(cancel).toEqual({ kind: "released", tapped: false });
});

test("other pointers are ignored while pressed", () => {
  const press = new Press();
  press.pointer(event("down", 1, true));
  expect(press.pointer(event("down", 2, true))).toBeUndefined();
  expect(press.pointer(event("up", 2, true))).toBeUndefined();
  expect(press.isPressed).toBe(true);
});

test("a press must begin inside", () => {
  const press = new Press();
  expect(press.pointer(event("down", 1, false))).toBeUndefined();
  expect(press.pointer(event("up", 1, true))).toBeUndefined();
});
