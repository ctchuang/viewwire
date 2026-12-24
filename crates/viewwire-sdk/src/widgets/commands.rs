//! Commands: what an app's `update` asks the framework to do, besides
//! changing the app's state.

use std::time::Duration;

/// What an [`App`](super::App)'s `update` asks for, besides the new state
/// its `view` describes: work that happens later, outside the app, and
/// ends in a message.
///
/// The app never holds a timer itself: it asks for one here, and the
/// framework sends the message when it is due. So that a stale message is
/// easy to tell apart, a message for something that may be undone first,
/// such as an animation, can carry which one it is for.
pub struct Commands<M> {
    pub(super) timers: Vec<(Duration, M)>,
}

impl<M> Commands<M> {
    pub(super) fn new() -> Commands<M> {
        Commands { timers: Vec::new() }
    }

    /// Sends `message` to the app after `delay`, for example when an
    /// animation that the display plays is over.
    pub fn after(&mut self, delay: Duration, message: M) {
        self.timers.push((delay, message));
    }
}
