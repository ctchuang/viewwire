import { expect, test } from "bun:test";
import { type Rect, rect } from "../../src/index.ts";
import { Insets, Sizing } from "../../src/widgets/layout.ts";
import { Column, Row, Spacer } from "../../src/widgets/linear.ts";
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

  /** Puts `line` in the root, holding a box of each size, or a spacer
   * for `undefined`. */
  line<T extends Row | Column>(
    line: T,
    boxes: readonly (readonly [number, number] | undefined)[],
  ): [WidgetRef<T>, WidgetId[]] {
    const id = this.add(line);
    const children = boxes.map((box) => {
      if (!box) {
        return this.add(new Spacer());
      }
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

test("a filling child takes the space left over", () => {
  const harness = new LineHarness();
  const [row, children] = harness.line(new Row({ gap: 10 }), [
    [100, 20],
    [0, 20],
  ]);
  const [, second] = children;
  harness.widgets.setSizing(second!, { width: "fill", height: 20 });
  harness.sync();
  expect(harness.widgets.frame(row)).toEqual(rect(0, 0, 800, 20));
  expect(harness.widgets.frame(second!)).toEqual(rect(110, 0, 690, 20));
});

test("spacers push neighbors apart and share the space", () => {
  const harness = new LineHarness();
  const box = [50, 30] as const;
  const [row, children] = harness.line(new Row(), [
    box,
    undefined,
    box,
    undefined,
  ]);
  harness.sync();
  // The spacers do not make the row taller.
  expect(harness.widgets.frame(row)).toEqual(rect(0, 0, 800, 30));
  expect(harness.frames(children)).toEqual([
    rect(0, 0, 50, 30),
    rect(50, 15, 350, 0),
    rect(400, 0, 50, 30),
    rect(450, 15, 350, 0),
  ]);
});

test("children align within a line that fills", () => {
  const harness = new LineHarness();
  const line = new Row({ horizontal: "end", vertical: "end" });
  const [row, children] = harness.line(line, [
    [30, 20],
    [50, 40],
  ]);
  harness.widgets.setSizing(row, Sizing.FILL);
  harness.sync();
  const atTheEnd = [rect(720, 580, 30, 20), rect(750, 560, 50, 40)];
  expect(harness.frames(children)).toEqual(atTheEnd);
  harness.widgets.get(harness.ui, row).setAlign("center", "start");
  harness.widgets.get(harness.ui, row).setGap(20);
  harness.sync();
  const centered = [rect(350, 0, 30, 20), rect(400, 0, 50, 40)];
  expect(harness.frames(children)).toEqual(centered);
});
