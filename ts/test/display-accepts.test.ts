// What the layer level sends, applied by the display's own scene.

import { expect, test } from "bun:test";
import { BlendMode } from "../gen/viewwire/v1/viewwire_pb.js";
import type { Transition } from "../src/animation.ts";
import { EASE_IN_OUT, LINEAR } from "../src/easing.ts";
import {
  GRADIENT_NONE,
  LIGHT_NONE,
  SUBTREE_EFFECT_NONE,
  lens,
  linearGradient,
  radialGradient,
  shadow,
} from "../src/effects.ts";
import { SceneProxy } from "../src/scene-proxy.ts";
import { hex, rect, rgba } from "../src/values.ts";
import { Display } from "./display.ts";
import { apply } from "./helpers.ts";

const soon: Transition = { durationMs: 100, easing: LINEAR };

test("display accepts text", () => {
  const ui = new SceneProxy();
  const display = new Display();
  const text = {
    content: "Hello",
    font: { family: "serif", size: 20, weight: 700 },
  };
  const layer = ui.createLayer({ text, textColor: hex(0x123456) });
  ui.setRoot(layer);
  ui.animate(layer, { textColor: hex(0xffffff) }, soon);
  apply(ui, display);
});

test("display accepts transforms", () => {
  const ui = new SceneProxy();
  const display = new Display();
  const stage = ui.createLayer({
    frame: rect(0, 0, 400, 300),
    childPerspective: 800,
  });
  const card = ui.createLayer({
    frame: rect(150, 100, 100, 100),
    backgroundColor: hex(0xffffff),
    backfaceVisible: false,
  });
  ui.setChildren(stage, [card]);
  ui.setRoot(stage);
  const turned = { rotateY: 180, translate: [0, 0, -50] } as const;
  ui.animate(card, { transform: turned }, soon);
  apply(ui, display);
  // At the start of the turn, the card is still where it was placed.
  expect(display.hitTest(200, 150, 0)).toBe(card);
  // Facing away at the end, it hides its back and lets presses through.
  expect(display.hitTest(200, 150, 100)).toBe(stage);
});

test("display accepts shadows and lights", () => {
  const ui = new SceneProxy();
  const display = new Display();
  const stage = ui.createLayer({
    frame: rect(0, 0, 400, 300),
    childLight: { direction: [-1, -1, 2], specular: 0.5, shininess: 40 },
  });
  const card = ui.createLayer({
    frame: rect(100, 100, 100, 100),
    backgroundColor: hex(0xffffff),
    cornerRadius: 12,
    shadow: shadow(hex(0x000000), 0, 10, 20),
  });
  ui.setChildren(stage, [card]);
  ui.setRoot(stage);
  ui.animate(stage, { childLight: { direction: [1, 0, 1] } }, soon);
  ui.animate(
    card,
    { shadow: shadow(hex(0x000000), 0, 30, 60), cornerRadius: 50 },
    soon,
  );
  ui.set(stage, { childLight: LIGHT_NONE });
  apply(ui, display);
  expect(display.draw(0).map((drawn) => drawn.kind)).toEqual([
    "shadow",
    "fill",
  ]);
});

test("display accepts gradients blending and repeats", () => {
  const ui = new SceneProxy();
  const display = new Display();
  const glow = (alpha: number) =>
    radialGradient(
      [0.5, 0.5],
      [0.5, 0.5],
      [0, hex(0xffffff)],
      [0.3, rgba(0.4, 0.7, 1, alpha)],
      [1, rgba(0.4, 0.7, 1, 0)],
    );
  const root = ui.createLayer({
    frame: rect(0, 0, 400, 300),
    backgroundGradient: linearGradient(
      [0, 0],
      [0, 1],
      [0, hex(0x000000)],
      [1, hex(0x223344)],
    ),
  });
  const particle = ui.createLayer({
    frame: rect(100, 100, 40, 40),
    backgroundGradient: glow(0.8),
    blendMode: BlendMode.ADD,
  });
  ui.setChildren(root, [particle]);
  ui.setRoot(root);
  ui.animate(
    particle,
    { backgroundGradient: glow(0.2), opacity: 0.3 },
    {
      durationMs: 2000,
      easing: EASE_IN_OUT,
      plays: "forever",
      autoreverse: true,
    },
  );
  ui.animate(
    particle,
    { frame: rect(120, 90, 40, 40) },
    { durationMs: 5000, easing: EASE_IN_OUT, plays: 3, delayMs: 500 },
  );
  apply(ui, display);
  // It breathes forever.
  expect(display.isAnimating(1e7)).toBe(true);
  expect(
    display.draw(0).filter((drawn) => drawn.kind === "gradient").length,
  ).toBe(2);
  ui.set(root, { backgroundGradient: GRADIENT_NONE });
  apply(ui, display);
  expect(
    display.draw(0).filter((drawn) => drawn.kind === "gradient").length,
  ).toBe(1);
});

test("display accepts subtree effects", () => {
  const ui = new SceneProxy();
  const display = new Display();
  const root = ui.createLayer({ frame: rect(0, 0, 400, 300) });
  const glass = ui.createLayer({
    frame: rect(100, 100, 80, 80),
    backgroundColor: hex(0x3366ff),
    subtreeEffect: lens(0.2),
  });
  ui.setChildren(root, [glass]);
  ui.setRoot(root);
  const wider = { kind: "lens", strength: 0.5, radius: [0.4, 0.3] } as const;
  ui.animate(glass, { subtreeEffect: wider }, soon);
  apply(ui, display);
  expect(display.offscreenCount(0)).toBe(1);
  ui.set(glass, { subtreeEffect: SUBTREE_EFFECT_NONE });
  apply(ui, display);
  expect(display.offscreenCount(0)).toBe(0);
});

test("display draws background images", () => {
  const ui = new SceneProxy();
  const display = new Display();
  const root = ui.createLayer({
    frame: rect(0, 0, 400, 300),
    backgroundImage: "/images/background.jpg",
  });
  ui.setRoot(root);
  apply(ui, display);
  expect(display.draw(0)).toMatchObject([
    { kind: "image", url: "/images/background.jpg" },
  ]);
});

test("presses pass through pointer transparent layers", () => {
  const ui = new SceneProxy();
  const display = new Display();
  const root = ui.createLayer({ frame: rect(0, 0, 400, 300) });
  const cover = ui.createLayer({
    frame: rect(0, 0, 400, 300),
    pointerTransparent: true,
  });
  const button = ui.createLayer({ frame: rect(10, 10, 50, 20) });
  ui.setChildren(cover, [button]);
  ui.setChildren(root, [cover]);
  ui.setRoot(root);
  apply(ui, display);
  expect(display.hitTest(200, 200, 0)).toBe(root);
  expect(display.hitTest(20, 20, 0)).toBe(button);
});

test("presses miss what a layer clips away", () => {
  const ui = new SceneProxy();
  const display = new Display();
  const root = ui.createLayer({ frame: rect(0, 0, 400, 300) });
  const window = ui.createLayer({
    frame: rect(100, 100, 100, 100),
    clipsChildren: true,
  });
  const content = ui.createLayer({ frame: rect(0, 0, 300, 300) });
  ui.setChildren(window, [content]);
  ui.setChildren(root, [window]);
  ui.setRoot(root);
  apply(ui, display);
  expect(display.hitTest(150, 150, 0)).toBe(content);
  expect(display.hitTest(250, 250, 0)).toBe(root);
});
