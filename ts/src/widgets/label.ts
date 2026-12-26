// Labels: one line of text.

import { type Transition, checkTransition } from "../animation.ts";
import type { LayerId } from "../layer-id.ts";
import type { SceneProxy } from "../scene-proxy.ts";
import {
  DEFAULT_FONT,
  type Font,
  HorizontalAlignment,
  type Text,
} from "../text.ts";
import { type Color, hex, sameColor } from "../values.ts";
import { type Size, size } from "./layout.ts";
import { type Borrowed, WidgetMut, type WidgetView } from "./widget.ts";

/** The width of an average character, as a share of the font size. The
 * app cannot measure text, since only the display has the fonts, so a
 * label's width is estimated with it (see `docs/widgets.md`). */
const AVERAGE_ADVANCE = 0.55;
/** The height of a line, as a share of the font size. */
const LINE_HEIGHT = 1.25;

/** The estimated size of one line of `text` in `font`. */
export function estimate(text: string, font: Font): Size {
  // In single precision, as the widgets computed when they were
  // written in Rust, so that an estimate is the same whole number of
  // pixels as it was then, and the layouts made with it stay.
  const scaled = (share: number, by: number) =>
    Math.ceil(Math.fround(Math.fround(by) * Math.fround(share)));
  const fontSize = Math.fround(font.size ?? DEFAULT_FONT.size);
  const characters = [...text].length;
  return size(
    scaled(AVERAGE_ADVANCE, characters * fontSize),
    scaled(LINE_HEIGHT, fontSize),
  );
}

/** Whether two fonts ask for the same font, with what they leave out
 * filled in. */
export function sameFont(a: Font, b: Font): boolean {
  const keys = ["family", "size", "weight", "italic"] as const;
  return keys.every(
    (key) => (a[key] ?? DEFAULT_FONT[key]) === (b[key] ?? DEFAULT_FONT[key]),
  );
}

/** What a label is made with; what is left out gives black text in the
 * default font, aligned to the left. */
export interface LabelOptions {
  readonly font?: Font;
  readonly alignment?: HorizontalAlignment;
  readonly color?: Color;
}

/**
 * One line of text.
 *
 * The display lays the text out in the label's frame with its own fonts.
 * Its height fits one line; its width, when it fits its content, is only
 * an estimate, so a label whose width matters should fill its space or
 * have a fixed width, and be aligned within it.
 */
export class Label implements WidgetView<never> {
  readonly text: string;
  readonly font: Font;
  readonly alignment: HorizontalAlignment;
  readonly color: Color;

  /** Black text in the default font, aligned to the left, unless
   * `options` say otherwise. */
  constructor(text: string, options: LabelOptions = {}) {
    this.text = text;
    this.font = options.font ?? DEFAULT_FONT;
    this.alignment = options.alignment ?? HorizontalAlignment.LEFT;
    this.color = options.color ?? hex(0x000000);
  }

  /** The text as the label's layer shows it. */
  get content(): Text {
    const { text, font, alignment } = this;
    return { content: text, font, horizontalAlignment: alignment };
  }

  mount(ui: SceneProxy, layer: LayerId): void {
    ui.set(layer, { text: this.content, textColor: this.color });
  }

  measure(): Size {
    return estimate(this.text, this.font);
  }

  edit(borrowed: Borrowed<Label>): LabelMut {
    return new LabelMut(borrowed);
  }

  makeWidget(): Label {
    const { font, alignment, color } = this;
    return new Label(this.text, { font, alignment, color });
  }

  /** The text's color changes with the transition, if there is one. */
  reconcileWidget(
    previous: Label,
    widget: LabelMut,
    transition: Transition | undefined,
  ): void {
    widget.setText(this.text);
    widget.setFont(this.font);
    widget.setAlignment(this.alignment);
    if (sameColor(this.color, previous.color)) {
      return;
    }
    if (transition) {
      widget.animateColor(this.color, transition);
    } else {
      widget.setColor(this.color);
    }
  }
}

/** A label borrowed from its tree, to change it. */
export class LabelMut extends WidgetMut<Label> {
  setText(text: string): void {
    if (this.widget.text !== text) {
      this.state.text = text;
      this.showText();
    }
  }

  setFont(font: Font): void {
    if (!sameFont(this.widget.font, font)) {
      this.state.font = font;
      this.showText();
    }
  }

  setAlignment(alignment: HorizontalAlignment): void {
    if (this.widget.alignment !== alignment) {
      this.state.alignment = alignment;
      this.ui.set(this.layer, { text: this.widget.content });
    }
  }

  setColor(color: Color): void {
    this.state.color = color;
    this.ui.set(this.layer, { textColor: color });
  }

  animateColor(color: Color, transition: Transition): void {
    checkTransition(transition);
    this.state.color = color;
    this.ui.animate(this.layer, { textColor: color }, transition);
  }

  /** Sends the text and lays the label out again, since its size may
   * have changed. */
  private showText(): void {
    this.ui.set(this.layer, { text: this.widget.content });
    this.requestLayout();
  }
}
