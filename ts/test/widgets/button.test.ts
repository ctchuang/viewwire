import { expect, test } from "bun:test";
import {
  LayerId,
  type PointerEvent,
  type PointerPhase,
  SceneProxy,
  hex,
  rect,
} from "../../src/index.ts";
import { Button, type ButtonStyle } from "../../src/widgets/button.ts";
import { Stack } from "../../src/widgets/stack.ts";
import { Widgets } from "../../src/widgets/tree.ts";
import { Display } from "../display.ts";
import { apply } from "../helpers.ts";

const STYLE: ButtonStyle = {
  background: hex(0x333333),
  pressedBackground: hex(0x666666),
  text: hex(0xffffff),
};

/** A button that sends 7, centered in the viewport. */
class Harness {
  readonly ui = new SceneProxy();
  readonly display = new Display();
  readonly widgets = new Widgets<number>();
  readonly button = this.widgets.add(
    this.ui,
    new Button("7", STYLE, { onTap: 7 }),
  );
  private now = 0;

  constructor() {
    const root = this.widgets.add(this.ui, new Stack());
    this.widgets.setChildren(this.ui, root, [this.button]);
    this.widgets.setRoot(this.ui, root);
    this.sync();
  }

  /** Lays out, applies the changes, and lets a second pass. */
  sync(): void {
    this.widgets.layout(this.ui);
    apply(this.ui, this.display, this.now);
    this.now += 1000;
  }

  pointer(phase: PointerPhase, pointerId: number, at: Point): number[] {
    const [x, y] = at;
    const hit = this.display.hitTest(x, y, this.now);
    const layer = LayerId.fromWire(hit);
    const event: PointerEvent = { phase, pointerId, x, y, layer };
    // The display reports each event to its scene too, which shows
    // looks.
    this.display.pointer(phase, pointerId, hit, x, y, this.now);
    const messages = this.widgets.pointer(this.ui, event);
    this.sync();
    return messages;
  }

  /** The red of the button's background, which tells the test colors
   * apart. */
  background(): number | undefined {
    const drawn = this.display.draw(this.now);
    return drawn.find((command) => command.kind === "fill")?.color?.[0];
  }

  isPressed(): boolean {
    return this.widgets.widget(this.button).isPressed;
  }
}

type Point = readonly [x: number, y: number];
const CENTER: Point = [400, 300];
const OUTSIDE: Point = [10, 10];

test("a button fits its text and padding", () => {
  const harness = new Harness();
  // A character of an estimated 9 by 20, and padding of 16 by 8.
  const frame = harness.widgets.frame(harness.button);
  expect(frame).toEqual(rect(379.5, 282, 41, 36));
});

test("a tap sends the message and shows the press", () => {
  const harness = new Harness();
  expect(harness.pointer("down", 1, CENTER)).toEqual([]);
  expect(harness.isPressed()).toBe(true);
  expect(harness.background()).toBeCloseTo(STYLE.pressedBackground.red, 6);
  expect(harness.pointer("up", 1, CENTER)).toEqual([7]);
  expect(harness.isPressed()).toBe(false);
  expect(harness.background()).toBeCloseTo(STYLE.background.red, 6);
});

test("a release elsewhere or a cancellation sends nothing", () => {
  const harness = new Harness();
  harness.pointer("down", 1, CENTER);
  expect(harness.pointer("up", 1, OUTSIDE)).toEqual([]);
  expect(harness.isPressed()).toBe(false);
  harness.pointer("down", 1, CENTER);
  expect(harness.pointer("cancel", 1, CENTER)).toEqual([]);
  expect(harness.background()).toBeCloseTo(STYLE.background.red, 6);
});

test("a second pointer does not tap a pressed button", () => {
  const harness = new Harness();
  harness.pointer("down", 1, CENTER);
  harness.pointer("down", 2, CENTER);
  expect(harness.pointer("up", 2, CENTER)).toEqual([]);
  expect(harness.isPressed()).toBe(true);
  expect(harness.pointer("up", 1, CENTER)).toEqual([7]);
});

test("a button sends only messages its app takes", () => {
  const ui = new SceneProxy();
  const widgets = new Widgets<number>();
  // @ts-expect-error: this button would send a string.
  widgets.add(ui, new Button("7", STYLE, { onTap: "seven" }));
  // A message may be `undefined`, which is not the same as none.
  const silent = new Button<undefined>("7", STYLE);
  const nothing = new Button("7", STYLE, { onTap: undefined });
  expect([silent.onTap, nothing.onTap]).toEqual([[], [undefined]]);
});
