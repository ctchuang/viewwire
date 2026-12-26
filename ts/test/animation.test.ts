import { expect, test } from "bun:test";
import { type Animate, BlendMode } from "../gen/viewwire/v1/viewwire_pb.js";
import { Keyframes, type Transition } from "../src/animation.ts";
import { EASE_IN_OUT, LINEAR } from "../src/easing.ts";
import type { Props } from "../src/props.ts";
import { SceneProxy } from "../src/scene-proxy.ts";
import { type Rect, hex, rect } from "../src/values.ts";
import { Display } from "./display.ts";
import { apply, encode, last, taken } from "./helpers.ts";

const linear: Transition = { durationMs: 100, easing: LINEAR };

/** The last operation sent, which must be an animation. */
function lastAnimation(ui: SceneProxy): Animate {
  const kind = last(taken(ui));
  if (kind.case !== "animate") {
    throw new Error(`not an animation: ${kind.case}`);
  }
  return kind.value;
}

/** What animating a new layer to `to` does. */
const animating = (to: Props, transition = linear) => {
  const ui = new SceneProxy();
  const layer = ui.createLayer();
  return () => ui.animate(layer, to, transition);
};

test("display accepts keyframes", () => {
  const ui = new SceneProxy();
  const display = new Display();
  const layer = ui.createLayer({
    frame: rect(0, 0, 100, 100),
    backgroundColor: hex(0x3366ff),
  });
  ui.setRoot(layer);
  const scale = (s: number): Props => ({ transform: { scale: [s, s] } });
  ui.animateThrough(
    layer,
    {},
    new Keyframes()
      .at(0.3, scale(1.1))
      .at(0.6, scale(0.95))
      .easeEach(EASE_IN_OUT),
    scale(1),
    linear,
  );
  apply(ui, display);
  // At the first keyframe the layer is 10% larger.
  const fill = display.draw(30).find((drawn) => drawn.kind === "fill");
  expect(fill?.rect?.[2]).toBeCloseTo(110, 3);
});

test("keyframes set the properties of the target", () => {
  const ui = new SceneProxy();
  const layer = ui.createLayer();
  const keyframes = new Keyframes().at(0.5, { opacity: 0.5 });
  expect(() =>
    ui.animateThrough(layer, {}, keyframes, { cornerRadius: 4 }, linear),
  ).toThrow("a keyframe sets exactly the properties of the target");
});

test("rejects animated background images", () => {
  expect(animating({ backgroundImage: "/a.png" })).toThrow(
    "background image cannot be animated",
  );
});

test("rejects animations without a target", () => {
  expect(animating({})).toThrow("an animation needs a target");
});

test("rejects keyframes with background images", () => {
  const ui = new SceneProxy();
  const layer = ui.createLayer();
  const keyframes = new Keyframes().at(0.5, {
    opacity: 0.5,
    backgroundImage: "/a.png",
  });
  expect(() =>
    ui.animateThrough(layer, {}, keyframes, { opacity: 1 }, linear),
  ).toThrow("background image cannot be animated");
});

test("rejects animated pointer transparency", () => {
  expect(animating({ pointerTransparent: true })).toThrow(
    "pointer transparency cannot be animated",
  );
});

test("rejects animated clipping", () => {
  expect(animating({ clipsChildren: true })).toThrow(
    "clipping cannot be animated",
  );
});

test("rejects animated blend mode", () => {
  expect(animating({ blendMode: BlendMode.ADD })).toThrow(
    "blend mode cannot be animated",
  );
});

test("rejects animated text", () => {
  expect(animating({ text: { content: "x" } })).toThrow(
    "text cannot be animated",
  );
});

test("rejects animated backface visibility, and what starts from it", () => {
  expect(animating({ backfaceVisible: false })).toThrow(
    "backface visibility cannot be animated",
  );
  const ui = new SceneProxy();
  const layer = ui.createLayer();
  expect(() =>
    ui.animateFrom(layer, { text: { content: "x" } }, { opacity: 1 }, linear),
  ).toThrow("text cannot be animated");
  expect(() => ui.animate(layer, { opacity: 2 }, linear)).toThrow("opacity");
  // What was refused left nothing behind: only the layer was recorded.
  expect(taken(ui).operations.length).toBe(1);
});

test("animations can start from given values", () => {
  const ui = new SceneProxy();
  const display = new Display();
  const root = ui.createLayer({ frame: rect(0, 0, 400, 300) });
  const layer = ui.createLayer({ frame: rect(0, 0, 100, 100) });
  ui.setChildren(root, [layer]);
  ui.setRoot(root);
  apply(ui, display);
  ui.animateFrom(
    layer,
    { frame: rect(200, 0, 100, 100) },
    { frame: rect(0, 200, 100, 100) },
    linear,
  );
  const transaction = taken(ui);
  const kind = last(transaction);
  expect(kind.case === "animate" && kind.value.from?.frame?.x).toBe(200);
  display.apply(encode(transaction), 0);
  // It starts from the given frame, not from where it was.
  expect(display.hitTest(250, 50, 0)).toBe(layer);
  expect(display.hitTest(50, 250, 100)).toBe(layer);
});

