// Toggles: a switch that is on or off.

import type { Transition } from "../animation.ts";
import type { GestureEvent } from "../app.ts";
import { EASE_IN_OUT } from "../easing.ts";
import { shadow } from "../effects.ts";
import { GestureValue } from "../gesture.ts";
import type { LayerId } from "../layer-id.ts";
import type { SceneProxy } from "../scene-proxy.ts";
import { type Color, rect, rgba } from "../values.ts";
import { Constraints, type Size, size } from "./layout.ts";
import type {
  EventCx,
  LayoutCx,
  Response,
  Widget,
  WidgetPointer,
} from "./widget.ts";

/** Colors of a toggle. */
export interface ToggleStyle {
  readonly off: Color;
  readonly on: Color;
  readonly knob: Color;
}

const WIDTH = 52;
const HEIGHT = 32;
/** Space between the knob and the edges of the track. */
const INSET = 2;
const KNOB = HEIGHT - 2 * INSET;
/** How far the knob moves from off to on. */
const TRAVEL = WIDTH - 2 * INSET - KNOB;
/** The knob sliding across, and the track changing color. */
const SWITCH: Transition = { durationMs: 200, easing: EASE_IN_OUT };

/** What a toggle is made with, besides its state and its colors. */
export interface ToggleOptions<Msg> {
  /** Makes the message to send with the new state when the toggle
   * flips. Left out, the toggle sends none. */
  readonly onChange?: (on: boolean) => Msg;
}

/**
 * A switch that is on or off, and flips when tapped. Its knob can also
 * be dragged across. Sends a message with the new state each time it
 * flips.
 *
 * Its state is a gesture value with snap points at off and on: the
 * display flips it when tapped and moves the knob with a drag by itself,
 * without waiting for the app, and tells the app where it settled. The
 * app can set it back with `ToggleMut.setOn`.
 */
export class Toggle<Msg> implements Widget<Msg> {
  readonly onChange: ((on: boolean) => Msg) | undefined;
  private on: boolean;
  private colors: ToggleStyle;
  /** How the knob slides: its own unless an animated view gives one. */
  private transition = SWITCH;
  private layers: readonly [root: LayerId, knob: LayerId] | undefined;

  constructor(
    on: boolean,
    style: ToggleStyle,
    options: ToggleOptions<Msg> = {},
  ) {
    this.on = on;
    this.colors = style;
    this.onChange = options.onChange;
  }

  /** Whether the toggle is on, as the app last heard or set it. */
  get isOn(): boolean {
    return this.on;
  }

  get style(): ToggleStyle {
    return this.colors;
  }

  /** Gives the root layer the gesture value that moves the knob and
   * colors the track, at the current state. */
  private setGestureValue(ui: SceneProxy): void {
    if (!this.layers) {
      return;
    }
    const [root, knob] = this.layers;
    const moveX = (x: number) => {
      return { transform: { translate: [x, 0, 0] } } as const;
    };
    const start = INSET + KNOB / 2;
    const gesture = GestureValue.horizontal(
      start,
      start + TRAVEL,
      this.on ? 1 : 0,
    )
      .relative()
      .snapPoints([0, 1])
      .tapToNextSnapPoint()
      .transition(this.transition)
      .bind(knob, moveX(0), moveX(TRAVEL))
      .bind(
        root,
        { backgroundColor: this.colors.off },
        { backgroundColor: this.colors.on },
      );
    ui.setGestureValue(root, gesture);
  }

  mount(ui: SceneProxy, layer: LayerId): void {
    ui.set(layer, { cornerRadius: HEIGHT / 2 });
    const knob = ui.createLayer({
      frame: rect(INSET, INSET, KNOB, KNOB),
      backgroundColor: this.colors.knob,
      cornerRadius: KNOB / 2,
      shadow: shadow(rgba(0, 0, 0, 0.3), 0, 1, 3),
    });
    ui.setChildren(layer, [knob]);
    this.layers = [layer, knob];
    this.setGestureValue(ui);
  }

  measure(_cx: LayoutCx, constraints: Constraints): Size {
    return Constraints.constrain(constraints, size(WIDTH, HEIGHT));
  }

  pointer(_cx: EventCx<Msg>, event: WidgetPointer): Response {
    // The display flips and drags the value; the toggle only keeps the
    // pointer from reaching the widgets around it.
    return event.phase === "down" ? "capture" : "handled";
  }

  gesture(cx: EventCx<Msg>, event: GestureEvent): void {
    const on = event.value >= 0.5;
    if (event.phase !== "ended" || on === this.on) {
      return;
    }
    this.on = on;
    if (this.onChange) {
      cx.send(this.onChange(on));
    }
  }
}
