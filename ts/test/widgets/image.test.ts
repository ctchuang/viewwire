import { expect, test } from "bun:test";
import { SceneProxy, rect } from "../../src/index.ts";
import { Image } from "../../src/widgets/image.ts";
import { Sizing } from "../../src/widgets/layout.ts";
import { Stack } from "../../src/widgets/stack.ts";
import { Widgets } from "../../src/widgets/tree.ts";
import type { App } from "../../src/widgets/view-adapter.ts";
import { type View, element } from "../../src/widgets/view.ts";
import { Display } from "../display.ts";
import { apply } from "../helpers.ts";
import { Running } from "./model.ts";

/** The paths of the images the display draws. */
function urls(display: Display): (string | undefined)[] {
  const drawn = display.draw(0);
  return drawn.filter(({ kind }) => kind === "image").map(({ url }) => url);
}

test("an image fills its space unless sized", () => {
  const ui = new SceneProxy();
  const widgets = new Widgets<never>();
  const corner = { horizontal: "start", vertical: "start" } as const;
  const root = widgets.add(ui, new Stack(corner));
  const photo = widgets.add(ui, new Image("/images/photo.jpg"));
  const icon = widgets.add(ui, new Image("/images/icon.png"));
  widgets.setSizing(icon, Sizing.fixed(32, 32));
  widgets.setChildren(ui, root, [photo, icon]);
  widgets.setRoot(ui, root);
  widgets.layout(ui);
  const display = new Display();
  apply(ui, display);
  expect(widgets.frame(photo)).toEqual(rect(0, 0, 800, 600));
  expect(widgets.frame(icon)).toEqual(rect(0, 0, 32, 32));
  expect(urls(display)).toEqual(["/images/photo.jpg", "/images/icon.png"]);

  const editor = widgets.get(ui, icon);
  editor.setPath("/images/other.png");
  expect(editor.widget.path).toBe("/images/other.png");
  apply(ui, display);
  expect(urls(display)).toEqual(["/images/photo.jpg", "/images/other.png"]);
});

test("an image without a limit has no size along that axis", () => {
  const image = new Image("/images/photo.jpg");
  const constraints = {
    min: { width: 0, height: 0 },
    max: { width: 100, height: Infinity },
  };
  const ui = new SceneProxy();
  const widgets = new Widgets<never>();
  const id = widgets.add(ui, image);
  widgets.setRoot(ui, id);
  widgets.layout(ui);
  expect(widgets.frame(id)).toEqual(rect(0, 0, 800, 600));
  expect(image.measure(undefined as never, constraints)).toEqual({
    width: 100,
    height: 0,
  });
});

/** Shows the picture it was last given. */
class Album implements App<never> {
  constructor(public path: string) {}

  update(): void {}

  view(): View<never> {
    const sizing = Sizing.fixed(32, 32);
    return element(new Stack(), {
      children: element(new Image(this.path), { sizing }),
    });
  }
}

test("an image follows its view", () => {
  const running = new Running<never, Album>(new Album("/images/one.png"));
  expect(urls(running.display)).toEqual(["/images/one.png"]);
  const layers = running.display.layerCount;

  // The same view changes nothing.
  expect(running.tick()).toBe(false);

  running.state.path = "/images/two.png";
  expect(running.tick()).toBe(true);
  expect(urls(running.display)).toEqual(["/images/two.png"]);
  expect(running.display.layerCount).toBe(layers);
});
