// The look of a widget.

import type { Props } from "../props.ts";

/**
 * The look of a widget: the properties of its root layer that neither its
 * layout nor the widget itself owns. Layout owns the frame, the widget
 * tree owns the children, and a label owns its text.
 *
 * Only the properties that are set change; the others keep their values.
 * Transform and opacity do not affect layout, so a widget can be moved,
 * turned, or faded without its neighbors moving.
 *
 * `pointerTransparent` lets presses pass through the widget's own layer
 * to what lies beneath it, while its children are still hit: for a
 * container that covers what it should not block. `subtreeEffect` draws
 * the widget and everything in it as one image through an effect.
 */
export type Style = Omit<Props, "frame" | "text" | "textColor">;

/** The properties that animate between any two values. */
const ANIMATED = [
  "frame",
  "opacity",
  "backgroundColor",
  "textColor",
  "transform",
  "childPerspective",
  "shadow",
  "cornerRadius",
] as const satisfies readonly (keyof Props)[];

/** The properties that cannot be animated, or animate only between
 * values of the same kind, such as gradients and lights. */
const SET = [
  "text",
  "backfaceVisible",
  "childLight",
  "backgroundGradient",
  "blendMode",
  "subtreeEffect",
  "backgroundImage",
  "pointerTransparent",
  "clipsChildren",
] as const satisfies readonly (keyof Props)[];

const ALL: readonly (keyof Props)[] = [...ANIMATED, ...SET];

/** The properties of `props` that `keep` allows, and that are set. */
function pick(
  props: Props,
  keys: readonly (keyof Props)[],
  keep: (key: keyof Props) => boolean,
): Props {
  const entries = keys
    .filter((key) => props[key] !== undefined && keep(key))
    .map((key) => [key, props[key]]);
  return Object.fromEntries(entries) as Props;
}

/** The style as properties of a layer: only what a style can name, so
 * that it never sets a frame or a text. */
export function styleProps(style: Style): Props {
  const owned = ["frame", "text", "textColor"];
  return pick(style, ALL, (key) => !owned.includes(key));
}
