import { expect, test } from "bun:test";
import { SceneProxy, hex } from "../../src/index.ts";
import { type Size, size } from "../../src/widgets/layout.ts";
import { Widgets } from "../../src/widgets/tree.ts";
import type { EventCx, Widget } from "../../src/widgets/widget.ts";
import { Display } from "../display.ts";
import { apply } from "../helpers.ts";

/** Ticks every `interval` milliseconds, if any, sending a message each
 * time, and counts its ticks and unmounts in `counts`. */
class Clock implements Widget<number> {
  constructor(
    private readonly interval: number | undefined,
    private readonly counts: { ticks: number; unmounts: number },
  ) {}

  measure(): Size {
    return size(0, 0);
  }

  tickInterval(): number | undefined {
    return this.interval;
  }

  tick(cx: EventCx<number>): void {
    this.counts.ticks += 1;
    cx.send(this.interval ?? 0);
  }

  unmount(): void {
    this.counts.unmounts += 1;
  }
}

test("widgets tick and hear when they are removed", () => {
  const ui = new SceneProxy();
  const widgets = new Widgets<number>();
  expect(widgets.tickInterval()).toBeUndefined();
  const counts = { ticks: 0, unmounts: 0 };
  const slow = widgets.add(ui, new Clock(500, counts));
  const fast = widgets.add(ui, new Clock(100, counts));
  const still = widgets.add(ui, new Clock(undefined, counts));
  widgets.setChildren(ui, slow, [fast, still]);
  expect(widgets.tickInterval()).toBe(100);
  const messages = widgets.tick(ui);
  expect(messages.sort((a, b) => a - b)).toEqual([100, 500]);
  expect(counts.ticks).toBe(2);
  expect(widgets.tick(ui)).toHaveLength(2);

  // Removing a widget unmounts it and its descendants.
  widgets.remove(ui, slow);
  expect(counts.unmounts).toBe(3);
  expect(widgets.tickInterval()).toBeUndefined();
});

/** Turns red on its first tick, and asks to be laid out as `wanted`. */
class Painter implements Widget<never> {
  wanted = size(10, 10);

  measure(): Size {
    return this.wanted;
  }

  tickInterval(): number {
    return 100;
  }

  tick(cx: EventCx<never>): void {
    this.wanted = size(cx.size.width * 2, cx.size.height);
    cx.setStyle({ backgroundColor: hex(0xff0000) });
    cx.animate({ opacity: 0 }, { durationMs: 100 });
    cx.requestLayout();
  }
}

test("a widget changes its look and asks for layout while it handles an event", () => {
  const ui = new SceneProxy();
  const widgets = new Widgets<never>();
  const root = widgets.add(ui, new Painter());
  widgets.setRoot(ui, root);
  widgets.layout(ui);
  const display = new Display();
  apply(ui, display);
  expect(widgets.tick(ui)).toEqual([]);
  // The root is given the viewport whatever it wants; it was measured
  // again all the same.
  widgets.layout(ui);
  expect(widgets.widget(root).wanted).toEqual(size(1600, 600));
  apply(ui, display);
  expect(display.draw(50)[0]?.color).toEqual([1, 0, 0, 0.5]);
});
