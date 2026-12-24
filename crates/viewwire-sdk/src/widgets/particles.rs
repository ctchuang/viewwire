//! Glowing particles that drift and breathe, for a background: a widget.
//!
//! Each particle is two layers: the outer one drifts back and forth, and the
//! inner one, a radial gradient blended additively, breathes: it fades as it
//! grows and brightens as it shrinks, like a glow spreading its light. Both
//! animations repeat forever on the display, with periods and delays that
//! differ from particle to particle, so the app sends nothing after setting
//! them up, and the motion never visibly repeats.
//!
//! The particles can also burst: each grows a little, fades, and flies off
//! the area along a curve of its own, and later gathers back.

use super::{Constraints, LayoutCx, OneWidget, Size, Widget, WidgetMut, WidgetView};
use crate::{
    BlendMode, Color, Gradient, LayerId, Props, Rect, SceneProxy, Transform, Transition, brighter,
    easing, rect, rgba,
};

/// How long gathering back fades the particles in, unless a view says.
const DEFAULT_GATHER_MS: u32 = 400;
/// Diameter of a particle's bright core, in logical pixels.
const CORE_SIZE: (f32, f32) = (6.0, 16.0);
/// How much brighter than SDR white the center of a glow is. HDR screens
/// show it; SDR screens clip it to white.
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

/// A widget full of particles, spread over its area. Like an image, it
/// fills the space it is given unless its sizing says otherwise.
///
/// The particles are decoration: presses pass through them, and through the
/// widget, to what lies beneath.
///
/// As a view, [`Particles::scattered`] says whether they are flown off:
/// they burst when it becomes true, and gather back when it becomes false.
pub struct Particles {
    count: usize,
    palette: Vec<Color>,
    seed: u32,
    /// Whether the particles are flown off, as the view describes them.
    scattered: bool,
    /// How long gathering back fades them in.
    gather_ms: u32,
    /// Made when the widget is mounted.
    particles: Vec<Particle>,
    /// The size of the area, from the last layout.
    area: (f32, f32),
}

impl Particle {
    /// Starts breathing from the bright end, small and opaque.
    fn breathe(&self, ui: &mut SceneProxy) {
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
    /// `count` particles, whose halos take the colors of `palette` in turn;
    /// `seed` picks their sizes, places, and timing, the same every time for
    /// the same seed.
    ///
    /// # Panics
    ///
    /// If `palette` is empty.
    pub fn new(count: usize, palette: &[Color], seed: u32) -> Particles {
        assert!(!palette.is_empty(), "particles need at least one color");
        Particles {
            count,
            palette: palette.to_vec(),
            seed,
            scattered: false,
            gather_ms: DEFAULT_GATHER_MS,
            particles: Vec::new(),
            area: (0.0, 0.0),
        }
    }

    /// Whether the particles are flown off: as a view, they burst when this
    /// becomes true and gather back when it becomes false. A widget made
    /// scattered starts hidden.
    pub fn scattered(mut self, scattered: bool) -> Particles {
        self.scattered = scattered;
        self
    }

    /// How long gathering back fades the particles in.
    pub fn gather_ms(mut self, gather_ms: u32) -> Particles {
        self.gather_ms = gather_ms;
        self
    }

    /// Makes the particles' layers under `layer`.
    fn create(&mut self, ui: &mut SceneProxy, layer: LayerId) {
        let mut random = Random(self.seed.max(1));
        let palette = &self.palette;
        let mut particles = Vec::with_capacity(self.count);
        for index in 0..self.count {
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
                    .blend_mode(BlendMode::Add)
                    .pointer_transparent(true),
            );
            let breath = Transition::new(random.between(BREATH_MS) as u32, easing::EASE_IN_OUT)
                .delay(random.between((0.0, BREATH_MS.1)) as u32)
                .forever()
                .autoreverse();
            let dim_opacity = random.between(DIM_OPACITY);
            let drift = ui.create_layer(Props::new().pointer_transparent(true));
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
        ui.set(layer, Props::new().pointer_transparent(true));
        ui.set_children(layer, &drifts);
        self.particles = particles;
    }

    /// Where `particle` rests in the area.
    fn rest(&self, particle: &Particle) -> Rect {
        let (width, height) = self.area;
        let size = particle.size;
        rect(
            particle.place.0 * width - size / 2.0,
            particle.place.1 * height - size / 2.0,
            size,
            size,
        )
    }

    /// Puts `particle` where it rests and starts it drifting from there.
    fn drift(&self, ui: &mut SceneProxy, particle: &Particle) {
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
    fn burst(&self, ui: &mut SceneProxy, layer: LayerId) {
        let (width, height) = self.area;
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
            layer,
            Props::new().opacity(0.0),
            Transition::new(1, easing::LINEAR).delay(BURST_MS.1 as u32 + 10),
        );
    }

    /// Brings the particles back to where they drift, breathing, and fades
    /// them in over `fade_ms`.
    fn gather(&self, ui: &mut SceneProxy, layer: LayerId, fade_ms: u32) {
        for particle in &self.particles {
            ui.set(particle.drift, Props::new().transform(Transform::IDENTITY));
            self.drift(ui, particle);
            particle.breathe(ui);
        }
        ui.animate_from(
            layer,
            Props::new().opacity(0.0),
            Props::new().opacity(1.0),
            Transition::new(fade_ms, easing::EASE_OUT),
        );
    }
}

impl<M: 'static> Widget<M> for Particles {
    fn mount(&mut self, ui: &mut SceneProxy, layer: LayerId) {
        self.create(ui, layer);
        if self.scattered {
            ui.set(layer, Props::new().opacity(0.0));
        }
    }

