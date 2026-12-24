//! The home screen: a grid of app icons, built from widgets. Tapping an icon
//! runs the app below a bar whose Home button returns to the grid. Apps run
//! in an `AppView`, inside the launcher's own scene graph, so the launcher
//! stays in control of the screen.
//!
//! The demos are in a folder, as on a tablet: its icon shows a small tile
//! for each app in it, and tapping it opens a panel with their icons over
//! the dimmed home screen. A tap outside the panel closes it. The folder
//! stays open under an app opened from it, so Home returns to it.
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
//! display runs all of it; the launcher sends nothing while it plays.
//!
//! An icon that the pointer enters swells by a tenth and wobbles back like
//! jelly, a timeline of keyframes that the display plays. Only a pointer over
//! an icon lights its glass, a hovering mouse or a dragging finger, since
//! the protocol reports both as movement: the light
//! comes in from the pointer's side of the icon's center, at an angle that
//! grows with the pointer's distance from it, and the dome's highlight moves
//! to where a dome would reflect it. The display reports the pointer's
//! movement and the launcher answers, so this lags by a round trip; the
//! highlight glides toward each new place to hide the steps.

use std::time::Duration;

use viewwire_sdk::widgets::{
    Align, AnyView, AppView, Commands, Keyed, Label, Length, Particles, Sizing, Stack, Style, View,
    ViewExt,
};
use viewwire_sdk::{
    App, BlendMode, Color, CubicBezier, Font, Gradient, HorizontalAlignment, IntoSceneGraphApp,
    Keyframes, LayerId, PointerPhase, Props, Rect, RemoteApp, SceneGraphApp, SceneProxy,
    SubtreeEffect, Text, Transform, Transition, brighter, easing, hex, rect, rgba,
};

use crate::process::ProcessLink;
use crate::{calculator, cards, controls, list};

mod glass;
mod parts;

use glass::*;
use parts::*;

const BACKGROUND_COLOR: u32 = 0x161a21;
/// The Andromeda galaxy behind everything, which the display downloads from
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
/// The size of each of four glyphs on a tile, and the space around the
/// four.
const QUAD_FONT_SIZE: f32 = 0.27 * TILE_SIZE;
const QUAD_INSET: f32 = 0.21 * TILE_SIZE;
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
/// How much the home screen grows toward the display as an app opens.
const HOME_ZOOM: f32 = 1.15;

