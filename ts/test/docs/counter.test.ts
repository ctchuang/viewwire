// The test of the counter, an example of docs/sdk.md, and a test that
// runs. docs.test.ts checks that the document shows it as it is here.

// #region counter-test
import { expect, test } from "bun:test";
import { Bench } from "viewwire/testing";
import { Counter } from "./counter.ts";

test("the counter counts taps, and resets", () => {
  const bench = new Bench(new Counter());
  expect(bench.texts()).toEqual(["0", "+1", "+10"]);

  bench.tapText("+10");
  bench.tapText("+1");
  expect(bench.texts()).toEqual(["11", "+1", "+10", "Reset"]);

  bench.tapText("Reset");
  expect(bench.texts()[0]).toBe("0");
});

test("the count is drawn above the buttons, in the middle", () => {
  const bench = new Bench(new Counter(), 400, 300);
  const [x, y, width] = bench.rectOf("0");
  expect(x + width / 2).toBe(200);
  expect(y).toBeLessThan(bench.rectOf("+1")[1]);
});
// #endregion