    fn measure(&mut self, _cx: &mut LayoutCx<'_, M>, constraints: Constraints) -> Size {
        let bounded = |max: f32| if max.is_finite() { max } else { 0.0 };
        Size::new(
            bounded(constraints.max.width),
            bounded(constraints.max.height),
        )
    }

    /// Spreads the particles over the area and starts them drifting from
    /// there.
    fn place(&mut self, cx: &mut LayoutCx<'_, M>, size: Size) {
        self.area = (size.width, size.height);
        for particle in &self.particles {
            self.drift(cx.ui(), particle);
        }
    }
}

impl OneWidget for Particles {}

impl<M: 'static> WidgetView<M> for Particles {
    type Widget = Particles;

    fn make_widget(&self) -> Particles {
        Particles::new(self.count, &self.palette, self.seed)
            .scattered(self.scattered)
            .gather_ms(self.gather_ms)
    }

    fn reconcile_widget(&self, previous: &Self, widget: &mut WidgetMut<'_, Particles, M>) {
        if self.scattered != previous.scattered {
            widget.widget().scattered = self.scattered;
            if self.scattered {
                widget.burst();
            } else {
                widget.gather(self.gather_ms);
            }
        }
    }
}

impl<M: 'static> WidgetMut<'_, Particles, M> {
    /// Sends every particle flying off the area, growing a little and
    /// fading; the widget is then hidden, so it costs nothing.
    pub fn burst(&mut self) {
        let layer = self.layer();
        let (particles, ui) = self.widget_and_ui();
        particles.burst(ui, layer);
    }

    /// Brings the particles back to where they drift, breathing, and fades
    /// them in over `fade_ms`.
    pub fn gather(&mut self, fade_ms: u32) {
        let layer = self.layer();
        let (particles, ui) = self.widget_and_ui();
        particles.gather(ui, layer, fade_ms);
    }
}

#[cfg(test)]
mod tests {
    use viewwire_display::{DrawCommand, Scene};

    use super::*;
    use crate::hex;
    use crate::widgets::{WidgetRef, Widgets};

    const PALETTE: [Color; 2] = [hex(0x7fb2ff), hex(0xffc56b)];

    struct Harness {
        ui: SceneProxy,
        widgets: Widgets<()>,
        particles: WidgetRef<Particles>,
        scene: Scene,
    }

    /// `count` particles filling the default viewport, on a display.
    fn harness(count: usize, seed: u32) -> Harness {
        let mut ui = SceneProxy::new();
        let mut widgets = Widgets::new();
        let particles = widgets.add(&mut ui, Particles::new(count, &PALETTE, seed));
        widgets.set_root(&mut ui, particles);
        widgets.layout(&mut ui);
        let mut scene = Scene::new();
        scene.apply(&ui.take_transaction().unwrap(), 0.0).unwrap();
        Harness {
            ui,
            widgets,
            particles,
            scene,
        }
    }

    impl Harness {
        fn particles(&self) -> &Particles {
            self.widgets.widget(self.particles)
        }

