// Gesture values: numbers that the display changes while a pointer drags.

import {
  type Transition,
  checkTransition,
  playsOnceAtOnce,
} from "./animation.ts";
import type { LayerId } from "./layer-id.ts";
import { type Props, isLook, setTheSame } from "./props.ts";

/** The most layers one gesture value binds, as the display allows. */
const MAX_BINDINGS = 16;
/** The most snap points one gesture value has, as the display allows. */
const MAX_SNAP_POINTS = 16;

/** How fast a released gesture value slows down: the fraction of its speed
 * it keeps each millisecond. */
export class Deceleration {
  /** Ordinary scrolling. */
  static readonly NORMAL = new Deceleration(0.998);
  /** Stops sooner, as for a picker. */
  static readonly FAST = new Deceleration(0.99);

  readonly rate: number;

  /** Keeps `rate` of the speed each millisecond. Throws if `rate` is not
   * from 0.9 to below 1. */
  constructor(rate: number) {
    // Compared as the protocol carries it, in single precision.
    const sent = Math.fround(rate);
    if (!(sent >= Math.fround(0.9) && sent < 1)) {
      throw new Error("a deceleration rate is from 0.9 to below 1");
    }
    this.rate = rate;
  }
}

/** A layer that follows a gesture value, with what it shows at the
 * value's two ends. */
export interface GestureBinding {
  readonly layer: LayerId;
  readonly atStart: Props;
  readonly atEnd: Props;
}

/** What a `GestureValue` holds. */
interface State {
  readonly vertical: boolean;
  readonly start: number;
  readonly end: number;
  readonly value: number;
  readonly bindings: readonly GestureBinding[];
  readonly relative: boolean;
  readonly snapPoints: readonly number[];
  readonly tapToNext: boolean;
  readonly transition: Transition | undefined;
  readonly decelerationRate: number;
  readonly wheel: boolean;
  readonly rubberBand: number;
}

/** A number from 0 to 1 that the display changes by itself while a pointer
 * drags on a layer, its handle, and that bound layers follow. See
 * `SceneProxy.setGestureValue`. It is not changed once made: each method
 * returns a new one. */
export class GestureValue {
  /** What was asked for, for `SceneProxy` to send. */
  readonly state: State;

  private constructor(state: State) {
    this.state = Object.freeze(state);
    Object.freeze(this);
  }

  /** A value that follows the pointer's x in the handle's coordinates: 0
   * at `start`, 1 at `end`, clamped beyond them. Throws if `start` and
   * `end` are equal or not finite. */
  static horizontal(start: number, end: number, value: number): GestureValue {
    return GestureValue.along(false, start, end, value);
  }

  /** A value that follows the pointer's y, as `GestureValue.horizontal`
   * follows its x. */
  static vertical(start: number, end: number, value: number): GestureValue {
    return GestureValue.along(true, start, end, value);
  }

  private static along(
    vertical: boolean,
    start: number,
    end: number,
    value: number,
  ): GestureValue {
    // Compared as the protocol carries them, in single precision.
    const [from, to] = [Math.fround(start), Math.fround(end)];
    if (!(Number.isFinite(from) && Number.isFinite(to) && from !== to)) {
      throw new Error("a gesture value needs two different finite ends");
    }
    return new GestureValue({
      vertical,
      start,
      end,
      value: Number.isNaN(value) ? 0 : Math.min(Math.max(value, 0), 1),
      bindings: Object.freeze([]),
      relative: false,
      snapPoints: Object.freeze([]),
      tapToNext: false,
      transition: undefined,
      decelerationRate: 0,
      wheel: false,
      rubberBand: 0,
    });
  }

  private with(changes: Partial<State>): GestureValue {
    return new GestureValue({ ...this.state, ...changes });
  }

