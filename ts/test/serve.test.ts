import { expect, spyOn, test } from "bun:test";
import { create, fromBinary, toBinary } from "@bufbuild/protobuf";
import {
  type AppToDisplay,
  AppToDisplaySchema,
  DisplayToAppSchema,
  PointerEvent_Phase,
} from "../gen/viewwire/v1/viewwire_pb.js";
import type { SceneGraphApp } from "../src/app.ts";
import { SERVE_LIMITS, type ServeLimits, serve } from "../src/serve.ts";
import { Frames, MessageTooLong, frame } from "../src/stream.ts";
import type { Connect, StreamHandlers } from "../src/transport.ts";
import { rect } from "../src/values.ts";

/** The host's end of a stream that is not a socket. */
class Host {
  private handlers: StreamHandlers | undefined;
  private readonly frames = new Frames();
  /** Whether the host reads what the app sends. */
  taking = true;
  queued = 0;
  closed = false;

  readonly connect: Connect = (handlers) => {
    this.handlers = handlers;
    return {
      write: (bytes) => {
        if (this.taking) {
          this.frames.push(bytes);
        } else {
          this.queued += bytes.length;
        }
      },
      queued: 0,
      close: () => {
        this.closed = true;
      },
    };
  };

  /** A stream like `connect`'s that reports what is queued here. */
  readonly connectCounting: Connect = (handlers) => {
    const stream = this.connect(handlers);
    const queued = () => this.queued;
    return {
      write: stream.write,
      close: stream.close,
      get queued() {
        return queued();
      },
    };
  };

  /** Sends bytes to the app. */
  write(bytes: Uint8Array): void {
    this.handlers?.data(bytes);
  }

  /** Closes the stream, as a host that is done with the app does. */
  end(): void {
    this.handlers?.end();
  }

  /** The messages the app sent since the last call. */
  messages(): AppToDisplay[] {
    const messages: AppToDisplay[] = [];
    for (
      let message = this.frames.nextMessage();
      message;
      message = this.frames.nextMessage()
    ) {
      messages.push(fromBinary(AppToDisplaySchema, message));
    }
    return messages;
  }
}

const quick: ServeLimits = { ...SERVE_LIMITS, viewportTimeoutMs: 20 };

/** Shows a root the size of its viewport, and replaces it on every tick. */
function blinker(): SceneGraphApp & { ticks: number } {
  return {
    ticks: 0,
    start(ui) {
      const [width, height] = ui.viewport;
      ui.setRoot(ui.createLayer({ frame: rect(0, 0, width, height) }));
    },
    tickInterval: () => 5,
    tick(ui) {
      this.ticks += 1;
      this.start(ui);
    },
  };
}

function viewport(width: number, height: number): Uint8Array {
  const body = { case: "viewport" as const, value: { width, height } };
  const message = create(DisplayToAppSchema, { body });
  return frame(toBinary(DisplayToAppSchema, message));
}

function pointerDown(): Uint8Array {
  const value = { phase: PointerEvent_Phase.DOWN, pointerId: 1, layerId: 1 };
  const message = create(DisplayToAppSchema, {
    body: { case: "pointer", value },
  });
  return frame(toBinary(DisplayToAppSchema, message));
}

/** The width of the layer that a message's first operation sets. */
function width(message: AppToDisplay | undefined): number | undefined {
  const kind = message?.body.value?.operations[0]?.kind;
  return kind?.case === "setLayer"
    ? kind.value.properties?.frame?.width
    : undefined;
}

const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

test("an app is served over a stream until the host closes it", async () => {
  const host = new Host();
  const app = blinker();
  const served = serve(host.connect, app, SERVE_LIMITS);

  // The viewport arrives in two pieces, and the first UI is for it.
  const bytes = viewport(320, 240);
  host.write(bytes.subarray(0, 3));
  expect(host.messages()).toEqual([]);
  host.write(bytes.subarray(3));
  const first = host.messages();
  expect(first.map(width)).toEqual([320]);

  // Ticks arrive without the host saying anything.
  await sleep(40);
  const ticked = host.messages();
  expect(ticked.length).toBeGreaterThan(1);
  expect(width(ticked[0])).toBe(320);

  host.end();
  await served;
  expect(host.closed).toBe(true);
  const ticks = app.ticks;
  await sleep(20);
  expect(app.ticks).toBe(ticks);
});

