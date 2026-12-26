// Sliders: a value from 0 to 1, chosen by dragging a knob.

import { type Transition, checkTransition } from "../animation.ts";
import type { GestureEvent } from "../app.ts";
import { shadow } from "../effects.ts";
import { GestureValue, gestureTransition } from "../gesture.ts";
import type { LayerId } from "../layer-id.ts";
import type { SceneProxy } from "../scene-proxy.ts";
import { type Color, rect, rgba, sameColor } from "../values.ts";
import { Constraints, type Size, larger, size } from "./layout.ts";
import {
  type Borrowed,
  type EventCx,
  type LayoutCx,
  type Response,
  WidgetMut,
  type WidgetPointer,
  type WidgetView,
} from "./widget.ts";

/** Colors of a slider. */
export interface SliderStyle {
  /** The track to the right of the knob. */
  readonly track: Color;
  /** The track to the left of the knob, which shows the value. */
  readonly fill: Color;
  readonly knob: Color;
}

/** The knob's diameter, which is also the slider's height. */
export const KNOB_SIZE = 28;
/** The track's thickness. */
const TRACK_HEIGHT = 4;
/** The slider's width unless its sizing says otherwise. */
const DEFAULT_WIDTH = 200;

/** What a slider is made with, besides its value and its colors. */
export interface SliderOptions<Msg> {
  /** Makes the message to send with the new value when the value
   * changes. Left out, the slider sends none. */
  readonly onChange?: (value: number) => Msg;
}

/** The layers of a slider. */
interface Parts {
  /** The widget's root layer, the handle of the gesture value. */
  readonly root: LayerId;
  readonly track: LayerId;
  readonly fill: LayerId;
  readonly knob: LayerId;
}

/** `value` brought within 0 to 1, in single precision, as the protocol
 * carries it and the display reports it: a value that the app sets is
 * the same number as that value heard back from the display. */
function clamped(value: number): number {
  return Math.fround(Math.min(Math.max(value, 0), 1));
}

/**
 * Chooses a value from 0 to 1 by dragging a knob along a track, or by
 * pressing the track where the value should be. Sends a message each
 * time the value changes.
 *
 * The value is a gesture value: the display moves the knob and the fill
 * with the finger by itself, without waiting for the app, and tells the
 * app the value as it changes.
 */
export class Slider<Msg> implements WidgetView<Msg> {
  readonly onChange: ((value: number) => Msg) | undefined;
  private current: number;
  private colors: SliderStyle;
  private dragging = false;
  private width = 0;
  /** How the knob moves to a value the app sets, if it glides. */
  private transition: Transition | undefined;
  private layers: Parts | undefined;

  constructor(
    value: number,
    style: SliderStyle,
    options: SliderOptions<Msg> = {},
  ) {
    this.current = clamped(value);
    this.colors = style;
    this.onChange = options.onChange;
  }

  /** The value, from 0 to 1, as the app last heard or set it, in single
   * precision: 0.1 is read back as `Math.fround(0.1)`. */
  get value(): number {
    return this.current;
  }

  get style(): SliderStyle {
    return this.colors;
  }

  get isDragging(): boolean {
    return this.dragging;
  }

  /** Places the track, the fill, and the knob, and gives the root layer
   * the gesture value that moves the knob and stretches the fill. */
  private arrange(ui: SceneProxy): void {
    const parts = this.layers;
    if (!parts) {
      return;
    }
    const trackY = (KNOB_SIZE - TRACK_HEIGHT) / 2;
    const travel = larger(this.width - KNOB_SIZE, 0);
    const track = rect(KNOB_SIZE / 2, trackY, travel, TRACK_HEIGHT);
    ui.set(parts.track, { frame: track });
    // The fill covers the track, scaled from its left edge to end at the
    // knob's center.
    ui.set(parts.fill, { frame: track });
    ui.set(parts.knob, { frame: rect(0, 0, KNOB_SIZE, KNOB_SIZE) });
    const scaleX = (x: number) => {
      return { transform: { anchor: [0, 0.5], scale: [x, 1] } } as const;
    };
    const moveX = (x: number) => {
      return { transform: { translate: [x, 0, 0] } } as const;
    };
    // The knob's center follows the pointer. A slider too narrow to move
    // still needs two different ends.
    const start = KNOB_SIZE / 2;
    const end = start + larger(travel, 1);
    const gesture = GestureValue.horizontal(start, end, this.value)
      .bind(parts.fill, scaleX(0), scaleX(1))
      .bind(parts.knob, moveX(0), moveX(travel));
    const { transition } = this;
    const moving = transition ? gesture.transition(transition) : gesture;
    ui.setGestureValue(parts.root, moving);
  }

