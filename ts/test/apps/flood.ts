// An app for the tests of `serve` on a real socket: its first UI is a
// message of several megabytes, more than a socket takes at once. It
// does not wait long for a viewport, and gives up on a host that takes
// nothing for 300 ms.

import {
  SERVE_LIMITS,
  type SceneGraphApp,
  rect,
  serve,
} from "../../src/index.ts";
import { open } from "../../src/transport-bun.ts";

/** How many layers the app shows, each with the longest text a layer
 * holds. */
export const LAYERS = 2000;

const IMPATIENT = { viewportTimeoutMs: 100, sendTimeoutMs: 300 };

const flood: SceneGraphApp = {
  start(ui) {
    const content = "x".repeat(4096);
    const frame = rect(0, 0, 10, 10);
    const layers = Array.from({ length: LAYERS }, () =>
      ui.createLayer({ frame, text: { content } }),
    );
    const root = ui.createLayer({ frame });
    ui.setChildren(root, layers);
    ui.setRoot(root);
  },
};

if (import.meta.main) {
  await serve((handlers) => open(0, handlers), flood, {
    ...SERVE_LIMITS,
    ...IMPATIENT,
  });
}
