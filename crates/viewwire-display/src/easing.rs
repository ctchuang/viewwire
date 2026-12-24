use viewwire_protocol::v1;

use crate::Error;
use crate::value::{finite, unit};

/// A cubic Bezier easing curve from (0, 0) to (1, 1) with control points
/// (x1, y1) and (x2, y2).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CubicBezier {
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
}

impl TryFrom<&v1::CubicBezier> for CubicBezier {
    type Error = Error;

    fn try_from(curve: &v1::CubicBezier) -> Result<Self, Error> {
        // x must stay in 0..=1 so that the curve is a function of time.
        Ok(CubicBezier {
            x1: unit(curve.x1, "easing x1")?,
            y1: finite(curve.y1, "easing y1")?,
            x2: unit(curve.x2, "easing x2")?,
            y2: finite(curve.y2, "easing y2")?,
        })
    }
}

/// Evaluates one coordinate of the curve at parameter `t`. With control
/// values 0, `p1`, `p2`, 1 the polynomial is `((a t + b) t + c) t`.
fn coefficients(p1: f32, p2: f32) -> (f32, f32, f32) {
    let c = 3.0 * p1;
    let b = 3.0 * (p2 - p1) - c;
    let a = 1.0 - c - b;
    (a, b, c)
}

fn sample(t: f32, (a, b, c): (f32, f32, f32)) -> f32 {
    ((a * t + b) * t + c) * t
}

fn slope(t: f32, (a, b, c): (f32, f32, f32)) -> f32 {
    (3.0 * a * t + 2.0 * b) * t + c
}

impl CubicBezier {
    pub fn new(x1: f32, y1: f32, x2: f32, y2: f32) -> Result<Self, Error> {
        CubicBezier::try_from(&v1::CubicBezier { x1, y1, x2, y2 })
    }

    /// Maps the elapsed fraction of the duration, `x`, to animation progress.
    pub fn progress(&self, x: f32) -> f32 {
        if x <= 0.0 {
            return 0.0;
        }
        if x >= 1.0 {
            return 1.0;
        }
        let cx = coefficients(self.x1, self.x2);
        let cy = coefficients(self.y1, self.y2);
        const EPSILON: f32 = 1e-6;

        // Solve x(t) = x for t. Newton's method converges fast for most
        // curves; fall back to bisection, which always converges because
        // x(t) is monotonic when x1 and x2 are in 0..=1.
        let mut t = x;
        for _ in 0..8 {
            let error = sample(t, cx) - x;
            if error.abs() < EPSILON {
                return sample(t, cy);
            }
            let d = slope(t, cx);
            if d.abs() < EPSILON {
                break;
            }
            t -= error / d;
        }

        let (mut low, mut high) = (0.0_f32, 1.0_f32);
        t = x;
        for _ in 0..64 {
            let value = sample(t, cx);
            if (value - x).abs() < EPSILON {
                break;
            }
            if value < x {
                low = t;
            } else {
                high = t;
            }
            t = (low + high) / 2.0;
        }
        sample(t, cy)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linear_curve_is_identity() {
        let linear = CubicBezier::new(0.0, 0.0, 1.0, 1.0).unwrap();
        for i in 0..=10 {
            let x = i as f32 / 10.0;
            assert!((linear.progress(x) - x).abs() < 1e-4);
        }
    }

    #[test]
    fn ease_in_out_is_symmetric_and_bounded() {
        let curve = CubicBezier::new(0.42, 0.0, 0.58, 1.0).unwrap();
        assert!((curve.progress(0.5) - 0.5).abs() < 1e-4);
        assert!(curve.progress(0.25) < 0.25);
        assert!(curve.progress(0.75) > 0.75);
        assert_eq!(curve.progress(-1.0), 0.0);
        assert_eq!(curve.progress(2.0), 1.0);
    }

    #[test]
    fn rejects_control_x_out_of_range() {
        assert_eq!(
            CubicBezier::new(1.5, 0.0, 0.5, 1.0),
            Err(Error::OutOfRange("easing x1"))
        );
    }
}
