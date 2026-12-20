//! The glass over each icon: its tile of layers, the band of light that
//! sweeps across it, and the pointer's light, highlight, and wobble.

use super::*;

/// How much the glass magnifies the middle of an icon: 1 / (1 - strength).
pub(super) const LENS_STRENGTH: f32 = 0.4;
/// How often the band of light sweeps across each icon.
pub(super) const SHINE_PERIOD_MS: u32 = 30_000;
/// How long the band takes to cross an icon.
const SHINE_SWEEP_MS: f32 = 350.0;
/// How much later the band crosses each next icon.
pub(super) const SHINE_STAGGER_MS: u32 = 80;
/// Where the band's center starts and ends crossing an icon, in fractions of
/// its width: just outside it on either side.
const SHINE_ENTER: f32 = -0.3;
const SHINE_EXIT: f32 = 1.3;
/// How bright the band's middle is, as a multiple of SDR white, for HDR
/// displays; others show it as white.
const SHINE_INTENSITY: f32 = 2.5;
/// How high above the icon the pointer's light is, in icon sizes: the lower,
/// the lower the angle its light comes in at near the edges, and the further
/// out the highlight moves.
const HOVER_LIGHT_HEIGHT: f32 = 0.25;
/// How long the highlight takes to glide to the pointer's latest position:
/// about the time between two reports, so that it keeps moving between them.
pub(super) const HOVER_FOLLOW_MS: u32 = 120;
/// How long the highlight takes to settle back when the pointer goes.
const HOVER_RELEASE_MS: u32 = 400;
/// Where the dome's highlight is when nothing hovers, in fractions of the
/// icon's size.
pub(super) const DOME_LIGHT: [f32; 2] = [0.35, 0.25];
/// How much an icon swells when the mouse enters it, how long it wobbles,
/// and the scales it passes through on the way back to its size: twice
/// back and forth, less each time.
pub(super) const JELLY_MS: u32 = 700;
pub(super) const JELLY_KEYFRAMES: [(f32, f32); 4] =
    [(0.18, 1.1), (0.42, 0.95), (0.66, 1.05), (0.85, 0.98)];
/// How much further from the center than the highlight, on the other side,
/// the light that the dome focuses gathers.
const CAUSTIC_REACH: f32 = 1.4;

impl Launcher {
    /// Lights the icon under a pointer at (`x`, `y`) from the pointer, and
    /// lets any other settle.
    pub(super) fn hover(&mut self, ui: &mut Ui, x: f32, y: f32) {
        let over = if self.closing.is_some() {
            None
        } else {
            (0..self.icons.len()).find(|&index| contains(self.tile_rect(ui, index), x, y))
        };
        if over != self.hovered {
            self.unhover(ui);
        }
        let Some(index) = over else {
            return;
        };
        if self.hovered.is_none() {
            self.wobble(ui, index);
        }
        let tile = self.tile_rect(ui, index);
        let (u, v) = ((x - tile.x) / tile.width, (y - tile.y) / tile.height);
        let follow = Transition::new(HOVER_FOLLOW_MS, easing::EASE_OUT);
        self.icons[index].light(ui, reflection(u, v), true, follow);
        self.hovered = Some(index);
    }

    /// Swells icon `index` and lets it wobble back to its size.
    fn wobble(&self, ui: &mut Ui, index: usize) {
        let scale = |s| Props::new().transform(Transform::new().scale(s, s));
        let keyframes = JELLY_KEYFRAMES
            .iter()
            .fold(Keyframes::new(), |keyframes, &(offset, s)| {
                keyframes.at(offset, scale(s))
            })
            .ease_each(easing::EASE_IN_OUT);
        ui.animate_through(
            self.icons[index].tile,
            Props::new(),
            keyframes,
            scale(1.0),
            Transition::new(JELLY_MS, easing::LINEAR),
        );
    }

    /// Lets the hovered icon, if any, settle back.
    pub(super) fn unhover(&mut self, ui: &mut Ui) {
        if let Some(index) = self.hovered.take() {
            let release = Transition::new(HOVER_RELEASE_MS, easing::EASE_OUT);
            self.icons[index].light(ui, DOME_LIGHT, false, release);
        }
    }
}

impl Icon {
    /// Moves the glass's lighting to a highlight at `highlight`, in fractions
    /// of the icon's size, under the pointer's stronger light if `lit`.
    fn light(&self, ui: &mut Ui, highlight: [f32; 2], lit: bool, transition: Transition) {
        ui.animate(
            self.dome,
            Props::new().background_gradient(dome_gradient(highlight, lit)),
            transition,
        );
        ui.animate(
            self.caustic,
            Props::new().background_gradient(caustic_gradient(highlight, self.color, lit)),
            transition,
        );
    }
}

/// Where a glass dome over the icon reflects the pointer's light toward the
/// viewer, in fractions of the icon's size, with the pointer at (`u`, `v`).
///
/// The light shines from `HOVER_LIGHT_HEIGHT` above the pointer, so its
/// direction from the icon's center leans toward the pointer, the more the
/// further the pointer is from the center. The viewer looks straight down,
/// so the highlight is where the dome's normal is halfway between the light
/// and the viewer; on a dome as wide as the icon, that point lies the
/// half vector's sideways part times the radius from the center.
pub(super) fn reflection(u: f32, v: f32) -> [f32; 2] {
    let light = normalize([u - 0.5, v - 0.5, HOVER_LIGHT_HEIGHT]);
    let half = normalize([light[0], light[1], light[2] + 1.0]);
    [0.5 + 0.5 * half[0], 0.5 + 0.5 * half[1]]
}

