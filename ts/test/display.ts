// The display's real scene, compiled to WebAssembly by
// ../scripts/build-test-scene.sh: what a test sends is applied by the
// code the display runs, and the test reads back what would be drawn.

import { TestScene } from "./scene/viewwire_test_scene.js";

/** One thing the display draws, where it ends up on the screen. */
export interface Drawn {
  kind:
    | "shadow"
    | "fill"
    | "gradient"
    | "image"
    | "text"
    | "beginOffscreen"
    | "endOffscreen";
  /** `[x, y, width, height]` on the screen. */
  rect?: [number, number, number, number];
  cornerRadius?: number;
  /** Red, green, blue, and alpha; of a gradient, those of its first
   * stop. */
  color?: [number, number, number, number];
  /** Of a fill that a light gives a highlight: the highlight at its
   * center, before it is multiplied by `brightness`, which is how bright
   * it gets on HDR screens, as a multiple of SDR white. */
  highlight?: { center: number; brightness: number };
  /** How a gradient is blended. */
  blend?: "normal" | "add";
  /** Where a gradient runs, in fractions of its rectangle: a linear one
   * from `start` to `end`, a radial one out from `center` to `radius`. */
  shape?: {
    start?: [number, number];
    end?: [number, number];
    center?: [number, number];
    radius?: [number, number];
  };
  /** How many stops a gradient has. */
  stops?: number;
  /** Of an image drawn offscreen: the strength of the lens it is drawn
   * through, 0 without one. */
  lens?: number;
  text?: string;
  fontSize?: number;
  url?: string;
  opacity?: number;
}

/** A gesture value that a pointer or a wheel changed on the display, as
 * the display would report it to the app. */
export interface DisplayGestureEvent {
  phase: "began" | "changed" | "ended";
  /** The ID of the handle. */
  layer: number;
  value: number;
  span: number;
}

export class Display {
  private readonly scene = new TestScene();

  /** Applies one `AppToDisplay` message at `now`, in milliseconds. Throws
   * if the display would reject it, leaving the scene as it was. */
  apply(message: Uint8Array, now: number): void {
    this.scene.apply(message, now);
  }

  /** The ID of the topmost layer at a point, or 0 if there is none. */
  hitTest(x: number, y: number, now: number): number {
    return this.scene.hitTest(x, y, now);
  }

  get layerCount(): number {
    return this.scene.layerCount();
  }

  /** What the display draws at `now`, in drawing order. */
  draw(now: number): Drawn[] {
    return JSON.parse(this.scene.draw(now)) as Drawn[];
  }

  /** How many images are drawn offscreen at `now`, one for each layer
   * with a subtree effect or the like. `draw` gives what is in them where
   * it ends up on the screen, and not the images. */
  offscreenCount(now: number): number {
    return this.scene.offscreenCount(now);
  }

  /** The images drawn offscreen at `now`, in drawing order: each of the
   * kind `"endOffscreen"`, with where it is drawn, its opacity, and its
   * lens. */
  offscreens(now: number): Drawn[] {
    return JSON.parse(this.scene.offscreens(now)) as Drawn[];
  }

  /** Whether what is drawn at `now` is still changing by itself. */
  isAnimating(now: number): boolean {
    return this.scene.isAnimating(now);
  }

  /** Turns a wheel over a layer, or over none if `layer` is 0, by `x` and
   * `y` logical pixels. Returns whether a gesture value moved. */
  wheel(layer: number, x: number, y: number, now: number): boolean {
    return this.scene.wheel(layer, x, y, now);
  }

  /** Follows a pointer event at `now`, as the display does before it
   * reports the event to the app: looks begin and end, and gesture
   * values are dragged. `layer` is the layer under the pointer, or 0.
   * Returns whether anything displayed changed. */
  pointer(
    phase: "down" | "move" | "up" | "cancel" | "leave",
    pointerId: number,
    layer: number,
    x: number,
    y: number,
    now: number,
  ): boolean {
    return this.scene.pointer(phase, pointerId, layer, x, y, now);
  }

  /** Takes the gesture events the display would send to the app. */
  takeGestureEvents(): DisplayGestureEvent[] {
    return JSON.parse(this.scene.takeGestureEvents()) as DisplayGestureEvent[];
  }

  /** The texts drawn at `now`. */
  texts(now: number): string[] {
    return this.draw(now).flatMap((drawn) =>
      drawn.kind === "text" ? [drawn.text ?? ""] : [],
    );
  }
}
