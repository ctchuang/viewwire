import { expect, test } from "bun:test";
import {
  Frames,
  MAX_MESSAGE_LENGTH,
  MessageTooLong,
  frame,
} from "../src/stream.ts";

const bytes = (text: string) => new TextEncoder().encode(text);

function join(...parts: Uint8Array[]): Uint8Array {
  const out = new Uint8Array(parts.reduce((sum, part) => sum + part.length, 0));
  let at = 0;
  for (const part of parts) {
    out.set(part, at);
    at += part.length;
  }
  return out;
}

test("a message is preceded by its length", () => {
  expect([...frame(bytes("abc"))]).toEqual([3, 0, 0, 0, 97, 98, 99]);
  expect([...frame(bytes(""))]).toEqual([0, 0, 0, 0]);
});

test("messages are found however the bytes arrive", () => {
  const stream = join(
    frame(bytes("first")),
    frame(bytes("")),
    frame(bytes("third")),
  );

  // All at once.
  let frames = new Frames();
  frames.push(stream);
  expect(frames.nextMessage()).toEqual(bytes("first"));
  expect(frames.nextMessage()).toEqual(bytes(""));
  expect(frames.nextMessage()).toEqual(bytes("third"));
  expect(frames.nextMessage()).toBeUndefined();

  // A byte at a time.
  frames = new Frames();
  const found: Uint8Array[] = [];
  for (const byte of stream) {
    frames.push(Uint8Array.of(byte));
    for (
      let message = frames.nextMessage();
      message;
      message = frames.nextMessage()
    ) {
      found.push(message);
    }
  }
  expect(found).toEqual([bytes("first"), bytes(""), bytes("third")]);
});

test("a message that is too long is refused", () => {
  const tooLong = new Uint8Array(MAX_MESSAGE_LENGTH + 1);
  expect(() => frame(tooLong)).toThrow(MessageTooLong);
  expect(frame(tooLong.subarray(1)).length).toBe(MAX_MESSAGE_LENGTH + 4);

  // The length alone is refused, before its message arrives.
  const frames = new Frames();
  const length = new Uint8Array(4);
  new DataView(length.buffer).setUint32(0, MAX_MESSAGE_LENGTH + 1, true);
  frames.push(length);
  expect(() => frames.nextMessage()).toThrow(MessageTooLong);
});

test("what waits for the rest of its message is counted", () => {
  const frames = new Frames();
  frames.push(frame(bytes("abc")).subarray(0, 5));
  expect(frames.nextMessage()).toBeUndefined();
  expect(frames.pendingLength).toBe(5);
});