fn normalize([x, y, z]: [f32; 3]) -> [f32; 3] {
    let length = (x * x + y * y + z * z).sqrt();
    [x / length, y / length, z / length]
}

/// An icon's tile for `entry`: its face under a lens, the dome's lighting,
/// the edge that glass reflects more of, the light the dome focuses on the far
/// side, the dome's reflection of the light, and the band of light, which
/// sweeps across `delay_ms` after the first icon's. Returns the tile, the
/// reflection, and the focused light.
pub(super) fn glass_tile(ui: &mut Ui, entry: &Entry, delay_ms: u32) -> (LayerId, LayerId, LayerId) {
    let whole = rect(0.0, 0.0, TILE_SIZE, TILE_SIZE);
    let layer = |props: Props| props.frame(whole).corner_radius(TILE_CORNER_RADIUS);
    let face = ui.create_layer(
        layer(Props::new())
            .background_color(hex(entry.color))
            .text(glyph_text(entry.glyph))
            .text_color(hex(0xffffff))
            .subtree_effect(SubtreeEffect::lens(LENS_STRENGTH)),
    );
    let rim = ui.create_layer(layer(Props::new()).background_gradient(rim_gradient()));
    let caustic = ui.create_layer(
        layer(Props::new())
            .background_gradient(caustic_gradient(DOME_LIGHT, hex(entry.color), false))
            .blend_mode(BlendMode::Add),
    );
    let dome =
        ui.create_layer(layer(Props::new()).background_gradient(dome_gradient(DOME_LIGHT, false)));
    let shine = ui.create_layer(
        layer(Props::new())
            .background_gradient(shine_gradient(SHINE_ENTER))
            .blend_mode(BlendMode::Add),
    );
    // The band moves on at the same speed long after it has left the icon,
    // so that it crosses the icon once per period.
    let travel = (SHINE_EXIT - SHINE_ENTER) * SHINE_PERIOD_MS as f32 / SHINE_SWEEP_MS;
    ui.animate(
        shine,
        Props::new().background_gradient(shine_gradient(SHINE_ENTER + travel)),
        Transition::new(SHINE_PERIOD_MS, easing::LINEAR)
            .delay(delay_ms)
            .forever(),
    );
    let tile = ui.create_layer(layer(Props::new()).opacity(ICON_OPACITY));
    ui.set_children(tile, &[face, rim, caustic, dome, shine]);
    (tile, dome, caustic)
}

/// The glass dome's reflection of the light: a small, sharp highlight at
/// `light`, in fractions of the icon's size, with a faint halo, and a darker
/// far rim. Only under the pointer's light, if `lit`, is there a highlight,
/// brighter than white on HDR displays. A broad, soft
/// highlight would look like plastic; glass reflects the light source
/// itself.
fn dome_gradient(light: [f32; 2], lit: bool) -> Gradient {
    let (alpha, intensity, halo) = if lit {
        (0.9, 2.4, 0.12)
    } else {
        (0.0, 1.0, 0.0)
    };
    let core = brighter(rgba(1.0, 1.0, 1.0, alpha), intensity);
    Gradient::radial(light, [0.95, 0.95])
        .stop(0.0, core)
        .stop(0.03, core)
        .stop(0.1, rgba(1.0, 1.0, 1.0, halo))
        .stop(0.5, rgba(1.0, 1.0, 1.0, 0.0))
        .stop(0.75, rgba(0.0, 0.0, 0.0, 0.0))
        .stop(1.0, rgba(0.0, 0.0, 0.0, 0.3))
}

/// The light a dome focuses: a glow in the icon's own `color`, lightened,
/// on the far side of the center from the highlight at `highlight`, near the
/// rim, only under the pointer's light, if `lit`. Drawn additively.
fn caustic_gradient(highlight: [f32; 2], color: Color, lit: bool) -> Gradient {
    let (alpha, intensity) = if lit { (0.27, 1.5) } else { (0.0, 1.0) };
    let toward = |h: f32| (0.5 + (0.5 - h) * CAUSTIC_REACH).clamp(0.1, 0.9);
    let light = |c: f32| (c + 1.0) / 2.0 * intensity;
    let glow = Color {
        red: light(color.red),
        green: light(color.green),
        blue: light(color.blue),
        alpha,
    };
    Gradient::radial([toward(highlight[0]), toward(highlight[1])], [0.45, 0.45])
        .stop(0.0, glow)
        .stop(1.0, Color { alpha: 0.0, ..glow })
}

/// Glass reflects more light where it is seen at a low angle, so the dome's
/// edge is lighter than its middle.
fn rim_gradient() -> Gradient {
    // Corners are furthest from the center, at a radius of 1.
    Gradient::radial([0.5, 0.5], [0.71, 0.71])
        .stop(0.0, rgba(1.0, 1.0, 1.0, 0.0))
        .stop(0.6, rgba(1.0, 1.0, 1.0, 0.0))
        .stop(0.72, rgba(1.0, 1.0, 1.0, 0.12))
        .stop(1.0, rgba(1.0, 1.0, 1.0, 0.3))
}

/// A diagonal band of light centered `center` across the icon, in fractions
/// of its width.
fn shine_gradient(center: f32) -> Gradient {
    let clear = rgba(1.0, 1.0, 1.0, 0.0);
    Gradient::linear([center - 0.25, 0.375], [center + 0.25, 0.625])
        .stop(0.0, clear)
        .stop(0.35, clear)
        .stop(0.5, brighter(rgba(1.0, 1.0, 1.0, 0.4), SHINE_INTENSITY))
        .stop(0.65, clear)
        .stop(1.0, clear)
}
