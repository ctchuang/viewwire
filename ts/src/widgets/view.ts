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
// label. `element` gives any of them children, a sizing, a style, and
// transitions. An array of views is a view of all their widgets, in
// order, and `undefined` and `false` are views of no widget, for what is
// shown only sometimes. `Keyed` gives views keys, and `Cell.with` a cell
// in a grid.
//
//     type Msg = { kind: "add"; amount: number } | { kind: "reset" };
//
//     class Counter implements App<Msg> {
//       private count = 0;
//
//       update(message: Msg): void {
//         switch (message.kind) {
//           case "add":
//             this.count += message.amount;
//             break;
//           case "reset":
//             this.count = 0;
//             break;
//           default:
//             unreachable(message);
//         }
//       }
//
//       view(): View<Msg> {
//         return element(new Column({ gap: 8 }), {
//           children: [
//             new Label(String(this.count)),
//             new Button("+", STYLE, { onTap: { kind: "add", amount: 1 } }),
//             this.count > 0 &&
//               new Button("Reset", STYLE, { onTap: { kind: "reset" } }),
//           ],
//         });
//       }
//     }
//
//     await serveOnStdin(new Counter());
//
// This follows the architecture of Xilem
// (https://github.com/linebender/xilem), where a tree of views is
// compared with the last to change a retained tree of widgets, and iced
// (https://github.com/iced-rs/iced) and Elm, where an app is `update` and
// `view` and its messages are plain values. "Reconcile" is React's word
// for making the retained tree match.

import {
  type Transition,
  checkTransition,
  sameTransition,
} from "../animation.ts";
import { isEmpty } from "../props.ts";
import type { Cx } from "./app.ts";
import type { Cell } from "./grid.ts";
import { Sizing } from "./layout.ts";
import {
  type Style,
  changesFrom,
  namedIn,
  sameProps,
  styleProps,
} from "./style.ts";
import type { Widget, WidgetId, WidgetRef, WidgetView } from "./widget.ts";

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
 *
 * A view is never changed once it is made: the view an app returned is
 * kept, by reference, to compare the next one with, so a view that
 * changed afterwards compares equal to itself and the widgets do not
 * follow. An app makes new views for a new state, and may keep and
 * return again one that is still right. To make the mistake loud, what
 * `element`, `Keyed`, and `Cell.with` return is frozen, and so are the
 * options and the arrays of views given to them: adding to an array of
 * children that a view already holds throws.
 */
export type View<Msg> =
  | WidgetView<Msg>
  | Element<Msg>
  | Keyed<Msg>
  | InCell<Msg>
  | readonly View<Msg>[]
  | undefined
  | false;

/** What `element` gives a widget; what is left out is as in the widget
 * alone, which fits its content and has no children. */
export interface ElementOptions<Msg> {
  readonly sizing?: Sizing;
  /** The style of the widget's root layer. A property that a later view
   * no longer names keeps its value: name it with its default to reset
   * it. */
  readonly style?: Style;
  /**
   * Animates, with this transition, what would otherwise change at once
   * when the view is reconciled:
   *
   * - The style's changes. Properties that cannot be animated, or
   *   animate only between values of the same kind, such as gradients,
   *   are still set at once, and so is the first view's style.
   * - The values of its own that the widget moves on the display, such
   *   as a slider's value.
   * - The frames of the children that the widget places: on a column, a
   *   row, a grid, or a stack, the children slide to their new places
   *   when one is added, removed, or resized. A widget inside it that
   *   has no transition of its own slides its children the same way. A
   *   child's first frame is set at once, and so are all frames when the
   *   viewport changes. In an array, a view takes over the widget in its
   *   place, so nothing moves when views are reordered; give them keys
   *   with `Keyed` to make their widgets slide.
   */
  readonly animate?: Transition;
  /** When the widget is built, the properties that this style names
   * start at its values, and animate to those of `style` with the
   * transition given as `animate`: a widget that appears can grow,
   * slide, or fade in. Only properties that `style` names too animate.
   * To make a widget appear again, give its view a new key, so that a
   * new widget is built. */
  readonly enterFrom?: Style;
  /** Makes each child that is added later enter from this style, such
   * as faded and shrunk, with the transition given as `animate`, while
   * the other children slide to make room. The children the widget is
   * built with do not enter. Only the opacity and the transform are
   * used; they play on a layer of the widget's own around the child, so
   * the child's style is free to animate too. */
  readonly itemsEnterFrom?: Style;
  /** Makes each child that is removed leave to this style, as
   * `itemsEnterFrom` makes it enter: its widget goes at once, so it no
   * longer takes presses, and what it showed stays until the transition
   * has played, while the other children already slide into its
   * place. */
  readonly itemsExitTo?: Style;
  /** The views of the widget's children: one view, or an array of
   * them. */
  readonly children?: View<Msg>;
}

