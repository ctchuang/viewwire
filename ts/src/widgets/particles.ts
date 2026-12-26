// Glowing particles that drift and breathe, for a background: a widget.
//
// Each particle is two layers: the outer one drifts back and forth, and
// the inner one, a radial gradient blended additively, breathes: it fades
// as it grows and brightens as it shrinks, like a glow spreading its
// light. Both animations repeat forever on the display, with periods and
// delays that differ from particle to particle, so the app sends nothing
// after setting them up, and the motion never visibly repeats.
//
// The particles can also burst: each grows a little, fades, and flies off
// the area along a curve of its own, and later gathers back.

import { BlendMode } from "../../gen/viewwire/v1/viewwire_pb.js";
import type { Transition } from "../animation.ts";
import { EASE_IN, EASE_IN_OUT, EASE_OUT } from "../easing.ts";
import { radialGradient } from "../effects.ts";
import type { LayerId } from "../layer-id.ts";
import type { SceneProxy } from "../scene-proxy.ts";
import { type Color, type Rect, brighter, rect, rgba } from "../values.ts";
import { filling } from "./image.ts";
import type { Constraints, Size } from "./layout.ts";
import {
  type Borrowed,
  type LayoutCx,
  WidgetMut,
  type WidgetView,
} from "./widget.ts";

type Range = readonly [low: number, high: number];

/** How long gathering back fades the particles in, unless a view says. */
const DEFAULT_GATHER_MS = 400;
/** Diameter of a particle's bright core, in logical pixels. */
const CORE_SIZE: Range = [6, 16];
/** How much brighter than SDR white the center of a glow is. HDR screens
 * show it; SDR screens clip it to white. */
const CORE_INTENSITY = 3;
/** How much larger the halo is than the core. */
const HALO_SCALE = 8;
/** A breath, from bright to dim, in milliseconds. */
const BREATH_MS: Range = [1600, 4000];
/** How small a particle is at the bright end of a breath; at the faint
 * end it has its full size. */
const BRIGHT_SCALE = 0.3;
/** How faint a particle gets at the large end of a breath. */
const DIM_OPACITY: Range = [0.05, 0.2];
/** How far a particle drifts, and how long it takes, in milliseconds. */
const DRIFT = 120;
const DRIFT_MS: Range = [6000, 12000];
/** How long a burst takes each particle to leave the area, in
 * milliseconds. */
export const BURST_MS: Range = [450, 750];
/** How much larger a particle grows as it bursts away, relative to its
 * size in its breath at the time. */
const BURST_SCALE = 1.3;
/** How far a particle's path bends sideways, as a fraction of the
 * distance it flies, at most. */
const BURST_BEND = 0.5;

/** Rounds to single precision. Where a particle is, and where it goes,
 * is computed step by step in single precision, as the widget computed
 * it when it was written in Rust, so that a seed gives the particles it
 * gave then; `test/widgets/particles-numbers.test.ts` holds them.
 * Only the area comes from layout, which computes in double precision. */
const f32 = Math.fround;

/** A full turn, in radians, in single precision. */
const TAU = f32(2 * Math.PI);

/** A pseudo-random sequence (xorshift), so the particles are the same
 * every time without a dependency. It computes in 32 bits and in single
 * precision, which gives the numbers that 32-bit integers and floats
 * give. */
class Random {
  constructor(private state: number) {}

  next(): number {
    let x = this.state;
    x ^= x << 13;
    x ^= x >>> 17;
    x ^= x << 5;
    this.state = x >>> 0;
    return (this.state >>> 8) / (1 << 24);
  }

  between([low, high]: Range): number {
    const span = Math.fround(Math.fround(high) - Math.fround(low));
    const part = Math.fround(span * this.next());
    return Math.fround(Math.fround(low) + part);
  }
}

/** One particle of a `Particles` widget. */
export interface Particle {
  /** Drifts; holds the glow. */
  readonly drift: LayerId;
  /** Breathes. */
  readonly glow: LayerId;
  readonly breath: Transition;
  readonly dimOpacity: number;
  /** How long it takes to burst away, and how far its path bends, as a
   * fraction of the distance, to the left if negative. */
  readonly burstMs: number;
  readonly bend: number;
  /** Where the particle rests, as a fraction of the area. */
  readonly place: readonly [x: number, y: number];
  readonly size: number;
  /** Where it drifts to, relative to where it rests. */
  readonly offset: readonly [x: number, y: number];
  readonly driftMs: number;
}

/** What particles are made with, besides their number, their colors, and
 * their seed. */
export interface ParticlesOptions {
  /** Whether the particles are flown off: as a view, they burst when
   * this becomes true and gather back when it becomes false. A widget
   * made scattered starts hidden. */
  readonly scattered?: boolean;
  /** How long gathering back fades the particles in, in milliseconds. */
  readonly gatherMs?: number;
}

