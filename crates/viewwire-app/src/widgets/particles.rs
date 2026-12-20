//! Glowing particles that drift and breathe, for a background.
//!
//! Each particle is two layers: the outer one drifts back and forth, and the
//! inner one, a radial gradient blended additively, breathes: it fades as it
//! grows and brightens as it shrinks, like a glow spreading its light. Both
//! animations repeat forever on the viewer, with periods and delays that
//! differ from particle to particle, so the app sends nothing after setting
//! them up, and the motion never visibly repeats.
//!
//! The particles can also burst: each grows a little, fades, and flies off
//! the area along a curve of its own, and later gathers back.

use std::cell::Cell;

use crate::{
    BlendMode, Color, Gradient, LayerId, Props, Rect, Transform, Transition, Ui, brighter, easing,
    rect, rgba,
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
/// How small a particle is at the bright end of a breath; at the faint end
/// it has its full size.
const BRIGHT_SCALE: f32 = 0.3;
/// How faint a particle gets at the large end of a breath.
const DIM_OPACITY: (f32, f32) = (0.05, 0.2);
/// How far a particle drifts, and how long it takes, in milliseconds.
const DRIFT: f32 = 120.0;
const DRIFT_MS: (f32, f32) = (6000.0, 12000.0);
/// How long a burst takes each particle to leave the area, in milliseconds.
pub const BURST_MS: (f32, f32) = (450.0, 750.0);
/// How much larger a particle grows as it bursts away, relative to its size
/// in its breath at the time.
const BURST_SCALE: f32 = 1.3;
/// How far a particle's path bends sideways, as a fraction of the distance
/// it flies, at most.
const BURST_BEND: f32 = 0.5;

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
    /// Breathes.
    glow: LayerId,
    breath: Transition,
    dim_opacity: f32,
    /// How long it takes to burst away, and how far its path bends, as a
    /// fraction of the distance, to the left if negative.
    burst_ms: u32,
    bend: f32,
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
    /// The size of the area, from the last layout.
    area: Cell<(f32, f32)>,
}

impl Particle {
    /// Starts breathing from the bright end, small and opaque.
    fn breathe(&self, ui: &mut Ui) {
        ui.set(
            self.glow,
            Props::new()
                .transform(Transform::new().scale(BRIGHT_SCALE, BRIGHT_SCALE))
                .opacity(1.0),
        );
        ui.animate(
            self.glow,
            Props::new()
                .transform(Transform::IDENTITY)
                .opacity(self.dim_opacity),
            self.breath,
        );
    }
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
            let dim_opacity = random.between(DIM_OPACITY);
            let drift = ui.create_layer(Props::new());
            ui.set_children(drift, &[glow]);
            let angle = random.next() * std::f32::consts::TAU;
            let particle = Particle {
                drift,
                glow,
                breath,
                dim_opacity,
                burst_ms: random.between(BURST_MS) as u32,
                bend: random.between((-BURST_BEND, BURST_BEND)),
                place: (random.next(), random.next()),
                size,
                offset: (DRIFT * angle.cos(), DRIFT * angle.sin()),
                drift_ms: random.between(DRIFT_MS) as u32,
            };
            particle.breathe(ui);
            particles.push(particle);
        }
        let drifts: Vec<LayerId> = particles.iter().map(|particle| particle.drift).collect();
        ui.set_children(layer, &drifts);
        Particles {
            layer,
            particles,
            area: Cell::new((0.0, 0.0)),
        }
    }

    pub fn layer(&self) -> LayerId {
        self.layer
    }

    /// Spreads the particles over an area `width` by `height`, and starts
    /// them drifting from there.
    pub fn layout(&self, ui: &mut Ui, width: f32, height: f32) {
        self.area.set((width, height));
        ui.set(
            self.layer,
            Props::new().frame(rect(0.0, 0.0, width, height)),
        );
        for particle in &self.particles {
            self.drift(ui, particle);
        }
    }

    /// Where `particle` rests in the area.
    fn rest(&self, particle: &Particle) -> Rect {
        let (width, height) = self.area.get();
        let size = particle.size;
        rect(
            particle.place.0 * width - size / 2.0,
            particle.place.1 * height - size / 2.0,
            size,
            size,
        )
    }

    /// Puts `particle` where it rests and starts it drifting from there.
    fn drift(&self, ui: &mut Ui, particle: &Particle) {
        let rest = self.rest(particle);
        ui.set(particle.drift, Props::new().frame(rest));
        let (dx, dy) = particle.offset;
        ui.animate(
            particle.drift,
            Props::new().frame(rect(rest.x + dx, rest.y + dy, rest.width, rest.height)),
            Transition::new(particle.drift_ms, easing::EASE_IN_OUT)
                .forever()
                .autoreverse(),
        );
    }
}

