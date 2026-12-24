use viewwire_display::{DrawCommand, Scene};
use viewwire_sdk::PointerEvent;
use viewwire_sdk::widgets::{ImperativeAdapter, ViewAdapter, WidgetRef};

use super::*;

struct Harness {
    app: ImperativeAdapter<ViewAdapter<Launcher>>,
    ui: SceneProxy,
    scene: Scene,
    now: f64,
    /// Whether `sync` removes a closing app at once, as if its
    /// animation had ended.
    finish_closing: bool,
}

impl Harness {
    fn new() -> Self {
        let mut harness = Harness {
            app: ImperativeAdapter::new(ViewAdapter::new(Launcher::new())),
            ui: SceneProxy::new(),
            scene: Scene::new(),
            now: 0.0,
            finish_closing: true,
        };
        harness.app.start(&mut harness.ui);
        harness.sync();
        harness
    }

    /// Applies pending changes and lets animations finish.
    fn sync(&mut self) {
        if self.finish_closing {
            self.end_closing();
        }
        self.apply();
        self.now += 1000.0;
    }

    /// Applies pending changes without letting time pass.
    fn apply(&mut self) {
        if let Some(transaction) = self.ui.take_transaction() {
            self.scene
                .apply(&transaction, self.now)
                .expect("display rejected transaction");
        }
    }

    fn launcher(&self) -> &Launcher {
        self.app.app().app()
    }

    /// The icons' widgets, on the home screen.
    fn icons(&self) -> Vec<WidgetRef<Icon>> {
        let widgets = self.app.widgets();
        let screen = widgets.root().expect("started");
        // The particles are behind the home screen unless an app runs.
        let home = widgets.children(screen)[usize::from(self.launcher().running().is_none())];
        widgets
            .children(home)
            .iter()
            .map(|&icon| widgets.cast::<Icon>(icon))
            .collect()
    }

    /// Lets the launcher see that a closing app's animation is over.
    fn end_closing(&mut self) {
        if self.launcher().closing() {
            self.app.app_mut().expire_timers();
            self.app.tick(&mut self.ui);
        }
    }

    fn press(&mut self, (x, y): (f32, f32)) {
        for phase in [PointerPhase::Down, PointerPhase::Up] {
            let event = PointerEvent {
                phase,
                pointer_id: 1,
                x,
                y,
                layer: self
                    .scene
                    .hit_test(x, y, self.now)
                    .and_then(LayerId::from_wire),
            };
            self.app.pointer(&mut self.ui, &event);
        }
    }

    /// The screen rectangles of the fills drawn in `color` at `time`.
    fn fills(&self, color: u32, time: f64) -> Vec<[f32; 4]> {
        let mut out = Vec::new();
        self.scene.draw(time, &mut out);
        let color = hex(color);
        DrawCommand::flatten_offscreen(&out)
            .iter()
            .filter_map(|command| match command {
                DrawCommand::Fill { quad, color: c, .. }
                    if (c.red, c.green, c.blue) == (color.red, color.green, color.blue) =>
                {
                    let corner = |x, y| {
                        let [x, y, _, w] = quad.transform.project(x, y);
                        (x / w, y / w)
                    };
                    let (x0, y0) = corner(0.0, 0.0);
                    let (x1, y1) = corner(quad.width, quad.height);
                    Some([x0, y0, x1 - x0, y1 - y0])
                }
                _ => None,
            })
            .collect()
    }

    /// Reports pointer 1 moving to (`x`, `y`), or leaving there.
    fn hover(&mut self, phase: PointerPhase, (x, y): (f32, f32)) {
        let layer = match phase {
            PointerPhase::Leave => None,
            _ => self
                .scene
                .hit_test(x, y, self.now)
                .and_then(LayerId::from_wire),
        };
        let event = PointerEvent {
            phase,
            pointer_id: 1,
            x,
            y,
            layer,
        };
        self.app.pointer(&mut self.ui, &event);
    }

    fn tap_at(&mut self, point: (f32, f32)) {
        self.press(point);
        self.sync();
    }