/// What an icon shows on its tile.
#[derive(Clone, Copy)]
enum Face {
    /// One glyph, large.
    Glyph(&'static str),
    /// Four glyphs, in two rows of two.
    Quad([&'static str; 4]),
}

/// An app the launcher offers.
struct Entry {
    name: &'static str,
    /// What the icon shows.
    face: Face,
    color: u32,
    /// What the app is called on the command line: `--app` with this name
    /// runs it as a process of its own.
    id: &'static str,
    create: fn() -> Box<dyn SceneGraphApp>,
}

/// Runs the app called `id` in this process, for a host at the other end
/// of standard input. Returns `None` if there is no such app.
pub fn serve(id: &str) -> Option<std::io::Result<()>> {
    let entry = ENTRIES.iter().find(|entry| entry.id == id)?;
    Some(viewwire_sdk::serve::serve_on_stdin((entry.create)()))
}

/// The app at `index` of [`ENTRIES`], running in a process of its own if
/// `processes`. An app that cannot be started shows nothing.
fn start(index: usize, processes: bool) -> Box<dyn SceneGraphApp> {
    let entry = &ENTRIES[index];
    if !processes {
        return (entry.create)();
    }
    let link = std::env::current_exe().and_then(|program| {
        ProcessLink::spawn(std::process::Command::new(program).args(["--app", entry.id]))
    });
    match link {
        Ok(link) => Box::new(RemoteApp::new(link)),
        Err(error) => {
            eprintln!("cannot start {}: {error}", entry.name);
            Box::new(Nothing)
        }
    }
}

/// What is shown for an app that could not be started.
struct Nothing;

impl SceneGraphApp for Nothing {
    fn start(&mut self, _ui: &mut SceneProxy) {}
}

const ENTRIES: [Entry; 4] = [
    Entry {
        name: "Calculator",
        face: Face::Quad(["+", "\u{2212}", "\u{d7}", "\u{f7}"]),
        color: 0xff9f0a,
        id: "calculator",
        create: || calculator::Calculator::new().into_scene_graph_app(),
    },
    Entry {
        name: "Cards",
        face: Face::Glyph("3D"),
        color: 0x3d5a80,
        id: "cards",
        create: || cards::Cards::new().into_scene_graph_app(),
    },
    Entry {
        name: "Controls",
        face: Face::Glyph("\u{2261}"),
        color: 0x5e5ce6,
        id: "controls",
        create: || controls::Controls::new().into_scene_graph_app(),
    },
    Entry {
        name: "List",
        face: Face::Glyph("\u{2195}"),
        color: 0x30a2c7,
        id: "list",
        create: || list::List::new().into_scene_graph_app(),
    },
];

/// What an icon stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Item {
    /// The app at this index of [`ENTRIES`].
    App(usize),
    /// The folder of demos.
    Folder,
}

impl Item {
    fn name(self) -> &'static str {
        match self {
            Item::App(index) => ENTRIES[index].name,
            Item::Folder => FOLDER_NAME,
        }
    }

    /// The color of its tile.
    fn color(self) -> u32 {
        match self {
            Item::App(index) => ENTRIES[index].color,
            Item::Folder => FOLDER_COLOR,
        }
    }
}

/// The icons on the home screen, in order.
const HOME: [Item; 2] = [Item::App(0), Item::Folder];
const FOLDER_NAME: &str = "Demo";
/// The apps in the folder, in order.
const FOLDER_APPS: [usize; 3] = [1, 2, 3];
/// A gray glass, as a folder's tile is on a tablet.
const FOLDER_COLOR: u32 = 0x8a93a3;
/// The folder's panel when it is open: white glass over the dimmed home
/// screen.
const FOLDER_PANEL_COLOR: Color = rgba(1.0, 1.0, 1.0, 0.16);
const FOLDER_SCRIM_COLOR: Color = rgba(0.0, 0.0, 0.0, 0.45);
const FOLDER_PANEL_RADIUS: f32 = 0.36 * TILE_SIZE;
/// Space between the panel's edge and its icons.
const FOLDER_PADDING: f32 = 0.42 * TILE_SIZE;
/// At most this many icons in a row of the panel.
const FOLDER_COLUMNS: usize = 3;
/// The height of the folder's name above its panel.
const FOLDER_TITLE_HEIGHT: f32 = 0.7 * TILE_SIZE;
const FOLDER_TITLE_FONT_SIZE: f32 = 0.34 * TILE_SIZE;
const FOLDER_MS: u32 = 320;
/// The small tiles on the folder's icon: their size and the space between
/// them, two to a row, near the middle, where the glass bends them least.
const SMALL_TILE_SIZE: f32 = 0.26 * TILE_SIZE;
const SMALL_TILE_GAP: f32 = 0.08 * TILE_SIZE;

/// What the launcher's widgets and timers send.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Msg {
    /// The icon of app `index` was tapped.
    Open(usize),
    /// The folder's icon was tapped.
    OpenFolder,
    /// The open folder was tapped outside its panel.
    CloseFolder,
    /// The Home button was tapped.
    Home,
    /// The app of this opening ended by itself, as when its process exits.
    Exited(u64),
    /// The copy of a closing app's icon was tapped: it lies over the icon
    /// until the app is removed, and a press there is meant for the icon.
    Reopen,
    /// The app opened as number `opening` has shrunk back into its icon,
    /// and can be removed, unless it has been opened again since.
    Closed(u64),
}

/// The app in the slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Slot {
    /// Which entry it is.
    index: usize,
    /// How many apps had been opened when it opened, counting it, so that
    /// each opening gets new widgets, and a stale [`Msg::Closed`] is
    /// ignored.
    opening: u64,
    /// Whether it is shrinking back into its icon.
    closing: bool,
}

/// The parts of the screen, in the order they are drawn, as keys that
/// keep their widgets when the particles move in front of an app.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Part {
    Particles,
    Home,
    Folder,
    Zoom,
    Slot(u64),
    Bar,
}

