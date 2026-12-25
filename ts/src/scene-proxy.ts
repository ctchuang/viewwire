// The app's stand-in for the display's scene graph.

import { type MessageInitShape, create } from "@bufbuild/protobuf";
import {
  type LayerProperties,
  SetGestureValue_Axis,
  SetGestureValue_Tap,
  type Operation,
  OperationSchema,
  type Transaction,
  TransactionSchema,
} from "../gen/viewwire/v1/viewwire_pb.js";
import { Keyframes, type Transition, checkTransition } from "./animation.ts";
import type { GestureValue } from "./gesture.ts";
import type { LayerId } from "./layer-id.ts";
import { type Look, lookMessage } from "./look.ts";
import { type Props, isEmpty, propsMessage, setTheSame } from "./props.ts";

/** One operation of a transaction, as the protocol carries it. */
export type OperationKind = NonNullable<
  MessageInitShape<typeof OperationSchema>["kind"]
>;

/** A width and a height in logical pixels. */
export type ViewportSize = readonly [width: number, height: number];

/** What `SceneProxy` records of a layer. */
interface Node {
  parent: LayerId | undefined;
  children: LayerId[];
}

/** What an embedded app sees in place of the whole display. */
interface Embedding {
  /** The host's layer that the app's root goes into. */
  readonly slot: LayerId;
  /** The size of the slot, which the app sees as its viewport. */
  readonly viewport: ViewportSize;
  /** Every layer the app created while embedded. */
  readonly created: LayerId[];
}

/** Throws if `props` sets a property that cannot be animated. */
function assertAnimatable(props: Props): void {
  const fixed: [unknown, string][] = [
    [props.text, "text"],
    [props.backfaceVisible, "backface visibility"],
    [props.blendMode, "blend mode"],
    [props.backgroundImage, "background image"],
    [props.pointerTransparent, "pointer transparency"],
    [props.clipsChildren, "clipping"],
  ];
  for (const [value, what] of fixed) {
    if (value !== undefined) {
      throw new Error(`${what} cannot be animated`);
    }
  }
}

/** The largest ID a layer can have: the protocol carries 32 bits. */
const MAX_ID = 0xffff_ffff;

/**
 * The app's stand-in for the display's scene graph.
 *
 * Every change is recorded as an operation and sent to the display as part
 * of the next transaction. `SceneProxy` also records the structure of the
 * tree, its parents and children but not property values, so that the app
 * can tell which widget a hit layer belongs to.
 *
 * Referring to a layer that does not exist is a bug in the app and throws,
 * because the display would reject the whole transaction anyway.
 */
export class SceneProxy {
  /** The viewport assumed until the display reports its own. */
  static readonly DEFAULT_VIEWPORT: ViewportSize = [800, 600];

  private nextId = 1;
  private readonly nodes = new Map<LayerId, Node>();
  private operations: Operation[] = [];
  private size: ViewportSize = SceneProxy.DEFAULT_VIEWPORT;
  /** Set while an embedded app is running in a layer of its host. */
  private embedding: Embedding | undefined;

  /** Size of the display's drawing area in logical pixels; for an
   * embedded app, the size of the layer it runs in. */
  get viewport(): ViewportSize {
    return this.embedding ? this.embedding.viewport : this.size;
  }

  /** Runs `run` as an embedded app would see the UI, then restores the
   * previous view. Returns what `run` returned, and the layers it
   * created. Only for the library's own widgets. */
  embedded<R>(
    slot: LayerId,
    viewport: ViewportSize,
    run: (ui: SceneProxy) => R,
  ): [result: R, created: LayerId[]] {
    this.node(slot);
    const outer = this.embedding;
    const inner: Embedding = { slot, viewport, created: [] };
    this.embedding = inner;
    let result: R;
    try {
      result = run(this);
    } finally {
      this.embedding = outer;
    }
    // Layers of a nested app belong to the app around it too.
    outer?.created.push(...inner.created);
    return [result, inner.created];
  }

  /** Sets the size of the viewport. A `Session` sets it from what the
   * display reports; a test sets it to try another size, and then tells
   * the app with its `viewportChanged`. */
  setViewport(width: number, height: number): void {
    this.size = [width, height];
  }

  /** Creates a layer with the given properties and no parent. */
  createLayer(props: Props = {}): LayerId {
    return this.createLayerFrom(propsMessage(props));
  }

  /** Creates a layer from properties as the protocol carries them. Only
   * for the library's own widgets. */
  createLayerFrom(properties: LayerProperties): LayerId {
    if (this.nextId > MAX_ID) {
      throw new Error("layer IDs exhausted");
    }
    const id = this.nextId as LayerId;
    this.nextId += 1;
    this.nodes.set(id, { parent: undefined, children: [] });
    this.embedding?.created.push(id);
    this.push({ case: "setLayer", value: { id, properties } });
    return id;
  }

