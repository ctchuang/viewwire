// The properties of a layer.

import { create } from "@bufbuild/protobuf";
import {
  type BlendMode,
  type LayerProperties,
  LayerPropertiesSchema,
} from "../gen/viewwire/v1/viewwire_pb.js";
import { checkProps } from "./checks.ts";
import {
  type Gradient,
  type Light,
  type Shadow,
  type SubtreeEffect,
  gradientMessage,
  lightMessage,
  shadowMessage,
  subtreeEffectMessage,
} from "./effects.ts";
import { type Text, textMessage } from "./text.ts";
import { type Transform, transformMessage } from "./transform.ts";
import type { Color, Rect } from "./values.ts";

/** Layer properties to set or animate. Only the fields that are present
 * are sent; one that is `undefined` counts as absent. */
export interface Props {
  readonly frame?: Rect;
  readonly opacity?: number;
  readonly backgroundColor?: Color;
  /** Text drawn in the frame. Text with empty content removes it. Cannot
   * be animated. */
  readonly text?: Text;
  readonly textColor?: Color;
  readonly transform?: Transform;
  /** Distance of the eye for the children; 0 means no perspective. */
  readonly childPerspective?: number;
  /** Whether the layer's own content shows when its back faces the
   * display. Cannot be animated. */
  readonly backfaceVisible?: boolean;
  readonly shadow?: Shadow;
  /** Light for the descendants; `LIGHT_NONE` removes it. Animates only
   * between two lights. */
  readonly childLight?: Light;
  /** Radius of the corners; the background, text, shadow, and hit testing
   * follow it, children do not. */
  readonly cornerRadius?: number;
  /** Drawn over the background color; `GRADIENT_NONE` removes it.
   * Animates only between gradients of the same shape and number of
   * stops. */
  readonly backgroundGradient?: Gradient;
  /** How the layer's own content combines with what is beneath it.
   * Cannot be animated. */
  readonly blendMode?: BlendMode;
  /** Draws the layer and its descendants as one image through an effect;
   * `SUBTREE_EFFECT_NONE` removes it. Animates only between effects of
   * the same kind. */
  readonly subtreeEffect?: SubtreeEffect;
  /** The path, on the server the session came from, of an image that the
   * display downloads and draws over the background color, covering the
   * frame, such as `/images/background.jpg`. The server must serve it
   * over HTTP; an empty path removes it. Cannot be animated. */
  readonly backgroundImage?: string;
  /** Whether presses pass through the layer itself to the layers beneath
   * it; its children are still hit. Cannot be animated. */
  readonly pointerTransparent?: boolean;
  /** Whether the layer clips its descendants to its frame, following its
   * rounded corners, which flattens them into its plane. Cannot be
   * animated. */
  readonly clipsChildren?: boolean;
}

/** Every property, in the order of the protocol's fields. */
const KEYS = [
  "frame",
  "opacity",
  "backgroundColor",
  "text",
  "textColor",
  "transform",
  "childPerspective",
  "backfaceVisible",
  "shadow",
  "childLight",
  "cornerRadius",
  "backgroundGradient",
  "blendMode",
  "subtreeEffect",
  "backgroundImage",
  "pointerTransparent",
  "clipsChildren",
] as const satisfies readonly (keyof Props)[];

/** What a look or a gesture binding may set. */
const LOOK_KEYS: readonly (keyof Props)[] = [
  "opacity",
  "backgroundColor",
  "textColor",
  "transform",
  "shadow",
];

/** Which properties `props` sets, in the order of the protocol's fields. */
export function present(props: Props): boolean[] {
  return KEYS.map((key) => props[key] !== undefined);
}

/** Whether `props` sets nothing. */
export function isEmpty(props: Props): boolean {
  return KEYS.every((key) => props[key] === undefined);
}

/** Whether two sets of properties set the same properties, whatever the
 * values. */
export function setTheSame(a: Props, b: Props): boolean {
  return KEYS.every((key) => (a[key] === undefined) === (b[key] === undefined));
}

/** Whether `props` sets only what a look or a gesture binding may set:
 * opacity, background color, text color, transform, and shadow. */
export function isLook(props: Props): boolean {
  return KEYS.every(
    (key) => props[key] === undefined || LOOK_KEYS.includes(key),
  );
}

/** The properties as the protocol carries them. Throws if they hold a
 * value the display would reject. */
export function propsMessage(props: Props): LayerProperties {
  const { text, transform, shadow, childLight } = props;
  const { backgroundGradient, subtreeEffect, backgroundImage } = props;
  const message = create(LayerPropertiesSchema, {
    frame: props.frame,
    opacity: props.opacity,
    backgroundColor: props.backgroundColor,
    text: text && textMessage(text),
    textColor: props.textColor,
    transform: transform && transformMessage(transform),
    childPerspective: props.childPerspective,
    backfaceVisible: props.backfaceVisible,
    shadow: shadow && shadowMessage(shadow),
    childLight: childLight && lightMessage(childLight),
    cornerRadius: props.cornerRadius,
    backgroundGradient:
      backgroundGradient && gradientMessage(backgroundGradient),
    blendMode: props.blendMode,
    subtreeEffect: subtreeEffect && subtreeEffectMessage(subtreeEffect),
    backgroundImage:
      backgroundImage === undefined ? undefined : { url: backgroundImage },
    pointerTransparent: props.pointerTransparent,
    clipsChildren: props.clipsChildren,
  });
  checkProps(message);
  return message;
}