  /** Makes the value move on when released while moving, slowing down as
   * `deceleration` says, as scrolling does. With snap points, it settles
   * on the one nearest where it would stop. */
  momentum(deceleration: Deceleration): GestureValue {
    return this.with({ decelerationRate: deceleration.rate });
  }

  /** Makes a wheel, or a trackpad's scrolling, over the handle move the
   * value, as dragging the pointer the other way would. */
  wheel(): GestureValue {
    return this.with({ wheel: true });
  }

  /** Lets a pointer pull the value beyond its ends, by `length` logical
   * pixels at most, ever less the further it goes; released there, the
   * value springs back, and a fling that reaches an end bounces. The
   * bound layers move beyond what they show at the ends. The app still
   * hears only values from 0 to 1. For a scroll view, the length is the
   * view's along its axis. Throws if `length` is negative or not finite. */
  rubberBand(length: number): GestureValue {
    if (!(Number.isFinite(Math.fround(length)) && length >= 0)) {
      throw new Error("a rubber band's length is not negative");
    }
    return this.with({ rubberBand: length });
  }

  /** Makes the value move with the pointer from where it is, as far as
   * the pointer moves, instead of jumping to the pointer. */
  relative(): GestureValue {
    return this.with({ relative: true });
  }

  /** Makes the value settle on the nearest of `points`, from 0 to 1, when
   * its pointer is released. Throws if a point is outside 0 to 1, or
   * there are more than 16. */
  snapPoints(points: readonly number[]): GestureValue {
    if (!points.every((point) => point >= 0 && point <= 1)) {
      throw new Error("snap points are from 0 to 1");
    }
    if (points.length > MAX_SNAP_POINTS) {
      throw new Error(
        `a gesture value has at most ${MAX_SNAP_POINTS} snap points`,
      );
    }
    return this.with({ snapPoints: Object.freeze([...points]) });
  }

  /** Makes a tap move the value to the next snap point, wrapping from the
   * highest to the lowest, as a toggle flips, instead of settling on the
   * nearest. */
  tapToNextSnapPoint(): GestureValue {
    return this.with({ tapToNext: true });
  }

  /** How the value moves when no pointer drags it: settling on a snap
   * point, and to a value set later. Without one, it moves at once.
   * Throws if the transition has a delay, repeats, or reverses. */
  transition(transition: Transition): GestureValue {
    checkTransition(transition);
    if (!playsOnceAtOnce(transition)) {
      throw new Error(
        "a gesture value's transition plays once, without a delay",
      );
    }
    return this.with({ transition: Object.freeze({ ...transition }) });
  }

  /** Makes `layer` show `atStart` when the value is 0 and `atEnd` when it
   * is 1, interpolated in between, instead of its own values for those
   * properties. Throws if the two set different properties, or anything a
   * look may not set (see `Look`), or if this is the 17th binding. */
  bind(layer: LayerId, atStart: Props, atEnd: Props): GestureValue {
    if (!(isLook(atStart) && isLook(atEnd))) {
      throw new Error(
        "a binding sets only opacity, background color, text color, transform, and shadow",
      );
    }
    if (!setTheSame(atStart, atEnd)) {
      throw new Error("a binding sets the same properties at both ends");
    }
    const bindings = this.state.bindings;
    if (bindings.length >= MAX_BINDINGS) {
      throw new Error(`a gesture value binds at most ${MAX_BINDINGS} layers`);
    }
    // Copies, which nothing can change: what was checked is what is
    // sent, whatever the caller does with its own objects afterwards.
    const binding = Object.freeze({
      layer,
      atStart: Object.freeze({ ...atStart }),
      atEnd: Object.freeze({ ...atEnd }),
    });
    return this.with({ bindings: Object.freeze([...bindings, binding]) });
  }
}

/** The part of `transition` that a gesture value can take: its duration
 * and easing, played once without a delay. */
export function gestureTransition(transition: Transition): Transition {
  return { durationMs: transition.durationMs, easing: transition.easing };
}
