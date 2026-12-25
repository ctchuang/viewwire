import { expect, test } from "bun:test";
import {
  type App,
  Button,
  Column,
  Label,
  type View,
  element,
  hex,
} from "../src/index.ts";
import { Bench } from "./bench.ts";

const STYLE = {
  background: hex(0x333333),
  pressedBackground: hex(0x666666),
  text: hex(0xffffff),
};

class Counter implements App<"more"> {
  private count = 0;

  update(): void {
    this.count += 1;
  }

  view(): View<"more"> {
    return element(new Column({ gap: 8 }), {
      children: [
        new Label(String(this.count)),
        new Button("More", STYLE, { onTap: "more" }),
      ],
    });
  }
}

test("a bench taps what the display draws", () => {
  const bench = new Bench(new Counter(), 400, 300);
  expect(bench.texts()).toEqual(["0", "More"]);
  bench.tapText("More");
  bench.tapText("More");
  expect(bench.texts()).toEqual(["2", "More"]);
  expect(() => bench.rectOf("Less")).toThrow('"Less" is not drawn');
  const [x, y, width, height] = bench.rectOf("More");
  expect(x >= 0 && y >= 0 && x + width <= 400 && y + height <= 300).toBe(true);
});
