//! The launcher's own widgets: the screen and the home screen, which lay out
//! their children their own way, the icons, the copy of an icon that grows
//! into an app, and the Home button.

use viewwire_sdk::widgets::{
    Constraints, EventCx, LayoutCx, OneWidget, Press, PressChange, Response, Size, Widget,
    WidgetId, WidgetMut, WidgetPointer, WidgetView,
};

use super::*;

/// Fills the viewport, and lays out its children as the launcher needs: the
/// last, the bar, across the top, the slot for apps below it, and
/// everything else over the whole screen.
pub(super) struct Screen {
    /// Which child is the slot, if there is one.
    pub(super) slot: Option<usize>,
}

impl Screen {
    fn frame(&self, index: usize, count: usize, size: Size) -> Rect {
        if index + 1 == count {
            rect(0.0, 0.0, size.width, BAR_HEIGHT)
        } else if Some(index) == self.slot {
            slot_frame((size.width, size.height))
        } else {
            rect(0.0, 0.0, size.width, size.height)
        }
    }
}

impl Widget<Msg> for Screen {
    fn measure(&mut self, cx: &mut LayoutCx<'_, Msg>, constraints: Constraints) -> Size {
        let size = constraints.max;
        let children = cx.children();
        for (index, &child) in children.iter().enumerate() {
            let frame = self.frame(index, children.len(), size);
            cx.measure(
                child,
                Constraints::tight(Size::new(frame.width, frame.height)),
            );
        }
        size
    }

    fn place(&mut self, cx: &mut LayoutCx<'_, Msg>, size: Size) {
        let children = cx.children();
        for (index, &child) in children.iter().enumerate() {
            let frame = self.frame(index, children.len(), size);
            cx.place(child, frame.x, frame.y);
        }
    }
}

impl OneWidget for Screen {}

impl WidgetView<Msg> for Screen {
    type Widget = Screen;

    fn make_widget(&self) -> Screen {
        Screen { slot: self.slot }
    }

    fn reconcile_widget(&self, previous: &Self, widget: &mut WidgetMut<'_, Screen, Msg>) {
        if self.slot != previous.slot {
            widget.widget().slot = self.slot;
            widget.request_layout();
        }
    }
}

/// The home screen: icons in rows from the top left, as
/// [`grid_positions`] places them.
pub(super) struct HomeScreen;

impl Widget<Msg> for HomeScreen {
    fn measure(&mut self, cx: &mut LayoutCx<'_, Msg>, constraints: Constraints) -> Size {
        let size = constraints.max;
        for child in cx.children() {
            cx.measure(child, Constraints::loose(size));
        }
        size
    }

    fn place(&mut self, cx: &mut LayoutCx<'_, Msg>, size: Size) {
        let icons: Vec<WidgetId> = cx.children();
        for (child, (x, y)) in icons.iter().zip(grid_positions(size.width, icons.len())) {
            cx.place(*child, x, y);
        }
    }
}

impl OneWidget for HomeScreen {}

impl WidgetView<Msg> for HomeScreen {
    type Widget = HomeScreen;

    fn make_widget(&self) -> HomeScreen {
        HomeScreen
    }

    fn reconcile_widget(&self, _previous: &Self, _widget: &mut WidgetMut<'_, HomeScreen, Msg>) {}
}

/// Covers the home screen while the folder is open: its children are the
/// folder's name and its panel, which it places in the middle. A tap
/// outside the panel sends [`Msg::CloseFolder`].
#[derive(Default)]
pub(super) struct FolderScreen {
    press: Press,
}

impl Widget<Msg> for FolderScreen {
    fn measure(&mut self, cx: &mut LayoutCx<'_, Msg>, constraints: Constraints) -> Size {
        let size = constraints.max;
        let panel = folder_panel((size.width, size.height));
        let children = cx.children();
        cx.measure(
            children[0],
            Constraints::tight(Size::new(size.width, FOLDER_TITLE_HEIGHT)),
        );
        cx.measure(
            children[1],
            Constraints::tight(Size::new(panel.width, panel.height)),
        );
        size
    }

    fn place(&mut self, cx: &mut LayoutCx<'_, Msg>, size: Size) {
        let panel = folder_panel((size.width, size.height));
        let children = cx.children();
        cx.place(children[0], 0.0, panel.y - FOLDER_TITLE_HEIGHT);
        cx.place(children[1], panel.x, panel.y);
    }

