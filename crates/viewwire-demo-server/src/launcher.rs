//! The home screen: a grid of app icons. Tapping an icon runs the app below
//! a bar whose Home button returns to the grid. Apps run embedded in the
//! launcher's own layers, so the launcher stays in control of the screen.
//!
//! An app grows out of its icon when it opens and shrinks back into it when
//! it closes. A copy of the icon, the zoom layer, grows and shrinks with the
//! app beneath it, so the icon's color fills the space while the app fades
//! in or out.
//!
//! Behind the icons, glowing particles drift and breathe. When an app opens
//! they burst: they move above the app and fly off the screen, growing and
//! fading, and while it runs they are hidden and cost nothing. When it
//! closes they gather back behind the icons.
//!
//! Each icon is under a dome of glass: a lens magnifies its face, a gradient
//! lights the dome from the top left and darkens its rim, and every half
//! minute a band of light sweeps across it, from one icon to the next. The
//! viewer runs all of it; the launcher sends nothing while it plays.
//!
//! An icon that the pointer enters swells by a tenth and wobbles back like
//! jelly, a timeline of keyframes that the viewer plays. Only a pointer over
//! an icon lights its glass, a hovering mouse or a dragging finger, since
//! the protocol reports both as movement: the light
//! comes in from the pointer's side of the icon's center, at an angle that
//! grows with the pointer's distance from it, and the dome's highlight moves
//! to where a dome would reflect it. The viewer reports the pointer's
//! movement and the launcher answers, so this lags by a round trip; the
//! highlight glides toward each new place to hide the steps.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use viewwire_app::widgets::Particles;
use viewwire_app::{
    App, BlendMode, Color, CubicBezier, Embedded, Font, Gradient, HorizontalAlignment, Keyframes,
    LayerId, PointerEvent, PointerPhase, Props, Rect, SubtreeEffect, Text, Transform, Transition,
    Ui, brighter, easing, hex, rect, rgba,
};

use crate::{calculator, cards};

const BACKGROUND_COLOR: u32 = 0x161a21;
/// The Andromeda galaxy behind everything, which the viewer downloads from
/// the server; until it has, the background color shows.
const BACKGROUND_IMAGE: &str = crate::remote_images::ANDROMEDA.path;
const PARTICLE_COUNT: usize = 40;
/// Blue, violet, teal, and amber halos.
const PARTICLE_COLORS: [Color; 4] = [hex(0x7fb2ff), hex(0x9d7bff), hex(0x5ee0d0), hex(0xffc56b)];
const BAR_HEIGHT: f32 = 48.0;
const BAR_COLOR: u32 = 0x0d1015;
const BAR_TEXT_COLOR: u32 = 0xe6e9ef;
const LABEL_COLOR: u32 = 0xc4cad4;
// The home screen keeps a tablet's proportions: everything is sized relative
// to the icon, whose label is about a sixth of its height, and icons are
// about two thirds of an icon apart.
const TILE_SIZE: f32 = 88.0;
const LABEL_HEIGHT: f32 = 0.32 * TILE_SIZE;
const LABEL_FONT_SIZE: f32 = 0.16 * TILE_SIZE;
const GLYPH_FONT_SIZE: f32 = 0.42 * TILE_SIZE;
/// About the proportion of a tablet's app icons.
const TILE_CORNER_RADIUS: f32 = 0.225 * TILE_SIZE;
/// Space left of the grid and above the first row.
const MARGIN: f32 = 0.7 * TILE_SIZE;
const COLUMN_GAP: f32 = 0.65 * TILE_SIZE;
/// Space between the bottom of a label and the icon below.
const ROW_GAP: f32 = 0.4 * TILE_SIZE;
/// Opacity of a pressed icon or button, as a fraction of its usual opacity.
const PRESSED_OPACITY: f32 = 0.6;
/// Opacity of an icon, glass and all, so that the glowing particles behind
/// it show through a little.
const ICON_OPACITY: f32 = 0.8;
const OPEN_MS: u32 = 420;
const CLOSE_MS: u32 = 360;
/// Fast at first and settling gently, like something thrown into place.
const ZOOM_EASING: CubicBezier = CubicBezier {
    x1: 0.2,
    y1: 0.9,
    x2: 0.3,
    y2: 1.0,
};
/// How much the home screen grows toward the viewer as an app opens.
const HOME_ZOOM: f32 = 1.15;
/// How much the glass magnifies the middle of an icon: 1 / (1 - strength).
const LENS_STRENGTH: f32 = 0.4;
/// How often the band of light sweeps across each icon.
const SHINE_PERIOD_MS: u32 = 30_000;
/// How long the band takes to cross an icon.
const SHINE_SWEEP_MS: f32 = 350.0;
/// How much later the band crosses each next icon.
const SHINE_STAGGER_MS: u32 = 80;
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
const HOVER_FOLLOW_MS: u32 = 120;
/// How long the highlight takes to settle back when the pointer goes.
const HOVER_RELEASE_MS: u32 = 400;
/// Where the dome's highlight is when nothing hovers, in fractions of the
/// icon's size.
const DOME_LIGHT: [f32; 2] = [0.35, 0.25];
/// How much an icon swells when the mouse enters it, how long it wobbles,
/// and the scales it passes through on the way back to its size: twice
/// back and forth, less each time.
const JELLY_MS: u32 = 700;
const JELLY_KEYFRAMES: [(f32, f32); 4] = [(0.18, 1.1), (0.42, 0.95), (0.66, 1.05), (0.85, 0.98)];
/// How much further from the center than the highlight, on the other side,
/// the light that the dome focuses gathers.
const CAUSTIC_REACH: f32 = 1.4;

