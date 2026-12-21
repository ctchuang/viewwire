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

use viewwire_app::widgets::{AppAdapter, Particles};
use viewwire_app::{
    App, BlendMode, Color, CubicBezier, Embedded, Font, Gradient, HorizontalAlignment, Keyframes,
    LayerId, PointerEvent, PointerPhase, Props, Rect, SubtreeEffect, Text, Transform, Transition,
    Ui, brighter, easing, hex, rect, rgba,
};

use crate::{calculator, cards};

mod glass;

use glass::*;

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
        create: || Box::new(AppAdapter::new(calculator::Calculator::new())),
    },
    Entry {
        name: "Cards",
        glyph: "3D",
        color: 0x3d5a80,
        create: || Box::new(AppAdapter::new(cards::Cards::new())),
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
    /// Which entry is closing.
    index: usize,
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
        // A closing app and the copy of its icon cover the icon until they
        // are removed, and a press there is meant for the icon.
        if let Some(closing) = &self.closing {
            let covers = [self.zoom.unwrap(), self.slot.unwrap()];
            if covers.iter().any(|&cover| ui.is_within(layer, cover)) {
                return Some(closing.index);
            }
        }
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
            index: running.index,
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
}

fn contains(frame: Rect, x: f32, y: f32) -> bool {
    (frame.x..frame.x + frame.width).contains(&x) && (frame.y..frame.y + frame.height).contains(&y)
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
mod tests;
