// Views with keys in an app, and what animates when they change.

import { expect, test } from "bun:test";
import { hex } from "../../src/index.ts";
import { Label } from "../../src/widgets/label.ts";
import { Sizing } from "../../src/widgets/layout.ts";
import { Column } from "../../src/widgets/linear.ts";
import { Stack } from "../../src/widgets/stack.ts";
import type { App } from "../../src/widgets/view-adapter.ts";
import { Keyed, type View, element } from "../../src/widgets/view.ts";
import { A_SECOND } from "./harness.ts";
import { Harness, Running } from "./model.ts";

type Order = readonly [order: readonly number[], fade: number];

/** Labels with keys in the order given, each faded by `fade`, which
 * animates. */
class Ordered implements App<Order> {
  constructor(
    private order: readonly number[],
    private fade: number,
  ) {}

  update([order, fade]: Order): void {
    this.order = order;
    this.fade = fade;
  }

  view(): View<Order> {
    const style = {
      opacity: this.fade,
      backgroundColor: hex(0x336699),
      backfaceVisible: this.fade > 0.5,
    };
    const label = (key: number) =>
      element(new Label(String(key)), { style, animate: A_SECOND });
    const labels = this.order.map((key) => [key, label(key)] as const);
    return element(new Column(), { children: new Keyed(labels) });
  }
}

test("keyed views keep their widgets and style changes animate", () => {
  const harness = new Harness<Order, Ordered>(new Ordered([1, 2, 3], 1));
  const { widgets } = harness;
  const before = harness.children();

  // 3 moves to the front, 2 goes, 4 comes; 1 and 3 keep their widgets.
  harness.send([[3, 1, 4], 0]);
  const after = harness.children();
  expect(after.slice(0, 2)).toEqual([before[2]!, before[0]!]);
  expect(widgets.exists(before[1]!)).toBe(false);
  expect(harness.text(after[2]!)).toBe("4");
  expect(widgets.length).toBe(4);

  // The opacity of 1 and 3 animates, while their backface visibility,
  // which cannot be animated, was set at once, or the display would have
  // refused the transaction. The new 4 starts faded.
  const opacity = (now: number) => {
    const fills = harness.display.draw(now).filter((d) => d.kind === "fill");
    return Math.max(0, ...fills.map(({ color }) => color?.[3] ?? 0));
  };
  expect(opacity(0)).toBe(1);
  expect(opacity(500)).toBeCloseTo(0.5, 3);
  expect(opacity(1000)).toBe(0);
});

test("keys are unique", () => {
  const harness = new Harness<Order, Ordered>(new Ordered([1], 1));
  expect(() => harness.send([[2, 2], 1])).toThrow("keys are unique");
});

/** A column of rows with keys, 20 high, which slides them when
 * `animated`. */
class Rows implements App<never> {
  constructor(
    public keys: number[],
    public animated: boolean,
  ) {}

  update(): void {}

  view(): View<never> {
    const row = (key: number) =>
      element(new Stack(), {
        sizing: Sizing.fixed(100, 20),
        style: { backgroundColor: hex(key) },
      });
    const fade = { opacity: 0 };
    const moving = {
      animate: A_SECOND,
      itemsEnterFrom: fade,
      itemsExitTo: fade,
    };
    return element(new Column(), {
      sizing: Sizing.FILL,
      ...(this.animated ? moving : {}),
      children: new Keyed(this.keys.map((key) => [key, row(key)])),
    });
  }
}

test("an animated column slides its rows when one is inserted", () => {
  const running = new Running<never, Rows>(new Rows([1, 2], true));
  const { widgets } = running;
  const column = widgets.root!;
  const rows = widgets.children(column);
  const layer = (index: number) => widgets.layer(rows[index]!);
  // The rows are centered across the column, at 350 to 450.
  expect(running.at(400, 25, 0)).toBe(layer(1));

  // A row inserted between them takes its place at once, under the row
  // after it, which slides down from 20 to 40.
  running.state.keys = [1, 3, 2];
  running.tick();
  const after = widgets.children(column);
  expect([after[0], after[2]]).toEqual([...rows]);
  expect(widgets.frame(rows[1]!).y).toBe(40);
  expect(running.at(400, 25, 0)).toBe(layer(1));
  expect(running.at(400, 25, 500)).toBe(widgets.layer(after[1]!));
  expect(running.at(400, 35, 500)).toBe(layer(1));
  expect(running.at(400, 45, 1000)).toBe(layer(1));

  // Without the transition, a row that goes lets the others jump.
  [running.state.keys, running.state.animated] = [[1, 2], false];
  running.tick();
  expect(running.at(400, 25, 0)).toBe(layer(1));
});

test("an animated column's rows fade in and out", () => {
  const running = new Running<never, Rows>(new Rows([1, 2], true));
  // How opaque the row with `key`, which is its color, is at `now`.
  const alpha = (key: number, now: number) => {
    const close = (blue: number) => Math.abs(blue - hex(key).blue) < 1e-6;
    return running.fills(now).find(({ blue }) => close(blue))?.alpha;
  };
  // The rows the column starts with are simply there.
  expect(alpha(1, 0)).toBe(1);

  // Row 3 fades in while row 1 fades out, its widget already gone.
  running.state.keys = [3, 2];
  running.tick();
  expect(running.widgets.length).toBe(3);
  expect(alpha(3, 500)).toBe(0.5);
  expect(alpha(1, 500)).toBe(0.5);
  expect(alpha(2, 500)).toBe(1);
  const layers = running.display.layerCount;

  // When the exit has played, the layers of row 1 go.
  running.app.expireExits();
  running.tick();
  expect(running.display.layerCount).toBe(layers - 2);
  expect(alpha(1, 500)).toBeUndefined();
  expect(running.app.tickInterval()).toBeUndefined();
});
