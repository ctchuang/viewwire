// What the library needs of the byte stream between an app and its host.
//
// Sockets are the one thing here that each JavaScript runtime does its own
// way, so there is a file for each: transport-bun.ts and
// transport-node.ts.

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
