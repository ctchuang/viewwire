import { expect, test } from "bun:test";
import {
  LayerId,
  type PointerEvent,
  SceneProxy,
  Session,
  hex,
  rect,
} from "../../src/index.ts";
import {
  Cx,
  ImperativeAdapter,
  type ImperativeApp,
} from "../../src/widgets/app.ts";
import { Button } from "../../src/widgets/button.ts";
import { Label } from "../../src/widgets/label.ts";
import { Sizing } from "../../src/widgets/layout.ts";
import { Stack } from "../../src/widgets/stack.ts";
import { Widgets } from "../../src/widgets/tree.ts";
import type { WidgetId, WidgetRef } from "../../src/widgets/widget.ts";
import { Display } from "../display.ts";
import { apply } from "../helpers.ts";

/** Counts taps on a button, and shows the count. */
class Counter implements ImperativeApp<"tap"> {
  count = 0;
  label: WidgetRef<Label> | undefined;
  ticks = 0;

  start(cx: Cx<"tap">): WidgetId {
    const style = {
      background: hex(0x333333),
      pressedBackground: hex(0x666666),
      text: hex(0xffffff),
    };
    const root = cx.add(new Stack());
    const button = cx.add(new Button("+", style, { onTap: "tap" as const }));
    this.label = cx.add(new Label("0"));
    cx.setChildren(root, [button, this.label]);
    return root;
  }

  update(cx: Cx<"tap">): void {
    this.count += 1;
    if (this.label !== undefined) {
      cx.get(this.label).setText(String(this.count));
    }
  }

  tickInterval(): number {
    return 1000;
  }

  tick(): void {
    this.ticks += 1;
  }
}

test("an app of widgets runs as an app", () => {
  const ui = new SceneProxy();
  const app = new ImperativeAdapter(new Counter());
  app.start(ui);
  const display = new Display();
  apply(ui, display);
  // The label lies over the button at the center, so tap the button at
  // its left edge.
  const { widgets } = app;
  const root = widgets.root ?? (0 as WidgetId);
  const [button] = widgets.children(root);
  const frame = widgets.frameInViewport(button ?? root);
  const [x, y] = [frame.x + 2, frame.y + frame.height / 2];
  for (const phase of ["down", "up"] as const) {
    const layer = LayerId.fromWire(display.hitTest(x, y, 0));
    const event: PointerEvent = { phase, pointerId: 1, x, y, layer };
    app.pointer(ui, event);
  }
  expect(app.app.count).toBe(1);
  const label = app.app.label ?? (0 as WidgetRef<Label>);
  expect(widgets.widget(label).text).toBe("1");
  apply(ui, display);
  expect(display.texts(0)).toEqual(["+", "1"]);

  ui.setViewport(400, 300);
  app.viewportChanged(ui);
  expect(widgets.frame(root).width).toBe(400);
  expect(app.tickInterval()).toBe(1000);
  app.tick(ui);
  expect(app.app.ticks).toBe(1);
  app.app.ticks = 0;
  expect(app.app.ticks).toBe(0);
});

test("an app of widgets runs in a session", () => {
  const session = new Session(new ImperativeAdapter(new Counter()));
  session.start();
  expect(session.takeMessage()).toBeDefined();
});

test("an app works with its widgets through its context", () => {
  const cx = new Cx<number>(new Widgets(), new SceneProxy());
  const root = cx.add(new Stack());
  const label = cx.add(new Label("0"));
  const style = { background: hex(0), pressedBackground: hex(0), text: hex(0) };
  // @ts-expect-error: the app takes numbers, and this button sends text.
  const button = cx.add(new Button("+", style, { onTap: "tap" }));
  cx.setChildren(root, [label, button]);
  cx.setRoot(root);
  cx.setSizing(label, Sizing.fixed(30, 10));
  cx.setStyle(root, { backgroundColor: hex(0xff0000) });
  cx.animateFrom(label, { opacity: 0 }, { opacity: 1 }, { durationMs: 100 });
  cx.animate(label, { opacity: 0.5 }, { durationMs: 100 });
  cx.setItemEffects(root, { opacity: 0 }, undefined);
  cx.get(label).setText("1");
  cx.remove(button);
  cx.widgets.layout(cx.ui);
  const display = new Display();
  apply(cx.ui, display);
  expect(cx.viewport).toEqual([800, 600]);
  expect(cx.frame(label)).toEqual(rect(385, 295, 30, 10));
  expect(display.texts(100)).toEqual(["1"]);
  // The root, the label, and the item layer around the label.
  expect(display.layerCount).toBe(3);
});
