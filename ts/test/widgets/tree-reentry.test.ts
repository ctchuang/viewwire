// A widget is not laid out, or given an event, from inside one of its
// own methods, as in Rust, where the tree takes it out for the call.

import { expect, test } from "bun:test";
import { SceneProxy } from "../../src/index.ts";
import { type Size, size } from "../../src/widgets/layout.ts";
import { Widgets } from "../../src/widgets/tree.ts";
import type { Response, Widget } from "../../src/widgets/widget.ts";

/** A widget that does to its own tree, once, from inside the method
 * `inside`, what `again` does. */
class Reentrant implements Widget<never> {
  private left = 1;
  readonly ui = new SceneProxy();
  readonly widgets = new Widgets<never>();
  readonly id = this.widgets.add(this.ui, this);

  constructor(
    private readonly inside: "measure" | "place" | "pointer" | "tick",
    private readonly again: (widget: Reentrant) => void,
  ) {
    this.widgets.setRoot(this.ui, this.id);
  }

  private at(method: string): void {
    if (method === this.inside && this.left > 0) {
      this.left -= 1;
      this.again(this);
    }
  }

  /** A press on the widget. */
  press(): void {
    const layer = this.widgets.layer(this.id);
    const at = { pointerId: 1, x: 0, y: 0, layer };
    this.widgets.pointer(this.ui, { phase: "down", ...at });
  }

  /** Lays out the tree, the widget included. */
  layout(): void {
    this.widgets.setSizing(this.id, { width: this.left + 7, height: "fit" });
    this.widgets.layout(this.ui);
  }

  measure(): Size {
    this.at("measure");
    return size(10, 10);
  }

  place(): void {
    this.at("place");
  }

  pointer(): Response {
    this.at("pointer");
    return "handled";
  }

  tickInterval(): number {
    return 1000;
  }

  tick(): void {
    this.at("tick");
  }
}

const LAID_OUT = "a widget is laid out inside itself";
const HANDLES = "a widget handles an event inside itself";

test("a widget is not laid out while it is laid out", () => {
  const layout = (widget: Reentrant) => widget.layout();
  expect(() => new Reentrant("measure", layout).layout()).toThrow(LAID_OUT);
  expect(() => new Reentrant("place", layout).layout()).toThrow(LAID_OUT);
});

test("a widget is not laid out while it handles an event", () => {
  const layout = (widget: Reentrant) => widget.layout();
  expect(() => new Reentrant("pointer", layout).press()).toThrow(LAID_OUT);
  const ticked = new Reentrant("tick", layout);
  expect(() => ticked.widgets.tick(ticked.ui)).toThrow(LAID_OUT);
});

test("a widget handles no event while it handles one or is laid out", () => {
  const press = (widget: Reentrant) => widget.press();
  expect(() => new Reentrant("pointer", press).press()).toThrow(HANDLES);
  expect(() => new Reentrant("measure", press).layout()).toThrow(HANDLES);
  const tick = (widget: Reentrant) => widget.widgets.tick(widget.ui);
  expect(() => new Reentrant("pointer", tick).press()).toThrow(HANDLES);
});

test("a widget that threw can be called again", () => {
  const widget = new Reentrant("pointer", (widget) => widget.press());
  expect(() => widget.press()).toThrow(HANDLES);
  widget.press();
  widget.layout();
  // The root fills the viewport.
  expect(widget.widgets.frame(widget.id).width).toBe(800);
});
