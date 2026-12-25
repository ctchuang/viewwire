// A tiny app for the test of `serveOnStdin`: it shows a root the size of
// its viewport, and replaces it on every tick.

import { type SceneGraphApp, rect, serveOnStdin } from "../../src/index.ts";

const blinker: SceneGraphApp = {
  start(ui) {
    const [width, height] = ui.viewport;
    ui.setRoot(ui.createLayer({ frame: rect(0, 0, width, height) }));
  },
  tickInterval: () => 5,
  tick(ui) {
    this.start(ui);
  },
};

await serveOnStdin(blinker);
// Standard output stays free for logs.
console.log("the host closed the stream");
