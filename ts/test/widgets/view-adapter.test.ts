import { expect, test } from "bun:test";
import { Button } from "../../src/widgets/button.ts";
import { Row, Spacer } from "../../src/widgets/linear.ts";
import { Harness, Model, type Msg } from "./model.ts";

const model = () => new Harness<Msg, Model>(new Model());

test("a view builds its widgets", () => {
  const harness = model();
  const children = harness.children();
  // The count, the button, the row, the spacer, and the end.
  expect(children).toHaveLength(5);
  expect(harness.text(harness.child(0))).toBe("0");
  expect(harness.text(harness.child(4))).toBe("end");
  expect(harness.widgets.length).toBe(6);
  harness.widgets.cast(Button, harness.child(1));
  harness.widgets.cast(Row, harness.child(2));
  harness.widgets.cast(Spacer, harness.child(3));
});

test("the same view changes nothing", () => {
  expect(model().send({ kind: "nothing" })).toBe(0);
});
