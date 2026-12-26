// A bench for testing an app: the app in a session, connected to the
// display's real scene, with a pointer to tap and drag where things are
// drawn. The display follows the pointer by itself, as a real one does.
// Apps import it as "viewwire/testing". It needs the scene compiled to
// WebAssembly, which ../scripts/build-test-scene.sh builds.

import { create, fromBinary, toBinary } from "@bufbuild/protobuf";
import {
  AppToDisplaySchema,
  DisplayToAppSchema,
  GestureEvent_Phase,
  PointerEvent_Phase,
} from "../gen/viewwire/v1/viewwire_pb.js";
import {
  ImperativeAdapter,
  type IntoSceneGraphApp,
  type SceneGraphApp,
  Session,
  ViewAdapter,
  intoSceneGraphApp,
} from "../src/index.ts";
import { Display, type Drawn } from "./display.ts";

export type { Drawn } from "./display.ts";

const PHASES = {
  down: PointerEvent_Phase.DOWN,
  move: PointerEvent_Phase.MOVE,
  up: PointerEvent_Phase.UP,
  cancel: PointerEvent_Phase.CANCEL,
  leave: PointerEvent_Phase.LEAVE,
} as const;

const GESTURE_PHASES = {
  began: GestureEvent_Phase.BEGAN,
  changed: GestureEvent_Phase.CHANGED,
  ended: GestureEvent_Phase.ENDED,
} as const;

export class Bench {
  readonly display = new Display();
  private readonly app: SceneGraphApp;
  private readonly session: Session;
  /** The display's time, in milliseconds. */
  now = 0;
  private operations = 0;
  /** Whether the app has asked to be ticked, and whether the bench is
   * giving it something already. */
  private woken = false;
  private busy = false;

  /** Starts `app` on a display with a viewport of this size. */
  constructor(app: IntoSceneGraphApp, width = 800, height = 600) {
    this.app = intoSceneGraphApp(app);
    this.session = new Session(this.app);
    // A message from outside the display is handled as soon as the
    // bench is not in the middle of something else.
    this.session.onWake(() => {
      this.woken = true;
      if (!this.busy) {
        this.sync();
      }
    });
    this.report(width, height);
    this.during(() => this.session.start());
    this.sync();
  }

  private report(width: number, height: number): void {
    const viewport = { case: "viewport" as const, value: { width, height } };
    this.send(create(DisplayToAppSchema, { body: viewport }));
  }

  /** Gives the display a viewport of another size, as when its window
   * is resized, and reports it to the app. */
  resize(width: number, height: number): void {
    this.report(width, height);
    this.sync();
  }

  private send(
    message: ReturnType<typeof create<typeof DisplayToAppSchema>>,
  ): void {
    this.during(() =>
      this.session.handleMessage(toBinary(DisplayToAppSchema, message)),
    );
  }

  /** Runs a step of the app's. An app that wakes during it waits for
   * the next `sync`. */
  private during(step: () => void): void {
    const before = this.busy;
    this.busy = true;
    try {
      step();
    } finally {
      this.busy = before;
    }
  }

  /** Gives the display what the app has sent, after ticking the app
   * for as long as it asks to be woken. Throws if the display would
   * reject any of it. */
  sync(): void {
    while (this.woken) {
      this.woken = false;
      this.during(() => this.session.tick());
    }
    for (
      let message = this.session.takeMessage();
      message;
      message = this.session.takeMessage()
    ) {
      this.display.apply(message, this.now);
      const { body } = fromBinary(AppToDisplaySchema, message);
      if (body.case === "transaction") {
        this.operations += body.value.operations.length;
      }
    }
  }

  /** How many operations the app has sent the display so far: the
   * difference across an event is how much the app changed for it. */
  get operationCount(): number {
    return this.operations;
  }

  /** Puts the pointer at a point, over the layer the display finds
   * there, or over none if it leaves. The display follows it by itself
   * first, so looks begin and end and gesture values are dragged, and
   * then reports it to the app, with the gesture values it changed.
   * `"cancel"` takes a pressed pointer away, and `"leave"` one that is
   * not down. Another `pointerId` is another finger. */
  pointer(
    phase: keyof typeof PHASES,
    x: number,
    y: number,
    pointerId = 1,
  ): void {
    const layerId =
      phase === "leave" ? 0 : this.display.hitTest(x, y, this.now);
    this.display.pointer(phase, pointerId, layerId, x, y, this.now);
    const pointer = { phase: PHASES[phase], pointerId, x, y, layerId };
    this.send(
      create(DisplayToAppSchema, { body: { case: "pointer", value: pointer } }),
    );
    for (const event of this.display.takeGestureEvents()) {
      const { layer: layerId, value, span } = event;
      const gesture = {
        phase: GESTURE_PHASES[event.phase],
        layerId,
        value,
        span,
      };
      this.send(
        create(DisplayToAppSchema, {
          body: { case: "gesture", value: gesture },
        }),
      );
    }
    this.sync();
  }

  /** Presses at one point, moves through `steps` points on the way to
   * another, and releases there, letting `ms` pass after each event:
   * slowly enough, by default, that nothing is flung. */
  drag(
    from: readonly [x: number, y: number],
    to: readonly [x: number, y: number],
    steps = 2,
    ms = 100,
  ): void {
    const at = (step: number): [number, number] => [
      from[0] + ((to[0] - from[0]) * step) / steps,
      from[1] + ((to[1] - from[1]) * step) / steps,
    ];
    this.pointer("down", ...from);
    for (let step = 1; step <= steps; step += 1) {
      this.now += ms;
      this.pointer("move", ...at(step));
    }
    this.now += ms;
    this.pointer("up", ...to);
    this.now += ms;
  }

  /** Ticks the app once, as its host does every `tickInterval`. */
  tick(): void {
    this.during(() => this.session.tick());
    this.sync();
  }

  /** How often the app wants to be ticked, in milliseconds, if at all. */
  tickInterval(): number | undefined {
    return this.session.tickInterval();
  }

  /** Lets what the app waits for in real time be over, and ticks it: the
   * timers of an app made of views fire, and what removed widgets left
   * behind to play their exits goes. An app of layers is only ticked. */
  expire(): void {
    if (this.app instanceof ImperativeAdapter) {
      this.app.expireExits();
      if (this.app.app instanceof ViewAdapter) {
        this.app.app.expireTimers();
      }
    }
    this.tick();
  }

  /** Presses and releases at a point, then lets `ms` pass. */
  tap(x: number, y: number, ms = 100): void {
    this.pointer("down", x, y);
    this.pointer("up", x, y);
    this.now += ms;
  }

  /** What the display draws now, in drawing order. */
  draw(): Drawn[] {
    return this.display.draw(this.now);
  }

  /** The texts drawn now, in drawing order. */
  texts(): string[] {
    return this.display.texts(this.now);
  }

  /** Where the first text equal to `text` is drawn, as
   * `[x, y, width, height]`. Throws if it is not drawn. */
  rectOf(text: string): [number, number, number, number] {
    const drawn = this.draw().find(
      (one) => one.kind === "text" && one.text === text,
    );
    if (!drawn?.rect) {
      throw new Error(`"${text}" is not drawn`);
    }
    return drawn.rect;
  }

  /** Taps the middle of the first text equal to `text`. */
  tapText(text: string): void {
    const [x, y, width, height] = this.rectOf(text);
    this.tap(x + width / 2, y + height / 2);
  }
}
