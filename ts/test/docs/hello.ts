// The smallest app, an example of docs/sdk.md and of ../../README.md. It
// is a program of its own: nothing imports it, since it serves itself.
// docs.test.ts checks that the documents show it as it is here.

// #region hello
import { type App, Label, type View, serveOnStdin } from "viewwire";

class Hello implements App<never> {
  update(): void {}

  view(): View<never> {
    return new Label("Hello");
  }
}

await serveOnStdin(new Hello());
// #endregion
