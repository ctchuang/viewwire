use crate::{
    Color, Font, HorizontalAlignment, LayerId, PointerEvent, PointerPhase, Props, Rect, Text,
    Transition, Ui, easing,
};

/// Colors of a button.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonStyle {
    pub background: Color,
    /// Background while the button is held down.
    pub pressed_background: Color,
    pub text: Color,
}

/// Darkens quickly on press so the response feels immediate.
const PRESS: Transition = Transition {
    duration_ms: 50,
    delay_ms: 0,
    easing: Some(easing::EASE_OUT),
};
/// Fades back more slowly on release.
const RELEASE: Transition = Transition {
    duration_ms: 250,
    delay_ms: 0,
    easing: Some(easing::EASE_OUT),
};
/// Changing style, for example to show a selected state.
const RESTYLE: Transition = Transition {
    duration_ms: 150,
    delay_ms: 0,
    easing: Some(easing::EASE_IN_OUT),
};

/// A rectangular button with centered text, drawn by a single layer.
///
/// A click is a press and a release of the same pointer, both inside the
/// button. Releasing outside, or a cancelled pointer, does not click.
pub struct Button {
    layer: LayerId,
    style: ButtonStyle,
    frame: Rect,
    /// The pointer holding the button down, if any.
    pressed_by: Option<u32>,
}

impl Button {
    pub fn new(ui: &mut Ui, text: &str, style: ButtonStyle, font: Font) -> Button {
        let text = Text::new(text)
            .font(font)
            .align(HorizontalAlignment::Center);
        let layer = ui.create_layer(
            Props::new()
                .background_color(style.background)
                .text(text)
                .text_color(style.text),
        );
        Button {
            layer,
            style,
            frame: Rect::default(),
            pressed_by: None,
        }
    }

    /// The button's layer, to place in a parent.
    pub fn layer(&self) -> LayerId {
        self.layer
    }

    pub fn frame(&self) -> Rect {
        self.frame
    }

    pub fn is_pressed(&self) -> bool {
        self.pressed_by.is_some()
    }

    /// Moves and resizes the button. The viewer keeps the text centered.
    pub fn set_frame(&mut self, ui: &mut Ui, frame: Rect) {
        self.frame = frame;
        ui.set(self.layer, Props::new().frame(frame));
    }

    /// Changes the colors with a short animation.
    pub fn set_style(&mut self, ui: &mut Ui, style: ButtonStyle) {
        if style == self.style {
            return;
        }
        self.style = style;
        let background = if self.is_pressed() {
            style.pressed_background
        } else {
            style.background
        };
        ui.animate(
            self.layer,
            Props::new()
                .background_color(background)
                .text_color(style.text),
            RESTYLE,
        );
    }

    /// Updates the button for a pointer event. Returns true if the event
    /// completed a click.
    pub fn handle_pointer(&mut self, ui: &mut Ui, event: &PointerEvent) -> bool {
        let inside = event
            .layer
            .is_some_and(|layer| ui.is_within(layer, self.layer));
        match event.phase {
            PointerPhase::Down if inside && self.pressed_by.is_none() => {
                self.pressed_by = Some(event.pointer_id);
                let pressed = Props::new().background_color(self.style.pressed_background);
                ui.animate(self.layer, pressed, PRESS);
                false
            }
            PointerPhase::Up | PointerPhase::Cancel
                if self.pressed_by == Some(event.pointer_id) =>
            {
                self.pressed_by = None;
                let normal = Props::new().background_color(self.style.background);
                ui.animate(self.layer, normal, RELEASE);
                event.phase == PointerPhase::Up && inside
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hex;

    fn style() -> ButtonStyle {
        ButtonStyle {
            background: hex(0x333333),
            pressed_background: hex(0x666666),
            text: hex(0xffffff),
        }
    }

    fn event(phase: PointerPhase, pointer_id: u32, layer: Option<LayerId>) -> PointerEvent {
        PointerEvent {
            phase,
            pointer_id,
            x: 0.0,
            y: 0.0,
            layer,
        }
    }

    /// A button inside a parent, and a child layer placed over it by the
    /// app, which is what the viewer reports when a press lands on it.
    fn button(ui: &mut Ui) -> (Button, LayerId) {
        let button = Button::new(ui, "7", style(), Font::default());
        let overlay = ui.create_layer(Props::new());
        ui.set_children(button.layer(), &[overlay]);
        (button, overlay)
    }

    #[test]
    fn press_and_release_inside_clicks() {
        let mut ui = Ui::new();
        let (mut button, label) = button(&mut ui);
        assert!(!button.handle_pointer(&mut ui, &event(PointerPhase::Down, 1, Some(label))));
        assert!(button.is_pressed());
        assert!(button.handle_pointer(&mut ui, &event(PointerPhase::Up, 1, Some(button.layer()))));
        assert!(!button.is_pressed());
    }

    #[test]
    fn release_outside_does_not_click() {
        let mut ui = Ui::new();
        let (mut button, label) = button(&mut ui);
        button.handle_pointer(&mut ui, &event(PointerPhase::Down, 1, Some(label)));
        assert!(!button.handle_pointer(&mut ui, &event(PointerPhase::Up, 1, None)));
        assert!(!button.is_pressed());
    }

    #[test]
    fn cancel_does_not_click() {
        let mut ui = Ui::new();
        let (mut button, label) = button(&mut ui);
        button.handle_pointer(&mut ui, &event(PointerPhase::Down, 1, Some(label)));
        assert!(!button.handle_pointer(&mut ui, &event(PointerPhase::Cancel, 1, Some(label))));
        assert!(!button.is_pressed());
    }

    #[test]
    fn ignores_other_pointers_while_pressed() {
        let mut ui = Ui::new();
        let (mut button, label) = button(&mut ui);
        button.handle_pointer(&mut ui, &event(PointerPhase::Down, 1, Some(label)));
        assert!(!button.handle_pointer(&mut ui, &event(PointerPhase::Up, 2, Some(label))));
        assert!(button.is_pressed());
    }

    #[test]
    fn press_elsewhere_does_nothing() {
        let mut ui = Ui::new();
        let (mut button, _) = button(&mut ui);
        let other = ui.create_layer(Props::new());
        ui.take_transaction();
        button.handle_pointer(&mut ui, &event(PointerPhase::Down, 1, Some(other)));
        assert!(!button.is_pressed());
        assert!(ui.take_transaction().is_none());
    }
}
