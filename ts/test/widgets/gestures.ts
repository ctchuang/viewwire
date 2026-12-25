// What the tests of widgets that the display moves share: the display
// follows each pointer event by itself, and tells the widgets the
// gesture values that changed.

import {
  type GestureEvent,
  LayerId,
  type PointerEvent,
  type PointerPhase,
  SceneProxy,
} from "../../src/index.ts";
import { Widgets } from "../../src/widgets/tree.ts";
import { Display } from "../display.ts";
import { apply } from "../helpers.ts";

export type Point = readonly [x: number, y: number];

/** A tree of widgets that send `Msg`, on a display that drags gesture
 * values. */
export class Gestures<Msg> {
  readonly ui = new SceneProxy();
  readonly display = new Display();
  readonly widgets = new Widgets<Msg>();

  /** Lays out, and applies the changes to the display at `now`. */
  sync(now = 0): void {
    this.widgets.layout(this.ui);
    apply(this.ui, this.display, now);
  }

  /** What the display does with a pointer event by itself, at `now`. */
  displayPointer(phase: PointerPhase, [x, y]: Point, now = 0): void {
    const layer = this.display.hitTest(x, y, now);
    this.display.pointer(phase, 1, layer, x, y, now);
  }

  /** The event as the display reports it to the app at `now`. */
  event(phase: PointerPhase, [x, y]: Point, now = 0): PointerEvent {
    const layer = LayerId.fromWire(this.display.hitTest(x, y, now));
    return { phase, pointerId: 1, x, y, layer };
  }

  /** Tells the widgets the gesture values the display changed, and
   * returns the messages they sent. */
  gestures(): Msg[] {
    return this.display.takeGestureEvents().flatMap((reported) => {
      const layer = LayerId.fromWire(reported.layer);
      if (layer === undefined) {
        throw new Error("a gesture event names a layer");
      }
      const event: GestureEvent = { ...reported, layer };
      return this.widgets.gesture(this.ui, event);
    });
  }
}
