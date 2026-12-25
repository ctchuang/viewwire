// Rows and columns: children lined up along one axis.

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
  type WidgetId,
  WidgetMut,
  type WidgetView,
} from "./widget.ts";

/** What a row or a column is made with; what is left out is as in one
 * with no gap and no padding. */
export interface LinearOptions {
  /** Space between neighboring children. */
  readonly gap?: number;
  readonly padding?: Insets;
  /** Where the children go horizontally: along a row when there is
   * space left over, and across a column. */
  readonly horizontal?: Align;
  /** Where the children go vertically: across a row, and along a column
   * when there is space left over. */
  readonly vertical?: Align;
}

/** The layout shared by rows and columns, in terms of the main axis,
 * along which children line up, and the cross axis. */
abstract class Linear implements WidgetView<never> {
  readonly gap: number;
  readonly padding: Insets;
  readonly horizontal: Align;
  readonly vertical: Align;

  protected constructor(
    private readonly axis: "horizontal" | "vertical",
    options: LinearOptions,
  ) {
    const along = axis === "horizontal";
    this.gap = options.gap ?? 0;
    this.padding = options.padding ?? Insets.ZERO;
    this.horizontal = options.horizontal ?? (along ? "start" : "center");
    this.vertical = options.vertical ?? (along ? "center" : "start");
  }

  abstract makeWidget(): Row | Column;

  /** What the row or the column was made with. */
  protected get options(): Required<LinearOptions> {
    const { gap, padding, horizontal, vertical } = this;
    return { gap, padding, horizontal, vertical };
  }

  reconcileWidget(_previous: Linear, widget: LinearMut<Row | Column>): void {
    widget.setGap(this.gap);
    widget.setPadding(this.padding);
    widget.setAlign(this.horizontal, this.vertical);
  }

  /** `[main, cross]` of a size. */
  private split(size: Size): [main: number, cross: number] {
    return this.axis === "horizontal"
      ? [size.width, size.height]
      : [size.height, size.width];
  }

  private join(main: number, cross: number): Size {
    return this.axis === "horizontal" ? size(main, cross) : size(cross, main);
  }

  /** `[main, cross]` of the padding at both ends, and at the start. */
  private paddings(): [both: [number, number], start: [number, number]] {
    const { padding } = this;
    const both = size(Insets.horizontal(padding), Insets.vertical(padding));
    return [this.split(both), this.split(size(padding.left, padding.top))];
  }

  /** Whether a child takes a share of the space left over. */
  private takesShare(cx: LayoutCx, child: WidgetId): boolean {
    const sizing = cx.sizing(child);
    const main = this.axis === "horizontal" ? sizing.width : sizing.height;
    return main === "fill" || cx.isFlexible(child);
  }

  measure(cx: LayoutCx, constraints: Constraints): Size {
    const inner = Constraints.deflate(constraints, this.padding);
    const [maxMain, maxCross] = this.split(inner.max);
    const children = cx.children;
    let used = this.gap * Math.max(children.length - 1, 0);
    let cross = 0;
    const measure = (child: WidgetId, limits: Constraints) => {
      const [main, childCross] = this.split(cx.measure(child, limits));
      used += main;
      cross = larger(cross, childCross);
    };
    const flexible = children.filter((child) => this.takesShare(cx, child));
    for (const child of children.filter((child) => !flexible.includes(child))) {
      const left = larger(maxMain - used, 0);
      measure(child, Constraints.loose(this.join(left, maxCross)));
    }
    // Unbounded, the flexible children fit their content.
    const left = larger(maxMain - used, 0);
    const share = Number.isFinite(left) ? left / flexible.length : 0;
    for (const child of flexible) {
      const most = Number.isFinite(left) ? share : left;
      const min = this.join(share, 0);
      measure(child, { min, max: this.join(most, maxCross) });
    }
    const [[paddingMain, paddingCross]] = this.paddings();
    return this.join(used + paddingMain, cross + paddingCross);
  }

  place(cx: LayoutCx, size: Size): void {
    const children = cx.children;
    const [[paddingMain, paddingCross], [startMain, startCross]] =
      this.paddings();
    const [main, cross] = this.split(size);
    const [innerMain, innerCross] = [main - paddingMain, cross - paddingCross];
    const mains = children.map((child) => this.split(cx.size(child))[0]);
    const gaps = this.gap * Math.max(children.length - 1, 0);
    const content = mains.reduce((sum, length) => sum + length, 0) + gaps;
    const along = this.axis === "horizontal";
    const mainAlign = along ? this.horizontal : this.vertical;
    const crossAlign = along ? this.vertical : this.horizontal;
    let position = startMain + Align.offset(mainAlign, innerMain - content);
    for (const child of children) {
      const [childMain, childCross] = this.split(cx.size(child));
      const free = innerCross - childCross;
      const at = this.join(
        position,
        startCross + Align.offset(crossAlign, free),
      );
      cx.place(child, at.width, at.height);
      position += childMain + this.gap;
    }
  }
}

/**
 * Lines its children up from left to right, with a gap between them,
 * centered vertically unless aligned otherwise.
 *
 * A child that fills its width, or a `Spacer`, takes an equal share of
 * the width left over. The row fits its children, or fills its width if
 * one of them does.
 */
export class Row extends Linear {
  constructor(options: LinearOptions = {}) {
    super("horizontal", options);
  }

  edit(borrowed: Borrowed<Row>): LinearMut<Row> {
    return new LinearMut(borrowed);
  }

  makeWidget(): Row {
    return new Row(this.options);
  }
}

/**
 * Lines its children up from top to bottom, with a gap between them,
 * centered horizontally unless aligned otherwise.
 *
 * A child that fills its height, or a `Spacer`, takes an equal share of
 * the height left over. The column fits its children, or fills its
 * height if one of them does.
 */
export class Column extends Linear {
  constructor(options: LinearOptions = {}) {
    super("vertical", options);
  }

  edit(borrowed: Borrowed<Column>): LinearMut<Column> {
    return new LinearMut(borrowed);
  }

  makeWidget(): Column {
    return new Column(this.options);
  }
}

/** A row or a column borrowed from its tree, to change it. */
export class LinearMut<T extends Row | Column> extends WidgetMut<T> {
  setGap(gap: number): void {
    if (this.widget.gap !== gap) {
      this.state.gap = gap;
      this.requestLayout();
    }
  }

  setPadding(padding: Insets): void {
    if (!Insets.same(this.widget.padding, padding)) {
      this.state.padding = padding;
      this.requestLayout();
    }
  }

  /** Where the children go when there is space left over, and where
   * each goes across. */
  setAlign(horizontal: Align, vertical: Align): void {
    const linear = this.state;
    if (linear.horizontal !== horizontal || linear.vertical !== vertical) {
      linear.horizontal = horizontal;
      linear.vertical = vertical;
      this.requestLayout();
    }
  }
}

/** Empty space that takes a share of what is left over in a `Row` or a
 * `Column`, pushing its neighbors apart. */
export class Spacer implements WidgetView<never> {
  flexible(): boolean {
    return true;
  }

  measure(): Size {
    return size(0, 0);
  }

  makeWidget(): Spacer {
    return new Spacer();
  }

  reconcileWidget(): void {}
}
