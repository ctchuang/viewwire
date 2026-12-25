// Images that the display downloads.

import type { LayerId } from "../layer-id.ts";
import type { SceneProxy } from "../scene-proxy.ts";
import { type Constraints, type Size, size } from "./layout.ts";
import {
  type Borrowed,
  type LayoutCx,
  WidgetMut,
  type WidgetView,
} from "./widget.ts";

/** The size of a widget that fills the space it is given: the largest
 * allowed, and nothing along an axis without a limit. */
export function filling(constraints: Constraints): Size {
  const bounded = (max: number) => (Number.isFinite(max) ? max : 0);
  return size(bounded(constraints.max.width), bounded(constraints.max.height));
}

/**
 * An image that the display downloads over HTTP from the server the
 * session came from, and stretches over the widget.
 *
 * The app does not know how large the image is, so an image fills the
 * space it is given unless its sizing says otherwise.
 *
 * As a view, it describes the path: when the path changes, the widget
 * shows the other image.
 */
export class Image implements WidgetView<never> {
  /** The image at `path` on the session's server, such as
   * `/images/photo.jpg`. */
  constructor(readonly path: string) {}

  mount(ui: SceneProxy, layer: LayerId): void {
    ui.set(layer, { backgroundImage: this.path });
  }

  measure(_cx: LayoutCx, constraints: Constraints): Size {
    return filling(constraints);
  }

  edit(borrowed: Borrowed<Image>): ImageMut {
    return new ImageMut(borrowed);
  }

  makeWidget(): Image {
    return new Image(this.path);
  }

  reconcileWidget(_previous: Image, widget: ImageMut): void {
    widget.setPath(this.path);
  }
}

/** An image borrowed from its tree, to change it. */
export class ImageMut extends WidgetMut<Image> {
  /** Shows the image at another path. */
  setPath(path: string): void {
    if (this.widget.path !== path) {
      this.state.path = path;
      this.ui.set(this.layer, { backgroundImage: path });
    }
  }
}
