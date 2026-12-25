import { expect, test } from "bun:test";
import {
  GRADIENT_NONE,
  LIGHT_NONE,
  SUBTREE_EFFECT_NONE,
  shadow,
} from "../../src/effects.ts";
import { BlendMode, SceneProxy, hex, rect } from "../../src/index.ts";
import { IDENTITY } from "../../src/transform.ts";
import {
  type Style,
  changesFrom,
  itemEffect,
  namedIn,
  styleProps,
} from "../../src/widgets/style.ts";
import { Display } from "../display.ts";
import { apply } from "../helpers.ts";

test("changes split into what animates and what is set", () => {
  const previous: Style = {
    opacity: 0.5,
    cornerRadius: 4,
    backfaceVisible: true,
  };
  const style: Style = {
    opacity: 1,
    cornerRadius: 4,
    backfaceVisible: false,
    transform: { rotateY: 90 },
  };
  const [animated, set] = changesFrom(style, previous);
  expect(animated).toEqual({ opacity: 1, transform: { rotateY: 90 } });
  expect(set).toEqual({ backfaceVisible: false });
  expect(changesFrom(style, style)).toEqual([{}, {}]);
});

test("a value left out equals its default written out", () => {
  const turned: Style = { transform: { rotateY: 90 } };
  const whole: Style = { transform: { ...IDENTITY, rotateY: 90 } };
  expect(changesFrom(turned, whole)).toEqual([{}, {}]);
});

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

test("a style keeps the properties that another names", () => {
  const style = { opacity: 0.5, cornerRadius: 4, frame: rect(0, 0, 1, 1) };
  const named = namedIn(style, { opacity: 1, frame: rect(2, 2, 2, 2) });
  expect(named).toEqual({ opacity: 0.5, frame: rect(0, 0, 1, 1) });
});

test("an item layer takes a style's opacity and transform", () => {
  expect(itemEffect({ cornerRadius: 4 })).toBeUndefined();
  const turned = { rotateZ: 45 };
  expect(itemEffect({ opacity: 0, cornerRadius: 4 })).toEqual([
    { opacity: 0 },
    { opacity: 1 },
  ]);
  expect(itemEffect({ opacity: 0, transform: turned })).toEqual([
    { opacity: 0, transform: turned },
    { opacity: 1, transform: IDENTITY },
  ]);
});
