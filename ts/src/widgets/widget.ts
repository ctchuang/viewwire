// What a widget is, and what it is given by the tree that holds it.

import type { Transition } from "../animation.ts";
import type { GestureEvent, PointerPhase } from "../app.ts";
import type { LayerId } from "../layer-id.ts";
import type { SceneProxy } from "../scene-proxy.ts";
import type { Rect } from "../values.ts";
import type { Cell } from "./grid.ts";
import type { Constraints, Size, Sizing } from "./layout.ts";
import { type Style, styleProps } from "./style.ts";

/**
 * Something on screen: the type every widget implements.
 *
 * A widget owns one root layer, which the tree creates, and may create
 * more layers under it to draw itself. The tree makes the root layers of
 * the widget's children the children of its root layer, and sets every
 * frame. `Msg` is the type of the messages that the widget sends to its
 * app; a widget that sends none is a `Widget<never>`, which fits every
 * app. Only `measure` is required.
 */
export interface Widget<Msg> {
  /** Called once, when the widget joins a tree, with its root layer: the
   * time to give the layer the widget's content. */
  mount?: (ui: SceneProxy, layer: LayerId) => void;

  /** Whether the widget takes a share of the space left over along a row
   * or a column, as if it filled that axis, while fitting its content
   * across. A spacer does. */
  flexible?: () => boolean;

  /** Returns the widget's size within `constraints`, measuring its
   * children through `cx` as it needs. A size outside the constraints is
   * brought within them. */
  measure: (cx: LayoutCx, constraints: Constraints) => Size;

  /** Places the children within `size`, the size that `measure` gave,
   * through `cx`. A widget without children needs none. */
  place?: (cx: LayoutCx, size: Size) => void;

  /** Handles a press or a movement offered to the widget, or any event
   * of a pointer it captured. Returns what it did with it; without this
   * method, the widget ignores them all. */
  pointer?: (cx: EventCx<Msg>, event: WidgetPointer) => Response;

  /** Called when a pointer changed a gesture value on one of the
   * widget's layers, which the widget set with
   * `SceneProxy.setGestureValue`. */
  gesture?: (cx: EventCx<Msg>, event: GestureEvent) => void;

  /** Called when a pointer that is not down enters or leaves the widget,
   * or one of its descendants. */
  hover?: (cx: EventCx<Msg>, inside: boolean) => void;

  /** Sees each press within the widget, and each movement of a pointer a
   * descendant captured, before the descendant does. Returning true
   * takes the pointer: the descendant gets a cancellation, and this
   * widget the pointer's further events. For widgets that drag, such as
   * a scroll view. */
  intercept?: (cx: EventCx<Msg>, event: WidgetPointer) => boolean;

  /** How often the widget wants `tick`, in milliseconds, if at all. The
   * tree ticks every widget that wants it at the shortest interval any
   * of them asks for, so a widget may be ticked more often. */
  tickInterval?: () => number | undefined;

  /** Called regularly while `tickInterval` gives an interval. */
  tick?: (cx: EventCx<Msg>) => void;

  /** Called when the widget is removed, before its layers are: the time
   * to clean up what the tree does not know about, such as layers the
   * widget made outside its root layer. */
  unmount?: (ui: SceneProxy) => void;

  /** Returns the widget borrowed from its tree, with the methods that
   * change this kind of widget: a class that extends `WidgetMut`, made
   * from `borrowed`. `Widgets.get` returns it. Without it, `Widgets.get`
   * returns a plain `WidgetMut`. */
  edit?: (borrowed: Borrowed<never>) => unknown;
}

/**
 * The description of one widget, which makes it a view: how to make the
 * widget, and how to make one match a newer description.
 *
 * The widgets of this library are their own descriptions: a `Label` is a
 * view of one label. A description is never put in a tree itself, so it
 * stays as the app made it.
 */
export interface WidgetView<Msg> extends Widget<Msg> {
  /** Makes the widget that joins the tree. It may be of another class
   * than the description: two views describe the same kind of widget
   * if the descriptions are of the same class, whatever they make. */
  makeWidget(): Widget<Msg>;

  /**
   * Changes in `widget`, which is what `Widgets.get` returns for a widget
   * that matches `previous`, a description of the same class, what
   * differs in this description.
   *
   * `transition` is that of a view given one with `animate`: a widget
   * with values of its own that the display can move, such as a
   * slider's, then moves them to the new description's with it.
   */
  reconcileWidget(
    previous: never,
    widget: never,
    transition: Transition | undefined,
  ): void;

  /** Gives the widget its children and the cell each asks for with
   * `Cell.with`. Only a widget that places its children in cells has
   * it. */
  setCells?(widget: never, children: readonly CellOf[]): void;
}

/** A child, and the cell it asks for in a grid, if any. */
export type CellOf = readonly [child: WidgetId, cell: Cell | undefined];

declare const brand: unique symbol;
declare const kind: unique symbol;

