// Scroll views: a part of some content, which the display scrolls.

import type { GestureEvent } from "../app.ts";
import { Deceleration, GestureValue } from "../gesture.ts";
import type { LayerId } from "../layer-id.ts";
import type { SceneProxy } from "../scene-proxy.ts";
import { DRAG_SLOP } from "./drag.ts";
import {
  Constraints,
  type Size,
  Size as Sizes,
  larger,
  size,
} from "./layout.ts";
import {
  type EventCx,
  type LayoutCx,
  type Response,
  type WidgetPointer,
  type Widget,
} from "./widget.ts";

declare const brand: unique symbol;

/** Names a scroll view, so that an app made of views can scroll it with
 * a command: the app makes one, keeps it in its state, gives it to the
 * view as its `id`, and to `Commands.scrollTo`. No two are equal. */
export type ScrollId = number & { readonly [brand]: "ScrollId" };

let nextScrollId = 1;

export const ScrollId = {
  /** Makes an ID that no other scroll view has. */
  create(): ScrollId {
    const id = nextScrollId as ScrollId;
    nextScrollId += 1;
    return id;
  },
};

/** What a scroll view is made with, besides its axis. */
export interface ScrollOptions {
  /** Names the view, for `Commands.scrollTo`. */
  readonly id?: ScrollId;
}

/** `value` brought within 0 to `most`. */
function within(value: number, most: number): number {
  return Math.min(Math.max(value, 0), most);
}

/**
 * Shows a part of its child, the content, which a finger, a mouse, or a
 * wheel scrolls along one axis.
 *
 * The view clips the content to its frame. Across the axis, the content
 * is measured within the view's constraints; along it, it takes the
 * length it needs, and the view takes as much of that as its constraints
 * allow.
 *
 * The offset is a gesture value: the display scrolls the content by
 * itself, with momentum after a fling, without waiting for the app, and
 * tells the app where it will stop. Content dragged or flung beyond an
 * end follows on a rubber band and springs back, unless it all fits in
 * the view. The content's transform is the offset, so its own transform
 * is not shown. A press on the content goes to it as usual, unless the
 * pointer moves beyond `DRAG_SLOP` along the axis, which makes it a
 * scroll: the content's widgets then get a cancellation.
 */
export class ScrollView implements Widget<never> {
  /** `"vertical"` for a view that scrolls up and down, `"horizontal"`
   * for one that scrolls left and right. */
  readonly axis: "vertical" | "horizontal";
  /** The ID the view was given, if any. */
  readonly scrollId: ScrollId | undefined;
  private scrolled = 0;
  private reach = 0;
  private layer: LayerId | undefined;
  /** The view's length along its axis: how far its rubber band
   * stretches. */
  private length = 0;
  /** The content's layer and the range, offset, and length last sent
   * with it. */
  private sent: [LayerId, number, number, number] | undefined;
  /** Where each pointer that may start a scroll went down. */
  private readonly presses = new Map<number, readonly [number, number]>();

  constructor(axis: "vertical" | "horizontal", options: ScrollOptions = {}) {
    this.axis = axis;
    this.scrollId = options.id;
  }

  /** How far the content is scrolled, in logical pixels, as the app
   * last heard: where the display said it will stop. */
  get offset(): number {
    return this.scrolled;
  }

  /** How far the content can be scrolled, in logical pixels: the
   * content's length less the view's. */
  get range(): number {
    return this.reach;
  }

  private along(size: Size): number {
    return this.axis === "vertical" ? size.height : size.width;
  }

  /** Gives the view's layer the gesture value that moves `content`, if
   * it changed since it was last sent. */
  private send(ui: SceneProxy, content: LayerId): void {
    const { layer, reach, scrolled, length } = this;
    const sent = [content, reach, scrolled, length] as const;
    const same = this.sent?.every((value, index) => value === sent[index]);
    if (layer === undefined || same) {
      return;
    }
    this.sent = [...sent];
    const vertical = this.axis === "vertical";
    const shift = (by: number) => {
      const translate = vertical
        ? ([0, by, 0] as const)
        : ([by, 0, 0] as const);
      return { transform: { translate } };
    };
    // Dragging toward the start scrolls toward the end. Content that
    // fits does not move, but the range must not be empty.
    const end = -larger(reach, 1);
    const value = reach > 0 ? scrolled / reach : 0;
    const gesture = (
      vertical
        ? GestureValue.vertical(0, end, value)
        : GestureValue.horizontal(0, end, value)
    )
      .relative()
      .momentum(Deceleration.NORMAL)
      .wheel()
      .rubberBand(length)
      .bind(content, shift(0), shift(-reach));
    ui.setGestureValue(layer, gesture);
  }

  mount(ui: SceneProxy, layer: LayerId): void {
    ui.set(layer, { clipsChildren: true });
    this.layer = layer;
  }

  /** Throws if the view has more than one child. */
  measure(cx: LayoutCx, constraints: Constraints): Size {
    const [content, ...others] = cx.children;
    if (others.length > 0) {
      throw new Error("a scroll view has one child");
    }
    if (content === undefined) {
      return Constraints.constrain(constraints, Sizes.ZERO);
    }
    const { max } = constraints;
    const unbounded =
      this.axis === "vertical"
        ? size(max.width, Infinity)
        : size(Infinity, max.height);
    const measured = cx.measure(content, Constraints.loose(unbounded));
    return Constraints.constrain(constraints, measured);
  }

  place(cx: LayoutCx, size: Size): void {
    const [content] = cx.children;
    if (content === undefined) {
      return;
    }
    cx.place(content, 0, 0);
    this.length = this.along(size);
    this.reach = larger(this.along(cx.size(content)) - this.length, 0);
    this.scrolled = within(this.scrolled, this.reach);
    this.send(cx.ui, cx.childLayer(content));
  }

  intercept(_cx: EventCx<never>, event: WidgetPointer): boolean {
    const press = this.presses.get(event.pointerId);
    if (event.phase === "down") {
      this.presses.set(event.pointerId, [event.x, event.y]);
      return false;
    }
    if (event.phase !== "move") {
      this.presses.delete(event.pointerId);
      return false;
    }
    if (!press) {
      return false;
    }
    const vertical = this.axis === "vertical";
    const moved = vertical ? event.y - press[1] : event.x - press[0];
    // The display is scrolling: the content's press is over.
    const scrolls = Math.abs(moved) > DRAG_SLOP;
    if (scrolls) {
      this.presses.delete(event.pointerId);
    }
    return scrolls;
  }

  pointer(_cx: EventCx<never>, event: WidgetPointer): Response {
    // The display scrolls; the view only keeps the pointer from reaching
    // the widgets around it.
    return event.phase === "down" ? "capture" : "handled";
  }

  gesture(_cx: EventCx<never>, event: GestureEvent): void {
    // In pixels, as the display measured it: the range may have changed
    // since, when the content did.
    this.scrolled = within(event.value * event.span, this.reach);
    if (this.sent) {
      // What the display has already: no need to send it back.
      this.sent[2] = this.scrolled;
    }
  }
}
