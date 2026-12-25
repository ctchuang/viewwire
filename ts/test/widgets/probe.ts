// A widget that logs the events it receives, for the tests of input.

import {
  type GestureEvent,
  LayerId,
  type PointerEvent,
  type PointerPhase,
  SceneProxy,
} from "../../src/index.ts";
import { Constraints, type Size, size } from "../../src/widgets/layout.ts";
import { Widgets } from "../../src/widgets/tree.ts";
import type {
  EventCx,
  LayoutCx,
  Response,
  Widget,
  WidgetPointer,
  WidgetRef,
} from "../../src/widgets/widget.ts";
import { Display } from "../display.ts";
import { apply } from "../helpers.ts";

/** Logs what it receives, and places its children at (`offset`,
 * `offset`). */
export class Probe implements Widget<string> {
  readonly size: Size;
  offset = 100;
  onPress: Response = "handled";
  /** Sends its name when a pointer it captured is released. */
  message = false;
  /** Takes pointers that move further right than this. */
  takePast: number | undefined;

  constructor(
    readonly name: string,
    side: number,
    private readonly log: string[],
  ) {
    this.size = size(side, side);
  }

  protected record(entry: string): void {
    this.log.push(entry);
  }

  measure(cx: LayoutCx): Size {
    for (const child of cx.children) {
      cx.measure(child, Constraints.loose(this.size));
    }
    return this.size;
  }

  place(cx: LayoutCx): void {
    for (const child of cx.children) {
      cx.place(child, this.offset, this.offset);
    }
  }

  pointer(cx: EventCx<string>, event: WidgetPointer): Response {
    const { phase, x, y, inside } = event;
    this.record(`${this.name} ${phase} ${x} ${y} ${inside}`);
    if (phase === "up" && this.message) {
      cx.send(this.name);
    }
    return phase === "down" ? this.onPress : "handled";
  }

  intercept(_cx: EventCx<string>, event: WidgetPointer): boolean {
    const past = this.takePast;
    const takes =
      event.phase === "move" && past !== undefined && event.x > past;
    if (takes) {
      this.record(`${this.name} takes`);
    }
    return takes;
  }

  gesture(cx: EventCx<string>, event: GestureEvent): void {
    cx.send(`${this.name} ${event.phase} ${event.value}`);
  }

  hover(_cx: EventCx<string>, inside: boolean): void {
    this.record(`${this.name} ${inside ? "enters" : "leaves"}`);
  }
}

/** A root probe filling the viewport, with a 50 by 50 child at (100,
 * 100). */
export class ProbeHarness {
  readonly ui = new SceneProxy();
  readonly display = new Display();
  readonly widgets = new Widgets<string>();
  readonly child: WidgetRef<Probe>;
  private entries: string[] = [];

  constructor(setUp: (root: Probe, child: Probe) => void = () => {}) {
    const root = new Probe("root", 800, this.entries);
    const child = new Probe("child", 50, this.entries);
    setUp(root, child);
    const { ui, widgets } = this;
    const rootId = widgets.add(ui, root);
    this.child = widgets.add(ui, child);
    widgets.setChildren(ui, rootId, [this.child]);
    widgets.setRoot(ui, rootId);
    widgets.layout(ui);
    apply(ui, this.display);
  }

  /** Sends a pointer event at (`x`, `y`), hit-tested by the display. */
  pointer(phase: PointerPhase, x: number, y: number): string[] {
    const hit = phase === "leave" ? 0 : this.display.hitTest(x, y, 0);
    const layer = LayerId.fromWire(hit);
    const event: PointerEvent = { phase, pointerId: 1, x, y, layer };
    return this.widgets.pointer(this.ui, event);
  }

  /** Takes what the probes logged. */
  log(): string[] {
    return this.entries.splice(0);
  }
}
