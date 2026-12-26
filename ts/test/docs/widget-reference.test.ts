// Draws the examples of docs/widget-reference.md on the display's real
// scene, so that the document shows nothing the display would reject.

import { expect, test } from "bun:test";
import {
  type App,
  Column,
  Commands,
  ImperativeAdapter,
  ScrollId,
  Sizing,
  type View,
  element,
} from "viewwire";
import { Bench } from "viewwire/testing";
import * as examples from "./widget-reference.ts";

type Msg = examples.Msg;

/** Every example that is a view, in a column. */
function gallery(sent: Msg[]): App<Msg> {
  const id = ScrollId.create();
  const view = (): View<Msg> =>
    element(new Column({ gap: 4 }), {
      sizing: Sizing.FILL,
      children: [
        examples.common(),
        examples.layout([["one", examples.label()]]),
        examples.stack(),
        examples.linear(),
        examples.grid(),
        examples.image(),
        examples.button(),
        examples.slider(0.5),
        examples.toggle(false),
        examples.scroll(id, ["First line", "Second line"], new Commands()),
        examples.particles(false),
        examples.layers(),
      ],
    });
  return { update: (message) => void sent.push(message), view };
}

test("the examples are drawn, and their controls send their messages", () => {
  const sent: Msg[] = [];
  const bench = new Bench(gallery(sent), 400, 1200);
  // The badge has faded in.
  bench.now += 1000;
  const texts = bench.texts();
  for (const text of ["New", "Total", "Caption", "Draft", "Below both"]) {
    expect(texts).toContain(text);
  }
  expect(texts).toContain("First line");
  expect(bench.draw().some((one) => one.kind === "image")).toBe(true);

  bench.tapText("Save");
  expect(sent).toEqual([{ kind: "save" }]);
});

test("a cell's frame is what the example says", () => {
  expect(examples.gridLayout()).toEqual({
    x: 108,
    y: 58,
    width: 100,
    height: 50,
  });
});

test("an app changes a widget through its editor", () => {
  const bench = new Bench(new ImperativeAdapter(new examples.Greeter()));
  expect(bench.texts()).toEqual(["Hello", "Greet"]);
  bench.tapText("Greet");
  expect(bench.texts()).toEqual(["Hello again", "Greet"]);
});