    /// The centers on the screen of the drawn text with `content`.
    fn find_text(&self, content: &str) -> Vec<(f32, f32)> {
        let mut out = Vec::new();
        self.scene.draw(self.now, &mut out);
        DrawCommand::flatten_offscreen(&out)
            .iter()
            .filter_map(|command| match command {
                DrawCommand::Text { quad, text, .. } if text.content == content => {
                    let [x, y, _, w] = quad.transform.project(quad.width / 2.0, quad.height / 2.0);
                    Some((x / w, y / w))
                }
                _ => None,
            })
            .collect()
    }

    /// Taps the folder's icon on the home screen.
    fn open_folder(&mut self) {
        let tile = home_tile_rect(self.ui.viewport(), Item::Folder);
        self.tap_at((tile.x + tile.width / 2.0, tile.y + tile.height / 2.0));
        assert!(self.launcher().folder_open);
    }

    fn tap_text(&mut self, content: &str) {
        let found = self.find_text(content);
        assert_eq!(found.len(), 1, "{content}: {found:?}");
        self.tap_at(found[0]);
    }
}

#[test]
fn home_shows_the_calculator_and_the_folder() {
    let harness = Harness::new();
    assert_eq!(harness.find_text("Calculator").len(), 1);
    assert_eq!(harness.find_text("Demo").len(), 1);
    // The folder's apps are hidden until it is opened.
    assert!(harness.find_text("Cards").is_empty());
    // The bar is hidden.
    assert!(harness.find_text("‹ Home").is_empty());
}

#[test]
fn the_calculators_icon_shows_the_four_operators() {
    let harness = Harness::new();
    let tile = tile_rect(harness.ui.viewport(), 0);
    let center = |glyph: &str| {
        let found = harness.find_text(glyph);
        assert_eq!(found.len(), 1, "{glyph}");
        found[0]
    };
    let (plus, minus) = (center("+"), center("\u{2212}"));
    let (times, divide) = (center("\u{d7}"), center("\u{f7}"));
    // Two rows of two, around the middle of the tile.
    let (middle_x, middle_y) = (tile.x + tile.width / 2.0, tile.y + tile.height / 2.0);
    assert!(plus.0 < middle_x && minus.0 > middle_x);
    assert!(plus.1 < middle_y && times.1 > middle_y);
    assert_eq!((plus.0, minus.0), (times.0, divide.0));
    assert_eq!((plus.1, times.1), (minus.1, divide.1));
}

#[test]
fn tapping_an_icon_opens_the_app_and_home_returns() {
    let mut harness = Harness::new();
    let home_layers = harness.ui.layer_count();
    harness.tap_text("Calculator");
    assert_eq!(harness.launcher().running(), Some("Calculator"));
    // The icons are hidden; the bar shows the app's name.
    assert!(harness.find_text("Cards").is_empty());
    assert_eq!(harness.find_text("Calculator").len(), 1);

    // The calculator works inside the launcher.
    assert_eq!(harness.find_text("7").len(), 1);
    harness.tap_text("7");
    assert_eq!(harness.find_text("7").len(), 2, "the readout shows 7");

    harness.tap_text("‹ Home");
    assert_eq!(harness.launcher().running(), None);
    assert_eq!(harness.ui.layer_count(), home_layers);
    assert_eq!(harness.scene.layer_count(), home_layers);
    assert_eq!(harness.find_text("Demo").len(), 1);
}

#[test]
fn an_app_that_ends_by_itself_closes_like_home() {
    let mut harness = Harness::new();
    let home_layers = harness.ui.layer_count();
    harness.tap_text("Calculator");
    let opening = harness.launcher().slot.unwrap().opening;

    // A stale report, of an app opened earlier, changes nothing.
    harness.app.app_mut().handle(Msg::Exited(opening + 1));
    harness.app.tick(&mut harness.ui);
    assert!(!harness.launcher().closing());

    harness.app.app_mut().handle(Msg::Exited(opening));
    harness.app.tick(&mut harness.ui);
    assert!(harness.launcher().closing());
    harness.sync();
    assert_eq!(harness.launcher().running(), None);
    assert_eq!(harness.ui.layer_count(), home_layers);
}

