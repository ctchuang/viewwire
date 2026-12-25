import { expect, test } from "bun:test";
import { SceneProxy, hex, rect } from "../../src/index.ts";
import {
  KNOB_SIZE,
  Slider,
  type SliderStyle,
} from "../../src/widgets/slider.ts";
import { Stack } from "../../src/widgets/stack.ts";
import { Widgets } from "../../src/widgets/tree.ts";
import { Display } from "../display.ts";
import { apply } from "../helpers.ts";

const STYLE: SliderStyle = {
  track: hex(0x444444),
  fill: hex(0x3388ff),
  knob: hex(0xffffff),
};

test("the knob starts at the value", () => {
  // A slider 228 wide, so 200 of travel, at the top left of the viewport.
  const ui = new SceneProxy();
  const widgets = new Widgets<number>();
  const corner = { horizontal: "start", vertical: "start" } as const;
  const root = widgets.add(ui, new Stack(corner));
  const onChange = (value: number) => Math.round(value * 100);
  const slider = widgets.add(ui, new Slider(0.25, STYLE, { onChange }));
  widgets.setSizing(slider, { width: 200 + KNOB_SIZE, height: "fit" });
  widgets.setChildren(ui, root, [slider]);
  widgets.setRoot(ui, root);
  widgets.layout(ui);
  const display = new Display();
  apply(ui, display);
  expect(widgets.frame(slider)).toEqual(rect(0, 0, 228, KNOB_SIZE));
  // The track, the fill up to the knob's center, and the knob.
  const fills = display.draw(0).filter(({ kind }) => kind === "fill");
  expect(fills.map((fill) => fill.rect)).toEqual([
    [14, 12, 200, 4],
    [14, 12, 50, 4],
    [50, 0, 28, 28],
  ]);
  expect(widgets.widget(slider).isDragging).toBe(false);
});

test("a slider sends only messages its app takes", () => {
  const ui = new SceneProxy();
  const widgets = new Widgets<number>();
  const text = new Slider(0, STYLE, { onChange: (value) => `${value}` });
  // @ts-expect-error: this slider would send text to an app of numbers.
  widgets.add(ui, text);
  // Without a message to make, it sends none, and fits every app.
  const quiet: Slider<never> = new Slider(2, STYLE);
  expect(quiet.value).toBe(1);
  expect(widgets.add(ui, quiet)).toBeGreaterThan(0);
});
