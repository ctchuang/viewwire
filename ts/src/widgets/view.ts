// Views: an app describes its widgets, and the widgets are made to match.
//
// A view is a short-lived description of widgets, such as a column with a
// label and a button in it. An app made of views describes the widgets
// for its current state, and after every message the new description is
// compared with the last one, and only what differs changes in the
// widgets, and so in the scene graph. The app never changes a widget by
// hand, so no change of state can leave the screen out of date.
//
// The widgets themselves are the descriptions: a `Label` is a view of one
// label. An array of views is a view of all their widgets, in order, and
// `undefined` and `false` are views of no widget, for what is shown only
// sometimes.
//
// This follows the architecture of Xilem
// (https://github.com/linebender/xilem), where a tree of views is
// compared with the last to change a retained tree of widgets, and iced
// (https://github.com/iced-rs/iced) and Elm, where an app is `update` and
// `view` and its messages are plain values. "Reconcile" is React's word
// for making the retained tree match.

import type { Cx } from "./app.ts";
import type { WidgetClass } from "./tree.ts";
import type { Widget, WidgetId, WidgetView } from "./widget.ts";

/**
 * A description of widgets: none, one, or several in a row.
 *
 * Most views describe one widget and its descendants. An array describes
 * the widgets of its views, one after another, as the children of a
 * widget; `undefined` and `false` describe none, so that `shown && view`
 * is a view too. `Msg` is the type of the messages the widgets send: a
 * view whose widgets would send anything else is not a `View<Msg>`.
 *
 * When a view is reconciled with the one before it, each view in an
 * array takes over the widgets of the view that had its place before: a
 * widget is kept if the two describe widgets of the same class, and is
 * replaced by a new one otherwise. So a view that comes and goes should
 * leave `undefined` or `false` in its place, and a list whose items move
 * should be an array of its own, in which an item added or removed in
 * the middle changes every widget after it.
 */
export type View<Msg> =
  WidgetView<Msg> | readonly View<Msg>[] | undefined | false;

/** Whether `view` describes several views in a row. */
function isList<Msg>(view: View<Msg>): view is readonly View<Msg>[] {
  return Array.isArray(view);
}

/** How many widgets the view describes, not counting their
 * descendants. */
function count<Msg>(view: View<Msg>): number {
  if (!view) {
    return 0;
  }
  if (isList(view)) {
    return view.reduce((sum, item) => sum + count(item), 0);
  }
  return 1;
}

/** Makes the widgets, and adds them to `widgets`. */
function build<Msg>(view: View<Msg>, cx: Cx<Msg>, widgets: WidgetId[]): void {
  if (!view) {
    return;
  }
  if (isList(view)) {
    for (const item of view) {
      build(item, cx, widgets);
    }
    return;
  }
  widgets.push(cx.add(view.makeWidget()));
}

/** The next of the widgets of a previous view. */
function next(old: Iterator<WidgetId>): WidgetId {
  const result = old.next();
  if (result.done) {
    throw new Error("a view's widget exists");
  }
  return result.value;
}

/** Removes the widgets of a view that is gone. */
function remove<Msg>(
  gone: View<Msg>,
  cx: Cx<Msg>,
  old: Iterator<WidgetId>,
): void {
  for (let left = count(gone); left > 0; left -= 1) {
    cx.remove(next(old));
  }
}

/**
 * Makes the widgets of `previous` match `view`, changing only what
 * differs. It takes them from `old`, as many as `previous` counts, and
 * adds those of `view` to `widgets`. Widgets no longer described are
 * removed.
 */
function reconcile<Msg>(
  view: View<Msg>,
  previous: View<Msg>,
  cx: Cx<Msg>,
  old: Iterator<WidgetId>,
  widgets: WidgetId[],
): void {
  if (isList(view) && isList(previous)) {
    view.forEach((item, index) => {
      if (index < previous.length) {
        reconcile(item, previous[index], cx, old, widgets);
      } else {
        build(item, cx, widgets);
      }
    });
    for (const gone of previous.slice(view.length)) {
      remove(gone, cx, old);
    }
  } else if (
    view &&
    previous &&
    !isList(view) &&
    !isList(previous) &&
    view.constructor === previous.constructor
  ) {
    const id = next(old);
    const kind = view.constructor as WidgetClass<Widget<Msg>>;
    const widget = cx.get(cx.widgets.cast(kind, id));
    view.reconcileWidget(previous as never, widget as never, undefined);
    widgets.push(id);
  } else {
    // A view of another kind: its widgets are replaced.
    remove(previous, cx, old);
    build(view, cx, widgets);
  }
}

export const View = { count, build, reconcile } as const;
