import { expect, test } from "bun:test";
import {
  type App,
  Button,
  Column,
  type Commands,
  KNOB_SIZE,
  Label,
  Slider,
  type View,
  element,
  hex,
} from "../src/index.ts";
import { Bench } from "./bench.ts";

const STYLE = {
  background: hex(0x333333),
  pressedBackground: hex(0x666666),
  text: hex(0xffffff),
};

class Counter implements App<"more"> {
  private count = 0;

  update(): void {
    this.count += 1;
  }

  view(): View<"more"> {
    return element(new Column({ gap: 8 }), {
      children: [
        new Label(String(this.count)),
        new Button("More", STYLE, { onTap: "more" }),
      ],
    });
  }
}

test("a bench taps what the display draws", () => {
  const bench = new Bench(new Counter(), 400, 300);
  expect(bench.texts()).toEqual(["0", "More"]);
  bench.tapText("More");
  bench.tapText("More");
  expect(bench.texts()).toEqual(["2", "More"]);
  expect(() => bench.rectOf("Less")).toThrow('"Less" is not drawn');
  const [x, y, width, height] = bench.rectOf("More");
  expect(x >= 0 && y >= 0 && x + width <= 400 && y + height <= 300).toBe(true);
});

/** A slider and its value in percent, and a button that shows "Late"
 * a second after it is tapped. */
class Mixer implements App<number | "wait" | "late"> {
  private value = 0;
  private late = false;

  update(
    message: number | "wait" | "late",
    commands: Commands<number | "wait" | "late">,
  ): void {
    if (message === "wait") {
      commands.after(1000, "late");
    } else if (message === "late") {
      this.late = true;
    } else {
      this.value = message;
    }
  }

  view(): View<number | "wait" | "late"> {
    const colors = {
      track: hex(0x333333),
      fill: hex(0x0000ff),
      knob: STYLE.text,
    };
    return element(new Column({ gap: 8 }), {
      children: [
        new Label(`${Math.round(this.value * 100)}%`),
        element(
          new Slider(this.value, colors, { onChange: (value) => value }),
          {
            sizing: { width: "fill", height: "fit" },
          },
        ),
        new Button(this.late ? "Late" : "Wait", STYLE, { onTap: "wait" }),
      ],
    });
  }
}

test("a bench drags what the display moves by itself", () => {
  const bench = new Bench(new Mixer(), 400, 300);
  const [, top, , height] = bench.rectOf("0%");
  // The slider is under the label, as wide as the viewport.
  const y = top + height + 8 + KNOB_SIZE / 2;
  bench.drag([KNOB_SIZE / 2, y], [200, y]);
  expect(bench.texts()[0]).toBe("50%");
  // The knob is the display's: the app answers a move with the text only.
  const sent = bench.operationCount;
  bench.pointer("down", 200, y);
  bench.pointer("move", 240, y);
  expect(bench.operationCount).toBe(sent + 1);
  bench.pointer("up", 240, y);
  // A press on the track puts the value there, with no movement.
  bench.tap(400 - KNOB_SIZE / 2, y);
  expect(bench.texts()[0]).toBe("100%");
});

test("a bench ticks the app, and lets what it waits for be over", () => {
  const bench = new Bench(new Mixer(), 400, 300);
  expect(bench.tickInterval()).toBeUndefined();
  bench.tapText("Wait");
  expect(bench.tickInterval()).toBeGreaterThan(0);
  bench.tick();
  expect(bench.texts()).toContain("Wait");
  bench.expire();
  expect(bench.texts()).toContain("Late");
  expect(bench.tickInterval()).toBeUndefined();
});

/** Shows what it was last sent from outside the display, or "Tapped". */
class Listener implements App<string> {
  private heard = "nothing";
  send: (message: string) => void = () => {};

  connect(send: (message: string) => void): void {
    this.send = send;
  }

  update(message: string): void {
    this.heard = message;
    if (message === "Tapped") {
      // As a connection that answers at once would.
      this.send("Answered");
    }
  }

  view(): View<string> {
    return new Button(this.heard, STYLE, { onTap: "Tapped" });
  }
}

test("a bench shows a message from outside the display at once", () => {
  const app = new Listener();
  const bench = new Bench(app, 400, 300);
  expect(bench.texts()).toEqual(["nothing"]);
  app.send("something");
  expect(bench.texts()).toEqual(["something"]);
  // One sent while the app handles an event follows that event.
  bench.tapText("something");
  expect(bench.texts()).toEqual(["Answered"]);
});

test("a bench's pointer can be cancelled, leave, and be one of two", () => {
  const bench = new Bench(new Counter(), 400, 300);
  const [x, y, width, height] = bench.rectOf("More");
  const middle = [x + width / 2, y + height / 2] as const;
  const background = () => bench.draw().find((one) => one.kind === "fill");
  const usual = background()?.color;
  // A cancelled press taps nothing, and the button looks as before.
  bench.pointer("down", ...middle);
  bench.now += 1000;
  expect(background()?.color).not.toEqual(usual);
  bench.pointer("cancel", ...middle);
  bench.now += 1000;
  expect(background()?.color).toEqual(usual);
  expect(bench.texts()).toEqual(["0", "More"]);
  // A pointer that leaves is over no layer.
  bench.pointer("move", ...middle);
  bench.pointer("leave", ...middle);
  // The second finger's release elsewhere is not the first one's.
  bench.pointer("down", ...middle, 1);
  bench.pointer("down", 1, 299, 2);
  bench.pointer("up", 1, 299, 2);
  expect(bench.texts()).toEqual(["0", "More"]);
  bench.pointer("up", ...middle, 1);
  expect(bench.texts()).toEqual(["1", "More"]);
});

test("a bench's viewport can change size", () => {
  const bench = new Bench(new Counter(), 400, 300);
  const [x, , width] = bench.rectOf("More");
  bench.resize(800, 300);
  const [wideX, , wideWidth] = bench.rectOf("More");
  // The column is in the middle of its viewport.
  expect(wideX + wideWidth / 2).toBe(x + width / 2 + 200);
});
