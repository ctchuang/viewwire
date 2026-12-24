use std::sync::Arc;

use crate::CubicBezier;
use crate::value::Lerp;

/// An animation of one property of one layer. Times are milliseconds on the
/// display's clock.
#[derive(Clone, Debug)]
pub(crate) struct Animation<T> {
    pub from: T,
    pub to: T,
    /// Values between `from` and `to`, if the animation is a timeline.
    pub timeline: Option<Arc<Timeline<T>>>,
    /// When interpolation begins: the time the transaction was applied plus
    /// the delay.
    pub start: f64,
    /// Length of one pass from `from` to `to`.
    pub duration: f64,
    pub easing: Option<CubicBezier>,
    pub repeat: Repeat,
}

/// The points an animation passes through between its start value and its
/// target.
#[derive(Debug)]
pub(crate) struct Timeline<T> {
    /// Offsets, increasing strictly between 0 and 1, and the values there.
    pub keyframes: Vec<(f32, T)>,
    /// The easing of each segment, one more than there are keyframes, or
    /// empty for linear segments.
    pub easings: Vec<CubicBezier>,
}

impl<T: Lerp> Timeline<T> {
    /// The value at `progress` along the timeline from `from` to `to`.
    fn value_at(&self, from: T, to: T, progress: f32) -> T {
        // The segment that holds the progress; progress outside 0 to 1, from
        // an easing that overshoots, continues the first or last segment.
        let index = self
            .keyframes
            .iter()
            .take_while(|(offset, _)| *offset <= progress)
            .count();
        let point = |index: usize| match index {
            0 => (0.0, from),
            index if index > self.keyframes.len() => (1.0, to),
            index => self.keyframes[index - 1],
        };
        let (start, start_value) = point(index);
        let (end, end_value) = point(index + 1);
        let mut fraction = (progress - start) / (end - start);
        if let Some(curve) = self.easings.get(index) {
            fraction = curve.progress(fraction);
        }
        start_value.lerp(end_value, fraction)
    }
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

    /// The value to show at `now`, or `None` once the animation has ended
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
        let value = match &self.timeline {
            Some(timeline) => timeline.value_at(self.from, self.to, progress),
            None => self.from.lerp(self.to, progress),
        };
        Some(value.valid())
    }
}

/// The value to show for a property that may be animating.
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
            timeline: None,
            start: 100.0,
            duration: 200.0,
            easing: None,
            repeat: Repeat::ONCE,
        }
    }

    #[test]
    fn a_timeline_passes_through_its_keyframes() {
        let animation = Animation {
            timeline: Some(Arc::new(Timeline {
                keyframes: vec![(0.25, 2.0), (0.5, -1.0)],
                easings: Vec::new(),
            })),
            ..opacity_animation()
        };
        // From 0 up to 2 in the first quarter, down to -1 in the second,
        // then up to 1.
        assert_eq!(animation.value_at(125.0), Some(1.0));
        assert_eq!(animation.value_at(150.0), Some(2.0));
        assert_eq!(animation.value_at(175.0), Some(0.5));
        assert_eq!(animation.value_at(250.0), Some(0.0));
        assert_eq!(
            animation.value_at(299.0).map(|v| (v * 100.0).round()),
            Some(98.0)
        );
    }

    #[test]
    fn each_segment_of_a_timeline_has_its_easing() {
        let ease_in = crate::CubicBezier::new(0.42, 0.0, 1.0, 1.0).unwrap();
        let linear = crate::CubicBezier::new(0.0, 0.0, 1.0, 1.0).unwrap();
        let animation = Animation {
            timeline: Some(Arc::new(Timeline {
                keyframes: vec![(0.5, 1.0)],
                easings: vec![ease_in, linear],
            })),
            to: 0.0,
            ..opacity_animation()
        };
        // Halfway through the first segment, eased in.
        assert!(animation.value_at(150.0).unwrap() < 0.4);
        // Halfway through the second, linear.
        assert!((animation.value_at(250.0).unwrap() - 0.5).abs() < 1e-4);
    }

    #[test]
    fn an_overshooting_curve_keeps_values_valid() {
        use crate::{Color, Lens, SubtreeEffect};
        // Shoots far past the target and back below the start.
        let wild = CubicBezier::new(0.5, 100.0, 0.5, -100.0).unwrap();
        let color = |red, alpha| Color {
            red,
            green: 0.0,
            blue: 0.0,
            alpha,
        };
        let colors = Animation {
            from: color(0.5, 0.5),
            to: color(1.0, 1.0),
            timeline: None,
            start: 0.0,
            duration: 100.0,
            easing: Some(wild),
            repeat: Repeat::ONCE,
        };
        let lens = |strength| {
            SubtreeEffect::Lens(Lens {
                strength,
                radius: [0.5; 2],
            })
        };
        let lenses = Animation {
            from: lens(0.1),
            to: lens(0.8),
            timeline: None,
            start: 0.0,
            duration: 100.0,
            easing: Some(wild),
            repeat: Repeat::ONCE,
        };
        let mut overshot = false;
        for now in 1..100 {
            let c = colors.value_at(f64::from(now)).unwrap();
            assert!((0.0..=16.0).contains(&c.red), "{c:?}");
            assert!((0.0..=1.0).contains(&c.alpha), "{c:?}");
            overshot |= c.red == 16.0 || c.red == 0.0;
            let SubtreeEffect::Lens(l) = lenses.value_at(f64::from(now)).unwrap();
            assert!(
                (0.0..=crate::MAX_LENS_STRENGTH).contains(&l.strength),
                "{l:?}"
            );
        }
        assert!(overshot, "the curve should go out of range");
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
