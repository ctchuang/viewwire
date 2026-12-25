import { expect, test } from "bun:test";
import { SceneProxy, hex, rect } from "../../src/index.ts";
import { Cx } from "../../src/widgets/app.ts";
import { Button } from "../../src/widgets/button.ts";
import { Label } from "../../src/widgets/label.ts";
import { Sizing } from "../../src/widgets/layout.ts";
import { Stack } from "../../src/widgets/stack.ts";
import { Widgets } from "../../src/widgets/tree.ts";
import { Display } from "../display.ts";
import { apply } from "../helpers.ts";

test("an app works with its widgets through its context", () => {
  const cx = new Cx<number>(new Widgets(), new SceneProxy());
  const root = cx.add(new Stack());
  const label = cx.add(new Label("0"));
  const style = { background: hex(0), pressedBackground: hex(0), text: hex(0) };
  // @ts-expect-error: the app takes numbers, and this button sends text.
  const button = cx.add(new Button("+", style, { onTap: "tap" }));
  cx.setChildren(root, [label, button]);
  cx.setRoot(root);
  cx.setSizing(label, Sizing.fixed(30, 10));
  cx.setStyle(root, { backgroundColor: hex(0xff0000) });
  cx.animateFrom(label, { opacity: 0 }, { opacity: 1 }, { durationMs: 100 });
  cx.animate(label, { opacity: 0.5 }, { durationMs: 100 });
  cx.setItemEffects(root, { opacity: 0 }, undefined);
  cx.get(label).setText("1");
  cx.remove(button);
  cx.widgets.layout(cx.ui);
  const display = new Display();
  apply(cx.ui, display);
  expect(cx.viewport).toEqual([800, 600]);
  expect(cx.frame(label)).toEqual(rect(385, 295, 30, 10));
  expect(display.texts(100)).toEqual(["1"]);
  // The root, the label, and the item layer around the label.
  expect(display.layerCount).toBe(3);
});
