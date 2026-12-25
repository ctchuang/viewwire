import { expect, test } from "bun:test";
import { create } from "@bufbuild/protobuf";
import { LayerPropertiesSchema } from "../gen/viewwire/v1/viewwire_pb.js";
import { LayerId } from "../src/layer-id.ts";
import { SceneProxy } from "../src/scene-proxy.ts";
import { brighter, hex, rect } from "../src/values.ts";
import { Display } from "./display.ts";
import { apply, encode, taken } from "./helpers.ts";

test("assigns distinct nonzero IDs", () => {
  const ui = new SceneProxy();
  const a = ui.createLayer();
  const b = ui.createLayer({});
  expect(a).not.toBe(b);
  expect(a).not.toBe(0 as LayerId);
});

test("take transaction drains", () => {
  const ui = new SceneProxy();
  expect(ui.takeTransaction()).toBeUndefined();
  ui.createLayer();
  expect(ui.takeTransaction()?.operations.length).toBe(1);
  expect(ui.takeTransaction()).toBeUndefined();
});

test("setting properties is one operation, in the order of the calls", () => {
  const ui = new SceneProxy();
  const display = new Display();
  const layer = ui.createLayer({ frame: rect(0, 0, 10, 10) });
  ui.set(layer, { opacity: 0.5 });
  ui.setFrom(layer, create(LayerPropertiesSchema, { cornerRadius: 2 }));
  ui.pushOperation({ case: "setRoot", value: { id: layer } });
  const transaction = taken(ui);
  expect(transaction.operations.map((op) => op.kind.case)).toEqual([
    "setLayer",
    "setLayer",
    "setLayer",
    "setRoot",
  ]);
  const second = transaction.operations[1]?.kind;
  expect(second?.case === "setLayer" && second.value).toMatchObject({
    id: layer,
    properties: { opacity: 0.5 },
  });
  expect(second?.case === "setLayer" && second.value.children).toBeUndefined();
  display.apply(encode(transaction), 0);
  expect(display.layerCount).toBe(1);
  expect(ui.layerCount).toBe(1);
  expect(ui.exists(layer)).toBe(true);
});

test("a layer that does not exist is a bug in the app", () => {
  const ui = new SceneProxy();
  const missing = LayerId.fromWire(999) as LayerId;
  expect(ui.exists(missing)).toBe(false);
  expect(() => ui.set(missing, { opacity: 1 })).toThrow(
    "layer 999 does not exist",
  );
  expect(ui.takeTransaction()).toBeUndefined();
});

test("the viewport is 800 by 600 until it is set", () => {
  const ui = new SceneProxy();
  expect(ui.viewport).toEqual([800, 600]);
  ui.setViewport(320, 480);
  expect(ui.viewport).toEqual([320, 480]);
});

test("the display accepts colors brighter than SDR white", () => {
  const ui = new SceneProxy();
  const layer = ui.createLayer({
    frame: rect(0, 0, 10, 10),
    backgroundColor: brighter(hex(0xffffff), 4),
  });
  ui.pushOperation({ case: "setRoot", value: { id: layer } });
  apply(ui, new Display());
});
