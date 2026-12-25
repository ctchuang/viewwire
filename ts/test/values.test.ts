import { expect, test } from "bun:test";
import { create, toBinary } from "@bufbuild/protobuf";
import { TransformSchema } from "../gen/viewwire/v1/viewwire_pb.js";
import * as easing from "../src/easing.ts";
import { IDENTITY, transformMessage } from "../src/transform.ts";
import { TRANSPARENT, brighter, hex, rect, rgba } from "../src/values.ts";

test("hex splits channels", () => {
  const color = hex(0xff8000);
  expect(color.red).toBe(1);
  expect(color.green).toBeCloseTo(128 / 255, 6);
  expect(color.blue).toBe(0);
  expect(color.alpha).toBe(1);
});

test("brighter scales color but not alpha", () => {
  expect(brighter(rgba(1, 0.5, 0.25, 0.8), 3)).toEqual({
    red: 3,
    green: 1.5,
    blue: 0.75,
    alpha: 0.8,
  });
});

test("a rectangle and the transparent color are plain values", () => {
  expect(rect(1, 2, 3, 4)).toEqual({ x: 1, y: 2, width: 3, height: 4 });
  expect(TRANSPARENT).toEqual(rgba(0, 0, 0, 0));
});

test("the curves start and end where the linear one does", () => {
  expect(easing.LINEAR).toEqual({ x1: 0, y1: 0, x2: 1, y2: 1 });
  expect(easing.EASE_IN_OUT.x1).toBe(easing.EASE_IN.x1);
  expect(easing.EASE_IN_OUT.x2).toBe(easing.EASE_OUT.x2);
  expect(easing.EASE_OUT_BACK.y1).toBeGreaterThan(1);
});

test("a transform is sent with every component it leaves out", () => {
  expect(transformMessage({})).toEqual(transformMessage(IDENTITY));
  const message = transformMessage({ rotateY: 180, translate: [1, 2, -50] });
  expect(message).toEqual({
    translateX: 1,
    translateY: 2,
    translateZ: -50,
    rotateX: 0,
    rotateY: 180,
    rotateZ: 0,
    scaleX: 1,
    scaleY: 1,
    anchorX: 0.5,
    anchorY: 0.5,
  });
  // A scale of 1 is sent, not left to the display's default.
  const sent = create(TransformSchema, message);
  expect(sent.scaleX).toBe(1);
  expect(toBinary(TransformSchema, sent).length).toBeGreaterThan(0);
});
