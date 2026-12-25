import { expect, test } from "bun:test";
import type { PointerPhase } from "../../src/index.ts";
import { Drag } from "../../src/widgets/drag.ts";
import type { WidgetPointer } from "../../src/widgets/widget.ts";

function event(
  phase: PointerPhase,
  pointerId: number,
  [x, y]: [number, number],
  inside = true,
): WidgetPointer {
  return { phase, pointerId, x, y, inside, layer: undefined };
}

test("small movements are not a drag", () => {
  const drag = new Drag();
  const down = drag.pointer(event("down", 1, [10, 10]));
  expect(down).toEqual({ kind: "pressed", x: 10, y: 10 });
  expect(drag.pointer(event("move", 1, [13, 12]))).toBeUndefined();
  expect([drag.isPressed, drag.isDragging]).toEqual([true, false]);
  const up = drag.pointer(event("up", 1, [13, 12]));
  expect(up).toEqual({ kind: "released", x: 13, y: 12, dragged: false });
  expect(drag.isPressed).toBe(false);
});

test("past the slop every movement is reported", () => {
  const drag = new Drag();
  drag.pointer(event("down", 1, [10, 10]));
  const moved = drag.pointer(event("move", 1, [20, 10]));
  expect(moved).toEqual({ kind: "moved", x: 20, y: 10, dx: 10, dy: 0 });
  expect(drag.isDragging).toBe(true);
  // Back within the slop, it is still a drag.
  const back = drag.pointer(event("move", 1, [11, 10]));
  expect(back).toMatchObject({ kind: "moved", dx: 1 });
  const up = drag.pointer(event("up", 1, [11, 10]));
  expect(up).toMatchObject({ kind: "released", dragged: true });
  expect(drag.isDragging).toBe(false);
});

test("other pointers are ignored while pressed", () => {
  const drag = new Drag();
  drag.pointer(event("down", 1, [0, 0]));
  expect(drag.pointer(event("down", 2, [0, 0]))).toBeUndefined();
  expect(drag.pointer(event("move", 2, [50, 0]))).toBeUndefined();
  expect(drag.pointer(event("up", 2, [50, 0]))).toBeUndefined();
  expect([drag.isPressed, drag.isDragging]).toEqual([true, false]);
});

test("a cancellation ends the drag", () => {
  const drag = new Drag();
  drag.pointer(event("down", 1, [0, 0]));
  drag.pointer(event("move", 1, [50, 0]));
  const cancel = drag.pointer(event("cancel", 1, [50, 0]));
  expect(cancel).toEqual({ kind: "cancelled" });
  expect([drag.isPressed, drag.isDragging]).toEqual([false, false]);
});

test("a drag must begin inside", () => {
  const drag = new Drag();
  expect(drag.pointer(event("down", 1, [0, 0], false))).toBeUndefined();
  expect(drag.pointer(event("move", 1, [50, 0]))).toBeUndefined();
});
