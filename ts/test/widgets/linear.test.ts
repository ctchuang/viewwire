import { expect, test } from "bun:test";
import { type Rect, rect } from "../../src/index.ts";
import { Insets, Sizing } from "../../src/widgets/layout.ts";
import { Column, Row } from "../../src/widgets/linear.ts";
import { Stack } from "../../src/widgets/stack.ts";
import type { WidgetId, WidgetRef } from "../../src/widgets/widget.ts";
import { Harness } from "./harness.ts";

/** A root stack that puts its child at the top left. */
class LineHarness extends Harness {
  readonly root = this.add(
    new Stack({ horizontal: "start", vertical: "start" }),
  );

  constructor() {
    super();
    this.widgets.setRoot(this.ui, this.root);
  }

  /** Puts `line` in the root, holding a box of each size. */
  line<T extends Row | Column>(
    line: T,
    boxes: readonly (readonly [number, number])[],
  ): [WidgetRef<T>, WidgetId[]] {
    const id = this.add(line);
    const children = boxes.map((box) => {
      const child = this.add(new Stack());
      this.widgets.setSizing(child, Sizing.fixed(...box));
      return child;
    });
    this.setChildren(id, children);
    this.setChildren(this.root, [id]);
    return [id, children];
  }

  frames(ids: WidgetId[]): Rect[] {
    return ids.map((id) => this.widgets.frame(id));
  }
}

test("a row lines children up with gaps, centered across", () => {
  const harness = new LineHarness();
  const [row, children] = harness.line(new Row({ gap: 10 }), [
    [30, 20],
    [50, 40],
  ]);
  harness.sync();
  expect(harness.widgets.frame(row)).toEqual(rect(0, 0, 90, 40));
  const frames = [rect(0, 10, 30, 20), rect(40, 0, 50, 40)];
  expect(harness.frames(children)).toEqual(frames);
});

test("a column lines children up from the top", () => {
  const harness = new LineHarness();
  const column = new Column({ gap: 5, padding: Insets.all(10) });
  const [id, children] = harness.line(column, [
    [30, 20],
    [50, 40],
  ]);
  harness.sync();
  expect(harness.widgets.frame(id)).toEqual(rect(0, 0, 70, 85));
  const frames = [rect(20, 10, 30, 20), rect(10, 35, 50, 40)];
  expect(harness.frames(children)).toEqual(frames);
});
