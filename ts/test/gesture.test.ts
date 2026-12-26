import { expect, test } from "bun:test";
import {
  type SetGestureValue,
  SetGestureValue_Axis,
  SetGestureValue_Tap,
} from "../gen/viewwire/v1/viewwire_pb.js";
import { EASE_OUT } from "../src/easing.ts";
import { Deceleration, GestureValue } from "../src/gesture.ts";
import type { LayerId } from "../src/layer-id.ts";
import { SceneProxy } from "../src/scene-proxy.ts";
import { type Rect, hex, rect } from "../src/values.ts";
import { Display } from "./display.ts";
import { encode, last, taken } from "./helpers.ts";

/** Sends the pending changes to the display, and returns the last
 * operation, which must be a gesture value. */
function sent(ui: SceneProxy, display: Display): SetGestureValue {
  const transaction = taken(ui);
  const kind = last(transaction);
  if (kind.case !== "setGestureValue") {
    throw new Error(`not a gesture value: ${kind.case}`);
  }
  display.apply(encode(transaction), 0);
  return kind.value;
}

test("gesture values reach the display", () => {
  const ui = new SceneProxy();
  const display = new Display();
  const handle = ui.createLayer({ frame: rect(0, 0, 100, 10) });
  const knob = ui.createLayer({ frame: rect(0, 0, 10, 10) });
  ui.setChildren(handle, [knob]);
  ui.setRoot(handle);
  const gesture = GestureValue.vertical(0, 100, 2).bind(
    knob,
    { opacity: 0 },
    { opacity: 1 },
  );
  ui.setGestureValue(handle, gesture);
  const op = sent(ui, display);
  expect(op.layerId).toBe(handle);
  expect(op.axis).toBe(SetGestureValue_Axis.Y);
  // Clamped.
  expect(op.value).toBe(1);
  expect(op.bindings[0]).toMatchObject({
    layerId: knob,
    atStart: { opacity: 0 },
    atEnd: { opacity: 1 },
  });
});

test("snap points and taps reach the display", () => {
  const ui = new SceneProxy();
  const display = new Display();
  const handle = ui.createLayer({ frame: rect(0, 0, 100, 10) });
  ui.setRoot(handle);
  const gesture = GestureValue.horizontal(0, 100, 0)
    .relative()
    .snapPoints([0, 1])
    .tapToNextSnapPoint()
    .transition({ durationMs: 100, easing: EASE_OUT });
  ui.setGestureValue(handle, gesture);
  const op = sent(ui, display);
  expect(op.axis).toBe(SetGestureValue_Axis.X);
  expect(op.relative).toBe(true);
  expect(op.snapPoints).toEqual([0, 1]);
  expect(op.tap).toBe(SetGestureValue_Tap.NEXT_SNAP_POINT);
  expect(op.transitionMs).toBe(100);
  expect(op.transitionEasing).toMatchObject(EASE_OUT);
});

test("momentum and the wheel reach the display", () => {
  const ui = new SceneProxy();
  const display = new Display();
  const handle = ui.createLayer({ frame: rect(0, 0, 100, 100) });
  ui.setRoot(handle);
  const gesture = GestureValue.vertical(0, -400, 0)
    .relative()
    .momentum(Deceleration.NORMAL)
    .wheel()
    .rubberBand(100);
  ui.setGestureValue(handle, gesture);
  const op = sent(ui, display);
  expect(op.decelerationRate).toBe(0.998);
  expect(op.wheel).toBe(true);
  expect(op.rubberBand).toBe(100);
  // Wheeling down 100 scrolls a quarter of the way.
  expect(display.wheel(handle, 0, 100, 0)).toBe(true);
  expect(display.takeGestureEvents().at(-1)?.value).toBe(0.25);
});

test("a plain gesture value asks for nothing more", () => {
  const ui = new SceneProxy();
  const handle = ui.createLayer({ frame: rect(0, 0, 100, 100) });
  ui.setRoot(handle);
  ui.setGestureValue(handle, GestureValue.horizontal(10, 90, Number.NaN));
  expect(sent(ui, new Display())).toMatchObject({
    start: 10,
    end: 90,
    value: 0,
    bindings: [],
    relative: false,
    snapPoints: [],
    tap: SetGestureValue_Tap.NEAREST,
    transitionMs: 0,
    decelerationRate: 0,
    wheel: false,
    rubberBand: 0,
  });
  expect(GestureValue.horizontal(0, 1, -3).state.value).toBe(0);
});

test("a gesture value is not changed by what is made of it", () => {
  const plain = GestureValue.horizontal(0, 1, 0);
  const wheeled = plain.wheel().snapPoints([0.5]);
  expect(plain.state.wheel).toBe(false);
  expect(plain.state.snapPoints).toEqual([]);
  expect(wheeled.state.wheel).toBe(true);
});

