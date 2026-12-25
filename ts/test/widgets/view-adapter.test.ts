import { expect, test } from "bun:test";
import { LayerId, type PointerEvent, SceneProxy } from "../../src/index.ts";
import { ImperativeAdapter } from "../../src/widgets/app.ts";
import { Button } from "../../src/widgets/button.ts";
import { Label } from "../../src/widgets/label.ts";
import { Sizing } from "../../src/widgets/layout.ts";
import { Row, Spacer } from "../../src/widgets/linear.ts";
import { ViewAdapter } from "../../src/widgets/view-adapter.ts";
import { Display } from "../display.ts";
import { apply } from "../helpers.ts";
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

test("a change of state changes only what differs", () => {
  const harness = model();
  const before = harness.children();
  // Only the label's text is sent.
  expect(harness.send({ kind: "count" })).toBe(1);
  expect(harness.children()).toEqual(before);
  expect(harness.text(harness.child(0))).toBe("1");
});

test("an optional view comes and goes", () => {
  const harness = model();
  const before = harness.children();
  harness.send({ kind: "banner", banner: true });
  const shown = harness.children();
  expect(shown).toHaveLength(6);
  const banner = harness.child(2);
  expect(harness.text(banner)).toBe("banner");
  expect([...shown.slice(0, 2), ...shown.slice(3)]).toEqual(before);

  harness.send({ kind: "banner", banner: false });
  expect(harness.children()).toEqual(before);
  expect(harness.widgets.exists(banner)).toBe(false);
  expect(harness.widgets.length).toBe(6);
});

test("a list of views grows and shrinks", () => {
  const harness = model();
  const row = harness.child(2);
  harness.send({ kind: "rows", rows: ["a", "b", "c"] });
  const three = harness.children(row);
  expect(three).toHaveLength(3);
  expect(harness.text(harness.child(2, row))).toBe("c");

  harness.send({ kind: "rows", rows: ["x"] });
  expect(harness.children(row)).toEqual(three.slice(0, 1));
  expect(harness.text(harness.child(0, row))).toBe("x");
  expect(three.map((id) => harness.widgets.exists(id))).toEqual([
    true,
    false,
    false,
  ]);

  harness.send({ kind: "rows", rows: [] });
  expect(harness.children(row)).toEqual([]);
  expect(harness.widgets.length).toBe(6);
});

test("a view of another type replaces the widget", () => {
  const harness = model();
  const before = harness.children();
  const spacer = harness.child(3);
  harness.send({ kind: "text", text: true });
  const after = harness.children();
  expect(harness.widgets.exists(spacer)).toBe(false);
  expect(harness.text(harness.child(3))).toBe("text");
  expect(after.slice(0, 3)).toEqual(before.slice(0, 3));
  expect(after[4]).toBe(before[4]);
  expect(harness.widgets.length).toBe(6);

  // The same type again keeps the widget.
  expect(harness.send({ kind: "text", text: true })).toBe(0);
  expect(harness.children()).toEqual(after);
});

test("sizing and style follow the view", () => {
  const harness = model();
  const row = harness.child(2);
  expect(harness.widgets.sizing(row)).toEqual(Sizing.FIT);
  expect(harness.widgets.frame(row).width).toBe(0);
  // The background color, and the frame of the row, now as wide as the
  // column.
  expect(harness.send({ kind: "wide", wide: true })).toBe(2);
  expect(harness.widgets.sizing(row)).toEqual({ width: "fill", height: "fit" });
  const width = harness.widgets.frame(row).width;
  expect(width).toBeGreaterThan(0);
  expect(width).toBe(harness.widgets.frame(harness.root).width);
});

test("a tap reaches update and the view follows", () => {
  const ui = new SceneProxy();
  const app = new ImperativeAdapter(new ViewAdapter(new Model()));
  app.start(ui);
  const display = new Display();
  apply(ui, display);
  const { widgets } = app;
  const [label, button] = widgets.children(widgets.root ?? (0 as never));
  if (label === undefined || button === undefined) {
    throw new Error("the column has children");
  }
  const frame = widgets.frameInViewport(button);
  const [x, y] = [frame.x + frame.width / 2, frame.y + frame.height / 2];
  for (const phase of ["down", "up"] as const) {
    const layer = LayerId.fromWire(display.hitTest(x, y, 0));
    const event: PointerEvent = { phase, pointerId: 1, x, y, layer };
    app.pointer(ui, event);
  }
  expect(app.app.app.count).toBe(1);
  expect(widgets.widget(widgets.cast(Label, label)).text).toBe("1");
  apply(ui, display);
  expect(display.texts(0)).toEqual(["1", "+", "end"]);
});
