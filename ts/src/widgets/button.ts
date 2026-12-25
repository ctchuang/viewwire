// Buttons: text that sends a message when tapped.

import type { Transition } from "../animation.ts";
import { EASE_OUT } from "../easing.ts";
import type { LayerId } from "../layer-id.ts";
import { Look } from "../look.ts";
import type { SceneProxy } from "../scene-proxy.ts";
import { type Font, HorizontalAlignment, type Text } from "../text.ts";
import type { Color } from "../values.ts";
import { estimate } from "./label.ts";
import { Insets, type Size, size } from "./layout.ts";
import { Press } from "./press.ts";
import type { EventCx, Response, Widget, WidgetPointer } from "./widget.ts";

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
export class Button<Msg> implements Widget<Msg> {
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
}