impl Particles {
    /// Sends every particle flying off the area, away from its center: each
    /// grows a little and fades as it goes, and its path bends to one side,
    /// because it speeds up along the way out while its sideways drift slows
    /// down. Every particle is gone after the longest of [`BURST_MS`], and
    /// the layer is then hidden, so it costs nothing.
    ///
    /// The glow keeps breathing; growing on the layer that holds it scales
    /// it from whatever size its breath has reached, and only its opacity
    /// changes, so a particle never flares up.
    pub fn burst(&self, ui: &mut Ui) {
        let (width, height) = self.area.get();
        // Far enough to leave the area from anywhere in it.
        let distance = width.hypot(height);
        for particle in &self.particles {
            let (x, y) = (particle.place.0 - 0.5, particle.place.1 - 0.5);
            let length = x.hypot(y);
            let (dx, dy) = if length > 1e-3 {
                (x / length, y / length)
            } else {
                (1.0, 0.0)
            };
            let duration = particle.burst_ms;
            // Out along the line from the center, speeding up, and a little
            // larger.
            ui.animate(
                particle.drift,
                Props::new().transform(
                    Transform::new()
                        .translate(dx * distance, dy * distance, 0.0)
                        .scale(BURST_SCALE, BURST_SCALE),
                ),
                Transition::new(duration, easing::EASE_IN),
            );
            // Sideways from where it rests, slowing down.
            let side = particle.bend * distance;
            let rest = self.rest(particle);
            ui.animate(
                particle.drift,
                Props::new().frame(rect(
                    rest.x - dy * side,
                    rest.y + dx * side,
                    rest.width,
                    rest.height,
                )),
                Transition::new(duration, easing::EASE_OUT),
            );
            // Fading fast at first.
            ui.animate(
                particle.glow,
                Props::new().opacity(0.0),
                Transition::new(duration, easing::EASE_OUT),
            );
        }
        ui.animate(
            self.layer,
            Props::new().opacity(0.0),
            Transition::new(1, easing::LINEAR).delay(BURST_MS.1 as u32 + 10),
        );
    }

    /// Brings the particles back to where they drift, breathing, and fades
    /// them in over `fade_ms`.
    pub fn gather(&self, ui: &mut Ui, fade_ms: u32) {
        for particle in &self.particles {
            ui.set(particle.drift, Props::new().transform(Transform::IDENTITY));
            self.drift(ui, particle);
            particle.breathe(ui);
        }
        ui.animate_from(
            self.layer,
            Props::new().opacity(0.0),
            Props::new().opacity(1.0),
            Transition::new(fade_ms, easing::EASE_OUT),
        );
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

    /// The size and opacity of each glow drawn at `now`, from its quad's
    /// width and its core's alpha.
    fn glows(scene: &Scene, now: f64) -> Vec<(f32, f32)> {
        let mut out = Vec::new();
        scene.draw(now, &mut out);
        out.into_iter()
            .filter_map(|command| match command {
                DrawCommand::Gradient { quad, gradient, .. } => {
                    let left = quad.transform.project(0.0, 0.0);
                    let right = quad.transform.project(quad.width, 0.0);
                    let width = right[0] / right[3] - left[0] / left[3];
                    Some((width, gradient.stops()[0].color.alpha))
                }
                _ => None,
            })
            .collect()
    }

    fn scene_with(ui: &mut Ui, particles: &Particles) -> Scene {
        ui.set_root(particles.layer());
        particles.layout(ui, 800.0, 600.0);
        let mut scene = Scene::new();
        scene.apply(&ui.take_transaction().unwrap(), 0.0).unwrap();
        scene
    }

    #[test]
    fn a_breath_fades_as_it_grows() {
        let mut ui = Ui::new();
        let particles = Particles::new(&mut ui, 1, &PALETTE, 7);
        let scene = scene_with(&mut ui, &particles);
        let breath = particles.particles[0].breath;
        let start = f64::from(breath.delay_ms);
        let (small, bright) = glows(&scene, start)[0];
        let (large, faint) = glows(&scene, start + f64::from(breath.duration_ms))[0];
        assert!(large > 3.0 * small, "{small} {large}");
        assert!(faint < bright / 4.0, "{bright} {faint}");
    }

    #[test]
    fn particles_burst_away_and_gather_back() {
        let mut ui = Ui::new();
        let particles = Particles::new(&mut ui, 12, &PALETTE, 7);
        let mut scene = scene_with(&mut ui, &particles);
        let before = glows(&scene, 0.0);
        particles.burst(&mut ui);
        scene.apply(&ui.take_transaction().unwrap(), 0.0).unwrap();
        // On the way, each is fainter than it was, never brighter.
        let halfway = glows(&scene, f64::from(BURST_MS.0) / 2.0);
        assert_eq!(halfway.len(), 12);
        for ((_, was), (_, is)) in before.iter().zip(&halfway) {
            assert!(is < was, "{was} -> {is}");
        }
        // Then they are gone, and nothing animates.
        let after = f64::from(BURST_MS.1) + 20.0;
        assert!(glows(&scene, after).is_empty());
        assert!(!scene.draw(after, &mut Vec::new()));

        particles.gather(&mut ui, 300);
        scene.apply(&ui.take_transaction().unwrap(), after).unwrap();
        let back = glows(&scene, after + 300.0);
        assert_eq!(back.len(), 12);
        assert!(
            scene.draw(after + 300.0, &mut Vec::new()),
            "breathing again"
        );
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
