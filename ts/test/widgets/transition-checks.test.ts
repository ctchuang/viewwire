// A transition is checked when it is given, wherever it is kept for
// later, so that a bad one never fails in the middle of a change.

import { expect, test } from "bun:test";
import { SceneProxy, type Transition, hex } from "../../src/index.ts";
import { Button } from "../../src/widgets/button.ts";
import { Commands } from "../../src/widgets/commands.ts";
import { Label } from "../../src/widgets/label.ts";
import { ScrollId, ScrollView } from "../../src/widgets/scroll.ts";
import { Slider } from "../../src/widgets/slider.ts";
import { Toggle } from "../../src/widgets/toggle.ts";
import { Widgets } from "../../src/widgets/tree.ts";
import { element } from "../../src/widgets/view.ts";
import type { WidgetId } from "../../src/widgets/widget.ts";
import { A_SECOND, Harness } from "./harness.ts";

const BAD: Transition = { durationMs: 0.5 };
const REFUSAL = "a transition's times are whole milliseconds, not 0.5";
const [GRAY, WHITE] = [hex(0x444444), hex(0xffffff)];

test("a layout transition is checked when it is set", () => {
  const harness = new Harness();
  const [pile, [leaf]] = harness.fadingPile([10, 10]);
  harness.sync();
  expect(() => harness.widgets.setLayoutTransition(pile, BAD)).toThrow(REFUSAL);
  // The widget keeps the one it had, which layout and exits still use.
  expect(harness.widgets.layoutTransition(pile)).toBe(A_SECOND);
  harness.widgets.remove(harness.ui, leaf as WidgetId);
  expect(harness.sync()).toBe(true);
});

test("a view's transition is checked when the view is made", () => {
  expect(() => element(new Label("x"), { animate: BAD })).toThrow(REFUSAL);
  expect(() => element(new Label("x"), { animate: A_SECOND })).not.toThrow();
});

test("a glide's transition is checked when it is asked for", () => {
  const commands = new Commands<never>();
  const id = ScrollId.create();
  expect(() => commands.glideTo(id, 10, BAD)).toThrow(REFUSAL);
  expect(commands.scrolls).toEqual([]);

  const ui = new SceneProxy();
  const widgets = new Widgets<never>();
  const scroll = widgets.add(ui, new ScrollView("vertical"));
  widgets.setRoot(ui, scroll);
  expect(() => widgets.get(ui, scroll).glideTo(10, BAD)).toThrow(REFUSAL);
  // Nothing waits for the next layout to fail in.
  widgets.layout(ui);
});

test("a widget's values keep what they were when a transition is refused", () => {
  const ui = new SceneProxy();
  const widgets = new Widgets<never>();
  const colors = { track: GRAY, fill: GRAY, knob: GRAY };
  const slider = widgets.add(ui, new Slider<never>(0.25, colors));
  expect(() => widgets.get(ui, slider).animateValue(1, BAD)).toThrow(REFUSAL);
  expect(widgets.widget(slider).value).toBe(0.25);
  const white = { ...colors, knob: WHITE };
  expect(() => widgets.get(ui, slider).animateStyle(white, BAD)).toThrow(
    REFUSAL,
  );
  expect(widgets.widget(slider).style).toBe(colors);

  const states = { off: GRAY, on: GRAY, knob: GRAY };
  const toggle = widgets.add(ui, new Toggle<never>(false, states));
  expect(() => widgets.get(ui, toggle).animateOn(true, BAD)).toThrow(REFUSAL);
  expect(widgets.widget(toggle).isOn).toBe(false);
  const bright = { ...states, knob: WHITE };
  expect(() => widgets.get(ui, toggle).animateStyle(bright, BAD)).toThrow(
    REFUSAL,
  );
  expect(widgets.widget(toggle).style).toBe(states);

  const style = { background: GRAY, pressedBackground: GRAY, text: GRAY };
  const button = widgets.add(ui, new Button<never>("b", style));
  const pale = { ...style, text: WHITE };
  expect(() => widgets.get(ui, button).animateStyle(pale, BAD)).toThrow(
    REFUSAL,
  );
  expect(widgets.widget(button).style).toBe(style);

  const label = widgets.add(ui, new Label("l", { color: GRAY }));
  expect(() => widgets.get(ui, label).animateColor(WHITE, BAD)).toThrow(
    REFUSAL,
  );
  expect(widgets.widget(label).color).toBe(GRAY);
});
