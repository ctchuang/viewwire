// 3D transforms of layers.

import type { MessageInitShape } from "@bufbuild/protobuf";
import type { TransformSchema } from "../gen/viewwire/v1/viewwire_pb.js";

/**
 * A 3D transform in components, applied about an anchor point: scale, then
 * rotation about z, y, and x, then translation. Coordinates are logical
 * pixels with x to the right, y down, and z toward the display. Angles are
 * in degrees and are animated as numbers, so animating `rotateY` from 0 to
 * 360 turns a layer once.
 *
 * A component that is left out has its value in `IDENTITY`.
 */
export interface Transform {
  /** Along x, y, and z; `[0, 0, 0]` by default. */
  readonly translate?: readonly [x: number, y: number, z: number];
  /** Positive angles bring the bottom edge closer. */
  readonly rotateX?: number;
  /** Positive angles make the right edge recede. */
  readonly rotateY?: number;
  /** Positive angles turn clockwise on screen. */
  readonly rotateZ?: number;
  /** Along x and y; `[1, 1]` by default. */
  readonly scale?: readonly [x: number, y: number];
  /** Fraction of the frame's width and height; the center, `[0.5, 0.5]`,
   * by default. */
  readonly anchor?: readonly [x: number, y: number];
}

/** The transform that changes nothing, with every component written out. */
export const IDENTITY: Required<Transform> = {
  translate: [0, 0, 0],
  rotateX: 0,
  rotateY: 0,
  rotateZ: 0,
  scale: [1, 1],
  anchor: [0.5, 0.5],
};

/** The transform as the protocol carries it. */
export function transformMessage(
  transform: Transform,
): MessageInitShape<typeof TransformSchema> {
  const [translateX, translateY, translateZ] =
    transform.translate ?? IDENTITY.translate;
  const [scaleX, scaleY] = transform.scale ?? IDENTITY.scale;
  const [anchorX, anchorY] = transform.anchor ?? IDENTITY.anchor;
  return {
    translateX,
    translateY,
    translateZ,
    rotateX: transform.rotateX ?? IDENTITY.rotateX,
    rotateY: transform.rotateY ?? IDENTITY.rotateY,
    rotateZ: transform.rotateZ ?? IDENTITY.rotateZ,
    scaleX,
    scaleY,
    anchorX,
    anchorY,
  };
}
