// How often an app or a widget asks to be ticked.

/** The longest time a timer waits, in milliseconds: a longer one given
 * to `setTimeout` overflows, and fires at once. */
export const MAX_TIMER_MS = 0x7fff_ffff;

/**
 * The shortest of the intervals that apps and widgets ask to be ticked
 * at, in milliseconds, leaving out those that ask for none.
 *
 * Throws if one is not a finite number that is zero or more: NaN, a
 * negative number, or infinity is a bug in whatever returned it, and a
 * timer given one fires every millisecond. Each is checked before the
 * shortest is taken, so that a valid one does not hide it.
 */
export function shortestInterval(
  intervals: readonly (number | undefined)[],
): number | undefined {
  let shortest: number | undefined;
  for (const interval of intervals) {
    if (interval === undefined) {
      continue;
    }
    if (
      typeof interval !== "number" ||
      !(interval >= 0 && interval < Infinity)
    ) {
      throw new Error(
        "a tick interval is a finite number of milliseconds, " +
          `zero or more, not ${String(interval)}`,
      );
    }
    shortest = Math.min(shortest ?? interval, interval);
  }
  return shortest;
}