/** Starts `particle` breathing from the bright end, small and opaque. */
function breathe(ui: SceneProxy, particle: Particle): void {
  const scale = [BRIGHT_SCALE, BRIGHT_SCALE] as const;
  ui.set(particle.glow, { transform: { scale }, opacity: 1 });
  const dim = { transform: {}, opacity: particle.dimOpacity };
  ui.animate(particle.glow, dim, particle.breath);
}

/**
 * A widget full of particles, spread over its area. Like an image, it
 * fills the space it is given unless its sizing says otherwise.
 *
 * The particles are decoration: presses pass through them, and through
 * the widget, to what lies beneath.
 *
 * As a view, `scattered` says whether they are flown off: they burst
 * when it becomes true, and gather back when it becomes false.
 */
export class Particles implements WidgetView<never> {
  readonly count: number;
  readonly palette: readonly Color[];
  readonly seed: number;
  /** Whether the particles are flown off, as the view describes them. */
  readonly scattered: boolean;
  /** How long gathering back fades them in. */
  readonly gatherMs: number;
  /** Made when the widget is mounted. Only for the library's own use. */
  particles: readonly Particle[] = [];
  /** The size of the area, from the last layout. */
  private area: readonly [width: number, height: number] = [0, 0];

  /**
   * `count` particles, whose halos take the colors of `palette` in turn;
   * `seed`, a whole number of 32 bits, picks their sizes, places, and
   * timing, the same every time for the same seed.
   *
   * Throws if `palette` is empty.
   */
  constructor(
    count: number,
    palette: readonly Color[],
    seed: number,
    options: ParticlesOptions = {},
  ) {
    if (palette.length === 0) {
      throw new Error("particles need at least one color");
    }
    this.count = count;
    this.palette = [...palette];
    this.seed = seed;
    this.scattered = options.scattered ?? false;
    this.gatherMs = options.gatherMs ?? DEFAULT_GATHER_MS;
  }

  /** Makes the layer of one particle's glow, `size` across, in
   * `color`. */
  private glow(ui: SceneProxy, size: number, color: Color): LayerId {
    const tint = (alpha: number) =>
      rgba(color.red, color.green, color.blue, alpha);
    // A white-hot core, the particle's color around it, and a halo that
    // fades out; added to what is beneath, as light is.
    return ui.createLayer({
      frame: rect(0, 0, size, size),
      backgroundGradient: radialGradient(
        [0.5, 0.5],
        [0.5, 0.5],
        [0, brighter(rgba(1, 1, 1, 0.9), CORE_INTENSITY)],
        [0.12, tint(0.8)],
        [0.35, tint(0.22)],
        [1, tint(0)],
      ),
      blendMode: BlendMode.ADD,
      pointerTransparent: true,
    });
  }

  /** Makes the particles' layers under `layer`. */
  private create(ui: SceneProxy, layer: LayerId): void {
    const random = new Random(Math.max(this.seed >>> 0, 1));
    const { palette } = this;
    const particles = Array.from({ length: this.count }, (_, index) => {
      const size = f32(random.between(CORE_SIZE) * HALO_SCALE);
      const color = palette[index % palette.length] ?? rgba(1, 1, 1, 1);
      const glow = this.glow(ui, size, color);
      const breath: Transition = {
        durationMs: Math.trunc(random.between(BREATH_MS)),
        easing: EASE_IN_OUT,
        delayMs: Math.trunc(random.between([0, BREATH_MS[1]])),
        plays: "forever",
        autoreverse: true,
      };
      const dimOpacity = random.between(DIM_OPACITY);
      const drift = ui.createLayer({ pointerTransparent: true });
      ui.setChildren(drift, [glow]);
      const angle = f32(random.next() * TAU);
      const [cos, sin] = [f32(Math.cos(angle)), f32(Math.sin(angle))];
      // In the order the fields are written, which is the order the
      // numbers are drawn in.
      const particle: Particle = {
        drift,
        glow,
        breath,
        dimOpacity,
        burstMs: Math.trunc(random.between(BURST_MS)),
        bend: random.between([-BURST_BEND, BURST_BEND]),
        place: [random.next(), random.next()],
        size,
        offset: [f32(DRIFT * cos), f32(DRIFT * sin)],
        driftMs: Math.trunc(random.between(DRIFT_MS)),
      };
      breathe(ui, particle);
      return particle;
    });
    ui.set(layer, { pointerTransparent: true });
    ui.setChildren(
      layer,
      particles.map((particle) => particle.drift),
    );
    this.particles = particles;
  }

  /** Where `particle` rests in the area. */
  private rest({ place, size }: Particle): Rect {
    const [width, height] = this.area;
    const [x, y] = [f32(place[0] * width), f32(place[1] * height)];
    return rect(f32(x - size / 2), f32(y - size / 2), size, size);
  }

