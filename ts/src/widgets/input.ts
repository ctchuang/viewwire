// Passing pointer events to widgets: capture, interception, and hover.

import type { GestureEvent, PointerEvent } from "../app.ts";
import type { LayerId } from "../layer-id.ts";
import type { SceneProxy } from "../scene-proxy.ts";
import {
  type EventCx,
  HANDLES_INSIDE,
  type Node,
  type Response,
  type Widget,
  type WidgetId,
  type WidgetPointer,
  calling,
} from "./widget.ts";

/** What passing events needs of the tree. */
export interface InputHost<Msg> {
  node(id: WidgetId): Node<Msg>;
  exists(id: WidgetId): boolean;
  /** The widget whose root layer `layer` is, if any. */
  widgetOf(layer: LayerId): WidgetId | undefined;
  /** What widget `id` is given to handle an event with. */
  cx(ui: SceneProxy, id: WidgetId): EventCx<Msg>;
}

/** Which widget each pointer belongs to, for the tree that passes it
 * the display's events. Only for the library's own use. */
export class Input<Msg> {
  /** The widget that captured each pointer. */
  private readonly captures = new Map<number, WidgetId>();
  /** The widgets each pointer that is not down is over, deepest first. */
  private readonly hovered = new Map<number, WidgetId[]>();

  constructor(private readonly host: InputHost<Msg>) {}

  /** Passes a pointer event from the display to the widgets. */
  pointer(ui: SceneProxy, event: PointerEvent): void {
    const { layer, pointerId } = event;
    const hit = layer === undefined ? undefined : this.widgetAt(ui, layer);
    const captor = this.captures.get(pointerId);
    if (event.phase === "down") {
      this.press(ui, event, hit);
    } else if (captor !== undefined && event.phase === "move") {
      this.drag(ui, event, hit, captor);
    } else if (event.phase === "move") {
      this.hoverAt(ui, event, hit);
    } else if (event.phase === "leave") {
      this.hoverChain(ui, pointerId, []);
    } else if (captor !== undefined) {
      this.captures.delete(pointerId);
      this.deliver(ui, captor, event, hit);
    }
  }

  /** Passes a gesture event from the display to the widget that owns
   * its handle. */
  gesture(ui: SceneProxy, event: GestureEvent): void {
    const id = this.widgetAt(ui, event.layer);
    if (id !== undefined) {
      this.call(ui, id, (widget, cx) => widget.gesture?.(cx, event));
    }
  }

  /** Forgets the pointers on widgets that no longer `exist`. */
  forget(exists: (id: WidgetId) => boolean): void {
    for (const [pointer, id] of this.captures) {
      if (!exists(id)) {
        this.captures.delete(pointer);
      }
    }
    for (const [pointer, chain] of this.hovered) {
      this.hovered.set(pointer, chain.filter(exists));
    }
  }

  private press(
    ui: SceneProxy,
    event: PointerEvent,
    hit: WidgetId | undefined,
  ): void {
    if (hit === undefined) {
      return;
    }
    const chain = this.ancestors(hit);
    for (const id of chain.toReversed()) {
      if (this.intercepts(ui, id, event, hit)) {
        this.captures.set(event.pointerId, id);
        return;
      }
    }
    for (const id of chain) {
      const response = this.deliver(ui, id, event, hit);
      if (response === "capture") {
        this.captures.set(event.pointerId, id);
      }
      if (response !== "ignored") {
        return;
      }
    }
  }

  private drag(
    ui: SceneProxy,
    event: PointerEvent,
    hit: WidgetId | undefined,
    captor: WidgetId,
  ): void {
    // Ancestors may take the pointer over, the outermost first.
    for (const id of this.ancestors(captor).slice(1).reverse()) {
      if (this.intercepts(ui, id, event, hit)) {
        this.deliver(ui, captor, { ...event, phase: "cancel" }, hit);
        this.captures.set(event.pointerId, id);
        return;
      }
    }
    this.deliver(ui, captor, event, hit);
  }

  private hoverAt(
    ui: SceneProxy,
    event: PointerEvent,
    hit: WidgetId | undefined,
  ): void {
    const chain = hit === undefined ? [] : this.ancestors(hit);
    this.hoverChain(ui, event.pointerId, chain);
    for (const id of chain) {
      if (this.deliver(ui, id, event, hit) !== "ignored") {
        break;
      }
    }
  }

  /** Makes `chain`, deepest first, the widgets a pointer is over,
   * telling those it left and those it entered. */
  private hoverChain(
    ui: SceneProxy,
    pointerId: number,
    chain: WidgetId[],
  ): void {
    const old = this.hovered.get(pointerId) ?? [];
    this.hovered.delete(pointerId);
    const tell = (id: WidgetId, inside: boolean) =>
      this.call(ui, id, (widget, cx) => widget.hover?.(cx, inside));
    for (const id of old) {
      // A widget that one told before it removed has nothing to leave.
      if (!chain.includes(id) && this.host.exists(id)) {
        tell(id, false);
      }
    }
    for (const id of chain.toReversed()) {
      if (!old.includes(id)) {
        tell(id, true);
      }
    }
    if (chain.length > 0) {
      this.hovered.set(pointerId, chain);
    }
  }

  private intercepts(
    ui: SceneProxy,
    id: WidgetId,
    event: PointerEvent,
    hit: WidgetId | undefined,
  ): boolean {
    const local = this.local(id, event, hit);
    const takes = this.call(ui, id, (widget, cx) =>
      widget.intercept?.(cx, local),
    );
    return takes ?? false;
  }

  private deliver(
    ui: SceneProxy,
    id: WidgetId,
    event: PointerEvent,
    hit: WidgetId | undefined,
  ): Response {
    const local = this.local(id, event, hit);
    const response = this.call(ui, id, (widget, cx) =>
      widget.pointer?.(cx, local),
    );
    return response ?? "ignored";
  }

  /** Has widget `id` handle an event, which it cannot do while it is
   * laid out or handles another. */
  call<R>(
    ui: SceneProxy,
    id: WidgetId,
    handle: (widget: Widget<Msg>, cx: EventCx<Msg>) => R,
  ): R {
    const node = this.host.node(id);
    return calling(node, HANDLES_INSIDE, () =>
      handle(node.widget, this.host.cx(ui, id)),
    );
  }

  /** The event in the coordinates of widget `id`. */
  private local(
    id: WidgetId,
    event: PointerEvent,
    hit: WidgetId | undefined,
  ): WidgetPointer {
    let { x, y } = event;
    for (const ancestor of this.ancestors(id)) {
      const frame = this.host.node(ancestor).frame;
      x -= frame.x;
      y -= frame.y;
    }
    const inside = hit !== undefined && this.ancestors(hit).includes(id);
    const { phase, pointerId, layer } = event;
    return { phase, pointerId, x, y, inside, layer };
  }

  /** The widget that owns `layer`: the nearest whose root layer contains
   * it. */
  private widgetAt(ui: SceneProxy, layer: LayerId): WidgetId | undefined {
    for (
      let current: LayerId | undefined = layer;
      current !== undefined;
      current = ui.parent(current)
    ) {
      const id = this.host.widgetOf(current);
      if (id !== undefined) {
        return id;
      }
    }
    return undefined;
  }

  /** The widget and its ancestors, the widget first. */
  private ancestors(id: WidgetId): WidgetId[] {
    const chain: WidgetId[] = [];
    for (
      let current: WidgetId | undefined = id;
      current !== undefined;
      current = this.host.node(current).parent
    ) {
      chain.push(current);
    }
    return chain;
  }
}
