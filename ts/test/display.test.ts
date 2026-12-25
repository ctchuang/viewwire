import { expect, test } from "bun:test";
import { create, toBinary } from "@bufbuild/protobuf";
import { AppToDisplaySchema } from "../gen/viewwire/v1/viewwire_pb.js";
import { Display } from "./display.ts";

function transaction(opacity: number): Uint8Array {
  const layer = {
    id: 1,
    properties: {
      frame: { x: 10, y: 20, width: 30, height: 40 },
      backgroundColor: { red: 1, green: 0, blue: 0, alpha: 1 },
      text: { content: "Hi" },
      opacity,
    },
  };
  const message = create(AppToDisplaySchema, {
    body: {
      case: "transaction",
      value: {
        operations: [
          { kind: { case: "setLayer", value: layer } },
          { kind: { case: "setRoot", value: { id: 1 } } },
        ],
      },
    },
  });
  return toBinary(AppToDisplaySchema, message);
}

test("the display's scene draws what a transaction describes", () => {
  const display = new Display();
  display.apply(transaction(1), 0);
  expect(display.layerCount).toBe(1);
  const [fill, text] = display.draw(0);
  expect(fill).toMatchObject({
    kind: "fill",
    rect: [10, 20, 30, 40],
    color: [1, 0, 0, 1],
  });
  expect(text).toMatchObject({ kind: "text", text: "Hi" });
  expect(display.texts(0)).toEqual(["Hi"]);
  expect(display.hitTest(15, 25, 0)).toBe(1);
  expect(display.hitTest(5, 5, 0)).toBe(0);
});

test("the display's scene rejects what the display would", () => {
  const display = new Display();
  expect(() => display.apply(transaction(Number.NaN), 0)).toThrow(
    "invalid transaction",
  );
  expect(display.layerCount).toBe(0);
});
