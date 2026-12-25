import { expect, test } from "bun:test";
import { SceneProxy, hex } from "../../src/index.ts";
import { Cx } from "../../src/widgets/app.ts";
import { Button } from "../../src/widgets/button.ts";
import { Label } from "../../src/widgets/label.ts";
import { Row, Spacer } from "../../src/widgets/linear.ts";
import { Widgets } from "../../src/widgets/tree.ts";
import { View } from "../../src/widgets/view.ts";
import type { Widget, WidgetId, WidgetRef } from "../../src/widgets/widget.ts";

const STYLE = {
  background: hex(0x333333),
  pressedBackground: hex(0x666666),
  text: hex(0xffffff),
};

/** Widgets that follow one view after another. */
class Shown {
  readonly cx = new Cx<string>(new Widgets(), new SceneProxy());
  private previous: View<string>;
  ids: WidgetId[] = [];

  /** The widget at `index`, which there must be. */
  id(index: number): WidgetId {
    const id = this.ids[index];
    if (id === undefined) {
      throw new Error(`no widget ${index}`);
    }
    return id;
  }

  /** Makes the widgets match `view`, and returns how many operations
   * that took. */
  show(view: View<string>): number {
    const widgets: WidgetId[] = [];
    const old = this.ids[Symbol.iterator]();
    View.reconcile(view, this.previous, this.cx, old, widgets);
    expect(old.next().done).toBe(true);
    expect(widgets).toHaveLength(View.count(view));
    [this.previous, this.ids] = [view, widgets];
    return this.cx.ui.takeTransaction()?.operations.length ?? 0;
  }

  /** The texts of the labels, and the classes of the other widgets. */
  get texts(): string[] {
    return this.ids.map((id) => {
      const widget = this.cx.widgets.widget(id as WidgetRef<Widget<string>>);
      return widget instanceof Label ? widget.text : widget.constructor.name;
    });
  }
}

test("a widget is a view of one widget, and an array of all of its views", () => {
  const view: View<string> = [
    new Label("a"),
    [new Label("b"), [new Button("+", STYLE, { onTap: "more" })]],
    undefined,
    false,
    new Row(),
  ];
  expect(View.count(view)).toBe(4);
  const nothing: View<never>[] = [undefined, false, []];
  expect(nothing.map((none) => View.count(none))).toEqual([0, 0, 0]);
  const cx = new Cx<string>(new Widgets(), new SceneProxy());
  const widgets: WidgetId[] = [];
  View.build(view, cx, widgets);
  expect(widgets).toHaveLength(4);
  expect(cx.widgets.length).toBe(4);
  // A description is not the widget itself.
  const [first] = widgets;
  const label = cx.widgets.widget(cx.widgets.cast(Label, first as WidgetId));
  expect(label).not.toBe((view as View<string>[])[0]);
  expect(label.text).toBe("a");
});

test("a view keeps the widget of the view before it, and changes what differs", () => {
  const shown = new Shown();
  expect(shown.show(new Label("a"))).toBe(2);
  const label = shown.id(0);
  expect(shown.show(new Label("a"))).toBe(0);
  expect(shown.show(new Label("b"))).toBe(1);
  expect([shown.ids, shown.texts]).toEqual([[label], ["b"]]);
});

test("a view of another class replaces the widget", () => {
  const shown = new Shown();
  shown.show([new Label("a"), new Label("b")]);
  const [first, second] = [shown.id(0), shown.id(1)];
  shown.show([new Spacer(), new Label("b")]);
  expect(shown.texts).toEqual(["Spacer", "b"]);
  expect(shown.cx.widgets.exists(first)).toBe(false);
  expect(shown.ids[1]).toBe(second);
  expect(shown.cx.widgets.length).toBe(2);
  // One widget in place of several, and the other way.
  shown.show(new Label("alone"));
  expect(shown.cx.widgets.length).toBe(1);
  shown.show([new Label("a"), new Label("b")]);
  expect(shown.texts).toEqual(["a", "b"]);
});

test("a view that comes and goes leaves the others their widgets", () => {
  const shown = new Shown();
  const view = (banner: boolean): View<string> => [
    new Label("a"),
    banner && new Label("banner"),
    new Label("z"),
  ];
  shown.show(view(false));
  const before = shown.ids;
  shown.show(view(true));
  expect(shown.texts).toEqual(["a", "banner", "z"]);
  expect([shown.ids[0], shown.ids[2]]).toEqual(before);
  const banner = shown.id(1);
  shown.show(view(false));
  expect(shown.ids).toEqual(before);
  expect(shown.cx.widgets.exists(banner)).toBe(false);
});

test("an array of views grows and shrinks at its end", () => {
  const shown = new Shown();
  const rows = (texts: string[]): View<string> => [
    texts.map((text) => new Label(text)),
    new Label("end"),
  ];
  shown.show(rows([]));
  const end = shown.id(0);
  shown.show(rows(["a", "b", "c"]));
  const first = shown.id(0);
  expect(shown.texts).toEqual(["a", "b", "c", "end"]);
  shown.show(rows(["x"]));
  expect(shown.ids).toEqual([first, end]);
  expect(shown.texts).toEqual(["x", "end"]);
  expect(shown.cx.widgets.length).toBe(2);
});

test("a view sends only messages its app takes", () => {
  const more = new Button("+", STYLE, { onTap: "more" as const });
  const views: View<"more" | "less">[] = [
    more,
    [new Label("a"), new Button("-", STYLE, { onTap: "less" })],
    // @ts-expect-error: this button would send a message the app lacks.
    new Button("?", STYLE, { onTap: "other" }),
    // @ts-expect-error: and this one a number, in an array.
    [new Label("a"), [new Button("3", STYLE, { onTap: 3 })]],
  ];
  // A view that sends nothing fits every app.
  const quiet: View<never> = [new Label("a"), new Spacer()];
  const fits: View<number> = quiet;
  expect([View.count(views), View.count(fits)]).toEqual([6, 2]);
});

test("reconciling needs the widgets of the previous view", () => {
  const cx = new Cx<string>(new Widgets(), new SceneProxy());
  const none: WidgetId[] = [];
  const view = new Label("a");
  expect(() =>
    View.reconcile(view, view, cx, none[Symbol.iterator](), []),
  ).toThrow("a view's widget exists");
});
