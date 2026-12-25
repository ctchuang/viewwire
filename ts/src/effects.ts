// Shadows, lights, and gradients.

import type { MessageInitShape } from "@bufbuild/protobuf";
import type {
  GradientSchema,
  LightSchema,
  ShadowSchema,
  SubtreeEffectSchema,
} from "../gen/viewwire/v1/viewwire_pb.js";
import type { Color } from "./values.ts";

/** A drop shadow: a blurred copy of the layer's frame drawn beneath it, in
 * the layer's own plane. */
export interface Shadow {
  readonly color: Color;
  /** Offset from the frame, in the layer's coordinates. */
  readonly offset: readonly [x: number, y: number];
  /** Blur radius in logical pixels, 0 to 1000. */
  readonly radius: number;
}

/** Builds a shadow. */
export function shadow(
  color: Color,
  offsetX: number,
  offsetY: number,
  radius: number,
): Shadow {
  return { color, offset: [offsetX, offsetY], radius };
}

/** The shadow as the protocol carries it. */
export function shadowMessage(
  shadow: Shadow,
): MessageInitShape<typeof ShadowSchema> {
  return {
    color: shadow.color,
    offsetX: shadow.offset[0],
    offsetY: shadow.offset[1],
    radius: shadow.radius,
  };
}

/**
 * A directional light for a layer's descendants. A lit layer's colors are
 * multiplied by `ambient + diffuse * cos(angle to the light)`, and a white
 * highlight of strength `specular` is added where the layer reflects the
 * light toward the eye.
 *
 * A strength that is left out has its value in `LIGHT_NONE`; those keep
 * the colors of a layer that faces the light.
 */
export interface Light {
  /** Toward the light, in the coordinates of the layer holding it, with z
   * toward the display. All zeros is `LIGHT_NONE`. */
  readonly direction: readonly [x: number, y: number, z: number];
  /** 0 to 10; 0.5 by default. */
  readonly diffuse?: number;
  /** 0 to 10; 0.5 by default. */
  readonly ambient?: number;
  /** 0 to 10; 0, for no highlight, by default. */
  readonly specular?: number;
  /** 1 to 1000: higher values give a smaller, sharper highlight. 32 by
   * default. */
  readonly shininess?: number;
  /** 1 to 16: how bright the highlight gets, as a multiple of SDR white,
   * on HDR screens. SDR screens use 1, which is the default. */
  readonly highlightBrightness?: number;
}

/** No light: the layer passes on its ancestors' light. */
export const LIGHT_NONE: Required<Light> = {
  direction: [0, 0, 0],
  diffuse: 0.5,
  ambient: 0.5,
  specular: 0,
  shininess: 32,
  highlightBrightness: 1,
};

/** The light as the protocol carries it. */
export function lightMessage(
  light: Light,
): MessageInitShape<typeof LightSchema> {
  const [directionX, directionY, directionZ] = light.direction;
  return {
    directionX,
    directionY,
    directionZ,
    diffuse: light.diffuse ?? LIGHT_NONE.diffuse,
    ambient: light.ambient ?? LIGHT_NONE.ambient,
    specular: light.specular ?? LIGHT_NONE.specular,
    shininess: light.shininess ?? LIGHT_NONE.shininess,
    highlightBrightness:
      light.highlightBrightness ?? LIGHT_NONE.highlightBrightness,
  };
}

/** The geometry of a gradient, in fractions of the layer's frame: (0, 0)
 * is its top-left corner and (1, 1) its bottom-right corner. */
export type GradientShape =
  /** Along the line from `start` to `end`. */
  | {
      readonly kind: "linear";
      readonly start: readonly [x: number, y: number];
      readonly end: readonly [x: number, y: number];
    }
  /** Out from `center` to the ellipse with radii `radius`, as fractions of
   * the width and height. */
  | {
      readonly kind: "radial";
      readonly center: readonly [x: number, y: number];
      readonly radius: readonly [x: number, y: number];
    };

/** A position from 0 to 1 along a gradient, and the color there. */
export type GradientStop = readonly [position: number, color: Color];

/** A gradient drawn over a layer's background color, with up to 8 stops.
 * Colors between stops are interpolated in premultiplied alpha, so fading
 * to transparent does not darken. */
export interface Gradient {
  readonly shape: GradientShape;
  /** Positions from 0 to 1, in order, and their colors. */
  readonly stops: readonly GradientStop[];
}

/** No gradient; setting it removes a layer's gradient. */
export const GRADIENT_NONE: Gradient = {
  shape: { kind: "linear", start: [0, 0], end: [0, 0] },
  stops: [],
};

/** A gradient along the line from `start` to `end`, with `stops` in
 * order. */
export function linearGradient(
  start: readonly [x: number, y: number],
  end: readonly [x: number, y: number],
  ...stops: GradientStop[]
): Gradient {
  return { shape: { kind: "linear", start, end }, stops };
}

/** A gradient out from `center` to the ellipse with radii `radius`, with
 * `stops` in order. */
export function radialGradient(
  center: readonly [x: number, y: number],
  radius: readonly [x: number, y: number],
  ...stops: GradientStop[]
): Gradient {
  return { shape: { kind: "radial", center, radius }, stops };
}

/** The gradient as the protocol carries it. One without stops has no
 * shape either, which removes a layer's gradient. */
export function gradientMessage(
  gradient: Gradient,
): MessageInitShape<typeof GradientSchema> {
  const stops = gradient.stops.map(([position, color]) => ({
    position,
    color,
  }));
  if (stops.length === 0) {
    return { stops };
  }
  const shape = gradient.shape;
  if (shape.kind === "linear") {
    const [startX, startY] = shape.start;
    const [endX, endY] = shape.end;
    const value = { startX, startY, endX, endY };
    return { shape: { case: "linear", value }, stops };
  }
  const [centerX, centerY] = shape.center;
  const [radiusX, radiusY] = shape.radius;
  const value = { centerX, centerY, radiusX, radiusY };
  return { shape: { case: "radial", value }, stops };
}

/** An effect on the image of a layer and its descendants, which the
 * display renders offscreen and draws through the effect. It costs the
 * display an image as large as the layer on screen, so it is more
 * expensive than a plain layer. The layer's descendants are flattened
 * into the image and clipped to the layer's frame and corners. */
export type SubtreeEffect =
  /** No effect; setting it removes one. */
  | { readonly kind: "none" }
  /** A convex lens like a glass dome: it magnifies by 1 / (1 - strength)
   * at the center of an ellipse with radii `radius` (fractions of the
   * frame, centered on it) and less toward its rim, where it leaves the
   * image unchanged. `strength` is from 0 to 0.9 and `radius` from 0 to
   * 1. */
  | {
      readonly kind: "lens";
      readonly strength: number;
      readonly radius: readonly [x: number, y: number];
    };

/** No effect; setting it removes one. */
export const SUBTREE_EFFECT_NONE: SubtreeEffect = { kind: "none" };

/** A lens of `strength` over the ellipse that touches the frame's edges. */
export function lens(strength: number): SubtreeEffect {
  return { kind: "lens", strength, radius: [0.5, 0.5] };
}

/** The effect as the protocol carries it. */
export function subtreeEffectMessage(
  effect: SubtreeEffect,
): MessageInitShape<typeof SubtreeEffectSchema> {
  if (effect.kind === "none") {
    return {};
  }
  const [radiusX, radiusY] = effect.radius;
  const value = { strength: effect.strength, radiusX, radiusY };
  return { kind: { case: "lens", value } };
}
