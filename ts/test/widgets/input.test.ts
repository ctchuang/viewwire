import { expect, test } from "bun:test";
import {
  LayerId,
  type PointerEvent,
  SceneProxy,
  rect,
} from "../../src/index.ts";
import { type Size, size } from "../../src/widgets/layout.ts";
import { Widgets } from "../../src/widgets/tree.ts";
import type {
  EventCx,
  Response,
  Widget,
  WidgetPointer,
} from "../../src/widgets/widget.ts";
import { Display } from "../display.ts";
import { apply } from "../helpers.ts";

/** Remembers the layer of each event it gets. */
class Layered implements Widget<never> {
  readonly seen: (LayerId | undefined)[] = [];

  mount(ui: SceneProxy, layer: LayerId): void {
    const inner = ui.createLayer({ frame: rect(0, 0, 10, 10) });
    ui.setChildren(layer, [inner]);
  }

  measure(): Size {
    return size(100, 100);
  }

  pointer(_cx: EventCx<never>, event: WidgetPointer): Response {
    this.seen.push(event.layer);
    return "capture";
  }
}

test("a widget sees which of its layers was hit", () => {
  const ui = new SceneProxy();
  const widgets = new Widgets<never>();
  const widget = widgets.add(ui, new Layered());
  widgets.setRoot(ui, widget);
  widgets.layout(ui);
  const display = new Display();
  apply(ui, display);
  for (const [phase, x] of [
    ["down", 5],
    ["up", 50],
  ] as const) {
    const layer = LayerId.fromWire(display.hitTest(x, 5, 0));
    const event: PointerEvent = { phase, pointerId: 1, x, y: 5, layer };
    widgets.pointer(ui, event);
  }
  const root = widgets.layer(widget);
  const [first, second] = widgets.widget(widget).seen;
  expect(widgets.widget(widget).seen).toHaveLength(2);
  expect(first).not.toBe(root);
  expect(first !== undefined && ui.isWithin(first, root)).toBe(true);
  expect(second).toBe(root);
});
