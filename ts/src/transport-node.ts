// Standard input as a socket, on Node: `node:net` makes a socket of the
// descriptor, and keeps what the host has not taken yet. Nothing else in
// the process may use `process.stdin`, which would read from the same
// descriptor.

import { fstatSync } from "node:fs";
import { Socket } from "node:net";
import type { Connect } from "./transport.ts";

/** Opens the socket that is the process's standard input. Throws if
 * standard input is not a socket, as when the program is started from a
 * shell. */
export const connectStdin: Connect = (handlers) => {
  if (!fstatSync(0).isSocket()) {
    throw new Error("standard input is not a socket");
  }
  const socket = new Socket({ fd: 0, readable: true, writable: true });
  let closed = false;
  const unlessClosed = (tell: () => void) => {
    if (!closed) {
      tell();
    }
  };
  socket.on("data", (bytes: Uint8Array) =>
    unlessClosed(() => handlers.data(bytes)),
  );
  socket.on("end", () => unlessClosed(handlers.end));
  socket.on("close", () => unlessClosed(handlers.end));
  socket.on("error", (error) => unlessClosed(() => handlers.error(error)));
  return {
    write(bytes) {
      if (!closed) {
        socket.write(bytes);
      }
    },
    get queued() {
      return socket.writableLength;
    },
    close() {
      closed = true;
      socket.end();
    },
  };
};
