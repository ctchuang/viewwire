import { expect, test } from "bun:test";
import { SceneProxy, hex } from "../../src/index.ts";
import { Sizing } from "../../src/widgets/layout.ts";
import { BURST_MS, Particles } from "../../src/widgets/particles.ts";
import { Widgets } from "../../src/widgets/tree.ts";
import type { App } from "../../src/widgets/view-adapter.ts";
import { type View, element } from "../../src/widgets/view.ts";
import type { WidgetRef } from "../../src/widgets/widget.ts";
import { Display } from "../display.ts";
import { apply } from "../helpers.ts";
import { Running } from "./model.ts";

const PALETTE = [hex(0x7fb2ff), hex(0xffc56b)];

/** `count` particles filling the default viewport, on a display. */
class Harness {
  readonly ui = new SceneProxy();
  readonly widgets = new Widgets<never>();
  readonly display = new Display();
  readonly id: WidgetRef<Particles>;

  constructor(count: number, seed: number) {
    const { ui, widgets } = this;
    this.id = widgets.add(ui, new Particles(count, PALETTE, seed));
    widgets.setRoot(ui, this.id);
    widgets.layout(ui);
    apply(ui, this.display);
  }

  get particles(): Particles {
    return this.widgets.widget(this.id);
  }
}

/** The place, the size, and the opacity of each glow drawn at `now`,
 * from its quad and its core's alpha. */
function glows(display: Display, now: number) {
  const drawn = display.draw(now).filter(({ kind }) => kind === "gradient");
  return drawn.map(({ rect, color, blend }) => {
    expect(blend).toBe("add");
    const [x = NaN, y = NaN, width = NaN] = rect ?? [];
    return { x, y, width, alpha: color?.[3] ?? NaN };
  });
}

test("particles glow and keep moving", () => {
  const { display } = new Harness(12, 7);
  const start = glows(display, 0);
  expect(display.isAnimating(0)).toBe(true);
  expect(start).toHaveLength(12);
  // An hour later they are still moving, and not all in step.
  const later = glows(display, 3_600_000);
  expect(display.isAnimating(3_600_000)).toBe(true);
  // Where they are, whatever their size and their opacity.
  const places = (drawn: typeof start) => drawn.map(({ x, y }) => [x, y]);
  expect(places(later)).toHaveLength(12);
  expect(places(later)).not.toEqual(places(start));
  // Presses pass through them.
  const [first] = start;
  expect(display.hitTest((first?.x ?? 0) + 1, (first?.y ?? 0) + 1, 0)).toBe(0);
});

test("a breath fades as it grows", () => {
  const harness = new Harness(1, 7);
  const breath = harness.particles.particles[0]?.breath;
  const start = breath?.delayMs ?? NaN;
  const [bright] = glows(harness.display, start);
  const [faint] = glows(harness.display, start + (breath?.durationMs ?? NaN));
  expect(faint?.width).toBeGreaterThan(3 * (bright?.width ?? NaN));
  expect(faint?.alpha).toBeLessThan((bright?.alpha ?? NaN) / 4);
});

test("the same seed gives the same particles", () => {
  const places = (seed: number) => {
    const { particles } = new Harness(5, seed).particles;
    return particles.map((particle) => particle.place);
  };
  expect(places(3)).toEqual(places(3));
  expect(places(3)).not.toEqual(places(4));
  const inside = (at: number) => at >= 0 && at < 1;
  expect(places(3).flat().every(inside)).toBe(true);
  // What 32 bits and single precision make of this seed, as in Rust:
  // 1892583 / 256 / 2^24 of the way from 6 to 16, times 8.
  const [first] = new Harness(1, 7).particles.particles;
  expect(first?.size).toBe(48.035247802734375);
  expect(() => new Particles(1, [], 7)).toThrow("at least one color");
});

test("particles burst away and gather back", () => {
  const harness = new Harness(12, 7);
  const { ui, widgets, display } = harness;
  const before = glows(display, 0);
  widgets.get(ui, harness.id).burst();
  apply(ui, display);
  // On the way, each is fainter than it was, never brighter.
  const halfway = glows(display, BURST_MS[0] / 2);
  expect(halfway).toHaveLength(12);
  halfway.forEach(({ alpha }, index) => {
    expect(alpha).toBeLessThan(before[index]?.alpha ?? NaN);
  });
  // Then they are gone, and nothing animates.
  const after = BURST_MS[1] + 20;
  expect(glows(display, after)).toEqual([]);
  expect(display.isAnimating(after)).toBe(false);

  widgets.get(ui, harness.id).gather(300);
  apply(ui, display, after);
  expect(glows(display, after + 300)).toHaveLength(12);
  // Breathing again.
  expect(display.isAnimating(after + 300)).toBe(true);
});

/** Particles that are scattered while the app says so. */
class Scatter implements App<never> {
  scattered = false;

  update(): void {}

  view(): View<never> {
    const options = { scattered: this.scattered, gatherMs: 100 };
    const particles = new Particles(8, PALETTE, 3, options);
    return element(particles, { sizing: Sizing.FILL });
  }
}

test("a view bursts and gathers its particles", () => {
  const running = new Running<never, Scatter>(new Scatter());
  const shown = (now: number) => glows(running.display, now).length;
  expect(shown(0)).toBe(8);

  running.state.scattered = true;
  running.tick();
  const afterBurst = BURST_MS[1] + 100;
  expect(shown(afterBurst)).toBe(0);

  running.state.scattered = false;
  running.tick(afterBurst);
  expect(shown(afterBurst + 200)).toBe(8);
});