    fn pointer(&mut self, cx: &mut EventCx<'_, Msg>, event: &WidgetPointer) -> Response {
        match self.press.pointer(event) {
            Some(PressChange::Pressed) => Response::Capture,
            Some(PressChange::Released { tapped }) => {
                let (width, height) = cx.ui().viewport();
                let panel = folder_panel((width, height));
                let inside = (panel.x..panel.x + panel.width).contains(&event.x)
                    && (panel.y..panel.y + panel.height).contains(&event.y);
                if tapped && !inside {
                    cx.send(Msg::CloseFolder);
                }
                Response::Handled
            }
            None => Response::Ignored,
        }
    }
}

impl OneWidget for FolderScreen {}

impl WidgetView<Msg> for FolderScreen {
    type Widget = FolderScreen;

    fn make_widget(&self) -> FolderScreen {
        FolderScreen::default()
    }

    fn reconcile_widget(&self, _previous: &Self, _widget: &mut WidgetMut<'_, FolderScreen, Msg>) {}
}

/// The folder's panel: the icons of its apps in rows, as
/// [`folder_tile_rect`] places them on the screen.
pub(super) struct FolderPanel;

impl Widget<Msg> for FolderPanel {
    fn measure(&mut self, cx: &mut LayoutCx<'_, Msg>, constraints: Constraints) -> Size {
        let size = constraints.max;
        for child in cx.children() {
            cx.measure(child, Constraints::loose(size));
        }
        size
    }

    fn place(&mut self, cx: &mut LayoutCx<'_, Msg>, _size: Size) {
        let viewport = cx.ui().viewport();
        let panel = folder_panel(viewport);
        for (position, child) in cx.children().into_iter().enumerate() {
            let tile = folder_tile_rect(viewport, position);
            cx.place(child, tile.x - panel.x, tile.y - panel.y);
        }
    }
}

impl OneWidget for FolderPanel {}

impl WidgetView<Msg> for FolderPanel {
    type Widget = FolderPanel;

    fn make_widget(&self) -> FolderPanel {
        FolderPanel
    }

    fn reconcile_widget(&self, _previous: &Self, _widget: &mut WidgetMut<'_, FolderPanel, Msg>) {}
}

/// The layers of an icon, made when it is mounted.
pub(super) struct IconLayers {
    /// The glass tile; the label is beneath it.
    pub(super) tile: LayerId,
    /// The dome's reflection of the light, which follows a hovering pointer.
    pub(super) dome: LayerId,
    /// The light the dome focuses on the far side, which moves with it.
    pub(super) caustic: LayerId,
}

/// The icon of an app or of the folder: a glass tile with the app's
/// glyphs, or small tiles for the apps in the folder, and its name below.
/// It sends [`Msg::Open`] or [`Msg::OpenFolder`] when tapped, and lights
/// up and wobbles under the pointer (see `glass.rs`).
pub(super) struct Icon {
    pub(super) item: Item,
    /// Its place among the icons shown with it, which staggers the band
    /// of light that sweeps across them.
    order: usize,
    pub(super) layers: Option<IconLayers>,
    pub(super) press: Press,
    /// Whether the pointer is over the tile, lighting it.
    pub(super) hovered: bool,
}

impl Icon {
    pub(super) fn new(item: Item, order: usize) -> Icon {
        Icon {
            item,
            order,
            layers: None,
            press: Press::new(),
            hovered: false,
        }
    }

    pub(super) fn layers(&self) -> &IconLayers {
        self.layers.as_ref().expect("mounted")
    }

    /// Shows the tile pressed or not.
    fn show_pressed(&self, ui: &mut SceneProxy, pressed: bool) {
        let opacity = if pressed {
            PRESSED_OPACITY * ICON_OPACITY
        } else {
            ICON_OPACITY
        };
        ui.set(self.layers().tile, Props::new().opacity(opacity));
    }
}

impl Widget<Msg> for Icon {
    fn mount(&mut self, ui: &mut SceneProxy, layer: LayerId) {
        let content = match self.item {
            Item::App(index) => glyph_layers(ui, ENTRIES[index].face),
            Item::Folder => small_tiles(ui),
        };
        let delay = self.order as u32 * SHINE_STAGGER_MS;
        let (tile, dome, caustic) = glass_tile(ui, self.item.color(), &content, delay);
        let label = ui.create_layer(
            Props::new()
                .frame(rect(0.0, TILE_SIZE, TILE_SIZE, LABEL_HEIGHT))
                .text(
                    Text::new(self.item.name())
                        .font(Font::new("sans-serif", LABEL_FONT_SIZE))
                        .align(HorizontalAlignment::Center),
                )
                .text_color(hex(LABEL_COLOR)),
        );
        ui.set_children(layer, &[tile, label]);
        self.layers = Some(IconLayers {
            tile,
            dome,
            caustic,
        });
    }

