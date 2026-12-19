//! A small demo app that exercises the whole protocol: a layer tree, nested
//! opacity, and animations of frame, opacity, and color with easing.

use viewwire_protocol::v1::{
    Animate, Color, CubicBezier, LayerList, LayerProperties, Operation, Rect, SetLayer, SetRoot,
    Transaction, operation::Kind,
};

const ROOT: u32 = 1;
const PANEL: u32 = 2;
const BARS: [u32; 3] = [10, 11, 12];
const TILES: std::ops::Range<u32> = 100..124;

const STAGE_WIDTH: f32 = 960.0;
const STAGE_HEIGHT: f32 = 600.0;
/// Where the tiles move around, inside the root.
const TILE_AREA: Rect = Rect {
    x: 480.0,
    y: 40.0,
    width: 440.0,
    height: 520.0,
};
const TILE_SIZE: f32 = 56.0;

pub struct Demo {
    random: XorShift,
    step: u32,
}

impl Demo {
    pub fn new(seed: u64) -> Self {
        Demo {
            random: XorShift(seed | 1),
            step: 0,
        }
    }

    /// The transaction that builds the scene.
    pub fn initial(&mut self) -> Transaction {
        let mut operations = Vec::new();

        for (i, &id) in BARS.iter().enumerate() {
            let y = 40.0 + i as f32 * 60.0;
            operations.push(set_layer(
                id,
                rect(24.0, y, 120.0 + 80.0 * i as f32, 36.0),
                hsv(0.55 + 0.05 * i as f32, 0.6, 0.95, 1.0),
                None,
            ));
        }
        operations.push(set_layer(
            PANEL,
            rect(40.0, 40.0, 400.0, 240.0),
            hsv(0.0, 0.0, 1.0, 0.08),
            Some(BARS.to_vec()),
        ));

        for id in TILES {
            let frame = self.random_tile_frame();
            let color = self.random_color();
            operations.push(set_layer(id, frame, color, None));
        }

        let mut children = vec![PANEL];
        children.extend(TILES);
        operations.push(set_layer(
            ROOT,
            rect(0.0, 0.0, STAGE_WIDTH, STAGE_HEIGHT),
            hsv(0.62, 0.25, 0.12, 1.0),
            Some(children),
        ));
        operations.push(Operation {
            kind: Some(Kind::SetRoot(SetRoot { id: ROOT })),
        });

        Transaction { operations }
    }

    /// The transaction for the next step of the demo: one message that
    /// starts many animations, which the viewer then runs on its own.
    pub fn step(&mut self) -> Transaction {
        self.step += 1;
        let ease_in_out = CubicBezier {
            x1: 0.42,
            y1: 0.0,
            x2: 0.58,
            y2: 1.0,
        };
        let ease_out_back = CubicBezier {
            x1: 0.34,
            y1: 1.56,
            x2: 0.64,
            y2: 1.0,
        };
        let mut operations = Vec::new();

        for (i, id) in TILES.enumerate() {
            let to = LayerProperties {
                frame: Some(self.random_tile_frame()),
                opacity: None,
                background_color: Some(self.random_color()),
            };
            operations.push(animate(id, to, 900, i as u32 * 25, ease_in_out));
        }

        // Fading the panel fades its bars with it, because opacity
        // multiplies down the tree.
        let panel_opacity = if self.step.is_multiple_of(2) {
            1.0
        } else {
            0.35
        };
        let to = LayerProperties {
            opacity: Some(panel_opacity),
            ..Default::default()
        };
        operations.push(animate(PANEL, to, 1200, 0, ease_in_out));

        for (i, &id) in BARS.iter().enumerate() {
            let width = 80.0 + self.random.next_f32() * 280.0;
            let y = 40.0 + i as f32 * 60.0;
            let to = LayerProperties {
                frame: Some(rect(24.0, y, width, 36.0)),
                ..Default::default()
            };
            operations.push(animate(id, to, 700, i as u32 * 80, ease_out_back));
        }

        Transaction { operations }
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

fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

fn set_layer(id: u32, frame: Rect, color: Color, children: Option<Vec<u32>>) -> Operation {
    Operation {
        kind: Some(Kind::SetLayer(SetLayer {
            id,
            properties: Some(LayerProperties {
                frame: Some(frame),
                opacity: None,
                background_color: Some(color),
            }),
            children: children.map(|ids| LayerList { ids }),
        })),
    }
}

fn animate(
    layer_id: u32,
    to: LayerProperties,
    duration_ms: u32,
    delay_ms: u32,
    easing: CubicBezier,
) -> Operation {
    Operation {
        kind: Some(Kind::Animate(Animate {
            layer_id,
            to: Some(to),
            from: None,
            duration_ms,
            delay_ms,
            easing: Some(easing),
        })),
    }
}

/// Converts hue, saturation, and value, each in 0..=1, to a color.
fn hsv(hue: f32, saturation: f32, value: f32, alpha: f32) -> Color {
    let h = (hue.rem_euclid(1.0)) * 6.0;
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
        let mut scene = viewwire_viewer::Scene::new();
        scene.apply(&demo.initial(), 0.0).unwrap();
        for step in 1..50 {
            scene.apply(&demo.step(), f64::from(step) * 1600.0).unwrap();
        }
        let mut rects = Vec::new();
        scene.draw(100_000.0, &mut rects);
        // Root, panel, bars, and tiles.
        assert_eq!(rects.len(), 2 + BARS.len() + TILES.len());
    }
}
