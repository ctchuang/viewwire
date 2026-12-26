// The widget tree of one app.

import type { LayerId } from "../layer-id.ts";
import { type Transition, checkTransition } from "../animation.ts";
import type { GestureEvent, PointerEvent } from "../app.ts";
import type { Props } from "../props.ts";
import type { SceneProxy } from "../scene-proxy.ts";
import { type Rect, rect } from "../values.ts";
import { Input } from "./input.ts";
import { Constraints, type Size, Sizing, size } from "./layout.ts";
import { type Style, itemEffect, styleProps } from "./style.ts";
import {
  type Borrowed,
  type Editor,
  EventCx,
  LAID_OUT_INSIDE,
  LayoutCx,
  type Node,
  type Tree,
  type Widget,
  type WidgetId,
  WidgetMut,
  type WidgetRef,
  calling,
} from "./widget.ts";

/** The class of the widgets of type `T`, to tell them from others. */
export type WidgetClass<T> = abstract new (...args: never[]) => T;

/** Where a leaving layer drawn after `anchor` comes among `children`. */
function slot(
  children: readonly WidgetId[],
  anchor: WidgetId | undefined,
): number {
  return anchor === undefined ? 0 : children.indexOf(anchor) + 1;
}

/** The item layer of a removed widget, kept while it leaves. */
interface Exit {
  /** When the layer is removed, in milliseconds as `performance.now`
   * counts them. */
  due: number;
  readonly layer: LayerId;
  readonly parent: WidgetId;
}

/** How often leaving layers are checked, in milliseconds: they are
 * removed up to this late. */
const EXIT_RESOLUTION = 10;

/** The largest ID a widget can have, as in Rust, where it has 32 bits. */
const MAX_ID = 0xffff_ffff;

/** The widgets that are in a tree, whichever it is. */
const IN_A_TREE = new WeakSet<object>();

/**
 * The widgets of one app, as a tree, and their layout.
 *
 * Changes reach the display through the `SceneProxy` passed in. Frames
 * are set only by `layout`, which lays out again only the widgets that
 * changed, and sends only the frames that moved. A widget that places
 * children owns their frames, and decides whether they move at once or
 * with a transition: see `setLayoutTransition`. It can also let them
 * enter and leave with an effect: see `setItemEffects`. `Msg` is the type
 * of the messages that the widgets send to the app.
 *
 * Referring to a widget that does not exist is a bug in the app and
 * throws.
 */
export class Widgets<Msg> {
  private nextId = 1;
  private readonly nodes = new Map<WidgetId, Node<Msg>>();
  private rootId: WidgetId | undefined;
  /** The widget of each root layer. */
  private readonly layers = new Map<LayerId, WidgetId>();
  /** Messages sent while handling the current event. */
  private messages: Msg[] = [];
  /** Set during a layout pass that moves every frame at once. */
  private atOnce = false;
  /** The layers of removed widgets that are still leaving. */
  private exits: Exit[] = [];
  /** Which widget each pointer belongs to. */
  private readonly input = new Input<Msg>({
    node: (id) => this.node(id),
    exists: (id) => this.nodes.has(id),
    widgetOf: (layer) => this.layers.get(layer),
    cx: (ui, id) => this.cx(ui, id),
  });
  /** What the objects handed to widgets and apps may do here. */
  private readonly tree: Tree = {
    node: (id) => this.node(id),
    markDirty: (id) => this.markDirty(id),
    measure: (ui, id, constraints) => this.measure(ui, id, constraints),
    place: (ui, id, x, y) => this.place(ui, id, x, y),
  };

  /** Adds a widget, with no parent, and creates its root layer.
   *
   * Throws if the widget is in a tree already, this one or another: two
   * places on screen would then share one widget's state and layers. */
  add<T extends Widget<Msg>>(ui: SceneProxy, widget: T): WidgetRef<T> {
    if (IN_A_TREE.has(widget)) {
      throw new Error("a widget is added to a tree once");
    }
    const layer = ui.createLayer();
    widget.mount?.(ui, layer);
    if (this.nextId > MAX_ID) {
      throw new Error("widget IDs exhausted");
    }
    const id = this.nextId as WidgetRef<T>;
    this.nextId += 1;
    this.layers.set(layer, id);
    IN_A_TREE.add(widget);
    this.nodes.set(id, {
      widget,
      busy: false,
      layer,
      parent: undefined,
      children: [],
      sizing: Sizing.FIT,
      flexible: widget.flexible?.() ?? false,
      dirty: true,
      measured: undefined,
      frame: rect(0, 0, 0, 0),
      placed: false,
      moving: undefined,
      layoutTransition: undefined,
      item: undefined,
      enter: undefined,
      exit: undefined,
      leaving: [],
    });
    return id;
  }

