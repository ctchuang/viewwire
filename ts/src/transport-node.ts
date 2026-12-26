// A descriptor of the process as a socket, on Node: `node:net` makes a
// socket of the descriptor, and keeps what the host has not taken yet.
// Nothing else in the process may use the descriptor: with standard
// input, not `process.stdin`, which would read from it too.

import { Socket } from "node:net";
import {
  type Stream,
  type StreamHandlers,
  isSocket,
  nameOf,
} from "./transport.ts";

/** Opens the socket that is descriptor `descriptor` of the process, as
 * transport.ts says of `connectDescriptor`. */
export function open(descriptor: number, handlers: StreamHandlers): Stream {
  if (!isSocket(descriptor)) {
    throw new Error(`${nameOf(descriptor)} is not a socket`);
  }
  const socket = new Socket({
    fd: descriptor,
    readable: true,
    writable: true,
  });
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
}