/// The home screen, as a view of which app is open.
#[derive(Default)]
pub struct Launcher {
    viewport: (f32, f32),
    slot: Option<Slot>,
    /// How many apps have been opened.
    openings: u64,
    /// The last app opened: the bar keeps its name, and the home screen
    /// zooms about its icon, after it closes.
    last: Option<usize>,
    /// Whether the folder is open. It stays open under an app opened from
    /// it, so that Home returns to it.
    folder_open: bool,
    /// Whether each app runs as a process of its own, instead of inside
    /// this one.
    processes: bool,
}

impl Launcher {
    /// A launcher that runs its apps inside its own process.
    #[cfg(test)]
    pub fn new() -> Self {
        Launcher::default()
    }

    /// A launcher that runs each app as a child process.
    pub fn with_processes() -> Self {
        Launcher {
            processes: true,
            ..Launcher::default()
        }
    }

    /// The name of the running app, if any.
    #[cfg(test)]
    fn running(&self) -> Option<&'static str> {
        self.running_index().map(|index| ENTRIES[index].name)
    }

    /// Whether an app is shrinking back into its icon.
    #[cfg(test)]
    fn closing(&self) -> bool {
        self.slot.is_some_and(|slot| slot.closing)
    }

    fn running_index(&self) -> Option<usize> {
        self.slot
            .filter(|slot| !slot.closing)
            .map(|slot| slot.index)
    }

    /// Opens app `index`, unless one is running. An app still closing
    /// goes at once: the slot holds one app.
    fn open(&mut self, index: usize) {
        if self.running_index().is_none() {
            self.openings += 1;
            self.slot = Some(Slot {
                index,
                opening: self.openings,
                closing: false,
            });
            self.last = Some(index);
        }
    }

    /// The home screen, which comes toward the display as it fades while an
    /// app runs, centered on the app's icon, as if the display were flying
    /// into it.
    fn home(&self) -> impl View<Msg> + use<> {
        let icons: Vec<Icon> = HOME
            .iter()
            .enumerate()
            .map(|(order, &item)| Icon::new(item, order))
            .collect();
        let running = self.running_index().is_some();
        let style = match self.last {
            None => Style::new(),
            Some(index) => {
                let tile = tile_rect(self.viewport, index);
                let (scale, opacity) = if running {
                    (HOME_ZOOM, 0.0)
                } else {
                    (1.0, 1.0)
                };
                Style::new()
                    .transform(home_transform(self.viewport, tile, scale))
                    .opacity(opacity)
            }
        };
        let transition = if running {
            Transition::new(OPEN_MS, ZOOM_EASING)
        } else {
            Transition::new(CLOSE_MS, ZOOM_EASING)
        };
        HomeScreen
            .sizing(Sizing::FILL)
            .style(style)
            .animate(transition)
            .children(icons)
    }

    /// The open folder, over the home screen, which it dims: its name, and
    /// below it a panel with the icons of its apps, which grows out of the
    /// folder's icon and shrinks back into it. While an app runs it comes
    /// toward the display and fades as the home screen does, so that Home
    /// returns to the open folder.
    fn folder(&self) -> impl View<Msg> + use<> {
        let running = self.running_index().is_some();
        let shown = self.folder_open && !running;
        let mut style = Style::new()
            .background_color(FOLDER_SCRIM_COLOR)
            .opacity(if shown { 1.0 } else { 0.0 });
        if let Some(index) = self.last.filter(|_| self.folder_open) {
            let scale = if running { HOME_ZOOM } else { 1.0 };
            style = style.transform(home_transform(
                self.viewport,
                tile_rect(self.viewport, index),
                scale,
            ));
        }
        let transition = if running {
            Transition::new(OPEN_MS, ZOOM_EASING)
        } else if self.slot.is_some() {
            Transition::new(CLOSE_MS, ZOOM_EASING)
        } else {
            Transition::new(FOLDER_MS, ZOOM_EASING)
        };
        let closed = fit(
            folder_panel(self.viewport),
            home_tile_rect(self.viewport, Item::Folder),
        );
        let title = Label::new(FOLDER_NAME)
            .font(Font::new("sans-serif", FOLDER_TITLE_FONT_SIZE).weight(600))
            .align(HorizontalAlignment::Center)
            .color(hex(0xffffff));
        let icons: Vec<Icon> = FOLDER_APPS
            .iter()
            .enumerate()
            .map(|(order, &index)| Icon::new(Item::App(index), order))
            .collect();
        let panel = FolderPanel
            .style(
                Style::new()
                    .background_color(FOLDER_PANEL_COLOR)
                    .corner_radius(FOLDER_PANEL_RADIUS)
                    .transform(if self.folder_open {
                        Transform::IDENTITY
                    } else {
                        closed
                    }),
            )
            .animate(Transition::new(FOLDER_MS, ZOOM_EASING))
            .children(icons);
        FolderScreen::default()
            .sizing(Sizing::FILL)
            .style(style)
            .animate(transition)
            .children((title, panel))
    }

    /// The copy of the app's icon, which grows with an opening app and
    /// shrinks with a closing one.
    fn zoom(&self) -> Zoom {
        let motion = match self.slot {
            None => CopyMotion::Hidden,
            Some(slot) => {
                let tile = tile_rect(self.viewport, slot.index);
                let slot_frame = slot_frame(self.viewport);
                CopyMotion::Moving {
                    opening: slot.opening,
                    index: slot.index,
                    closing: slot.closing,
                    tile,
                    slot: slot_frame,
                }
            }
        };
        Zoom::new(motion)
    }

    /// The app in the slot: it grows out of its icon, the size of the icon
    /// at first, and fades in over the copy of the icon, and shrinks back
    /// and fades out when it closes. Hidden layers are not hit, so once it
    /// has faded out it does not catch presses meant for the icons.
    fn slot(&self, slot: Slot) -> impl View<Msg> + use<> {
        let fit = fit(
            slot_frame(self.viewport),
            tile_rect(self.viewport, slot.index),
        );
        let (transform, zoom, opacity, fade) = if slot.closing {
            (
                fit,
                Transition::new(CLOSE_MS, ZOOM_EASING),
                0.0,
                Transition::new(CLOSE_MS / 2, easing::EASE_IN),
            )
        } else {
            (
                Transform::IDENTITY,
                Transition::new(OPEN_MS, ZOOM_EASING),
                1.0,
                Transition::new(OPEN_MS / 2, easing::EASE_OUT).delay(OPEN_MS / 6),
            )
        };
        let (index, processes) = (slot.index, self.processes);
        let app = AppView::running(move || start(index, processes))
            .on_exit(Msg::Exited(slot.opening))
            .sizing(Sizing::FILL)
            .style(Style::new().transform(transform))
            .animate(zoom)
            .enter_from(Style::new().transform(fit));
        Stack::new()
            .sizing(Sizing::FILL)
            .style(Style::new().opacity(opacity))
            .animate(fade)
            .enter_from(Style::new().opacity(0.0))
            .children(app)
    }

    /// The bar across the top, with the app's name and the Home button,
    /// shown while an app runs.
    fn bar(&self) -> impl View<Msg> + use<> {
        let name = self.last.map_or("", |index| ENTRIES[index].name);
        let (opacity, transition) = if self.running_index().is_some() {
            (
                1.0,
                Transition::new(OPEN_MS / 2, easing::EASE_OUT).delay(OPEN_MS / 3),
            )
        } else {
            (0.0, Transition::new(CLOSE_MS / 3, easing::EASE_IN))
        };
        let title = Label::new(name)
            .font(Font::new("sans-serif", 17.0).weight(600))
            .align(HorizontalAlignment::Center)
            .color(hex(BAR_TEXT_COLOR))
            .sizing(Sizing::new(Length::Fill, Length::Fill));
        Stack::new()
            .align(Align::Start, Align::Start)
            .style(
                Style::new()
                    .background_color(hex(BAR_COLOR))
                    .opacity(opacity),
            )
            .animate(transition)
            .children((title, HomeButton::default()))
    }
}

