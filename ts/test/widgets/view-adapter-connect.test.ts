import { expect, test } from "bun:test";
import { SceneProxy } from "../../src/index.ts";
import { ImperativeAdapter } from "../../src/widgets/app.ts";
import type { Commands } from "../../src/widgets/commands.ts";
import { Label } from "../../src/widgets/label.ts";
import { type App, ViewAdapter } from "../../src/widgets/view-adapter.ts";
import type { View } from "../../src/widgets/view.ts";

/** Shows what it was last sent from outside. A "twice" sends itself an
 * "again" from inside `update`, and a "later" asks for a timer. */
class Outside implements App<string> {
  shown = "nothing";
  send: (message: string) => void = () => {};
  connects = 0;

  constructor(private readonly atOnce?: string) {}

  connect(send: (message: string) => void): void {
    this.connects += 1;
    this.send = send;
    if (this.atOnce !== undefined) {
      send(this.atOnce);
    }
  }

  update(message: string, commands: Commands<string>): void {
    this.shown = message;
    if (message === "twice") {
      this.send("again");
    } else if (message === "later") {
      commands.after(1000, "late");
    }
  }

  view(): View<string> {
    return new Label(this.shown);
  }
}

/** The app started, with how often it has asked to be ticked. */
function started(app: Outside) {
  const ui = new SceneProxy();
  const adapter = new ImperativeAdapter(new ViewAdapter(app));
  const woken = { times: 0 };
  adapter.onWake(() => {
    woken.times += 1;
  });
  adapter.start(ui);
  const shown = () => {
    const { widgets } = adapter;
    const label = widgets.cast(Label, widgets.root ?? (0 as never));
    return widgets.widget(label).text;
  };
  return { ui, adapter, woken, shown };
}

test("a message from outside is handled at the next tick, which it asks for", () => {
  const app = new Outside();
  const { ui, adapter, woken, shown } = started(app);
  expect(app.connects).toBe(1);
  expect(woken.times).toBe(0);
  ui.takeTransaction();

  app.send("one");
  app.send("two");
  // Only kept so far: `send` may be called from anywhere.
  expect(app.shown).toBe("nothing");
  expect(woken.times).toBe(2);
  adapter.tick(ui);
  expect(shown()).toBe("two");
  expect(ui.takeTransaction()).toBeDefined();
  // Handled once.
  app.shown = "changed by hand";
  adapter.tick(ui);
  expect(app.shown).toBe("changed by hand");
});

test("a message sent while the app connects is in its first view", () => {
  const { shown, woken } = started(new Outside("early"));
  expect(shown()).toBe("early");
  expect(woken.times).toBe(1);
});

test("a message sent from update is handled by a tick of its own", () => {
  const app = new Outside();
  const { ui, adapter, woken, shown } = started(app);
  app.send("twice");
  adapter.tick(ui);
  expect(shown()).toBe("twice");
  expect(woken.times).toBe(2);
  adapter.tick(ui);
  expect(shown()).toBe("again");
});

test("a message from outside can ask for commands", () => {
  const app = new Outside();
  const { ui, adapter, shown } = started(app);
  app.send("later");
  adapter.tick(ui);
  expect(adapter.tickInterval()).toBeDefined();
  adapter.app.expireTimers();
  adapter.tick(ui);
  expect(shown()).toBe("late");
});