test("the first UI is built for no viewport when none is reported", async () => {
  const host = new Host();
  const served = serve(host.connect, blinker(), quick);
  expect(host.messages()).toEqual([]);
  await sleep(60);
  expect(width(host.messages()[0])).toBe(800);
  // A viewport that arrives late changes the next UI.
  host.write(viewport(320, 240));
  await sleep(20);
  expect(width(host.messages().at(-1))).toBe(320);
  host.end();
  await served;
});

test("a message no display may send is dropped, and the app goes on", async () => {
  const host = new Host();
  const logged = spyOn(console, "error").mockImplementation(() => {});
  const served = serve(host.connect, { start: blinker().start }, quick);
  host.write(frame(Uint8Array.of(0xff, 0xff, 0xff)));
  expect(logged.mock.calls.length).toBe(1);
  expect(String(logged.mock.calls[0]?.[0])).toStartWith(
    "dropped a message from the host: cannot decode message",
  );
  logged.mockRestore();
  // It was a message all the same, so the app has started.
  expect(host.messages().map(width)).toEqual([800]);
  host.end();
  await served;
});

test("a message longer than a stream carries ends the app", async () => {
  const host = new Host();
  const served = serve(host.connect, blinker(), quick);
  host.write(Uint8Array.of(0xff, 0xff, 0xff, 0xff));
  await expect(served).rejects.toBeInstanceOf(MessageTooLong);
  expect(host.closed).toBe(true);
});

test("an app waits while its host does not read, and then gives up", async () => {
  const host = new Host();
  const app = blinker();
  const limits = { ...quick, sendTimeoutMs: 300 };
  const served = serve(host.connectCounting, app, limits);
  host.write(viewport(320, 240));
  await sleep(20);
  expect(app.ticks).toBeGreaterThan(0);

  // What the next tick sends waits, and the app does not tick again.
  host.taking = false;
  await sleep(20);
  const ticks = app.ticks;
  expect(host.queued).toBeGreaterThan(0);
  await sleep(20);
  expect(app.ticks).toBe(ticks);

  // The host reads again: the app goes on.
  host.queued = 0;
  host.taking = true;
  await sleep(100);
  expect(app.ticks).toBeGreaterThan(ticks);
  expect(host.closed).toBe(false);

  // It stops for good: the app gives up.
  host.taking = false;
  await expect(served).rejects.toThrow("the host took nothing for 300 ms");
  expect(host.closed).toBe(true);
});

test("an app keeps only so much for a host that does not read", async () => {
  const host = new Host();
  const app: SceneGraphApp = {
    start: blinker().start,
    pointer: (ui) => void ui.createLayer({ frame: rect(0, 0, 1, 1) }),
  };
  const served = serve(host.connectCounting, app, { ...quick, maxQueued: 100 });
  host.write(viewport(320, 240));
  host.taking = false;
  for (let sent = 0; sent < 20 && !host.closed; sent += 1) {
    host.write(pointerDown());
  }
  await expect(served).rejects.toThrow("the host does not read");
  expect(host.closed).toBe(true);
  expect(host.queued).toBeGreaterThan(100);
  expect(host.queued).toBeLessThan(200);
});

test("an app that throws, or has no stream, ends", async () => {
  const host = new Host();
  const broken: SceneGraphApp = {
    start() {
      throw new Error("a bug in the app");
    },
  };
  const served = serve(host.connect, broken, quick);
  host.write(viewport(1, 1));
  await expect(served).rejects.toThrow("a bug in the app");
  expect(host.closed).toBe(true);

  const none: Connect = () => {
    throw new Error("standard input is not a socket");
  };
  await expect(serve(none, blinker(), quick)).rejects.toThrow("not a socket");
});