  /** Puts `particle` where it rests and starts it drifting from there. */
  private drift(ui: SceneProxy, particle: Particle): void {
    const rest = this.rest(particle);
    ui.set(particle.drift, { frame: rest });
    const [dx, dy] = particle.offset;
    const [x, y] = [f32(rest.x + dx), f32(rest.y + dy)];
    const frame = rect(x, y, rest.width, rest.height);
    ui.animate(
      particle.drift,
      { frame },
      {
        durationMs: particle.driftMs,
        easing: EASE_IN_OUT,
        plays: "forever",
        autoreverse: true,
      },
    );
  }

  /**
   * Sends every particle flying off the area, away from its center: each
   * grows a little and fades as it goes, and its path bends to one side,
   * because it speeds up along the way out while its sideways drift
   * slows down. Every particle is gone after the longest of `BURST_MS`,
   * and the layer is then hidden, so it costs nothing.
   *
   * The glow keeps breathing; growing on the layer that holds it scales
   * it from whatever size its breath has reached, and only its opacity
   * changes, so a particle never flares up.
   *
   * Only for the library's own use: see `ParticlesMut.burst`.
   */
  burst(ui: SceneProxy, layer: LayerId): void {
    // Far enough to leave the area from anywhere in it.
    const distance = f32(Math.hypot(...this.area));
    for (const particle of this.particles) {
      const [x, y] = [particle.place[0] - 0.5, particle.place[1] - 0.5];
      const length = f32(Math.hypot(x, y));
      const [dx, dy] =
        length > f32(1e-3) ? [f32(x / length), f32(y / length)] : [1, 0];
      const durationMs = particle.burstMs;
      // Out along the line from the center, speeding up, and a little
      // larger.
      const away = {
        translate: [f32(dx * distance), f32(dy * distance), 0],
        scale: [BURST_SCALE, BURST_SCALE],
      } as const;
      const speeding = { durationMs, easing: EASE_IN };
      ui.animate(particle.drift, { transform: away }, speeding);
      // Sideways from where it rests, slowing down.
      const side = f32(particle.bend * distance);
      const { x: restX, y: restY, width, height } = this.rest(particle);
      const [bentX, bentY] = [restX - f32(dy * side), restY + f32(dx * side)];
      const frame = rect(f32(bentX), f32(bentY), width, height);
      const slowing = { durationMs, easing: EASE_OUT };
      ui.animate(particle.drift, { frame }, slowing);
      // Fading fast at first.
      ui.animate(particle.glow, { opacity: 0 }, slowing);
    }
    const gone = { durationMs: 1, delayMs: BURST_MS[1] + 10 };
    ui.animate(layer, { opacity: 0 }, gone);
  }

  /** Brings the particles back to where they drift, breathing, and fades
   * them in over `fadeMs`. Only for the library's own use: see
   * `ParticlesMut.gather`. */
  gather(ui: SceneProxy, layer: LayerId, fadeMs: number): void {
    for (const particle of this.particles) {
      ui.set(particle.drift, { transform: {} });
      this.drift(ui, particle);
      breathe(ui, particle);
    }
    const fade = { durationMs: fadeMs, easing: EASE_OUT };
    ui.animateFrom(layer, { opacity: 0 }, { opacity: 1 }, fade);
  }

  mount(ui: SceneProxy, layer: LayerId): void {
    this.create(ui, layer);
    if (this.scattered) {
      ui.set(layer, { opacity: 0 });
    }
  }

  measure(_cx: LayoutCx, constraints: Constraints): Size {
    return filling(constraints);
  }

  /** Spreads the particles over the area and starts them drifting from
   * there. */
  place(cx: LayoutCx, size: Size): void {
    this.area = [f32(size.width), f32(size.height)];
    for (const particle of this.particles) {
      this.drift(cx.ui, particle);
    }
  }

  edit(borrowed: Borrowed<Particles>): ParticlesMut {
    return new ParticlesMut(borrowed);
  }

  makeWidget(): Particles {
    return new Particles(this.count, this.palette, this.seed, this);
  }

  reconcileWidget(previous: Particles, widget: ParticlesMut): void {
    if (this.scattered !== previous.scattered) {
      widget.follow(this.scattered, this.gatherMs);
    }
  }
}

/** Particles borrowed from their tree, to change them. */
export class ParticlesMut extends WidgetMut<Particles> {
  /** Sends every particle flying off the area, growing a little and
   * fading; the widget is then hidden, so it costs nothing. */
  burst(): void {
    this.widget.burst(this.ui, this.layer);
  }

  /** Brings the particles back to where they drift, breathing, and fades
   * them in over `fadeMs`. */
  gather(fadeMs: number): void {
    this.widget.gather(this.ui, this.layer, fadeMs);
  }

  /** Bursts or gathers the particles as a view says. Only for the
   * library's own use. */
  follow(scattered: boolean, gatherMs: number): void {
    this.state.scattered = scattered;
    if (scattered) {
      this.burst();
    } else {
      this.gather(gatherMs);
    }
  }
}
