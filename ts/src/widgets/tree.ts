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

  /** The widget's root layer. */
  layer(id: WidgetId): LayerId {
    return this.node(id).layer;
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
