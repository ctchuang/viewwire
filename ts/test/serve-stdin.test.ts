// An app as a process of its own, started as a host starts it.

import { expect, test } from "bun:test";
import { create, fromBinary, toBinary } from "@bufbuild/protobuf";
import {
  type AppToDisplay,
  AppToDisplaySchema,
  DisplayToAppSchema,
} from "../gen/viewwire/v1/viewwire_pb.js";
import { Frames, frame } from "../src/stream.ts";
import { Display } from "./display.ts";
import { LAYERS } from "./apps/flood.ts";
import { closeDescriptor, socketPair } from "./socket-pair.ts";

const blinker = new URL("apps/blinker.ts", import.meta.url).pathname;
const listener = new URL("apps/listener.ts", import.meta.url).pathname;
const flood = new URL("apps/flood.ts", import.meta.url).pathname;

/** Starts an app as a host does, and returns it with the host's end of
 * its socket. */
function start(app: string) {
  const [ours, theirs] = socketPair();
  const process = Bun.spawn(["bun", app], {
    stdin: theirs,
    stdout: "pipe",
    stderr: "pipe",
  });
  closeDescriptor(theirs);
  return { process, ours };
}

/** A viewport, as a host writes it. */
function viewport(width: number, height: number): Uint8Array {
  const body = { case: "viewport" as const, value: { width, height } };
  const message = create(DisplayToAppSchema, { body });
  return frame(toBinary(DisplayToAppSchema, message));
}

/** What the host uses of its socket. */
interface HostSocket {
  write(bytes: Uint8Array): number;
  end(): void;
}

/** The host's end of the socket of an app. */
class Host {
  private readonly frames = new Frames();
  private waiting: (() => void) | undefined;
  private ended = false;
  private socket: HostSocket | undefined;

  static async open(descriptor: number): Promise<Host> {
    const host = new Host();
    const options = {
      fd: descriptor,
      socket: {
        data(_socket: unknown, bytes: Uint8Array) {
          host.frames.push(bytes);
          host.waiting?.();
        },
        end() {
          host.ended = true;
          host.waiting?.();
        },
      },
    };
    // Bun's own types do not let `connect` take a descriptor.
    host.socket = await Bun.connect(options as never);
    return host;
  }

  write(bytes: Uint8Array): void {
    expect(this.socket?.write(bytes)).toBe(bytes.length);
  }

  /** The next message from the app. */
  async next(): Promise<AppToDisplay> {
    for (;;) {
      const message = this.frames.nextMessage();
      if (message) {
        return fromBinary(AppToDisplaySchema, message);
      }
      expect(this.ended).toBe(false);
      await new Promise<void>((resolve) => {
        this.waiting = resolve;
      });
    }
  }

  close(): void {
    this.socket?.end();
  }
}

test("an app is served on its standard input until the host closes it", async () => {
  const { process: app, ours } = start(blinker);
  const host = await Host.open(ours);

  // The viewport arrives in two pieces, and the first UI is for it.
  const bytes = viewport(320, 240);
  host.write(bytes.subarray(0, 3));
  await Bun.sleep(20);
  host.write(bytes.subarray(3));

  const display = new Display();
  const first = await host.next();
  display.apply(toBinary(AppToDisplaySchema, first), 0);
  expect(display.hitTest(319, 239, 0)).toBe(1);
  expect(display.hitTest(321, 239, 0)).toBe(0);
  // Ticks arrive without the host saying anything, and the display takes
  // what they send.
  const second = await host.next();
  display.apply(toBinary(AppToDisplaySchema, second), 0);
  expect(display.hitTest(319, 239, 0)).toBe(2);

  host.close();
  expect(await app.exited).toBe(0);
  // Standard output and standard error stayed free for logs.
  expect(await new Response(app.stdout).text()).toBe(
    "the host closed the stream\n",
  );
  expect(await new Response(app.stderr).text()).toBe("");
}, 20_000);

test("an app whose standard input is not a socket fails at once", async () => {
  const app = Bun.spawn(["bun", blinker], {
    stdin: "ignore",
    stdout: "pipe",
    stderr: "pipe",
  });
  expect(await app.exited).not.toBe(0);
  expect(await new Response(app.stderr).text()).toContain(
    "standard input is not a socket",
  );
  expect(await new Response(app.stdout).text()).toBe("");
}, 20_000);

test("a message larger than the socket takes at once arrives whole", async () => {
  const { process: app, ours } = start(flood);
  // The host is slow to read: the app, which has not waited for it, has
  // to keep most of the message.
  await Bun.sleep(150);
  const host = await Host.open(ours);
  host.write(viewport(320, 240));
  const message = await host.next();
  const bytes = toBinary(AppToDisplaySchema, message);
  expect(bytes.length).toBeGreaterThan(LAYERS * 4096);
  const display = new Display();
  display.apply(bytes, 0);
  expect(display.layerCount).toBe(LAYERS + 1);
  expect(display.texts(0).length).toBe(LAYERS);
  host.close();
  expect(await app.exited).toBe(0);
  expect(await new Response(app.stderr).text()).toBe("");
}, 20_000);

test("an app ends when its host does not read", async () => {
  const { process: app, ours } = start(flood);
  // The first UI is built without a viewport, and nothing takes it.
  expect(await app.exited).not.toBe(0);
  expect(await new Response(app.stderr).text()).toContain(
    "the host took nothing for 300 ms",
  );
  closeDescriptor(ours);
}, 20_000);

test("an app shows what reaches it from outside the display, unasked", async () => {
  const { process: app, ours } = start(listener);
  const host = await Host.open(ours);
  host.write(viewport(320, 240));
  const display = new Display();
  display.apply(toBinary(AppToDisplaySchema, await host.next()), 0);
  expect(display.texts(0)).toEqual(["waiting"]);
  // The app asks for no ticks, and the host says nothing more.
  display.apply(toBinary(AppToDisplaySchema, await host.next()), 0);
  expect(display.texts(0)).toEqual(["heard"]);
  host.close();
  expect(await app.exited).toBe(0);
  expect(await new Response(app.stderr).text()).toBe("");
}, 20_000);
