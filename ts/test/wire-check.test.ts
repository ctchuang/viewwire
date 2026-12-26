// What prost refuses and protobuf-es would read: fields whose tags carry
// another wire type than the schema declares.

import { expect, test } from "bun:test";
import { create, fromBinary, toBinary } from "@bufbuild/protobuf";
import {
  AppToDisplaySchema,
  DisplayToAppSchema,
  GestureEvent_Phase,
  PointerEvent_Phase,
} from "../gen/viewwire/v1/viewwire_pb.js";
import { InputError, Session } from "../src/session.ts";
import { rect } from "../src/values.ts";
import { wireError } from "../src/wire-check.ts";
import { SceneProxy } from "../src/scene-proxy.ts";

function hex(text: string): Uint8Array {
  return Uint8Array.from(text.split(" "), (byte) => parseInt(byte, 16));
}

/** What a session that has started hears of `bytes`, or the kind and
 * the message of the error that refuses them. */
function heard(bytes: Uint8Array): string[] {
  const log: string[] = [];
  const session = new Session({
    start() {},
    viewportChanged: (ui: SceneProxy) =>
      void log.push(`viewport ${ui.viewport.join()}`),
    pointer: (_ui, event) =>
      void log.push(`${event.phase} ${event.x} ${event.layer}`),
    gesture: (_ui, event) => void log.push(`${event.phase} ${event.value}`),
  });
  session.start();
  try {
    session.handleMessage(bytes);
  } catch (error) {
    if (!(error instanceof InputError)) {
      throw error;
    }
    log.push(`${error.kind}: ${error.message}`);
  }
  return log;
}

test("a known field with another wire type is a decode error", () => {
  // A pointer whose x, a float, is tagged as a varint.
  expect(heard(hex("12 07 08 01 18 00 00 80 3f"))).toEqual([
    "decode: cannot decode message: field PointerEvent.x has wire type 0",
  ]);
  // A viewport whose width is tagged as a varint.
  expect(heard(hex("0a 0a 08 00 00 80 3f 15 00 00 80 3f"))).toEqual([
    "decode: cannot decode message: field Viewport.width has wire type 0",
  ]);
  // A pointer, a message, tagged as four bytes.
  expect(heard(hex("15 02 08 01"))).toEqual([
    "decode: cannot decode message: field DisplayToApp.pointer has wire type 5",
  ]);
  // A phase, an enum, and a layer, a uint32, tagged as four bytes.
  expect(heard(hex("1a 05 0d 01 00 00 00"))[0]).toContain("GestureEvent.phase");
  expect(heard(hex("1a 05 15 01 00 00 00"))[0]).toContain("layer_id");
});

test("well-formed messages are still heard", () => {
  expect(heard(hex("0a 0a 0d 00 00 a0 43 15 00 00 70 43"))).toEqual([
    "viewport 320,240",
  ]);
  const encode = (body: object) =>
    toBinary(DisplayToAppSchema, create(DisplayToAppSchema, { body } as never));
  const phase = PointerEvent_Phase.DOWN;
  const pointer = { phase, pointerId: 1, x: 3, y: 4, layerId: 9 };
  expect(heard(encode({ case: "pointer", value: pointer }))).toEqual([
    "down 3 9",
  ]);
  const began = GestureEvent_Phase.BEGAN;
  const gesture = { phase: began, layerId: 2, value: 0.5, span: 10 };
  expect(heard(encode({ case: "gesture", value: gesture }))).toEqual([
    "began 0.5",
  ]);
  expect(heard(new Uint8Array())).toEqual([]);
});

test("fields a newer display may add are skipped, whatever their type", () => {
  // Field 9 as a varint, eight bytes, a length, and four bytes, around a
  // viewport, and inside it.
  const unknown =
    "48 96 01 49 01 02 03 04 05 06 07 08 4a 02 ff ff 4d 01 02 03 04";
  const viewport = `0a 0d 0d 00 00 a0 43 48 96 01 15 00 00 70 43`;
  expect(heard(hex(`${unknown} ${viewport} ${unknown}`))).toEqual([
    "viewport 320,240",
  ]);
});

test("what is not framed as a message is refused", () => {
  const schema = DisplayToAppSchema;
  expect(wireError(schema, hex("00 00"))).toBe("field number 0");
  expect(wireError(schema, hex("0a 05 0d 00"))).toBe(
    "the message ends inside a value",
  );
  expect(wireError(schema, hex("0a 02 0d 00"))).toBe(
    "the message ends inside a value",
  );
  expect(wireError(schema, hex("48"))).toBe("invalid varint");
  expect(wireError(schema, hex("0a"))).toBe("invalid length");
  expect(wireError(schema, hex("ff ff ff ff 7f 00"))).toBe("invalid tag");
  const long = "80 80 80 80 80 80 80 80 80 80 01";
  expect(wireError(schema, hex(`48 ${long}`))).toBe("invalid varint");
  // Groups, in a field that is not known too, and the two wire types
  // that are nothing.
  expect(wireError(schema, hex("0b 0c"))).toContain("has wire type 3");
  for (const tag of ["4b", "4c", "4e", "4f"]) {
    expect(wireError(schema, hex(`${tag} 00`))).toContain("a group or nothing");
  }
  expect(heard(hex("4b 4c"))[0]).toStartWith("decode: ");
});

test("packed and unpacked lists, strings, and nested messages pass", () => {
  // A transaction with gradient stops and text goes through every kind
  // of field that a message to the display has.
  const ui = new SceneProxy();
  const layer = ui.createLayer({
    frame: rect(0, 0, 10, 10),
    text: { content: "héllo" },
  });
  ui.setRoot(layer);
  ui.setChildren(layer, [ui.createLayer(), ui.createLayer()]);
  const body = { case: "transaction" as const, value: ui.takeTransaction() };
  const message = create(AppToDisplaySchema, { body } as never);
  const bytes = toBinary(AppToDisplaySchema, message);
  expect(wireError(AppToDisplaySchema, bytes)).toBeUndefined();
  expect(fromBinary(AppToDisplaySchema, bytes).body.case).toBe("transaction");
  // The same bytes are not a message from the display.
  expect(wireError(DisplayToAppSchema, bytes)).toBeDefined();
});
