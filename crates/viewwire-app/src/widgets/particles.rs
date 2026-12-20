//! Glowing particles that drift and breathe, for a background.
//!
//! Each particle is two layers: the outer one drifts back and forth, and the
//! inner one, a radial gradient blended additively, breathes by growing,
//! shrinking, and fading. Both animations repeat forever on the viewer, with
//! periods and delays that differ from particle to particle, so the app sends
//! nothing after setting them up, and the motion never visibly repeats.

use crate::{
    BlendMode, Color, Gradient, LayerId, Props, Transform, Transition, Ui, brighter, easing, rect,
    rgba,
};

/// Diameter of a particle's bright core, in logical pixels.
const CORE_SIZE: (f32, f32) = (6.0, 16.0);
/// How much brighter than SDR white the center of a glow is. HDR displays
/// show it; SDR displays clip it to white.
const CORE_INTENSITY: f32 = 3.0;
/// How much larger the halo is than the core.
const HALO_SCALE: f32 = 8.0;
/// A breath, from bright to dim, in milliseconds.
const BREATH_MS: (f32, f32) = (1600.0, 4000.0);
/// How small and faint a particle gets at the bottom of a breath.
const DIM_SCALE: f32 = 0.3;
const DIM_OPACITY: (f32, f32) = (0.05, 0.2);
/// How far a particle drifts, and how long it takes, in milliseconds.
const DRIFT: f32 = 120.0;
const DRIFT_MS: (f32, f32) = (6000.0, 12000.0);

/// A pseudo-random sequence (xorshift), so the particles are the same every
/// time without a dependency.
struct Random(u32);

impl Random {
    fn next(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x >> 8) as f32 / (1 << 24) as f32
    }

    fn between(&mut self, (low, high): (f32, f32)) -> f32 {
        low + (high - low) * self.next()
    }
}

struct Particle {
    /// Drifts; holds the glow.
    drift: LayerId,
    /// Where the particle rests, as a fraction of the area.
    place: (f32, f32),
    size: f32,
    /// Where it drifts to, relative to where it rests.
    offset: (f32, f32),
    drift_ms: u32,
}

/// A layer full of particles.
pub struct Particles {
    layer: LayerId,
    particles: Vec<Particle>,
}

impl Particles {
    /// Creates `count` particles in a new layer, which the caller places in
    /// its tree and sizes with [`Particles::layout`]. Their halos take the
    /// colors of `palette` in turn; `seed` picks their sizes, places, and
    /// timing, the same every time for the same seed.
    ///
    /// # Panics
    ///
    /// If `palette` is empty.
    pub fn new(ui: &mut Ui, count: usize, palette: &[Color], seed: u32) -> Particles {
        assert!(!palette.is_empty(), "particles need at least one color");
        let mut random = Random(seed.max(1));
        let layer = ui.create_layer(Props::new());
        let mut particles = Vec::with_capacity(count);
        for index in 0..count {
            let size = random.between(CORE_SIZE) * HALO_SCALE;
            let color = palette[index % palette.len()];
            let tint = |alpha| rgba(color.red, color.green, color.blue, alpha);
            // A white-hot core, the particle's color around it, and a halo
            // that fades out; added to what is beneath, as light is.
            let glow = ui.create_layer(
                Props::new()
                    .frame(rect(0.0, 0.0, size, size))
                    .background_gradient(
                        Gradient::radial([0.5, 0.5], [0.5, 0.5])
                            .stop(0.0, brighter(rgba(1.0, 1.0, 1.0, 0.9), CORE_INTENSITY))
                            .stop(0.12, tint(0.8))
                            .stop(0.35, tint(0.22))
                            .stop(1.0, tint(0.0)),
                    )
                    .blend_mode(BlendMode::Add),
            );
            let breath = Transition::new(random.between(BREATH_MS) as u32, easing::EASE_IN_OUT)
                .delay(random.between((0.0, BREATH_MS.1)) as u32)
                .forever()
                .autoreverse();
            ui.animate(
                glow,
                Props::new()
                    .transform(Transform::new().scale(DIM_SCALE, DIM_SCALE))
                    .opacity(random.between(DIM_OPACITY)),
                breath,
            );
            let drift = ui.create_layer(Props::new());
            ui.set_children(drift, &[glow]);
            let angle = random.next() * std::f32::consts::TAU;
            particles.push(Particle {
                drift,
                place: (random.next(), random.next()),
                size,
                offset: (DRIFT * angle.cos(), DRIFT * angle.sin()),
                drift_ms: random.between(DRIFT_MS) as u32,
            });
        }
        let drifts: Vec<LayerId> = particles.iter().map(|particle| particle.drift).collect();
        ui.set_children(layer, &drifts);
        Particles { layer, particles }
    }

    pub fn layer(&self) -> LayerId {
        self.layer
    }

    /// Spreads the particles over an area `width` by `height`, and starts
    /// them drifting from there.
    pub fn layout(&self, ui: &mut Ui, width: f32, height: f32) {
        ui.set(
            self.layer,
            Props::new().frame(rect(0.0, 0.0, width, height)),
        );
        for particle in &self.particles {
            let x = particle.place.0 * width - particle.size / 2.0;
            let y = particle.place.1 * height - particle.size / 2.0;
            let size = particle.size;
            ui.set(particle.drift, Props::new().frame(rect(x, y, size, size)));
            let (dx, dy) = particle.offset;
            ui.animate(
                particle.drift,
                Props::new().frame(rect(x + dx, y + dy, size, size)),
                Transition::new(particle.drift_ms, easing::EASE_IN_OUT)
                    .forever()
                    .autoreverse(),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use viewwire_viewer::{DrawCommand, Scene};

    use super::*;
    use crate::hex;

    const PALETTE: [Color; 2] = [hex(0x7fb2ff), hex(0xffc56b)];

    #[test]
    fn particles_glow_and_keep_moving() {
        let mut ui = Ui::new();
        let particles = Particles::new(&mut ui, 12, &PALETTE, 7);
        ui.set_root(particles.layer());
        particles.layout(&mut ui, 800.0, 600.0);
        let mut scene = Scene::new();
        scene.apply(&ui.take_transaction().unwrap(), 0.0).unwrap();

        let glows = |now| {
            let mut out = Vec::new();
            let animating = scene.draw(now, &mut out);
            let glows: Vec<(f32, f32)> = out
                .into_iter()
                .filter_map(|command| match command {
                    DrawCommand::Gradient { quad, blend, .. } => {
                        assert_eq!(blend, viewwire_viewer::BlendMode::Add);
                        let [x, y, _, w] = quad.transform.project(0.0, 0.0);
                        Some((x / w, y / w))
                    }
                    _ => None,
                })
                .collect();
            (animating, glows)
        };
        let (animating, start) = glows(0.0);
        assert!(animating);
        assert_eq!(start.len(), 12);
        // An hour later they are still moving, and not all in step.
        let (animating, later) = glows(3_600_000.0);
        assert!(animating);
        assert!(start.iter().zip(&later).any(|(a, b)| a != b));
    }

    #[test]
    fn the_same_seed_gives_the_same_particles() {
        let places = |seed| {
            let mut ui = Ui::new();
            let particles = Particles::new(&mut ui, 5, &PALETTE, seed);
            particles
                .particles
                .iter()
                .map(|particle| particle.place)
                .collect::<Vec<_>>()
        };
        assert_eq!(places(3), places(3));
        assert_ne!(places(3), places(4));
        assert!(
            places(3)
                .iter()
                .all(|&(x, y)| (0.0..1.0).contains(&x) && (0.0..1.0).contains(&y))
        );
    }
}
