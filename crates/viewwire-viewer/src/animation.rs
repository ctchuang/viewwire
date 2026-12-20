use crate::CubicBezier;
use crate::value::Lerp;

/// An animation of one property of one layer. Times are milliseconds on the
/// viewer's clock.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Animation<T> {
    pub from: T,
    pub to: T,
    /// When interpolation begins: the time the transaction was applied plus
    /// the delay.
    pub start: f64,
    /// Length of one pass from `from` to `to`.
    pub duration: f64,
    pub easing: Option<CubicBezier>,
    pub repeat: Repeat,
}

/// How often an animation plays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Repeat {
    /// How many times it plays, at least once; `None` is forever.
    pub plays: Option<u32>,
    /// Whether each play goes back from `to` to `from`, as a second pass.
    pub autoreverse: bool,
}

#[cfg(test)]
impl Repeat {
    /// Plays once, forward.
    pub const ONCE: Repeat = Repeat {
        plays: Some(1),
        autoreverse: false,
    };
}

impl<T: Lerp> Animation<T> {
    /// When the animation ends, or `None` if it never does.
    fn end(&self) -> Option<f64> {
        // Without a duration there is nothing to repeat.
        let plays = match self.repeat.plays {
            _ if self.duration == 0.0 => 1,
            Some(plays) => plays,
            None => return None,
        };
        let passes = if self.repeat.autoreverse { 2.0 } else { 1.0 };
        Some(self.start + self.duration * passes * f64::from(plays))
    }

    /// Whether the animation still affects what is displayed at `now`,
    /// including while it waits out its delay.
    pub fn is_running(&self, now: f64) -> bool {
        self.end().is_none_or(|end| now < end)
    }

    /// The value to display at `now`, or `None` once the animation has ended
    /// and the layer's own value should be displayed.
    pub fn value_at(&self, now: f64) -> Option<T> {
        if !self.is_running(now) {
            return None;
        }
        if now <= self.start {
            return Some(self.from);
        }
        let elapsed = (now - self.start) / self.duration;
        let pass = elapsed.floor();
        let mut fraction = (elapsed - pass) as f32;
        // On the way back, time runs backward through the pass.
        if self.repeat.autoreverse && pass % 2.0 == 1.0 {
            fraction = 1.0 - fraction;
        }
        let progress = match &self.easing {
            Some(curve) => curve.progress(fraction),
            None => fraction,
        };
        Some(self.from.lerp(self.to, progress))
    }
}

/// The value to display for a property that may be animating.
pub(crate) fn displayed<T: Lerp>(value: T, animation: &Option<Animation<T>>, now: f64) -> T {
    animation
        .as_ref()
        .and_then(|a| a.value_at(now))
        .unwrap_or(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opacity_animation() -> Animation<f32> {
        Animation {
            from: 0.0,
            to: 1.0,
            start: 100.0,
            duration: 200.0,
            easing: None,
            repeat: Repeat::ONCE,
        }
    }

    #[test]
    fn holds_start_value_during_delay() {
        assert_eq!(opacity_animation().value_at(50.0), Some(0.0));
    }

    #[test]
    fn interpolates_linearly_without_easing() {
        assert_eq!(opacity_animation().value_at(200.0), Some(0.5));
    }

    #[test]
    fn ends_after_duration() {
        let animation = opacity_animation();
        assert!(animation.is_running(299.0));
        assert!(!animation.is_running(300.0));
        assert_eq!(animation.value_at(300.0), None);
    }

    #[test]
    fn repeats_and_then_ends() {
        let animation = Animation {
            repeat: Repeat {
                plays: Some(3),
                autoreverse: false,
            },
            ..opacity_animation()
        };
        assert_eq!(animation.value_at(150.0), Some(0.25));
        // The second play starts over from the start value.
        assert_eq!(animation.value_at(350.0), Some(0.25));
        assert_eq!(animation.value_at(650.0), Some(0.75));
        assert!(animation.is_running(699.0));
        assert_eq!(animation.value_at(700.0), None);
    }

    #[test]
    fn autoreverse_goes_back_along_the_easing_curve() {
        let animation = Animation {
            easing: Some(crate::CubicBezier::new(0.42, 0.0, 1.0, 1.0).unwrap()),
            repeat: Repeat {
                plays: Some(1),
                autoreverse: true,
            },
            ..opacity_animation()
        };
        // A quarter of the way there and a quarter of the way back show the
        // same value.
        let there = animation.value_at(150.0).unwrap();
        let back = animation.value_at(450.0).unwrap();
        assert!((there - back).abs() < 1e-4, "{there} {back}");
        assert!(there < 0.25, "eased in");
        assert!(animation.value_at(299.0).unwrap() > 0.99);
        assert!(animation.is_running(499.0));
        assert_eq!(animation.value_at(500.0), None);
    }

    #[test]
    fn repeats_forever() {
        let animation = Animation {
            repeat: Repeat {
                plays: None,
                autoreverse: true,
            },
            ..opacity_animation()
        };
        let far = 100.0 + 400.0 * 1e6;
        assert!(animation.is_running(far + 50.0));
        assert_eq!(animation.value_at(far + 50.0), Some(0.25));
        assert_eq!(animation.value_at(far + 350.0), Some(0.25));
    }

    #[test]
    fn zero_duration_never_repeats() {
        let animation = Animation {
            duration: 0.0,
            repeat: Repeat {
                plays: None,
                autoreverse: true,
            },
            ..opacity_animation()
        };
        assert!(!animation.is_running(100.0));
    }

    #[test]
    fn zero_duration_ends_at_start() {
        let animation = Animation {
            duration: 0.0,
            ..opacity_animation()
        };
        assert_eq!(animation.value_at(99.0), Some(0.0));
        assert_eq!(animation.value_at(100.0), None);
    }
}
