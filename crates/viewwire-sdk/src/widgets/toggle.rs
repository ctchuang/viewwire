use super::{
    Constraints, EventCx, LayoutCx, Press, PressChange, Response, Size, Widget, WidgetMut,
    WidgetPointer,
};
use crate::{Color, LayerId, Props, SceneProxy, Shadow, Transition, easing, rect, rgba};

/// Colors of a toggle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToggleStyle {
    pub off: Color,
    pub on: Color,
    pub knob: Color,
}

const WIDTH: f32 = 52.0;
const HEIGHT: f32 = 32.0;
/// Space between the knob and the edges of the track.
const INSET: f32 = 2.0;
const KNOB: f32 = HEIGHT - 2.0 * INSET;
/// The knob sliding across, and the track changing color.
const SWITCH: Transition = Transition::new(200, easing::EASE_IN_OUT);

type OnChange<M> = Box<dyn Fn(bool) -> M + Send>;

/// A switch that is on or off, and flips when tapped. Sends a message with
/// the new state each time it flips.
///
/// It flips itself when tapped, without waiting for the app's handler, which
/// can set it back with [`WidgetMut::set_on`]. Like any widget, it runs in
/// the app, so the flip is seen a round trip after the tap.
pub struct Toggle<M> {
    on: bool,
    style: ToggleStyle,
    on_change: Option<OnChange<M>>,
    press: Press,
    knob: Option<LayerId>,
}

impl<M> Toggle<M> {
    pub fn new(on: bool, style: ToggleStyle) -> Toggle<M> {
        Toggle {
            on,
            style,
            on_change: None,
            press: Press::new(),
            knob: None,
        }
    }

    /// The message to send with the new state when the toggle flips.
    pub fn on_change(mut self, message: impl Fn(bool) -> M + Send + 'static) -> Toggle<M> {
        self.on_change = Some(Box::new(message));
        self
    }

    pub fn is_on(&self) -> bool {
        self.on
    }

    fn track(&self) -> Props {
        let color = if self.on {
            self.style.on
        } else {
            self.style.off
        };
        Props::new().background_color(color)
    }

    fn knob_frame(&self) -> Props {
        let x = if self.on { WIDTH - INSET - KNOB } else { INSET };
        Props::new().frame(rect(x, INSET, KNOB, KNOB))
    }

    /// Shows the current state, sliding the knob across.
    fn show(&self, ui: &mut SceneProxy, layer: LayerId) {
        ui.animate(layer, self.track(), SWITCH);
        if let Some(knob) = self.knob {
            ui.animate(knob, self.knob_frame(), SWITCH);
        }
    }
}

impl<M: Send + 'static> Widget<M> for Toggle<M> {
    fn mount(&mut self, ui: &mut SceneProxy, layer: LayerId) {
        ui.set(layer, self.track().corner_radius(HEIGHT / 2.0));
        let knob = ui.create_layer(
            self.knob_frame()
                .background_color(self.style.knob)
                .corner_radius(KNOB / 2.0)
                .shadow(Shadow::new(rgba(0.0, 0.0, 0.0, 0.3), 0.0, 1.0, 3.0)),
        );
        ui.set_children(layer, &[knob]);
        self.knob = Some(knob);
    }

    fn measure(&mut self, _cx: &mut LayoutCx<'_, M>, constraints: Constraints) -> Size {
        constraints.constrain(Size::new(WIDTH, HEIGHT))
    }

    fn place(&mut self, _cx: &mut LayoutCx<'_, M>, _size: Size) {}

    fn pointer(&mut self, cx: &mut EventCx<'_, M>, event: &WidgetPointer) -> Response {
        match self.press.pointer(event) {
            Some(PressChange::Pressed) => Response::Capture,
            Some(PressChange::Released { tapped }) => {
                if tapped {
                    self.on = !self.on;
                    let layer = cx.layer();
                    self.show(cx.ui(), layer);
                    if let Some(on_change) = &self.on_change {
                        cx.send(on_change(self.on));
                    }
                }
                Response::Handled
            }
            None if self.press.is_pressed() => Response::Handled,
            None => Response::Ignored,
        }
    }
}

impl<M: Send + 'static> WidgetMut<'_, Toggle<M>, M> {
    /// Turns the toggle on or off, without sending a message.
    pub fn set_on(&mut self, on: bool) {
        let layer = self.layer();
        let (toggle, ui) = self.widget_and_ui();
        if toggle.on != on {
            toggle.on = on;
            toggle.show(ui, layer);
        }
    }
}

