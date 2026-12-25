// Carrying messages over a byte stream.
//
// A transport such as WebSocket delivers whole messages. A byte stream,
// such as a Unix domain socket between two processes, does not say where
// one message ends, so each message is preceded by its length in bytes as
// a 32-bit little-endian integer.
//
// Nothing here reads or writes: `frame` makes the bytes to write, and a
// `Frames` is given the bytes that were read, in pieces of any size.

/** The longest message a stream carries, in bytes. A longer one cannot be
 * told from a stream that lost its place, so it ends the connection. */
export const MAX_MESSAGE_LENGTH = 16 * 1024 * 1024;

/** The bytes of the length before each message. */
const PREFIX_LENGTH = 4;

/** A message's length says it is longer than `MAX_MESSAGE_LENGTH`. Nothing
 * after it in the stream can be trusted. */
export class MessageTooLong extends Error {
  constructor(readonly length: number) {
    super(
      `a message of ${length} bytes is longer than the ${MAX_MESSAGE_LENGTH} a stream carries`,
    );
    this.name = "MessageTooLong";
  }
}

/** The bytes to write to a stream for one message: its length, then the
 * message. */
export function frame(message: Uint8Array): Uint8Array {
  if (message.length > MAX_MESSAGE_LENGTH) {
    throw new MessageTooLong(message.length);
  }
  const bytes = new Uint8Array(PREFIX_LENGTH + message.length);
  new DataView(bytes.buffer).setUint32(0, message.length, true);
  bytes.set(message, PREFIX_LENGTH);
  return bytes;
}

/**
 * Finds the messages in the bytes read from a stream.
 *
 * Everything from the other end is untrusted: a length is checked before
 * any memory is set aside for its message.
 */
export class Frames {
  /** Bytes read that are not part of a whole message yet, from `start`. */
  private pending: Uint8Array = new Uint8Array(0);
  private start = 0;

  /** Adds bytes that were read from the stream. */
  push(bytes: Uint8Array): void {
    const left = this.pending.length - this.start;
    if (left === 0) {
      // Copied, since the caller may use its buffer again.
      this.pending = bytes.slice();
    } else {
      const joined = new Uint8Array(left + bytes.length);
      joined.set(this.pending.subarray(this.start), 0);
      joined.set(bytes, left);
      this.pending = joined;
    }
    this.start = 0;
  }

  /** How many bytes wait for the rest of their message. */
  get pendingLength(): number {
    return this.pending.length - this.start;
  }

  /** The next whole message, or `undefined` if none has arrived yet.
   * Throws `MessageTooLong` for a length no message may have. */
  nextMessage(): Uint8Array | undefined {
    const left = this.pendingLength;
    if (left < PREFIX_LENGTH) {
      return undefined;
    }
    const view = new DataView(
      this.pending.buffer,
      this.pending.byteOffset + this.start,
    );
    const length = view.getUint32(0, true);
    if (length > MAX_MESSAGE_LENGTH) {
      throw new MessageTooLong(length);
    }
    if (left < PREFIX_LENGTH + length) {
      return undefined;
    }
    const from = this.start + PREFIX_LENGTH;
    this.start = from + length;
    return this.pending.slice(from, from + length);
  }
}
