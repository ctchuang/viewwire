// A description and the widget it makes may be of different classes, as
// in Rust, where a view names the type of its widget.

import { expect, test } from "bun:test";
import { SceneProxy } from "../../src/index.ts";
import { Cx } from "../../src/widgets/app.ts";
import { Cell } from "../../src/widgets/grid.ts";
import { Label } from "../../src/widgets/label.ts";
import { type Size, size } from "../../src/widgets/layout.ts";
import { Widgets } from "../../src/widgets/tree.ts";
import { View, element } from "../../src/widgets/view.ts";
import {
  type Borrowed,
  type CellOf,
  type Widget,
  type WidgetId,
  WidgetMut,
  type WidgetView,
} from "../../src/widgets/widget.ts";

/** The widget of a `Badge`: it keeps the number, and the cells its
 * children asked for. */
class BadgeWidget implements Widget<never> {
  cells: (Cell | undefined)[] = [];

  constructor(public count: number) {}

  measure(): Size {
    return size(10, 10);
  }

  edit(borrowed: Borrowed<BadgeWidget>): BadgeMut {
    return new BadgeMut(borrowed);
  }
}

class BadgeMut extends WidgetMut<BadgeWidget> {
  setCount(count: number): void {
    this.state.count = count;
  }
}

/** Describes a badge, and is never a widget in a tree itself. */
class Badge implements WidgetView<never> {
  constructor(readonly count: number) {}

  measure(): Size {
    throw new Error("a description is not laid out");
  }

  makeWidget(): BadgeWidget {
    return new BadgeWidget(this.count);
  }

  reconcileWidget(previous: Badge, widget: BadgeMut): void {
    if (previous.count !== this.count) {
      widget.setCount(this.count);
    }
  }

  setCells(widget: BadgeMut, children: readonly CellOf[]): void {
    widget.widget.cells = children.map(([, cell]) => cell);
  }
}

test("a view reconciles a widget of another class than its own", () => {
  const cx = new Cx<never>(new Widgets(), new SceneProxy());
  const first = element(new Badge(1), {
    children: Cell.with(Cell.at(1, 0), new Label("in a cell")),
  });
  let ids: WidgetId[] = [];
  View.build(first, cx, ids);
  const [id] = ids;
  const badge = cx.widgets.cast(BadgeWidget, id as WidgetId);
  expect(cx.widgets.widget(badge).count).toBe(1);
  expect(cx.widgets.widget(badge).cells).toEqual([Cell.at(1, 0)]);

  const second = element(new Badge(2), { children: new Label("anywhere") });
  const old = ids[Symbol.iterator]();
  ids = [];
  View.reconcile(second, first, cx, old, ids);
  // The widget is kept, and changed through its own editor.
  expect(ids).toEqual([badge]);
  expect(cx.widgets.widget(badge).count).toBe(2);
  expect(cx.widgets.widget(badge).cells).toEqual([undefined]);

  // A description of another class still replaces the widget.
  View.reconcile(new Label("label"), second, cx, ids[Symbol.iterator](), []);
  expect(cx.widgets.exists(badge)).toBe(false);
});
