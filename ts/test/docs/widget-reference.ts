// The examples of docs/widget-reference.md, each between a `#region`
// comment with its name and an `#endregion` comment. docs.test.ts checks
// that the document shows them as they are here, and
// widget-reference.test.ts draws them.

import {
  Button,
  type ButtonStyle,
  Cell,
  Column,
  type Commands,
  type Cx,
  Grid,
  GridLayout,
  HorizontalAlignment,
  Image,
  type ImperativeApp,
  Insets,
  type Key,
  Keyed,
  Label,
  Layers,
  Particles,
  type Rect,
  Row,
  ScrollId,
  ScrollView,
  Sizing,
  Slider,
  Spacer,
  Stack,
  Toggle,
  type Transition,
  type View,
  type WidgetId,
  type WidgetRef,
  easing,
  element,
  hex,
  rect,
} from "viewwire";

/** What the widgets of the examples send. */
export type Msg =
  | { readonly kind: "save" }
  | { readonly kind: "volume"; readonly value: number }
  | { readonly kind: "mute"; readonly on: boolean };

const BUTTON: ButtonStyle = {
  background: hex(0x2f6fed),
  pressedBackground: hex(0x1f4fb5),
  text: hex(0xffffff),
};

const GLIDE: Transition = { durationMs: 250, easing: easing.EASE_OUT };

export function common(): View<Msg> {
  // #region common
  const badge = element(new Label("New", { color: hex(0xffffff) }), {
    sizing: { width: 64, height: "fit" },
    style: { backgroundColor: hex(0xd7263d), cornerRadius: 8, opacity: 1 },
    animate: { durationMs: 250, easing: easing.EASE_OUT },
    enterFrom: { opacity: 0 },
  });
  // #endregion
  return badge;
}

export function layout(rows: readonly (readonly [Key, View<Msg>])[]) {
  // #region layout
  const list: View<Msg> = element(new Column({ gap: 8 }), {
    animate: { durationMs: 250, easing: easing.EASE_OUT },
    itemsEnterFrom: { opacity: 0 },
    itemsExitTo: { opacity: 0 },
    children: new Keyed(rows),
  });
  // #endregion
  return list;
}

export function stack(): View<Msg> {
  // #region stack
  const panel = element(
    new Stack({
      padding: Insets.all(16),
      horizontal: "start",
      vertical: "end",
    }),
    {
      sizing: Sizing.fixed(320, 180),
      style: { backgroundColor: hex(0x1a1f29), cornerRadius: 16 },
      children: [
        new Image("/images/photo.jpg"),
        new Label("Caption", { color: hex(0xffffff) }),
      ],
    },
  );
  // #endregion
  return panel;
}

export function linear(): View<Msg> {
  // #region linear
  const toolbar: View<Msg> = element(
    new Row({ gap: 8, padding: Insets.symmetric(12, 8) }),
    {
      sizing: { width: "fill", height: "fit" },
      children: [
        new Label("Draft"),
        new Spacer(),
        new Button("Save", BUTTON, { onTap: { kind: "save" } }),
      ],
    },
  );
  // #endregion
  return toolbar;
}

export function grid(): View<Msg> {
  // #region grid
  const grid = element(new Grid(2, 2, 8, { padding: Insets.all(8) }), {
    sizing: Sizing.fixed(200, 120),
    children: [
      new Label("A"),
      new Label("B"),
      Cell.with(Cell.span(Cell.at(1, 0), 1, 2), new Label("Below both")),
    ],
  });
  // #endregion
  return grid;
}

export function gridLayout(): Rect {
  // #region grid-layout
  const layout = new GridLayout(2, 2, 8);
  const frame = layout.frame(rect(0, 0, 208, 108), Cell.at(1, 1));
  // frame is { x: 108, y: 58, width: 100, height: 50 }
  // #endregion
  return frame;
}

