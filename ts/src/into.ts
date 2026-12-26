// What can be run as an app of layers.

import type { SceneGraphApp } from "./app.ts";
import { ImperativeAdapter } from "./widgets/app.ts";
import { type App, ViewAdapter } from "./widgets/view-adapter.ts";

/** What a `Session` can run, and so what `serve` and `serveOnStdin`
 * take: an `App` made of views, whatever its messages are, an
 * `ImperativeAdapter` running an `ImperativeApp`, or any other
 * `SceneGraphApp`. */
export type IntoSceneGraphApp = SceneGraphApp | App<unknown>;

/** Whether `app` has a method called `name`. */
function has(app: object, name: string): boolean {
  return typeof (app as Record<string, unknown>)[name] === "function";
}

/**
 * The app, with the adapters that run it as a `SceneGraphApp`.
 *
 * An app made of views is one with a `view` and an `update`, and an app
 * of layers one with a `start`. An `ImperativeApp` has a `start` and an
 * `update`, and must come in an `ImperativeAdapter`.
 *
 * Throws if `app` could be more than one of these, or is none: no object
 * is run as a kind of app it may not be.
 */
export function intoSceneGraphApp(app: IntoSceneGraphApp): SceneGraphApp {
  if (app instanceof ImperativeAdapter) {
    return app;
  }
  const [view, update, start] = ["view", "update", "start"].map((name) =>
    has(app, name),
  );
  if (view && update && start) {
    throw new Error(
      "an app with `view`, `update`, and `start` is ambiguous: " +
        "an app made of views has no method called `start`, " +
        "and an app of layers none called `view`",
    );
  }
  if (view && update) {
    return new ImperativeAdapter(new ViewAdapter(app as App<unknown>));
  }
  if (start && update) {
    throw new Error(
      "an app with `start` and `update` but no `view` may be an " +
        "ImperativeApp: wrap it in `new ImperativeAdapter(app)`; " +
        "an app of layers has no method called `update`",
    );
  }
  if (start) {
    return app as SceneGraphApp;
  }
  throw new Error(
    "an app has `view` and `update`, as an `App` made of views, " +
      "or `start`, as a `SceneGraphApp`",
  );
}