  /** The widget, to read or change it: what its `edit` makes, with the
   * methods of its kind, or a plain `WidgetMut`. */
  get<T extends Widget<Msg>>(ui: SceneProxy, widget: WidgetRef<T>): Editor<T> {
    const node = this.node(widget);
    const borrowed: Borrowed<T> = { tree: this.tree, ui, id: widget };
    const editor = node.widget.edit?.(borrowed as Borrowed<never>);
    return (editor ?? new WidgetMut(borrowed)) as Editor<T>;
  }

  /** The widget, to read it. */
  widget<T extends Widget<Msg>>(widget: WidgetRef<T>): T {
    return this.node(widget).widget as T;
  }

  /**
   * A typed reference to the widget `id`, which must be of class `kind`.
   *
   * Throws if the widget is not a `T`.
   */
  cast<T extends Widget<Msg>>(
    kind: WidgetClass<T>,
    id: WidgetId,
  ): WidgetRef<T> {
    if (!(this.node(id).widget instanceof kind)) {
      throw new Error("a widget reference has its widget's type");
    }
    return id as WidgetRef<T>;
  }

  /** A widget of class `kind` that `matches`, if there is one: for
   * finding a widget by a name it carries, such as a scroll view's ID. */
  find<T extends Widget<Msg>>(
    kind: WidgetClass<T>,
    matches: (widget: T) => boolean,
  ): WidgetRef<T> | undefined {
    for (const [id, node] of this.nodes) {
      if (node.widget instanceof kind && matches(node.widget)) {
        return id as WidgetRef<T>;
      }
    }
    return undefined;
  }

  /** Makes `id` the widget that fills the viewport. */
  setRoot(ui: SceneProxy, id: WidgetId): void {
    if (this.node(id).parent !== undefined) {
      throw new Error("the root has no parent");
    }
    ui.setRoot(this.node(id).layer);
    this.rootId = id;
    this.markDirty(id);
  }

  get root(): WidgetId | undefined {
    return this.rootId;
  }

  /**
   * Replaces the children of `parent`, which are drawn in this order, the
   * last on top. A child that had another parent moves; a former child
   * stays, without a parent.
   *
   * Throws if the root is among the children, a child is listed twice,
   * or a child is `parent` or one of its ancestors, and then changes
   * nothing.
   */
  setChildren(
    ui: SceneProxy,
    parent: WidgetId,
    children: readonly WidgetId[],
  ): void {
    if (this.rootId !== undefined && children.includes(this.rootId)) {
      throw new Error("the root cannot be a child");
    }
    children.forEach((child, index) => {
      this.node(child);
      if (children.indexOf(child) < index) {
        throw new Error(`setChildren lists widget ${child} twice`);
      }
    });

    const node = this.node(parent);
    // Checked before anything changes: parent links that loop would
    // never let a walk to the root end.
    for (
      let above: WidgetId | undefined = parent;
      above !== undefined;
      above = this.node(above).parent
    ) {
      if (children.includes(above)) {
        throw new Error(
          `setChildren would create a cycle: widget ${above} is widget ` +
            `${parent} or one of its ancestors`,
        );
      }
    }
    const wraps = node.enter !== undefined || node.exit !== undefined;
    const entrance = this.entrance(parent);

    const previous = node.children;
    node.children = [...children];
    this.reanchor(parent, previous);
    for (const id of previous) {
      if (!children.includes(id)) {
        this.node(id).parent = undefined;
        this.unwrap(ui, id);
      }
    }
    for (const child of children) {
      const childNode = this.node(child);
      const old = childNode.parent;
      if (old === parent) {
        continue;
      }
      if (old !== undefined) {
        const oldNode = this.node(old);
        const before = oldNode.children;
        oldNode.children = before.filter((id) => id !== child);
        this.reanchor(old, before);
        this.markDirty(old);
        this.unwrap(ui, child);
      }
      childNode.parent = parent;
      // Its last frame was in another widget's coordinates.
      childNode.placed = false;
      if (wraps) {
        const item = this.wrap(ui, child);
        if (entrance) {
          ui.animateFrom(item, ...entrance);
        }
      }
    }
    this.attachChildren(ui, parent);
    this.markDirty(parent);
  }