test("an animation without a start leaves it to the display", () => {
  const ui = new SceneProxy();
  const layer = ui.createLayer();
  ui.animate(layer, { opacity: 0.5 }, { durationMs: 250 });
  const animate = lastAnimation(ui);
  expect(animate.from).toBeUndefined();
  expect(animate).toMatchObject({
    layerId: layer,
    to: { opacity: 0.5 },
    durationMs: 250,
    delayMs: 0,
    repeatCount: 0,
    repeatForever: false,
    autoreverse: false,
    keyframes: [],
    keyframeEasings: [],
  });
  // Without an easing, the display's is linear.
  expect(animate.easing).toBeUndefined();
});

test("transitions count plays as repeats", () => {
  const ui = new SceneProxy();
  const layer = ui.createLayer();
  ui.animate(layer, { opacity: 0.5 }, { ...linear, plays: 3 });
  const animate = lastAnimation(ui);
  expect([animate.repeatCount, animate.repeatForever]).toEqual([2, false]);
  ui.animate(layer, { opacity: 0.5 }, { ...linear, plays: "forever" });
  expect(lastAnimation(ui).repeatForever).toBe(true);
  ui.animate(
    layer,
    { opacity: 0.5 },
    { ...linear, delayMs: 500, autoreverse: true },
  );
  expect(lastAnimation(ui)).toMatchObject({
    delayMs: 500,
    autoreverse: true,
    easing: LINEAR,
  });
});

test("a transition plays at least once", () => {
  expect(animating({ opacity: 1 }, { ...linear, plays: 0 })).toThrow(
    "plays at least once",
  );
  expect(animating({ opacity: 1 }, { ...linear, plays: 1.5 })).toThrow(
    "plays at least once",
  );
  expect(animating({ opacity: 1 }, { durationMs: 0.5 })).toThrow(
    "whole milliseconds",
  );
  expect(animating({ opacity: 1 }, { durationMs: 1, delayMs: -1 })).toThrow(
    "whole milliseconds",
  );
});

test("keyframe offsets increase strictly between 0 and 1", () => {
  const at = (offsets: number[]) => () =>
    offsets.reduce(
      (keyframes, offset) => keyframes.at(offset, { opacity: 0.5 }),
      new Keyframes(),
    );
  expect(at([0.25, 0.75])).not.toThrow();
  for (const offsets of [[0], [1], [Number.NaN], [0.5, 0.5], [0.5, 0.25]]) {
    expect(at(offsets)).toThrow("keyframe offsets increase strictly");
  }
  // As the protocol carries it, in single precision, this is 1.
  expect(at([1 - 1e-12])).toThrow("keyframe offsets increase strictly");
});

test("keyframes are not changed by adding to them", () => {
  const one = new Keyframes().at(0.5, { opacity: 0.5 });
  const two = one.at(0.75, { opacity: 0.25 }).easeEach(EASE_IN_OUT);
  expect(one.frames.length).toBe(1);
  expect(one.easing).toBeUndefined();
  expect(two.frames.map(([offset]) => offset)).toEqual([0.5, 0.75]);
});

test("eased segments number one more than the keyframes", () => {
  const ui = new SceneProxy();
  const layer = ui.createLayer();
  const through = (keyframes: Keyframes) => keyframes.easeEach(EASE_IN_OUT);
  ui.animateThrough(
    layer,
    {},
    through(
      new Keyframes().at(0.3, { opacity: 0.2 }).at(0.6, { opacity: 0.8 }),
    ),
    { opacity: 1 },
    linear,
  );
  expect(lastAnimation(ui).keyframeEasings.length).toBe(3);
  // Without keyframes there are no segments to ease.
  ui.animateThrough(
    layer,
    {},
    through(new Keyframes()),
    { opacity: 1 },
    linear,
  );
  expect(lastAnimation(ui).keyframeEasings).toEqual([]);
});

test("keyframes are not changed by what they were made of", () => {
  const half: { opacity: number; frame?: Rect } = { opacity: 0.2 };
  const frames: [number, Props][] = [[0.5, half]];
  const keyframes = new Keyframes(frames);
  // An offset that does not come after the last, and another property.
  frames.push([0.25, { opacity: 1 }]);
  (frames[0] as [number, Props])[0] = 7;
  half.frame = rect(0, 0, 1, 1);
  expect(keyframes.frames).toEqual([[0.5, { opacity: 0.2 }]]);
  // Nor can they be changed themselves.
  const kept = keyframes.frames as [number, Props][];
  expect(() => kept.push([0.1, {}])).toThrow(TypeError);
  expect(() => {
    (kept[0] as [number, Props])[0] = 7;
  }).toThrow(TypeError);
  expect(keyframes.at(0.75, { opacity: 0.4 }).frames).toHaveLength(2);
});