  /** Sets properties immediately, cancelling their animations. */
  set(id: LayerId, props: Props): void {
    this.setFrom(id, propsMessage(props));
  }

  /** Sets properties as the protocol carries them. Only for the library's
   * own widgets. */
  setFrom(id: LayerId, properties: LayerProperties): void {
    this.node(id);
    this.push({ case: "setLayer", value: { id, properties } });
  }

  /** Records an operation whose layers the caller has checked. Only for
   * the library's own widgets. */
  pushOperation(kind: OperationKind): void {
    this.push(kind);
  }

  /**
   * Animates properties to the values in `to`.
   *
   * Throws if `to` sets no properties, or sets text, backface visibility,
   * blend mode, a background image, pointer transparency, or clipping,
   * which cannot be animated.
   */
  animate(id: LayerId, to: Props, transition: Transition): void {
    this.animateFrom(id, {}, to, transition);
  }

  /**
   * Animates properties from the values in `from` to those in `to`. A
   * property animated without a value in `from` starts from what the
   * display is showing.
   *
   * Throws as `animate` does, for `from` as for `to`.
   */
  animateFrom(
    id: LayerId,
    from: Props,
    to: Props,
    transition: Transition,
  ): void {
    this.animateThrough(id, from, new Keyframes(), to, transition);
  }

  /**
   * Animates properties from the values in `from`, through `keyframes`,
   * to those in `to`. A property animated without a value in `from`
   * starts from what the display is showing.
   *
   * Throws as `animate` does, for `from` and every keyframe as for `to`,
   * and if a keyframe does not set exactly the properties that `to` sets.
   */
  animateThrough(
    id: LayerId,
    from: Props,
    keyframes: Keyframes,
    to: Props,
    transition: Transition,
  ): void {
    this.node(id);
    checkTransition(transition);
    assertAnimatable(from);
    assertAnimatable(to);
    for (const [, props] of keyframes.frames) {
      assertAnimatable(props);
    }
    const start = propsMessage(from);
    const target = propsMessage(to);
    if (isEmpty(to)) {
      throw new Error("an animation needs a target");
    }
    const frames = keyframes.frames.map(([offset, props]) => {
      const values = propsMessage(props);
      if (!setTheSame(props, to)) {
        throw new Error("a keyframe sets exactly the properties of the target");
      }
      return { offset, values };
    });
    // One easing for each segment, which number one more than the
    // keyframes.
    const easing = frames.length > 0 ? keyframes.easing : undefined;
    const keyframeEasings = easing
      ? Array.from({ length: frames.length + 1 }, () => easing)
      : [];
    const plays = transition.plays ?? 1;
    this.push({
      case: "animate",
      value: {
        layerId: id,
        to: target,
        from: isEmpty(from) ? undefined : start,
        durationMs: transition.durationMs,
        delayMs: transition.delayMs ?? 0,
        easing: transition.easing,
        repeatCount: plays === "forever" ? 0 : plays - 1,
        repeatForever: plays === "forever",
        autoreverse: transition.autoreverse ?? false,
        keyframes: frames,
        keyframeEasings,
      },
    });
  }

  /** Gives a layer the looks the display shows by itself, without a round
   * trip: `hover` while a pointer that is not down is over the layer or
   * one of its descendants, and `pressed` while a pointer that went down
   * on them is down and still over them. `undefined` removes a look. The
   * app still hears every pointer event, and the layer's own values do
   * not change. */
  setLooks(
    id: LayerId,
    hover: Look | undefined,
    pressed: Look | undefined,
  ): void {
    this.node(id);
    this.push({
      case: "setLooks",
      value: {
        layerId: id,
        hover: hover && lookMessage(hover),
        pressed: pressed && lookMessage(pressed),
      },
    });
  }

  /** Puts a gesture value on layer `handle`: a pointer that goes down on
   * it or a descendant drags the value along an axis, on the display and
   * without a round trip, and the bound layers follow. The app hears it
   * through `SceneGraphApp.gesture`. Replaces the handle's earlier
   * gesture value; the value given is shown unless a pointer is dragging
   * it. */
  setGestureValue(handle: LayerId, gesture: GestureValue): void {
    const state = gesture.state;
    this.node(handle);
    for (const binding of state.bindings) {
      this.node(binding.layer);
    }
    this.push({
      case: "setGestureValue",
      value: {
        layerId: handle,
        axis: state.vertical ? SetGestureValue_Axis.Y : SetGestureValue_Axis.X,
        start: state.start,
        end: state.end,
        value: state.value,
        bindings: state.bindings.map((binding) => ({
          layerId: binding.layer,
          atStart: propsMessage(binding.atStart),
          atEnd: propsMessage(binding.atEnd),
        })),
        relative: state.relative,
        snapPoints: [...state.snapPoints],
        tap: state.tapToNext
          ? SetGestureValue_Tap.NEXT_SNAP_POINT
          : SetGestureValue_Tap.NEAREST,
        transitionMs: state.transition?.durationMs ?? 0,
        transitionEasing: state.transition?.easing,
        decelerationRate: state.decelerationRate,
        wheel: state.wheel,
        rubberBand: state.rubberBand,
      },
    });
  }

