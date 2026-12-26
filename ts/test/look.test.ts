import { expect, test } from "bun:test";
import type { Transition } from "../src/animation.ts";
import { EASE_OUT } from "../src/easing.ts";
import { Look } from "../src/look.ts";
import { SceneProxy } from "../src/scene-proxy.ts";
import { type Rect, hex, rect } from "../src/values.ts";
import { Display } from "./display.ts";
import { encode, last, taken } from "./helpers.ts";

const quick: Transition = { durationMs: 50, easing: EASE_OUT };

test("looks reach the display", () => {
  const ui = new SceneProxy();
  const display = new Display();
  const layer = ui.createLayer({ frame: rect(0, 0, 10, 10) });
  ui.setRoot(layer);
  const pressed = new Look({ opacity: 0.5 }, quick, { durationMs: 80 });
  ui.setLooks(layer, undefined, pressed);
  const transaction = taken(ui);
  const kind = last(transaction);
  if (kind.case !== "setLooks") {
    throw new Error(`not looks: ${kind.case}`);
  }
  const looks = kind.value;
  expect(looks.layerId).toBe(layer);
  expect(looks.hover).toBeUndefined();
  expect(looks.pressed).toMatchObject({
    properties: { opacity: 0.5 },
    enterMs: 50,
    enterEasing: EASE_OUT,
    exitMs: 80,
  });
  expect(looks.pressed?.exitEasing).toBeUndefined();
  display.apply(encode(transaction), 0);
});

test("a look can set everything a look may set, and both can be removed", () => {
  const ui = new SceneProxy();
  const display = new Display();
  const layer = ui.createLayer({ frame: rect(0, 0, 10, 10) });
  ui.setRoot(layer);
  const everything = {
    opacity: 0.5,
    backgroundColor: hex(0x112233),
    textColor: hex(0xffffff),
    transform: { scale: [0.95, 0.95] },
    shadow: { color: hex(0), offset: [0, 2], radius: 4 },
  } as const;
  const look = new Look(everything, quick, quick);
  ui.setLooks(layer, look, look);
  ui.setLooks(layer, undefined, undefined);
  display.apply(encode(taken(ui)), 0);
});

test("a look cannot set other properties", () => {
  expect(() => new Look({ cornerRadius: 4 }, quick, quick)).toThrow(
    "a look sets only",
  );
});

test("a look fades once without a delay", () => {
  const look = (transition: Transition) => () =>
    new Look({ opacity: 0.5 }, transition, quick);
  expect(look({ ...quick, delayMs: 10 })).toThrow("without a delay");
  expect(look({ ...quick, plays: 2 })).toThrow("without a delay");
  expect(look({ ...quick, plays: "forever" })).toThrow("without a delay");
  expect(look({ ...quick, autoreverse: true })).toThrow("without a delay");
  expect(() => new Look({ opacity: 0.5 }, quick, { durationMs: -1 })).toThrow(
    "whole milliseconds",
  );
});

test("a look needs a layer that exists, and values the display accepts", () => {
  const ui = new SceneProxy();
  const layer = ui.createLayer();
  ui.remove(layer);
  const look = new Look({ opacity: 0.5 }, quick, quick);
  expect(() => ui.setLooks(layer, look, undefined)).toThrow("does not exist");
  const other = ui.createLayer();
  const invisible = new Look({ opacity: -1 }, quick, quick);
  expect(() => ui.setLooks(other, undefined, invisible)).toThrow("opacity");
});

test("a look is not changed by what it was made of", () => {
  const props: { opacity: number; frame?: Rect } = { opacity: 0.5 };
  const enter = { durationMs: 50, delayMs: 0 };
  const exit = { durationMs: 80 };
  const look = new Look(props, enter, exit);
  // What a look may not set, and a delay it may not have.
  props.frame = rect(0, 0, 1, 1);
  props.opacity = 0.25;
  enter.delayMs = 500;
  enter.durationMs = 0.5;
  exit.durationMs = -1;
  expect(look.props).toEqual({ opacity: 0.5 });
  expect(look.enter).toEqual({ durationMs: 50, delayMs: 0 });
  expect(look.exit).toEqual({ durationMs: 80 });
  // Nor can it be changed itself.
  expect(() => {
    (look.props as { opacity: number }).opacity = 2;
  }).toThrow(TypeError);
  expect(() => {
    (look as { props: object }).props = {};
  }).toThrow(TypeError);
});
