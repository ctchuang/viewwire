// Common easing curves.

import type { CubicBezier } from "./values.ts";

export const LINEAR: CubicBezier = { x1: 0, y1: 0, x2: 1, y2: 1 };

export const EASE_IN: CubicBezier = { x1: 0.42, y1: 0, x2: 1, y2: 1 };

export const EASE_OUT: CubicBezier = { x1: 0, y1: 0, x2: 0.58, y2: 1 };

export const EASE_IN_OUT: CubicBezier = { x1: 0.42, y1: 0, x2: 0.58, y2: 1 };

/** Overshoots the target slightly before settling. */
export const EASE_OUT_BACK: CubicBezier = {
  x1: 0.34,
  y1: 1.56,
  x2: 0.64,
  y2: 1,
};
