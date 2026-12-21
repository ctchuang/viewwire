use super::WidgetPointer;
use crate::PointerPhase;

/// The state of a tap, for any widget that can be tapped.
///
/// One pointer presses the widget; releasing it over the widget completes
/// the tap, and releasing it elsewhere, or a cancellation, abandons it.
/// Other pointers are ignored while it is pressed. A widget using it should
/// capture the pointer when the press begins, so that it sees the release
/// wherever it happens.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Press {
    pointer: Option<u32>,
}

/// How a [`Press`] changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PressChange {
    Pressed,
    /// The press ended; `tapped` if it was released over the widget.
    Released {
        tapped: bool,
    },
}

impl Press {
    pub fn new() -> Press {
        Press::default()
    }

    pub fn is_pressed(&self) -> bool {
        self.pointer.is_some()
    }

    /// Follows a pointer event the widget received, and returns how the
    /// press changed, if it did.
    pub fn pointer(&mut self, event: &WidgetPointer) -> Option<PressChange> {
        match event.phase {
            PointerPhase::Down if self.pointer.is_none() && event.inside => {
                self.pointer = Some(event.pointer_id);
                Some(PressChange::Pressed)
            }
            PointerPhase::Up | PointerPhase::Cancel if self.pointer == Some(event.pointer_id) => {
                self.pointer = None;
                let tapped = event.phase == PointerPhase::Up && event.inside;
                Some(PressChange::Released { tapped })
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(phase: PointerPhase, pointer_id: u32, inside: bool) -> WidgetPointer {
        WidgetPointer {
            phase,
            pointer_id,
            x: 0.0,
            y: 0.0,
            inside,
            layer: None,
        }
    }

    #[test]
    fn a_release_inside_taps() {
        let mut press = Press::new();
        let down = press.pointer(&event(PointerPhase::Down, 1, true));
        assert_eq!(down, Some(PressChange::Pressed));
        assert!(press.is_pressed());
        assert_eq!(press.pointer(&event(PointerPhase::Move, 1, false)), None);
        let up = press.pointer(&event(PointerPhase::Up, 1, true));
        assert_eq!(up, Some(PressChange::Released { tapped: true }));
        assert!(!press.is_pressed());
    }

    #[test]
    fn a_release_outside_or_a_cancellation_does_not_tap() {
        let mut press = Press::new();
        press.pointer(&event(PointerPhase::Down, 1, true));
        let up = press.pointer(&event(PointerPhase::Up, 1, false));
        assert_eq!(up, Some(PressChange::Released { tapped: false }));
        press.pointer(&event(PointerPhase::Down, 1, true));
        let cancel = press.pointer(&event(PointerPhase::Cancel, 1, true));
        assert_eq!(cancel, Some(PressChange::Released { tapped: false }));
    }

    #[test]
    fn other_pointers_are_ignored_while_pressed() {
        let mut press = Press::new();
        press.pointer(&event(PointerPhase::Down, 1, true));
        assert_eq!(press.pointer(&event(PointerPhase::Down, 2, true)), None);
        assert_eq!(press.pointer(&event(PointerPhase::Up, 2, true)), None);
        assert!(press.is_pressed());
    }

    #[test]
    fn a_press_must_begin_inside() {
        let mut press = Press::new();
        assert_eq!(press.pointer(&event(PointerPhase::Down, 1, false)), None);
        assert_eq!(press.pointer(&event(PointerPhase::Up, 1, true)), None);
    }
}