    fn measure(&mut self, _cx: &mut LayoutCx<'_, Msg>, _constraints: Constraints) -> Size {
        Size::new(TILE_SIZE, TILE_SIZE + LABEL_HEIGHT)
    }

    fn place(&mut self, _cx: &mut LayoutCx<'_, Msg>, _size: Size) {}

    fn pointer(&mut self, cx: &mut EventCx<'_, Msg>, event: &WidgetPointer) -> Response {
        if event.phase == PointerPhase::Move {
            // A hovering mouse or a dragging finger lights the glass.
            self.hover_at(cx.ui(), event.x, event.y);
            return Response::Handled;
        }
        match self.press.pointer(event) {
            Some(PressChange::Pressed) => {
                self.show_pressed(cx.ui(), true);
                Response::Capture
            }
            Some(PressChange::Released { tapped }) => {
                self.show_pressed(cx.ui(), false);
                if tapped {
                    cx.send(match self.item {
                        Item::App(index) => Msg::Open(index),
                        Item::Folder => Msg::OpenFolder,
                    });
                }
                Response::Handled
            }
            None => Response::Ignored,
        }
    }

    fn hover(&mut self, cx: &mut EventCx<'_, Msg>, inside: bool) {
        if !inside {
            self.unhover(cx.ui());
        }
    }
}

impl OneWidget for Icon {}

impl WidgetView<Msg> for Icon {
    type Widget = Icon;

    fn make_widget(&self) -> Icon {
        Icon::new(self.item, self.order)
    }

    fn reconcile_widget(&self, _previous: &Self, _widget: &mut WidgetMut<'_, Icon, Msg>) {}
}

/// What the copy of an icon is doing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum CopyMotion {
    Hidden,
    /// Growing from the `tile` of icon `index` to the `slot` with the app
    /// opened as number `opening`, and then hidden; or, if `closing`,
    /// shrinking back with it.
    Moving {
        opening: u64,
        index: usize,
        closing: bool,
        tile: Rect,
        slot: Rect,
    },
}

impl CopyMotion {
    /// What makes the copy move anew: not a change of viewport.
    fn key(&self) -> Option<(u64, bool)> {
        match *self {
            CopyMotion::Hidden => None,
            CopyMotion::Moving {
                opening, closing, ..
            } => Some((opening, closing)),
        }
    }

    /// Moves the `copy`, and with it its `glyphs`, a layer the size of a
    /// tile that stays in the middle of the copy and holds the layers in
    /// `old`, which are replaced by the glyphs of the icon copied.
    fn show(&self, ui: &mut SceneProxy, copy: LayerId, glyphs: LayerId, old: &mut Vec<LayerId>) {
        let CopyMotion::Moving {
            index,
            closing,
            tile,
            slot,
            ..
        } = *self
        else {
            ui.set(copy, Props::new().opacity(0.0));
            for layer in old.drain(..) {
                ui.remove(layer);
            }
            return;
        };
        let entry = &ENTRIES[index];
        ui.set(copy, Props::new().background_color(hex(entry.color)));
        let new = glyph_layers(ui, entry.face);
        ui.set_children(glyphs, &new);
        for layer in std::mem::replace(old, new) {
            ui.remove(layer);
        }
        // The glyphs keep their size in the middle of the copy.
        let middle = |of: Rect| {
            Props::new().frame(rect(
                (of.width - TILE_SIZE) / 2.0,
                (of.height - TILE_SIZE) / 2.0,
                TILE_SIZE,
                TILE_SIZE,
            ))
        };
        let (from, to, ms) = if closing {
            (slot, tile, CLOSE_MS)
        } else {
            (tile, slot, OPEN_MS)
        };
        ui.animate_from(
            glyphs,
            middle(from),
            middle(to),
            Transition::new(ms, ZOOM_EASING),
        );
        if closing {
            // The copy is the icon again by the time the app is gone, and
            // the icon beneath it looks the same. It starts from the slot,
            // in case the viewport changed since the app opened.
            ui.set(copy, Props::new().opacity(1.0));
            ui.animate_from(
                copy,
                Props::new().frame(slot),
                Props::new()
                    .frame(tile)
                    .corner_radius(TILE_CORNER_RADIUS)
                    .opacity(ICON_OPACITY),
                Transition::new(CLOSE_MS, ZOOM_EASING),
            );
        } else {
            ui.set(copy, Props::new().opacity(ICON_OPACITY));
            ui.animate_from(
                copy,
                Props::new().frame(tile).corner_radius(TILE_CORNER_RADIUS),
                Props::new().frame(slot).corner_radius(0.0),
                Transition::new(OPEN_MS, ZOOM_EASING),
            );
            // Once the app covers it, the copy goes.
            ui.animate(
                copy,
                Props::new().opacity(0.0),
                Transition::new(1, easing::LINEAR).delay(OPEN_MS),
            );
        }
    }
}

/// Holds the copy of an icon that grows into an opening app and shrinks
/// back with a closing one, as its view's [`CopyMotion`] says. It moves and
/// sizes the copy in screen coordinates, since the widget fills the screen;
/// the widget's own layer lets presses through. A press on the copy sends
/// [`Msg::Reopen`].
pub(super) struct Zoom {
    /// The copy, and the layer in it that holds its glyphs.
    copy: Option<(LayerId, LayerId)>,
    /// The glyphs' layers.
    glyphs: Vec<LayerId>,
    motion: CopyMotion,
    press: Press,
}

impl Zoom {
    pub(super) fn new(motion: CopyMotion) -> Zoom {
        Zoom {
            copy: None,
            glyphs: Vec::new(),
            motion,
            press: Press::new(),
        }
    }
}

impl OneWidget for Zoom {}

impl WidgetView<Msg> for Zoom {
    type Widget = Zoom;