#[test]
fn apps_can_be_opened_one_after_another() {
    let mut harness = Harness::new();
    harness.open_folder();
    harness.tap_text("3D");
    assert_eq!(harness.launcher().running(), Some("Cards"));
    harness.tap_text("‹ Home");
    harness.tap_text("\u{2261}");
    assert_eq!(harness.launcher().running(), Some("Controls"));
    assert_eq!(harness.scene.layer_count(), harness.ui.layer_count());
}

#[test]
fn a_press_released_elsewhere_opens_nothing() {
    let mut harness = Harness::new();
    let icon = harness.find_text("Calculator")[0];
    let layer = harness
        .scene
        .hit_test(icon.0, icon.1, harness.now)
        .and_then(LayerId::from_wire);
    let down = PointerEvent {
        phase: PointerPhase::Down,
        pointer_id: 1,
        x: icon.0,
        y: icon.1,
        layer,
    };
    harness.app.pointer(&mut harness.ui, &down);
    let up = PointerEvent {
        phase: PointerPhase::Up,
        x: 1.0,
        y: 1.0,
        layer: None,
        ..down
    };
    harness.app.pointer(&mut harness.ui, &up);
    harness.sync();
    assert_eq!(harness.launcher().running(), None);
}

fn close_to(a: [f32; 4], b: Rect) -> bool {
    let b = [b.x, b.y, b.width, b.height];
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.01)
}

#[test]
fn the_app_grows_out_of_its_icon() {
    let mut harness = Harness::new();
    let tile = tile_rect(harness.ui.viewport(), 0);
    let slot = slot_frame(harness.ui.viewport());
    let icon_color = ENTRIES[0].color;
    harness.press(harness.find_text("Calculator")[0]);
    harness.apply();
    let start = harness.now;
    // A copy of the icon covers it, and the app is not visible yet.
    let fills = harness.fills(icon_color, start);
    assert_eq!(fills.len(), 2, "{fills:?}");
    assert!(fills.iter().all(|&fill| close_to(fill, tile)));
    assert!(harness.find_text("7").is_empty());

    // Halfway, the copy is between the icon and the slot.
    let fills = harness.fills(icon_color, start + f64::from(OPEN_MS) / 2.0);
    let growing = fills.iter().find(|fill| !close_to(**fill, tile)).unwrap();
    assert!(growing[2] > tile.width && growing[2] < slot.width);

    // At the end, it is gone and the app fills the slot.
    harness.now += f64::from(OPEN_MS) + 1.0;
    assert!(harness.fills(icon_color, harness.now).is_empty());
    assert_eq!(harness.find_text("7").len(), 1);
}

#[test]
fn the_app_shrinks_into_its_icon_before_it_is_removed() {
    let mut harness = Harness::new();
    harness.finish_closing = false;
    let home_layers = harness.ui.layer_count();
    let tile = tile_rect(harness.ui.viewport(), 0);
    harness.tap_text("Calculator");
    harness.press(harness.find_text("‹ Home")[0]);
    harness.apply();
    // The app stays while it shrinks, and is a tile again at the end.
    assert!(harness.ui.layer_count() > home_layers);
    assert!(harness.app.tick_interval().is_some());
    let end = harness.now + f64::from(CLOSE_MS);
    let fills = harness.fills(ENTRIES[0].color, end);
    assert!(!fills.is_empty());
    assert!(fills.iter().all(|&fill| close_to(fill, tile)), "{fills:?}");
    harness.now = end;

    harness.end_closing();
    harness.apply();
    assert_eq!(harness.ui.layer_count(), home_layers);
    assert_eq!(harness.scene.layer_count(), home_layers);
    assert_eq!(harness.app.tick_interval(), None);
    assert!(harness.find_text("=").is_empty(), "the app's keys are gone");
    assert_eq!(harness.find_text("\u{f7}").len(), 1, "only the icon's");
}

#[test]
fn opening_an_app_removes_one_still_closing() {
    let mut harness = Harness::new();
    harness.finish_closing = false;
    let home_layers = harness.ui.layer_count();
    harness.open_folder();
    harness.tap_text("\u{2261}");
    harness.tap_text("‹ Home");
    assert!(harness.launcher().closing());
    harness.tap_text("3D");
    assert!(!harness.launcher().closing());
    assert_eq!(harness.launcher().running(), Some("Cards"));
    // Only the cards remain, as if they had been opened first.
    let mut fresh = Harness::new();
    fresh.open_folder();
    fresh.tap_text("3D");
    assert_eq!(harness.ui.layer_count(), fresh.ui.layer_count());
    assert_eq!(harness.scene.layer_count(), fresh.ui.layer_count());
    harness.tap_text("‹ Home");
    harness.end_closing();
    harness.apply();
    assert_eq!(harness.scene.layer_count(), home_layers);
}

