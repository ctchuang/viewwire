// Stacks: children on top of each other.

import {
  Align,
  Constraints,
  Insets,
  type Size,
  larger,
  size,
} from "./layout.ts";
import {
  type Borrowed,
  type LayoutCx,
  WidgetMut,
  type WidgetView,
} from "./widget.ts";

/** What a stack is made with; what is left out is as in a stack with no
 * padding that centers its children. */
export interface StackOptions {
  readonly padding?: Insets;
  readonly horizontal?: Align;
  readonly vertical?: Align;
}

/**
 * Shows its children on top of each other, the last on top, each aligned
 * within the stack's padding. It fits the largest child and the padding.
 *
 * With a background in its style, a stack is also a panel.
 */
export class Stack implements WidgetView<never> {
  readonly padding: Insets;
  readonly horizontal: Align;
  readonly vertical: Align;

  /** A stack with no padding that centers its children, unless
   * `options` say otherwise. */
  constructor(options: StackOptions = {}) {
    this.padding = options.padding ?? Insets.ZERO;
    this.horizontal = options.horizontal ?? "center";
    this.vertical = options.vertical ?? "center";
  }

  measure(cx: LayoutCx, constraints: Constraints): Size {
    const loose = Constraints.loosen(constraints);
    const inner = Constraints.deflate(loose, this.padding);
    let [width, height] = [0, 0];
    for (const child of cx.children) {
      const measured = cx.measure(child, inner);
      width = larger(width, measured.width);
      height = larger(height, measured.height);
    }
    return size(
      width + Insets.horizontal(this.padding),
      height + Insets.vertical(this.padding),
    );
  }

  place(cx: LayoutCx, size: Size): void {
    const width = size.width - Insets.horizontal(this.padding);
    const height = size.height - Insets.vertical(this.padding);
    for (const child of cx.children) {
      const measured = cx.size(child);
      const across = Align.offset(this.horizontal, width - measured.width);
      const down = Align.offset(this.vertical, height - measured.height);
      cx.place(child, this.padding.left + across, this.padding.top + down);
    }
  }

  edit(borrowed: Borrowed<Stack>): StackMut {
    return new StackMut(borrowed);
  }

  makeWidget(): Stack {
    const { padding, horizontal, vertical } = this;
    return new Stack({ padding, horizontal, vertical });
  }

  reconcileWidget(_previous: Stack, widget: StackMut): void {
    widget.setPadding(this.padding);
    widget.setAlign(this.horizontal, this.vertical);
  }
}

/** A stack borrowed from its tree, to change it. */
export class StackMut extends WidgetMut<Stack> {
  setPadding(padding: Insets): void {
    if (!Insets.same(this.widget.padding, padding)) {
      this.state.padding = padding;
      this.requestLayout();
    }
  }

  setAlign(horizontal: Align, vertical: Align): void {
    const stack = this.state;
    if (stack.horizontal !== horizontal || stack.vertical !== vertical) {
      stack.horizontal = horizontal;
      stack.vertical = vertical;
      this.requestLayout();
    }
  }
}