test("a rubber band has a length", () => {
  const gesture = GestureValue.vertical(0, 1, 0);
  for (const length of [-1, Number.NaN, Infinity]) {
    expect(() => gesture.rubberBand(length)).toThrow(
      "a rubber band's length is not negative",
    );
  }
});

test("a deceleration rate is below 1", () => {
  for (const rate of [1, 0.89, Number.NaN, 1 - 1e-12]) {
    expect(() => new Deceleration(rate)).toThrow(
      "a deceleration rate is from 0.9 to below 1",
    );
  }
  expect(new Deceleration(0.9).rate).toBe(0.9);
  expect(Deceleration.FAST.rate).toBe(0.99);
});

test("snap points are from 0 to 1", () => {
  const gesture = GestureValue.horizontal(0, 1, 0);
  expect(() => gesture.snapPoints([2])).toThrow("snap points are from 0 to 1");
  expect(() => gesture.snapPoints([Number.NaN])).toThrow("snap points");
  const many = Array.from({ length: 17 }, () => 0.5);
  expect(() => gesture.snapPoints(many)).toThrow("at most 16 snap points");
  expect(() => gesture.snapPoints(many.slice(1))).not.toThrow();
});

test("a binding sets the same properties at both ends", () => {
  const ui = new SceneProxy();
  const layer = ui.createLayer();
  const gesture = GestureValue.horizontal(0, 1, 0);
  expect(() =>
    gesture.bind(layer, { opacity: 0 }, { backgroundColor: hex(0) }),
  ).toThrow("the same properties at both ends");
  expect(() =>
    gesture.bind(layer, { cornerRadius: 0 }, { cornerRadius: 1 }),
  ).toThrow("a binding sets only");
});

test("a gesture value binds at most 16 layers, which exist", () => {
  const ui = new SceneProxy();
  const handle = ui.createLayer({ frame: rect(0, 0, 100, 100) });
  ui.setRoot(handle);
  const layers = Array.from({ length: 16 }, () => ui.createLayer());
  ui.setChildren(handle, layers);
  const bind = (gesture: GestureValue, layer: LayerId) =>
    gesture.bind(layer, { opacity: 0 }, { opacity: 1 });
  const full = layers.reduce(bind, GestureValue.horizontal(0, 1, 0));
  expect(() => bind(full, handle)).toThrow("binds at most 16 layers");
  ui.setGestureValue(handle, full);
  expect(sent(ui, new Display()).bindings.length).toBe(16);

  const gone = ui.createLayer();
  ui.remove(gone);
  const dangling = bind(GestureValue.horizontal(0, 1, 0), gone);
  expect(() => ui.setGestureValue(handle, dangling)).toThrow("does not exist");
  expect(() => ui.setGestureValue(gone, full)).toThrow("does not exist");
});

test("a gesture value needs two ends", () => {
  expect(() => GestureValue.horizontal(5, 5, 0)).toThrow(
    "two different finite ends",
  );
  expect(() => GestureValue.vertical(0, Infinity, 0)).toThrow("finite ends");
  // As the protocol carries them, in single precision, these are equal.
  expect(() => GestureValue.vertical(1, 1 + 1e-12, 0)).toThrow("finite ends");
});

test("a gesture value's transition plays once without a delay", () => {
  const gesture = GestureValue.horizontal(0, 1, 0);
  expect(() => gesture.transition({ durationMs: 100, delayMs: 1 })).toThrow(
    "a gesture value's transition plays once, without a delay",
  );
  expect(() => gesture.transition({ durationMs: 100, plays: 2 })).toThrow(
    "plays once",
  );
});

test("a gesture value is not changed by what it was made of", () => {
  const layer = 1 as LayerId;
  const atStart: { opacity: number; frame?: Rect } = { opacity: 0 };
  const atEnd: { opacity?: number } = { opacity: 1 };
  const points = [0, 1];
  const transition = { durationMs: 100, delayMs: 0 };
  const value = GestureValue.horizontal(0, 100, 0)
    .bind(layer, atStart, atEnd)
    .snapPoints(points)
    .transition(transition);
  // What a binding may not set, ends that differ, a point outside, and
  // a delay.
  atStart.frame = rect(0, 0, 1, 1);
  delete atEnd.opacity;
  points.push(7);
  transition.delayMs = 500;
  const { bindings, snapPoints } = value.state;
  expect(bindings).toEqual([
    { layer, atStart: { opacity: 0 }, atEnd: { opacity: 1 } },
  ]);
  expect(snapPoints).toEqual([0, 1]);
  expect(value.state.transition).toEqual({ durationMs: 100, delayMs: 0 });
  // Nor can it be changed itself.
  expect(() => (bindings as object[]).push({})).toThrow(TypeError);
  expect(() => (snapPoints as number[]).push(7)).toThrow(TypeError);
  expect(() => {
    (value.state as { start: number }).start = 100;
  }).toThrow(TypeError);
  expect(() => {
    (bindings[0]?.atEnd as { frame: unknown }).frame = rect(0, 0, 1, 1);
  }).toThrow(TypeError);
});