#[test]
fn an_icon_still_covered_by_its_closing_app_opens_it_again() {
    let mut harness = Harness::new();
    harness.finish_closing = false;
    harness.tap_text("Calculator");
    harness.tap_text("‹ Home");
    // The animations are over, but the launcher has not removed the app
    // yet: its copy of the icon still lies over the icon.
    assert!(harness.launcher().closing());
    let tile = tile_rect(harness.ui.viewport(), 0);
    let center = (tile.x + tile.width / 2.0, tile.y + tile.height / 2.0);
    let hit = harness.scene.hit_test(center.0, center.1, harness.now);
    assert_ne!(
        hit,
        Some(harness.app.widgets().layer(harness.icons()[0]).get())
    );
    harness.press(center);
    harness.sync();
    assert_eq!(harness.launcher().running(), Some("Calculator"));
}

#[test]
fn fit_shrinks_one_rectangle_onto_another() {
    let mut ui = SceneProxy::new();
    let mut scene = Scene::new();
    let from = rect(0.0, 48.0, 800.0, 552.0);
    let to = rect(61.6, 61.6, 88.0, 88.0);
    let root = ui.create_layer(Props::new().frame(rect(0.0, 0.0, 800.0, 600.0)));
    let layer = ui.create_layer(Props::new().frame(from).transform(fit(from, to)));
    ui.set_children(root, &[layer]);
    ui.set_root(root);
    scene.apply(&ui.take_transaction().unwrap(), 0.0).unwrap();
    let hit = |x, y| scene.hit_test(x, y, 0.0) == Some(layer.get());
    assert!(hit(to.x + 1.0, to.y + 1.0));
    assert!(hit(to.x + to.width - 1.0, to.y + to.height - 1.0));
    assert!(!hit(to.x - 1.0, to.y + 1.0));
    assert!(!hit(to.x + to.width + 1.0, to.y + to.height - 1.0));
}

#[test]
fn the_background_is_a_downloaded_galaxy_under_everything() {
    let harness = Harness::new();
    let mut out = Vec::new();
    harness.scene.draw(harness.now, &mut out);
    // The background color, then the galaxy over it, before anything
    // else.
    assert!(matches!(out[0], DrawCommand::Fill { .. }));
    assert!(matches!(
        &out[1],
        DrawCommand::Image { url, .. } if &**url == BACKGROUND_IMAGE
    ));
    // The server serves it.
    assert!(
        crate::remote_images::IMAGES
            .iter()
            .any(|image| image.path == BACKGROUND_IMAGE)
    );
}

#[test]
fn particles_move_on_the_home_screen_and_rest_while_an_app_runs() {
    let mut harness = Harness::new();
    let mut out = Vec::new();
    assert!(harness.scene.draw(harness.now, &mut out), "particles move");
    let glows = out
        .iter()
        .filter(|command| matches!(command, DrawCommand::Gradient { .. }))
        .count();
    // The background's vignette and each icon's rim, reflection, and
    // band of light are gradients too; the light the dome focuses is
    // clear until a mouse lights it, so it is not drawn.
    assert_eq!(glows, 1 + PARTICLE_COUNT + 3 * HOME.len());
    // The icons are drawn over them.
    let first_glow = out
        .iter()
        .position(|command| matches!(command, DrawCommand::Gradient { .. }));
    let first_icon = out.iter().position(
        |command| matches!(command, DrawCommand::Text { text, .. } if text.content == "Calculator"),
    );
    assert!(first_glow < first_icon);

    harness.tap_text("Calculator");
    // Once the app is open, nothing animates, so the display can rest.
    assert!(!harness.scene.draw(harness.now, &mut Vec::new()));
}

