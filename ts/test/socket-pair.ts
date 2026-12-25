// A connected pair of Unix domain sockets, for tests that start an app as
// a host does: with one of the two as its standard input. No runtime
// makes such a pair, so this asks the C library, through Bun.

import { FFIType, dlopen, ptr } from "bun:ffi";

const AF_UNIX = 1;
const SOCK_STREAM = 1;

const libc = dlopen(
  process.platform === "darwin" ? "libSystem.dylib" : "libc.so.6",
  {
    socketpair: {
      args: [FFIType.i32, FFIType.i32, FFIType.i32, FFIType.ptr],
      returns: FFIType.i32,
    },
    close: { args: [FFIType.i32], returns: FFIType.i32 },
  },
);

/** The descriptors of a new connected pair of sockets. */
export function socketPair(): [number, number] {
  const descriptors = new Int32Array(2);
  if (
    libc.symbols.socketpair(AF_UNIX, SOCK_STREAM, 0, ptr(descriptors)) !== 0
  ) {
    throw new Error("socketpair failed");
  }
  return [descriptors[0] as number, descriptors[1] as number];
}

/** Closes a descriptor that nothing else in this process has taken. */
export function closeDescriptor(descriptor: number): void {
  libc.symbols.close(descriptor);
}
