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
    pub duration: f64,
    pub easing: Option<CubicBezier>,
}

impl<T: Lerp> Animation<T> {
    /// Whether the animation still affects what is displayed at `now`,
    /// including while it waits out its delay.
    pub fn is_running(&self, now: f64) -> bool {
        now < self.start + self.duration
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
        let elapsed = ((now - self.start) / self.duration) as f32;
        let progress = match &self.easing {
            Some(curve) => curve.progress(elapsed),
            None => elapsed,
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
    fn zero_duration_ends_at_start() {
        let animation = Animation {
            duration: 0.0,
            ..opacity_animation()
        };
        assert_eq!(animation.value_at(99.0), Some(0.0));
        assert_eq!(animation.value_at(100.0), None);
    }
}
