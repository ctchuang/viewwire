// What the tests of the widget tree share.

import { type Size, size } from "../../src/widgets/layout.ts";
import type { Widget } from "../../src/widgets/widget.ts";

/** Wants to be `size`, and counts how often it is measured. */
export class Leaf implements Widget<never> {
  size: Size;
  measures = 0;

  constructor(width: number, height: number) {
    this.size = size(width, height);
  }

  measure(): Size {
    this.measures += 1;
    return this.size;
  }
}
