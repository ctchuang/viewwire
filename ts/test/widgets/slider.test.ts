import { expect, test } from "bun:test";
import { type PointerPhase, hex } from "../../src/index.ts";
import {
  KNOB_SIZE,
  Slider,
  type SliderStyle,
} from "../../src/widgets/slider.ts";
import { Stack } from "../../src/widgets/stack.ts";
import type { App } from "../../src/widgets/view-adapter.ts";
import { type View, element } from "../../src/widgets/view.ts";
import type { WidgetRef } from "../../src/widgets/widget.ts";
import { Gestures } from "./gestures.ts";
import { A_SECOND } from "./harness.ts";
import { Running } from "./model.ts";

const STYLE: SliderStyle = {
  track: hex(0x444444),
  fill: hex(0x3388ff),
  knob: hex(0xffffff),
};

/** A slider 228 wide, so 200 of travel, at the top left of the viewport,
 * that sends its value in hundredths. */
class Harness extends Gestures<number> {
  readonly slider: WidgetRef<Slider<number>>;

  constructor(value: number) {
    super();
    const { ui, widgets } = this;
    const corner = { horizontal: "start", vertical: "start" } as const;
    const root = widgets.add(ui, new Stack(corner));
    const onChange = (value: number) => Math.round(value * 100);
    this.slider = widgets.add(ui, new Slider(value, STYLE, { onChange }));
    widgets.setSizing(this.slider, { width: 200 + KNOB_SIZE, height: "fit" });
    widgets.setChildren(ui, root, [this.slider]);
    widgets.setRoot(ui, root);
    this.sync();
  }

  /** Reports a pointer event at `x` to the widgets; the display drags
   * the gesture value and reports it after the pointer event. */
  pointer(phase: PointerPhase, x: number): number[] {
    const at = [x, KNOB_SIZE / 2] as const;
    const messages = this.widgets.pointer(this.ui, this.event(phase, at));
    this.displayPointer(phase, at);
    messages.push(...this.gestures());
    this.sync();
    return messages;
  }

  get value(): number {
    return this.widgets.widget(this.slider).value;
  }

  /** Where the display draws the knob's left edge: the knob is the only
   * white layer. */
  get knobX(): number | undefined {
    const drawn = this.display.draw(0);
    return drawn.find(({ kind, color }) => kind === "fill" && color?.[0] === 1)
      ?.rect?.[0];
  }
}

test("the knob starts at the value", () => {
  const harness = new Harness(0.25);
  expect(harness.knobX).toBe(50);
  // The track, the fill up to the knob's center, and the knob.
  const fills = harness.display.draw(0).filter(({ kind }) => kind === "fill");
  expect(fills.map((fill) => fill.rect)).toEqual([
    [14, 12, 200, 4],
    [14, 12, 50, 4],
    [50, 0, 28, 28],
  ]);
});

test("pressing the track moves the knob there", () => {
  const harness = new Harness(0);
  // The knob's center follows the pointer: 14 + 150 is three quarters.
  const messages = harness.pointer("down", KNOB_SIZE / 2 + 150);
  expect(messages).toEqual([75]);
  expect(harness.value).toBe(0.75);
  expect(harness.knobX).toBe(150);
  expect(harness.pointer("up", KNOB_SIZE / 2 + 150)).toEqual([]);
});

test("dragging follows the pointer even outside the slider", () => {
  const harness = new Harness(0.5);
  const start = KNOB_SIZE / 2 + 100;
  expect(harness.pointer("down", start)).toEqual([]);
  expect(harness.pointer("move", start + 20)).toEqual([60]);
  // Far past the end, the value stops at 1.
  expect(harness.pointer("move", 1000)).toEqual([100]);
  expect(harness.knobX).toBe(200);
  expect(harness.pointer("up", 1000)).toEqual([]);
  expect(harness.widgets.widget(harness.slider).isDragging).toBe(false);
});

test("the knob follows the finger before the app hears it", () => {
  const harness = new Harness(0);
  harness.displayPointer("down", [KNOB_SIZE / 2 + 50, KNOB_SIZE / 2]);
  expect(harness.knobX).toBe(50);
  harness.displayPointer("move", [KNOB_SIZE / 2 + 120, KNOB_SIZE / 2]);
  expect(harness.knobX).toBe(120);
  // The app has not heard yet.
  expect(harness.value).toBe(0);
});

