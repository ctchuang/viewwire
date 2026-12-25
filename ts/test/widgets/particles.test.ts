import { expect, test } from "bun:test";
import { SceneProxy, hex } from "../../src/index.ts";
import { Particles } from "../../src/widgets/particles.ts";
import { Widgets } from "../../src/widgets/tree.ts";
import type { WidgetRef } from "../../src/widgets/widget.ts";

const PALETTE = [hex(0x7fb2ff), hex(0xffc56b)];

/** `count` particles filling the default viewport, on a display. */
class Harness {
  readonly ui = new SceneProxy();
  readonly widgets = new Widgets<never>();
  readonly id: WidgetRef<Particles>;

  constructor(count: number, seed: number) {
    const { ui, widgets } = this;
    this.id = widgets.add(ui, new Particles(count, PALETTE, seed));
    widgets.setRoot(ui, this.id);
    widgets.layout(ui);
  }

  get particles(): Particles {
    return this.widgets.widget(this.id);
  }
}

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
