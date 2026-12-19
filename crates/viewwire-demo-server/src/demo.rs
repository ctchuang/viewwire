//! An animation demo that exercises the layer tree, nested opacity, and
//! animations of frame, opacity, and color with easing. Driven by a timer;
//! it ignores input.

use std::time::Duration;

use viewwire_app::{App, Color, LayerId, Props, Rect, Transition, Ui, easing, rect};

const STAGE_WIDTH: f32 = 960.0;
const STAGE_HEIGHT: f32 = 600.0;
const TILE_COUNT: usize = 24;
/// Where the tiles move around, inside the stage.
const TILE_AREA: Rect = Rect {
    x: 480.0,
    y: 40.0,
    width: 440.0,
    height: 520.0,
};
const TILE_SIZE: f32 = 56.0;
const STEP_INTERVAL: Duration = Duration::from_millis(1600);

pub struct Demo {
    random: XorShift,
    step: u32,
    panel: Option<LayerId>,
    bars: Vec<LayerId>,
    tiles: Vec<LayerId>,
}

impl Demo {
    pub fn new(seed: u64) -> Self {
        Demo {
            random: XorShift(seed | 1),
            step: 0,
            panel: None,
            bars: Vec::new(),
            tiles: Vec::new(),
        }
    }

    fn random_tile_frame(&mut self) -> Rect {
        let x = TILE_AREA.x + self.random.next_f32() * (TILE_AREA.width - TILE_SIZE);
        let y = TILE_AREA.y + self.random.next_f32() * (TILE_AREA.height - TILE_SIZE);
        rect(x, y, TILE_SIZE, TILE_SIZE)
    }

    fn random_color(&mut self) -> Color {
        hsv(self.random.next_f32(), 0.65, 0.95, 1.0)
    }
}

fn bar_frame(index: usize, width: f32) -> Rect {
    rect(24.0, 40.0 + index as f32 * 60.0, width, 36.0)
}

impl App for Demo {
    fn start(&mut self, ui: &mut Ui) {
        self.bars = (0..3)
            .map(|i| {
                ui.create_layer(
                    Props::new()
                        .frame(bar_frame(i, 120.0 + 80.0 * i as f32))
                        .background_color(hsv(0.55 + 0.05 * i as f32, 0.6, 0.95, 1.0)),
                )
            })
            .collect();
        let panel = ui.create_layer(
            Props::new()
                .frame(rect(40.0, 40.0, 400.0, 240.0))
                .background_color(hsv(0.0, 0.0, 1.0, 0.08)),
        );
        ui.set_children(panel, &self.bars);
        self.panel = Some(panel);

        self.tiles = (0..TILE_COUNT)
            .map(|_| {
                let frame = self.random_tile_frame();
                let color = self.random_color();
                ui.create_layer(Props::new().frame(frame).background_color(color))
            })
            .collect();

        let root = ui.create_layer(
            Props::new()
                .frame(rect(0.0, 0.0, STAGE_WIDTH, STAGE_HEIGHT))
                .background_color(hsv(0.62, 0.25, 0.12, 1.0)),
        );
        let mut children = vec![panel];
        children.extend(&self.tiles);
        ui.set_children(root, &children);
        ui.set_root(root);
    }

    fn tick_interval(&self) -> Option<Duration> {
        Some(STEP_INTERVAL)
    }

    /// One message that starts many animations, which the viewer then runs
    /// on its own.
    fn tick(&mut self, ui: &mut Ui) {
        self.step += 1;

        for (i, tile) in self.tiles.clone().into_iter().enumerate() {
            let to = Props::new()
                .frame(self.random_tile_frame())
                .background_color(self.random_color());
            let transition = Transition::new(900, easing::EASE_IN_OUT).delay(i as u32 * 25);
            ui.animate(tile, to, transition);
        }

        // Fading the panel fades its bars with it, because opacity
        // multiplies down the tree.
        let opacity = if self.step.is_multiple_of(2) {
            1.0
        } else {
            0.35
        };
        if let Some(panel) = self.panel {
            ui.animate(
                panel,
                Props::new().opacity(opacity),
                Transition::new(1200, easing::EASE_IN_OUT),
            );
        }

        for (i, bar) in self.bars.clone().into_iter().enumerate() {
            let width = 80.0 + self.random.next_f32() * 280.0;
            let transition = Transition::new(700, easing::EASE_OUT_BACK).delay(i as u32 * 80);
            ui.animate(bar, Props::new().frame(bar_frame(i, width)), transition);
        }
    }
}

/// Converts hue, saturation, and value, each in 0..=1, to a color.
fn hsv(hue: f32, saturation: f32, value: f32, alpha: f32) -> Color {
    let h = hue.rem_euclid(1.0) * 6.0;
    let c = value * saturation;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = value - c;
    Color {
        red: r + m,
        green: g + m,
        blue: b + m,
        alpha,
    }
}

/// A tiny deterministic random number generator, enough for a demo.
struct XorShift(u64);

impl XorShift {
    fn next_f32(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_are_in_range() {
        let mut demo = Demo::new(42);
        for _ in 0..1000 {
            let c = demo.random_color();
            for v in [c.red, c.green, c.blue, c.alpha] {
                assert!((0.0..=1.0).contains(&v), "{c:?}");
            }
        }
    }

    #[test]
    fn viewer_accepts_every_transaction() {
        let mut demo = Demo::new(7);
        let mut ui = Ui::new();
        let mut scene = viewwire_viewer::Scene::new();
        demo.start(&mut ui);
        scene.apply(&ui.take_transaction().unwrap(), 0.0).unwrap();
        for step in 1..50 {
            demo.tick(&mut ui);
            scene
                .apply(&ui.take_transaction().unwrap(), f64::from(step) * 1600.0)
                .unwrap();
        }
        let mut rects = Vec::new();
        scene.draw(100_000.0, &mut rects);
        // Root, panel, bars, and tiles.
        assert_eq!(rects.len(), 2 + 3 + TILE_COUNT);
    }
}