/// Where apps run: below the bar, in a viewport `width` by `height`.
fn slot_frame((width, height): (f32, f32)) -> Rect {
    rect(0.0, BAR_HEIGHT, width, (height - BAR_HEIGHT).max(0.0))
}

/// Where the tile of app `index`'s icon is in a viewport: on the home
/// screen, or in the folder's panel.
fn tile_rect(viewport: (f32, f32), index: usize) -> Rect {
    match FOLDER_APPS.iter().position(|&app| app == index) {
        Some(position) => folder_tile_rect(viewport, position),
        None => home_tile_rect(viewport, Item::App(index)),
    }
}

/// Where the tile of `item`'s icon is on the home screen.
fn home_tile_rect((width, _): (f32, f32), item: Item) -> Rect {
    let place = HOME
        .iter()
        .position(|&other| other == item)
        .expect("on the home screen");
    let (x, y) = grid_positions(width, HOME.len())[place];
    rect(x, y, TILE_SIZE, TILE_SIZE)
}

/// How many icons the folder's panel has in a row, in a viewport `width`
/// wide: up to [`FOLDER_COLUMNS`], fewer on a narrow screen.
fn folder_columns(width: f32) -> usize {
    let available = (width - 2.0 * FOLDER_PADDING).max(0.0);
    let fit = ((available + COLUMN_GAP) / (TILE_SIZE + COLUMN_GAP)).floor() as usize;
    fit.clamp(1, FOLDER_COLUMNS.min(FOLDER_APPS.len()))
}

