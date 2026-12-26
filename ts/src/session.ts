// One app connected to one display.

import { create, fromBinary, toBinary } from "@bufbuild/protobuf";
import {
  AppToDisplaySchema,
  type DisplayToApp,
  DisplayToAppSchema,
  GestureEvent_Phase,
  PointerEvent_Phase,
} from "../gen/viewwire/v1/viewwire_pb.js";
import type { GesturePhase, PointerPhase, SceneGraphApp } from "./app.ts";
import { shortestInterval } from "./interval.ts";
import { type IntoSceneGraphApp, intoSceneGraphApp } from "./into.ts";
import { LayerId } from "./layer-id.ts";
import { SceneProxy } from "./scene-proxy.ts";
import { wireError } from "./wire-check.ts";

/** Why a message from the display was dropped. The session stays usable. */
export class InputError extends Error {
  /** `"decode"` if the bytes are not a message; `"invalidValue"` if a
   * position or size is NaN, infinite, or negative where it must not be,
   * or another value is one no display may send. */
  readonly kind: "decode" | "invalidValue";

  constructor(kind: "decode" | "invalidValue", detail: string) {
    super(
      kind === "decode"
        ? `cannot decode message: ${detail}`
        : `invalid ${detail}`,
    );
    this.name = "InputError";
    this.kind = kind;
  }
}

const POINTER_PHASES: Partial<Record<PointerEvent_Phase, PointerPhase>> = {
  [PointerEvent_Phase.DOWN]: "down",
  [PointerEvent_Phase.UP]: "up",
  [PointerEvent_Phase.CANCEL]: "cancel",
  [PointerEvent_Phase.MOVE]: "move",
  [PointerEvent_Phase.LEAVE]: "leave",
};

const GESTURE_PHASES: Partial<Record<GestureEvent_Phase, GesturePhase>> = {
  [GestureEvent_Phase.BEGAN]: "began",
  [GestureEvent_Phase.CHANGED]: "changed",
  [GestureEvent_Phase.ENDED]: "ended",
};

/**
 * One app connected to one display, independent of the transport.
 *
 * The transport passes each message from the display to `handleMessage`
 * and sends whatever `takeMessage` returns.
 */
export class Session {
  private readonly app: SceneGraphApp;
  private readonly ui = new SceneProxy();
  private started = false;
  private woken: (() => void) | undefined;

  /** `app` is an `App` made of views, or a `SceneGraphApp`. */
  constructor(app: IntoSceneGraphApp) {
    this.app = intoSceneGraphApp(app);
    this.app.onWake?.(() => this.woken?.());
  }

  /** Has `woken` called whenever the app asks to be ticked at once, as
   * `SceneGraphApp.onWake` says: the transport then calls `tick` soon,
   * not inside the call, and sends what `takeMessage` returns. */
  onWake(woken: () => void): void {
    this.woken = woken;
  }

  /** Lets the app build its initial UI, ideally after the display's first
   * message, which reports its viewport. Later calls do nothing. */
  start(): void {
    if (!this.started) {
      this.started = true;
      this.app.start(this.ui);
    }
  }

  /**
   * Decodes, validates, and dispatches one message from the display.
   *
   * Everything from the display is untrusted, so an invalid message is
   * dropped and reported, by throwing an `InputError`, and the session
   * continues.
   */
  handleMessage(bytes: Uint8Array): void {
    // The decoder does not look at wire types: see wire-check.ts.
    const refusal = wireError(DisplayToAppSchema, bytes);
    if (refusal !== undefined) {
      throw new InputError("decode", refusal);
    }
    let message: DisplayToApp;
    try {
      message = fromBinary(DisplayToAppSchema, bytes);
    } catch (error) {
      const detail = error instanceof Error ? error.message : String(error);
      throw new InputError("decode", detail);
    }
    const body = message.body;
    switch (body.case) {
      case "viewport": {
        const { width, height } = body.value;
        const valid = (v: number) => Number.isFinite(v) && v >= 0;
        if (!valid(width) || !valid(height)) {
          throw new InputError("invalidValue", "viewport size");
        }
        // Compared as the protocol carries sizes, in single precision.
        const [oldWidth, oldHeight] = this.ui.viewport;
        const changed =
          Math.fround(oldWidth) !== width || Math.fround(oldHeight) !== height;
        this.ui.setViewport(width, height);
        // A display may report the same size again, for example after it
        // reconnects.
        if (this.started && changed) {
          this.app.viewportChanged?.(this.ui);
        }
        break;
      }
      case "pointer": {
        const pointer = body.value;
        if (!Number.isFinite(pointer.x) || !Number.isFinite(pointer.y)) {
          throw new InputError("invalidValue", "pointer position");
        }
        const phase = POINTER_PHASES[pointer.phase];
        if (phase === undefined) {
          // Unknown phases come from a newer display.
          return;
        }
        if (this.started) {
          this.app.pointer?.(this.ui, {
            phase,
            pointerId: pointer.pointerId,
            x: pointer.x,
            y: pointer.y,
            layer: LayerId.fromWire(pointer.layerId),
          });
        }
        break;
      }
      case "gesture": {
        const gesture = body.value;
        // Written so that NaN fails.
        if (!(gesture.value >= 0 && gesture.value <= 1)) {
          throw new InputError("invalidValue", "gesture value");
        }
        const phase = GESTURE_PHASES[gesture.phase];
        if (phase === undefined) {
          // Unknown phases come from a newer display.
          return;
        }
        const layer = LayerId.fromWire(gesture.layerId);
        if (layer === undefined) {
          throw new InputError("invalidValue", "gesture layer");
        }
        if (this.started) {
          const { value, span } = gesture;
          this.app.gesture?.(this.ui, { phase, layer, value, span });
        }
        break;
      }
      default:
        // A message from a newer display.
        break;
    }
  }

  /** Advances the app's timer. Call it every `tickInterval`. */
  tick(): void {
    if (this.started) {
      this.app.tick?.(this.ui);
    }
  }

  /** How often the app wants `tick` called, in milliseconds, if at all.
   * Throws if the app asks for an interval that is not a finite number,
   * zero or more. */
  tickInterval(): number | undefined {
    return shortestInterval([this.app.tickInterval?.()]);
  }

  /** The encoded message to send to the display, if the app changed
   * anything. */
  takeMessage(): Uint8Array | undefined {
    const transaction = this.ui.takeTransaction();
    if (!transaction) {
      return undefined;
    }
    const body = { case: "transaction" as const, value: transaction };
    return toBinary(AppToDisplaySchema, create(AppToDisplaySchema, { body }));
  }
}