    fn make_widget(&self) -> Zoom {
        Zoom::new(self.motion)
    }

    fn reconcile_widget(&self, previous: &Self, widget: &mut WidgetMut<'_, Zoom, Msg>) {
        if self.motion.key() != previous.motion.key() {
            let (zoom, ui) = widget.widget_and_ui();
            zoom.motion = self.motion;
            if let Some((copy, glyphs)) = zoom.copy {
                self.motion.show(ui, copy, glyphs, &mut zoom.glyphs);
            }
        }
    }
}

impl Widget<Msg> for Zoom {
    fn mount(&mut self, ui: &mut SceneProxy, layer: LayerId) {
        let copy = ui.create_layer(Props::new().opacity(0.0));
        let glyphs = ui.create_layer(Props::new().pointer_transparent(true));
        ui.set(layer, Props::new().pointer_transparent(true));
        ui.set_children(layer, &[copy]);
        ui.set_children(copy, &[glyphs]);
        self.copy = Some((copy, glyphs));
        if self.motion != CopyMotion::Hidden {
            self.motion.show(ui, copy, glyphs, &mut self.glyphs);
        }
    }

    fn measure(&mut self, _cx: &mut LayoutCx<'_, Msg>, constraints: Constraints) -> Size {
        constraints.max
    }

    fn place(&mut self, _cx: &mut LayoutCx<'_, Msg>, _size: Size) {}

    fn pointer(&mut self, cx: &mut EventCx<'_, Msg>, event: &WidgetPointer) -> Response {
        match self.press.pointer(event) {
            Some(PressChange::Pressed) => Response::Capture,
            Some(PressChange::Released { tapped }) => {
                if tapped {
                    cx.send(Msg::Reopen);
                }
                Response::Handled
            }
            None => Response::Ignored,
        }
    }
}

/// The bar's button back to the home screen. It sends [`Msg::Home`].
#[derive(Default)]
pub(super) struct HomeButton {
    press: Press,
}

impl OneWidget for HomeButton {}

impl WidgetView<Msg> for HomeButton {
    type Widget = HomeButton;

    fn make_widget(&self) -> HomeButton {
        HomeButton::default()
    }

    fn reconcile_widget(&self, _previous: &Self, _widget: &mut WidgetMut<'_, HomeButton, Msg>) {}
}

impl Widget<Msg> for HomeButton {
    fn mount(&mut self, ui: &mut SceneProxy, layer: LayerId) {
        ui.set(
            layer,
            Props::new()
                .text(
                    Text::new("‹ Home")
                        .font(Font::new("sans-serif", 17.0))
                        .align(HorizontalAlignment::Center),
                )
                .text_color(hex(BAR_TEXT_COLOR)),
        );
    }

    fn measure(&mut self, _cx: &mut LayoutCx<'_, Msg>, _constraints: Constraints) -> Size {
        Size::new(HOME_BUTTON_WIDTH, BAR_HEIGHT)
    }

    fn place(&mut self, _cx: &mut LayoutCx<'_, Msg>, _size: Size) {}

    fn pointer(&mut self, cx: &mut EventCx<'_, Msg>, event: &WidgetPointer) -> Response {
        match self.press.pointer(event) {
            Some(PressChange::Pressed) => {
                cx.set_style(Style::new().opacity(PRESSED_OPACITY));
                Response::Capture
            }
            Some(PressChange::Released { tapped }) => {
                cx.set_style(Style::new().opacity(1.0));
                if tapped {
                    cx.send(Msg::Home);
                }
                Response::Handled
            }
            None if self.press.is_pressed() => Response::Handled,
            None => Response::Ignored,
        }
    }
}
