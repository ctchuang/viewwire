// What `animate` and the styles that widgets enter from and leave to do
// to the widgets of a view.

import { expect, test } from "bun:test";
import { SceneProxy, hex } from "../../src/index.ts";
import { Cx } from "../../src/widgets/app.ts";
import { Sizing } from "../../src/widgets/layout.ts";
import { Column } from "../../src/widgets/linear.ts";
import { Stack } from "../../src/widgets/stack.ts";
import { Widgets } from "../../src/widgets/tree.ts";
import type { App } from "../../src/widgets/view-adapter.ts";
import { View, element } from "../../src/widgets/view.ts";
import type { WidgetId } from "../../src/widgets/widget.ts";
import { Display } from "../display.ts";
import { apply } from "../helpers.ts";
import { A_SECOND } from "./harness.ts";
import { Running } from "./model.ts";

/** One widget that follows one view after another, on a display. */
class Shown {
  readonly cx = new Cx<never>(new Widgets(), new SceneProxy());
  readonly display = new Display();
  readonly root: WidgetId;

  constructor(private previous: View<never>) {
    const widgets: WidgetId[] = [];
    View.build(previous, this.cx, widgets);
    this.root = widgets[0] as WidgetId;
    this.cx.setRoot(this.root);
    this.sync();
  }

  /** Makes the widget match `view`, at `now`. */
  show(view: View<never>, now = 0): void {
    const old = [this.root][Symbol.iterator]();
    View.reconcile(view, this.previous, this.cx, old, []);
    this.previous = view;
    this.sync(now);
  }

  private sync(now = 0): void {
    this.cx.widgets.layout(this.cx.ui);
    apply(this.cx.ui, this.display, now);
  }

  /** How opaque what is drawn in `color` is at `now`; 0 if nothing is. */
  alpha(color: number, now: number): number {
    const wanted = Object.values(hex(color)).slice(0, 3).join();
    const fills = this.display.draw(now).filter(({ kind }) => kind === "fill");
    const found = fills.find(
      ({ color }) => color?.slice(0, 3).join() === wanted,
    );
    return found?.color?.[3] ?? 0;
  }
}

test("with a transition, the style's changes animate", () => {
  const panel = (opacity: number, animate = true) =>
    element(new Stack(), {
      style: {
        opacity,
        backgroundColor: hex(0x0000ff),
        backfaceVisible: opacity > 0.5,
      },
      animate: animate ? A_SECOND : undefined,
    });
  const shown = new Shown(panel(1));
  expect(shown.cx.widgets.layoutTransition(shown.root)).toEqual(A_SECOND);
  // The opacity animates, while the backface visibility, which cannot be
  // animated, is set at once, or the display would refuse it.
  shown.show(panel(0));
  expect(shown.alpha(0x0000ff, 0)).toBe(1);
  expect(shown.alpha(0x0000ff, 500)).toBeCloseTo(0.5, 3);
  expect(shown.alpha(0x0000ff, 1000)).toBe(0);
  // Without the transition, the style changes at once.
  shown.show(panel(1, false));
  expect(shown.alpha(0x0000ff, 0)).toBe(1);
  expect(shown.cx.widgets.layoutTransition(shown.root)).toBeUndefined();
});

test("a widget enters from the style it is given", () => {
  const shown = new Shown(
    element(new Stack(), {
      sizing: Sizing.FILL,
      style: { backgroundColor: hex(0x0000ff), opacity: 1 },
      animate: A_SECOND,
      enterFrom: { opacity: 0, cornerRadius: 8 },
    }),
  );
  expect(shown.alpha(0x0000ff, 0)).toBe(0);
  expect(shown.alpha(0x0000ff, 500)).toBeCloseTo(0.5, 3);
  expect(shown.alpha(0x0000ff, 1000)).toBe(1);
  // What the style does not name does not enter.
  const drawn = shown.display.draw(1);
  expect(drawn.map(({ cornerRadius }) => cornerRadius)).toEqual([0]);
});

test("the children of a widget enter and leave as its view says", () => {
  const row = (color: number) =>
    element(new Stack(), {
      sizing: Sizing.fixed(100, 20),
      style: { backgroundColor: hex(color) },
    });
  const column = (colors: number[], fading: boolean) =>
    element(new Column(), {
      animate: A_SECOND,
      itemsEnterFrom: fading ? { opacity: 0 } : undefined,
      itemsExitTo: fading ? { opacity: 0 } : undefined,
      children: colors.map(row),
    });
  // The rows the column starts with are simply there.
  const [red, green, blue] = [0xff0000, 0x00ff00, 0x0000ff];
  const shown = new Shown(column([red], true));
  expect(shown.alpha(red, 0)).toBe(1);
  shown.show(column([red, green], true));
  expect(shown.alpha(green, 500)).toBeCloseTo(0.5, 3);
  shown.show(column([red], true), 1000);
  expect(shown.alpha(green, 1500)).toBeCloseTo(0.5, 3);
  // A later view takes the effects away again.
  shown.show(column([red], false), 2000);
  shown.show(column([red, blue], false), 2000);
  expect(shown.alpha(blue, 2000)).toBe(1);
});

/** A panel that fades in when it appears. */
class Appearing implements App<never> {
  update(): void {}

  view(): View<never> {
    return element(new Stack(), {
      sizing: Sizing.FILL,
      style: { backgroundColor: hex(0x336699), opacity: 1 },
      animate: A_SECOND,
      enterFrom: { opacity: 0, cornerRadius: 8 },
    });
  }
}

test("the widget of an app enters from the style it is given", () => {
  const running = new Running<never, Appearing>(new Appearing(), [100, 100]);
  const opacity = (now: number) => running.fills(now)[0]?.alpha ?? 0;
  expect(opacity(0)).toBe(0);
  expect(opacity(500)).toBeCloseTo(0.5, 3);
  expect(opacity(1000)).toBe(1);
});