export function label(): View<Msg> {
  // #region label
  const total = element(
    new Label("Total", {
      font: { size: 22, weight: 600 },
      alignment: HorizontalAlignment.RIGHT,
      color: hex(0xe8ecf3),
    }),
    { sizing: { width: "fill", height: "fit" } },
  );
  // #endregion
  return total;
}

export function image(): View<Msg> {
  // #region image
  const photo = element(new Image("/images/photo.jpg"), {
    sizing: Sizing.fixed(160, 90),
    style: { cornerRadius: 12 },
  });
  // #endregion
  return photo;
}

export function button(): View<Msg> {
  // #region button
  const style: ButtonStyle = {
    background: hex(0x2f6fed),
    pressedBackground: hex(0x1f4fb5),
    text: hex(0xffffff),
  };
  const save: View<Msg> = element(
    new Button("Save", style, {
      font: { size: 17, weight: 600 },
      padding: Insets.symmetric(24, 12),
      onTap: { kind: "save" },
    }),
    { style: { cornerRadius: 12 } },
  );
  // #endregion
  return save;
}

export function slider(volume: number): View<Msg> {
  // #region slider
  const colors = {
    track: hex(0x3a4254),
    fill: hex(0x2f6fed),
    knob: hex(0xffffff),
  };
  const slider: View<Msg> = element(
    new Slider(volume, colors, {
      onChange: (value) => ({ kind: "volume", value }),
    }),
    { sizing: { width: "fill", height: "fit" }, animate: GLIDE },
  );
  // #endregion
  return slider;
}

export function toggle(muted: boolean): View<Msg> {
  // #region toggle
  const colors = { off: hex(0x3a4254), on: hex(0x32d74b), knob: hex(0xffffff) };
  const toggle: View<Msg> = new Toggle(muted, colors, {
    onChange: (on) => ({ kind: "mute", on }),
  });
  // #endregion
  return toggle;
}

export function scroll(
  scroll: ScrollId,
  lines: readonly string[],
  commands: Commands<Msg>,
): View<Msg> {
  // #region scroll
  // In the app's state: const scroll = ScrollId.create();
  const feed = element(new ScrollView("vertical", { id: scroll }), {
    sizing: Sizing.FILL,
    children: element(new Column({ gap: 8 }), {
      sizing: { width: "fill", height: "fit" },
      children: lines.map((line) => new Label(line)),
    }),
  });
  // In update, at once or with a transition:
  commands.scrollTo(scroll, 0);
  commands.glideTo(scroll, 0, GLIDE);
  // #endregion
  return feed;
}

export function particles(scattered: boolean): View<Msg> {
  // #region particles
  const palette = [hex(0x2f6fed), hex(0xd7263d), hex(0xf3a712)];
  const sparks = element(
    new Particles(24, palette, 7, { scattered, gatherMs: 600 }),
    { sizing: Sizing.FILL },
  );
  // #endregion
  return sparks;
}

export function layers(): View<Msg> {
  // #region layers
  const rule = element(
    new Layers([
      { frame: rect(0, 0, 200, 1), backgroundColor: hex(0x3a4254) },
      { frame: rect(0, 0, 40, 1), backgroundColor: hex(0x2f6fed) },
    ]),
    { sizing: Sizing.fixed(200, 1) },
  );
  // #endregion
  return rule;
}

// #region editor
/** An app that changes its widgets by hand. Its one message is "greet". */
export class Greeter implements ImperativeApp<"greet"> {
  private label: WidgetRef<Label> | undefined;

  start(cx: Cx<"greet">): WidgetId {
    this.label = cx.add(new Label("Hello"));
    const button = cx.add(
      new Button<"greet">("Greet", BUTTON, { onTap: "greet" }),
    );
    const column = cx.add(new Column({ gap: 8 }));
    cx.setChildren(column, [this.label, button]);
    return column;
  }

  update(cx: Cx<"greet">): void {
    if (this.label !== undefined) {
      // A LabelMut: the label, borrowed from the tree.
      cx.get(this.label).setText("Hello again");
    }
  }
}
// #endregion
