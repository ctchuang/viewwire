import { expect, test } from "bun:test";
import { SceneProxy } from "../../src/index.ts";
import { ImperativeAdapter } from "../../src/widgets/app.ts";
import type { Commands } from "../../src/widgets/commands.ts";
import { Label } from "../../src/widgets/label.ts";
import { Column } from "../../src/widgets/linear.ts";
import {
  type App,
  TIMER_RESOLUTION,
  ViewAdapter,
} from "../../src/widgets/view-adapter.ts";
import { type View, element } from "../../src/widgets/view.ts";
import { Harness } from "./model.ts";

class Two implements App<never> {
  update(): void {}

  view(): View<never> {
    return [new Label("one"), new Label("two")];
  }
}

test("an app's view must describe one widget", () => {
  const app = new ImperativeAdapter(new ViewAdapter(new Two()));
  expect(() => app.start(new SceneProxy())).toThrow(
    "an app's view describes one widget",
  );
});

/** An app whose whole view changes type. */
class Swap implements App<"swap"> {
  constructor(public swapped: boolean) {}

  update(): void {
    this.swapped = !this.swapped;
  }

  view(): View<"swap"> {
    return this.swapped
      ? element(new Column(), { children: new Label("in a column") })
      : new Label("alone");
  }

  tick(): void {
    this.swapped = !this.swapped;
  }
}

test("the root can be replaced", () => {
  const harness = new Harness<"swap", Swap>(new Swap(false));
  const { widgets } = harness;
  const label = harness.root;

  expect(harness.send("swap")).toBeGreaterThan(0);
  const column = harness.root;
  expect(widgets.exists(label)).toBe(false);
  widgets.cast(Column, column);
  expect(widgets.length).toBe(2);

  // A tick shows the view again too.
  harness.adapter.tick(harness.cx);
  expect(widgets.exists(column)).toBe(false);
  expect(widgets.length).toBe(1);
  expect(harness.flush()).toBeGreaterThan(0);
  expect(harness.display.texts(0)).toEqual(["alone"]);
});

/** Adds what it is sent, and asks for 10 more a second after a 1. */
class Delayed implements App<number> {
  sum = 0;

  update(amount: number, commands: Commands<number>): void {
    this.sum += amount;
    if (amount === 1) {
      commands.after(1000, 10);
    }
  }

  view(): View<number> {
    return new Label(String(this.sum));
  }
}

test("a timer sends its message when it is due", () => {
  const harness = new Harness<number, Delayed>(new Delayed());
  const { adapter } = harness;
  expect(adapter.tickInterval()).toBeUndefined();
  harness.send(1);
  expect(adapter.tickInterval()).toBe(TIMER_RESOLUTION);
  // Not due yet.
  adapter.tick(harness.cx);
  expect(adapter.app.sum).toBe(1);
  adapter.expireTimers();
  adapter.tick(harness.cx);
  expect(adapter.app.sum).toBe(11);
  expect(adapter.tickInterval()).toBeUndefined();
  expect(harness.text(harness.root)).toBe("11");
});

/** Shows the width of its viewport, and counts its ticks. */
class Measured implements App<never> {
  width = 0;
  ticks = 0;

  update(): void {}

  view(): View<never> {
    return new Label(String(this.width));
  }

  viewportChanged([width]: readonly [number, number]): void {
    this.width = width;
  }

  tickInterval(): number {
    return 500;
  }

  tick(): void {
    this.ticks += 1;
  }
}

test("an app learns its viewport before its view", () => {
  const ui = new SceneProxy();
  ui.setViewport(300, 200);
  const app = new ImperativeAdapter(new ViewAdapter(new Measured()));
  app.start(ui);
  const shown = () => {
    const { widgets } = app;
    const label = widgets.cast(Label, widgets.root ?? (0 as never));
    return widgets.widget(label).text;
  };
  expect(shown()).toBe("300");
  ui.setViewport(500, 200);
  app.viewportChanged(ui);
  expect(shown()).toBe("500");
});

test("an app is ticked as often as it asks", () => {
  const ui = new SceneProxy();
  const app = new ImperativeAdapter(new ViewAdapter(new Measured()));
  app.start(ui);
  expect(app.tickInterval()).toBe(500);
  app.tick(ui);
  expect(app.app.app.ticks).toBe(1);
  // A handled message does not reach the widgets before the next tick.
  app.app.handle(undefined as never);
  expect(app.app.app.ticks).toBe(1);
});