#[test]
fn icons_are_under_glass_that_shines_every_half_minute() {
    let harness = Harness::new();
    let mut out = Vec::new();
    harness.scene.draw(harness.now, &mut out);
    let lenses: Vec<f32> = out
        .iter()
        .filter_map(|command| match command {
            DrawCommand::EndOffscreen {
                effect: viewwire_display::SubtreeEffect::Lens(lens),
                ..
            } => Some(lens.strength),
            _ => None,
        })
        .collect();
    assert_eq!(lenses, [LENS_STRENGTH; HOME.len()]);
    // The first icon's band of light.
    let shine = |time: f64| {
        let mut out = Vec::new();
        harness.scene.draw(time, &mut out);
        out.into_iter()
            .find_map(|command| match command {
                DrawCommand::Gradient {
                    gradient,
                    blend: viewwire_display::BlendMode::Add,
                    ..
                } if gradient.stops().len() == 5 => Some(gradient.shape),
                _ => None,
            })
            .expect("a band of light")
    };
    let start = harness.now;
    let period = f64::from(SHINE_PERIOD_MS);
    assert_ne!(shine(start), shine(start + 100.0), "the band moves");
    // And comes back each period.
    let close = |a: viewwire_display::GradientShape, b: viewwire_display::GradientShape| {
        let (
            viewwire_display::GradientShape::Linear { start: a, .. },
            viewwire_display::GradientShape::Linear { start: b, .. },
        ) = (a, b)
        else {
            panic!("linear");
        };
        (a[0] - b[0]).abs() < 1e-3
    };
    assert!(close(
        shine(start + 100.0),
        shine(start + 100.0 + 3.0 * period)
    ));
}

#[test]
fn the_pointer_lights_the_icon_under_it_more_strongly() {
    let mut harness = Harness::new();
    let tile = tile_rect(harness.ui.viewport(), 0);
    let at = |u: f32, v: f32| (tile.x + u * tile.width, tile.y + v * tile.height);
    // Where the first icon's dome is brightest, and how bright and
    // opaque it is there.
    let highlight = |harness: &Harness, time: f64| {
        let mut out = Vec::new();
        harness.scene.draw(time, &mut out);
        out.iter()
            .find_map(|command| match command {
                DrawCommand::Gradient { gradient, .. } => match gradient.shape {
                    viewwire_display::GradientShape::Radial {
                        center,
                        radius: [0.95, 0.95],
                    } => Some((center, gradient.stops()[0].color)),
                    _ => None,
                },
                _ => None,
            })
            .expect("the first icon's dome")
    };
    let (rest, color) = highlight(&harness, harness.now);
    assert_eq!(rest, DOME_LIGHT);
    let rest_color = color;

    // With the pointer right of the center, the light comes from the
    // right and is stronger.
    harness.hover(PointerPhase::Move, at(0.9, 0.5));
    harness.apply();
    let (gliding, _) = highlight(&harness, harness.now + f64::from(HOVER_FOLLOW_MS) / 2.0);
    harness.sync();
    let (lit, color) = highlight(&harness, harness.now);
    assert_eq!(lit, reflection(0.9, 0.5));
    assert!(lit[0] > 0.5 && (lit[1] - 0.5).abs() < 1e-3);
    assert!(
        gliding[0] > DOME_LIGHT[0] && gliding[0] < lit[0],
        "it glides"
    );
    assert!(color.red > rest_color.red && color.alpha > rest_color.alpha);
    // The light the dome focuses gathers on the other side.
    let mut out = Vec::new();
    harness.scene.draw(harness.now, &mut out);
    let caustic = out
        .iter()
        .find_map(|command| match command {
            DrawCommand::Gradient { gradient, .. } => match gradient.shape {
                viewwire_display::GradientShape::Radial {
                    center,
                    radius: [0.45, 0.45],
                } => Some(center),
                _ => None,
            },
            _ => None,
        })
        .expect("the first icon's focused light");
    assert!(caustic[0] < 0.5 && (caustic[1] - 0.5).abs() < 1e-3);

    // It settles when the pointer moves off the icon or leaves.
    harness.hover(PointerPhase::Move, at(0.5, 1.1));
    harness.sync();
    assert_eq!(highlight(&harness, harness.now).0, DOME_LIGHT);
    harness.hover(PointerPhase::Move, at(0.1, 0.9));
    harness.sync();
    let (lit, _) = highlight(&harness, harness.now);
    assert!(lit[0] < 0.5 && lit[1] > 0.5, "from the bottom left");
    harness.hover(PointerPhase::Leave, at(0.1, 0.9));
    harness.sync();
    assert_eq!(highlight(&harness, harness.now).0, DOME_LIGHT);
}