  /** Colors the track, the fill, and the knob, at once or with
   * `transition`. */
  private color(ui: SceneProxy, transition: Transition | undefined): void {
    const parts = this.layers;
    if (!parts) {
      return;
    }
    const { track, fill, knob } = this.style;
    const colors = [
      [parts.track, track],
      [parts.fill, fill],
      [parts.knob, knob],
    ] as const;
    for (const [layer, backgroundColor] of colors) {
      if (transition) {
        ui.animate(layer, { backgroundColor }, transition);
      } else {
        ui.set(layer, { backgroundColor });
      }
    }
  }

  mount(ui: SceneProxy, layer: LayerId): void {
    const rounded = { cornerRadius: TRACK_HEIGHT / 2 };
    const track = ui.createLayer(rounded);
    const fill = ui.createLayer(rounded);
    const knob = ui.createLayer({
      cornerRadius: KNOB_SIZE / 2,
      shadow: shadow(rgba(0, 0, 0, 0.3), 0, 1, 4),
    });
    ui.setChildren(layer, [track, fill, knob]);
    this.layers = { root: layer, track, fill, knob };
    this.color(ui, undefined);
  }

  measure(_cx: LayoutCx, constraints: Constraints): Size {
    return Constraints.constrain(constraints, size(DEFAULT_WIDTH, KNOB_SIZE));
  }

  place(cx: LayoutCx, size: Size): void {
    this.width = size.width;
    this.arrange(cx.ui);
  }

  pointer(_cx: EventCx<Msg>, event: WidgetPointer): Response {
    // The display drags the value; the slider only keeps the pointer
    // from reaching the widgets around it.
    return event.phase === "down" ? "capture" : "handled";
  }

  gesture(cx: EventCx<Msg>, event: GestureEvent): void {
    this.dragging = event.phase !== "ended";
    // Compared as the protocol carries them, in single precision.
    if (Math.fround(event.value) === this.value) {
      return;
    }
    this.current = Math.fround(event.value);
    if (this.onChange) {
      cx.send(this.onChange(event.value));
    }
  }

  /** Moves the knob to `value`, at once or with `transition`. Only for
   * the library's own use: see `SliderMut`. */
  moveTo(
    ui: SceneProxy,
    value: number,
    transition: Transition | undefined,
  ): void {
    const next = clamped(value);
    if (this.value !== next) {
      this.current = next;
      this.transition = transition;
      this.arrange(ui);
    }
  }

  /** Changes the colors, at once or with `transition`. Only for the
   * library's own use: see `SliderMut`. */
  restyle(
    ui: SceneProxy,
    style: SliderStyle,
    transition: Transition | undefined,
  ): void {
    this.colors = style;
    this.color(ui, transition);
  }

  edit(borrowed: Borrowed<Slider<Msg>>): SliderMut<Msg> {
    return new SliderMut(borrowed);
  }

  makeWidget(): Slider<Msg> {
    return new Slider(this.value, this.style, { onChange: this.onChange });
  }

  /**
   * The widget takes the value of the app's state. The display moves the
   * widget's value first and the state follows with each message, so the
   * two agree unless the app chose another value.
   *
   * With a transition, the knob glides to a value the app chose, and the
   * colors change with the transition too.
   */
  reconcileWidget(
    previous: Slider<Msg>,
    widget: SliderMut<Msg>,
    transition: Transition | undefined,
  ): void {
    const { value, style } = this;
    const keys = ["track", "fill", "knob"] as const;
    const restyled = keys.some(
      (key) => !sameColor(style[key], previous.style[key]),
    );
    if (transition) {
      widget.animateValue(value, transition);
    } else {
      widget.setValue(value);
    }
    if (restyled && transition) {
      widget.animateStyle(style, transition);
    } else if (restyled) {
      widget.setStyle(style);
    }
    widget.setOnChange(this.onChange);
  }
}

/** A slider borrowed from its tree, to change it. */
export class SliderMut<Msg> extends WidgetMut<Slider<Msg>> {
  /** Moves the knob to `value`, from 0 to 1, without sending a message.
   * While the slider is being dragged, the knob stays under the
   * finger. */
  setValue(value: number): void {
    this.widget.moveTo(this.ui, value, undefined);
  }

  /** Glides the knob to `value` with `transition`, without sending a
   * message. Only the transition's duration and easing are used. */
  animateValue(value: number, transition: Transition): void {
    checkTransition(transition);
    this.widget.moveTo(this.ui, value, gestureTransition(transition));
  }

  setStyle(style: SliderStyle): void {
    this.widget.restyle(this.ui, style, undefined);
  }

  /** Changes the colors with `transition`. */
  animateStyle(style: SliderStyle, transition: Transition): void {
    checkTransition(transition);
    this.widget.restyle(this.ui, style, transition);
  }

  /** Sets what makes the message the slider sends when its value
   * changes, or makes it send none. */
  setOnChange(onChange: ((value: number) => Msg) | undefined): void {
    this.state.onChange = onChange;
  }
}
