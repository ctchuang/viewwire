use super::WidgetPointer;
use crate::PointerPhase;

/// How far, in logical pixels, a pointer must move from where it went down
/// before a press becomes a drag, so that a tap with a shaking finger stays
/// a tap.
pub const DRAG_SLOP: f32 = 4.0;

/// The state of a drag, for any widget that can be dragged, such as a
/// slider.
///
/// One pointer presses the widget. Once it moves more than [`DRAG_SLOP`]
/// from where it went down, the press is a drag, and every movement is
/// reported, wherever it happens. Other pointers are ignored meanwhile. A
/// widget using it should capture the pointer when the press begins, so
/// that it sees the movements and the release outside its frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Drag {
    pointer: Option<u32>,
    start: (f32, f32),
    dragging: bool,
}

/// How a [`Drag`] changed. Positions are in the widget's coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DragChange {
    /// A pointer went down over the widget.
    Pressed { x: f32, y: f32 },
    /// The pointer moved, and has moved past the slop; `dx` and `dy` are
    /// from where it went down.
    Moved { x: f32, y: f32, dx: f32, dy: f32 },
    /// The pointer went up; `dragged` if it had moved past the slop.
    Released { x: f32, y: f32, dragged: bool },
    /// The pointer was cancelled, for example taken over by an ancestor.
    Cancelled,
}

impl Drag {
    pub fn new() -> Drag {
        Drag::default()
    }

    /// Whether a pointer is down on the widget.
    pub fn is_pressed(&self) -> bool {
        self.pointer.is_some()
    }

    /// Whether the pointer that is down has moved past the slop.
    pub fn is_dragging(&self) -> bool {
        self.dragging
    }

    /// Follows a pointer event the widget received, and returns how the
    /// drag changed, if it did.
    pub fn pointer(&mut self, event: &WidgetPointer) -> Option<DragChange> {
        let (x, y) = (event.x, event.y);
        match event.phase {
            PointerPhase::Down if self.pointer.is_none() && event.inside => {
                *self = Drag {
                    pointer: Some(event.pointer_id),
                    start: (x, y),
                    dragging: false,
                };
                Some(DragChange::Pressed { x, y })
            }
            _ if self.pointer != Some(event.pointer_id) => None,
            PointerPhase::Move => {
                let (dx, dy) = (x - self.start.0, y - self.start.1);
                if !self.dragging && dx.hypot(dy) <= DRAG_SLOP {
                    return None;
                }
                self.dragging = true;
                Some(DragChange::Moved { x, y, dx, dy })
            }
            PointerPhase::Up => {
                let dragged = self.dragging;
                *self = Drag::default();
                Some(DragChange::Released { x, y, dragged })
            }
            PointerPhase::Cancel => {
                *self = Drag::default();
                Some(DragChange::Cancelled)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(phase: PointerPhase, pointer_id: u32, (x, y): (f32, f32)) -> WidgetPointer {
        WidgetPointer {
            phase,
            pointer_id,
            x,
            y,
            inside: true,
            layer: None,
        }
    }

    #[test]
    fn small_movements_are_not_a_drag() {
        let mut drag = Drag::new();
        let down = drag.pointer(&event(PointerPhase::Down, 1, (10.0, 10.0)));
        assert_eq!(down, Some(DragChange::Pressed { x: 10.0, y: 10.0 }));
        assert_eq!(
            drag.pointer(&event(PointerPhase::Move, 1, (13.0, 12.0))),
            None
        );
        assert!(drag.is_pressed() && !drag.is_dragging());
        let up = drag.pointer(&event(PointerPhase::Up, 1, (13.0, 12.0)));
        assert_eq!(
            up,
            Some(DragChange::Released {
                x: 13.0,
                y: 12.0,
                dragged: false
            })
        );
        assert!(!drag.is_pressed());
    }

    #[test]
    fn past_the_slop_every_movement_is_reported() {
        let mut drag = Drag::new();
        drag.pointer(&event(PointerPhase::Down, 1, (10.0, 10.0)));
        let moved = drag.pointer(&event(PointerPhase::Move, 1, (20.0, 10.0)));
        assert_eq!(
            moved,
            Some(DragChange::Moved {
                x: 20.0,
                y: 10.0,
                dx: 10.0,
                dy: 0.0
            })
        );
        assert!(drag.is_dragging());
        // Back within the slop, it is still a drag.
        let back = drag.pointer(&event(PointerPhase::Move, 1, (11.0, 10.0)));
        assert!(matches!(back, Some(DragChange::Moved { dx, .. }) if dx == 1.0));
        let up = drag.pointer(&event(PointerPhase::Up, 1, (11.0, 10.0)));
        assert!(matches!(
            up,
            Some(DragChange::Released { dragged: true, .. })
        ));
        assert!(!drag.is_dragging());
    }

    #[test]
    fn other_pointers_are_ignored_while_pressed() {
        let mut drag = Drag::new();
        drag.pointer(&event(PointerPhase::Down, 1, (0.0, 0.0)));
        assert_eq!(
            drag.pointer(&event(PointerPhase::Down, 2, (0.0, 0.0))),
            None
        );
        assert_eq!(
            drag.pointer(&event(PointerPhase::Move, 2, (50.0, 0.0))),
            None
        );
        assert_eq!(drag.pointer(&event(PointerPhase::Up, 2, (50.0, 0.0))), None);
        assert!(drag.is_pressed() && !drag.is_dragging());
    }

    #[test]
    fn a_cancellation_ends_the_drag() {
        let mut drag = Drag::new();
        drag.pointer(&event(PointerPhase::Down, 1, (0.0, 0.0)));
        drag.pointer(&event(PointerPhase::Move, 1, (50.0, 0.0)));
        let cancel = drag.pointer(&event(PointerPhase::Cancel, 1, (50.0, 0.0)));
        assert_eq!(cancel, Some(DragChange::Cancelled));
        assert!(!drag.is_pressed() && !drag.is_dragging());
    }

    #[test]
    fn a_drag_must_begin_inside() {
        let mut drag = Drag::new();
        let mut outside = event(PointerPhase::Down, 1, (0.0, 0.0));
        outside.inside = false;
        assert_eq!(drag.pointer(&outside), None);
        assert_eq!(
            drag.pointer(&event(PointerPhase::Move, 1, (50.0, 0.0))),
            None
        );
    }
}