#[test]
fn an_icon_wobbles_like_jelly_when_the_mouse_enters() {
    let mut harness = Harness::new();
    let tile = tile_rect(harness.ui.viewport(), 0);
    // The width of the first icon's face on screen at `time`.
    let width = |harness: &Harness, time: f64| {
        let mut out = Vec::new();
        harness.scene.draw(time, &mut out);
        let color = hex(ENTRIES[0].color);
        DrawCommand::flatten_offscreen(&out)
            .iter()
            .find_map(|command| match command {
                DrawCommand::Fill { quad, color: c, .. } if c.red == color.red => {
                    let left = quad.transform.project(0.0, 0.0);
                    let right = quad.transform.project(quad.width, 0.0);
                    Some(right[0] / right[3] - left[0] / left[3])
                }
                _ => None,
            })
            .unwrap()
    };
    // The time `offset` of the way through the wobble.
    let at = |offset: f32| f64::from(offset) * f64::from(JELLY_MS);
    harness.hover(PointerPhase::Move, (tile.x + 40.0, tile.y + 40.0));
    harness.apply();
    let start = harness.now;
    // It passes through each keyframe's scale and ends at its size.
    for (offset, scale) in JELLY_KEYFRAMES {
        let seen = width(&harness, start + at(offset)) / tile.width;
        assert!((seen - scale).abs() < 1e-3, "{offset}: {seen}");
    }
    assert!((width(&harness, start + at(1.0)) - tile.width).abs() < 1e-3);
    // Moving within the icon does not start it again.
    harness.now = start + at(0.5);
    harness.hover(PointerPhase::Move, (tile.x + 50.0, tile.y + 50.0));
    harness.apply();
    let seen = width(&harness, start + at(JELLY_KEYFRAMES[2].0)) / tile.width;
    assert!((seen - JELLY_KEYFRAMES[2].1).abs() < 1e-3, "{seen}");
}

#[test]
fn icons_let_the_background_show_through() {
    let mut harness = Harness::new();
    // The opacity each icon's face is drawn with, glass included.
    let opacities = |harness: &Harness| {
        let mut out = Vec::new();
        harness.scene.draw(harness.now, &mut out);
        out.iter()
            .filter_map(|command| match command {
                DrawCommand::EndOffscreen { opacity, .. } => Some(*opacity),
                _ => None,
            })
            .collect::<Vec<f32>>()
    };
    assert_eq!(opacities(&harness), [ICON_OPACITY; HOME.len()]);
    // A pressed icon is dimmer still, and comes back when released.
    let tile = tile_rect(harness.ui.viewport(), 0);
    let (x, y) = (tile.x + 10.0, tile.y + 10.0);
    let layer = harness
        .scene
        .hit_test(x, y, harness.now)
        .and_then(LayerId::from_wire);
    let event = |phase| PointerEvent {
        phase,
        pointer_id: 1,
        x,
        y,
        layer,
    };
    harness
        .app
        .pointer(&mut harness.ui, &event(PointerPhase::Down));
    harness.apply();
    assert!((opacities(&harness)[0] - PRESSED_OPACITY * ICON_OPACITY).abs() < 1e-6);
    harness
        .app
        .pointer(&mut harness.ui, &event(PointerPhase::Cancel));
    harness.apply();
    assert_eq!(opacities(&harness)[0], ICON_OPACITY);
}

#[test]
fn a_dome_reflects_the_light_on_the_pointers_side() {
    // A light straight above is reflected in the middle.
    let middle = reflection(0.5, 0.5);
    assert!((middle[0] - 0.5).abs() < 1e-6 && (middle[1] - 0.5).abs() < 1e-6);
    // Further out, the light comes in at a lower angle and the highlight
    // moves further, but stays on the dome.
    let near = reflection(0.6, 0.5)[0];
    let far = reflection(1.0, 0.5)[0];
    assert!(0.5 < near && near < far && far < 1.0, "{near} {far}");
    // Symmetric about the center.
    let left = reflection(0.0, 0.5)[0];
    assert!((left - (1.0 - far)).abs() < 1e-6);
}

