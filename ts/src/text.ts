// Text content of a layer. The display lays the text out in the layer's
// frame with its own fonts, so the app chooses a frame and an alignment
// rather than measuring the text.

import type { MessageInitShape } from "@bufbuild/protobuf";
import {
  HorizontalAlignment,
  type TextSchema,
  VerticalAlignment,
} from "../gen/viewwire/v1/viewwire_pb.js";

export { HorizontalAlignment, VerticalAlignment };

/** A font request. The display uses the closest font it has. What is left
 * out is as in `DEFAULT_FONT`: a regular, upright font. */
export interface Font {
  /** A family name, or `sans-serif`, `serif`, or `monospace`. Only ASCII
   * letters, digits, spaces, and hyphens, at most 64 bytes. */
  readonly family?: string;
  /** Em size in logical pixels, greater than 0 and at most 1024. */
  readonly size?: number;
  /** 1 to 1000; 400 is regular and 700 bold. */
  readonly weight?: number;
  readonly italic?: boolean;
}

/** The font of text that names none. */
export const DEFAULT_FONT: Required<Font> = {
  family: "sans-serif",
  size: 16,
  weight: 400,
  italic: false,
};

/** A single line of text, placed in its layer's frame by alignment and
 * clipped to it. By default it is left-aligned and vertically centered. */
export interface Text {
  readonly content: string;
  readonly font?: Font;
  readonly horizontalAlignment?: HorizontalAlignment;
  readonly verticalAlignment?: VerticalAlignment;
}

/** The text as the protocol carries it. */
export function textMessage(text: Text): MessageInitShape<typeof TextSchema> {
  return {
    content: text.content,
    font: { ...DEFAULT_FONT, ...definedOnly(text.font ?? {}) },
    horizontalAlignment: text.horizontalAlignment ?? HorizontalAlignment.LEFT,
    verticalAlignment: text.verticalAlignment ?? VerticalAlignment.MIDDLE,
  };
}

/** `font` without the fields that are present but undefined, which would
 * otherwise hide the defaults. */
function definedOnly(font: Font): Font {
  return Object.fromEntries(
    Object.entries(font).filter(([, value]) => value !== undefined),
  );
}