/** Identifies a widget in its tree. IDs are never reused. */
export type WidgetId = number & { readonly [brand]: "WidgetId" };

/** A widget's ID that remembers the widget's type, to get the widget
 * back with `Widgets.get`. It is a `WidgetId` too, and goes wherever one
 * does. */
export type WidgetRef<T> = WidgetId & { readonly [kind]: () => T };

/** A pointer event as a widget sees it. */
export interface WidgetPointer {
  /** `"down"`, `"move"`, `"up"`, or `"cancel"`; leaving is reported
   * through `Widget.hover`. */
  readonly phase: PointerPhase;
  readonly pointerId: number;
  /** Position in the widget's coordinates, through frames only: a widget
   * with a transform sees positions as if it had none. */
  readonly x: number;
  readonly y: number;
  /** Whether the pointer is over the widget or one of its descendants. */
  readonly inside: boolean;
  /** The layer the display found under the pointer, which may be one the
   * widget made itself, or a descendant's; `undefined` over nothing. */
  readonly layer: LayerId | undefined;
}

/**
 * What a widget did with a press or a movement offered to it.
 *
 * - `"ignored"`: not for this widget: offer it to the parent.
 * - `"handled"`: used, and not offered further.
 * - `"capture"`: for a press: the widget takes the pointer, and receives
 *   its movements and its release or cancellation, wherever they happen.
 */
export type Response = "ignored" | "handled" | "capture";

/** What the tree records of a widget. Only for the library's own use. */
export interface Node<Msg> {
  readonly widget: Widget<Msg>;
  /** Whether one of the widget's methods is running: see `calling`. */
  busy: boolean;
  readonly layer: LayerId;
  parent: WidgetId | undefined;
  children: WidgetId[];
  sizing: Sizing;
  /** What `Widget.flexible` returned. */
  readonly flexible: boolean;
  /** Whether the widget changed since it was last laid out. Every
   * ancestor of a dirty widget is dirty too. */
  dirty: boolean;
  /** The constraints the widget was last measured within, and its size. */
  measured: readonly [Constraints, Size] | undefined;
  /** The frame last given to the root layer. */
  frame: Rect;
  /** Whether the widget has been given a frame since it joined its
   * parent. Its first frame is set at once. */
  placed: boolean;
  /** How the widget's own frame changes in the current layout pass, if
   * not at once. */
  moving: Transition | undefined;
  /** How the frames of the children this widget places change, if not
   * at once; see `Widgets.setLayoutTransition`. */
  layoutTransition: Transition | undefined;
  /** The layer the parent keeps between its own and this widget's root
   * layer, if it gives its children effects. */
  item: LayerId | undefined;
  /** The styles the widget's children enter from and leave to; see
   * `Widgets.setItemEffects`. */
  enter: Style | undefined;
  exit: Style | undefined;
  /** The item layers of removed children that are still leaving, in
   * drawing order, each with the child it is drawn right after:
   * `undefined` for under every child. */
  leaving: (readonly [layer: LayerId, anchor: WidgetId | undefined])[];
}

/** Why a widget cannot be laid out, or handle an event, while one of its
 * methods is running. */
export const LAID_OUT_INSIDE = "a widget is laid out inside itself";
export const HANDLES_INSIDE = "a widget handles an event inside itself";

/**
 * Runs `call`, which calls a method of the widget of `node`, and returns
 * what it returns.
 *
 * Throws `refusal` if a method of that widget is running already: a
 * widget that is laid out, or given an event, from inside one of its
 * own methods would see its state half changed. The Rust library
 * refuses the same, by taking the widget out of the tree for the call.
 * Only for the library's own use.
 */
export function calling<R>(
  node: Node<unknown>,
  refusal: string,
  call: () => R,
): R {
  if (node.busy) {
    throw new Error(refusal);
  }
  node.busy = true;
  try {
    return call();
  } finally {
    node.busy = false;
  }
}

/** What a tree lets the objects it hands to widgets and apps do. Only
 * for the library's own use. */
export interface Tree {
  node(id: WidgetId): Node<unknown>;
  measure(ui: SceneProxy, id: WidgetId, constraints: Constraints): Size;
  place(ui: SceneProxy, id: WidgetId, x: number, y: number): void;
  markDirty(id: WidgetId): void;
}

/** A widget in its tree, as `Widget.edit` receives it, to make a
 * `WidgetMut` from. */
export interface Borrowed<T> {
  readonly tree: Tree;
  readonly ui: SceneProxy;
  readonly id: WidgetRef<T>;
}

/** What `Widgets.get` returns for a widget of type `T`: what its `edit`
 * makes, or a plain `WidgetMut`. */
export type Editor<T> = T extends { edit: (borrowed: never) => infer E }
  ? E
  : WidgetMut<T>;

/** What a widget can do while it is laid out. */
export class LayoutCx {
  constructor(
    private readonly tree: Tree,
    /** The layers, for a widget that draws itself with its own. */
    readonly ui: SceneProxy,
    private readonly id: WidgetId,
  ) {}

