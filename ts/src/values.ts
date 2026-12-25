// Colors, rectangles, and easing curves, as plain values.
//
// They have the fields of the protocol's messages of the same names, so
// they are sent as they are.

/** A color in straight alpha. Alpha is from 0 to 1; red, green, and blue
 * are from 0 to 1 for SDR colors, and up to 16 for colors brighter than
 * SDR white on HDR screens. */
export interface Color {
  readonly red: number;
  readonly green: number;
  readonly blue: number;
  readonly alpha: number;
}

/** A rectangle in logical pixels, in the coordinates of a layer's parent. */
export interface Rect {
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
}

/** An easing curve: a cubic Bézier curve from (0, 0) to (1, 1) with the
 * control points (`x1`, `y1`) and (`x2`, `y2`). */
export interface CubicBezier {
  readonly x1: number;
  readonly y1: number;
  readonly x2: number;
  readonly y2: number;
}

/** Builds an opaque color from a `0xRRGGBB` value. */
export function hex(rgb: number): Color {
  return {
    red: ((rgb >>> 16) & 0xff) / 255,
    green: ((rgb >>> 8) & 0xff) / 255,
    blue: (rgb & 0xff) / 255,
    alpha: 1,
  };
}

/** Builds a color from straight-alpha components. Alpha is from 0 to 1;
 * red, green, and blue are from 0 to 1 for SDR colors, and up to 16 for
 * colors brighter than SDR white on HDR screens. */
export function rgba(
  red: number,
  green: number,
  blue: number,
  alpha: number,
): Color {
  return { red, green, blue, alpha };
}

/** `color` made `intensity` times as bright, keeping its alpha. Above 1,
 * the result is brighter than SDR: an HDR screen shows it brighter, and an
 * SDR screen clips each component to 1, so a white or gray stays neutral
 * there while a saturated color shifts toward white. */
export function brighter(color: Color, intensity: number): Color {
  return {
    red: color.red * intensity,
    green: color.green * intensity,
    blue: color.blue * intensity,
    alpha: color.alpha,
  };
}

/** Builds a rectangle. */
export function rect(
  x: number,
  y: number,
  width: number,
  height: number,
): Rect {
  return { x, y, width, height };
}

/** A fully transparent color. */
export const TRANSPARENT: Color = { red: 0, green: 0, blue: 0, alpha: 0 };

/** Whether two colors have the same components. */
export function sameColor(a: Color, b: Color): boolean {
  return (
    a.red === b.red &&
    a.green === b.green &&
    a.blue === b.blue &&
    a.alpha === b.alpha
  );
}
