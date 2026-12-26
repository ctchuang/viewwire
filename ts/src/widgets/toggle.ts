// Toggles: a switch that is on or off.

import {
  type Transition,
  checkTransition,
  sameTransition,
} from "../animation.ts";
import type { GestureEvent } from "../app.ts";
import { EASE_IN_OUT } from "../easing.ts";
import { shadow } from "../effects.ts";
import { GestureValue, gestureTransition } from "../gesture.ts";
import type { LayerId } from "../layer-id.ts";
import type { SceneProxy } from "../scene-proxy.ts";
import { type Color, rect, rgba, sameColor } from "../values.ts";
import { Constraints, type Size, size } from "./layout.ts";
import {
  type Borrowed,
  type EventCx,
  type LayoutCx,
  type Response,
  WidgetMut,
  type WidgetPointer,
  type WidgetView,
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
export class Toggle<Msg> implements WidgetView<Msg> {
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

  /** Turns the toggle on or off, sliding the knob with `transition`.
   * Only for the library's own use: see `ToggleMut`. */
  slide(ui: SceneProxy, on: boolean, transition: Transition): void {
    if (this.on !== on || !sameTransition(this.transition, transition)) {
      this.on = on;
      this.transition = transition;
      this.setGestureValue(ui);
    }
  }

  /** Changes the colors, the knob's at once or with `transition`. Only
   * for the library's own use: see `ToggleMut`. */
  restyle(
    ui: SceneProxy,
    style: ToggleStyle,
    transition: Transition | undefined,
  ): void {
    this.colors = style;
    const knob = this.layers?.[1];
    if (knob !== undefined && transition) {
      ui.animate(knob, { backgroundColor: style.knob }, transition);
    } else if (knob !== undefined) {
      ui.set(knob, { backgroundColor: style.knob });
    }
    this.setGestureValue(ui);
  }

  edit(borrowed: Borrowed<Toggle<Msg>>): ToggleMut<Msg> {
    return new ToggleMut(borrowed);
  }

  makeWidget(): Toggle<Msg> {
    return new Toggle(this.on, this.style, { onChange: this.onChange });
  }

  /**
   * The widget takes the value of the app's state. The display moves the
   * widget's value first and the state follows with each message, so the
   * two agree unless the app chose another value.
   *
   * With a transition, the knob slides with it, and the knob's color
   * changes with it.
   */
  reconcileWidget(
    previous: Toggle<Msg>,
    widget: ToggleMut<Msg>,
    transition: Transition | undefined,
  ): void {
    const { style } = this;
    const keys = ["off", "on", "knob"] as const;
    const restyled = keys.some(
      (key) => !sameColor(style[key], previous.style[key]),
    );
    if (transition) {
      widget.animateOn(this.on, transition);
    } else {
      widget.setOn(this.on);
    }
    if (restyled && transition) {
      widget.animateStyle(style, transition);
    } else if (restyled) {
      widget.setStyle(style);
    }
    widget.setOnChange(this.onChange);
  }
}

/** A toggle borrowed from its tree, to change it. */
export class ToggleMut<Msg> extends WidgetMut<Toggle<Msg>> {
  /** Turns the toggle on or off, without sending a message. The knob
   * slides there, unless a finger holds it. */
  setOn(on: boolean): void {
    this.widget.slide(this.ui, on, SWITCH);
  }

  /** Turns the toggle on or off as `setOn` does, sliding the knob with
   * `transition` instead of the toggle's own; flips and releases then
   * slide with it too. Only the transition's duration and easing are
   * used. */
  animateOn(on: boolean, transition: Transition): void {
    checkTransition(transition);
    this.widget.slide(this.ui, on, gestureTransition(transition));
  }

  setStyle(style: ToggleStyle): void {
    this.widget.restyle(this.ui, style, undefined);
  }

  /** Changes the colors, the knob's with `transition`. The track takes
   * its colors from the gesture value, which changes at once. */
  animateStyle(style: ToggleStyle, transition: Transition): void {
    checkTransition(transition);
    this.widget.restyle(this.ui, style, transition);
  }

  /** Sets what makes the message the toggle sends when it flips, or
   * makes it send none. */
  setOnChange(onChange: ((on: boolean) => Msg) | undefined): void {
    this.state.onChange = onChange;
  }
}
