import { expect, test } from "bun:test";
import { Sizing } from "../../src/widgets/layout.ts";
import { Column, Spacer } from "../../src/widgets/linear.ts";
import { ScrollId, ScrollView } from "../../src/widgets/scroll.ts";
import { Stack } from "../../src/widgets/stack.ts";
import type { App } from "../../src/widgets/view-adapter.ts";
import type { Commands } from "../../src/widgets/commands.ts";
import { type View, element } from "../../src/widgets/view.ts";
import { Harness } from "./model.ts";

/** A list that scrolls to its end when told to, adding a row first: its
 * message is whether to glide there. */
class Log implements App<boolean> {
  private rows = 6;
  /** The ID its commands name. */
  named: ScrollId;

  /** `scroll` is the view's ID. */
  constructor(private readonly scroll: ScrollId) {
    this.named = scroll;
  }

  update(glide: boolean, commands: Commands<boolean>): void {
    this.rows += 1;
    if (glide) {
      commands.glideTo(this.named, Infinity, { durationMs: 1000 });
    } else {
      commands.scrollTo(this.named, Infinity);
    }
  }

  view(): View<boolean> {
    const rows = Array.from({ length: this.rows }, () =>
      element(new Spacer(), { sizing: Sizing.fixed(100, 50) }),
    );
    return element(new Stack(), {
      children: element(new ScrollView("vertical", { id: this.scroll }), {
        sizing: Sizing.fixed(100, 200),
        children: element(new Column(), { children: rows }),
      }),
    });
  }
}

test("a command scrolls the view with its ID", () => {
  const scroll = ScrollId.create();
  const harness = new Harness<boolean, Log>(new Log(scroll));
  const { widgets } = harness;
  const view = widgets.cast(ScrollView, harness.child(0));
  expect(widgets.widget(view).offset).toBe(0);

  // The row that the update adds counts: 7 rows of 50 in a view of 200.
  harness.send(false);
  expect(widgets.widget(view).offset).toBe(150);
  harness.send(true);
  expect(widgets.widget(view).offset).toBe(200);

  // No two IDs are equal, and a command for an ID that no view has
  // scrolls nothing.
  harness.adapter.app.named = ScrollId.create();
  expect(harness.adapter.app.named).not.toBe(scroll);
  harness.send(false);
  expect(widgets.widget(view).offset).toBe(200);
});
