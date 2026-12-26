// The timing of animations, and the values they pass through.

import { LINEAR } from "./easing.ts";
import type { Props } from "./props.ts";
import type { CubicBezier } from "./values.ts";

/** Timing of an animation. */
export interface Transition {
  /** How long one play takes, in milliseconds. */
  readonly durationMs: number;
  /** How long to wait before the first play, in milliseconds; 0 by
   * default. */
  readonly delayMs?: number;
  /** Linear if absent. */
  readonly easing?: CubicBezier;
  /** How many times it plays in all, at least 1, or `"forever"`: until it
   * is replaced, or the property is set. Once by default. */
  readonly plays?: number | "forever";
  /** Whether each play goes to the target and back, taking twice the
   * duration; the layer is left at the start value. */
  readonly autoreverse?: boolean;
}

/** The largest number of milliseconds or plays the protocol carries. */
const MAX_U32 = 0xffff_ffff;

/** Throws if the protocol cannot carry `transition`: its times are whole
 * numbers of milliseconds, and it plays a whole number of times, at least
 * once. */
export function checkTransition(transition: Transition): void {
  const { durationMs, delayMs = 0, plays = 1 } = transition;
  for (const time of [durationMs, delayMs]) {
    if (!Number.isInteger(time) || time < 0 || time > MAX_U32) {
      throw new Error(
        `a transition's times are whole milliseconds, not ${time}`,
      );
    }
  }
  if (plays === "forever") {
    return;
  }
  if (!Number.isInteger(plays) || plays < 1 || plays > MAX_U32) {
    throw new Error(`an animation plays at least once, not ${plays} times`);
  }
}

/** Whether two transitions time an animation the same way. */
export function sameTransition(
  a: Transition | undefined,
  b: Transition | undefined,
): boolean {
  if (a === undefined || b === undefined) {
    return a === b;
  }
  const curve = (transition: Transition) => {
    const { x1, y1, x2, y2 } = transition.easing ?? LINEAR;
    return [x1, y1, x2, y2].join();
  };
  return (
    a.durationMs === b.durationMs &&
    (a.delayMs ?? 0) === (b.delayMs ?? 0) &&
    curve(a) === curve(b) &&
    (a.plays ?? 1) === (b.plays ?? 1) &&
    (a.autoreverse ?? false) === (b.autoreverse ?? false)
  );
}

/** Whether `transition` plays once, without a delay and without
 * reversing, as those of looks and gesture values must. */
export function playsOnceAtOnce(transition: Transition): boolean {
  const { delayMs = 0, plays = 1, autoreverse = false } = transition;
  return delayMs === 0 && plays === 1 && !autoreverse;
}

/** Values an animation passes through on its way to its target, making it
 * a timeline, as for a bounce that overshoots and settles. It is not
 * changed once made: each method returns a new one. */
export class Keyframes {
  /** The offsets and their values, in order. */
  readonly frames: readonly (readonly [offset: number, props: Props])[];
  /** The easing of every segment between neighboring keyframes; linear if
   * absent. */
  readonly easing: CubicBezier | undefined;

  constructor(
    frames: readonly (readonly [number, Props])[] = [],
    easing?: CubicBezier,
  ) {
    let last = 0;
    for (const [offset] of frames) {
      // Compared as the protocol carries them, in single precision, and
      // written so that NaN fails.
      if (!(Math.fround(offset) > last && Math.fround(offset) < 1)) {
        throw new Error("keyframe offsets increase strictly between 0 and 1");
      }
      last = Math.fround(offset);
    }
    // Copies, which nothing can change: the offsets that were checked
    // are those that are sent, whatever the caller does with its array
    // afterwards.
    this.frames = Object.freeze(
      frames.map(([offset, props]) =>
        Object.freeze([offset, Object.freeze({ ...props })] as const),
      ),
    );
    this.easing = easing;
    Object.freeze(this);
  }

  /**
   * Adds the values at `offset` along the timeline, from 0 at the start
   * value to 1 at the target. Each keyframe must set exactly the
   * properties that the target sets.
   *
   * Throws if `offset` is not greater than the last keyframe's, or is not
   * between 0 and 1, exclusive.
   */
  at(offset: number, props: Props): Keyframes {
    return new Keyframes([...this.frames, [offset, props]], this.easing);
  }

  /** Eases every segment between neighboring keyframes with `easing`;
   * segments are linear otherwise. The transition's easing still maps
   * time to progress through the whole timeline. */
  easeEach(easing: CubicBezier): Keyframes {
    return new Keyframes(this.frames, easing);
  }
}
