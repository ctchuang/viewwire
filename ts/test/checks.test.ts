import { expect, test } from "bun:test";
import {
  type GradientStop,
  lens,
  linearGradient,
  radialGradient,
} from "../src/effects.ts";
import type { Props } from "../src/props.ts";
import { SceneProxy } from "../src/scene-proxy.ts";
import { hex, rect, rgba } from "../src/values.ts";
import { Display } from "./display.ts";
import { apply } from "./helpers.ts";

// Each case the display would reject throws before the transaction is
// sent.

const create = (props: Props) => () => new SceneProxy().createLayer(props);
const white = rgba(1, 1, 1, 1);

test("an opacity above one", () => {
  expect(create({ opacity: 1.5 })).toThrow("opacity is 1.5");
});

test("a negative frame", () => {
  expect(create({ frame: rect(0, 0, -1, 1) })).toThrow("negative size");
});

test("too many gradient stops", () => {
  const stops = Array.from({ length: 9 }, (): GradientStop => [0.5, white]);
  const gradient = linearGradient([0, 0], [1, 1], ...stops);
  expect(create({ backgroundGradient: gradient })).toThrow("9 stops");
});

test("gradient stops out of order", () => {
  const gradient = linearGradient([0, 0], [1, 1], [0.6, white], [0.4, white]);
  expect(create({ backgroundGradient: gradient })).toThrow(
    "gradient stop position",
  );
});

test("a lens too strong", () => {
  expect(create({ subtreeEffect: lens(0.95) })).toThrow("lens strength");
});

test("a color too bright", () => {
  expect(create({ backgroundColor: rgba(17, 0, 0, 1) })).toThrow(
    "background color",
  );
});

test("a number that is not one, or is out of range", () => {
  expect(create({ opacity: Number.NaN })).toThrow("opacity is NaN");
  expect(create({ frame: rect(0, 0, 2e6, 1) })).toThrow("frame has 2000000");
  expect(create({ transform: { rotateX: Infinity } })).toThrow("transform");
  expect(create({ childPerspective: -1 })).toThrow("child perspective");
  expect(create({ cornerRadius: -1 })).toThrow("corner radius");
  expect(create({ textColor: rgba(0, 0, 0, 2) })).toThrow("text color");
  const shadow = { color: hex(0), offset: [0, 0], radius: 1001 } as const;
  expect(create({ shadow })).toThrow("shadow radius");
  expect(
    create({ shadow: { ...shadow, radius: 1, color: rgba(-1, 0, 0, 1) } }),
  ).toThrow("shadow color");
  const light = { direction: [0, 0, 1] } as const;
  expect(create({ childLight: { ...light, diffuse: 11 } })).toThrow(
    "light diffuse",
  );
  expect(create({ childLight: { ...light, shininess: 0.5 } })).toThrow(
    "light shininess",
  );
  expect(create({ childLight: { ...light, highlightBrightness: 17 } })).toThrow(
    "light highlight brightness",
  );
  expect(create({ childLight: { direction: [Number.NaN, 0, 0] } })).toThrow(
    "light direction",
  );
  const radial = radialGradient([0.5, 0.5], [-1, 1], [0, white]);
  expect(create({ backgroundGradient: radial })).toThrow("gradient radius");
  const lensTooWide = { kind: "lens", strength: 0.1, radius: [2, 1] } as const;
  expect(create({ subtreeEffect: lensTooWide })).toThrow("lens radius");
});

test("text and fonts the display would not take", () => {
  const text = (content: string, family = "serif", size = 16, weight = 400) =>
    create({ text: { content, font: { family, size, weight } } });
  expect(text("x".repeat(4097))).toThrow("text of 4097 bytes");
  // 2000 characters of three bytes each.
  expect(text("\u20ac".repeat(2000))).toThrow("text of 6000 bytes");
  expect(text("\u20ac".repeat(1365))).not.toThrow();
  expect(text("x", "Arial; x")).toThrow("font family");
  expect(text("x", "a".repeat(65))).toThrow("font family");
  expect(text("x", "serif", 2000)).toThrow("font size");
  expect(text("x", "serif", 16, 1001)).toThrow("font weight 1001");
  expect(text("x", "serif", 16, 400.5)).toThrow("font weight 400.5");
});

test("a background image is a path on the session's origin", () => {
  for (const path of ["a.png", "//host/a.png", "/a b.png", "/a\\b", "/é"]) {
    expect(create({ backgroundImage: path })).toThrow("background image");
  }
  expect(create({ backgroundImage: `/${"a".repeat(2048)}` })).toThrow(
    "background image",
  );
  expect(create({ backgroundImage: "" })).not.toThrow();
  expect(create({ backgroundImage: "/images/a-b_c.png?x=1" })).not.toThrow();
});

test("the display accepts the values at the limits", () => {
  const ui = new SceneProxy();
  const layer = ui.createLayer({
    frame: rect(-1e6, 1e6, 0, 1e6),
    opacity: 1,
    backgroundColor: rgba(16, 16, 16, 1),
    text: {
      content: "x".repeat(4096),
      font: { family: "a".repeat(64), size: 1024, weight: 1000 },
    },
    shadow: { color: hex(0), offset: [1e6, -1e6], radius: 1000 },
    childLight: {
      direction: [0, 0, 1],
      diffuse: 10,
      ambient: 10,
      specular: 10,
      shininess: 1000,
      highlightBrightness: 16,
    },
    subtreeEffect: { kind: "lens", strength: 0.9, radius: [1, 1] },
    backgroundImage: `/${"a".repeat(2047)}`,
  });
  ui.setRoot(layer);
  apply(ui, new Display());
});
