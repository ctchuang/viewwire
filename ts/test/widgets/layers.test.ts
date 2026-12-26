import { expect, test } from "bun:test";
import { LayerId, SceneProxy, hex, rect } from "../../src/index.ts";
import { Layers } from "../../src/widgets/layers.ts";
import { Stack } from "../../src/widgets/stack.ts";
import { Widgets } from "../../src/widgets/tree.ts";
import type { App } from "../../src/widgets/view-adapter.ts";
import { type View, element } from "../../src/widgets/view.ts";
import { Display } from "../display.ts";
import { apply } from "../helpers.ts";
import { A_SECOND } from "./harness.ts";
import { Running } from "./model.ts";

test("the app draws with its own layers", () => {
  const ui = new SceneProxy();
  const widgets = new Widgets<never>();
  const corner = { horizontal: "start", vertical: "start" } as const;
  const root = widgets.add(ui, new Stack(corner));
  const canvas = widgets.add(ui, new Layers());
  widgets.setChildren(ui, root, [canvas]);
  widgets.setRoot(ui, root);
  widgets.layout(ui);
  expect(widgets.frame(canvas)).toEqual(rect(0, 0, 800, 600));

  const layers = widgets.get(ui, canvas);
  const dot = layers.addLayer({
    frame: rect(10, 20, 4, 4),
    backgroundColor: hex(0xff0000),
  });
  const bar = layers.addLayer({ frame: rect(0, 100, 50, 2) });
  expect(layers.widget.layers).toEqual([dot, bar]);
  expect(ui.isWithin(dot, widgets.layer(canvas))).toBe(true);

  const display = new Display();
  apply(ui, display);
  expect(display.layerCount).toBe(ui.layerCount);
  // A press on one of its layers reaches the widget, which ignores it.
  const layer = LayerId.fromWire(display.hitTest(11, 21, 0));
  expect(layer).toBe(dot);
  const press = { phase: "down", pointerId: 1, x: 11, y: 21, layer } as const;
  expect(widgets.pointer(ui, press)).toEqual([]);

  // Layout leaves the layers alone.
  widgets.get(ui, canvas).setLayers([bar]);
  widgets.layout(ui);
  apply(ui, display);
  expect(widgets.widget(canvas).layers).toEqual([bar]);
  expect(ui.isWithin(dot, widgets.layer(canvas))).toBe(false);
});

test("it has no widget children", () => {
  const ui = new SceneProxy();
  const widgets = new Widgets<never>();
  const canvas = widgets.add(ui, new Layers());
  const child = widgets.add(ui, new Stack());
  widgets.setChildren(ui, canvas, [child]);
  widgets.setRoot(ui, canvas);
  expect(() => widgets.layout(ui)).toThrow("layers instead of widget children");
});

/** Draws a bar as wide as its state says, and a dot if the bar is wider
 * than 100. */
class Chart implements App<never> {
  constructor(
    public width: number,
    public animated: boolean,
  ) {}

  update(): void {}

  view(): View<never> {
    const bar = {
      frame: rect(0, 0, this.width, 10),
      backgroundColor: hex(0x0000ff),
    };
    const dot = { frame: rect(0, 20, 4, 4) };
    const layers = new Layers(this.width > 100 ? [bar, dot] : [bar]);
    const animate = this.animated ? A_SECOND : undefined;
    return element(new Stack(), { children: element(layers, { animate }) });
  }
}

test("layers follow their view", () => {
  const running = new Running<never, Chart>(new Chart(50, false));
  const { widgets, ui, display } = running;
  const [first] = widgets.children(widgets.root!);
  const canvas = widgets.cast(Layers, first!);
  const [bar] = widgets.widget(canvas).layers;
  // The bar is hit as far as it reaches.
  const reaches = (now: number) => {
    const xs = Array.from({ length: 300 }, (_, x) => x + 0.5);
    return xs.filter((x) => display.hitTest(x, 5, now) === bar).length;
  };
  expect(reaches(0)).toBe(50);

  // The same view changes nothing.
  expect(running.tick()).toBe(false);

  // A wider bar is the same layer, and a second layer joins it.
  running.state.width = 200;
  running.tick();
  const layers = [...widgets.widget(canvas).layers];
  expect(layers).toHaveLength(2);
  expect(layers[0]).toBe(bar!);
  expect(reaches(0)).toBe(200);
  expect(ui.isWithin(layers[1]!, widgets.layer(canvas))).toBe(true);

  // With a transition, the bar shrinks gradually, and the layer no
  // longer described is removed.
  [running.state.width, running.state.animated] = [100, true];
  running.tick();
  expect(widgets.widget(canvas).layers).toEqual([bar!]);
  expect(ui.exists(layers[1]!)).toBe(false);
  expect(display.layerCount).toBe(ui.layerCount);
  expect(reaches(500)).toBe(150);
  expect(reaches(1000)).toBe(100);
});

test("layers added by hand stay on top of those described", () => {
  const running = new Running<never, Chart>(new Chart(200, false));
  const { widgets, ui } = running;
  const [first] = widgets.children(widgets.root!);
  const canvas = widgets.cast(Layers, first!);
  const [bar, dot] = widgets.widget(canvas).layers;
  const mine = widgets.get(ui, canvas).addLayer({ frame: rect(0, 0, 1, 1) });
  running.state.width = 50;
  running.tick();
  expect(widgets.widget(canvas).layers).toEqual([bar!, mine]);
  expect(ui.exists(dot!)).toBe(false);
  running.state.width = 150;
  running.tick();
  expect(widgets.widget(canvas).layers).toHaveLength(3);
  expect(widgets.widget(canvas).layers.at(-1)).toBe(mine);
});

test("a view cannot follow layers that the app replaced by hand", () => {
  const running = new Running<never, Chart>(new Chart(200, false));
  const { widgets, ui } = running;
  const [first] = widgets.children(widgets.root!);
  const canvas = widgets.cast(Layers, first!);
  // The app puts one layer of its own in place of the two described.
  const mine = ui.createLayer({ frame: rect(0, 0, 1, 1) });
  widgets.get(ui, canvas).setLayers([mine]);
  running.state.width = 50;
  expect(() => running.tick()).toThrow(
    "of the 2 described, it holds 1, so the app replaced them by hand",
  );
  // Its layer is neither removed nor taken for a described one.
  expect(ui.exists(mine)).toBe(true);
  expect(widgets.widget(canvas).layers).toEqual([mine]);
});
