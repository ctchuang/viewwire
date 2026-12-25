import { expect, test } from "bun:test";
import { create } from "@bufbuild/protobuf";
import {
  GradientSchema,
  HorizontalAlignment,
  LightSchema,
  SubtreeEffectSchema,
  TextSchema,
  VerticalAlignment,
} from "../gen/viewwire/v1/viewwire_pb.js";
import {
  GRADIENT_NONE,
  LIGHT_NONE,
  SUBTREE_EFFECT_NONE,
  gradientMessage,
  lens,
  lightMessage,
  linearGradient,
  radialGradient,
  shadow,
  shadowMessage,
  subtreeEffectMessage,
} from "../src/effects.ts";
import { DEFAULT_FONT, textMessage } from "../src/text.ts";
import { hex } from "../src/values.ts";

test("a shadow is sent with its offset in two fields", () => {
  expect(shadowMessage(shadow(hex(0), 1, 10, 20))).toEqual({
    color: hex(0),
    offsetX: 1,
    offsetY: 10,
    radius: 20,
  });
});

test("a light is sent with the strengths it leaves out", () => {
  const light = create(
    LightSchema,
    lightMessage({ direction: [-1, -1, 2], specular: 0.5, shininess: 40 }),
  );
  expect(light).toMatchObject({
    directionX: -1,
    directionY: -1,
    directionZ: 2,
    diffuse: 0.5,
    ambient: 0.5,
    specular: 0.5,
    shininess: 40,
    highlightBrightness: 1,
  });
  expect(lightMessage(LIGHT_NONE)).toEqual(
    lightMessage({ direction: [0, 0, 0] }),
  );
});

test("a gradient is sent with its shape and stops", () => {
  const linear = create(
    GradientSchema,
    gradientMessage(
      linearGradient([0, 0], [0, 1], [0, hex(0)], [1, hex(0xffffff)]),
    ),
  );
  expect(linear.shape).toMatchObject({
    case: "linear",
    value: { startX: 0, startY: 0, endX: 0, endY: 1 },
  });
  expect(linear.stops.map((stop) => stop.position)).toEqual([0, 1]);
  expect(linear.stops[1]?.color).toMatchObject(hex(0xffffff));

  const radial = gradientMessage(
    radialGradient([0.5, 0.4], [0.3, 0.2], [0, hex(0)]),
  );
  expect(radial.shape).toEqual({
    case: "radial",
    value: { centerX: 0.5, centerY: 0.4, radiusX: 0.3, radiusY: 0.2 },
  });
});

test("a gradient without stops has no shape", () => {
  expect(gradientMessage(GRADIENT_NONE)).toEqual({ stops: [] });
  expect(gradientMessage(linearGradient([0, 0], [1, 1]))).toEqual({
    stops: [],
  });
});

test("a lens touches the frame's edges unless it says otherwise", () => {
  const effect = create(SubtreeEffectSchema, subtreeEffectMessage(lens(0.2)));
  expect(effect.kind).toMatchObject({
    case: "lens",
    value: { strength: 0.2, radiusX: 0.5, radiusY: 0.5 },
  });
  const none = create(
    SubtreeEffectSchema,
    subtreeEffectMessage(SUBTREE_EFFECT_NONE),
  );
  expect(none.kind.case).toBeUndefined();
});

test("text is left-aligned, centered, and in the default font", () => {
  const plain = create(TextSchema, textMessage({ content: "Hello" }));
  expect(plain).toMatchObject({
    content: "Hello",
    font: DEFAULT_FONT,
    horizontalAlignment: HorizontalAlignment.LEFT,
    verticalAlignment: VerticalAlignment.MIDDLE,
  });
  const styled = textMessage({
    content: "Hello",
    font: { family: "serif", size: 20, weight: 700, italic: undefined },
    horizontalAlignment: HorizontalAlignment.RIGHT,
    verticalAlignment: VerticalAlignment.TOP,
  });
  expect(styled).toEqual({
    content: "Hello",
    font: { family: "serif", size: 20, weight: 700, italic: false },
    horizontalAlignment: HorizontalAlignment.RIGHT,
    verticalAlignment: VerticalAlignment.TOP,
  });
});
