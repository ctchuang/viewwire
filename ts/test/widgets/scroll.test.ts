import { expect, test } from "bun:test";
import { LayerId, type PointerPhase, hex } from "../../src/index.ts";
import { Button } from "../../src/widgets/button.ts";
import { Sizing } from "../../src/widgets/layout.ts";
import { Column } from "../../src/widgets/linear.ts";
import { ScrollView } from "../../src/widgets/scroll.ts";
import { Stack } from "../../src/widgets/stack.ts";
import type { WidgetId, WidgetRef } from "../../src/widgets/widget.ts";
import { Gestures, type Point } from "./gestures.ts";

const STYLE = {
  background: hex(0x333333),
  pressedBackground: hex(0x222222),
  text: hex(0xffffff),
};

/** A view 200 high at the top left of the viewport, showing ten buttons
 * 50 high, numbered from 0, that send their numbers: it scrolls by
 * 300. */
class Harness extends Gestures<number> {
  readonly view: WidgetRef<ScrollView>;
  readonly buttons: WidgetId[];

  constructor() {
    super();
    const { ui, widgets } = this;
    this.view = widgets.add(ui, new ScrollView("vertical"));
    widgets.setSizing(this.view, Sizing.fixed(100, 200));
    const column = widgets.add(ui, new Column());
    this.buttons = Array.from({ length: 10 }, (_, index) => {
      const button = new Button(String(index), STYLE, { onTap: index });
      const id = widgets.add(ui, button);
      widgets.setSizing(id, Sizing.fixed(100, 50));
      return id;
    });
    widgets.setChildren(ui, column, this.buttons);
    widgets.setChildren(ui, this.view, [column]);
    const corner = { horizontal: "start", vertical: "start" } as const;
    const root = widgets.add(ui, new Stack(corner));
    widgets.setChildren(ui, root, [this.view]);
    widgets.setRoot(ui, root);
    this.sync();
  }

  /** Reports a pointer event at `now` as the display does: to its scene,
   * then to the widgets, then the gesture values that changed. */
  pointer(phase: PointerPhase, at: Point, now: number): number[] {
    const event = this.event(phase, at, now);
    this.displayPointer(phase, at, now);
    const messages = this.widgets.pointer(this.ui, event);
    messages.push(...this.gestures());
    this.sync(now);
    return messages;
  }

  get offset(): number {
    return this.widgets.widget(this.view).offset;
  }

  get range(): number {
    return this.widgets.widget(this.view).range;
  }

  /** The number of the button the display finds at (50, `y`) at `now`. */
  buttonAt(y: number, now: number): number | undefined {
    const layer = LayerId.fromWire(this.display.hitTest(50, y, now));
    const within = (button: WidgetId) =>
      layer !== undefined &&
      this.ui.isWithin(layer, this.widgets.layer(button));
    const found = this.buttons.findIndex(within);
    return found < 0 ? undefined : found;
  }
}

test("its range is the content beyond the view", () => {
  const harness = new Harness();
  expect(harness.range).toBe(300);
  expect(harness.buttonAt(25, 0)).toBe(0);
  // The content below the view is clipped away.
  expect(harness.buttonAt(225, 0)).toBeUndefined();
});

test("a scroll view has one child", () => {
  const harness = new Harness();
  const { ui, widgets } = harness;
  const [first, second] = [new Stack(), new Stack()].map((stack) =>
    widgets.add(ui, stack),
  );
  widgets.setChildren(ui, harness.view, [first!, second!]);
  expect(() => harness.sync()).toThrow("a scroll view has one child");
  // With none, it is as small as its sizing allows, and scrolls nothing.
  widgets.setChildren(ui, harness.view, []);
  harness.sync();
  expect(widgets.frame(harness.view).height).toBe(200);
});

test("the wheel scrolls", () => {
  const harness = new Harness();
  const layer = harness.display.hitTest(50, 75, 0);
  expect(harness.display.wheel(layer, 0, 120, 0)).toBe(true);
  harness.gestures();
  expect(harness.offset).toBeCloseTo(120, 3);
});

test("a drag scrolls the content on the display", () => {
  const harness = new Harness();
  harness.pointer("down", [50, 150], 0);
  harness.pointer("move", [50, 50], 10);
  // The display has moved the content: button 2 is under y = 25 now.
  expect(harness.buttonAt(25, 10)).toBe(2);
  // Held still, then released: no momentum, and no button was tapped.
  expect(harness.pointer("up", [50, 50], 500)).toEqual([]);
  expect(harness.offset).toBeCloseTo(100, 3);
});

test("a fling coasts and the app hears where it stops", () => {
  const harness = new Harness();
  harness.pointer("down", [50, 150], 0);
  harness.pointer("move", [50, 130], 10);
  harness.pointer("move", [50, 110], 20);
  harness.pointer("up", [50, 110], 20);
  // 2 logical pixels per millisecond carry it to the end.
  expect(harness.offset).toBe(300);
  // Where it was released, 40 down, it starts.
  expect(harness.buttonAt(25, 20)).toBe(1);
  expect(harness.buttonAt(25, 5000)).toBe(6);
});

