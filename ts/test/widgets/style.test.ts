import { expect, test } from "bun:test";
import {
  GRADIENT_NONE,
  LIGHT_NONE,
  SUBTREE_EFFECT_NONE,
  shadow,
} from "../../src/effects.ts";
import { BlendMode, SceneProxy, hex, rect } from "../../src/index.ts";
import { type Style, styleProps } from "../../src/widgets/style.ts";
import { Display } from "../display.ts";
import { apply } from "../helpers.ts";

test("a style sets only what it names", () => {
  const props = styleProps({ opacity: 0.5, cornerRadius: 4 });
  expect(props).toEqual({ opacity: 0.5, cornerRadius: 4 });
  expect("frame" in props).toBe(false);
  // Whatever else an object holds, a style never sets a frame or a text.
  const more = { opacity: 0.5, frame: rect(0, 0, 1, 1), textColor: hex(0) };
  expect(styleProps(more)).toEqual({ opacity: 0.5 });
});

test("the display accepts every property of a style", () => {
  const ui = new SceneProxy();
  const layer = ui.createLayer({ frame: rect(0, 0, 10, 10) });
  ui.setRoot(layer);
  const style: Style = {
    opacity: 0.5,
    backgroundColor: hex(0x336699),
    backgroundGradient: GRADIENT_NONE,
    backgroundImage: "/images/a.jpg",
    cornerRadius: 2,
    shadow: shadow(hex(0x000000), 0, 2, 4),
    transform: { scale: [2, 2] },
    blendMode: BlendMode.ADD,
    backfaceVisible: false,
    pointerTransparent: true,
    clipsChildren: true,
    childPerspective: 500,
    childLight: LIGHT_NONE,
    subtreeEffect: SUBTREE_EFFECT_NONE,
  };
  ui.set(layer, styleProps(style));
  apply(ui, new Display());
});
