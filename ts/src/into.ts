// What can be run as an app of layers.

import type { SceneGraphApp } from "./app.ts";
import { ImperativeAdapter } from "./widgets/app.ts";
import { type App, ViewAdapter } from "./widgets/view-adapter.ts";

/** What a `Session` can run, and so what `serve` and `serveOnStdin`
 * take: an `App` made of views, whatever its messages are, an
 * `ImperativeAdapter` running an `ImperativeApp`, or any other
 * `SceneGraphApp`. */
export type IntoSceneGraphApp = SceneGraphApp | App<unknown>;

/** The app, with the adapters that run it as a `SceneGraphApp`: an app
 * made of views is one that has no `start`. */
export function intoSceneGraphApp(app: IntoSceneGraphApp): SceneGraphApp {
  return "start" in app ? app : new ImperativeAdapter(new ViewAdapter(app));
}
