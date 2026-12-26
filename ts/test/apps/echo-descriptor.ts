// A tiny program for the test of `connectDescriptor`: it sends back what
// arrives on its descriptor 3, and ends when the other end closes it.

import { connectDescriptor } from "../../src/index.ts";

const connect = await connectDescriptor(3);
await new Promise<void>((resolve, reject) => {
  const stream = connect({
    // Copied, since the bytes are only valid during the call.
    data: (bytes) => stream.write(bytes.slice()),
    end: resolve,
    error: reject,
  });
});
console.log("the other end closed the stream");
