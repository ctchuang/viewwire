import { expect, test } from "bun:test";
import { fromBinary, toBinary } from "@bufbuild/protobuf";
import {
  BlendMode,
  LayerPropertiesSchema,
} from "../gen/viewwire/v1/viewwire_pb.js";
import { LayerId } from "../src/layer-id.ts";
import {
  type Props,
  isEmpty,
  isLook,
  present,
  propsMessage,
  setTheSame,
} from "../src/props.ts";
import { hex, rect } from "../src/values.ts";

/** What the display reads of `props`. */
function sent(props: Props) {
  const bytes = toBinary(LayerPropertiesSchema, propsMessage(props));
  return fromBinary(LayerPropertiesSchema, bytes);
}

test("only the properties that are present are sent", () => {
  expect(toBinary(LayerPropertiesSchema, propsMessage({})).length).toBe(0);
  const message = sent({ opacity: 0, backgroundImage: "", frame: undefined });
  // A zero and an empty path are values, not absences.
  expect(message.opacity).toBe(0);
  expect(message.backgroundImage?.url).toBe("");
  expect(message.frame).toBeUndefined();
  expect(message.pointerTransparent).toBeUndefined();
  expect(message.blendMode).toBeUndefined();
});

test("every property reaches the wire", () => {
  const everything: Required<Props> = {
    frame: rect(1, 2, 3, 4),
    opacity: 0.5,
    backgroundColor: hex(0xff0000),
    text: { content: "Hi" },
    textColor: hex(0x00ff00),
    transform: { rotateZ: 90 },
    childPerspective: 800,
    backfaceVisible: false,
    shadow: { color: hex(0), offset: [0, 10], radius: 20 },
    childLight: { direction: [0, 0, 1] },
    cornerRadius: 12,
    backgroundGradient: {
      shape: { kind: "linear", start: [0, 0], end: [0, 1] },
      stops: [[0, hex(0)]],
    },
    blendMode: BlendMode.ADD,
    subtreeEffect: { kind: "lens", strength: 0.2, radius: [0.5, 0.5] },
    backgroundImage: "/a.png",
    pointerTransparent: true,
    clipsChildren: true,
  };
  expect(present(everything).every(Boolean)).toBe(true);
  expect(present(everything).length).toBe(17);
  const message = sent(everything);
  expect(message.frame).toMatchObject(rect(1, 2, 3, 4));
  expect(message.text?.content).toBe("Hi");
  expect(message.transform?.rotateZ).toBe(90);
  expect(message.backfaceVisible).toBe(false);
  expect(message.shadow?.offsetY).toBe(10);
  expect(message.childLight?.directionZ).toBe(1);
  expect(message.backgroundGradient?.stops.length).toBe(1);
  expect(message.blendMode).toBe(BlendMode.ADD);
  expect(message.subtreeEffect?.kind.case).toBe("lens");
  expect(message.backgroundImage?.url).toBe("/a.png");
  expect(message.clipsChildren).toBe(true);
});

test("what properties are set can be compared", () => {
  expect(isEmpty({})).toBe(true);
  expect(isEmpty({ opacity: undefined })).toBe(true);
  expect(isEmpty({ opacity: 0 })).toBe(false);
  expect(setTheSame({ opacity: 0 }, { opacity: 1 })).toBe(true);
  expect(setTheSame({ opacity: 0 }, { cornerRadius: 1 })).toBe(false);
  expect(isLook({ opacity: 0.5, transform: {}, shadow: undefined })).toBe(true);
  expect(isLook({ opacity: 0.5, cornerRadius: 4 })).toBe(false);
});

test("a layer ID is never 0", () => {
  expect(LayerId.fromWire(0)).toBeUndefined();
  expect(LayerId.fromWire(7)).toBe(7 as LayerId);
});
