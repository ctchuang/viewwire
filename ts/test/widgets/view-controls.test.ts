// Grids, sliders, toggles, labels, and buttons that follow the views of
// their apps.

import { expect, test } from "bun:test";
import { type Color, hex } from "../../src/index.ts";
import { Button } from "../../src/widgets/button.ts";
import { Cell, Grid } from "../../src/widgets/grid.ts";
import { Label } from "../../src/widgets/label.ts";
import { Slider, type SliderStyle } from "../../src/widgets/slider.ts";
import { Toggle, type ToggleStyle } from "../../src/widgets/toggle.ts";
import { type App, unreachable } from "../../src/widgets/view-adapter.ts";
import { type View, element } from "../../src/widgets/view.ts";
import { A_SECOND } from "./harness.ts";
import { Harness, Running, STYLE } from "./model.ts";

const SLIDER: SliderStyle = {
  track: hex(0x444444),
  fill: hex(0x3388ff),
  knob: hex(0xffffff),
};

const TOGGLE: ToggleStyle = {
  off: hex(0x444444),
  on: hex(0x33cc66),
  knob: hex(0xffffff),
};

type PanelMsg =
  | { readonly kind: "level"; readonly level: number }
  | { readonly kind: "on"; readonly on: boolean }
  | { readonly kind: "corner"; readonly corner: number };

/** A grid of two by two with a slider, a toggle, and a label whose cell
 * changes. */
class Panel implements App<PanelMsg> {
  private level = 0.25;
  private on = false;
  private corner = 1;

  update(message: PanelMsg): void {
    switch (message.kind) {
      case "level":
        this.level = message.level;
        break;
      case "on":
        this.on = message.on;
        break;
      case "corner":
        this.corner = message.corner;
        break;
      default:
        unreachable(message);
    }
  }

  view(): View<PanelMsg> {
    return element(new Grid(2, 2, 0), {
      children: [
        new Slider(this.level, SLIDER, {
          onChange: (level) => ({ kind: "level", level }),
        }),
        Cell.with(Cell.at(this.corner, 1), new Label("corner")),
        new Toggle(this.on, TOGGLE, { onChange: (on) => ({ kind: "on", on }) }),
      ],
    });
  }
}

test("a grid, a slider, and a toggle follow the view", () => {
  const harness = new Harness<PanelMsg, Panel>(new Panel());
  const { widgets } = harness;
  const children = harness.children();
  const slider = widgets.cast(Slider<PanelMsg>, harness.child(0));
  const label = harness.child(1);
  const toggle = widgets.cast(Toggle<PanelMsg>, harness.child(2));
  // The slider and the toggle take the cells in their order among the
  // children; the label has the cell it asks for.
  const area = widgets.frame(harness.root);
  const [middleX, middleY] = [area.width / 2, area.height / 2];
  const quarter = (id: typeof label) => {
    const { x, y } = widgets.frame(id);
    return [x >= middleX ? "right" : "left", y >= middleY ? "bottom" : "top"];
  };
  expect(quarter(slider)).toEqual(["left", "top"]);
  expect(quarter(label)).toEqual(["right", "bottom"]);
  expect(quarter(toggle)).toEqual(["left", "bottom"]);
  expect(widgets.widget(slider).value).toBe(0.25);
  expect(widgets.widget(toggle).isOn).toBe(false);

  harness.send({ kind: "level", level: 0.75 });
  harness.send({ kind: "on", on: true });
  harness.send({ kind: "corner", corner: 0 });
  expect(harness.children()).toEqual(children);
  expect(widgets.widget(slider).value).toBe(0.75);
  expect(widgets.widget(toggle).isOn).toBe(true);
  expect(quarter(label)).toEqual(["right", "top"]);
});

/** Shows `view(false)`, or `view(true)` once flipped. */
class Flip implements App<never> {
  flipped = false;

  constructor(private readonly show: (flipped: boolean) => View<never>) {}

  update(): void {}

  view(): View<never> {
    return this.show(this.flipped);
  }
}

/** A `Flip` app halfway through flipping. */
function halfway(
  view: (flipped: boolean) => View<never>,
): Running<never, Flip> {
  const running = new Running<never, Flip>(new Flip(view));
  running.state.flipped = true;
  running.tick();
  return running;
}

/** Red, or blue when `blue`. */
function redOrBlue(blue: boolean): Color {
  return hex(blue ? 0x0000ff : 0xff0000);
}

/** Whether something is drawn halfway between red and blue at `now`. */
function drawsPurple(running: Running<never, Flip>, now: number): boolean {
  const half = (channel: number) => Math.abs(channel - 0.5) < 0.01;
  return running.display.draw(now).some(({ kind, color }) => {
    const [red = 0, green = 0, blue = 0] = color ?? [];
    const colored = kind === "fill" || kind === "text";
    return colored && half(red) && green === 0 && half(blue);
  });
}

test("animated views change the colors of labels, buttons, and sliders gradually", () => {
  const views: ((blue: boolean) => View<never>)[] = [
    (blue) => {
      const label = new Label("Hi", { color: redOrBlue(blue) });
      return element(label, { animate: A_SECOND });
    },
    (blue) => {
      const style = { ...STYLE, background: redOrBlue(blue) };
      return element(new Button("Hi", style), { animate: A_SECOND });
    },
    (blue) => {
      const style = { ...SLIDER, track: redOrBlue(blue), fill: hex(0x333333) };
      return element(new Slider(0.5, style), { animate: A_SECOND });
    },
  ];
  for (const view of views) {
    const running = halfway(view);
    expect(drawsPurple(running, 500)).toBe(true);
    expect(drawsPurple(running, 1000)).toBe(false);
  }
});

test("an animated toggle slides with the view's transition", () => {
  const style = { off: hex(0x333333), on: hex(0x32d74b), knob: hex(0xffffff) };
  const running = halfway((on) =>
    element(new Toggle(on, style), { animate: A_SECOND }),
  );
  const knobX = (now: number) => {
    const drawn = running.display.draw(now);
    return drawn.find(({ color }) => color?.[0] === 1)?.rect?.[0] ?? NaN;
  };
  const [start, end] = [knobX(0), knobX(1000)];
  expect(end).toBeGreaterThan(start);
  // Its own slide takes 200 ms; the view's takes a second.
  expect(Math.abs(knobX(500) - (start + end) / 2)).toBeLessThan(0.5);
});

test("a control makes only messages its app takes", () => {
  const fits: View<PanelMsg> = new Toggle(false, TOGGLE, {
    onChange: (on) => ({ kind: "on", on }),
  });
  // @ts-expect-error: no message of the panel has this kind.
  const other: View<PanelMsg> = new Toggle(false, TOGGLE, {
    onChange: (on) => ({ kind: "off", on }),
  });
  const slider: View<PanelMsg> = element(
    // @ts-expect-error: a level is a number.
    new Slider(0, SLIDER, { onChange: () => ({ kind: "level", level: "" }) }),
  );
  expect([fits, other, slider]).toHaveLength(3);
});
