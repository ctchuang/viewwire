import { expect, test } from "bun:test";
import type { SceneGraphApp } from "../src/app.ts";
import { intoSceneGraphApp } from "../src/into.ts";
import { type Cx, ImperativeAdapter } from "../src/widgets/app.ts";
import { Label } from "../src/widgets/label.ts";
import type { View } from "../src/widgets/view.ts";
import type { App } from "../src/widgets/view-adapter.ts";
import type { WidgetId } from "../src/widgets/widget.ts";
import { Bench } from "./bench.ts";

/** An app made of views, with whatever else `extra` gives it. */
function views(extra: object): App<never> {
  const app: App<never> = {
    update() {},
    view(): View<never> {
      return new Label("views");
    },
  };
  return Object.assign(app, extra);
}

test("an app of views with a property called start is run as views", () => {
  const bench = new Bench(views({ start: 1234 }));
  expect(bench.texts()).toEqual(["views"]);
  // So is one whose prototype, not the object, has the methods.
  class Counter implements App<never> {
    readonly start = new Date(0);
    update(): void {}
    view(): View<never> {
      return new Label("class");
    }
  }
  expect(new Bench(new Counter()).texts()).toEqual(["class"]);
});

test("an app that could be of views or of layers is refused", () => {
  expect(() => intoSceneGraphApp(views({ start() {} }))).toThrow("ambiguous");
});

test("an app of layers stays as it is, whatever else it has", () => {
  const layers: SceneGraphApp & { view: string } = { start() {}, view: "x" };
  expect(intoSceneGraphApp(layers)).toBe(layers);
  const adapter = new ImperativeAdapter({
    start: (cx: Cx<never>): WidgetId => cx.add(new Label("imperative")),
    update() {},
  });
  expect(intoSceneGraphApp(adapter)).toBe(adapter);
});

test("an imperative app without its adapter is refused", () => {
  const bare = {
    start: (cx: Cx<never>): WidgetId => cx.add(new Label("bare")),
    update() {},
  };
  // The types refuse it too, which only a cast gets past.
  expect(() => intoSceneGraphApp(bare as unknown as SceneGraphApp)).toThrow(
    "wrap it in `new ImperativeAdapter(app)`",
  );
});

test("an object that is no app is refused", () => {
  const none = { view() {} } as unknown as SceneGraphApp;
  expect(() => intoSceneGraphApp(none)).toThrow("an app has `view`");
});
