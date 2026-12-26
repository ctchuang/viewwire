import { expect, test } from "bun:test";
import { shortestInterval } from "../src/interval.ts";
import { Session } from "../src/session.ts";
import { Label } from "../src/widgets/label.ts";
import type { App } from "../src/widgets/view-adapter.ts";

test("the shortest interval is taken, and none if nothing asks", () => {
  expect(shortestInterval([])).toBeUndefined();
  expect(shortestInterval([undefined, undefined])).toBeUndefined();
  expect(shortestInterval([undefined, 30, 0.5, 2 ** 40])).toBe(0.5);
  expect(shortestInterval([0])).toBe(0);
});

test("an interval that is no time is refused, next to a valid one too", () => {
  for (const bad of [NaN, -1, Infinity, "5" as unknown as number]) {
    expect(() => shortestInterval([10, bad])).toThrow(
      `a tick interval is a finite number of milliseconds, zero or more, not ${bad}`,
    );
  }
});

/** A widget that asks to be ticked every `interval`. */
class Ticking extends Label {
  constructor(private readonly interval: number) {
    super("ticking");
  }

  override makeWidget(): Ticking {
    return new Ticking(this.interval);
  }

  tickInterval(): number {
    return this.interval;
  }
}

test("a session refuses the interval of an app or a widget", () => {
  const start = () => {};
  const layers = new Session({ start, tickInterval: () => NaN });
  expect(() => layers.tickInterval()).toThrow("not NaN");

  // A widget's, which the app's valid interval would hide.
  const views = (widget: number, app: number): App<never> => ({
    update() {},
    view: () => new Ticking(widget),
    tickInterval: () => app,
  });
  const session = (app: App<never>) => {
    const session = new Session(app);
    session.start();
    return session;
  };
  expect(session(views(20, 10)).tickInterval()).toBe(10);
  expect(() => session(views(Infinity, 10)).tickInterval()).toThrow(
    "not Infinity",
  );
  expect(() => session(views(10, -3)).tickInterval()).toThrow("not -3");
});
