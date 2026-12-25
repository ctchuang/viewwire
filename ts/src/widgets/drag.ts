// The state of a drag.

import type { WidgetPointer } from "./widget.ts";

/** How far, in logical pixels, a pointer must move from where it went
 * down before a press becomes a drag, so that a tap with a shaking finger
 * stays a tap. */
export const DRAG_SLOP = 4;

/**
 * How a `Drag` changed. Positions are in the widget's coordinates.
 *
 * - `"pressed"`: a pointer went down over the widget.
 * - `"moved"`: the pointer moved, and has moved past the slop; `dx` and
 *   `dy` are from where it went down.
 * - `"released"`: the pointer went up; `dragged` if it had moved past the
 *   slop.
 * - `"cancelled"`: the pointer was cancelled, for example taken over by
 *   an ancestor.
 */
export type DragChange =
  | { readonly kind: "pressed"; readonly x: number; readonly y: number }
  | {
      readonly kind: "moved";
      readonly x: number;
      readonly y: number;
      readonly dx: number;
      readonly dy: number;
    }
  | {
      readonly kind: "released";
      readonly x: number;
      readonly y: number;
      readonly dragged: boolean;
    }
  | { readonly kind: "cancelled" };

/**
 * The state of a drag, for any widget that can be dragged, such as a
 * slider.
 *
 * One pointer presses the widget. Once it moves more than `DRAG_SLOP`
 * from where it went down, the press is a drag, and every movement is
 * reported, wherever it happens. Other pointers are ignored meanwhile. A
 * widget using it should capture the pointer when the press begins, so
 * that it sees the movements and the release outside its frame.
 */
export class Drag {
  private pointerId: number | undefined;
  private start: readonly [x: number, y: number] = [0, 0];
  private dragging = false;

  /** Whether a pointer is down on the widget. */
  get isPressed(): boolean {
    return this.pointerId !== undefined;
  }

  /** Whether the pointer that is down has moved past the slop. */
  get isDragging(): boolean {
    return this.dragging;
  }

  /** Follows a pointer event the widget received, and returns how the
   * drag changed, if it did. */
  pointer(event: WidgetPointer): DragChange | undefined {
    const { phase, x, y } = event;
    if (phase === "down" && this.pointerId === undefined && event.inside) {
      this.pointerId = event.pointerId;
      this.start = [x, y];
      this.dragging = false;
      return { kind: "pressed", x, y };
    }
    if (this.pointerId !== event.pointerId) {
      return undefined;
    }
    if (phase === "move") {
      const [dx, dy] = [x - this.start[0], y - this.start[1]];
      if (!this.dragging && Math.hypot(dx, dy) <= DRAG_SLOP) {
        return undefined;
      }
      this.dragging = true;
      return { kind: "moved", x, y, dx, dy };
    }
    if (phase === "up" || phase === "cancel") {
      const dragged = this.dragging;
      this.pointerId = undefined;
      this.start = [0, 0];
      this.dragging = false;
      return phase === "up"
        ? { kind: "released", x, y, dragged }
        : { kind: "cancelled" };
    }
    return undefined;
  }
}
