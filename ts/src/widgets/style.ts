// The look of a widget.

import { equals } from "@bufbuild/protobuf";
import { LayerPropertiesSchema } from "../../gen/viewwire/v1/viewwire_pb.js";
import { type Props, propsMessage } from "../props.ts";
import { IDENTITY } from "../transform.ts";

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

/** Whether two sets of properties give `key` the same value. */
function same(a: Props, b: Props, key: keyof Props): boolean {
  if (a[key] === undefined || b[key] === undefined) {
    return a[key] === b[key];
  }
  // Compared as the protocol carries them, so that a value left out
  // equals its default written out.
  const message = (props: Props) =>
    propsMessage(pick(props, [key], () => true));
  return equals(LayerPropertiesSchema, message(a), message(b));
}

/** Whether two sets of properties name the same properties, with the
 * same values. */
export function sameProps(a: Props, b: Props): boolean {
  return ALL.every((key) => same(a, b, key));
}

/**
 * What changes from `previous` to `style`, as two sets of properties:
 * those to animate, and those to set at once. A property is set at once
 * if it cannot be animated, or animates only between values of the same
 * kind, such as gradients and lights. A property that `style` does not
 * name keeps its value.
 *
 * Both may name every property, the frame and the text included: for
 * comparing the properties of a layer that is not a widget's root layer.
 */
export function changesFrom(
  style: Props,
  previous: Props,
): [animated: Props, set: Props] {
  const changed = (key: keyof Props) => !same(style, previous, key);
  return [pick(style, ANIMATED, changed), pick(style, SET, changed)];
}

/** The properties of `style` that `other` names too. */
export function namedIn(style: Props, other: Props): Props {
  return pick(style, ALL, (key) => other[key] !== undefined);
}

/** The effect `style` has on an item layer, which draws nothing itself:
 * its opacity and its transform, and the values that undo them.
 * `undefined` if the style names neither. */
export function itemEffect(
  style: Style,
): [effect: Props, rest: Props] | undefined {
  const effect = pick(style, ["opacity", "transform"], () => true);
  if (effect.opacity === undefined && effect.transform === undefined) {
    return undefined;
  }
  const rest = {
    opacity: effect.opacity === undefined ? undefined : 1,
    transform: effect.transform && IDENTITY,
  };
  return [effect, pick(rest, ["opacity", "transform"], () => true)];
}
