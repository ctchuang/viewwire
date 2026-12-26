// The examples of docs/sdk.md, each between a `#region` comment with its
// name and an `#endregion` comment. docs.test.ts checks that the document
// shows them as they are here, so that nothing in it is code the
// compiler has not seen, and runs the apps among them.
//
// A fragment that cannot stand alone is inside a function, with the
// region around the fragment only.

import {
  type App,
  type Borrowed,
  Button,
  type ButtonStyle,
  Cell,
  type Color,
  Column,
  type Commands,
  Constraints,
  type EventCx,
  type GestureEvent,
  GestureValue,
  Grid,
  Image,
  Insets,
  Keyed,
  Keyframes,
  Label,
  type LayerId,
  Layers,
  type LayoutCx,
  Look,
  type PointerEvent,
  Press,
  type Response,
  Row,
  type SceneGraphApp,
  type SceneProxy,
  ScrollId,
  ScrollView,
  type Size,
  Sizing,
  Spacer,
  Stack,
  type Transition,
  type View,
  WidgetMut,
  type WidgetPointer,
  type WidgetView,
  brighter,
  easing,
  element,
  hex,
  linearGradient,
  radialGradient,
  rect,
  rgba,
  shadow,
  size,
  unreachable,
} from "viewwire";

const BUTTON: ButtonStyle = {
  background: hex(0x2f6fed),
  pressedBackground: hex(0x1f4fb5),
  text: hex(0xffffff),
};

/** Something to do, in the fragments about views. */
interface Task {
  readonly id: number;
  readonly title: string;
}

/** What the widgets of the fragments about views send. */
type Msg =
  | { readonly kind: "add" }
  | { readonly kind: "clear" }
  | { readonly kind: "remove"; readonly id: number };

/** A widget with children, a sizing, and a style. */
export function panel(): View<Msg> {
  // #region element
  const panel: View<Msg> = element(new Column({ gap: 12 }), {
    sizing: { width: 320, height: "fit" },
    style: { backgroundColor: hex(0x1a1f29), cornerRadius: 16 },
    children: [
      new Label("Tasks", { color: hex(0xffffff) }),
      new Button("Add", BUTTON, { onTap: { kind: "add" } }),
    ],
  });
  // #endregion
  return panel;
}

/** Views that are there only sometimes. */
export function sometimes(tasks: readonly Task[]): View<Msg> {
  // #region sometimes
  const children: View<Msg> = [
    new Label(`${tasks.length} tasks`),
    tasks.length === 0 && new Label("Nothing to do"),
    tasks.length > 0
      ? new Button("Clear", BUTTON, { onTap: { kind: "clear" } })
      : undefined,
  ];
  // #endregion
  return element(new Column(), { children });
}

/** Views with keys. */
export function keyed(tasks: readonly Task[]): View<Msg> {
  // #region keyed
  const rows = new Keyed<Msg>(
    tasks.map((task) => [
      task.id,
      new Button(task.title, BUTTON, {
        onTap: { kind: "remove", id: task.id },
      }),
    ]),
  );
  const list: View<Msg> = element(new Column({ gap: 8 }), { children: rows });
  // #endregion
  return list;
}

/** A view in a cell of a grid. */
export function cells(): View<Msg> {
  // #region cell
  const wide = Cell.span(Cell.at(1, 0), 1, 3);
  const grid: View<Msg> = element(new Grid(2, 3, 8), {
    children: [
      new Label("1"),
      new Label("2"),
      new Label("3"),
      Cell.with(wide, new Label("A whole row")),
    ],
  });
  // #endregion
  return grid;
}

/** A view kept in a variable says which messages its widgets send. */
export function named(): View<Msg> {
  // #region message-type
  // @ts-expect-error: nothing says which messages this button sends.
  const wrong = element(new Button("Add", BUTTON, { onTap: { kind: "add" } }));

  // The variable's type says it.
  const add: View<Msg> = element(
    new Button("Add", BUTTON, { onTap: { kind: "add" } }),
    { sizing: Sizing.fixed(72, 40) },
  );
  const clear: View<Msg> = new Button("Clear", BUTTON, {
    onTap: { kind: "clear" },
  });

  // A widget that sends nothing needs no type.
  const title = element(new Label("Tasks"), { sizing: Sizing.FILL });
  // #endregion
  return [wrong, add, clear, title];
}

// #region helper
/** A row of the page: a name, and what belongs to it. */
function row(name: string, children: View<Msg>): View<Msg> {
  return element(new Row({ gap: 12 }), {
    sizing: { width: "fill", height: "fit" },
    children: [new Label(name), new Spacer(), children],
  });
}
// #endregion

