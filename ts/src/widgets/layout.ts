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

  /** Whether two insets keep the same space free. */
  same(a: Insets, b: Insets): boolean {
    return (
      a.left === b.left &&
      a.top === b.top &&
      a.right === b.right &&
      a.bottom === b.bottom
    );
  },

  /** Left and right together. */
  horizontal(insets: Insets): number {
    return insets.left + insets.right;
  },

  /** Top and bottom together. */
  vertical(insets: Insets): number {
    return insets.top + insets.bottom;
  },
} as const;

/** The sizes a parent allows a child: from `min` to `max`, inclusive,
 * along each axis. A maximum may be infinite, as along a scroll view; a
 * minimum never is. */
export interface Constraints {
  readonly min: Size;
  readonly max: Size;
}

/** Any size up to `max`. */
function loose(max: Size): Constraints {
  return { min: Size.ZERO, max };
}

export const Constraints = {
  /** Allows exactly `size`. */
  tight(size: Size): Constraints {
    return { min: size, max: size };
  },

  /** Allows any size up to `max`. */
  loose,

  /** The same maximum, with no minimum. */
  loosen(constraints: Constraints): Constraints {
    return loose(constraints.max);
  },

  /** The constraints left inside `insets`, never below 0. */
  deflate(constraints: Constraints, insets: Insets): Constraints {
    const horizontal = Insets.horizontal(insets);
    const vertical = Insets.vertical(insets);
    const shrink = (value: number, by: number) => larger(value - by, 0);
    const { min, max } = constraints;
    return {
      min: size(shrink(min.width, horizontal), shrink(min.height, vertical)),
      max: size(shrink(max.width, horizontal), shrink(max.height, vertical)),
    };
  },

  /** The allowed size closest to `size`. A size that is not a finite
   * number becomes the minimum. */
  constrain(constraints: Constraints, wanted: Size): Size {
    const fit = (value: number, min: number, max: number) =>
      Number.isFinite(value) ? smaller(larger(value, min), max) : min;
    const { min, max } = constraints;
    return size(
      fit(wanted.width, min.width, max.width),
      fit(wanted.height, min.height, max.height),
    );
  },
} as const;

/**
 * How large a widget asks to be along one axis.
 *
 * - `"fit"`: as large as its content.
 * - `"fill"`: as large as its parent allows; like `"fit"` where that is
 *   unbounded.
 * - A number: this many logical pixels, if the parent allows it.
 */
export type Length = "fit" | "fill" | number;

/** Narrows the range from `min` to `max` to what `length` asks for. */
function narrow(length: Length, min: number, max: number): [number, number] {
  if (length === "fit") {
    return [min, max];
  }
  if (length === "fill") {
    return Number.isFinite(max) ? [max, max] : [min, max];
  }
  const pixels = smaller(
    larger(Number.isFinite(length) ? length : 0, min),
    max,
  );
  return [pixels, pixels];
}

/** How large a widget asks to be. */
export interface Sizing {
  readonly width: Length;
  readonly height: Length;
}

export const Sizing = {
  /** As large as the content, along both axes. */
  FIT: { width: "fit", height: "fit" },
  /** As large as the parent allows, along both axes. */
  FILL: { width: "fill", height: "fill" },

  /** Exactly `width` by `height`, if the parent allows it. */
  fixed(width: number, height: number): Sizing {
    return { width, height };
  },

  /** Whether two sizings ask for the same. */
  same(a: Sizing, b: Sizing): boolean {
    return a.width === b.width && a.height === b.height;
  },

  /** The constraints a widget measures itself within, given its
   * parent's. */
  apply(sizing: Sizing, constraints: Constraints): Constraints {
    const { min, max } = constraints;
    const [minWidth, maxWidth] = narrow(sizing.width, min.width, max.width);
    const [minHeight, maxHeight] = narrow(
      sizing.height,
      min.height,
      max.height,
    );
    return { min: size(minWidth, minHeight), max: size(maxWidth, maxHeight) };
  },
} as const satisfies Record<string, Sizing | ((...args: never[]) => unknown)>;