test("a stream that fails ends the app", async () => {
  let fail: (error: unknown) => void = () => {};
  const connect: Connect = (handlers) => {
    fail = handlers.error;
    return { write() {}, queued: 0, close() {} };
  };
  const served = serve(connect, blinker(), quick);
  fail(new Error("connection reset"));
  await expect(served).rejects.toThrow("connection reset");
});

test("the timer follows the interval the app asks for", async () => {
  const host = new Host();
  let ticks = 0;
  const app: SceneGraphApp = {
    start() {},
    tickInterval: () => (ticks < 3 ? 2 : undefined),
    tick: () => void (ticks += 1),
  };
  const served = serve(host.connect, app, quick);
  host.write(viewport(1, 1));
  await sleep(60);
  expect(ticks).toBe(3);
  host.end();
  await served;
});

test("an app that wakes is ticked and sent at once", async () => {
  const host = new Host();
  let wake = () => {};
  let size = 1;
  const app: SceneGraphApp = {
    onWake(given) {
      wake = given;
    },
    start(ui) {
      ui.setRoot(ui.createLayer({ frame: rect(0, 0, size, size) }));
    },
    tick(ui) {
      this.start(ui);
    },
  };
  const served = serve(host.connect, app, SERVE_LIMITS);
  // Before the app has started, waking it shows nothing.
  wake();
  await sleep(5);
  expect(host.messages()).toEqual([]);
  host.write(viewport(320, 240));
  expect(host.messages().map(width)).toEqual([1]);

  // The app asks for no ticks, and the host says nothing more.
  size = 2;
  wake();
  wake();
  expect(host.messages()).toEqual([]);
  await sleep(5);
  expect(host.messages().map(width)).toEqual([2]);

  // Nothing is ticked after the stream has closed.
  size = 3;
  wake();
  host.end();
  await served;
  await sleep(5);
  expect(host.messages()).toEqual([]);
});

/** An app that asks to be ticked every `interval`, and counts. */
function ticker(interval: number): SceneGraphApp & { ticks: number } {
  return {
    ticks: 0,
    start() {},
    tickInterval: () => interval,
    tick() {
      this.ticks += 1;
    },
  };
}

test("an interval that is no time ends the app", async () => {
  for (const interval of [NaN, -1, Infinity, -Infinity]) {
    const host = new Host();
    const app = ticker(interval);
    const served = serve(host.connect, app, quick);
    host.write(viewport(1, 1));
    await expect(served).rejects.toThrow(
      `a tick interval is a finite number of milliseconds, zero or more, not ${interval}`,
    );
    expect(host.closed).toBe(true);
    await sleep(5);
    expect(app.ticks).toBe(0);
  }
});

test("an interval longer than a timer waits does not tick at once", async () => {
  const host = new Host();
  const app = ticker(2 ** 31);
  const timeout = spyOn(globalThis, "setTimeout");
  const served = serve(host.connect, app, quick);
  host.write(viewport(1, 1));
  const waits = timeout.mock.calls.map(([, ms]) => ms);
  timeout.mockRestore();
  expect(waits).toContain(2 ** 31 - 1);
  expect(waits).not.toContain(2 ** 31);
  await sleep(20);
  expect(app.ticks).toBe(0);
  host.end();
  await served;
});

test("what arrives while the stream is opened is answered", async () => {
  const host = new Host();
  // A stream that delivers the viewport before `connect` returns it.
  const eager: Connect = (handlers) => {
    const stream = host.connect(handlers);
    handlers.data(viewport(320, 240));
    return stream;
  };
  const served = serve(eager, blinker(), SERVE_LIMITS);
  expect(host.messages().map(width)).toEqual([320]);
  host.end();
  await served;

  // One that ends before `connect` returns it is closed all the same.
  const ended = new Host();
  const over: Connect = (handlers) => {
    const stream = ended.connect(handlers);
    handlers.data(viewport(320, 240));
    handlers.end();
    return stream;
  };
  await serve(over, blinker(), SERVE_LIMITS);
  expect(ended.closed).toBe(true);
  expect(ended.messages()).toEqual([]);
});
