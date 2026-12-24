//! The home screen: a grid of app icons, built from widgets. Tapping an icon
//! runs the app below a bar whose Home button returns to the grid. Apps run
//! in an `AppView`, inside the launcher's own scene graph, so the launcher
//! stays in control of the screen.
//!
//! An app grows out of its icon when it opens and shrinks back into it when
//! it closes. A copy of the icon grows and shrinks with the app beneath it,
//! so the icon's color fills the space while the app fades in or out.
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

use std::time::{Duration, Instant};

use viewwire_sdk::widgets::{
    Align, AppView, Cx, ImperativeAdapter, ImperativeApp, Label, Length, Particles, Sizing, Stack,
    Style, ViewAdapter, WidgetId, WidgetRef,
};
use viewwire_sdk::{
    BlendMode, Color, CubicBezier, Font, Gradient, HorizontalAlignment, Keyframes, LayerId,
    PointerPhase, Props, Rect, SceneGraphApp, SceneProxy, SubtreeEffect, Text, Transform,
    Transition, brighter, easing, hex, rect, rgba,
};

use crate::{calculator, cards, controls, list};

mod glass;
mod parts;

use glass::*;
use parts::*;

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
const HOME_BUTTON_WIDTH: f32 = 112.0;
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
    create: fn() -> Box<dyn SceneGraphApp>,
}

const ENTRIES: [Entry; 4] = [
    Entry {
        name: "Calculator",
        glyph: "=",
        color: 0xff9f0a,
        create: || {
            Box::new(ImperativeAdapter::new(ViewAdapter::new(
                calculator::Calculator::new(),
            )))
        },
    },
    Entry {
        name: "Cards",
        glyph: "3D",
        color: 0x3d5a80,
        create: || {
            Box::new(ImperativeAdapter::new(
                ViewAdapter::new(cards::Cards::new()),
            ))
        },
    },
    Entry {
        name: "Controls",
        glyph: "\u{2261}",
        color: 0x5e5ce6,
        create: || {
            Box::new(ImperativeAdapter::new(ViewAdapter::new(
                controls::Controls::new(),
            )))
        },
    },
    Entry {
        name: "List",
        glyph: "\u{2195}",
        color: 0x30a2c7,
        create: || Box::new(ImperativeAdapter::new(ViewAdapter::new(list::List::new()))),
    },
];

/// What the launcher's widgets send.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Msg {
    /// Icon `index` was tapped.
    Open(usize),
    /// The Home button was tapped.
    Home,
    /// The copy of a closing app's icon was tapped: it lies over the icon
    /// until the app is removed, and a press there is meant for the icon.
    Reopen,
}

/// An app shrinking back into its icon.
struct Closing {
    /// Which entry is closing.
    index: usize,
    /// When the animation is over and the app can be removed. The viewer
    /// does not report finished animations, so this is the launcher's own
    /// estimate.
    until: Instant,
}

/// The launcher's widgets, made when it starts.
#[derive(Clone, Copy)]
struct Parts {
    screen: WidgetRef<Screen>,
    home: WidgetRef<HomeScreen>,
    /// Behind the icons.
    particles: WidgetRef<Particles>,
    zoom: WidgetRef<Zoom>,
    /// The copy of the opening or closing app's icon, inside `zoom`.
    copy: LayerId,
    /// Where apps run.
    slot: WidgetRef<AppView>,
    bar: WidgetRef<Stack>,
    title: WidgetRef<Label>,
}

#[derive(Default)]
pub struct Launcher {
    parts: Option<Parts>,
    icons: Vec<WidgetRef<Icon>>,
    /// Which entry is running.
    running: Option<usize>,
    closing: Option<Closing>,
}

impl Launcher {
    pub fn new() -> Self {
        Launcher::default()
    }