  /** Removes a widget, its descendants, and their layers. If its parent
   * gives its children an exit, the layers stay while it plays, without
   * the widget. */
  remove(ui: SceneProxy, id: WidgetId): void {
    const layer = this.outerLayer(id);
    const exit = this.exit(id);
    const parent = this.node(id).parent;
    if (parent !== undefined) {
      const node = this.node(parent);
      const previous = node.children;
      if (exit) {
        // The layer stays where the widget was: before the layers that
        // left from right after it.
        const after = slot(previous, id);
        const found = node.leaving.findIndex(
          ([, anchor]) => slot(previous, anchor) >= after,
        );
        const at = found < 0 ? node.leaving.length : found;
        node.leaving.splice(at, 0, [layer, id]);
      }
      node.children = previous.filter((child) => child !== id);
      this.reanchor(parent, previous);
      this.markDirty(parent);
    }
    if (this.rootId === id) {
      this.rootId = undefined;
    }
    const pending = [id];
    for (let next = pending.pop(); next !== undefined; next = pending.pop()) {
      const node = this.nodes.get(next);
      if (node) {
        this.nodes.delete(next);
        this.layers.delete(node.layer);
        IN_A_TREE.delete(node.widget);
        pending.push(...node.children);
        node.widget.unmount?.(ui);
      }
    }
    // Pointers on removed widgets are forgotten.
    this.input.forget((id) => this.nodes.has(id));
    if (exit) {
      const [from, to, transition] = exit;
      ui.animate(layer, to, transition);
      const lasts = (transition.delayMs ?? 0) + transition.durationMs;
      this.exits.push({ due: performance.now() + lasts, layer, parent: from });
    } else {
      ui.remove(layer);
    }
  }

  /**
   * Makes the children of `id` enter from one style and leave to
   * another, with the widget's layout transition (see
   * `layoutTransition`): a child added after the widget was first laid
   * out starts at `enter` and animates to its own look, and a child that
   * is removed animates to `exit` before its layers go, while its
   * siblings already take its place. Only the opacity and the transform
   * of the two styles are used.
   *
   * The effects play on an item layer that the widget keeps around each
   * child, so they never meet the child's own style. Without a layout
   * transition, children come and go at once.
   */
  setItemEffects(
    ui: SceneProxy,
    id: WidgetId,
    enter: Style | undefined,
    exit: Style | undefined,
  ): void {
    const wraps = enter !== undefined || exit !== undefined;
    const node = this.node(id);
    node.enter = enter;
    node.exit = exit;
    const bare = node.children.filter(
      (child) => wraps && this.node(child).item === undefined,
    );
    if (bare.length > 0) {
      for (const child of bare) {
        this.wrap(ui, child);
      }
      this.attachChildren(ui, id);
      this.markDirty(id);
    }
  }

  /** Makes every leaving layer due, so that the next tick removes it,
   * as tests do instead of waiting. */
  expireExits(): void {
    const now = performance.now();
    for (const exit of this.exits) {
      exit.due = now;
    }
  }

  /** Gives the widget's layer its children's layers, with those that are
   * still leaving where their widgets were among them. */
  private attachChildren(ui: SceneProxy, id: WidgetId): void {
    const node = this.node(id);
    const leaving = [...node.leaving];
    const layers: LayerId[] = [];
    for (const child of [undefined, ...node.children]) {
      if (child !== undefined) {
        layers.push(this.outerLayer(child));
      }
      for (
        let next = leaving[0];
        next && next[1] === child;
        next = leaving[0]
      ) {
        layers.push(next[0]);
        leaving.shift();
      }
    }
    ui.setChildren(node.layer, layers);
  }

