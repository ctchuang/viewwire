//! Commands: what an app's `update` asks the framework to do, besides
//! changing the app's state.

use std::time::Duration;

use super::ScrollId;
use crate::Transition;

/// What an [`App`](super::App)'s `update` asks for, besides the new state
/// its `view` describes: work that happens outside the app, such as a
/// timer, which ends in a message, or scrolling, which the display does.
///
/// The app never holds a timer itself: it asks for one here, and the
/// framework sends the message when it is due. So that a stale message is
/// easy to tell apart, a message for something that may be undone first,
/// such as an animation, can carry which one it is for.
pub struct Commands<M> {
    pub(super) timers: Vec<(Duration, M)>,
    pub(super) scrolls: Vec<(ScrollId, f32, Option<Transition>)>,
}

impl<M> Commands<M> {
    pub(super) fn new() -> Commands<M> {
        Commands {
            timers: Vec::new(),
            scrolls: Vec::new(),
        }
    }

    /// Sends `message` to the app after `delay`, for example when an
    /// animation that the display plays is over.
    pub fn after(&mut self, delay: Duration, message: M) {
        self.timers.push((delay, message));
    }

    /// Scrolls the scroll view whose view has `id` to `offset` logical
    /// pixels from its start, within what it can scroll, once the widgets
    /// match the new state: the offset can lie in content that this update
    /// adds. Where a view is scrolled is not the app's state, so this is
    /// how an app moves it. Nothing happens if no scroll view has the ID,
    /// or while a finger holds the content.
    pub fn scroll_to(&mut self, id: ScrollId, offset: f32) {
        self.scrolls.push((id, offset, None));
    }

    /// Like [`Commands::scroll_to`], but the display moves the content
    /// there with `transition`, for example back to the top. Only the
    /// transition's duration and easing are used.
    pub fn glide_to(&mut self, id: ScrollId, offset: f32, transition: Transition) {
        self.scrolls.push((id, offset, Some(transition)));
    }
}