#[test]
fn icons_fill_rows_from_the_top_left() {
    let pitch = TILE_SIZE + COLUMN_GAP;
    // 800 wide fits five columns at fixed spacing.
    let positions = grid_positions(800.0, 7);
    assert_eq!(positions[0], (MARGIN, MARGIN));
    assert!((positions[1].0 - positions[0].0 - pitch).abs() < 1e-3);
    assert_eq!(positions[4].1, MARGIN);
    assert!(positions[4].0 + TILE_SIZE <= 800.0 - MARGIN);
    // The sixth icon starts the second row.
    assert_eq!(positions[5].0, MARGIN);
    assert!(positions[5].1 > MARGIN + TILE_SIZE + LABEL_HEIGHT);
    // A wider screen keeps the spacing and fits more columns.
    let wide = grid_positions(1600.0, 7);
    assert_eq!(wide[1], positions[1]);
    assert_eq!(wide[6].1, MARGIN);
    // A narrow screen has one column.
    assert!(grid_positions(150.0, 2).iter().all(|&(x, _)| x == MARGIN));
}

#[test]
fn each_finger_presses_its_own_icon() {
    let mut harness = Harness::new();
    let event = |harness: &Harness, phase, pointer_id, (x, y): (f32, f32)| PointerEvent {
        phase,
        pointer_id,
        x,
        y,
        layer: harness
            .scene
            .hit_test(x, y, harness.now)
            .and_then(LayerId::from_wire),
    };
    let calculator = harness.find_text("Calculator")[0];
    let folder = harness.find_text("Demo")[0];
    let down_1 = event(&harness, PointerPhase::Down, 1, calculator);
    let down_2 = event(&harness, PointerPhase::Down, 2, folder);
    harness.app.pointer(&mut harness.ui, &down_1);
    harness.app.pointer(&mut harness.ui, &down_2);
    // The second finger is lifted away from its icon, so it opens nothing;
    // the first is lifted on its own and opens the calculator.
    let up_2 = event(&harness, PointerPhase::Up, 2, calculator);
    harness.app.pointer(&mut harness.ui, &up_2);
    assert_eq!(harness.launcher().running(), None);
    assert!(!harness.launcher().folder_open);
    let up_1 = event(&harness, PointerPhase::Up, 1, calculator);
    harness.app.pointer(&mut harness.ui, &up_1);
    harness.sync();
    assert_eq!(harness.launcher().running(), Some("Calculator"));
    let icons = harness.icons();
    let widgets = harness.app.widgets();
    assert!(
        icons
            .iter()
            .all(|&icon| !widgets.widget(icon).press.is_pressed())
    );
}

#[test]
fn the_pointer_can_move_over_a_closing_app() {
    let mut harness = Harness::new();
    harness.finish_closing = false;
    harness.tap_text("Calculator");
    harness.tap_text("‹ Home");
    assert!(harness.launcher().closing());
    let tile = tile_rect(harness.ui.viewport(), 0);
    let center = (tile.x + tile.width / 2.0, tile.y + tile.height / 2.0);
    harness.hover(PointerPhase::Move, center);
    harness.hover(PointerPhase::Leave, center);
    harness.end_closing();
    harness.apply();
    assert!(!harness.launcher().closing());
    assert_eq!(harness.find_text("Demo").len(), 1);
}

#[test]
fn an_app_opened_again_while_closing_stays_when_the_first_closing_ends() {
    let mut harness = Harness::new();
    harness.finish_closing = false;
    harness.tap_text("Calculator");
    harness.tap_text("‹ Home");
    assert!(harness.launcher().closing());
    let tile = tile_rect(harness.ui.viewport(), 0);
    harness.tap_at((tile.x + tile.width / 2.0, tile.y + tile.height / 2.0));
    assert_eq!(harness.launcher().running(), Some("Calculator"));
    // The timer of the first closing still fires, and is ignored.
    harness.app.app_mut().expire_timers();
    harness.app.tick(&mut harness.ui);
    harness.sync();
    assert_eq!(harness.launcher().running(), Some("Calculator"));
    assert_eq!(harness.find_text("7").len(), 1);
}

