// Apps made of views.

import { shortestInterval } from "../interval.ts";
import type { ViewportSize } from "../scene-proxy.ts";
import type { Cx, ImperativeApp } from "./app.ts";
import { Commands } from "./commands.ts";
import { ScrollView } from "./scroll.ts";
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

  /** How often `tick` should be called, in milliseconds, if at all. */
  tickInterval?(): number | undefined;

  /** Called every `tickInterval`. */
  tick?(): void;

  /**
   * Gives the app `send`, once, when it starts, after it was told its
   * viewport and before its first `view`:
   * the way in for messages that come from outside the display, such as
   * what arrives on a connection of the app's own. A message sent at any
   * time is handled like a widget's: `update` runs, the widgets follow
   * the new `view`, and the display is told at once. `send` only keeps
   * the message, so it may be called from anywhere, `update` included;
   * messages are handled in the order they were sent, before any that a
   * widget sends later.
   */
  connect?(send: (message: Msg) => void): void;
}

/** How often pending timers are checked, in milliseconds: they fire up
 * to this late. */
export const TIMER_RESOLUTION = 10;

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
   * the widgets match it again at the next tick. */
  readonly app: A;
  /** The view the widgets match, and the widget it describes. */
  private shown: [view: View<Msg>, root: WidgetId] | undefined;
  /** Messages to send when they are due, in the order they were asked
   * for, with when that is, in milliseconds as `performance.now` counts
   * them. */
  private timers: [due: number, message: Msg][] = [];
  /** The scrolling the app asked for, to do when the widgets match its
   * view again. */
  private scrolls: Commands<Msg>["scrolls"] = [];

  /** The messages sent from outside the display that the app has not
   * handled yet, and what asks for the tick that handles them. */
  private inbox: Msg[] = [];
  private wake: (() => void) | undefined;

  constructor(app: A & App<Msg>) {
    this.app = app;
  }

  onWake(wake: () => void): void {
    this.wake = wake;
  }

  /** Lets the app handle what was sent from outside the display. */
  private handleInbox(): void {
    for (const message of this.inbox.splice(0)) {
      this.handle(message);
    }
  }

  /** Makes every pending timer due, so that the next tick sends its
   * message, as tests do instead of waiting. */
  expireTimers(): void {
    const now = performance.now();
    this.timers = this.timers.map(([, message]) => [now, message]);
  }

  /** Lets the app handle `message`, as if a widget had sent it, and
   * keeps the commands it gives. The widgets follow at the next event or
   * tick; meant for tests. */
  handle(message: Msg): void {
    const commands = new Commands<Msg>();
    this.app.update(message, commands);
    const now = performance.now();
    for (const [delayMs, later] of commands.timers) {
      this.timers.push([now + delayMs, later]);
    }
    this.scrolls.push(...commands.scrolls);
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
    this.scroll(cx);
  }

  /** Does the scrolling the app asked for, now that the widgets match
   * its view. */
  private scroll(cx: Cx<Msg>): void {
    for (const [id, offset, transition] of this.scrolls.splice(0)) {
      const named = (scroll: ScrollView) => scroll.scrollId === id;
      const found = cx.widgets.find(ScrollView, named);
      if (found === undefined) {
        continue;
      }
      if (transition) {
        cx.get(found).glideTo(offset, transition);
      } else {
        cx.get(found).scrollTo(offset);
      }
    }
  }

  start(cx: Cx<Msg>): WidgetId {
    // The viewport comes first, as it does before every message later.
    this.app.viewportChanged?.(cx.viewport);
    this.app.connect?.((message) => {
      this.inbox.push(message);
      this.wake?.();
    });
    // What was sent at once is in the first view.
    this.handleInbox();
    const view = this.app.view();
    const widgets: WidgetId[] = [];
    View.build(view, cx, widgets);
    const root = oneWidget(widgets);
    this.shown = [view, root];
    // The first messages may have asked to scroll what was just built.
    this.scroll(cx);
    return root;
  }

  /** Messages are handled in the order they were sent: those that wait
   * from outside the display come before a widget's. */
  update(cx: Cx<Msg>, message: Msg): void {
    this.handleInbox();
    this.handle(message);
    this.reconcile(cx);
  }

  viewportChanged(cx: Cx<Msg>): void {
    // What was sent before the viewport changed is handled before.
    this.handleInbox();
    this.app.viewportChanged?.(cx.viewport);
    this.reconcile(cx);
  }

  tickInterval(): number | undefined {
    const timers = this.timers.length > 0 ? TIMER_RESOLUTION : undefined;
    // Without anything to wake, only a tick handles a message that
    // waits: ask for one at once.
    const waiting = this.inbox.length > 0 && !this.wake ? 0 : undefined;
    return shortestInterval([this.app.tickInterval?.(), timers, waiting]);
  }

  tick(cx: Cx<Msg>): void {
    this.handleInbox();
    const now = performance.now();
    const due = this.timers.filter(([at]) => at <= now);
    this.timers = this.timers.filter(([at]) => at > now);
    for (const [, message] of due) {
      this.handle(message);
    }
    this.app.tick?.();
    this.reconcile(cx);
  }
}
