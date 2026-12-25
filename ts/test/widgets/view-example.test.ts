// An app made of views, written with what the library exports, as an
// app's author writes it.

import { expect, test } from "bun:test";
import { create, toBinary } from "@bufbuild/protobuf";
import {
  DisplayToAppSchema,
  PointerEvent_Phase,
} from "../../gen/viewwire/v1/viewwire_pb.js";
import {
  type App,
  Button,
  Column,
  Label,
  type SceneGraphApp,
  Session,
  type View,
  element,
  gestureTransition,
  hex,
  intoSceneGraphApp,
  serve,
  unreachable,
} from "../../src/index.ts";
import { Display } from "../display.ts";

type Msg =
  | { readonly kind: "add"; readonly amount: number }
  | { readonly kind: "reset" };

const STYLE = {
  background: hex(0x333333),
  pressedBackground: hex(0x666666),
  text: hex(0xffffff),
};

class Counter implements App<Msg> {
  private count = 0;

  update(message: Msg): void {
    switch (message.kind) {
      case "add":
        this.count += message.amount;
        break;
      case "reset":
        this.count = 0;
        break;
      default:
        unreachable(message);
    }
  }

  view(): View<Msg> {
    return element(new Column({ gap: 8, vertical: "center" }), {
      children: [
        new Label(String(this.count)),
        new Button("+", STYLE, { onTap: { kind: "add", amount: 1 } }),
        this.count > 0 &&
          new Button("Reset", STYLE, { onTap: { kind: "reset" } }),
      ],
    });
  }
}

test("a counter made of views counts taps", () => {
  const session = new Session(new Counter());
  const display = new Display();
  const show = () => {
    const message = session.takeMessage();
    if (message) {
      display.apply(message, 0);
    }
    return display.texts(0);
  };
  const tap = (y: number) => {
    for (const phase of [PointerEvent_Phase.DOWN, PointerEvent_Phase.UP]) {
      const layerId = display.hitTest(400, y, 0);
      const pointer = { phase, pointerId: 1, x: 400, y, layerId };
      const body = { case: "pointer" as const, value: pointer };
      const message = create(DisplayToAppSchema, { body });
      session.handleMessage(toBinary(DisplayToAppSchema, message));
    }
    return show();
  };
  session.start();
  // The label, 20 high, and the button, 36 high, with a gap of 8.
  expect(show()).toEqual(["0", "+"]);
  expect(tap(310)).toEqual(["1", "+", "Reset"]);
  // With the second button, the first one is 22 higher.
  expect(tap(288)).toEqual(["2", "+", "Reset"]);
  expect(tap(332)).toEqual(["0", "+"]);
});

test("an app made of views is served as it is", () => {
  const counter = new Counter();
  const run: SceneGraphApp = intoSceneGraphApp(counter);
  expect(intoSceneGraphApp(run)).toBe(run);
  // What takes an app to serve takes the counter itself.
  const served: Parameters<typeof serve>[1] = counter;
  expect(served).toBe(counter);
});

test("a kind of message without a case is an error", () => {
  const handle = (message: Msg): number => {
    switch (message.kind) {
      case "add":
        return message.amount;
      default:
        // @ts-expect-error: nothing handles "reset".
        return unreachable(message);
    }
  };
  expect(handle({ kind: "add", amount: 2 })).toBe(2);
  expect(() => handle({ kind: "reset" })).toThrow('unreachable: {"kind"');
});

test("only the duration and the easing reach a gesture value", () => {
  const easing = { x1: 0.1, y1: 0.2, x2: 0.3, y2: 0.4 };
  const full = { durationMs: 300, easing, delayMs: 50, autoreverse: true };
  expect(gestureTransition(full)).toEqual({ durationMs: 300, easing });
});