/// How often to check whether a closing app can be removed.
const CLOSING_TICK: Duration = Duration::from_millis(50);

/// An app the launcher offers.
struct Entry {
    name: &'static str,
    /// Shown large on the icon.
    glyph: &'static str,
    color: u32,
    create: fn() -> Box<dyn App>,
}

const ENTRIES: [Entry; 2] = [
    Entry {
        name: "Calculator",
        glyph: "=",
        color: 0xff9f0a,
        create: || Box::new(calculator::Calculator::new()),
    },
    Entry {
        name: "Cards",
        glyph: "3D",
        color: 0x3d5a80,
        create: || Box::new(cards::Cards::new()),
    },
];

/// What a press went down on.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Target {
    Icon(usize),
    HomeButton,
    /// The running app, which gets the rest of the press.
    App,
}

struct Icon {
    /// Holds the tile and the label.
    layer: LayerId,
    tile: LayerId,
    /// The dome's reflection of the light, which follows a hovering pointer.
    dome: LayerId,
    /// The light the dome focuses on the far side, which moves with it.
    caustic: LayerId,
    color: Color,
}

struct Running {
    /// Which entry is running.
    index: usize,
    app: Embedded,
}

/// An app shrinking back into its icon.
struct Closing {
    app: Embedded,
    /// When the animation is over and the app can be removed. The viewer
    /// does not report finished animations, so this is the launcher's own
    /// estimate.
    until: Instant,
}

#[derive(Default)]
pub struct Launcher {
    background: Option<LayerId>,
    home: Option<LayerId>,
    /// Behind the icons.
    particles: Option<Particles>,
    slot: Option<LayerId>,
    /// A copy of the opening or closing app's icon.
    zoom: Option<LayerId>,
    bar: Option<LayerId>,
    home_button: Option<LayerId>,
    title: Option<LayerId>,
    icons: Vec<Icon>,
    running: Option<Running>,
    closing: Option<Closing>,
    /// Where each pointer that is down went down.
    pressed: HashMap<u32, Target>,
    /// The icon the pointer is over, which it lights.
    hovered: Option<usize>,
}

impl Launcher {
    pub fn new() -> Self {
        Launcher::default()
    }