    /// The name of the running app, if any.
    #[cfg(test)]
    fn running(&self) -> Option<&'static str> {
        self.running.map(|index| ENTRIES[index].name)
    }

    fn parts(&self) -> Parts {
        self.parts.expect("started")
    }

    /// Opens app `index`, growing it out of its icon.
    fn open(&mut self, cx: &mut Cx<'_, Msg>, index: usize) {
        // An app still closing goes at once: the slot holds one app.
        self.finish_closing(cx);
        self.place_particles(cx, false);
        let parts = self.parts();
        cx.get(parts.particles).burst();
        let entry = &ENTRIES[index];
        let viewport = cx.viewport();
        let slot_frame = slot_frame(viewport);
        let tile = tile_rect(viewport, index);
        cx.get(parts.slot).start((entry.create)());
        self.running = Some(index);
        cx.get(parts.title).set_text(entry.name);

        let zoom = Transition::new(OPEN_MS, ZOOM_EASING);
        // The app starts the size of the icon and fades in over the copy of
        // the icon, which grows from the icon to fill the slot.
        cx.animate_from(
            parts.slot,
            Style::new().transform(fit(slot_frame, tile)),
            Style::new().transform(Transform::IDENTITY),
            zoom,
        );
        cx.animate_from(
            parts.slot,
            Style::new().opacity(0.0),
            Style::new().opacity(1.0),
            Transition::new(OPEN_MS / 2, easing::EASE_OUT).delay(OPEN_MS / 6),
        );
        let ui = cx.ui();
        ui.set(
            parts.copy,
            Props::new()
                .background_color(hex(entry.color))
                .text(glyph_text(entry.glyph))
                .opacity(ICON_OPACITY),
        );
        ui.animate_from(
            parts.copy,
            Props::new().frame(tile).corner_radius(TILE_CORNER_RADIUS),
            Props::new().frame(slot_frame).corner_radius(0.0),
            zoom,
        );
        // Once the app covers it, the copy goes.
        ui.animate(
            parts.copy,
            Props::new().opacity(0.0),
            Transition::new(1, easing::LINEAR).delay(OPEN_MS),
        );
        // The home screen comes toward the viewer as it fades, centered on
        // the icon, as if the viewer were flying into it.
        cx.animate(
            parts.home,
            Style::new()
                .transform(home_transform(viewport, tile, HOME_ZOOM))
                .opacity(0.0),
            Transition::new(OPEN_MS, ZOOM_EASING),
        );
        cx.animate(
            parts.bar,
            Style::new().opacity(1.0),
            Transition::new(OPEN_MS / 2, easing::EASE_OUT).delay(OPEN_MS / 3),
        );
    }

    /// Returns to the home screen, shrinking the app back into its icon.
    fn go_home(&mut self, cx: &mut Cx<'_, Msg>) {
        let Some(index) = self.running.take() else {
            return;
        };
        self.place_particles(cx, true);
        let parts = self.parts();
        cx.get(parts.particles).gather(CLOSE_MS);
        let viewport = cx.viewport();
        let slot_frame = slot_frame(viewport);
        let tile = tile_rect(viewport, index);
        let zoom = Transition::new(CLOSE_MS, ZOOM_EASING);
        // Hidden layers are not hit, so once the animations end the empty
        // slot and the bar do not catch presses meant for the icons.
        cx.animate(
            parts.slot,
            Style::new().transform(fit(slot_frame, tile)),
            zoom,
        );
        cx.animate(
            parts.slot,
            Style::new().opacity(0.0),
            Transition::new(CLOSE_MS / 2, easing::EASE_IN),
        );
        // The copy is the icon again by the time the app is gone, and the
        // icon beneath it looks the same. It starts from what is on screen,
        // in case the app was still opening, and from the slot, in case the
        // viewport changed since.
        let ui = cx.ui();
        ui.set(parts.copy, Props::new().opacity(1.0));
        ui.animate_from(
            parts.copy,
            Props::new().frame(slot_frame),
            Props::new()
                .frame(tile)
                .corner_radius(TILE_CORNER_RADIUS)
                .opacity(ICON_OPACITY),
            zoom,
        );
        cx.animate(
            parts.home,
            Style::new()
                .transform(home_transform(viewport, tile, 1.0))
                .opacity(1.0),
            zoom,
        );
        cx.animate(
            parts.bar,
            Style::new().opacity(0.0),
            Transition::new(CLOSE_MS / 3, easing::EASE_IN),
        );
        self.closing = Some(Closing {
            index,
            until: Instant::now() + Duration::from_millis(CLOSE_MS.into()),
        });
    }

    /// Removes the closing app, if any, and the copy of its icon.
    fn finish_closing(&mut self, cx: &mut Cx<'_, Msg>) {
        if self.closing.take().is_some() {
            let parts = self.parts();
            cx.get(parts.slot).stop();
            cx.ui().set(parts.copy, Props::new().opacity(0.0));
        }
    }

    /// Puts the particles behind the icons, or above everything but the
    /// bar, where they can fly over an opening app.
    fn place_particles(&self, cx: &mut Cx<'_, Msg>, behind_icons: bool) {
        let parts = self.parts();
        let (home, zoom, slot, bar, particles) = (
            parts.home.id(),
            parts.zoom.id(),
            parts.slot.id(),
            parts.bar.id(),
            parts.particles.id(),
        );
        if behind_icons {
            let home_children: Vec<WidgetId> = std::iter::once(particles)
                .chain(self.icons.iter().map(|icon| icon.id()))
                .collect();
            cx.set_children(home, &home_children);
            cx.set_children(parts.screen, &[home, zoom, slot, bar]);
        } else {
            cx.set_children(parts.screen, &[home, zoom, slot, particles, bar]);
        }
    }
}