test("the app cannot move the knob from under the finger", () => {
  const harness = new Harness(0);
  harness.pointer("down", KNOB_SIZE / 2 + 50);
  harness.widgets.get(harness.ui, harness.slider).setValue(1);
  harness.sync();
  expect(harness.knobX).toBe(50);
  // The release reports where the finger left it, which is a change from
  // the value the app set.
  expect(harness.pointer("up", KNOB_SIZE / 2 + 50)).toEqual([25]);
  expect(harness.value).toBe(0.25);
  expect(harness.widgets.widget(harness.slider).isDragging).toBe(false);
});

test("setting the value moves the knob without a message", () => {
  const harness = new Harness(0);
  const slider = harness.widgets.get(harness.ui, harness.slider);
  slider.setValue(2);
  harness.sync();
  expect(harness.value).toBe(1);
  expect(harness.knobX).toBe(200);
  // It can glide there, change its colors, and send something else.
  slider.animateValue(0.5, { durationMs: 1000, delayMs: 50 });
  slider.animateStyle({ ...STYLE, knob: hex(0xff0000) }, { durationMs: 1000 });
  slider.setStyle({ ...STYLE, track: hex(0x00ff00) });
  slider.setOnChange((value) => value * 10);
  harness.sync();
  expect(harness.knobX).toBe(200);
  expect(harness.display.draw(500)[2]?.rect?.[0]).toBe(150);
  expect(harness.pointer("down", KNOB_SIZE / 2)).toEqual([0]);
  slider.setOnChange(undefined);
  expect(harness.pointer("move", KNOB_SIZE / 2 + 20)).toEqual([]);
});

test("a slider sends only messages its app takes", () => {
  const harness = new Harness(0);
  const text = new Slider(0, STYLE, { onChange: (value) => `${value}` });
  // @ts-expect-error: this slider would send text to an app of numbers.
  harness.widgets.add(harness.ui, text);
  // Without a message to make, it sends none, and fits every app.
  const quiet: Slider<never> = new Slider(2, STYLE);
  expect(quiet.value).toBe(1);
  expect(harness.widgets.add(harness.ui, quiet)).toBeGreaterThan(0);
});

/** A slider whose value the app sets, gliding to it. */
class Gliding implements App<number> {
  value = 0;
  style = STYLE;

  update(value: number): void {
    this.value = value;
  }

  view(): View<number> {
    const onChange = (value: number) => value;
    const slider = new Slider(this.value, this.style, { onChange });
    return element(slider, { animate: A_SECOND });
  }
}

test("an animated view glides the knob to the value the app sets", () => {
  const running = new Running<number, Gliding>(new Gliding());
  const knobX = (now: number) => {
    const drawn = running.display.draw(now);
    return drawn.find(({ color }) => color?.[0] === 1)?.rect?.[0] ?? NaN;
  };
  expect(knobX(0)).toBe(0);
  // The same view changes nothing.
  expect(running.tick()).toBe(false);

  running.state.value = 1;
  running.tick();
  const end = knobX(1000);
  expect(end).toBeGreaterThan(0);
  expect(Math.abs(knobX(500) - end / 2)).toBeLessThan(0.5);
});

test("a slider's description makes a slider like it", () => {
  const onChange = (value: number) => value;
  const view = new Slider(0.5, STYLE, { onChange });
  const made = view.makeWidget();
  expect(made).not.toBe(view);
  expect([made.value, made.style, made.onChange]).toEqual([
    0.5,
    STYLE,
    onChange,
  ]);
});

test("the value is a single-precision number, as the display reports it", () => {
  const harness = new Harness(0.1);
  expect(harness.value).toBe(Math.fround(0.1));
  const { ui, widgets, slider } = harness;
  // The display reports three tenths, and the app sets what it heard,
  // rounded as its state has it: nothing has changed.
  const layer = widgets.layer(slider);
  const reported = { layer, value: Math.fround(0.3), span: 200 };
  expect(widgets.gesture(ui, { phase: "changed", ...reported })).toEqual([30]);
  widgets.gesture(ui, { phase: "ended", ...reported });
  harness.sync();
  widgets.get(ui, slider).setValue(0.3);
  widgets.get(ui, slider).animateValue(0.3, A_SECOND);
  expect(ui.takeTransaction()).toBeUndefined();
  expect(harness.value).toBe(Math.fround(0.3));
  // Another value is still sent.
  widgets.get(ui, slider).setValue(0.4);
  expect(ui.takeTransaction()).toBeDefined();
  expect(harness.value).toBe(Math.fround(0.4));
});
