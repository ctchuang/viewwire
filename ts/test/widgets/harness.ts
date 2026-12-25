// What the tests of the widget tree share.

import { SceneProxy, type Transition, easing, hex } from "../../src/index.ts";
import { Constraints, type Size, size } from "../../src/widgets/layout.ts";
import { Widgets } from "../../src/widgets/tree.ts";
import type {
  LayoutCx,
  Widget,
  WidgetId,
  WidgetRef,
} from "../../src/widgets/widget.ts";
import { Display } from "../display.ts";
import { encode } from "../helpers.ts";

/** Wants to be `size`, and counts how often it is measured. */
export class Leaf implements Widget<never> {
  size: Size;
  measures = 0;

  constructor(width: number, height: number) {
    this.size = size(width, height);
  }

  measure(): Size {
    this.measures += 1;
    return this.size;
  }
}

export const A_SECOND: Transition = { durationMs: 1000, easing: easing.LINEAR };

/** Lines its children up from left to right, at the top. */
export class Pile implements Widget<never> {
  measure(cx: LayoutCx, constraints: Constraints): Size {
    let [width, height] = [0, 0];
    for (const child of cx.children) {
      const measured = cx.measure(child, Constraints.loosen(constraints));
      width += measured.width;
      height = Math.max(height, measured.height);
    }
    return size(width, height);
  }

  place(cx: LayoutCx): void {
    let x = 0;
    for (const child of cx.children) {
      cx.place(child, x, 0);
      x += cx.size(child).width;
    }
  }
}

/** A tree of widgets that send nothing, and the display it is shown on. */
export class Harness {
  readonly ui = new SceneProxy();
  readonly display = new Display();
  readonly widgets = new Widgets<never>();

  add<T extends Widget<never>>(widget: T): WidgetRef<T> {
    return this.widgets.add(this.ui, widget);
  }

  setChildren(parent: WidgetId, children: readonly WidgetId[]): void {
    this.widgets.setChildren(this.ui, parent, children);
  }

  /** A root pile holding leaves of the given widths, 10 high. */
  pile(widths: number[]): [WidgetRef<Pile>, WidgetRef<Leaf>[]] {
    const pile = this.add(new Pile());
    const leaves = widths.map((width) => this.add(new Leaf(width, 10)));
    this.setChildren(pile, leaves);
    this.widgets.setRoot(this.ui, pile);
    return [pile, leaves];
  }

  /** A root pile of blue leaves of the given widths, which slides its
   * children, and fades them in and out. */
  fadingPile(widths: number[]): [WidgetRef<Pile>, WidgetRef<Leaf>[]] {
    const [pile, leaves] = this.pile(widths);
    this.widgets.setLayoutTransition(pile, A_SECOND);
    this.widgets.setItemEffects(this.ui, pile, { opacity: 0 }, { opacity: 0 });
    for (const leaf of leaves) {
      this.paint(leaf, 0x0000ff);
    }
    return [pile, leaves];
  }

  paint(id: WidgetId, color: number): void {
    this.widgets.setStyle(this.ui, id, { backgroundColor: hex(color) });
  }

  /** How opaque what is drawn in `color` is at `now`, if anything is. */
  alpha(color: number, now: number): number | undefined {
    const { red, green, blue } = hex(color);
    const wanted = [red, green, blue].join();
    const fills = this.display
      .draw(now)
      .filter((drawn) => drawn.kind === "fill");
    return fills.find((fill) => fill.color?.slice(0, 3).join() === wanted)
      ?.color?.[3];
  }

  /** Lays out and applies the changes to the display; returns whether
   * there were any. */
  sync(): boolean {
    this.widgets.layout(this.ui);
    const transaction = this.ui.takeTransaction();
    if (transaction) {
      this.display.apply(encode(transaction), 0);
    }
    return transaction !== undefined;
  }

  /** The layer at `x` in the top row at `now`, or 0. */
  at(x: number, now: number): number {
    return this.display.hitTest(x, 5, now);
  }

  measures(leaf: WidgetRef<Leaf>): number {
    return this.widgets.widget(leaf).measures;
  }
}
