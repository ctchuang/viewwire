// A bench for testing an app: the app in a session, connected to the
// display's real scene, with a pointer to tap where things are drawn.
// Apps import it as "viewwire/testing". It needs the scene compiled to
// WebAssembly, which ../scripts/build-test-scene.sh builds.

import { create, toBinary } from "@bufbuild/protobuf";
import {
  DisplayToAppSchema,
  PointerEvent_Phase,
} from "../gen/viewwire/v1/viewwire_pb.js";
import { type IntoSceneGraphApp, Session } from "../src/index.ts";
import { Display, type Drawn } from "./display.ts";

export type { Drawn } from "./display.ts";

const PHASES = {
  down: PointerEvent_Phase.DOWN,
  move: PointerEvent_Phase.MOVE,
  up: PointerEvent_Phase.UP,
} as const;

export class Bench {
  readonly display = new Display();
  private readonly session: Session;
  /** The display's time, in milliseconds. */
  now = 0;

  /** Starts `app` on a display with a viewport of this size. */
  constructor(app: IntoSceneGraphApp, width = 800, height = 600) {
    this.session = new Session(app);
    const viewport = { case: "viewport" as const, value: { width, height } };
    this.send(create(DisplayToAppSchema, { body: viewport }));
    this.session.start();
    this.sync();
  }

  private send(
    message: ReturnType<typeof create<typeof DisplayToAppSchema>>,
  ): void {
    this.session.handleMessage(toBinary(DisplayToAppSchema, message));
  }

  /** Gives the display what the app has sent. Throws if the display
   * would reject any of it. */
  sync(): void {
    for (
      let message = this.session.takeMessage();
      message;
      message = this.session.takeMessage()
    ) {
      this.display.apply(message, this.now);
    }
  }

  /** Reports the pointer at a point, over the layer the display finds
   * there. */
  pointer(phase: keyof typeof PHASES, x: number, y: number): void {
    const layerId = this.display.hitTest(x, y, this.now);
    const pointer = { phase: PHASES[phase], pointerId: 1, x, y, layerId };
    this.send(
      create(DisplayToAppSchema, { body: { case: "pointer", value: pointer } }),
    );
    this.sync();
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