/// The folder's panel, in the middle of the viewport.
fn folder_panel((width, height): (f32, f32)) -> Rect {
    let columns = folder_columns(width);
    let rows = FOLDER_APPS.len().div_ceil(columns);
    let panel_width =
        2.0 * FOLDER_PADDING + columns as f32 * TILE_SIZE + (columns - 1) as f32 * COLUMN_GAP;
    let panel_height = 2.0 * FOLDER_PADDING
        + rows as f32 * (TILE_SIZE + LABEL_HEIGHT)
        + (rows - 1) as f32 * ROW_GAP;
    rect(
        ((width - panel_width) / 2.0).max(0.0),
        ((height - panel_height) / 2.0).max(FOLDER_TITLE_HEIGHT),
        panel_width,
        panel_height,
    )
}

/// Where the tile of the folder's icon number `position` is in a viewport,
/// while the folder is open.
fn folder_tile_rect(viewport: (f32, f32), position: usize) -> Rect {
    let panel = folder_panel(viewport);
    let columns = folder_columns(viewport.0);
    let (row, column) = (position / columns, position % columns);
    rect(
        panel.x + FOLDER_PADDING + column as f32 * (TILE_SIZE + COLUMN_GAP),
        panel.y + FOLDER_PADDING + row as f32 * (TILE_SIZE + LABEL_HEIGHT + ROW_GAP),
        TILE_SIZE,
        TILE_SIZE,
    )
}

