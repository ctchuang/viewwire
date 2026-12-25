// The widget tree of one app.

import type { LayerId } from "../layer-id.ts";
import type { SceneProxy } from "../scene-proxy.ts";
import { rect } from "../values.ts";
import { Sizing } from "./layout.ts";
import {
  type Borrowed,
  type Editor,
  type Node,
  type Tree,
  type Widget,
  type WidgetId,
  WidgetMut,
  type WidgetRef,
} from "./widget.ts";

/** The class of the widgets of type `T`, to tell them from others. */
export type WidgetClass<T> = abstract new (...args: never[]) => T;

/** The largest ID a widget can have, as in Rust, where it has 32 bits. */
const MAX_ID = 0xffff_ffff;

/**
 * The widgets of one app, as a tree, and their layout.
 *
 * Changes reach the display through the `SceneProxy` passed in. `Msg` is
 * the type of the messages that the widgets send to the app.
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
  /** What the objects handed to widgets and apps may do here. */
  private readonly tree: Tree = {
    node: (id) => this.node(id),
    markDirty: (id) => this.markDirty(id),
  };

  /** Adds a widget, with no parent, and creates its root layer. */
  add<T extends Widget<Msg>>(ui: SceneProxy, widget: T): WidgetRef<T> {
    const layer = ui.createLayer();
    widget.mount?.(ui, layer);
    if (this.nextId > MAX_ID) {
      throw new Error("widget IDs exhausted");
    }
    const id = this.nextId as WidgetRef<T>;
    this.nextId += 1;
    this.layers.set(layer, id);
    this.nodes.set(id, {
      widget,
      layer,
      parent: undefined,
      children: [],
      sizing: Sizing.FIT,
      flexible: widget.flexible?.() ?? false,
      dirty: true,
      measured: undefined,
      frame: rect(0, 0, 0, 0),
      placed: false,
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
   * or a child is `parent` or one of its ancestors.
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
    const previous = node.children;
    node.children = [...children];
    for (const id of previous) {
      if (!children.includes(id)) {
        this.node(id).parent = undefined;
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
        oldNode.children = oldNode.children.filter((id) => id !== child);
        this.markDirty(old);
      }
      childNode.parent = parent;
      // Its last frame was in another widget's coordinates.
      childNode.placed = false;
    }
    // Refuses cycles.
    this.attachChildren(ui, parent);
    this.markDirty(parent);
  }

  /** Removes a widget, its descendants, and their layers. */
  remove(ui: SceneProxy, id: WidgetId): void {
    const { layer, parent } = this.node(id);
    if (parent !== undefined) {
      const node = this.node(parent);
      node.children = node.children.filter((child) => child !== id);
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
        pending.push(...node.children);
        node.widget.unmount?.(ui);
      }
    }
    ui.remove(layer);
  }

  /** Gives the widget's layer its children's layers. */
  private attachChildren(ui: SceneProxy, id: WidgetId): void {
    const node = this.node(id);
    const layers = node.children.map((child) => this.node(child).layer);
    ui.setChildren(node.layer, layers);
  }

  /** The widget's root layer. */
  layer(id: WidgetId): LayerId {
    return this.node(id).layer;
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
