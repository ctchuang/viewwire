// An app whose view has every kind of view in it, and what runs it, for
// the tests of views.

import { SceneProxy, hex } from "../../src/index.ts";
import { Cx, ImperativeAdapter } from "../../src/widgets/app.ts";
import { Button, type ButtonStyle } from "../../src/widgets/button.ts";
import { Label } from "../../src/widgets/label.ts";
import { Sizing } from "../../src/widgets/layout.ts";
import { Column, Row, Spacer } from "../../src/widgets/linear.ts";
import { Widgets } from "../../src/widgets/tree.ts";
import {
  type App,
  ViewAdapter,
  unreachable,
} from "../../src/widgets/view-adapter.ts";
import { type View, element } from "../../src/widgets/view.ts";
import type { WidgetId } from "../../src/widgets/widget.ts";
import { Display } from "../display.ts";
import { apply, encode } from "../helpers.ts";

export const STYLE: ButtonStyle = {
  background: hex(0x333333),
  pressedBackground: hex(0x666666),
  text: hex(0xffffff),
};

export type Msg =
  | { readonly kind: "count" }
  | { readonly kind: "nothing" }
  | { readonly kind: "banner"; readonly banner: boolean }
  | { readonly kind: "rows"; readonly rows: readonly string[] }
  | { readonly kind: "wide"; readonly wide: boolean }
  | { readonly kind: "text"; readonly text: boolean };

/** An app whose view has every kind of view in it. */
export class Model implements App<Msg> {
  count = 0;
  banner = false;
  rows: readonly string[] = [];
  wide = false;
  text = false;

  update(message: Msg): void {
    switch (message.kind) {
      case "count":
        this.count += 1;
        break;
      case "nothing":
        break;
      case "banner":
        this.banner = message.banner;
        break;
      case "rows":
        this.rows = message.rows;
        break;
      case "wide":
        this.wide = message.wide;
        break;
      case "text":
        this.text = message.text;
        break;
      default:
        unreachable(message);
    }
  }

  view(): View<Msg> {
    const fill: Sizing = { width: "fill", height: "fit" };
    return element(new Column({ gap: 4 }), {
      children: [
        new Label(String(this.count)),
        new Button("+", STYLE, { onTap: { kind: "count" } }),
        this.banner && new Label("banner"),
        element(new Row(), {
          sizing: this.wide ? fill : Sizing.FIT,
          style: { backgroundColor: hex(this.wide ? 0x112233 : 0x445566) },
          children: this.rows.map((row) => new Label(row)),
        }),
        this.text ? new Label("text") : new Spacer(),
        new Label("end"),
      ],
    });
  }
}

/** Runs an `App` against a display's scene, which checks every
 * transaction. */
export class Harness<M, A extends App<M>> {
  readonly adapter: ViewAdapter<M, A>;
  readonly widgets = new Widgets<M>();
  readonly ui = new SceneProxy();
  readonly display = new Display();

  constructor(app: A & App<M>) {
    this.adapter = new ViewAdapter(app);
    const root = this.adapter.start(this.cx);
    this.widgets.setRoot(this.ui, root);
    this.flush();
  }

  get cx(): Cx<M> {
    return new Cx(this.widgets, this.ui);
  }

  /** Lays out, applies what changed to the scene at `now`, and returns
   * how many operations that took. */
  flush(now = 0): number {
    this.widgets.layout(this.ui);
    const transaction = this.ui.takeTransaction();
    if (transaction) {
      this.display.apply(encode(transaction), now);
    }
    return transaction?.operations.length ?? 0;
  }

  /** Sends the app a message, and returns how many operations it took. */
  send(message: M, now = 0): number {
    this.adapter.update(this.cx, message);
    return this.flush(now);
  }

  get root(): WidgetId {
    const root = this.widgets.root;
    if (root === undefined) {
      throw new Error("no root");
    }
    return root;
  }

  /** The children of the root, or of `parent`. */
  children(parent = this.root): WidgetId[] {
    return [...this.widgets.children(parent)];
  }

  /** The child of the root at `index`, which there must be. */
  child(index: number, parent = this.root): WidgetId {
    const child = this.widgets.children(parent)[index];
    if (child === undefined) {
      throw new Error(`no child ${index}`);
    }
    return child;
  }

  /** The text of the label `id`. */
  text(id: WidgetId): string {
    return this.widgets.widget(this.widgets.cast(Label, id)).text;
  }
}

/** Runs an `App` as a served app is run, against a display's scene. */
export class Running<M, A extends App<M>> {
  readonly ui = new SceneProxy();
  readonly display = new Display();
  readonly app: ImperativeAdapter<M, ViewAdapter<M, A>>;

  constructor(app: A & App<M>, viewport?: [width: number, height: number]) {
    if (viewport) {
      this.ui.setViewport(...viewport);
    }
    this.app = new ImperativeAdapter(new ViewAdapter<M, A>(app));
    this.app.start(this.ui);
    apply(this.ui, this.display);
  }

  /** The app, to change its state outside an event; the widgets follow
   * at the next tick. */
  get state(): A {
    return this.app.app.app;
  }

  get widgets(): Widgets<M> {
    return this.app.widgets;
  }

  /** Ticks, which makes the widgets match the app's view again, applies
   * what changed at `now`, and returns whether anything did. */
  tick(now = 0): boolean {
    this.app.tick(this.ui);
    const transaction = this.ui.takeTransaction();
    if (transaction) {
      this.display.apply(encode(transaction), now);
    }
    return transaction !== undefined;
  }

  /** The layer the display finds at a point at `now`. */
  at(x: number, y: number, now: number): number {
    return this.display.hitTest(x, y, now);
  }

  /** How opaque each thing filled at `now` is, with its blue, which
   * tells the colors of a test apart. */
  fills(now: number): { alpha: number; blue: number }[] {
    const fills = this.display.draw(now).filter(({ kind }) => kind === "fill");
    return fills.map(({ color }) => ({
      alpha: color?.[3] ?? 0,
      blue: color?.[2] ?? 0,
    }));
  }
}