  /** Keeps the leaving layers of `id` in their places after its children
   * changed from `previous`: a layer drawn after a child that is gone is
   * drawn after the nearest child before that one that is still there. */
  private reanchor(id: WidgetId, previous: readonly WidgetId[]): void {
    const node = this.node(id);
    const children = node.children;
    const reanchored = node.leaving.map(([layer, anchor]) => {
      const before = previous.slice(0, slot(previous, anchor)).reverse();
      return [layer, before.find((child) => children.includes(child))] as const;
    });
    // Stable, so layers after the same child keep their order.
    reanchored.sort((a, b) => slot(children, a[1]) - slot(children, b[1]));
    node.leaving = reanchored;
  }

  /** The layer that the widget's parent holds: its item layer, or its
   * root layer. */
  private outerLayer(id: WidgetId): LayerId {
    const node = this.node(id);
    return node.item ?? node.layer;
  }

  /** Puts the widget's root layer in a new item layer, which lets
   * presses through to the widget, and returns it. */
  private wrap(ui: SceneProxy, id: WidgetId): LayerId {
    const item = ui.createLayer({ pointerTransparent: true });
    const node = this.node(id);
    ui.setChildren(item, [node.layer]);
    node.item = item;
    node.placed = false;
    return item;
  }

  /** Removes the widget's item layer, if it has one, leaving its root
   * layer without a parent. */
  private unwrap(ui: SceneProxy, id: WidgetId): void {
    const node = this.node(id);
    const item = node.item;
    if (item !== undefined) {
      node.item = undefined;
      node.placed = false;
      ui.setChildren(item, []);
      ui.remove(item);
    }
  }

  /** What a child added to `parent` now animates from and to, and how. */
  private entrance(
    parent: WidgetId,
  ): [from: Props, to: Props, transition: Transition] | undefined {
    const node = this.node(parent);
    const effect = node.placed && node.enter && itemEffect(node.enter);
    const transition = this.layoutTransition(parent);
    return effect && transition ? [...effect, transition] : undefined;
  }

  /** The parent whose exit the widget plays when it is removed, what
   * its item layer animates to, and how. */
  private exit(
    id: WidgetId,
  ): [parent: WidgetId, to: Props, transition: Transition] | undefined {
    const node = this.node(id);
    const parent = node.parent;
    if (parent === undefined || node.item === undefined || !node.placed) {
      return undefined;
    }
    const style = this.node(parent).exit;
    const effect = style && itemEffect(style);
    const transition = this.layoutTransition(parent);
    return effect && transition ? [parent, effect[0], transition] : undefined;
  }

  setSizing(id: WidgetId, sizing: Sizing): void {
    const node = this.node(id);
    if (
      node.sizing.width !== sizing.width ||
      node.sizing.height !== sizing.height
    ) {
      node.sizing = sizing;
      this.markDirty(id);
    }
  }

  sizing(id: WidgetId): Sizing {
    return this.node(id).sizing;
  }

  /**
   * Makes the frames of the children that the widget places change with
   * `transition` when layout moves or resizes them, or at once with
   * `undefined`, as they do at first. A widget without a transition
   * takes that of the nearest ancestor that has one, so that what is
   * inside a sliding widget moves with it.
   *
   * A child's first frame is always set at once, so that it appears
   * where it belongs, and so is every frame in `layoutAtOnce`.
   *
   * Throws if `transition` is one that `animate` would refuse, now and
   * not in the layout that first uses it.
   */
  setLayoutTransition(id: WidgetId, transition: Transition | undefined): void {
    if (transition) {
      checkTransition(transition);
    }
    this.node(id).layoutTransition = transition;
  }

  /** The transition the widget moves its children's frames with: its
   * own, or that of the nearest ancestor that has one. */
  layoutTransition(id: WidgetId): Transition | undefined {
    for (
      let current: WidgetId | undefined = id;
      current !== undefined;
      current = this.node(current).parent
    ) {
      const transition = this.node(current).layoutTransition;
      if (transition) {
        return transition;
      }
    }
    return undefined;
  }

