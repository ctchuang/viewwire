import { expect, test } from "bun:test";
import { SceneProxy, rect } from "../../src/index.ts";
import { Sizing, size } from "../../src/widgets/layout.ts";
import {
  EventCx,
  LayoutCx,
  type Node,
  type Tree,
  type Widget,
  type WidgetId,
  WidgetMut,
  type WidgetRef,
} from "../../src/widgets/widget.ts";

/** Sends its name on every tick. */
class Ticker implements Widget<string> {
  name = "ticker";

  measure() {
    return size(0, 0);
  }

  tick(cx: EventCx<string>): void {
    cx.send(this.name);
  }
}

/** A tree of one widget, which records what is asked of it. */
function treeOf(widget: Ticker, ui: SceneProxy) {
  const id = 1 as WidgetRef<Ticker>;
  const node: Node<string> = {
    widget,
    busy: false,
    layer: ui.createLayer(),
    parent: undefined,
    children: [],
    sizing: Sizing.FIT,
    flexible: false,
    dirty: false,
    measured: undefined,
    frame: rect(0, 0, 0, 0),
    placed: false,
    moving: undefined,
    layoutTransition: undefined,
    item: undefined,
    enter: undefined,
    exit: undefined,
    leaving: [],
  };
  const dirty: WidgetId[] = [];
  const tree: Tree = {
    node: () => node,
    markDirty: (id) => dirty.push(id),
    measure: () => size(0, 0),
    place: () => {},
  };
  return { tree, id, node, dirty };
}

test("what a widget is handed reaches its tree", () => {
  const ui = new SceneProxy();
  const ticker = new Ticker();
  const { tree, id, node, dirty } = treeOf(ticker, ui);
  const sent: string[] = [];
  const cx = new EventCx<string>(tree, (message) => sent.push(message), ui, id);
  ticker.tick(cx);
  cx.requestLayout();
  expect(sent).toEqual(["ticker"]);
  expect(cx.layer).toBe(node.layer);
  expect(new LayoutCx(tree, ui, id).layer).toBe(node.layer);

  const borrowed = new WidgetMut({ tree, ui, id });
  borrowed.widget.name = "clock";
  borrowed.requestLayout();
  expect(ticker.name).toBe("clock");
  expect(borrowed.layer).toBe(node.layer);
  expect(dirty).toEqual([id, id]);
});

test("a widget that sends one type of message does not fit another's", () => {
  const texts: Widget<string> = new Ticker();
  // @ts-expect-error: an app that takes numbers cannot hold it.
  const numbers: Widget<number> = new Ticker();
  // A widget may send some of what its app takes.
  const either: Widget<string | number> = new Ticker();
  expect([texts, numbers, either]).toHaveLength(3);
});
