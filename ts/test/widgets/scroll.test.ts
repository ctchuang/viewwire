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

test("the wheel scrolls", () => {
  const harness = new Harness();
  const layer = harness.display.hitTest(50, 75, 0);
  expect(harness.display.wheel(layer, 0, 120, 0)).toBe(true);
  harness.gestures();
  expect(harness.offset).toBeCloseTo(120, 3);
});
