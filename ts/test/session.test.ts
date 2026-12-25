import { expect, test } from "bun:test";
import {
  type MessageInitShape,
  create,
  fromBinary,
  toBinary,
} from "@bufbuild/protobuf";
import {
  AppToDisplaySchema,
  DisplayToAppSchema,
  GestureEvent_Phase,
  PointerEvent_Phase,
} from "../gen/viewwire/v1/viewwire_pb.js";
import type { SceneGraphApp } from "../src/app.ts";
import { InputError, Session } from "../src/session.ts";
import { rect } from "../src/values.ts";
import { Display } from "./display.ts";

/** A session whose app records what it receives. */
function recording(): [Session, string[]] {
  const log: string[] = [];
  const recorder: SceneGraphApp = {
    start(ui) {
      const [w, h] = ui.viewport;
      const root = ui.createLayer({ frame: rect(0, 0, w, h) });
      ui.setRoot(root);
      log.push(`start ${w}x${h}`);
    },
    viewportChanged(ui) {
      const [w, h] = ui.viewport;
      log.push(`viewport ${w}x${h}`);
    },
    pointer(_ui, event) {
      log.push(`${event.phase} ${event.layer}`);
    },
    gesture(_ui, event) {
      log.push(`${event.phase} ${event.layer} ${event.value}`);
    },
  };
  return [new Session(recorder), log];
}

type Body = NonNullable<MessageInitShape<typeof DisplayToAppSchema>["body"]>;

function encode(body: Body): Uint8Array {
  return toBinary(DisplayToAppSchema, create(DisplayToAppSchema, { body }));
}

function viewport(width: number, height: number): Uint8Array {
  return encode({ case: "viewport", value: { width, height } });
}

function pointer(phase: number, x: number, layerId: number): Uint8Array {
  const value = { phase, pointerId: 1, x, y: 0, layerId };
  return encode({ case: "pointer", value });
}

function gesture(phase: number, layerId: number, value: number): Uint8Array {
  const event = { phase, layerId, value, span: 100 };
  return encode({ case: "gesture", value: event });
}

/** The error that handling `bytes` throws. */
function refused(session: Session, bytes: Uint8Array): InputError {
  try {
    session.handleMessage(bytes);
  } catch (error) {
    if (error instanceof InputError) {
      return error;
    }
    throw error;
  }
  throw new Error("the message was not refused");
}

test("start sees the reported viewport", () => {
  const [session, log] = recording();
  session.handleMessage(viewport(320, 480));
  session.start();
  expect(log).toEqual(["start 320x480"]);
  const bytes = session.takeMessage();
  expect(bytes).toBeDefined();
  const message = fromBinary(AppToDisplaySchema, bytes as Uint8Array);
  expect(message.body.case).toBe("transaction");
  // The display takes it as it is.
  const display = new Display();
  display.apply(bytes as Uint8Array, 0);
  expect(display.hitTest(300, 400, 0)).toBe(1);
  expect(session.takeMessage()).toBeUndefined();
});

test("starting again does nothing", () => {
  const [session, log] = recording();
  session.start();
  session.start();
  expect(log).toEqual(["start 800x600"]);
});

test("the same viewport again is not a change", () => {
  const [session, log] = recording();
  session.handleMessage(viewport(320, 480));
  session.start();
  session.handleMessage(viewport(320, 480));
  session.handleMessage(viewport(640, 480));
  expect(log).toEqual(["start 320x480", "viewport 640x480"]);
});

test("dispatches viewport changes and pointers after start", () => {
  const [session, log] = recording();
  session.handleMessage(pointer(PointerEvent_Phase.DOWN, 0, 1));
  session.start();
  session.handleMessage(viewport(100, 50));
  session.handleMessage(pointer(PointerEvent_Phase.UP, 0, 0));
  session.handleMessage(pointer(PointerEvent_Phase.MOVE, 0, 1));
  session.handleMessage(pointer(PointerEvent_Phase.LEAVE, 0, 0));
  session.handleMessage(pointer(PointerEvent_Phase.CANCEL, 0, 2));
  expect(log).toEqual([
    "start 800x600",
    "viewport 100x50",
    "up undefined",
    "move 1",
    "leave undefined",
    "cancel 2",
  ]);
});

test("rejects invalid input and keeps going", () => {
  const [session, log] = recording();
  session.start();
  expect(refused(session, Uint8Array.of(0xff, 0xff, 0xff)).kind).toBe("decode");
  for (const invalid of [
    viewport(Number.NaN, 1),
    viewport(1, -1),
    viewport(Infinity, 1),
    pointer(PointerEvent_Phase.DOWN, Infinity, 1),
    pointer(PointerEvent_Phase.DOWN, Number.NaN, 1),
  ]) {
    expect(refused(session, invalid).kind).toBe("invalidValue");
  }
  session.handleMessage(pointer(PointerEvent_Phase.DOWN, 1, 1));
  expect(log.at(-1)).toBe("down 1");
  // What was refused changed nothing.
  expect(log.length).toBe(2);
});

test("dispatches gestures and rejects invalid ones", () => {
  const [session, log] = recording();
  session.start();
  const G = GestureEvent_Phase;
  session.handleMessage(gesture(G.BEGAN, 1, 0.25));
  session.handleMessage(gesture(G.ENDED, 1, 1));
  session.handleMessage(gesture(G.UNSPECIFIED, 1, 0.5));
  for (const invalid of [
    gesture(G.CHANGED, 1, 1.5),
    gesture(G.CHANGED, 1, Number.NaN),
  ]) {
    expect(refused(session, invalid).message).toBe("invalid gesture value");
  }
  expect(refused(session, gesture(G.CHANGED, 0, 0.5)).message).toBe(
    "invalid gesture layer",
  );
  expect(log.slice(1)).toEqual(["began 1 0.25", "ended 1 1"]);
});

test("ignores unknown phases", () => {
  const [session, log] = recording();
  session.start();
  session.handleMessage(pointer(PointerEvent_Phase.UNSPECIFIED, 0, 1));
  // A phase that a newer display knows.
  session.handleMessage(pointer(99, 0, 1));
  session.handleMessage(gesture(99, 1, 0.5));
  // A message with nothing this version knows.
  session.handleMessage(new Uint8Array(0));
  expect(log.length).toBe(1);
});

test("a session ticks its app once it has started", () => {
  let ticks = 0;
  const app: SceneGraphApp = {
    start() {},
    tickInterval: () => (ticks < 2 ? 5 : undefined),
    tick(ui) {
      ticks += 1;
      ui.createLayer();
    },
  };
  const ticking = new Session(app);
  ticking.tick();
  expect(ticks).toBe(0);
  ticking.start();
  expect(ticking.tickInterval()).toBe(5);
  ticking.tick();
  ticking.tick();
  expect(ticking.tickInterval()).toBeUndefined();
  expect(ticking.takeMessage()).toBeDefined();
  // An app that has no timer, and hears of nothing, is still an app.
  const quiet = new Session({ start() {} });
  quiet.start();
  expect(quiet.tickInterval()).toBeUndefined();
  quiet.tick();
  quiet.handleMessage(viewport(1, 1));
  quiet.handleMessage(pointer(PointerEvent_Phase.DOWN, 0, 1));
  quiet.handleMessage(gesture(GestureEvent_Phase.BEGAN, 1, 0.5));
});
