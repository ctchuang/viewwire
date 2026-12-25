// The state of a tap.

import type { WidgetPointer } from "./widget.ts";

/** How a `Press` changed: it was pressed, or the press ended, `tapped`
 * if it was released over the widget. */
export type PressChange =
  | { readonly kind: "pressed" }
  | { readonly kind: "released"; readonly tapped: boolean };

/**
 * The state of a tap, for any widget that can be tapped.
 *
 * One pointer presses the widget; releasing it over the widget completes
 * the tap, and releasing it elsewhere, or a cancellation, abandons it.
 * Other pointers are ignored while it is pressed. A widget using it
 * should capture the pointer when the press begins, so that it sees the
 * release wherever it happens.
 */
export class Press {
  private pointerId: number | undefined;

  get isPressed(): boolean {
    return this.pointerId !== undefined;
  }

  /** Follows a pointer event the widget received, and returns how the
   * press changed, if it did. */
  pointer(event: WidgetPointer): PressChange | undefined {
    const { phase, pointerId, inside } = event;
    if (phase === "down" && this.pointerId === undefined && inside) {
      this.pointerId = pointerId;
      return { kind: "pressed" };
    }
    if (
      (phase === "up" || phase === "cancel") &&
      this.pointerId === pointerId
    ) {
      this.pointerId = undefined;
      return { kind: "released", tapped: phase === "up" && inside };
    }
    return undefined;
  }
}
