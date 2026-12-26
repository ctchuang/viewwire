import { expect, test } from "bun:test";
import { create, toBinary } from "@bufbuild/protobuf";
import { AppToDisplaySchema } from "../gen/viewwire/v1/viewwire_pb.js";
import { Display } from "./display.ts";

function transaction(opacity: number): Uint8Array {
  const layer = {
    id: 1,
    properties: {
      frame: { x: 10, y: 20, width: 30, height: 40 },
      backgroundColor: { red: 1, green: 0, blue: 0, alpha: 1 },
      text: { content: "Hi" },
      opacity,
    },
  };
  const message = create(AppToDisplaySchema, {
    body: {
      case: "transaction",
      value: {
        operations: [
          { kind: { case: "setLayer", value: layer } },
          { kind: { case: "setRoot", value: { id: 1 } } },
        ],
      },
    },
  });
  return toBinary(AppToDisplaySchema, message);
}

test("the display's scene draws what a transaction describes", () => {
  const display = new Display();
  display.apply(transaction(1), 0);
  expect(display.layerCount).toBe(1);
  const [fill, text] = display.draw(0);
  expect(fill).toMatchObject({
    kind: "fill",
    rect: [10, 20, 30, 40],
    color: [1, 0, 0, 1],
  });
  expect(text).toMatchObject({ kind: "text", text: "Hi" });
  expect(display.texts(0)).toEqual(["Hi"]);
  expect(display.hitTest(15, 25, 0)).toBe(1);
  expect(display.hitTest(5, 5, 0)).toBe(0);
});

test("the display's scene rejects what the display would", () => {
  const display = new Display();
  expect(() => display.apply(transaction(Number.NaN), 0)).toThrow(
    "invalid transaction",
  );
  expect(display.layerCount).toBe(0);
});

test("the display's scene says what moves by itself", () => {
  const display = new Display();
  display.apply(transaction(1), 0);
  expect(display.isAnimating(0)).toBe(false);
  const fade = { layerId: 1, to: { opacity: 0 }, durationMs: 100 };
  const handle = { layerId: 1, start: 10, end: 40, wheel: true };
  const message = create(AppToDisplaySchema, {
    body: {
      case: "transaction",
      value: {
        operations: [
          { kind: { case: "animate", value: fade } },
          { kind: { case: "setGestureValue", value: handle } },
        ],
      },
    },
  });
  display.apply(toBinary(AppToDisplaySchema, message), 0);
  expect(display.isAnimating(50)).toBe(true);
  expect(display.isAnimating(200)).toBe(false);

  // A wheel moves the gesture value, which the app would hear of.
  expect(display.wheel(0, -15, 0, 300)).toBe(false);
  expect(display.wheel(1, -15, 0, 300)).toBe(true);
  expect(display.takeGestureEvents().at(-1)).toEqual({
    phase: "ended",
    layer: 1,
    value: 0.5,
    span: 30,
  });
  expect(display.takeGestureEvents()).toEqual([]);
});

test("the display's scene counts what it draws offscreen", () => {
  const display = new Display();
  display.apply(transaction(1), 0);
  expect(display.offscreenCount(0)).toBe(0);
  const lens = { kind: { case: "lens" as const, value: { strength: 0.5 } } };
  const layer = { id: 1, properties: { subtreeEffect: lens } };
  const message = create(AppToDisplaySchema, {
    body: {
      case: "transaction",
      value: { operations: [{ kind: { case: "setLayer", value: layer } }] },
    },
  });
  display.apply(toBinary(AppToDisplaySchema, message), 0);
  expect(display.offscreenCount(0)).toBe(1);
  expect(display.offscreens(0)).toEqual([
    {
      kind: "endOffscreen",
      rect: [10, 20, 30, 40],
      cornerRadius: 0,
      opacity: 1,
      lens: 0.5,
    },
  ]);
  // The layer's fill is still described, where it ends up on the screen.
  expect(display.draw(0)[0]).toMatchObject({ kind: "fill" });
});

test("the display's scene says where a gradient runs", () => {
  const display = new Display();
  display.apply(transaction(1), 0);
  const stop = (position: number) => ({ position, color: { alpha: 1 } });
  const linear = { startX: 0.25, startY: 0, endX: 0.75, endY: 1 };
  const gradient = {
    shape: { case: "linear" as const, value: linear },
    stops: [stop(0), stop(0.5), stop(1)],
  };
  const layer = { id: 1, properties: { backgroundGradient: gradient } };
  const message = create(AppToDisplaySchema, {
    body: {
      case: "transaction",
      value: { operations: [{ kind: { case: "setLayer", value: layer } }] },
    },
  });
  display.apply(toBinary(AppToDisplaySchema, message), 0);
  expect(display.draw(0)[1]).toMatchObject({
    kind: "gradient",
    shape: { start: [0.25, 0], end: [0.75, 1] },
    stops: 3,
  });
});

test("the display's scene follows a pointer, and shows looks", () => {
  const display = new Display();
  display.apply(transaction(1), 0);
  const blue = { red: 0, green: 0, blue: 1, alpha: 1 };
  const pressed = { properties: { backgroundColor: blue }, enterMs: 100 };
  const looks = { layerId: 1, pressed };
  const message = create(AppToDisplaySchema, {
    body: {
      case: "transaction",
      value: { operations: [{ kind: { case: "setLooks", value: looks } }] },
    },
  });
  display.apply(toBinary(AppToDisplaySchema, message), 0);
  expect(display.pointer("down", 1, 1, 15, 25, 0)).toBe(true);
  expect(display.draw(100)[0]?.color).toEqual([0, 0, 1, 1]);
  display.pointer("up", 1, 1, 15, 25, 100);
  expect(display.draw(100)[0]?.color).toEqual([1, 0, 0, 1]);
  // @ts-expect-error: the scene knows the five phases only.
  expect(() => display.pointer("press", 1, 1, 15, 25, 0)).toThrow("unknown");
});
