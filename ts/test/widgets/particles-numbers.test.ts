// The numbers that the Rust widgets gave for three particles with seed
// 7 in an area of 800 by 600: what their `Particles` held, and what it
// sent for where they rest, drift to, and burst to. They were printed,
// each `f32` as `f64`, by a test added for the purpose to the Rust
// `Particles`, which was in crates/viewwire-sdk/src/widgets/particles.rs
// until the Rust widgets were removed after version 0.3.0.

import { expect, test } from "bun:test";
import { fromBinary } from "@bufbuild/protobuf";
import {
  AppToDisplaySchema,
  type Operation,
} from "../../gen/viewwire/v1/viewwire_pb.js";
import { type LayerId, SceneProxy, hex } from "../../src/index.ts";
import { Particles } from "../../src/widgets/particles.ts";
import { Widgets } from "../../src/widgets/tree.ts";
import { encode, taken } from "../helpers.ts";

const RUST = [
  {
    size: 48.035247802734375,
    place: [0.1849934458732605, 0.367669939994812],
    offset: [-61.28296661376953, -103.17169189453125],
    rest: [123.97712707519531, 196.58433532714844],
    drifted: [62.69416046142578, 93.41264343261719],
    away: [-921.95361328125, -387.3004455566406],
    bent: [-46.33491516113281, 602.0055541992188],
    bend: -0.43974143266677856,
    dimOpacity: 0.15721814334392548,
  },
  {
    size: 119.69579315185547,
    place: [0.8948744535446167, 0.45081114768981934],
    offset: [-86.7203369140625, 82.94325256347656],
    rest: [656.0516357421875, 210.6387939453125],
    drifted: [569.331298828125, 293.58203125],
    away: [992.3305053710938, -123.61295318603516],
    bent: [684.4539184570313, 438.6444396972656],
    bend: 0.22976785898208618,
    dimOpacity: 0.13117384910583496,
  },
  {
    size: 57.65592956542969,
    place: [0.6037775278091431, 0.26820576190948486],
    offset: [105.12696075439453, 57.864688873291016],
    rest: [454.1940612792969, 132.09548950195313],
    drifted: [559.321044921875, 189.96017456054688],
    away: [408.6288757324219, -912.70068359375],
    bent: [314.9873046875, 69.77067565917969],
    bend: -0.1525217890739441,
    dimOpacity: 0.16708466410636902,
  },
];

/** The operations waiting in `ui`, as the display receives them: with
 * every number in single precision. */
function sent(ui: SceneProxy): Operation["kind"][] {
  const message = fromBinary(AppToDisplaySchema, encode(taken(ui)));
  if (message.body.case !== "transaction") {
    throw new Error("not a transaction");
  }
  return message.body.value.operations.map((operation) => operation.kind);
}

/** Where the operations of `kind` put `layer`: the corner of the frame
 * or the translation they give it, for those that give one. */
function places(
  operations: Operation["kind"][],
  layer: LayerId,
  kind: "setLayer" | "animate",
  what: "frame" | "transform",
): number[][] {
  return operations.flatMap((operation) => {
    const [id, properties] =
      operation.case === "setLayer"
        ? [operation.value.id, operation.value.properties]
        : operation.case === "animate"
          ? [operation.value.layerId, operation.value.to]
          : [];
    if (operation.case !== kind || id !== layer) {
      return [];
    }
    const { frame, transform } = properties ?? {};
    if (what === "frame") {
      return frame ? [[frame.x, frame.y]] : [];
    }
    return transform ? [[transform.translateX, transform.translateY]] : [];
  });
}

test("particles are where the Rust widgets put them", () => {
  const ui = new SceneProxy();
  const widgets = new Widgets<never>();
  const palette = [hex(0x7fb2ff), hex(0xffc56b)];
  const id = widgets.add(ui, new Particles(3, palette, 7));
  widgets.setRoot(ui, id);
  widgets.layout(ui);
  expect(ui.viewport).toEqual([800, 600]);
  const { particles } = widgets.widget(id);
  const held = particles.map(({ size, place, offset, bend, dimOpacity }) => {
    return { size, place: [...place], offset: [...offset], bend, dimOpacity };
  });
  const expected = RUST.map(({ size, place, offset, bend, dimOpacity }) => {
    return { size, place, offset, bend, dimOpacity };
  });
  expect(held).toEqual(expected);

  const laidOut = sent(ui);
  widgets.get(ui, id).burst();
  const burst = sent(ui);
  particles.forEach(({ drift }, index) => {
    const rust = RUST[index];
    expect(places(laidOut, drift, "setLayer", "frame")).toEqual([rust!.rest]);
    expect(places(laidOut, drift, "animate", "frame")).toEqual([rust!.drifted]);
    expect(places(burst, drift, "animate", "transform")).toEqual([rust!.away]);
    expect(places(burst, drift, "animate", "frame")).toEqual([rust!.bent]);
  });
});

test("what particles hold is in single precision", () => {
  const ui = new SceneProxy();
  const widgets = new Widgets<never>();
  const id = widgets.add(ui, new Particles(40, [hex(0xffffff)], 99));
  const numbers = widgets
    .widget(id)
    .particles.flatMap(({ size, place, offset }) => [
      size,
      ...place,
      ...offset,
    ]);
  expect(numbers).toEqual(numbers.map(Math.fround));
});
