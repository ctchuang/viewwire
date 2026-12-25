// Apps made of widgets.

import type { Transition } from "../animation.ts";
import type { SceneProxy, ViewportSize } from "../scene-proxy.ts";
import type { Rect } from "../values.ts";
import type { Sizing } from "./layout.ts";
import type { Style } from "./style.ts";
import type { Widgets } from "./tree.ts";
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
