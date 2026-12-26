// A tiny app for the test of `App.connect`: it shows "waiting", and
// then what a timer of its own, which stands for a connection, sends it.

import { type App, Label, type View, serveOnStdin } from "../../src/index.ts";

class Listener implements App<string> {
  private heard = "waiting";

  connect(send: (message: string) => void): void {
    setTimeout(() => send("heard"), 50);
  }

  update(message: string): void {
    this.heard = message;
  }

  view(): View<string> {
    return new Label(this.heard);
  }
}

await serveOnStdin(new Listener());
