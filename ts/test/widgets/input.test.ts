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
import { ProbeHarness } from "./probe.ts";

test("a captured pointer stays with its widget wherever it goes", () => {
  const harness = new ProbeHarness((root, child) => {
    root.onPress = "ignored";
    child.onPress = "capture";
  });
  harness.pointer("down", 110, 120);
  harness.pointer("move", 500, 500);
  harness.pointer("up", 500, 500);
  expect(harness.log()).toEqual([
    "child down 10 20 true",
    "child move 400 400 false",
    "child up 400 400 false",
  ]);
});

test("an ignored press goes to the parent", () => {
  const harness = new ProbeHarness((root, child) => {
    root.onPress = "capture";
    child.onPress = "ignored";
  });
  harness.pointer("down", 110, 120);
  harness.pointer("up", 110, 120);
  expect(harness.log()).toEqual([
    "child down 10 20 true",
    "root down 110 120 true",
    "root up 110 120 true",
  ]);
});

test("a handled press is not captured", () => {
  const harness = new ProbeHarness();
  harness.pointer("down", 110, 120);
  harness.pointer("up", 110, 120);
  expect(harness.log()).toEqual(["child down 10 20 true"]);
});

test("widgets send messages to the app", () => {
  const harness = new ProbeHarness((_root, child) => {
    child.onPress = "capture";
    child.message = true;
  });
  expect(harness.pointer("down", 110, 110)).toEqual([]);
  expect(harness.pointer("up", 110, 110)).toEqual(["child"]);
});

test("a pointer that is not down enters and leaves widgets", () => {
  const harness = new ProbeHarness();
  harness.pointer("move", 110, 110);
  expect(harness.log()).toEqual([
    "root enters",
    "child enters",
    "child move 10 10 true",
  ]);
  harness.pointer("move", 300, 300);
  expect(harness.log()).toEqual(["child leaves", "root move 300 300 true"]);
  harness.pointer("leave", 0, 0);
  expect(harness.log()).toEqual(["root leaves"]);
});

test("an ancestor takes over a captured pointer", () => {
  const harness = new ProbeHarness((root, child) => {
    root.takePast = 200;
    child.onPress = "capture";
  });
  harness.pointer("down", 110, 110);
  harness.pointer("move", 140, 110);
  harness.pointer("move", 250, 110);
  harness.pointer("up", 250, 110);
  expect(harness.log()).toEqual([
    "child down 10 10 true",
    "child move 40 10 true",
    "root takes",
    "child cancel 150 10 false",
    "root up 250 110 true",
  ]);
});

test("a gesture event goes to the widget that owns its handle", () => {
  const harness = new ProbeHarness();
  const { ui, widgets } = harness;
  // A layer the child made itself, as the handle of a gesture value.
  const handle = ui.createLayer();
  ui.setChildren(widgets.layer(harness.child), [handle]);
  const event = { layer: handle, value: 0.5, span: 100 };
  expect(widgets.gesture(ui, { ...event, phase: "changed" })).toEqual([
    "child changed 0.5",
  ]);
  ui.remove(handle);
  expect(widgets.gesture(ui, { ...event, phase: "ended" })).toEqual([]);
});

test("a removed widget loses its pointers", () => {
  const harness = new ProbeHarness((_root, child) => {
    child.onPress = "capture";
    child.message = true;
  });
  harness.pointer("move", 110, 110);
  harness.pointer("down", 110, 110);
  harness.widgets.remove(harness.ui, harness.child);
  harness.log();
  expect(harness.pointer("up", 110, 110)).toEqual([]);
  harness.pointer("leave", 0, 0);
  expect(harness.log()).toEqual(["root leaves"]);
});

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

test("a widget removed while a pointer leaves is not told", () => {
  const harness: ProbeHarness = new ProbeHarness((_root, child) => {
    // The child takes the whole tree with it when the pointer leaves it.
    child.hover = (_cx, inside) => {
      const { ui, widgets } = harness;
      if (!inside && widgets.root !== undefined) {
        widgets.remove(ui, widgets.root);
      }
    };
  });
  harness.pointer("move", 110, 110);
  expect(harness.log()).toEqual(["root enters", "child move 10 10 true"]);
  expect(harness.pointer("leave", 0, 0)).toEqual([]);
  expect(harness.log()).toEqual([]);
  expect(harness.widgets.isEmpty).toBe(true);
});
