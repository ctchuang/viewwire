// A strict check of the wire types of an encoded message.
//
// protobuf-es reads a field it knows by the type the schema declares,
// whatever wire type the field's tag carries: a `float` whose tag says
// "varint" is read as four bytes all the same, and the rest of the
// message is then read from the wrong place. prost, which the Rust
// library and the display decode with, refuses such a message. What
// comes from the display is untrusted, so this library refuses it too,
// before decoding: the bytes are walked once, and every field the schema
// knows must have the wire type of its declared type.
//
// As in prost, a field the schema does not know is skipped, since a
// newer display may send it. Groups, which proto3 does not have, are
// refused wherever they appear.

import {
  type DescField,
  type DescMessage,
  ScalarType,
} from "@bufbuild/protobuf";

/** The wire types of the encoding, less the two for groups. */
const [VARINT, FIXED64, LEN, FIXED32] = [0, 1, 2, 5];
/** The most bytes a varint takes. */
const MAX_VARINT_BYTES = 10;
/** How deep messages may nest, as in prost. */
const MAX_DEPTH = 100;

/** The wire type that a value of a scalar type is encoded with. */
function scalarWireType(type: ScalarType): number {
  switch (type) {
    case ScalarType.DOUBLE:
    case ScalarType.FIXED64:
    case ScalarType.SFIXED64:
      return FIXED64;
    case ScalarType.FLOAT:
    case ScalarType.FIXED32:
    case ScalarType.SFIXED32:
      return FIXED32;
    case ScalarType.STRING:
    case ScalarType.BYTES:
      return LEN;
    default:
      return VARINT;
  }
}

/** The wire types that `field` may arrive with. */
function wireTypes(field: DescField): readonly number[] {
  switch (field.fieldKind) {
    case "scalar":
      return [scalarWireType(field.scalar)];
    case "enum":
      return [VARINT];
    case "message":
    case "map":
      return [LEN];
    case "list": {
      if (field.listKind === "message") {
        return [LEN];
      }
      const one =
        field.listKind === "enum" ? VARINT : scalarWireType(field.scalar);
      // Numbers may come packed, several in one length-delimited value.
      return one === LEN ? [LEN] : [one, LEN];
    }
  }
}

/**
 * Reads the varint at `at`, and returns it with where the next value
 * starts, or `undefined` if the bytes end inside it or it is longer than
 * a varint may be. The value is exact up to 2^53, which is all that tags
 * and lengths need: larger ones are refused by their callers.
 */
function varint(
  bytes: Uint8Array,
  at: number,
): [value: number, next: number] | undefined {
  let value = 0;
  for (let index = 0; index < MAX_VARINT_BYTES; index += 1) {
    const byte = bytes[at + index];
    if (byte === undefined) {
      return undefined;
    }
    value += (byte & 0x7f) * 2 ** (7 * index);
    if (byte < 0x80) {
      return [value, at + index + 1];
    }
  }
  return undefined;
}

/**
 * Why `bytes` is not an encoded message of `schema`, as far as the
 * framing and the wire types of the known fields go, or `undefined` if it
 * is one. The values themselves are left to the decoder.
 */
export function wireError(
  schema: DescMessage,
  bytes: Uint8Array,
  depth = 0,
): string | undefined {
  if (depth > MAX_DEPTH) {
    return "messages nest too deep";
  }
  let at = 0;
  while (at < bytes.length) {
    const tag = varint(bytes, at);
    if (!tag || tag[0] > 0xffff_ffff) {
      return "invalid tag";
    }
    const [number, wireType] = [Math.floor(tag[0] / 8), tag[0] % 8];
    at = tag[1];
    if (number === 0) {
      return "field number 0";
    }
    const field = schema.fields.find((known) => known.number === number);
    if (field && !wireTypes(field).includes(wireType)) {
      return `field ${schema.name}.${field.name} has wire type ${wireType}`;
    }
    // The end of the value: every wire type says how long its value is.
    let end: number;
    if (wireType === VARINT) {
      const skipped = varint(bytes, at);
      if (!skipped) {
        return "invalid varint";
      }
      end = skipped[1];
    } else if (wireType === FIXED64) {
      end = at + 8;
    } else if (wireType === FIXED32) {
      end = at + 4;
    } else if (wireType === LEN) {
      const length = varint(bytes, at);
      if (!length) {
        return "invalid length";
      }
      at = length[1];
      end = at + length[0];
    } else {
      return `wire type ${wireType}, which is a group or nothing`;
    }
    if (end > bytes.length) {
      return "the message ends inside a value";
    }
    if (field?.message && field.fieldKind !== "map") {
      const inner = wireError(
        field.message,
        bytes.subarray(at, end),
        depth + 1,
      );
      if (inner !== undefined) {
        return inner;
      }
    }
    at = end;
  }
  return undefined;
}
