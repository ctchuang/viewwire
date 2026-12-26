// An app written with layers, and what it hears from the display.

import type { LayerId } from "./layer-id.ts";
import type { SceneProxy } from "./scene-proxy.ts";

/**
 * An app written with the layers of the scene graph, the lowest level an
 * app can be written at, and what a `Session` runs.
 *
 * All methods receive the `SceneProxy` to change; the changes made during
 * one call reach the display as one transaction. Only `start` is
 * required.
 */
export interface SceneGraphApp {
  /** Builds the initial UI. `SceneProxy.viewport` is already the
   * display's size if the display reported it in time. */
  start(ui: SceneProxy): void;

  /** Called when the display's drawing area changed size. */
  viewportChanged?(ui: SceneProxy): void;

  /** Called for each validated pointer event. */
  pointer?(ui: SceneProxy, event: PointerEvent): void;

  /** Called when a pointer changed a gesture value that the app set with
   * `SceneProxy.setGestureValue`. */
  gesture?(ui: SceneProxy, event: GestureEvent): void;

  /** How often `tick` should be called, in milliseconds, if at all: a
   * finite number, zero or more. Anything else is an error, which ends
   * an app that is served. */
  tickInterval?(): number | undefined;

  /** Called every `tickInterval`. */
  tick?(ui: SceneProxy): void;

  /**
   * Gives the app `wake`, once, before `start`. The app calls it when
   * something outside the display happened that it has to show, such as
   * a message on a connection of its own, at any time: whatever runs the
   * app then calls `tick` soon, and sends the display what changed,
   * without waiting for `tickInterval` or for input.
   */
  onWake?(wake: () => void): void;

  /** Whether the app has ended by itself and will draw nothing more, as
   * an app in another process has when its process exited. Whatever runs
   * the app may then stop it. */
  finished?(): boolean;
}

/**
 * What a pointer did.
 *
 * - `"down"` and `"up"`: the pointer was pressed and released.
 * - `"cancel"`: the pointer was taken away without being released; undo
 *   whatever the press started.
 * - `"move"`: the pointer moved, whether or not it is down. The display
 *   reports at most one movement per frame, so positions in between are
 *   not seen.
 * - `"leave"`: a pointer that is not down left the drawing area; end
 *   whatever hovering started.
 */
export type PointerPhase = "down" | "up" | "cancel" | "move" | "leave";

/** A validated pointer event from the display. */
export interface PointerEvent {
  readonly phase: PointerPhase;
  readonly pointerId: number;
  /** Position in logical pixels relative to the drawing area. */
  readonly x: number;
  readonly y: number;
  /** The deepest layer the display found under the pointer, if any. It
   * may name a layer that no longer exists; use `SceneProxy.isWithin` to
   * test it. */
  readonly layer: LayerId | undefined;
}

/**
 * What a gesture value's pointer did.
 *
 * - `"began"`: a pointer went down on the handle and put the value where
 *   it is.
 * - `"changed"`: the pointer moved the value. Values in between are not
 *   seen.
 * - `"ended"`: the pointer went up or was cancelled, leaving the value
 *   where it is.
 */
export type GesturePhase = "began" | "changed" | "ended";

/** A gesture value that a pointer changed on the display. */
export interface GestureEvent {
  readonly phase: GesturePhase;
  /** The handle. It may name a layer that no longer exists. */
  readonly layer: LayerId;
  /** The value, from 0 to 1. */
  readonly value: number;
  /** The length of the value's track when the display computed `value`,
   * in logical pixels: the distance from the start to the end that the
   * display had then. An app that changes the track, as a scroll view
   * does when its content grows, may hear a value measured along the old
   * one; `value * span` is how far the value was from its start either
   * way. */
  readonly span: number;
}