        fn apply(&mut self, now: f64) {
            self.scene
                .apply(&self.ui.take_transaction().unwrap(), now)
                .unwrap();
        }
    }

    #[test]
    fn particles_glow_and_keep_moving() {
        let harness = harness(12, 7);
        let glows = |now| {
            let mut out = Vec::new();
            let animating = harness.scene.draw(now, &mut out);
            let glows: Vec<(f32, f32)> = out
                .into_iter()
                .filter_map(|command| match command {
                    DrawCommand::Gradient { quad, blend, .. } => {
                        assert_eq!(blend, viewwire_display::BlendMode::Add);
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
        // Presses pass through them.
        let (x, y) = start[0];
        assert_eq!(harness.scene.hit_test(x + 1.0, y + 1.0, 0.0), None);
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

    #[test]
    fn a_breath_fades_as_it_grows() {
        let harness = harness(1, 7);
        let breath = harness.particles().particles[0].breath;
        let start = f64::from(breath.delay_ms);
        let (small, bright) = glows(&harness.scene, start)[0];
        let (large, faint) = glows(&harness.scene, start + f64::from(breath.duration_ms))[0];
        assert!(large > 3.0 * small, "{small} {large}");
        assert!(faint < bright / 4.0, "{bright} {faint}");
    }

    #[test]
    fn particles_burst_away_and_gather_back() {
        let mut harness = harness(12, 7);
        let before = glows(&harness.scene, 0.0);
        harness
            .widgets
            .get(&mut harness.ui, harness.particles)
            .burst();
        harness.apply(0.0);
        // On the way, each is fainter than it was, never brighter.
        let halfway = glows(&harness.scene, f64::from(BURST_MS.0) / 2.0);
        assert_eq!(halfway.len(), 12);
        for ((_, was), (_, is)) in before.iter().zip(&halfway) {
            assert!(is < was, "{was} -> {is}");
        }
        // Then they are gone, and nothing animates.
        let after = f64::from(BURST_MS.1) + 20.0;
        assert!(glows(&harness.scene, after).is_empty());
        assert!(!harness.scene.draw(after, &mut Vec::new()));

        harness
            .widgets
            .get(&mut harness.ui, harness.particles)
            .gather(300);
        harness.apply(after);
        let back = glows(&harness.scene, after + 300.0);
        assert_eq!(back.len(), 12);
        assert!(
            harness.scene.draw(after + 300.0, &mut Vec::new()),
            "breathing again"
        );
    }

    #[test]
    fn the_same_seed_gives_the_same_particles() {
        let places = |seed| {
            harness(5, seed)
                .particles()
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

    /// Particles that are scattered while the app says so.
    struct Scatter(bool);

    impl crate::App for Scatter {
        type Message = ();

        fn update(&mut self, (): (), _: &mut crate::widgets::Commands<()>) {}

        fn view(&self) -> impl crate::widgets::View<()> + use<> {
            use crate::widgets::{Sizing, ViewExt};
            Particles::new(8, &PALETTE, 3)
                .scattered(self.0)
                .gather_ms(100)
                .sizing(Sizing::FILL)
        }
    }

    #[test]
    fn a_view_bursts_and_gathers_its_particles() {
        use crate::SceneGraphApp;
        use crate::widgets::{ImperativeAdapter, ViewAdapter};
        let mut ui = SceneProxy::new();
        let mut scene = Scene::new();
        let mut app = ImperativeAdapter::new(ViewAdapter::new(Scatter(false)));
        app.start(&mut ui);
        scene.apply(&ui.take_transaction().unwrap(), 0.0).unwrap();
        let shown = |scene: &Scene, now| glows(scene, now).len();
        assert_eq!(shown(&scene, 0.0), 8);

        app.app_mut().app_mut().0 = true;
        app.tick(&mut ui);
        scene.apply(&ui.take_transaction().unwrap(), 0.0).unwrap();
        let after_burst = BURST_MS.1 + 100.0;
        assert_eq!(shown(&scene, after_burst.into()), 0);

        app.app_mut().app_mut().0 = false;
        app.tick(&mut ui);
        scene
            .apply(&ui.take_transaction().unwrap(), after_burst.into())
            .unwrap();
        assert_eq!(shown(&scene, f64::from(after_burst) + 200.0), 8);
    }
}
