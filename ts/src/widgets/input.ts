// Passing pointer events to widgets: capture.

import type { PointerEvent } from "../app.ts";
import type { LayerId } from "../layer-id.ts";
import type { SceneProxy } from "../scene-proxy.ts";
import type {
  EventCx,
  Node,
  Response,
  WidgetId,
  WidgetPointer,
} from "./widget.ts";

/** What passing events needs of the tree. */
export interface InputHost<Msg> {
  node(id: WidgetId): Node<Msg>;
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

  constructor(private readonly host: InputHost<Msg>) {}

  /** Passes a pointer event from the display to the widgets. */
  pointer(ui: SceneProxy, event: PointerEvent): void {
    const { layer, pointerId } = event;
    const hit = layer === undefined ? undefined : this.widgetAt(ui, layer);
    const captor = this.captures.get(pointerId);
    if (event.phase === "down") {
      this.press(ui, event, hit);
    } else if (captor !== undefined && event.phase === "move") {
      this.deliver(ui, captor, event, hit);
    } else if (captor !== undefined && event.phase !== "leave") {
      this.captures.delete(pointerId);
      this.deliver(ui, captor, event, hit);
    }
  }

  /** Forgets the pointers on widgets that no longer `exist`. */
  forget(exists: (id: WidgetId) => boolean): void {
    for (const [pointer, id] of this.captures) {
      if (!exists(id)) {
        this.captures.delete(pointer);
      }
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
    for (const id of this.ancestors(hit)) {
      const response = this.deliver(ui, id, event, hit);
      if (response === "capture") {
        this.captures.set(event.pointerId, id);
      }
      if (response !== "ignored") {
        return;
      }
    }
  }

  private deliver(
    ui: SceneProxy,
    id: WidgetId,
    event: PointerEvent,
    hit: WidgetId | undefined,
  ): Response {
    const local = this.local(id, event, hit);
    const widget = this.host.node(id).widget;
    return widget.pointer?.(this.host.cx(ui, id), local) ?? "ignored";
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