  /** The widget's children, in drawing order. */
  get children(): readonly WidgetId[] {
    return this.tree.node(this.id).children;
  }

  /** Measures a child within `constraints`, narrowed by the child's own
   * sizing, and returns its size. */
  measure(child: WidgetId, constraints: Constraints): Size {
    this.checkChild(child);
    return this.tree.measure(this.ui, child, constraints);
  }

  /** A child's sizing. */
  sizing(child: WidgetId): Sizing {
    return this.checkChild(child).sizing;
  }

  /** Whether a child takes a share of the space left over in a row or a
   * column; see `Widget.flexible`. */
  isFlexible(child: WidgetId): boolean {
    return this.checkChild(child).flexible;
  }

  /** The size a child was last measured at. */
  size(child: WidgetId): Size {
    return this.checkChild(child).measured?.[1] ?? { width: 0, height: 0 };
  }

  /** Places a measured child with its top left corner at `x`, `y` in the
   * widget's coordinates. */
  place(child: WidgetId, x: number, y: number): void {
    this.checkChild(child);
    this.tree.place(this.ui, child, x, y);
  }

  /** The widget's root layer. */
  get layer(): LayerId {
    return this.tree.node(this.id).layer;
  }

  /** The transition the widget's own frame changes with in this layout
   * pass, or `undefined` if it changes at once: its first frame, a pass
   * for a new viewport, or a parent without a layout transition. A
   * widget that places layers of its own inside its root layer moves
   * them the same way, with `setFrame`, so that they keep up with a
   * frame that slides or grows. */
  get transition(): Transition | undefined {
    return this.tree.node(this.id).moving;
  }

  /** Gives one of the widget's own layers its frame, in the widget's
   * coordinates, changing it as the widget's own frame changes: see
   * `transition`. */
  setFrame(layer: LayerId, frame: Rect): void {
    const transition = this.transition;
    if (transition) {
      this.ui.animate(layer, { frame }, transition);
    } else {
      this.ui.set(layer, { frame });
    }
  }

  /** A child's root layer, for a widget that binds it to a gesture
   * value, as a scroll view binds its content. */
  childLayer(child: WidgetId): LayerId {
    return this.checkChild(child).layer;
  }

  private checkChild(child: WidgetId): Node<unknown> {
    const node = this.tree.node(child);
    if (node.parent !== this.id) {
      throw new Error("a widget lays out only its own children");
    }
    return node;
  }
}

/** What a widget can do while it handles an event. */
export class EventCx<Msg> {
  constructor(
    private readonly tree: Tree,
    /** Takes what the widget sends. A property, and not a method, so
     * that a context for one type of message is not taken for another's. */
    private readonly deliver: (message: Msg) => void,
    /** The layers, for a widget that draws itself with its own. */
    readonly ui: SceneProxy,
    private readonly id: WidgetId,
  ) {}

  /** Sends a message to the app, which the call that passed the event to
   * the widgets returns. */
  send(message: Msg): void {
    this.deliver(message);
  }

  /** The widget's root layer. */
  get layer(): LayerId {
    return this.tree.node(this.id).layer;
  }

  /** The widget's size, as layout last gave it. */
  get size(): Size {
    const { width, height } = this.tree.node(this.id).frame;
    return { width, height };
  }

  setStyle(style: Style): void {
    this.ui.set(this.layer, styleProps(style));
  }

  animate(to: Style, transition: Transition): void {
    this.ui.animate(this.layer, styleProps(to), transition);
  }

  /** Lays the widget out again at the next `Widgets.layout`. */
  requestLayout(): void {
    this.tree.markDirty(this.id);
  }
}

/**
 * A widget borrowed from its tree, to read or change it.
 *
 * Each kind of widget extends it with its own methods, which change the
 * widget through `state` and its layers through `ui`, and call
 * `requestLayout` when its size may have changed; the widget returns
 * that from `Widget.edit`.
 */
export class WidgetMut<T> {
  private readonly tree: Tree;
  /** The layers, to change those of the widget. */
  readonly ui: SceneProxy;
  private readonly id: WidgetRef<T>;

  constructor(borrowed: Borrowed<T>) {
    this.tree = borrowed.tree;
    this.ui = borrowed.ui;
    this.id = borrowed.id;
  }

  get widget(): T {
    return this.tree.node(this.id).widget as T;
  }

  /** The widget, with what others can only read open to change: for the
   * methods that a kind of widget adds. */
  protected get state(): { -readonly [Key in keyof T]: T[Key] } {
    return this.widget;
  }

  /** The widget's root layer. */
  get layer(): LayerId {
    return this.tree.node(this.id).layer;
  }

  /** Lays the widget out again at the next `Widgets.layout`. */
  requestLayout(): void {
    this.tree.markDirty(this.id);
  }
}
