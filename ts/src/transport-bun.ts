// A descriptor of the process as a socket, on Bun. Bun closes a
// `node:net` socket made of descriptor 0 at once, so this uses
// `Bun.connect`, which takes a descriptor. Its `write` returns how many bytes the socket took; the rest
// is kept here and written when the socket drains.

import {
  type Stream,
  type StreamHandlers,
  isSocket,
  nameOf,
} from "./transport.ts";

/** What this file uses of a socket of Bun's. */
interface BunSocket {
  write(bytes: Uint8Array): number;
  end(): void;
}

/** What this file uses of Bun, whose own types do not let `connect` take
 * a descriptor. */
interface BunRuntime {
  connect(options: {
    fd: number;
    socket: {
      data(socket: BunSocket, bytes: Uint8Array): void;
      drain(socket: BunSocket): void;
      end(socket: BunSocket): void;
      close(socket: BunSocket): void;
      error(socket: BunSocket, error: unknown): void;
    };
  }): Promise<BunSocket>;
}

/** Opens the socket that is descriptor `descriptor` of the process, as
 * transport.ts says of `connectDescriptor`. */
export function open(descriptor: number, handlers: StreamHandlers): Stream {
  if (!isSocket(descriptor)) {
    throw new Error(`${nameOf(descriptor)} is not a socket`);
  }
  const pending: Uint8Array[] = [];
  let queued = 0;
  let socket: BunSocket | undefined;
  let closed = false;

  const flush = () => {
    while (socket && !closed) {
      const chunk = pending[0];
      if (!chunk) {
        return;
      }
      // A closed socket takes -1 bytes.
      const written = Math.max(socket.write(chunk), 0);
      queued -= written;
      if (written < chunk.length) {
        pending[0] = chunk.subarray(written);
        return;
      }
      pending.shift();
    }
  };
  const close = () => {
    closed = true;
    socket?.end();
  };
  const unlessClosed = (tell: () => void) => {
    if (!closed) {
      tell();
    }
  };

  const bun = (globalThis as unknown as { Bun: BunRuntime }).Bun;
  bun
    .connect({
      fd: descriptor,
      socket: {
        data(from, bytes) {
          socket = from;
          unlessClosed(() => handlers.data(bytes));
        },
        drain(from) {
          socket = from;
          flush();
        },
        end: () => unlessClosed(handlers.end),
        close: () => unlessClosed(handlers.end),
        error: (_from, error) => unlessClosed(() => handlers.error(error)),
      },
    })
    .then(
      (connected) => {
        socket = connected;
        if (closed) {
          connected.end();
        }
        flush();
      },
      (error: unknown) => unlessClosed(() => handlers.error(error)),
    );

  return {
    write(bytes) {
      if (closed) {
        return;
      }
      pending.push(bytes);
      queued += bytes.length;
      flush();
    },
    get queued() {
      return queued;
    },
    close,
  };
}
