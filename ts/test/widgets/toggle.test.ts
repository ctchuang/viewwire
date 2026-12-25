import { expect, test } from "bun:test";
import { type PointerPhase, hex } from "../../src/index.ts";
import { Stack } from "../../src/widgets/stack.ts";
import { Toggle, type ToggleStyle } from "../../src/widgets/toggle.ts";
import type { WidgetRef } from "../../src/widgets/widget.ts";
import { Gestures, type Point } from "./gestures.ts";

const STYLE: ToggleStyle = {
  off: hex(0x444444),
  on: hex(0x33cc66),
  knob: hex(0xffffff),
};
/** The space around the knob, and how far it moves from off to on. */
const [INSET, TRAVEL] = [2, 20];
/** Where the knob is drawn, and the green of the track, off and on. */
const OFF = [INSET, Math.fround(STYLE.off.green)];
const ON = [INSET + TRAVEL, Math.fround(STYLE.on.green)];

/** A toggle at the top left of the viewport, that sends its state. */
class Harness extends Gestures<boolean> {
  readonly toggle: WidgetRef<Toggle<boolean>>;
  now = 0;

  constructor(on: boolean) {
    super();
    const { ui, widgets } = this;
    const corner = { horizontal: "start", vertical: "start" } as const;
    const root = widgets.add(ui, new Stack(corner));
    const onChange = (on: boolean) => on;
    this.toggle = widgets.add(ui, new Toggle(on, STYLE, { onChange }));
    widgets.setChildren(ui, root, [this.toggle]);
    widgets.setRoot(ui, root);
    this.settle();
  }

  /** Applies the changes, and lets their animations finish. */
  settle(): void {
    this.sync(this.now);
    this.now += 1000;
  }

  tap(at: Point): boolean[] {
    return [...this.pointer("down", at), ...this.pointer("up", at)];
  }

  /** Reports a pointer event as the display does: to its scene, which
   * drags gesture values, then to the widgets, then the gesture values
   * that changed. */
  pointer(phase: PointerPhase, at: Point): boolean[] {
    const event = this.event(phase, at, this.now);
    this.displayPointer(phase, at, this.now);
    const messages = this.widgets.pointer(this.ui, event);
    messages.push(...this.gestures());
    this.settle();
    return messages;
  }

  get isOn(): boolean {
    return this.widgets.widget(this.toggle).isOn;
  }

  /** Where the display draws the knob's left edge, and the green of the
   * track, which tells the colors apart. */
  get drawn(): (number | undefined)[] {
    const drawn = this.display.draw(this.now);
    const fills = drawn.filter(({ kind }) => kind === "fill");
    expect(fills).toHaveLength(2);
    // In single precision, as the display computes.
    return [fills[1]?.rect?.[0], Math.fround(fills[0]?.color?.[1] ?? NaN)];
  }
}

test("a tap flips the toggle", () => {
  const harness = new Harness(false);
  expect(harness.drawn).toEqual(OFF);
  expect(harness.tap([10, 10])).toEqual([true]);
  expect(harness.isOn).toBe(true);
  expect(harness.drawn).toEqual(ON);
  expect(harness.tap([10, 10])).toEqual([false]);
  expect(harness.drawn).toEqual(OFF);
});

test("the display flips it before the app hears the tap", () => {
  const harness = new Harness(false);
  for (const phase of ["down", "up"] as const) {
    harness.displayPointer(phase, [10, 10], harness.now);
  }
  harness.now += 1000;
  expect(harness.drawn).toEqual(ON);
  expect(harness.isOn).toBe(false);
});

test("the knob follows a drag and settles on the nearer side", () => {
  const harness = new Harness(false);
  const messages = harness.pointer("down", [10, 10]);
  // Past halfway, then back short of it: off is nearer.
  messages.push(...harness.pointer("move", [25, 10]));
  expect(harness.drawn[0]).toBe(INSET + 15);
  messages.push(...harness.pointer("move", [18, 10]));
  messages.push(...harness.pointer("up", [18, 10]));
  expect(messages).toEqual([]);
  expect(harness.drawn).toEqual(OFF);
  // Dragged past halfway, even off the toggle, it turns on.
  harness.pointer("down", [10, 10]);
  harness.pointer("move", [300, 10]);
  expect(harness.pointer("up", [300, 10])).toEqual([true]);
  expect(harness.drawn).toEqual(ON);
});

test("the app can turn it on and off", () => {
  const harness = new Harness(false);
  const toggle = harness.widgets.get(harness.ui, harness.toggle);
  toggle.setOn(true);
  harness.settle();
  expect(harness.drawn).toEqual(ON);
  // With another transition, new colors, and another message.
  toggle.animateOn(false, { durationMs: 2000, delayMs: 50 });
  toggle.setStyle({ ...STYLE, off: STYLE.on });
  toggle.animateStyle({ ...STYLE, off: STYLE.on }, { durationMs: 100 });
  toggle.setOnChange((on) => !on);
  harness.settle();
  expect(harness.drawn).toEqual([INSET + TRAVEL / 2, ON[1]]);
  harness.now += 1000;
  expect(harness.drawn).toEqual([INSET, ON[1]]);
  expect(harness.tap([10, 10])).toEqual([false]);
});

test("a toggle's description makes a toggle like it", () => {
  const onChange = (on: boolean) => on;
  const view = new Toggle(true, STYLE, { onChange });
  const made = view.makeWidget();
  expect(made).not.toBe(view);
  expect([made.isOn, made.style, made.onChange]).toEqual([
    true,
    STYLE,
    onChange,
  ]);
});

test("a toggle sends only messages its app takes", () => {
  const harness = new Harness(false);
  const text = new Toggle(false, STYLE, { onChange: (on) => `${on}` });
  // @ts-expect-error: this toggle would send text to an app of booleans.
  harness.widgets.add(harness.ui, text);
  // Without a message to make, it sends none, and fits every app.
  const quiet: Toggle<never> = new Toggle(true, STYLE);
  expect([quiet.isOn, quiet.style]).toEqual([true, STYLE]);
});