    /// The name of the running app, if any.
    #[cfg(test)]
    fn running(&self) -> Option<&'static str> {
        self.running
            .as_ref()
            .map(|running| ENTRIES[running.index].name)
    }

    fn icon_at(&self, ui: &Ui, layer: Option<LayerId>) -> Option<usize> {
        let layer = layer?;
        self.icons
            .iter()
            .position(|icon| ui.is_within(layer, icon.layer))
    }

    /// What a press on `layer` is aimed at.
    fn target_at(&self, ui: &Ui, layer: Option<LayerId>) -> Option<Target> {
        if self.running.is_some() {
            let on_bar = layer.is_some_and(|layer| ui.is_within(layer, self.bar.unwrap()));
            if !on_bar {
                return Some(Target::App);
            }
            let on_button =
                layer.is_some_and(|layer| ui.is_within(layer, self.home_button.unwrap()));
            on_button.then_some(Target::HomeButton)
        } else {
            self.icon_at(ui, layer).map(Target::Icon)
        }
    }

    fn slot_frame(ui: &Ui) -> viewwire_app::Rect {
        let (width, height) = ui.viewport();
        rect(0.0, BAR_HEIGHT, width, (height - BAR_HEIGHT).max(0.0))
    }

    /// Where the tile of icon `index` is on the screen.
    fn tile_rect(&self, ui: &Ui, index: usize) -> Rect {
        let (width, _) = ui.viewport();
        let (x, y) = grid_positions(width, self.icons.len())[index];
        rect(x, y, TILE_SIZE, TILE_SIZE)
    }

    fn layout(&mut self, ui: &mut Ui) {
        let (width, height) = ui.viewport();
        let whole = rect(0.0, 0.0, width, height);
        ui.set(self.background.unwrap(), Props::new().frame(whole));
        ui.set(self.home.unwrap(), Props::new().frame(whole));
        if let Some(particles) = &self.particles {
            particles.layout(ui, width, height);
        }
        ui.set(self.slot.unwrap(), Props::new().frame(Self::slot_frame(ui)));
        ui.set(
            self.bar.unwrap(),
            Props::new().frame(rect(0.0, 0.0, width, BAR_HEIGHT)),
        );
        ui.set(
            self.title.unwrap(),
            Props::new().frame(rect(0.0, 0.0, width, BAR_HEIGHT)),
        );

        for (icon, (x, y)) in self
            .icons
            .iter()
            .zip(grid_positions(width, self.icons.len()))
        {
            ui.set(
                icon.layer,
                Props::new().frame(rect(x, y, TILE_SIZE, TILE_SIZE + LABEL_HEIGHT)),
            );
        }

        if let Some(running) = &mut self.running {
            running.app.set_frame(ui, Self::slot_frame(ui));
            // The zoom layer fills the slot, hidden, ready to shrink.
            ui.set(self.zoom.unwrap(), Props::new().frame(Self::slot_frame(ui)));
        }
    }

    /// Opens app `index`, growing it out of its icon.
    fn open(&mut self, ui: &mut Ui, index: usize) {
        // An app still closing goes at once: the slot holds one app.
        self.finish_closing(ui);
        self.unhover(ui);
        self.place_particles(ui, false);
        if let Some(particles) = &self.particles {
            particles.burst(ui);
        }
        let entry = &ENTRIES[index];
        let slot = self.slot.unwrap();
        let slot_frame = Self::slot_frame(ui);
        let tile = self.tile_rect(ui, index);
        let app = Embedded::start((entry.create)(), ui, slot, slot_frame);
        self.running = Some(Running { index, app });
        ui.set(
            self.title.unwrap(),
            Props::new().text(title_text(entry.name)),
        );

        let zoom = Transition::new(OPEN_MS, ZOOM_EASING);
        // The app starts the size of the icon and fades in over the zoom
        // layer, which grows from the icon to fill the slot.
        ui.animate_from(
            slot,
            Props::new().transform(fit(slot_frame, tile)),
            Props::new().transform(Transform::IDENTITY),
            zoom,
        );
        ui.animate_from(
            slot,
            Props::new().opacity(0.0),
            Props::new().opacity(1.0),
            Transition::new(OPEN_MS / 2, easing::EASE_OUT).delay(OPEN_MS / 6),
        );
        let icon_color = hex(entry.color);
        ui.set(
            self.zoom.unwrap(),
            Props::new()
                .background_color(icon_color)
                .text(glyph_text(entry.glyph))
                .opacity(ICON_OPACITY),
        );
        ui.animate_from(
            self.zoom.unwrap(),
            Props::new().frame(tile).corner_radius(TILE_CORNER_RADIUS),
            Props::new().frame(slot_frame).corner_radius(0.0),
            zoom,
        );
        // Once the app covers it, the zoom layer goes.
        ui.animate(
            self.zoom.unwrap(),
            Props::new().opacity(0.0),
            Transition::new(1, easing::LINEAR).delay(OPEN_MS),
        );
        // The home screen comes toward the viewer as it fades, centered on
        // the icon, as if the viewer were flying into it.
        ui.animate(
            self.home.unwrap(),
            Props::new()
                .transform(home_transform(ui, tile, HOME_ZOOM))
                .opacity(0.0),
            Transition::new(OPEN_MS, ZOOM_EASING),
        );
        ui.animate(
            self.bar.unwrap(),
            Props::new().opacity(1.0),
            Transition::new(OPEN_MS / 2, easing::EASE_OUT).delay(OPEN_MS / 3),
        );
    }

    /// Returns to the home screen, shrinking the app back into its icon.
    fn go_home(&mut self, ui: &mut Ui) {
        let Some(running) = self.running.take() else {
            return;
        };
        self.place_particles(ui, true);
        if let Some(particles) = &self.particles {
            particles.gather(ui, CLOSE_MS);
        }
        let slot_frame = Self::slot_frame(ui);
        let tile = self.tile_rect(ui, running.index);
        let zoom = Transition::new(CLOSE_MS, ZOOM_EASING);
        // Hidden layers are not hit, so once the animations end the empty
        // slot and the bar do not catch presses meant for the icons.
        ui.animate(
            self.slot.unwrap(),
            Props::new().transform(fit(slot_frame, tile)),
            zoom,
        );
        ui.animate(
            self.slot.unwrap(),
            Props::new().opacity(0.0),
            Transition::new(CLOSE_MS / 2, easing::EASE_IN),
        );
        // The zoom layer is the icon again by the time the app is gone, and
        // the icon beneath it looks the same.
        let zoom_layer = self.zoom.unwrap();
        // It starts from what is on screen, in case the app was still
        // opening.
        ui.set(zoom_layer, Props::new().opacity(1.0));
        ui.animate(
            zoom_layer,
            Props::new()
                .frame(tile)
                .corner_radius(TILE_CORNER_RADIUS)
                .opacity(ICON_OPACITY),
            zoom,
        );
        ui.animate(
            self.home.unwrap(),
            Props::new()
                .transform(home_transform(ui, tile, 1.0))
                .opacity(1.0),
            zoom,
        );
        ui.animate(
            self.bar.unwrap(),
            Props::new().opacity(0.0),
            Transition::new(CLOSE_MS / 3, easing::EASE_IN),
        );
        self.closing = Some(Closing {
            app: running.app,
            until: Instant::now() + Duration::from_millis(CLOSE_MS.into()),
        });
    }

    /// Removes the closing app, if any, and the zoom layer that stood in
    /// for it.
    fn finish_closing(&mut self, ui: &mut Ui) {
        if let Some(closing) = self.closing.take() {
            closing.app.stop(ui);
            ui.set(self.zoom.unwrap(), Props::new().opacity(0.0));
        }
    }

    /// Shows `target` pressed or not.
    fn show_pressed(&self, ui: &mut Ui, target: Target, pressed: bool) {
        let (layer, opacity) = match target {
            Target::Icon(index) => (self.icons[index].tile, ICON_OPACITY),
            Target::HomeButton => (self.home_button.unwrap(), 1.0),
            Target::App => return,
        };
        let opacity = if pressed {
            PRESSED_OPACITY * opacity
        } else {
            opacity
        };
        ui.set(layer, Props::new().opacity(opacity));
    }

    /// Lights the icon under a pointer at (`x`, `y`) from the pointer, and
    /// lets any other settle.
    fn hover(&mut self, ui: &mut Ui, x: f32, y: f32) {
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

    /// Puts the particles behind the icons, or above everything but the
    /// bar, where they can fly over an opening app.
    fn place_particles(&self, ui: &mut Ui, behind_icons: bool) {
        let particles = self.particles.as_ref().unwrap().layer();
        let (home, zoom, slot, bar) = (
            self.home.unwrap(),
            self.zoom.unwrap(),
            self.slot.unwrap(),
            self.bar.unwrap(),
        );
        if behind_icons {
            let home_layers: Vec<LayerId> = std::iter::once(particles)
                .chain(self.icons.iter().map(|icon| icon.layer))
                .collect();
            ui.set_children(home, &home_layers);
            ui.set_children(self.background.unwrap(), &[home, zoom, slot, bar]);
        } else {
            ui.set_children(
                self.background.unwrap(),
                &[home, zoom, slot, particles, bar],
            );
        }
    }

    /// Lets the hovered icon, if any, settle back.
    fn unhover(&mut self, ui: &mut Ui) {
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

fn contains(frame: Rect, x: f32, y: f32) -> bool {
    (frame.x..frame.x + frame.width).contains(&x) && (frame.y..frame.y + frame.height).contains(&y)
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
fn reflection(u: f32, v: f32) -> [f32; 2] {
    let light = normalize([u - 0.5, v - 0.5, HOVER_LIGHT_HEIGHT]);
    let half = normalize([light[0], light[1], light[2] + 1.0]);
    [0.5 + 0.5 * half[0], 0.5 + 0.5 * half[1]]
}

fn normalize([x, y, z]: [f32; 3]) -> [f32; 3] {
    let length = (x * x + y * y + z * z).sqrt();
    [x / length, y / length, z / length]
}

/// The top-left corners of `count` icons on a screen `width` wide. As on a
/// tablet's home screen, icons fill rows from the top left at fixed spacing;
/// a wider screen fits more columns rather than spreading them apart.
fn grid_positions(width: f32, count: usize) -> Vec<(f32, f32)> {
    let available = (width - 2.0 * MARGIN).max(0.0);
    let columns = (((available + COLUMN_GAP) / (TILE_SIZE + COLUMN_GAP)).floor() as usize).max(1);
    (0..count)
        .map(|index| {
            let (row, column) = (index / columns, index % columns);
            (
                MARGIN + column as f32 * (TILE_SIZE + COLUMN_GAP),
                MARGIN + row as f32 * (TILE_SIZE + LABEL_HEIGHT + ROW_GAP),
            )
        })
        .collect()
}

/// The transform that shrinks a layer with frame `from` onto `to`.
fn fit(from: Rect, to: Rect) -> Transform {
    // Viewers reject infinite scales, so an empty slot is treated as tiny.
    let (width, height) = (from.width.max(1.0), from.height.max(1.0));
    Transform::new()
        .scale(to.width / width, to.height / height)
        .translate(
            to.x + to.width / 2.0 - (from.x + width / 2.0),
            to.y + to.height / 2.0 - (from.y + height / 2.0),
            0.0,
        )
}

/// The home screen scaled by `scale` about the center of `tile`.
fn home_transform(ui: &Ui, tile: Rect, scale: f32) -> Transform {
    let (width, height) = ui.viewport();
    Transform::new().scale(scale, scale).anchor(
        (tile.x + tile.width / 2.0) / width.max(1.0),
        (tile.y + tile.height / 2.0) / height.max(1.0),
    )
}

/// An icon's tile for `entry`: its face under a lens, the dome's lighting,
/// the edge that glass reflects more of, the light the dome focuses on the far
/// side, the dome's reflection of the light, and the band of light, which
/// sweeps across `delay_ms` after the first icon's. Returns the tile, the
/// reflection, and the focused light.
fn glass_tile(ui: &mut Ui, entry: &Entry, delay_ms: u32) -> (LayerId, LayerId, LayerId) {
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

fn glyph_text(glyph: &str) -> Text {
    Text::new(glyph)
        .font(Font::new("sans-serif", GLYPH_FONT_SIZE).weight(700))
        .align(HorizontalAlignment::Center)
}

fn title_text(name: &str) -> Text {
    Text::new(name)
        .font(Font::new("sans-serif", 17.0).weight(600))
        .align(HorizontalAlignment::Center)
}

impl App for Launcher {
    fn start(&mut self, ui: &mut Ui) {
        let background = ui.create_layer(
            Props::new()
                .background_color(hex(BACKGROUND_COLOR))
                .background_image(BACKGROUND_IMAGE)
                // Darker toward the edges, so that the galaxy stays behind
                // the icons and the particles.
                .background_gradient(
                    Gradient::radial([0.5, 0.45], [0.8, 0.8])
                        .stop(0.0, rgba(0.0, 0.0, 0.0, 0.15))
                        .stop(1.0, rgba(0.0, 0.0, 0.0, 0.6)),
                ),
        );
        let home = ui.create_layer(Props::new());
        for (index, entry) in ENTRIES.iter().enumerate() {
            let (tile, dome, caustic) = glass_tile(ui, entry, index as u32 * SHINE_STAGGER_MS);
            let label = ui.create_layer(
                Props::new()
                    .frame(rect(0.0, TILE_SIZE, TILE_SIZE, LABEL_HEIGHT))
                    .text(
                        Text::new(entry.name)
                            .font(Font::new("sans-serif", LABEL_FONT_SIZE))
                            .align(HorizontalAlignment::Center),
                    )
                    .text_color(hex(LABEL_COLOR)),
            );
            let layer = ui.create_layer(Props::new());
            ui.set_children(layer, &[tile, label]);
            self.icons.push(Icon {
                layer,
                tile,
                dome,
                caustic,
                color: hex(entry.color),
            });
        }
        let particles = Particles::new(ui, PARTICLE_COUNT, &PARTICLE_COLORS, 1);
        let home_layers: Vec<LayerId> = std::iter::once(particles.layer())
            .chain(self.icons.iter().map(|icon| icon.layer))
            .collect();
        ui.set_children(home, &home_layers);
        self.particles = Some(particles);

        let zoom = ui.create_layer(Props::new().text_color(hex(0xffffff)).opacity(0.0));
        let slot = ui.create_layer(Props::new().opacity(0.0));
        let bar = ui.create_layer(Props::new().background_color(hex(BAR_COLOR)).opacity(0.0));
        let title = ui.create_layer(Props::new().text_color(hex(BAR_TEXT_COLOR)));
        let home_button = ui.create_layer(
            Props::new()
                .frame(rect(0.0, 0.0, 112.0, BAR_HEIGHT))
                .text(
                    Text::new("‹ Home")
                        .font(Font::new("sans-serif", 17.0))
                        .align(HorizontalAlignment::Center),
                )
                .text_color(hex(BAR_TEXT_COLOR)),
        );
        ui.set_children(bar, &[title, home_button]);
        ui.set_children(background, &[home, zoom, slot, bar]);
        ui.set_root(background);

        self.background = Some(background);
        self.home = Some(home);
        self.slot = Some(slot);
        self.zoom = Some(zoom);
        self.bar = Some(bar);
        self.title = Some(title);
        self.home_button = Some(home_button);
        self.layout(ui);
    }

    fn viewport_changed(&mut self, ui: &mut Ui) {
        self.layout(ui);
    }

    fn pointer(&mut self, ui: &mut Ui, event: &PointerEvent) {
        match event.phase {
            PointerPhase::Move | PointerPhase::Leave => {
                if let Some(running) = &mut self.running {
                    running.app.pointer(ui, event);
                } else if event.phase == PointerPhase::Move {
                    self.hover(ui, event.x, event.y);
                } else {
                    self.unhover(ui);
                }
                return;
            }
            PointerPhase::Down | PointerPhase::Up | PointerPhase::Cancel => {}
        }
        let target = match event.phase {
            PointerPhase::Down => {
                let Some(target) = self.target_at(ui, event.layer) else {
                    return;
                };
                self.pressed.insert(event.pointer_id, target);
                self.show_pressed(ui, target, true);
                target
            }
            PointerPhase::Up | PointerPhase::Cancel => {
                let Some(target) = self.pressed.remove(&event.pointer_id) else {
                    return;
                };
                self.show_pressed(ui, target, false);
                target
            }
            PointerPhase::Move | PointerPhase::Leave => return,
        };
        let released_on_target =
            event.phase == PointerPhase::Up && self.target_at(ui, event.layer) == Some(target);
        match target {
            Target::App => {
                if let Some(running) = &mut self.running {
                    running.app.pointer(ui, event);
                }
            }
            Target::Icon(index) if released_on_target => self.open(ui, index),
            Target::HomeButton if released_on_target => self.go_home(ui),
            Target::Icon(_) | Target::HomeButton => {}
        }
    }

    fn tick_interval(&self) -> Option<Duration> {
        let app = self
            .running
            .as_ref()
            .and_then(|running| running.app.tick_interval());
        let closing = self.closing.as_ref().map(|_| CLOSING_TICK);
        app.into_iter().chain(closing).min()
    }

    fn tick(&mut self, ui: &mut Ui) {
        if self
            .closing
            .as_ref()
            .is_some_and(|closing| Instant::now() >= closing.until)
        {
            self.finish_closing(ui);
        }
        if let Some(running) = &mut self.running {
            running.app.tick(ui);
        }
    }
}

#[cfg(test)]
mod tests {
    use viewwire_viewer::{DrawCommand, Scene};

    use super::*;

    struct Harness {
        app: Launcher,
        ui: Ui,
        scene: Scene,
        now: f64,
        /// Whether `sync` removes a closing app at once, as if its
        /// animation had ended.
        finish_closing: bool,
    }

    impl Harness {
        fn new() -> Self {
            let mut harness = Harness {
                app: Launcher::new(),
                ui: Ui::new(),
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
                    .expect("viewer rejected transaction");
            }
        }

        /// Lets the launcher see that a closing app's animation is over.
        fn end_closing(&mut self) {
            if let Some(closing) = &mut self.app.closing {
                closing.until = Instant::now();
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
                        let [x, y, _, w] =
                            quad.transform.project(quad.width / 2.0, quad.height / 2.0);
                        Some((x / w, y / w))
                    }
                    _ => None,
                })
                .collect()
        }

        fn tap_text(&mut self, content: &str) {
            let found = self.find_text(content);
            assert_eq!(found.len(), 1, "{content}: {found:?}");
            self.tap_at(found[0]);
        }
    }

    #[test]
    fn home_shows_an_icon_per_app() {
        let harness = Harness::new();
        assert_eq!(harness.find_text("Calculator").len(), 1);
        assert_eq!(harness.find_text("Cards").len(), 1);
        // The bar is hidden.
        assert!(harness.find_text("‹ Home").is_empty());
    }

    #[test]
    fn tapping_an_icon_opens_the_app_and_home_returns() {
        let mut harness = Harness::new();
        let home_layers = harness.ui.layer_count();
        harness.tap_text("=");
        assert_eq!(harness.app.running(), Some("Calculator"));
        // The icons are hidden; the bar shows the app's name.
        assert!(harness.find_text("Cards").is_empty());
        assert_eq!(harness.find_text("Calculator").len(), 1);

        // The calculator works inside the launcher.
        assert_eq!(harness.find_text("7").len(), 1);
        harness.tap_text("7");
        assert_eq!(harness.find_text("7").len(), 2, "the display shows 7");

        harness.tap_text("‹ Home");
        assert_eq!(harness.app.running(), None);
        assert_eq!(harness.ui.layer_count(), home_layers);
        assert_eq!(harness.scene.layer_count(), home_layers);
        assert_eq!(harness.find_text("Cards").len(), 1);
    }

    #[test]
    fn apps_can_be_opened_one_after_another() {
        let mut harness = Harness::new();
        harness.tap_text("3D");
        assert_eq!(harness.app.running(), Some("Cards"));
        harness.tap_text("‹ Home");
        harness.tap_text("=");
        assert_eq!(harness.app.running(), Some("Calculator"));
        assert_eq!(harness.scene.layer_count(), harness.ui.layer_count());
    }

    #[test]
    fn a_press_released_elsewhere_opens_nothing() {
        let mut harness = Harness::new();
        let icon = harness.find_text("=")[0];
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
        assert_eq!(harness.app.running(), None);
    }

    fn close_to(a: [f32; 4], b: Rect) -> bool {
        let b = [b.x, b.y, b.width, b.height];
        a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.01)
    }

    #[test]
    fn the_app_grows_out_of_its_icon() {
        let mut harness = Harness::new();
        let tile = harness.app.tile_rect(&harness.ui, 0);
        let slot = Launcher::slot_frame(&harness.ui);
        let icon_color = ENTRIES[0].color;
        harness.press(harness.find_text("=")[0]);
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
        let tile = harness.app.tile_rect(&harness.ui, 0);
        harness.tap_text("=");
        harness.press(harness.find_text("‹ Home")[0]);
        harness.apply();
        // The app stays while it shrinks, and is a tile again at the end.
        assert!(harness.ui.layer_count() > home_layers);
        assert_eq!(harness.app.tick_interval(), Some(CLOSING_TICK));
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
        assert_eq!(harness.find_text("=").len(), 1, "only the icon's glyph");
    }

    #[test]
    fn opening_an_app_removes_one_still_closing() {
        let mut harness = Harness::new();
        harness.finish_closing = false;
        let home_layers = harness.ui.layer_count();
        harness.tap_text("=");
        harness.tap_text("‹ Home");
        assert!(harness.app.closing.is_some());
        harness.tap_text("3D");
        assert!(harness.app.closing.is_none());
        assert_eq!(harness.app.running(), Some("Cards"));
        // Only the cards remain, as if they had been opened first.
        let mut fresh = Harness::new();
        fresh.tap_text("3D");
        assert_eq!(harness.ui.layer_count(), fresh.ui.layer_count());
        assert_eq!(harness.scene.layer_count(), fresh.ui.layer_count());
        harness.tap_text("‹ Home");
        harness.end_closing();
        harness.apply();
        assert_eq!(harness.scene.layer_count(), home_layers);
    }

    #[test]
    fn fit_shrinks_one_rectangle_onto_another() {
        let mut ui = Ui::new();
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
        assert_eq!(glows, 1 + PARTICLE_COUNT + 3 * ENTRIES.len());
        // The icons are drawn over them.
        let first_glow = out
            .iter()
            .position(|command| matches!(command, DrawCommand::Gradient { .. }));
        let first_icon = out.iter().position(
            |command| matches!(command, DrawCommand::Text { text, .. } if text.content == "="),
        );
        assert!(first_glow < first_icon);

        harness.tap_text("=");
        // Once the app is open, nothing animates, so the viewer can rest.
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
                    effect: viewwire_viewer::SubtreeEffect::Lens(lens),
                    ..
                } => Some(lens.strength),
                _ => None,
            })
            .collect();
        assert_eq!(lenses, [LENS_STRENGTH; ENTRIES.len()]);
        // The first icon's band of light.
        let shine = |time: f64| {
            let mut out = Vec::new();
            harness.scene.draw(time, &mut out);
            out.into_iter()
                .find_map(|command| match command {
                    DrawCommand::Gradient {
                        gradient,
                        blend: viewwire_viewer::BlendMode::Add,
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
        let close = |a: viewwire_viewer::GradientShape, b: viewwire_viewer::GradientShape| {
            let (
                viewwire_viewer::GradientShape::Linear { start: a, .. },
                viewwire_viewer::GradientShape::Linear { start: b, .. },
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
        let tile = harness.app.tile_rect(&harness.ui, 0);
        let at = |u: f32, v: f32| (tile.x + u * tile.width, tile.y + v * tile.height);
        // Where the first icon's dome is brightest, and how bright and
        // opaque it is there.
        let highlight = |harness: &Harness, time: f64| {
            let mut out = Vec::new();
            harness.scene.draw(time, &mut out);
            out.iter()
                .find_map(|command| match command {
                    DrawCommand::Gradient { gradient, .. } => match gradient.shape {
                        viewwire_viewer::GradientShape::Radial {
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
                    viewwire_viewer::GradientShape::Radial {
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
        let tile = harness.app.tile_rect(&harness.ui, 0);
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
        assert_eq!(opacities(&harness), [ICON_OPACITY; ENTRIES.len()]);
        // A pressed icon is dimmer still, and comes back when released.
        let tile = harness.app.tile_rect(&harness.ui, 0);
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
}