  /** The widget's root layer. */
  layer(id: WidgetId): LayerId {
    return this.node(id).layer;
  }

  /** The frame layout last gave the widget, relative to its parent. */
  frame(id: WidgetId): Rect {
    return this.node(id).frame;
  }

  /** The widget's frame in the viewport, through the frames of its
   * ancestors but not their transforms. */
  frameInViewport(id: WidgetId): Rect {
    const frame = this.node(id).frame;
    let [x, y] = [frame.x, frame.y];
    for (
      let current = this.node(id).parent;
      current !== undefined;
      current = this.node(current).parent
    ) {
      x += this.node(current).frame.x;
      y += this.node(current).frame.y;
    }
    return rect(x, y, frame.width, frame.height);
  }

  parent(id: WidgetId): WidgetId | undefined {
    return this.node(id).parent;
  }

  /** The widget's children, in drawing order. */
  children(id: WidgetId): readonly WidgetId[] {
    return this.node(id).children;
  }

  exists(id: WidgetId): boolean {
    return this.nodes.has(id);
  }

  /** The number of widgets. */
  get length(): number {
    return this.nodes.size;
  }

  get isEmpty(): boolean {
    return this.nodes.size === 0;
  }

  /** Sets the widget's style at once, cancelling animations of the
   * properties it sets. */
  setStyle(ui: SceneProxy, id: WidgetId, style: Style): void {
    ui.set(this.layer(id), styleProps(style));
  }

  /** Animates the widget from its current style to `to`. */
  animate(
    ui: SceneProxy,
    id: WidgetId,
    to: Style,
    transition: Transition,
  ): void {
    ui.animate(this.layer(id), styleProps(to), transition);
  }

  /** Animates the widget from `from` to `to`. */
  animateFrom(
    ui: SceneProxy,
    id: WidgetId,
    from: Style,
    to: Style,
    transition: Transition,
  ): void {
    ui.animateFrom(
      this.layer(id),
      styleProps(from),
      styleProps(to),
      transition,
    );
  }

  /** The shortest interval at which a widget wants to be ticked, in
   * milliseconds. */
  tickInterval(): number | undefined {
    const intervals = [...this.nodes.values()]
      .map((node) => node.widget.tickInterval?.())
      .filter((interval) => interval !== undefined);
    if (this.exits.length > 0) {
      intervals.push(EXIT_RESOLUTION);
    }
    return intervals.length > 0 ? Math.min(...intervals) : undefined;
  }

  /** Removes the layers of removed widgets whose exit has played. */
  private finishExits(ui: SceneProxy): void {
    const now = performance.now();
    const due = this.exits.filter((exit) => exit.due <= now);
    this.exits = this.exits.filter((exit) => exit.due > now);
    for (const exit of due) {
      const parent = this.nodes.get(exit.parent);
      if (parent) {
        parent.leaving = parent.leaving.filter(
          ([layer]) => layer !== exit.layer,
        );
      }
      // The parent's removal took the layer with it.
      if (ui.exists(exit.layer)) {
        ui.remove(exit.layer);
      }
    }
  }

  /** Ticks every widget that wants it, and returns the messages they
   * sent. */
  tick(ui: SceneProxy): Msg[] {
    this.finishExits(ui);
    const ticking = [...this.nodes]
      .filter(([, node]) => node.widget.tickInterval?.() !== undefined)
      .map(([id]) => id);
    for (const id of ticking) {
      // A tick may remove other widgets.
      if (this.nodes.has(id)) {
        this.input.call(ui, id, (widget, cx) => widget.tick?.(cx));
      }
    }
    return this.takeMessages();
  }

  /**
   * Passes a pointer event from the display to the widgets, and returns
   * the messages they sent.
   *
   * A press goes to the widget under the pointer, then to each ancestor,
   * until one captures or handles it; an ancestor that intercepts sees
   * it first. The rest of a captured pointer goes to the widget that
   * captured it, unless an ancestor takes it over. Movement of a pointer that is
   * not down goes to the widget under it, then its ancestors, which are
   * told when it enters and leaves them.
   */
  pointer(ui: SceneProxy, event: PointerEvent): Msg[] {
    this.input.pointer(ui, event);
    return this.takeMessages();
  }

