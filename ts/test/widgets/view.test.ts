import { expect, test } from "bun:test";
import { SceneProxy, hex } from "../../src/index.ts";
import { Cx } from "../../src/widgets/app.ts";
import { Button } from "../../src/widgets/button.ts";
import { Label } from "../../src/widgets/label.ts";
import { Sizing } from "../../src/widgets/layout.ts";
import { Row, Spacer } from "../../src/widgets/linear.ts";
import { Stack } from "../../src/widgets/stack.ts";
import { Widgets } from "../../src/widgets/tree.ts";
import { Keyed, View, element } from "../../src/widgets/view.ts";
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

/** The frames, relative to their parents, of the widgets `ids`. */
function frames(shown: Shown, ids: readonly WidgetId[]): number[][] {
  shown.cx.widgets.layout(shown.cx.ui);
  return ids.map((id) => {
    const { x, y, width, height } = shown.cx.frame(id);
    return [x, y, width, height];
  });
}

test("an element gives a widget children, a sizing, and a style", () => {
  const shown = new Shown();
  const view = (color: number, wide: boolean, rows: string[]) =>
    element<string>(new Row({ gap: 2 }), {
      sizing: wide ? Sizing.FILL : Sizing.fixed(100, 50),
      style: { backgroundColor: hex(color), opacity: 0.5 },
      children: [
        rows.map((row) => new Label(row)),
        element(new Stack(), { sizing: Sizing.fixed(10, 10) }),
      ],
    });
  shown.show(view(0xff0000, false, ["a"]));
  const row = shown.id(0);
  shown.cx.setRoot(row);
  const { widgets } = shown.cx;
  const children = widgets.children(row);
  expect(children).toHaveLength(2);
  expect(widgets.sizing(row)).toEqual(Sizing.fixed(100, 50));
  expect(frames(shown, children)[1]).toEqual([11, 295, 10, 10]);
  expect(shown.cx.ui.takeTransaction()).toBeDefined();

  // The same view changes nothing; another style is set, whole.
  expect(shown.show(view(0xff0000, false, ["a"]))).toBe(0);
  expect(shown.show(view(0x00ff00, false, ["a"]))).toBe(1);
  // Another sizing reaches the tree, and a new child joins the others.
  expect(shown.show(view(0x00ff00, true, ["a", "b"]))).toBeGreaterThan(0);
  expect(shown.ids).toEqual([row]);
  expect(widgets.sizing(row)).toEqual(Sizing.FILL);
  const after = widgets.children(row);
  expect([after[0], after[2]]).toEqual([...children]);
  expect(frames(shown, after)[2]).toEqual([22, 295, 10, 10]);
});

test("a widget alone is an element with nothing given to it", () => {
  const shown = new Shown();
  shown.show(new Row());
  const row = shown.id(0);
  shown.show(element(new Row(), { children: new Label("a") }));
  expect(shown.ids).toEqual([row]);
  expect(shown.cx.widgets.children(row)).toHaveLength(1);
  shown.show(new Row({ gap: 4 }));
  expect(shown.ids).toEqual([row]);
  expect(shown.cx.widgets.children(row)).toEqual([]);
  expect(shown.cx.widgets.length).toBe(1);
});

test("an element sends only messages its app takes", () => {
  const view = (): View<"more"> =>
    element(new Row(), {
      children: [
        new Button("+", STYLE, { onTap: "more" }),
        // @ts-expect-error: this button would send a message the app lacks.
        new Button("-", STYLE, { onTap: "less" }),
        // @ts-expect-error: and so would this one, further down.
        element(new Row(), { children: new Button("-", STYLE, { onTap: 1 }) }),
      ],
    });
  // Where nothing says what the app takes, the element sends nothing.
  const quiet = element(new Row(), { children: new Label("a") });
  // @ts-expect-error: so a button that sends needs the messages named.
  element(new Row(), { children: new Button("+", STYLE, { onTap: "more" }) });
  const named = element<"more">(new Button("+", STYLE, { onTap: "more" }));
  const views: View<"more"> = [view(), quiet, named];
  expect(View.count(views)).toBe(3);
});

test("keyed views keep their widgets wherever they move", () => {
  const shown = new Shown();
  const view = (keys: number[]): View<string> => [
    new Keyed(keys.map((key) => [key, new Label(String(key))])),
    new Label("end"),
  ];
  shown.show(view([1, 2, 3]));
  const [one, two, three] = [shown.id(0), shown.id(1), shown.id(2)];
  const end = shown.id(3);
  // 3 moves to the front, 2 goes, 4 comes; 1 and 3 keep their widgets.
  shown.show(view([3, 1, 4]));
  expect(shown.texts).toEqual(["3", "1", "4", "end"]);
  expect([shown.id(0), shown.id(1), shown.id(3)]).toEqual([three, one, end]);
  expect(shown.cx.widgets.exists(two)).toBe(false);
  expect(shown.cx.widgets.length).toBe(4);
  // The same keys in the same order change nothing.
  expect(shown.show(view([3, 1, 4]))).toBe(0);
  // In place of a view of another kind, every widget is new.
  shown.show([[new Label("a")], new Label("end")]);
  expect(shown.texts).toEqual(["a", "end"]);
  expect(shown.cx.widgets.exists(three)).toBe(false);
});

test("a keyed view may describe several widgets, or none", () => {
  const shown = new Shown();
  const pair = (text: string) => [new Label(text), new Label(`${text}!`)];
  shown.show(
    new Keyed([
      ["a", pair("a")],
      ["b", false],
      ["c", pair("c")],
    ]),
  );
  const before = shown.ids;
  shown.show(
    new Keyed([
      ["c", pair("c")],
      ["b", new Label("b")],
    ]),
  );
  expect(shown.texts).toEqual(["c", "c!", "b"]);
  expect(shown.ids.slice(0, 2)).toEqual(before.slice(2));
  expect(shown.cx.widgets.length).toBe(3);
});

test("keys are unique, and keyed views send what their app takes", () => {
  const twice = [2, 2].map((key) => [key, new Label("a")] as const);
  expect(() => new Keyed(twice)).toThrow("keys are unique");
  const button = (onTap: string) => new Button("+", STYLE, { onTap });
  const fits: View<string> = new Keyed([["a", button("more")]]);
  // @ts-expect-error: these buttons would send text to an app of numbers.
  const other: View<number> = new Keyed([["a", button("more")]]);
  expect([View.count(fits), View.count(other)]).toEqual([1, 1]);
});