/** Sizing, insets, and alignment. */
export function header(): View<Msg> {
  // #region sizing
  const title = element(new Label("Inbox"), {
    // As wide as the row allows, and as high as a line of text.
    sizing: { width: "fill", height: "fit" },
  });
  const photo = element(new Image("/images/me.jpg"), {
    sizing: Sizing.fixed(48, 48),
  });
  const header = element(
    new Row({ gap: 12, padding: Insets.symmetric(16, 8), vertical: "end" }),
    { sizing: { width: "fill", height: 64 }, children: [photo, title] },
  );
  // #endregion
  return row("Header", header);
}

/** A style. */
export function card(): View<Msg> {
  // #region style
  const card = element(new Stack({ padding: Insets.all(16) }), {
    style: {
      backgroundColor: hex(0x1f4fb5),
      backgroundGradient: linearGradient(
        [0, 0],
        [0, 1],
        [0, hex(0x2f6fed)],
        [1, rgba(0.18, 0.44, 0.93, 0)],
      ),
      cornerRadius: 16,
      shadow: shadow(rgba(0, 0, 0, 0.4), 0, 8, 24),
      transform: { rotateZ: -2, scale: [1.05, 1.05] },
    },
    children: new Label("Hello", { color: hex(0xffffff) }),
  });
  // #endregion
  return card;
}

// #region transition
const FADE: Transition = { durationMs: 250, easing: easing.EASE_OUT };
// #endregion

/** A style that animates, and a widget that fades in. */
export function banner(selected: boolean): View<Msg> {
  // #region animate
  const banner = element(new Stack({ padding: Insets.all(12) }), {
    style: {
      backgroundColor: selected ? hex(0x2f6fed) : hex(0x2a3140),
      opacity: 1,
      transform: { translate: [0, 0, 0] },
    },
    // A later view with another color fades to it.
    animate: FADE,
    // The widget appears from above, fading in.
    enterFrom: { opacity: 0, transform: { translate: [0, -20, 0] } },
    children: new Label("Saved", { color: hex(0xffffff) }),
  });
  // #endregion
  return banner;
}

/** A list whose rows slide, come, and go. */
export function sliding(tasks: readonly Task[]): View<Msg> {
  // #region items
  const list: View<Msg> = element(new Column({ gap: 8 }), {
    // The rows slide to their new places.
    animate: FADE,
    // A row that is added grows in, and one that is removed fades away.
    itemsEnterFrom: { opacity: 0, transform: { scale: [0.85, 0.85] } },
    itemsExitTo: { opacity: 0 },
    children: new Keyed(
      tasks.map((task): [number, View<Msg>] => [
        task.id,
        new Button(task.title, BUTTON, {
          onTap: { kind: "remove", id: task.id },
        }),
      ]),
    ),
  });
  // #endregion
  return list;
}

// #region commands
type SaverMsg =
  | { readonly kind: "save" }
  /** The notice of save number `save` has been shown long enough. */
  | { readonly kind: "hide"; readonly save: number };

export class Saver implements App<SaverMsg> {
  /** How many times Save was tapped, and whether the notice shows. */
  private saves = 0;
  private notice = false;

  update(message: SaverMsg, commands: Commands<SaverMsg>): void {
    switch (message.kind) {
      case "save":
        this.saves += 1;
        this.notice = true;
        commands.after(2000, { kind: "hide", save: this.saves });
        break;
      case "hide":
        // A later save keeps the notice until its own timer is due.
        if (message.save === this.saves) {
          this.notice = false;
        }
        break;
      default:
        unreachable(message);
    }
  }

  view(): View<SaverMsg> {
    return element(new Column({ gap: 8 }), {
      children: [
        new Button("Save", BUTTON, { onTap: { kind: "save" } }),
        this.notice && new Label("Saved"),
      ],
    });
  }
}
// #endregion

// #region tick
export class Stopwatch implements App<never> {
  private seconds = 0;

  update(): void {}

  tickInterval(): number {
    return 1000;
  }

  tick(): void {
    this.seconds += 1;
  }

  view(): View<never> {
    return new Label(`${this.seconds} s`);
  }
}
// #endregion

// #region connect
type QuoteMsg =
  | { readonly kind: "load" }
  | { readonly kind: "loaded"; readonly text: string };

export class Quote implements App<QuoteMsg> {
  private text = "";
  private send: (message: QuoteMsg) => void = () => {};

  /** `load` fetches a quote from wherever the app keeps them. */
  constructor(private readonly load: () => Promise<string>) {}

  connect(send: (message: QuoteMsg) => void): void {
    this.send = send;
  }