  /** Passes a gesture event from the display to the widget that owns
   * its handle, and returns the messages it sent. */
  gesture(ui: SceneProxy, event: GestureEvent): Msg[] {
    this.input.gesture(ui, event);
    return this.takeMessages();
  }

  /** What widget `id` is given to handle an event with. */
  private cx(ui: SceneProxy, id: WidgetId): EventCx<Msg> {
    return new EventCx(
      this.tree,
      (message) => this.messages.push(message),
      ui,
      id,
    );
  }

  private takeMessages(): Msg[] {
    const messages = this.messages;
    this.messages = [];
    return messages;
  }

  /** Like `layout`, but every frame changes at once, whatever
   * transitions the widgets have: for when the viewport changed, so that
   * a window being resized is not followed by animations chasing it. */
  layoutAtOnce(ui: SceneProxy): void {
    this.atOnce = true;
    try {
      this.layout(ui);
    } finally {
      this.atOnce = false;
    }
  }

  /** Lays out the widgets that changed, giving the root exactly the
   * viewport, and sends the frames that moved. */
  layout(ui: SceneProxy): void {
    if (this.rootId === undefined) {
      return;
    }
    const [width, height] = ui.viewport;
    this.measure(ui, this.rootId, Constraints.tight(size(width, height)));
    this.place(ui, this.rootId, 0, 0);
  }

  private measure(ui: SceneProxy, id: WidgetId, within: Constraints): Size {
    const node = this.node(id);
    const constraints = Sizing.apply(node.sizing, within);
    if (!node.dirty && node.measured) {
      const [last, measured] = node.measured;
      if (
        sameSize(last.min, constraints.min) &&
        sameSize(last.max, constraints.max)
      ) {
        return measured;
      }
    }
    const wanted = calling(node, LAID_OUT_INSIDE, () =>
      node.widget.measure(new LayoutCx(this.tree, ui, id), constraints),
    );
    const measured = Constraints.constrain(constraints, wanted);
    node.measured = [constraints, measured];
    return measured;
  }

  private place(ui: SceneProxy, id: WidgetId, x: number, y: number): void {
    const node = this.node(id);
    if (!node.measured) {
      throw new Error("a widget is placed after it is measured");
    }
    const [, measured] = node.measured;
    // The widget that places this one owns its frame.
    const owner = this.atOnce ? undefined : node.parent;
    const transition =
      owner === undefined ? undefined : this.layoutTransition(owner);
    node.moving = node.placed ? transition : undefined;
    const resized = !sameSize(node.frame, measured);
    const moved = node.frame.x !== x || node.frame.y !== y;
    if (moved || resized || !node.placed) {
      node.frame = rect(x, y, measured.width, measured.height);
      // With an item layer, the item is placed, and the root layer
      // fills it.
      const inside = rect(0, 0, measured.width, measured.height);
      const layers: [LayerId, Rect][] =
        node.item === undefined
          ? [[node.layer, node.frame]]
          : [
              [node.item, node.frame],
              [node.layer, inside],
            ];
      for (const [layer, frame] of layers) {
        if (node.moving) {
          ui.animate(layer, { frame }, node.moving);
        } else {
          ui.set(layer, { frame });
        }
      }
      node.placed = true;
    }
    // The children's places depend only on this widget's size and
    // theirs, and their sizes changed only if one of them is dirty.
    if (node.dirty || resized) {
      calling(node, LAID_OUT_INSIDE, () =>
        node.widget.place?.(new LayoutCx(this.tree, ui, id), measured),
      );
    }
    node.dirty = false;
  }

  /** Marks a widget and its ancestors as needing layout. */
  private markDirty(id: WidgetId): void {
    for (
      let current: WidgetId | undefined = id;
      current !== undefined;
      current = this.node(current).parent
    ) {
      this.node(current).dirty = true;
    }
  }

  private node(id: WidgetId): Node<Msg> {
    const node = this.nodes.get(id);
    if (!node) {
      throw new Error(`widget ${id} does not exist`);
    }
    return node;
  }
}

function sameSize(a: Size, b: Size): boolean {
  return a.width === b.width && a.height === b.height;
}