#[test]
fn a_running_app_follows_the_viewport_without_moving_the_copy_again() {
    let mut harness = Harness::new();
    harness.tap_text("Calculator");
    let (width, height) = harness.ui.viewport();
    harness.ui.set_viewport(width + 200.0, height + 100.0);
    harness.app.viewport_changed(&mut harness.ui);
    harness.apply();
    assert_eq!(harness.launcher().running(), Some("Calculator"));
    // The copy of the icon stays hidden, rather than growing again.
    assert!(harness.fills(ENTRIES[0].color, harness.now).is_empty());
    harness.now += 1000.0;
    // The app fills the new slot.
    let slot = slot_frame(harness.ui.viewport());
    let (x, y) = harness.find_text("7")[0];
    assert!(x < slot.x + slot.width && y > slot.y);
    harness.tap_text("‹ Home");
    assert!(harness.find_text("=").is_empty());
    assert_eq!(harness.find_text("\u{f7}").len(), 1);
}

#[test]
fn the_folder_opens_over_the_home_screen_and_closes_when_tapped_outside() {
    let mut harness = Harness::new();
    let viewport = harness.ui.viewport();
    harness.open_folder();
    // Its name is above the panel, and its apps' icons are inside.
    let panel = folder_panel(viewport);
    assert_eq!(
        harness.find_text("Demo").len(),
        2,
        "the icon's and the folder's"
    );
    for name in ["Cards", "Controls", "List"] {
        let found = harness.find_text(name);
        assert_eq!(found.len(), 1, "{name}");
        let (x, y) = found[0];
        assert!((panel.x..panel.x + panel.width).contains(&x), "{name}");
        assert!((panel.y..panel.y + panel.height).contains(&y), "{name}");
    }
    // The icons under it cannot be pressed: a tap there closes the folder
    // instead, but a tap on the panel between its icons does nothing.
    harness.tap_at((panel.x + 4.0, panel.y + 4.0));
    assert!(harness.launcher().folder_open);
    harness.tap_text("Calculator");
    assert!(!harness.launcher().folder_open);
    assert_eq!(harness.launcher().running(), None);
    assert!(harness.find_text("Cards").is_empty());
    harness.tap_text("Calculator");
    assert_eq!(harness.launcher().running(), Some("Calculator"));
}

#[test]
fn an_app_in_the_folder_grows_out_of_its_icon_there_and_home_returns_to_the_folder() {
    let mut harness = Harness::new();
    harness.open_folder();
    let tile = tile_rect(harness.ui.viewport(), 1);
    assert_eq!(tile, folder_tile_rect(harness.ui.viewport(), 0));
    let start = harness.now;
    harness.press(harness.find_text("3D")[0]);
    harness.apply();
    assert_eq!(harness.launcher().running(), Some("Cards"));
    // The copy of the icon starts on the icon in the folder.
    let fills = harness.fills(ENTRIES[1].color, start);
    assert!(fills.iter().any(|&fill| close_to(fill, tile)), "{fills:?}");
    harness.now += 1000.0;
    // The folder is hidden while the app runs, and is there again after.
    assert!(harness.find_text("Demo").is_empty());
    harness.tap_text("‹ Home");
    assert!(harness.launcher().folder_open);
    assert_eq!(harness.find_text("Cards").len(), 1);
}

#[test]
fn the_folders_panel_fits_a_narrow_screen() {
    assert_eq!(folder_columns(1000.0), 3);
    assert_eq!(folder_columns(300.0), 1);
    for viewport in [(1000.0, 700.0), (300.0, 600.0)] {
        let panel = folder_panel(viewport);
        assert!(panel.x >= 0.0 && panel.x + panel.width <= viewport.0);
        let last = folder_tile_rect(viewport, FOLDER_APPS.len() - 1);
        assert!(last.x + last.width <= panel.x + panel.width);
        assert!(last.y + last.height <= panel.y + panel.height);
    }
}
