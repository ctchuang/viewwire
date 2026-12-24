//! Coalesces pointer movement, so that the display reports at most one
//! movement per pointer for each frame, with the latest position.

/// Movements seen since they were last sent, at most one per pointer.
#[derive(Debug, Default)]
pub struct PendingMoves {
    /// Pointer ID and position, in the order the pointers first moved.
    moves: Vec<(u32, f32, f32)>,
}

impl PendingMoves {
    /// Records that a pointer moved, replacing any earlier position of it
    /// that was not sent yet.
    pub fn moved(&mut self, pointer_id: u32, x: f32, y: f32) {
        match self.moves.iter_mut().find(|(id, ..)| *id == pointer_id) {
            Some(pending) => *pending = (pointer_id, x, y),
            None => self.moves.push((pointer_id, x, y)),
        }
    }

    /// Takes a pointer's pending movement, so that it can be sent before a
    /// press of the same pointer and is not reported after it.
    pub fn take(&mut self, pointer_id: u32) -> Option<(f32, f32)> {
        let index = self.moves.iter().position(|(id, ..)| *id == pointer_id)?;
        let (_, x, y) = self.moves.remove(index);
        Some((x, y))
    }

    /// Takes every pending movement.
    pub fn drain(&mut self) -> std::vec::Drain<'_, (u32, f32, f32)> {
        self.moves.drain(..)
    }

    /// The pending movements, without taking them.
    pub fn pending(&self) -> &[(u32, f32, f32)] {
        &self.moves
    }

    pub fn is_empty(&self) -> bool {
        self.moves.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_only_the_latest_position_of_each_pointer() {
        let mut moves = PendingMoves::default();
        moves.moved(1, 0.0, 0.0);
        moves.moved(2, 5.0, 5.0);
        moves.moved(1, 3.0, 4.0);
        assert_eq!(
            moves.drain().collect::<Vec<_>>(),
            vec![(1, 3.0, 4.0), (2, 5.0, 5.0)]
        );
        assert!(moves.is_empty());
    }

    #[test]
    fn a_press_takes_its_own_pointers_movement() {
        let mut moves = PendingMoves::default();
        moves.moved(1, 1.0, 2.0);
        moves.moved(2, 5.0, 5.0);
        assert_eq!(moves.take(1), Some((1.0, 2.0)));
        assert_eq!(moves.take(1), None);
        assert_eq!(moves.drain().collect::<Vec<_>>(), vec![(2, 5.0, 5.0)]);
    }
}