  update(message: QuoteMsg): void {
    switch (message.kind) {
      case "load":
        // The answer comes later, as a message of its own.
        void this.load().then((text) => this.send({ kind: "loaded", text }));
        break;
      case "loaded":
        this.text = message.text;
        break;
      default:
        unreachable(message);
    }
  }

  view(): View<QuoteMsg> {
    return element(new Column({ gap: 8 }), {
      children: [
        new Label(this.text),
        new Button("Another", BUTTON, { onTap: { kind: "load" } }),
      ],
    });
  }
}
// #endregion

// #region scroll
type LogMsg = { readonly kind: "top" };

export class Log implements App<LogMsg> {
  /** Names the scroll view, for the command that scrolls it. */
  private readonly scroll = ScrollId.create();
  private readonly lines = Array.from({ length: 100 }, (_, n) => `Line ${n}`);

  update(_message: LogMsg, commands: Commands<LogMsg>): void {
    commands.glideTo(this.scroll, 0, FADE);
  }

  view(): View<LogMsg> {
    const lines = element(new Column({ gap: 4, horizontal: "start" }), {
      sizing: { width: "fill", height: "fit" },
      children: this.lines.map((line) => new Label(line)),
    });
    return element(new Column({ gap: 8 }), {
      sizing: Sizing.FILL,
      children: [
        new Button("Top", BUTTON, { onTap: { kind: "top" } }),
        element(new ScrollView("vertical", { id: this.scroll }), {
          sizing: Sizing.FILL,
          children: lines,
        }),
      ],
    });
  }
}
// #endregion

// #region widget
/** What a meter is made with, besides its value and its color. */
export interface MeterOptions<Msg> {
  /** The message the meter sends when tapped, if any. */
  readonly onTap?: Msg;
}

/** A bar that is filled as far as its value says, from 0 to 1, and may
 * send a message when tapped. */
export class Meter<Msg> implements WidgetView<Msg> {
  readonly value: number;
  readonly color: Color;
  readonly options: MeterOptions<Msg>;
  private readonly press = new Press();
  /** The layer of the filled part, made when the widget is mounted. */
  private fill: LayerId | undefined;

  constructor(value: number, color: Color, options: MeterOptions<Msg> = {}) {
    this.value = Math.min(Math.max(value, 0), 1);
    this.color = color;
    this.options = options;
  }

  mount(ui: SceneProxy, layer: LayerId): void {
    ui.set(layer, { backgroundColor: rgba(1, 1, 1, 0.15), cornerRadius: 4 });
    this.fill = ui.createLayer({
      backgroundColor: this.color,
      cornerRadius: 4,
      pointerTransparent: true,
    });
    ui.setChildren(layer, [this.fill]);
  }

  measure(_cx: LayoutCx, constraints: Constraints): Size {
    // 200 by 8, unless the parent or the sizing allows only another size.
    return Constraints.constrain(constraints, size(200, 8));
  }

  place(cx: LayoutCx, size: Size): void {
    if (this.fill !== undefined) {
      const filled = rect(0, 0, size.width * this.value, size.height);
      cx.setFrame(this.fill, filled);
    }
  }

  pointer(cx: EventCx<Msg>, event: WidgetPointer): Response {
    const change = this.press.pointer(event);
    if (change?.kind === "pressed") {
      return "capture";
    }
    const { onTap } = this.options;
    if (change?.kind === "released" && change.tapped && onTap !== undefined) {
      cx.send(onTap);
    }
    return change || this.press.isPressed ? "handled" : "ignored";
  }

  edit(borrowed: Borrowed<Meter<Msg>>): MeterMut<Msg> {
    return new MeterMut(borrowed);
  }

  makeWidget(): Meter<Msg> {
    return new Meter(this.value, this.color, this.options);
  }

  reconcileWidget(_previous: Meter<Msg>, widget: MeterMut<Msg>): void {
    widget.setValue(this.value);
    widget.setOptions(this.options);
  }
}

/** A meter borrowed from its tree, to change it. */
export class MeterMut<Msg> extends WidgetMut<Meter<Msg>> {
  setValue(value: number): void {
    if (this.widget.value !== value) {
      this.state.value = value;
      // Layout places the filled part again.
      this.requestLayout();
    }
  }

  setOptions(options: MeterOptions<Msg>): void {
    this.state.options = options;
  }
}
// #endregion

// #region widget-use
type DownloadMsg = { readonly kind: "pause" };

export function download(done: number): View<DownloadMsg> {
  return element(new Meter(done, hex(0x32d74b), { onTap: { kind: "pause" } }), {
    sizing: { width: "fill", height: 8 },
    // The filled part grows with the layout transition.
    animate: FADE,
  });
}
// #endregion

