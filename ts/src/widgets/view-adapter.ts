// Apps made of views.

import type { ViewportSize } from "../scene-proxy.ts";
import type { Cx, ImperativeApp } from "./app.ts";
import { Commands } from "./commands.ts";
import { View } from "./view.ts";
import type { WidgetId } from "./widget.ts";

/**
 * An app made of views, run as an `ImperativeApp` by `ViewAdapter`.
 *
 * The app holds its state, changes it in `update`, and describes its
 * widgets for that state in `view`.
 *
 * `Msg` is what the app's widgets send it, such as which key was tapped:
 * usually a union of objects told apart by a property, which `update`
 * handles with a `switch` that ends in `unreachable`.
 */
export interface App<Msg> {
  /** Handles a message, by changing the app's state. A message comes
   * from a widget, or from a command that an earlier `update` gave
   * `commands`. */
  update(message: Msg, commands: Commands<Msg>): void;

  /** The widgets for the app's state: one widget, which fills the
   * viewport. It is called at the start and after every message and
   * tick. */
  view(): View<Msg>;

  /** Tells the app the size of its viewport, at the start and whenever
   * it changes, before `view` is called. Layout fits the widgets to the
   * viewport without it; an app needs it only to place something by
   * hand, such as where an animation starts. */
  viewportChanged?(viewport: ViewportSize): void;
}

/**
 * Says that a place in the code is never reached, because `value` has
 * no type left to be: for the `default` of a `switch` over the kinds of
 * an app's messages, where a kind without a `case` is then a type error.
 *
 * Throws if it is reached all the same.
 */
export function unreachable(value: never): never {
  throw new Error(`unreachable: ${JSON.stringify(value)}`);
}

/** The widget of an app's view. */
function oneWidget(widgets: readonly WidgetId[]): WidgetId {
  const [root] = widgets;
  if (root === undefined || widgets.length !== 1) {
    throw new Error("an app's view describes one widget");
  }
  return root;
}

/** Runs an `App` as an `ImperativeApp`: it builds the widgets of the
 * app's view, and reconciles them with the view again after every
 * change. */
export class ViewAdapter<
  Msg,
  A extends App<Msg> = App<Msg>,
> implements ImperativeApp<Msg> {
  /** The app, to read it, or to change it outside an event, as tests do;
   * the widgets match it again at the next message. */
  readonly app: A;
  /** The view the widgets match, and the widget it describes. */
  private shown: [view: View<Msg>, root: WidgetId] | undefined;

  constructor(app: A & App<Msg>) {
    this.app = app;
  }

  /** Lets the app handle `message`, as if a widget had sent it. The
   * widgets follow at the next event; meant for tests. */
  handle(message: Msg): void {
    this.app.update(message, new Commands());
  }

  private reconcile(cx: Cx<Msg>): void {
    if (!this.shown) {
      throw new Error("the app has started");
    }
    const [previous, root] = this.shown;
    const view = this.app.view();
    const widgets: WidgetId[] = [];
    View.reconcile(view, previous, cx, [root][Symbol.iterator](), widgets);
    const newRoot = oneWidget(widgets);
    if (newRoot !== root) {
      cx.setRoot(newRoot);
    }
    this.shown = [view, newRoot];
  }

  start(cx: Cx<Msg>): WidgetId {
    this.app.viewportChanged?.(cx.viewport);
    const view = this.app.view();
    const widgets: WidgetId[] = [];
    View.build(view, cx, widgets);
    const root = oneWidget(widgets);
    this.shown = [view, root];
    return root;
  }

  update(cx: Cx<Msg>, message: Msg): void {
    this.handle(message);
    this.reconcile(cx);
  }

  viewportChanged(cx: Cx<Msg>): void {
    this.app.viewportChanged?.(cx.viewport);
    this.reconcile(cx);
  }
}
