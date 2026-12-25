// An app written with what the library exports, as an app's author
// writes it.

import { expect, test } from "bun:test";
import { create, toBinary } from "@bufbuild/protobuf";
import {
  DisplayToAppSchema,
  PointerEvent_Phase,
} from "../../gen/viewwire/v1/viewwire_pb.js";
import {
  Button,
  Column,
  type Cx,
  ImperativeAdapter,
  type ImperativeApp,
  Label,
  Session,
  type WidgetId,
  type WidgetRef,
  hex,
} from "../../src/index.ts";
import { Display } from "../display.ts";

type Msg = "more" | "less";

class Counter implements ImperativeApp<Msg> {
  private count = 0;
  private label: WidgetRef<Label> | undefined;

  start(cx: Cx<Msg>): WidgetId {
    const style = {
      background: hex(0x333333),
      pressedBackground: hex(0x666666),
      text: hex(0xffffff),
    };
    const column = cx.add(new Column({ gap: 8, vertical: "center" }));
    this.label = cx.add(new Label("0", { color: hex(0xffffff) }));
    const more = cx.add(new Button<Msg>("More", style, { onTap: "more" }));
    const less = cx.add(new Button<Msg>("Less", style, { onTap: "less" }));
    cx.setChildren(column, [this.label, more, less]);
    cx.setStyle(column, { backgroundColor: hex(0x000000) });
    return column;
  }

  update(cx: Cx<Msg>, message: Msg): void {
    this.count += message === "more" ? 1 : -1;
    if (this.label !== undefined) {
      cx.get(this.label).setText(String(this.count));
    }
  }
}

test("an app of a column, a label, and buttons counts taps", () => {
  const session = new Session(new ImperativeAdapter(new Counter()));
  const display = new Display();
  const show = () => {
    const message = session.takeMessage();
    if (message) {
      display.apply(message, 0);
    }
  };
  session.start();
  show();
  expect(display.texts(0)).toEqual(["0", "More", "Less"]);

  // The column centers its children: the label, then the two buttons,
  // each 36 high, with gaps of 8.
  const tap = (y: number) => {
    for (const phase of [PointerEvent_Phase.DOWN, PointerEvent_Phase.UP]) {
      const layerId = display.hitTest(400, y, 0);
      const pointer = { phase, pointerId: 1, x: 400, y, layerId };
      const body = { case: "pointer" as const, value: pointer };
      const message = create(DisplayToAppSchema, { body });
      session.handleMessage(toBinary(DisplayToAppSchema, message));
    }
    show();
  };
  tap(300);
  tap(300);
  tap(344);
  expect(display.texts(0)).toEqual(["1", "More", "Less"]);
});
