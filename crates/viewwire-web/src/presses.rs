//! Turns the state of each pointer's primary button into presses.
//!
//! Browsers fire `pointerdown` only when a pointer goes from no buttons to
//! some, and `pointerup` only when it goes back to none; a button pressed or
//! released while another is held arrives as `pointermove`. So the press of
//! the primary button (the left mouse button, or a touch or pen contact) is
//! found by comparing the buttons that every pointer event reports with what
//! was last seen, whichever event reports them.

/// A change of a pointer's primary button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Down,
    Up,
}

/// The pointers whose primary button is down.
#[derive(Debug, Default)]
pub struct Presses {
    down: Vec<u32>,
}

impl Presses {
    /// Records that `pointer_id` reports its primary button as `down`, and
    /// returns the press, if that changes it.
    pub fn update(&mut self, pointer_id: u32, down: bool) -> Option<Press> {
        let index = self.down.iter().position(|&id| id == pointer_id);
        match (index, down) {
            (None, true) => {
                self.down.push(pointer_id);
                Some(Press::Down)
            }
            (Some(index), false) => {
                self.down.remove(index);
                Some(Press::Up)
            }
            _ => None,
        }
    }

    /// Forgets a pointer whose press the browser cancelled.
    pub fn cancel(&mut self, pointer_id: u32) {
        self.down.retain(|&id| id != pointer_id);
    }
}

/// Whether the primary button is down in a `PointerEvent.buttons` value.
pub fn primary_down(buttons: u16) -> bool {
    buttons & 1 != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEFT: u16 = 1;
    const RIGHT: u16 = 2;

    #[test]
    fn the_primary_button_presses_whatever_else_is_held() {
        let mut presses = Presses::default();
        // Left down, right down, left up, right up: the left's release comes
        // as a move while the right is held.
        assert_eq!(presses.update(1, primary_down(LEFT)), Some(Press::Down));
        assert_eq!(presses.update(1, primary_down(LEFT | RIGHT)), None);
        assert_eq!(presses.update(1, primary_down(RIGHT)), Some(Press::Up));
        assert_eq!(presses.update(1, primary_down(0)), None);
        // Right first, then left: the left's press comes as a move.
        assert_eq!(presses.update(1, primary_down(RIGHT)), None);
        assert_eq!(
            presses.update(1, primary_down(RIGHT | LEFT)),
            Some(Press::Down)
        );
        assert_eq!(presses.update(1, primary_down(0)), Some(Press::Up));
    }

    #[test]
    fn pointers_press_independently() {
        let mut presses = Presses::default();
        assert_eq!(presses.update(1, true), Some(Press::Down));
        assert_eq!(presses.update(2, true), Some(Press::Down));
        assert_eq!(presses.update(1, false), Some(Press::Up));
        assert_eq!(presses.update(2, true), None);
    }

    #[test]
    fn a_cancelled_press_does_not_end_in_an_up() {
        let mut presses = Presses::default();
        presses.update(1, true);
        presses.cancel(1);
        assert_eq!(presses.update(1, false), None);
        assert_eq!(presses.update(1, true), Some(Press::Down));
    }
}
