// Buttons: text that sends a message when tapped.

import { type Transition, checkTransition } from "../animation.ts";
import { EASE_IN_OUT, EASE_OUT } from "../easing.ts";
import type { LayerId } from "../layer-id.ts";
import { Look } from "../look.ts";
import type { SceneProxy } from "../scene-proxy.ts";
import { type Font, HorizontalAlignment, type Text } from "../text.ts";
import { type Color, sameColor } from "../values.ts";
import { estimate, sameFont } from "./label.ts";
import { Insets, type Size, size } from "./layout.ts";
import { Press } from "./press.ts";
import {
  type Borrowed,
  type EventCx,
  type Response,
  WidgetMut,
  type WidgetPointer,
  type WidgetView,
} from "./widget.ts";

/** Colors of a button. */
export interface ButtonStyle {
  readonly background: Color;
  /** Background while the button is held down. */
  readonly pressedBackground: Color;
  readonly text: Color;
}

/** Darkens quickly on press so the response feels immediate. */
const PRESS: Transition = { durationMs: 50, easing: EASE_OUT };
/** Fades back more slowly on release. */
const RELEASE: Transition = { durationMs: 250, easing: EASE_OUT };
/** Changing style, for example to show a selected state. */
const RESTYLE: Transition = { durationMs: 150, easing: EASE_IN_OUT };
/** Space between the text and the edges, unless set otherwise. */
const PADDING = Insets.symmetric(16, 8);

/** What a button is made with, besides its text and its colors. */
export interface ButtonOptions<Msg> {
  readonly font?: Font;
  /** Space between the text and the edges; 16 at the sides and 8 above
   * and below if left out. */
  readonly padding?: Insets;
  /** The message the button sends when tapped. Left out, it sends
   * none; present, it is sent whatever it is, `undefined` included. */
  readonly onTap?: Msg;
}

/** Gives the layer the pressed background as a look. */
function setLooks(ui: SceneProxy, layer: LayerId, style: ButtonStyle): void {
  const pressed = { backgroundColor: style.pressedBackground };
  ui.setLooks(layer, undefined, new Look(pressed, PRESS, RELEASE));
}

/**
 * Shows centered text, and sends a message when tapped.
 *
 * The whole button is one layer, so a screen of buttons stays light. Its
 * shape comes from its style, such as a corner radius. Its pressed
 * background is a look, which the display shows as soon as the button is
 * pressed, without waiting for the app.
 */
export class Button<Msg> implements WidgetView<Msg> {
  readonly text: string;
  readonly font: Font;
  readonly style: ButtonStyle;
  readonly padding: Insets;
  /** What the button sends when tapped, if anything: the message, in a
   * list of its own so that none differs from a message of `undefined`. */
  readonly onTap: readonly [] | readonly [message: Msg];
  private readonly press = new Press();

  constructor(
    text: string,
    style: ButtonStyle,
    options: ButtonOptions<Msg> = {},
  ) {
    this.text = text;
    this.font = options.font ?? {};
    this.style = style;
    this.padding = options.padding ?? PADDING;
    this.onTap = "onTap" in options ? [options.onTap as Msg] : [];
  }

  get isPressed(): boolean {
    return this.press.isPressed;
  }

  /** The text as the button's layer shows it. */
  get content(): Text {
    const horizontalAlignment = HorizontalAlignment.CENTER;
    return { content: this.text, font: this.font, horizontalAlignment };
  }

  mount(ui: SceneProxy, layer: LayerId): void {
    const { background, text } = this.style;
    const content = { text: this.content, textColor: text };
    ui.set(layer, { backgroundColor: background, ...content });
    setLooks(ui, layer, this.style);
  }

  measure(): Size {
    const text = estimate(this.text, this.font);
    return size(
      text.width + Insets.horizontal(this.padding),
      text.height + Insets.vertical(this.padding),
    );
  }

  pointer(cx: EventCx<Msg>, event: WidgetPointer): Response {
    const change = this.press.pointer(event);
    if (change?.kind === "pressed") {
      return "capture";
    }
    if (change?.kind === "released" && change.tapped) {
      for (const message of this.onTap) {
        cx.send(message);
      }
    }
    return change || this.isPressed ? "handled" : "ignored";
  }

  edit(borrowed: Borrowed<Button<Msg>>): ButtonMut<Msg> {
    return new ButtonMut(borrowed);
  }

  makeWidget(): Button<Msg> {
    const { font, padding } = this;
    const [onTap] = this.onTap;
    const sends = this.onTap.length > 0 ? { onTap } : {};
    return new Button(this.text, this.style, { font, padding, ...sends });
  }

  /** With a transition, the colors change with it, instead of the
   * button's own short one. */
  reconcileWidget(
    _previous: Button<Msg>,
    widget: ButtonMut<Msg>,
    transition: Transition | undefined,
  ): void {
    widget.setText(this.text);
    widget.setFont(this.font);
    widget.setPadding(this.padding);
    widget.animateStyle(this.style, transition ?? RESTYLE);
    if (this.onTap.length > 0) {
      widget.setOnTap(this.onTap[0] as Msg);
    } else {
      widget.clearOnTap();
    }
  }
}

/** A button borrowed from its tree, to change it. */
export class ButtonMut<Msg> extends WidgetMut<Button<Msg>> {
  /** Changes the colors with a short animation. */
  setStyle(style: ButtonStyle): void {
    this.animateStyle(style, RESTYLE);
  }

  /** Changes the colors with `transition`. */
  animateStyle(style: ButtonStyle, transition: Transition): void {
    checkTransition(transition);
    const old = this.widget.style;
    const keys = ["background", "pressedBackground", "text"] as const;
    if (keys.every((key) => sameColor(old[key], style[key]))) {
      return;
    }
    this.state.style = style;
    const props = { backgroundColor: style.background, textColor: style.text };
    this.ui.animate(this.layer, props, transition);
    setLooks(this.ui, this.layer, style);
  }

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

  setPadding(padding: Insets): void {
    if (!Insets.same(this.widget.padding, padding)) {
      this.state.padding = padding;
      this.requestLayout();
    }
  }

  /** Sets the message the button sends when tapped. */
  setOnTap(message: Msg): void {
    this.state.onTap = [message];
  }

  /** Makes the button send nothing when tapped. */
  clearOnTap(): void {
    this.state.onTap = [];
  }

  /** Sends the text and lays the button out again, since its size may
   * have changed. */
  private showText(): void {
    this.ui.set(this.layer, { text: this.widget.content });
    this.requestLayout();
  }
}
