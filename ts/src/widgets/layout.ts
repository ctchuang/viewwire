// Sizes, constraints, and placement rules for laying out widgets.

/** A width and a height in logical pixels. */
export interface Size {
  readonly width: number;
  readonly height: number;
}

/** Builds a size. */
export function size(width: number, height: number): Size {
  return { width, height };
}

export const Size = {
  ZERO: size(0, 0),
} as const;

/** The larger of two numbers; one that is not a number loses to the
 * other. */
export function larger(a: number, b: number): number {
  return Number.isNaN(a) ? b : Number.isNaN(b) ? a : Math.max(a, b);
}

/** The smaller of two numbers; one that is not a number loses to the
 * other. */
export function smaller(a: number, b: number): number {
  return Number.isNaN(a) ? b : Number.isNaN(b) ? a : Math.min(a, b);
}

/** Where a child goes along one axis, within the space it has. A widget
 * that aligns its children centers them unless told otherwise. */
export type Align = "start" | "center" | "end";

export const Align = {
  /** The child's offset from the start, given the space left over. */
  offset(align: Align, free: number): number {
    const space = larger(free, 0);
    switch (align) {
      case "start":
        return 0;
      case "center":
        return space / 2;
      case "end":
        return space;
    }
  },
} as const;

/** Space kept free inside each edge. */
export interface Insets {
  readonly left: number;
  readonly top: number;
  readonly right: number;
  readonly bottom: number;
}

/** `horizontal` inside the left and right edges, `vertical` inside the
 * top and bottom. */
function symmetric(horizontal: number, vertical: number): Insets {
  return {
    left: horizontal,
    top: vertical,
    right: horizontal,
    bottom: vertical,
  };
}

export const Insets = {
  ZERO: symmetric(0, 0),

  /** The same space inside every edge. */
  all(space: number): Insets {
    return symmetric(space, space);
  },

  symmetric,

  /** Left and right together. */
  horizontal(insets: Insets): number {
    return insets.left + insets.right;
  },

  /** Top and bottom together. */
  vertical(insets: Insets): number {
    return insets.top + insets.bottom;
  },
} as const;