/** Layers in a view. */
export function glow(lit: boolean): View<never> {
  // #region layers
  const white = hex(0xffffff);
  const glow = element(
    new Layers([
      { frame: rect(0, 0, 120, 120), backgroundColor: hex(0x101420) },
      {
        frame: rect(20, 20, 80, 80),
        opacity: lit ? 1 : 0.2,
        // Brighter than white on an HDR screen, and fading out to nothing.
        backgroundGradient: radialGradient(
          [0.5, 0.5],
          [0.5, 0.5],
          [0, brighter(white, 3)],
          [1, rgba(1, 1, 1, 0)],
        ),
      },
    ]),
    { sizing: Sizing.fixed(120, 120), animate: FADE },
  );
  // #endregion
  return glow;
}

// #region scene-graph-app
const PRESS: Transition = { durationMs: 50 };
const RELEASE: Transition = { durationMs: 250, easing: easing.EASE_OUT };
const TURN: Transition = { durationMs: 400, easing: easing.EASE_OUT_BACK };

/** A square that dims while it is pressed, and turns when tapped. */
export class Square implements SceneGraphApp {
  private square: LayerId | undefined;
  private turned = false;

  start(ui: SceneProxy): void {
    const [width, height] = ui.viewport;
    const root = ui.createLayer({
      frame: rect(0, 0, width, height),
      backgroundColor: hex(0x0e1116),
    });
    const square = ui.createLayer({
      frame: rect(width / 2 - 60, height / 2 - 60, 120, 120),
      backgroundColor: hex(0x2f6fed),
      cornerRadius: 16,
    });
    // The display dims the square by itself, as soon as it is pressed.
    ui.setLooks(square, undefined, new Look({ opacity: 0.6 }, PRESS, RELEASE));
    ui.setChildren(root, [square]);
    ui.setRoot(root);
    this.square = square;
  }

  viewportChanged(ui: SceneProxy): void {
    // The simplest way to fit a new size: build everything again.
    this.start(ui);
  }

  pointer(ui: SceneProxy, event: PointerEvent): void {
    const { square } = this;
    if (event.phase !== "up" || square === undefined) {
      return;
    }
    if (event.layer === undefined || !ui.isWithin(event.layer, square)) {
      return;
    }
    this.turned = !this.turned;
    const transform = { rotateZ: this.turned ? 90 : 0 };
    ui.animate(square, { transform }, TURN);
  }
}
// #endregion

// #region gesture
/** A knob that the display moves along a track with the finger. */
export class Knob implements SceneGraphApp {
  /** Where the knob is, from 0 to 1, as the display last said. */
  value = 0;

  start(ui: SceneProxy): void {
    const track = ui.createLayer({
      frame: rect(40, 40, 240, 40),
      backgroundColor: hex(0x2a3140),
      cornerRadius: 20,
    });
    const knob = ui.createLayer({
      frame: rect(0, 0, 40, 40),
      backgroundColor: hex(0xffffff),
      cornerRadius: 20,
    });
    ui.setChildren(track, [knob]);
    ui.setRoot(track);
    // The knob's center follows the pointer from x = 20 to x = 220 in the
    // track, and settles on the nearer end when released.
    const gesture = GestureValue.horizontal(20, 220, this.value)
      .snapPoints([0, 1])
      .transition(RELEASE)
      .bind(
        knob,
        { transform: { translate: [0, 0, 0] } },
        { transform: { translate: [200, 0, 0] } },
      );
    ui.setGestureValue(track, gesture);
  }

  gesture(_ui: SceneProxy, event: GestureEvent): void {
    this.value = event.value;
  }
}
// #endregion

/** An animation through keyframes. */
export function bounce(ui: SceneProxy, layer: LayerId): void {
  // #region keyframes
  const scale = (by: number) => ({ transform: { scale: [by, by] } }) as const;
  const through = new Keyframes().at(0.6, scale(1.2)).at(0.8, scale(0.95));
  ui.animateThrough(layer, scale(0), through, scale(1), { durationMs: 500 });
  // #endregion
}

/** The fragments about views, in one view, for the test that builds
 * them. */
export function fragments(tasks: readonly Task[]): View<Msg> {
  return element(new Column(), {
    sizing: Sizing.FILL,
    children: [
      panel(),
      sometimes(tasks),
      keyed(tasks),
      cells(),
      named(),
      header(),
      card(),
      banner(tasks.length > 0),
      sliding(tasks),
      glow(tasks.length > 0),
    ],
  });
}
