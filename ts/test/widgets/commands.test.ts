import { expect, test } from "bun:test";
import { Commands } from "../../src/widgets/commands.ts";
import { ScrollId } from "../../src/widgets/scroll.ts";

test("commands keep what an update asks for, in order", () => {
  const commands = new Commands<string>();
  const [list, other] = [ScrollId.create(), ScrollId.create()];
  expect(list).not.toBe(other);
  commands.after(250, "faded");
  commands.after(0, "now");
  commands.scrollTo(list, 120);
  const glide = { durationMs: 300 };
  commands.glideTo(other, 0, glide);
  expect(commands.timers).toEqual([
    [250, "faded"],
    [0, "now"],
  ]);
  expect(commands.scrolls).toEqual([
    [list, 120, undefined],
    [other, 0, glide],
  ]);
});