/** Whether two styles that may be left out are the same. */
function sameStyle(a: Style | undefined, b: Style | undefined): boolean {
  return a === undefined || b === undefined ? a === b : sameProps(a, b);
}

/** Freezes the arrays that `view` is made of, down to the views that
 * are not arrays, which are frozen when they are made. An array that is
 * frozen already was walked before. */
function freezeLists<Msg>(view: View<Msg>): void {
  if (isList(view) && !Object.isFrozen(view)) {
    Object.freeze(view);
    view.forEach(freezeLists);
  }
}

/** One widget with its children, sizing, and style, made by `element`.
 * It is frozen, with its options and the arrays of its children: see
 * `View`. */
export class Element<Msg> {
  /** Throws if the transition given as `animate` is one that the layers
   * would refuse, so that it does not fail later, in the middle of a
   * reconciliation. */
  constructor(
    readonly widget: WidgetView<Msg>,
    readonly options: ElementOptions<Msg>,
  ) {
    if (options.animate) {
      checkTransition(options.animate);
    }
    freezeLists(options.children);
    Object.freeze(options);
    Object.freeze(this);
  }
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

/** What tells the views of a `Keyed` apart. */
export type Key = string | number;

/**
 * Views with keys, in order. A view keeps the widgets of the view that
 * had its key before, wherever it was, so items can be inserted,
 * removed, and reordered without changing the widgets of the others:
 * they keep their state, and an animation of their style starts from
 * where they were. It is frozen, as every view is: see `View`.
 */
export class Keyed<Msg = never> {
  readonly items: readonly (readonly [key: Key, view: View<Msg>])[];

