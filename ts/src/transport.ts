// What the library needs of the byte stream between an app and its host.
//
// Sockets are the one thing here that each JavaScript runtime does its own
// way, so there is a file for each: transport-bun.ts and
// transport-node.ts.

import { fstatSync } from "node:fs";

/** What a stream tells whoever opened it. After `end` or `error`, nothing
 * more is told. */
export interface StreamHandlers {
  /** Bytes arrived from the host. They are only valid during the call. */
  data(bytes: Uint8Array): void;
  /** The host closed the stream. */
  end(): void;
  /** The stream failed. */
  error(error: unknown): void;
}

/** A byte stream to a host. */
export interface Stream {
  /** Sends bytes to the host. What the socket does not take at once is
   * kept and sent when it can be, in order. */
  write(bytes: Uint8Array): void;
  /** How many of the bytes written are still kept here, because the host
   * has not read what was sent before them. */
  readonly queued: number;
  /** Closes the stream, after which no handler is called. */
  close(): void;
}

/** Opens a stream. Throws if there is none to open. */
export type Connect = (handlers: StreamHandlers) => Stream;

/** Whether a descriptor of the process is open and a socket. */
export function isSocket(descriptor: number): boolean {
  try {
    return fstatSync(descriptor).isSocket();
  } catch {
    // The descriptor is closed.
    return false;
  }
}

/** What an error calls a descriptor. */
export function nameOf(descriptor: number): string {
  return descriptor === 0 ? "standard input" : `descriptor ${descriptor}`;
}

/**
 * How to open the socket that the process inherited as `descriptor`,
 * such as 0 for standard input, on whichever runtime this is: the one
 * place where the runtimes differ, so that nothing else, in this library
 * or in another, needs a runtime's own modules.
 *
 * The `Connect` it resolves to throws if the descriptor is closed or is
 * not a socket, as standard input is when a program is started from a
 * shell. Only one stream may be opened on a descriptor.
 */
export async function connectDescriptor(descriptor: number): Promise<Connect> {
  // Each runtime's file is loaded only where it runs.
  const transport =
    "Bun" in globalThis
      ? await import("./transport-bun.ts")
      : await import("./transport-node.ts");
  return (handlers) => transport.open(descriptor, handlers);
}
