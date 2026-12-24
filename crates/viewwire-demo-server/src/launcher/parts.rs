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

/// The layers of an icon, made when it is mounted.
pub(super) struct IconLayers {
    /// The glass tile; the label is beneath it.
    pub(super) tile: LayerId,
    /// The dome's reflection of the light, which follows a hovering pointer.
    pub(super) dome: LayerId,
    /// The light the dome focuses on the far side, which moves with it.
    pub(super) caustic: LayerId,
}

/// An app's icon: a glass tile with the app's glyph, and its name below.
/// It sends [`Msg::Open`] when tapped, and lights up and wobbles under the
/// pointer (see `glass.rs`).
pub(super) struct Icon {
    pub(super) index: usize,
    pub(super) layers: Option<IconLayers>,
    pub(super) press: Press,
    /// Whether the pointer is over the tile, lighting it.
    pub(super) hovered: bool,
}

impl Icon {
    pub(super) fn new(index: usize) -> Icon {
        Icon {
            index,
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
        let entry = &ENTRIES[self.index];
        let (tile, dome, caustic) = glass_tile(ui, entry, self.index as u32 * SHINE_STAGGER_MS);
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
                    cx.send(Msg::Open(self.index));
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
        Icon::new(self.index)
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

    fn show(&self, ui: &mut SceneProxy, copy: LayerId) {
        let CopyMotion::Moving {
            index,
            closing,
            tile,
            slot,
            ..
        } = *self
        else {
            ui.set(copy, Props::new().opacity(0.0));
            return;
        };
        let entry = &ENTRIES[index];
        ui.set(
            copy,
            Props::new()
                .background_color(hex(entry.color))
                .text(glyph_text(entry.glyph)),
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
    copy: Option<LayerId>,
    motion: CopyMotion,
    press: Press,
}

impl Zoom {
    pub(super) fn new(motion: CopyMotion) -> Zoom {
        Zoom {
            copy: None,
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
            if let Some(copy) = zoom.copy {
                self.motion.show(ui, copy);
            }
        }
    }
}

impl Widget<Msg> for Zoom {
    fn mount(&mut self, ui: &mut SceneProxy, layer: LayerId) {
        let copy = ui.create_layer(Props::new().text_color(hex(0xffffff)).opacity(0.0));
        ui.set(layer, Props::new().pointer_transparent(true));
        ui.set_children(layer, &[copy]);
        self.copy = Some(copy);
        if self.motion != CopyMotion::Hidden {
            self.motion.show(ui, copy);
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