  /** Throws if two views have the same key. */
  constructor(items: Iterable<readonly [Key, View<NoInfer<Msg>>]>) {
    this.items = [...items];
    const keys = new Set(this.items.map(([key]) => key));
    if (keys.size !== this.items.length) {
      throw new Error("keys are unique");
    }
    for (const [, view] of this.items) {
      freezeLists(view);
    }
    Object.freeze(this.items);
    Object.freeze(this);
  }
}

/** The widgets of a view, each in a cell of a grid, made by
 * `Cell.with`. */
export class InCell<Msg> {
  constructor(
    readonly cell: Cell,
    readonly view: View<Msg>,
  ) {
    freezeLists(view);
    Object.freeze(this);
  }
}

/** `view` without the cell it asks for, if it asks for one. */
function bare<Msg>(view: View<Msg>): Exclude<View<Msg>, InCell<Msg>> {
  return view instanceof InCell ? bare(view.view) : view;
}

/** Whether `view` describes several views in a row. */
function isList<Msg>(view: View<Msg>): view is readonly View<Msg>[] {
  return Array.isArray(view);
}

/** The views that `view` is made of, if it describes several in a row. */
function parts<Msg>(view: View<Msg>): readonly View<Msg>[] | undefined {
  if (view instanceof Keyed) {
    return view.items.map(([, item]) => item);
  }
  return isList(view) ? view : undefined;
}

/** Makes the widgets of `previous` match `view`: each view takes the
 * widgets of the view that had its key. */
function reconcileKeyed<Msg>(
  view: Keyed<Msg>,
  previous: Keyed<Msg>,
  cx: Cx<Msg>,
  old: Iterator<WidgetId>,
  widgets: WidgetId[],
): void {
  // The widgets of each previous view, by key.
  const before = new Map<Key, [View<Msg>, WidgetId[]]>();
  for (const [key, item] of previous.items) {
    const ids = Array.from({ length: count(item) }, () => next(old));
    before.set(key, [item, ids]);
  }
  for (const [key, item] of view.items) {
    const kept = before.get(key);
    if (kept) {
      before.delete(key);
      reconcile(item, kept[0], cx, kept[1][Symbol.iterator](), widgets);
    } else {
      build(item, cx, widgets);
    }
  }
  for (const [, ids] of before.values()) {
    for (const id of ids) {
      cx.remove(id);
    }
  }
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
  const { animate, enterFrom, itemsEnterFrom, itemsExitTo } = view.options;
  if (animate) {
    cx.widgets.setLayoutTransition(id, animate);
  }
  if (itemsEnterFrom !== undefined || itemsExitTo !== undefined) {
    cx.setItemEffects(id, itemsEnterFrom, itemsExitTo);
  }
  if (enterFrom && animate) {
    const to = namedIn(styleProps(style), enterFrom);
    if (!isEmpty(to)) {
      cx.animateFrom(id, namedIn(enterFrom, to), to, animate);
    }
  }
  const children: WidgetId[] = [];
  build(view.options.children, cx, children);
  if (children.length > 0) {
    cx.setChildren(id, children);
  }
  setCells(view, cx, id, children);
  return id;
}

/** Gives widget `id` the style `style` in place of `previous`: at once,
 * or with `transition` for the properties that can be animated. */
function restyle<Msg>(
  cx: Cx<Msg>,
  id: WidgetId,
  style: Style,
  previous: Style,
  transition: Transition | undefined,
): void {
  if (!transition) {
    cx.setStyle(id, style);
    return;
  }
  const [animated, set] = changesFrom(styleProps(style), previous);
  if (!isEmpty(animated)) {
    cx.animate(id, animated, transition);
  }
  if (!isEmpty(set)) {
    cx.setStyle(id, set);
  }
}

/** Makes widget `id`, which matches `previous`, and its descendants
 * match `view`, a description of the same class as `previous`. */
function reconcileOne<Msg>(
  view: Element<Msg>,
  previous: Element<Msg>,
  cx: Cx<Msg>,
  id: WidgetId,
): void {
  // The widget in the tree, which need not be of the description's
  // class: `makeWidget` may make any widget.
  const widget = cx.get(id as WidgetRef<Widget<Msg>>);
  const { sizing = Sizing.FIT, style = {}, animate } = view.options;
  const before = previous.options;
  view.widget.reconcileWidget(
    previous.widget as never,
    widget as never,
    animate,
  );
  if (!Sizing.same(sizing, before.sizing ?? Sizing.FIT)) {
    cx.setSizing(id, sizing);
  }
  if (!sameTransition(animate, before.animate)) {
    cx.widgets.setLayoutTransition(id, animate);
  }
  const { itemsEnterFrom, itemsExitTo } = view.options;
  if (
    !sameStyle(itemsEnterFrom, before.itemsEnterFrom) ||
    !sameStyle(itemsExitTo, before.itemsExitTo)
  ) {
    cx.setItemEffects(id, itemsEnterFrom, itemsExitTo);
  }
  if (!sameProps(style, before.style ?? {})) {
    restyle(cx, id, style, before.style ?? {}, animate);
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
  setCells(view, cx, id, children);
}

/** How many widgets the view describes, not counting their
 * descendants. */
function count<Msg>(view: View<Msg>): number {
  if (!view) {
    return 0;
  }
  if (view instanceof InCell) {
    return count(view.view);
  }
  const items = parts(view);
  return items ? items.reduce((sum, item) => sum + count(item), 0) : 1;
}

/** Adds, for each widget the view describes, the cell it asks for in a
 * grid, if any. */
function cells<Msg>(view: View<Msg>, wanted: (Cell | undefined)[]): void {
  const items = parts(view);
  if (view instanceof InCell || !items) {
    const cell = view instanceof InCell ? view.cell : undefined;
    wanted.push(...Array.from({ length: count(view) }, () => cell));
    return;
  }
  for (const item of items) {
    cells(item, wanted);
  }
}

/** Tells a widget that uses them the cells its children ask for. */
function setCells<Msg>(
  view: Element<Msg>,
  cx: Cx<Msg>,
  id: WidgetId,
  children: readonly WidgetId[],
): void {
  if (!view.widget.setCells) {
    return;
  }
  const wanted: (Cell | undefined)[] = [];
  cells(view.options.children, wanted);
  const widget = cx.get(id as WidgetRef<Widget<Msg>>);
  const asked = children.map((child, index) => [child, wanted[index]] as const);
  view.widget.setCells(widget as never, asked);
}

/** Makes the widgets, and adds them to `widgets`. */
function build<Msg>(view: View<Msg>, cx: Cx<Msg>, widgets: WidgetId[]): void {
  if (view instanceof InCell) {
    build(view.view, cx, widgets);
    return;
  }
  if (!view || isList(view) || view instanceof Keyed) {
    for (const item of parts(view) ?? []) {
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
  if (view instanceof Keyed || previous instanceof Keyed) {
    return undefined;
  }
  if (view instanceof InCell || previous instanceof InCell) {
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
  if (view instanceof InCell || previous instanceof InCell) {
    reconcile(bare(view), bare(previous), cx, old, widgets);
    return;
  }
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
  if (view instanceof Keyed && previous instanceof Keyed) {
    reconcileKeyed(view, previous, cx, old, widgets);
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

export const View = { count, cells, build, reconcile } as const;
