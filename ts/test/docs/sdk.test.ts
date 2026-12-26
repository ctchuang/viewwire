// Runs the examples of docs/sdk.md that are apps, on the display's real
// scene, and builds its fragments, so that the document shows nothing
// the display would reject.

import { expect, test } from "bun:test";
import { type App, type View } from "viewwire";
import { Bench } from "viewwire/testing";
import { fragments } from "./sdk.ts";

/** An app that shows one view, which sends it nothing it handles. */
function showing<Msg>(view: () => View<Msg>): App<Msg> {
  return { update() {}, view };
}

test("the fragments about views are drawn", () => {
  const tasks = [
    { id: 1, title: "Write" },
    { id: 2, title: "Check" },
  ];
  const texts = new Bench(showing(() => fragments(tasks))).texts();
  for (const text of ["Tasks", "2 tasks", "Clear", "Write", "A whole row"]) {
    expect(texts).toContain(text);
  }
  expect(texts).not.toContain("Nothing to do");
  expect(new Bench(showing(() => fragments([]))).texts()).toContain(
    "Nothing to do",
  );
});