#[cfg(test)]
mod tests {
    use viewwire_viewer::{DrawCommand, Scene};

    use super::*;
    use crate::widgets::{Align, Stack, WidgetRef, Widgets};
    use crate::{PointerEvent, PointerPhase, hex};

    const STYLE: ToggleStyle = ToggleStyle {
        off: hex(0x444444),
        on: hex(0x33cc66),
        knob: hex(0xffffff),
    };

    /// A toggle at the top left of the viewport, that sends its state.
    struct Harness {
        ui: SceneProxy,
        scene: Scene,
        widgets: Widgets<bool>,
        toggle: WidgetRef<Toggle<bool>>,
        now: f64,
    }

    impl Harness {
        fn new(on: bool) -> Harness {
            let mut ui = SceneProxy::new();
            let mut widgets = Widgets::new();
            let root = widgets.add(&mut ui, Stack::new().align(Align::Start, Align::Start));
            let toggle = widgets.add(&mut ui, Toggle::new(on, STYLE).on_change(|on| on));
            widgets.set_children(&mut ui, root, &[toggle.id()]);
            widgets.set_root(&mut ui, root);
            let mut harness = Harness {
                ui,
                scene: Scene::new(),
                widgets,
                toggle,
                now: 0.0,
            };
            harness.sync();
            harness
        }

        /// Applies the changes, and lets their animations finish.
        fn sync(&mut self) {
            self.widgets.layout(&mut self.ui);
            if let Some(transaction) = self.ui.take_transaction() {
                self.scene
                    .apply(&transaction, self.now)
                    .expect("viewer rejected");
            }
            self.now += 1000.0;
        }

        fn tap(&mut self, (x, y): (f32, f32)) -> Vec<bool> {
            let mut messages = Vec::new();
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
                messages.extend(self.widgets.pointer(&mut self.ui, &event));
                self.sync();
            }
            messages
        }

        /// Where the viewer draws the knob's left edge, and the green of
        /// the track, which tells the colors apart.
        fn drawn(&self) -> (f32, f32) {
            let mut commands = Vec::new();
            self.scene.draw(self.now, &mut commands);
            let fills: Vec<_> = commands
                .iter()
                .filter_map(|command| match command {
                    DrawCommand::Fill { quad, color, .. } => {
                        Some((quad.transform.apply(0.0, 0.0, 0.0)[0], color.green))
                    }
                    _ => None,
                })
                .collect();
            let [(_, track), (knob, _)] = fills[..] else {
                panic!("expected the track and the knob, got {fills:?}");
            };
            (knob, track)
        }
    }

    #[test]
    fn a_tap_flips_the_toggle() {
        let mut harness = Harness::new(false);
        assert_eq!(harness.drawn(), (INSET, STYLE.off.green));
        assert_eq!(harness.tap((10.0, 10.0)), vec![true]);
        assert!(harness.widgets.widget(harness.toggle).is_on());
        assert_eq!(harness.drawn(), (WIDTH - INSET - KNOB, STYLE.on.green));
        assert_eq!(harness.tap((10.0, 10.0)), vec![false]);
        assert_eq!(harness.drawn(), (INSET, STYLE.off.green));
    }

    #[test]
    fn a_press_released_elsewhere_does_not_flip() {
        let mut harness = Harness::new(true);
        let press = |phase, x| PointerEvent {
            phase,
            pointer_id: 1,
            x,
            y: 10.0,
            layer: None,
        };
        let down = PointerEvent {
            layer: harness
                .scene
                .hit_test(10.0, 10.0, harness.now)
                .and_then(LayerId::from_wire),
            ..press(PointerPhase::Down, 10.0)
        };
        assert!(harness.widgets.pointer(&mut harness.ui, &down).is_empty());
        let up = press(PointerPhase::Up, 300.0);
        assert!(harness.widgets.pointer(&mut harness.ui, &up).is_empty());
        assert!(harness.widgets.widget(harness.toggle).is_on());
    }

    #[test]
    fn setting_the_state_sends_no_message() {
        let mut harness = Harness::new(false);
        harness
            .widgets
            .get(&mut harness.ui, harness.toggle)
            .set_on(true);
        harness.sync();
        assert_eq!(harness.drawn(), (WIDTH - INSET - KNOB, STYLE.on.green));
    }
}