/// The small tiles on the folder's icon, one per app in the folder, in its
/// color, two to a row.
fn small_tiles(ui: &mut SceneProxy) -> Vec<LayerId> {
    let inset = (TILE_SIZE - 2.0 * SMALL_TILE_SIZE - SMALL_TILE_GAP) / 2.0;
    let pitch = SMALL_TILE_SIZE + SMALL_TILE_GAP;
    FOLDER_APPS
        .iter()
        .enumerate()
        .map(|(position, &index)| {
            let (row, column) = ((position / 2) as f32, (position % 2) as f32);
            ui.create_layer(
                Props::new()
                    .frame(rect(
                        inset + column * pitch,
                        inset + row * pitch,
                        SMALL_TILE_SIZE,
                        SMALL_TILE_SIZE,
                    ))
                    .background_color(hex(ENTRIES[index].color))
                    .corner_radius(0.225 * SMALL_TILE_SIZE)
                    .pointer_transparent(true),
            )
        })
        .collect()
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
    // Displays reject infinite scales, so an empty slot is treated as tiny.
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

/// The layers of a face's glyphs, white, within a square the size of a
/// tile at the origin of the layer they are put in.
fn glyph_layers(ui: &mut SceneProxy, face: Face) -> Vec<LayerId> {
    let mut glyph = |text: &str, size: f32, frame: Rect| {
        ui.create_layer(
            Props::new()
                .frame(frame)
                .text(
                    Text::new(text)
                        .font(Font::new("sans-serif", size).weight(700))
                        .align(HorizontalAlignment::Center),
                )
                .text_color(hex(0xffffff))
                .pointer_transparent(true),
        )
    };
    match face {
        Face::Glyph(text) => vec![glyph(
            text,
            GLYPH_FONT_SIZE,
            rect(0.0, 0.0, TILE_SIZE, TILE_SIZE),
        )],
        Face::Quad(texts) => {
            let cell = (TILE_SIZE - 2.0 * QUAD_INSET) / 2.0;
            texts
                .iter()
                .enumerate()
                .map(|(index, text)| {
                    let (row, column) = ((index / 2) as f32, (index % 2) as f32);
                    let frame = rect(
                        QUAD_INSET + column * cell,
                        QUAD_INSET + row * cell,
                        cell,
                        cell,
                    );
                    glyph(text, QUAD_FONT_SIZE, frame)
                })
                .collect()
        }
    }
}

impl Launcher {
    /// Starts shrinking the open app back into its icon.
    fn close(&mut self, commands: &mut Commands<Msg>) {
        if let Some(slot) = self.slot.as_mut().filter(|slot| !slot.closing) {
            slot.closing = true;
            // The display does not report finished animations, so this is
            // the launcher's own estimate.
            commands.after(
                Duration::from_millis(CLOSE_MS.into()),
                Msg::Closed(slot.opening),
            );
        }
    }
}

impl App for Launcher {
    type Message = Msg;

    fn update(&mut self, message: Msg, commands: &mut Commands<Msg>) {
        match message {
            Msg::Open(index) => self.open(index),
            Msg::OpenFolder => self.folder_open = true,
            Msg::CloseFolder => self.folder_open = false,
            Msg::Reopen => {
                if let Some(slot) = self.slot.filter(|slot| slot.closing) {
                    self.open(slot.index);
                }
            }
            Msg::Home => self.close(commands),
            Msg::Exited(opening) => {
                if self.slot.is_some_and(|slot| slot.opening == opening) {
                    self.close(commands);
                }
            }
            Msg::Closed(opening) => {
                if self
                    .slot
                    .is_some_and(|slot| slot.closing && slot.opening == opening)
                {
                    self.slot = None;
                }
            }
        }
    }

    fn viewport_changed(&mut self, viewport: (f32, f32)) {
        self.viewport = viewport;
    }

    /// Behind the icons, the particles drift; when an app opens, they move
    /// above it, under the bar, and burst, and when it closes they move
    /// back and gather.
    fn view(&self) -> impl View<Msg> + use<> {
        let scattered = self.running_index().is_some();
        let particles = Particles::new(PARTICLE_COUNT, &PARTICLE_COLORS, 1)
            .scattered(scattered)
            .gather_ms(CLOSE_MS)
            .sizing(Sizing::FILL);
        let mut parts: Vec<(Part, AnyView<Msg>)> = vec![
            (Part::Home, AnyView::new(self.home())),
            (Part::Folder, AnyView::new(self.folder())),
            (Part::Zoom, AnyView::new(self.zoom())),
        ];
        if let Some(slot) = self.slot {
            parts.push((Part::Slot(slot.opening), AnyView::new(self.slot(slot))));
        }
        let particles = (Part::Particles, AnyView::new(particles));
        if scattered {
            parts.push(particles);
        } else {
            parts.insert(0, particles);
        }
        let slot_index = parts
            .iter()
            .position(|(part, _)| matches!(part, Part::Slot(_)));
        parts.push((Part::Bar, AnyView::new(self.bar())));
        Screen { slot: slot_index }
            .style(
                Style::new()
                    .background_color(hex(BACKGROUND_COLOR))
                    .background_image(BACKGROUND_IMAGE)
                    // Darker toward the edges, so that the galaxy stays
                    // behind the icons and the particles.
                    .background_gradient(
                        Gradient::radial([0.5, 0.45], [0.8, 0.8])
                            .stop(0.0, rgba(0.0, 0.0, 0.0, 0.15))
                            .stop(1.0, rgba(0.0, 0.0, 0.0, 0.6)),
                    ),
            )
            .children(Keyed::new(parts))
    }
}

#[cfg(test)]
mod tests;
