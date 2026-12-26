// Layers: a widget whose layers the app makes itself.

import type { Transition } from "../animation.ts";
import type { LayerId } from "../layer-id.ts";
import { type Props, isEmpty } from "../props.ts";
import type { SceneProxy } from "../scene-proxy.ts";
import { filling } from "./image.ts";
import type { Constraints, Size } from "./layout.ts";
import { changesFrom, sameProps } from "./style.ts";
import {
  type Borrowed,
  type LayoutCx,
  WidgetMut,
  type WidgetView,
} from "./widget.ts";

/**
 * A widget whose layers the app makes itself: the escape hatch for what
 * no widget offers.
 *
 * The app creates layers with `SceneProxy.createLayer` and puts them
 * under the widget with `LayersMut.setLayers`. It sets their frames
 * itself, in the widget's coordinates; the widget's size is its frame
 * after layout, `Widgets.frame`, or its sizing if that is fixed. Like an
 * image, the widget fills the space it is given unless its sizing says
 * otherwise.
 *
 * It has no widget children, since its layers take their place.
 *
 * As a view, it describes its layers with the properties it is made
 * with, since a view cannot create layers: the widget makes one layer
 * for each, in order. A later view changes the properties that differ,
 * with the transition given as `animate` if there is one, and adds or
 * removes layers at the end. As in a style, a property that a later view
 * no longer names keeps its value. The app may add layers of its own on
 * top of those described, but must not take the described ones away:
 * the next view that describes other layers then throws.
 */
export class Layers implements WidgetView<never> {
  /** The properties of the layers the widget makes itself, which are
   * the first of its layers. */
  readonly described: readonly Props[];
  private own: LayerId[] = [];

  /** `described` gives the properties of one layer each, the last on
   * top, which the widget creates when it joins a tree. Their frames are
   * in the widget's coordinates. */
  constructor(described: readonly Props[] = []) {
    this.described = described;
  }

  /** The layers under the widget, in drawing order. */
  get layers(): readonly LayerId[] {
    return this.own;
  }

  mount(ui: SceneProxy, layer: LayerId): void {
    if (this.described.length === 0) {
      return;
    }
    this.own = this.described.map((props) => ui.createLayer(props));
    ui.setChildren(layer, this.own);
  }

  /** Throws if the widget has widget children. */
  measure(cx: LayoutCx, constraints: Constraints): Size {
    if (cx.children.length > 0) {
      throw new Error("a Layers widget has layers instead of widget children");
    }
    return filling(constraints);
  }

  /** Puts `layers` under `root`. Only for the library's own use: see
   * `LayersMut.setLayers`. */
  put(ui: SceneProxy, root: LayerId, layers: readonly LayerId[]): void {
    ui.setChildren(root, layers);
    this.own = [...layers];
  }

  /** Makes the layers that `previous` described match the description
   * `next`. Only for the library's own use: a view does it when it is
   * reconciled. */
  follow(
    ui: SceneProxy,
    root: LayerId,
    [next, previous]: readonly [Layers, Layers],
    transition: Transition | undefined,
  ): void {
    const [now, before] = [next.described, previous.described];
    const same =
      now.length === before.length &&
      now.every((props, index) => sameProps(props, before[index] ?? {}));
    if (same) {
      return;
    }
    if (this.own.length < before.length) {
      // Checked before anything changes; the Rust library panics here.
      throw new Error(
        `a Layers widget keeps the layers its view describes: of the ` +
          `${before.length} described, it holds ${this.own.length}, ` +
          "so the app replaced them by hand with `setLayers`",
      );
    }
    const kept = Math.min(now.length, before.length);
    now.slice(0, kept).forEach((props, index) => {
      const layer = this.own[index];
      if (layer === undefined) {
        throw new Error("a described layer exists");
      }
      const [animated, set] = changesFrom(props, before[index] ?? {});
      if (transition && !isEmpty(animated)) {
        ui.animate(layer, animated, transition);
      }
      const now = transition ? set : { ...animated, ...set };
      if (!isEmpty(now)) {
        ui.set(layer, now);
      }
    });
    // Layers the app added by hand stay on top of those described.
    const rest = this.own.splice(before.length);
    for (const layer of this.own.splice(kept)) {
      ui.remove(layer);
    }
    for (const props of now.slice(kept)) {
      this.own.push(ui.createLayer(props));
    }
    this.own.push(...rest);
    (this as { described: readonly Props[] }).described = now;
    if (now.length !== before.length) {
      ui.setChildren(root, this.own);
    }
  }

  edit(borrowed: Borrowed<Layers>): LayersMut {
    return new LayersMut(borrowed);
  }

  makeWidget(): Layers {
    return new Layers(this.described);
  }

  reconcileWidget(
    previous: Layers,
    widget: LayersMut,
    transition: Transition | undefined,
  ): void {
    widget.widget.follow(widget.ui, widget.layer, [this, previous], transition);
  }
}

/** A `Layers` widget borrowed from its tree, to change it. */
export class LayersMut extends WidgetMut<Layers> {
  /** Replaces the layers under the widget, which are drawn in this
   * order, the last on top. Layers no longer listed stay, without a
   * parent, as with `SceneProxy.setChildren`. */
  setLayers(layers: readonly LayerId[]): void {
    this.widget.put(this.ui, this.layer, layers);
  }

  /** Creates a layer and puts it on top of the widget's other layers. */
  addLayer(props: Props): LayerId {
    const layer = this.ui.createLayer(props);
    this.setLayers([...this.widget.layers, layer]);
    return layer;
  }
}
