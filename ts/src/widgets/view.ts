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
// label. `element` gives any of them children, a sizing, and a style. An
// array of views is a view of all their widgets, in order, and
// `undefined` and `false` are views of no widget, for what is shown only
// sometimes.
//
// This follows the architecture of Xilem
// (https://github.com/linebender/xilem), where a tree of views is
// compared with the last to change a retained tree of widgets, and iced
// (https://github.com/iced-rs/iced) and Elm, where an app is `update` and
// `view` and its messages are plain values. "Reconcile" is React's word
// for making the retained tree match.

import { isEmpty } from "../props.ts";
import type { Cx } from "./app.ts";
import { Sizing } from "./layout.ts";
import { type Style, sameProps, styleProps } from "./style.ts";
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
  WidgetView<Msg> | Element<Msg> | readonly View<Msg>[] | undefined | false;

/** What `element` gives a widget; what is left out is as in the widget
 * alone, which fits its content and has no children. */
export interface ElementOptions<Msg> {
  readonly sizing?: Sizing;
  /** The style of the widget's root layer. A property that a later view
   * no longer names keeps its value: name it with its default to reset
   * it. */
  readonly style?: Style;
  /** The views of the widget's children: one view, or an array of
   * them. */
  readonly children?: View<Msg>;
}

/** One widget with its children, sizing, and style, made by `element`. */
export class Element<Msg> {
  constructor(
    readonly widget: WidgetView<Msg>,
    readonly options: ElementOptions<Msg>,
  ) {}
}

/**
 * A view of the widget that `widget` describes, with what `options` give
 * it: its children, a sizing, and a style.
 *
 * The messages its widgets may send are those of the view it becomes a
 * part of, such as what an app's `view` returns. Where nothing says, as
 * for a view kept in a variable, name them: `element<Msg>(...)`.
 */
export function element<Msg = never>(
  widget: WidgetView<NoInfer<Msg>>,
  options: ElementOptions<NoInfer<Msg>> = {},
): Element<Msg> {
  return new Element(widget, options);
}

/** Whether `view` describes several views in a row. */
function isList<Msg>(view: View<Msg>): view is readonly View<Msg>[] {
  return Array.isArray(view);
}

/** The view of one widget as an element: itself, or the widget with
 * nothing given to it. */
function alone<Msg>(view: WidgetView<Msg> | Element<Msg>): Element<Msg> {
  return view instanceof Element ? view : new Element(view, {});
}

/** Makes the widget of `view` and its descendants, and returns it. */
function buildOne<Msg>(view: Element<Msg>, cx: Cx<Msg>): WidgetId {
  const { sizing = Sizing.FIT, style = {} } = view.options;
  const id = cx.add(view.widget.makeWidget());
  if (!Sizing.same(sizing, Sizing.FIT)) {
    cx.setSizing(id, sizing);
  }
  if (!isEmpty(styleProps(style))) {
    cx.setStyle(id, style);
  }
  const children: WidgetId[] = [];
  build(view.options.children, cx, children);
  if (children.length > 0) {
    cx.setChildren(id, children);
  }
  return id;
}

/** Makes widget `id`, which matches `previous`, and its descendants
 * match `view`, which describes a widget of the same class. */
function reconcileOne<Msg>(
  view: Element<Msg>,
  previous: Element<Msg>,
  cx: Cx<Msg>,
  id: WidgetId,
): void {
  const kind = view.widget.constructor as WidgetClass<Widget<Msg>>;
  const widget = cx.get(cx.widgets.cast(kind, id));
  view.widget.reconcileWidget(
    previous.widget as never,
    widget as never,
    undefined,
  );
  const { sizing = Sizing.FIT, style = {} } = view.options;
  const before = previous.options;
  if (!Sizing.same(sizing, before.sizing ?? Sizing.FIT)) {
    cx.setSizing(id, sizing);
  }
  if (!sameProps(style, before.style ?? {})) {
    cx.setStyle(id, style);
  }
  const old = cx.widgets.children(id);
  const children: WidgetId[] = [];
  reconcile(
    view.options.children,
    before.children,
    cx,
    old[Symbol.iterator](),
    children,
  );
  if (
    children.length !== old.length ||
    children.some((child, index) => child !== old[index])
  ) {
    cx.setChildren(id, children);
  }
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
  widgets.push(buildOne(alone(view), cx));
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

/** The two views as elements, if both describe one widget, of the same
 * class. */
function sameClass<Msg>(
  view: View<Msg>,
  previous: View<Msg>,
): [now: Element<Msg>, before: Element<Msg>] | undefined {
  if (!view || !previous || isList(view) || isList(previous)) {
    return undefined;
  }
  const [now, before] = [alone(view), alone(previous)];
  const same = now.widget.constructor === before.widget.constructor;
  return same ? [now, before] : undefined;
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
    return;
  }
  const same = sameClass(view, previous);
  if (same) {
    const id = next(old);
    reconcileOne(...same, cx, id);
    widgets.push(id);
  } else {
    // A view of another kind: its widgets are replaced.
    remove(previous, cx, old);
    build(view, cx, widgets);
  }
}

export const View = { count, build, reconcile } as const;
