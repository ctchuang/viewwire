// Runs the examples of docs/sdk.md that are apps, on the display's real
// scene, and builds its fragments, so that the document shows nothing
// the display would reject.

import { expect, test } from "bun:test";
import { type App, type View } from "viewwire";
import { Bench } from "viewwire/testing";
import { Log, Quote, Saver, Stopwatch, fragments } from "./sdk.ts";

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

test("the notice of a save goes when its timer is due", () => {
  const bench = new Bench(new Saver());
  expect(bench.texts()).toEqual(["Save"]);
  bench.tapText("Save");
  expect(bench.texts()).toEqual(["Save", "Saved"]);
  bench.expire();
  expect(bench.texts()).toEqual(["Save"]);
});

test("the stopwatch counts its ticks", () => {
  const bench = new Bench(new Stopwatch());
  expect(bench.tickInterval()).toBe(1000);
  bench.tick();
  bench.tick();
  expect(bench.texts()).toEqual(["2 s"]);
});

test("a quote that was loaded is shown without a tick", async () => {
  const bench = new Bench(new Quote(() => Promise.resolve("Less is more")));
  bench.tapText("Another");
  expect(bench.texts()).not.toContain("Less is more");
  await Promise.resolve();
  expect(bench.texts()).toContain("Less is more");
});

test("the log scrolls, and glides back to the top", () => {
  const bench = new Bench(new Log(), 400, 300);
  const top = () => bench.rectOf("Line 0")[1];
  const start = top();
  bench.drag([200, 250], [200, 100]);
  expect(top()).toBe(start - 150);
  bench.tapText("Top");
  bench.now += 1000;
  expect(top()).toBe(start);
});