/// Where apps run: below the bar, in a viewport `width` by `height`.
fn slot_frame((width, height): (f32, f32)) -> Rect {
    rect(0.0, BAR_HEIGHT, width, (height - BAR_HEIGHT).max(0.0))
}

/// Where the tile of icon `index` is in a viewport `width` wide.
fn tile_rect((width, _): (f32, f32), index: usize) -> Rect {
    let (x, y) = grid_positions(width, ENTRIES.len())[index];
    rect(x, y, TILE_SIZE, TILE_SIZE)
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

/// The home screen, filling a viewport `width` by `height`, scaled by
/// `scale` about the center of `tile`.
fn home_transform((width, height): (f32, f32), tile: Rect, scale: f32) -> Transform {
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

impl ImperativeApp for Launcher {
    type Message = Msg;

    fn start(&mut self, cx: &mut Cx<'_, Msg>) -> WidgetId {
        let home = cx.add(HomeScreen);
        cx.set_sizing(home, Sizing::FILL);
        self.icons = (0..ENTRIES.len())
            .map(|index| cx.add(Icon::new(index)))
            .collect();
        let particles = cx.add(Particles::new(PARTICLE_COUNT, &PARTICLE_COLORS, 1));
        cx.set_sizing(particles, Sizing::FILL);

        let zoom = cx.add(Zoom::default());
        let copy = cx.widgets().widget(zoom).copy();
        let slot = cx.add(AppView::new());
        cx.set_style(slot, Style::new().opacity(0.0));
        let title = cx.add(
            Label::new("")
                .font(Font::new("sans-serif", 17.0).weight(600))
                .align(HorizontalAlignment::Center)
                .color(hex(BAR_TEXT_COLOR)),
        );
        cx.set_sizing(title, Sizing::new(Length::Fill, Length::Fill));
        let home_button = cx.add(HomeButton::default());
        let bar = cx.add(Stack::new().align(Align::Start, Align::Start));
        cx.set_style(
            bar,
            Style::new().background_color(hex(BAR_COLOR)).opacity(0.0),
        );
        cx.set_children(bar, &[title.id(), home_button.id()]);

        let screen = cx.add(Screen {
            bar: bar.id(),
            slot: slot.id(),
        });
        cx.set_style(
            screen,
            Style::new()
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
        self.parts = Some(Parts {
            screen,
            home,
            particles,
            zoom,
            copy,
            slot,
            bar,
            title,
        });
        self.place_particles(cx, true);
        screen.id()
    }

    fn update(&mut self, cx: &mut Cx<'_, Msg>, message: Msg) {
        match message {
            Msg::Open(index) if self.running.is_none() => self.open(cx, index),
            Msg::Home => self.go_home(cx),
            Msg::Reopen => {
                if let Some(closing) = &self.closing {
                    let index = closing.index;
                    self.open(cx, index);
                }
            }
            Msg::Open(_) => {}
        }
    }

    fn tick_interval(&self) -> Option<Duration> {
        self.closing.as_ref().map(|_| CLOSING_TICK)
    }

    fn tick(&mut self, cx: &mut Cx<'_, Msg>) {
        if self
            .closing
            .as_ref()
            .is_some_and(|closing| Instant::now() >= closing.until)
        {
            self.finish_closing(cx);
        }
    }
}

#[cfg(test)]
mod tests;
