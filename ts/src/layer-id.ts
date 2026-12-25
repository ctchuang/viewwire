// The IDs of layers.

declare const brand: unique symbol;

/** Identifies a layer. Assigned by `SceneProxy.createLayer`; never 0. It
 * is the number that appears on the wire. */
export type LayerId = number & { readonly [brand]: "LayerId" };

export const LayerId = {
  /** Converts a wire ID, mapping 0 to `undefined`. */
  fromWire(id: number): LayerId | undefined {
    return id === 0 ? undefined : (id as LayerId);
  },
};