  /** Why `setChildren` would throw, if it would, given layers that
   * exist. Only for the library's own widgets. */
  childrenError(
    parent: LayerId,
    children: readonly LayerId[],
  ): string | undefined {
    if (children.some((child, index) => children.indexOf(child) < index)) {
      return "a layer is listed twice";
    }
    if (children.some((child) => this.isWithin(parent, child))) {
      return "a layer would be its own ancestor";
    }
    return undefined;
  }

  /**
   * Replaces the children of `parent`, back to front. A child that has
   * another parent moves here.
   *
   * Throws if a child is listed twice or is `parent` or one of its
   * ancestors.
   */
  setChildren(parent: LayerId, children: readonly LayerId[]): void {
    const node = this.node(parent);
    children.forEach((child, index) => {
      this.node(child);
      if (children.indexOf(child) < index) {
        throw new Error(`setChildren lists layer ${child} twice`);
      }
    });
    if (children.some((child) => this.isWithin(parent, child))) {
      throw new Error("setChildren would create a cycle");
    }

    const previous = node.children;
    node.children = [...children];
    for (const id of previous) {
      if (!children.includes(id)) {
        this.node(id).parent = undefined;
      }
    }
    for (const child of children) {
      const childNode = this.node(child);
      const oldParent = childNode.parent;
      if (oldParent === parent) {
        continue;
      }
      if (oldParent !== undefined) {
        const old = this.node(oldParent);
        old.children = old.children.filter((id) => id !== child);
      }
      childNode.parent = parent;
    }
    const list = { ids: [...children] };
    this.push({ case: "setLayer", value: { id: parent, children: list } });
  }

  /** Removes a layer and all of its descendants. */
  remove(id: LayerId): void {
    const parent = this.node(id).parent;
    if (parent !== undefined) {
      const node = this.node(parent);
      node.children = node.children.filter((child) => child !== id);
    }
    const pending = [id];
    for (let next = pending.pop(); next !== undefined; next = pending.pop()) {
      const node = this.nodes.get(next);
      if (node) {
        this.nodes.delete(next);
        pending.push(...node.children);
      }
    }
    this.push({ case: "removeLayer", value: { id } });
  }

  /** Makes `id` the root of the displayed tree. For an embedded app, it
   * becomes the only child of the layer the app runs in. */
  setRoot(id: LayerId): void {
    this.node(id);
    if (this.embedding) {
      this.setChildren(this.embedding.slot, [id]);
    } else {
      this.push({ case: "setRoot", value: { id } });
    }
  }

  /** Shows nothing: no layer is the root. For an embedded app, the layer
   * it runs in is left without children. Only for the library's own
   * widgets. */
  clearRoot(): void {
    if (this.embedding) {
      this.setChildren(this.embedding.slot, []);
    } else {
      this.push({ case: "setRoot", value: { id: 0 } });
    }
  }

  /** Whether `layer` is `ancestor` or one of its descendants. Returns
   * false for a layer that does not exist, so it is safe to call with IDs
   * the display reported. */
  isWithin(layer: LayerId, ancestor: LayerId): boolean {
    for (
      let current: LayerId | undefined = layer;
      current !== undefined;
      current = this.nodes.get(current)?.parent
    ) {
      if (current === ancestor) {
        return true;
      }
    }
    return false;
  }

  /** The layer's parent, if it has one. Only for the library's own
   * widgets. */
  parent(id: LayerId): LayerId | undefined {
    return this.nodes.get(id)?.parent;
  }

  exists(id: LayerId): boolean {
    return this.nodes.has(id);
  }

  get layerCount(): number {
    return this.nodes.size;
  }

  /** Takes the changes made since the last call as one transaction, or
   * `undefined` if there are none. */
  takeTransaction(): Transaction | undefined {
    if (this.operations.length === 0) {
      return undefined;
    }
    const operations = this.operations;
    this.operations = [];
    return create(TransactionSchema, { operations });
  }

  private push(kind: OperationKind): void {
    this.operations.push(create(OperationSchema, { kind }));
  }

  private node(id: LayerId): Node {
    const node = this.nodes.get(id);
    if (!node) {
      throw new Error(`layer ${id} does not exist`);
    }
    return node;
  }
}
