// Apps made of widgets.

import type { Transition } from "../animation.ts";
import type { GestureEvent, PointerEvent, SceneGraphApp } from "../app.ts";
import type { SceneProxy, ViewportSize } from "../scene-proxy.ts";
import type { Rect } from "../values.ts";
import type { Sizing } from "./layout.ts";
import type { Style } from "./style.ts";
import { Widgets } from "./tree.ts";
import type { Editor, Widget, WidgetId, WidgetRef } from "./widget.ts";

/**
 * An app that builds its widgets and changes them itself, run as a
 * `SceneGraphApp` by `ImperativeAdapter`.
 *
 * The app builds its widgets in `start` and changes them in `update`, in
 * answer to the messages its widgets send. Pointer events, viewport
 * changes, and layout are handled for it. Most apps describe their
 * widgets as views instead, which keeps them in step with the app's
 * state; this is for what views cannot describe yet.
 *
 * `Msg` is what the app's widgets send it, such as which key was tapped.
 */
export interface ImperativeApp<Msg> {
  /** Builds the widgets, and returns the one that fills the viewport. */
  start(cx: Cx<Msg>): WidgetId;

  /** Handles a message a widget sent. */
  update(cx: Cx<Msg>, message: Msg): void;

  /** Called when the viewport changes size, before the widgets are laid
   * out again. */
  viewportChanged?(cx: Cx<Msg>): void;

  /** How often `tick` should be called, in milliseconds, if at all. */
  tickInterval?(): number | undefined;

  /** Called every `tickInterval`, and as often as any widget asks to be
   * ticked. */
  tick?(cx: Cx<Msg>): void;

  /** Gives the app `wake`, which has it ticked at once, as
   * `SceneGraphApp.onWake` says. */
  onWake?(wake: () => void): void;
}

/** What an app made of widgets works with: its widgets, and for the rare
 * need, the layers beneath them. */
export class Cx<Msg> {
  constructor(
    readonly widgets: Widgets<Msg>,
    /** The layers beneath the widgets, for what no widget offers. */
    readonly ui: SceneProxy,
  ) {}

  /** Adds a widget, with no parent. */
  add<T extends Widget<Msg>>(widget: T): WidgetRef<T> {
    return this.widgets.add(this.ui, widget);
  }

  /** The widget, to read or change it. */
  get<T extends Widget<Msg>>(widget: WidgetRef<T>): Editor<T> {
    return this.widgets.get(this.ui, widget);
  }

  /** See `Widgets.setChildren`. */
  setChildren(parent: WidgetId, children: readonly WidgetId[]): void {
    this.widgets.setChildren(this.ui, parent, children);
  }

  /** Makes `id` the widget that fills the viewport, in place of the one
   * `ImperativeApp.start` returned. */
  setRoot(id: WidgetId): void {
    this.widgets.setRoot(this.ui, id);
  }

  /** Removes a widget and its descendants. */
  remove(id: WidgetId): void {
    this.widgets.remove(this.ui, id);
  }

  setSizing(id: WidgetId, sizing: Sizing): void {
    this.widgets.setSizing(id, sizing);
  }

  setStyle(id: WidgetId, style: Style): void {
    this.widgets.setStyle(this.ui, id, style);
  }

  animate(id: WidgetId, to: Style, transition: Transition): void {
    this.widgets.animate(this.ui, id, to, transition);
  }

  animateFrom(
    id: WidgetId,
    from: Style,
    to: Style,
    transition: Transition,
  ): void {
    this.widgets.animateFrom(this.ui, id, from, to, transition);
  }

  /** See `Widgets.setItemEffects`. */
  setItemEffects(
    id: WidgetId,
    enter: Style | undefined,
    exit: Style | undefined,
  ): void {
    this.widgets.setItemEffects(this.ui, id, enter, exit);
  }

  /** The frame layout last gave the widget, relative to its parent. */
  frame(id: WidgetId): Rect {
    return this.widgets.frame(id);
  }

  /** The size of the display's drawing area. */
  get viewport(): ViewportSize {
    return this.ui.viewport;
  }
}

/** Runs an `ImperativeApp` as a `SceneGraphApp`: it passes pointer
 * events to the widgets, hands their messages to the app, and lays the
 * widgets out after every change. */
export class ImperativeAdapter<
  Msg,
  A extends ImperativeApp<Msg> = ImperativeApp<Msg>,
> implements SceneGraphApp {
  /** The app, to read it, or to change it outside an event, as tests do. */
  readonly app: A;
  readonly widgets = new Widgets<Msg>();

  constructor(app: A & ImperativeApp<Msg>) {
    this.app = app;
  }

  /** Makes every layer of a removed widget that is still leaving due, so
   * that the next tick removes it, as tests do instead of waiting. */
  expireExits(): void {
    this.widgets.expireExits();
  }

  onWake(wake: () => void): void {
    this.app.onWake?.(wake);
  }

  start(ui: SceneProxy): void {
    const root = this.app.start(new Cx(this.widgets, ui));
    this.widgets.setRoot(ui, root);
    this.widgets.layout(ui);
  }

  viewportChanged(ui: SceneProxy): void {
    this.app.viewportChanged?.(new Cx(this.widgets, ui));
    // No animation chases a window that is being resized.
    this.widgets.layoutAtOnce(ui);
  }

  pointer(ui: SceneProxy, event: PointerEvent): void {
    this.update(ui, this.widgets.pointer(ui, event));
    this.widgets.layout(ui);
  }

  gesture(ui: SceneProxy, event: GestureEvent): void {
    this.update(ui, this.widgets.gesture(ui, event));
    this.widgets.layout(ui);
  }

  tickInterval(): number | undefined {
    const intervals = [this.app.tickInterval?.(), this.widgets.tickInterval()];
    const wanted = intervals.filter((interval) => interval !== undefined);
    return wanted.length > 0 ? Math.min(...wanted) : undefined;
  }

  tick(ui: SceneProxy): void {
    this.update(ui, this.widgets.tick(ui));
    this.app.tick?.(new Cx(this.widgets, ui));
    this.widgets.layout(ui);
  }

  /** Hands the app the messages its widgets sent. */
  private update(ui: SceneProxy, messages: Msg[]): void {
    for (const message of messages) {
      this.app.update(new Cx(this.widgets, ui), message);
    }
  }
}
