// A stream on a descriptor other than standard input, in a process of
// its own.

import { expect, test } from "bun:test";
import { closeDescriptor, socketPair } from "./socket-pair.ts";

const echo = new URL("apps/echo-descriptor.ts", import.meta.url).pathname;

/** Starts the program with `third` as its descriptor 3. */
function start(third: number | "ignore") {
  return Bun.spawn(["bun", echo], {
    stdio: ["ignore", "pipe", "pipe", third],
  });
}

test("a stream is opened on an inherited descriptor", async () => {
  const [ours, theirs] = socketPair();
  const program = start(theirs);
  closeDescriptor(theirs);

  const received: number[] = [];
  let told: (() => void) | undefined;
  const options = {
    fd: ours,
    socket: {
      data(_socket: unknown, bytes: Uint8Array) {
        received.push(...bytes);
        told?.();
      },
    },
  };
  // Bun's own types do not let `connect` take a descriptor.
  const socket = await Bun.connect(options as never);
  // More than a socket takes at once, so some of it waits in the stream.
  const sent = Uint8Array.from({ length: 300_000 }, (_, index) => index % 251);
  for (let offset = 0; offset < sent.length;) {
    offset += Math.max(socket.write(sent.subarray(offset)), 0);
    await Bun.sleep(1);
  }
  while (received.length < sent.length) {
    await new Promise<void>((resolve) => {
      told = resolve;
    });
  }
  expect(Uint8Array.from(received)).toEqual(sent);

  socket.end();
  expect(await program.exited).toBe(0);
  expect(await new Response(program.stdout).text()).toBe(
    "the other end closed the stream\n",
  );
  expect(await new Response(program.stderr).text()).toBe("");
}, 20_000);

test("a descriptor that is closed or not a socket is refused", async () => {
  for (const third of ["ignore", Bun.file("/dev/null")] as const) {
    const program = start(third as "ignore");
    expect(await program.exited).not.toBe(0);
    expect(await new Response(program.stderr).text()).toContain(
      "descriptor 3 is not a socket",
    );
  }
}, 20_000);