test("a tap still reaches a button", () => {
  const harness = new Harness();
  harness.pointer("down", [50, 75], 0);
  harness.pointer("move", [50, 77], 10);
  expect(harness.pointer("up", [50, 77], 20)).toEqual([1]);
});

test("a value measured before the content changed keeps the offset", () => {
  const harness = new Harness();
  const { ui, widgets, display } = harness;
  harness.pointer("down", [50, 150], 0);
  harness.pointer("move", [50, 50], 10);
  harness.pointer("up", [50, 50], 500);
  expect(harness.offset).toBeCloseTo(100, 3);

  // The display reports a value with the length of the track it is
  // measured along, which is the range.
  display.wheel(display.hitTest(50, 25, 600), 0, 30, 600);
  const last = display.takeGestureEvents().at(-1);
  if (!last) {
    throw new Error("the wheel moved the value");
  }
  expect(last.span).toBe(300);
  expect(last.value * last.span).toBeCloseTo(130, 3);

  // Meanwhile the last button goes, which leaves 250 to scroll. The
  // event, which measures the old range, still means 130 pixels.
  for (const button of harness.buttons.splice(9)) {
    widgets.remove(ui, button);
  }
  harness.sync(600);
  expect(harness.range).toBe(250);
  const layer = widgets.layer(harness.view);
  widgets.gesture(ui, { ...last, phase: "ended", layer });
  expect(harness.offset).toBeCloseTo(130, 3);
});

test("content dragged beyond its start stretches and springs back", () => {
  const harness = new Harness();
  // Dragged 100 down at the top, the content follows by about 43: the
  // first button no longer reaches the top of the view.
  harness.pointer("down", [50, 50], 0);
  harness.pointer("move", [50, 100], 10);
  harness.pointer("move", [50, 150], 20);
  expect(harness.buttonAt(40, 20)).toBeUndefined();
  expect(harness.buttonAt(45, 20)).toBe(0);
  // For the app, it is still at the start.
  expect(harness.offset).toBe(0);

  // Released after holding still, it returns, and nothing was tapped.
  harness.pointer("move", [50, 150], 300);
  expect(harness.pointer("up", [50, 150], 400)).toEqual([]);
  expect(harness.buttonAt(40, 400)).toBeUndefined();
  expect(harness.buttonAt(1, 3000)).toBe(0);
  expect(harness.offset).toBe(0);
});

test("the app can scroll the content", () => {
  const harness = new Harness();
  harness.widgets.get(harness.ui, harness.view).scrollTo(1000);
  harness.sync();
  expect(harness.offset).toBe(300);
  expect(harness.buttonAt(25, 0)).toBe(6);
});

test("the app can let the content glide", () => {
  const harness = new Harness();
  const view = () => harness.widgets.get(harness.ui, harness.view);
  view().glideTo(200, { durationMs: 1000, delayMs: 50 });
  harness.sync();
  expect(harness.offset).toBe(200);
  // Halfway there, the third button is at the top; then the fifth.
  expect(harness.buttonAt(25, 500)).toBe(2);
  expect(harness.buttonAt(25, 1000)).toBe(4);

  // A later scroll is at once again.
  view().scrollTo(0);
  harness.sync(2000);
  expect(harness.buttonAt(25, 2000)).toBe(0);
});

test("reconciling keeps the offset unless the axis changes", () => {
  const harness = new Harness();
  harness.pointer("down", [50, 150], 0);
  harness.pointer("move", [50, 50], 10);
  harness.pointer("up", [50, 50], 500);
  const { offset } = harness;
  expect(offset).toBeCloseTo(100, 3);

  const view = () => harness.widgets.get(harness.ui, harness.view);
  const vertical = new ScrollView("vertical");
  vertical.reconcileWidget(new ScrollView("vertical"), view());
  harness.sync(600);
  expect(harness.offset).toBe(offset);
  expect(harness.buttonAt(25, 600)).toBe(2);

  new ScrollView("horizontal").reconcileWidget(vertical, view());
  harness.sync(700);
  expect(harness.offset).toBe(0);
  // The content no longer scrolls along its length.
  expect(harness.range).toBe(0);
  expect(harness.buttonAt(25, 700)).toBe(0);
});

test("the offset is computed in single precision", () => {
  const harness = new Harness();
  const { ui, widgets, view } = harness;
  const layer = widgets.layer(view);
  // Seven tenths as the protocol carries it, of the 300 it scrolls by.
  const value = Math.fround(0.7);
  expect(value * 300).not.toBe(210);
  widgets.gesture(ui, { phase: "changed", layer, value, span: 300 });
  expect(harness.offset).toBe(210);
});
