//! The launcher's own widgets: the screen and the home screen, which lay out
//! their children their own way, the icons, the copy of an icon that grows
//! into an app, and the Home button.

use viewwire_app::widgets::{
    Constraints, EventCx, LayoutCx, Press, PressChange, Response, Size, Sizing, Widget, WidgetId,
    WidgetPointer,
};

use super::*;

/// Fills the viewport, and lays out its children as the launcher needs: the
/// bar across the top, the slot for apps below it, and everything else over
/// the whole screen.
pub(super) struct Screen {
    pub(super) bar: WidgetId,
    pub(super) slot: WidgetId,
}

impl Screen {
    fn frame(&self, child: WidgetId, size: Size) -> Rect {
        if child == self.bar {
            rect(0.0, 0.0, size.width, BAR_HEIGHT)
        } else if child == self.slot {
            slot_frame((size.width, size.height))
        } else {
            rect(0.0, 0.0, size.width, size.height)
        }
    }
}

impl Widget<Msg> for Screen {
    fn measure(&mut self, cx: &mut LayoutCx<'_, Msg>, constraints: Constraints) -> Size {
        let size = constraints.max;
        for child in cx.children() {
            let frame = self.frame(child, size);
            cx.measure(
                child,
                Constraints::tight(Size::new(frame.width, frame.height)),
            );
        }
        size
    }

    fn place(&mut self, cx: &mut LayoutCx<'_, Msg>, size: Size) {
        for child in cx.children() {
            let frame = self.frame(child, size);
            cx.place(child, frame.x, frame.y);
        }
    }
}

/// The home screen: icons in rows from the top left, as
/// [`grid_positions`] places them, over children that fill it, such as the
/// particles.
pub(super) struct HomeScreen;

impl Widget<Msg> for HomeScreen {
    fn measure(&mut self, cx: &mut LayoutCx<'_, Msg>, constraints: Constraints) -> Size {
        let size = constraints.max;
        for child in cx.children() {
            let fills = cx.sizing(child) == Sizing::FILL;
            let within = if fills {
                Constraints::tight(size)
            } else {
                Constraints::loose(size)
            };
            cx.measure(child, within);
        }
        size
    }

    fn place(&mut self, cx: &mut LayoutCx<'_, Msg>, size: Size) {
        let (fills, icons): (Vec<WidgetId>, Vec<WidgetId>) = cx
            .children()
            .into_iter()
            .partition(|&child| cx.sizing(child) == Sizing::FILL);
        for child in fills {
            cx.place(child, 0.0, 0.0);
        }
        for (child, (x, y)) in icons.iter().zip(grid_positions(size.width, icons.len())) {
            cx.place(*child, x, y);
        }
    }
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
    fn show_pressed(&self, ui: &mut Ui, pressed: bool) {
        let opacity = if pressed {
            PRESSED_OPACITY * ICON_OPACITY
        } else {
            ICON_OPACITY
        };
        ui.set(self.layers().tile, Props::new().opacity(opacity));
    }
}

impl Widget<Msg> for Icon {
    fn mount(&mut self, ui: &mut Ui, layer: LayerId) {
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

/// Holds the copy of an icon that grows into an opening app and shrinks
/// back with a closing one. The launcher moves and sizes the copy itself,
/// in screen coordinates, since the widget fills the screen; the widget's
/// own layer lets presses through. A press on the copy sends
/// [`Msg::Reopen`].
#[derive(Default)]
pub(super) struct Zoom {
    pub(super) copy: Option<LayerId>,
    press: Press,
}

impl Zoom {
    pub(super) fn copy(&self) -> LayerId {
        self.copy.expect("mounted")
    }
}

impl Widget<Msg> for Zoom {
    fn mount(&mut self, ui: &mut Ui, layer: LayerId) {
        let copy = ui.create_layer(Props::new().text_color(hex(0xffffff)).opacity(0.0));
        ui.set(layer, Props::new().pointer_transparent(true));
        ui.set_children(layer, &[copy]);
        self.copy = Some(copy);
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

impl Widget<Msg> for HomeButton {
    fn mount(&mut self, ui: &mut Ui, layer: LayerId) {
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

/// The particles, until they are a widget themselves: a layer that holds
/// them and spreads them over its size.
pub(super) struct ParticleLayer {
    pub(super) particles: Option<Particles>,
}

impl Widget<Msg> for ParticleLayer {
    fn mount(&mut self, ui: &mut Ui, layer: LayerId) {
        let particles = Particles::new(ui, PARTICLE_COUNT, &PARTICLE_COLORS, 1);
        // Above an opening app, it must not catch the app's presses.
        ui.set(layer, Props::new().pointer_transparent(true));
        ui.set_children(layer, &[particles.layer()]);
        self.particles = Some(particles);
    }

    fn measure(&mut self, _cx: &mut LayoutCx<'_, Msg>, constraints: Constraints) -> Size {
        constraints.max
    }

    fn place(&mut self, cx: &mut LayoutCx<'_, Msg>, size: Size) {
        if let Some(particles) = &self.particles {
            particles.layout(cx.ui(), size.width, size.height);
        }
    }
}
