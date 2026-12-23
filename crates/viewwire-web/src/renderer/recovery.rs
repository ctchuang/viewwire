//! When to set a renderer up again after it lost the GPU.

/// The wait after the first failed attempt, in milliseconds; each failure
/// after it doubles the wait, up to [`MAX_RETRY_MS`].
const FIRST_RETRY_MS: f64 = 250.0;
const MAX_RETRY_MS: f64 = 8000.0;

/// Attempts to set up a lost renderer again: one at a time, and after a
/// failure, for example while the GPU is still restarting, waiting longer
/// before each new attempt.
#[derive(Debug, Default)]
pub struct Recovery {
    in_flight: bool,
    failures: u32,
    retry_at: f64,
}

impl Recovery {
    /// Whether to start an attempt at `now`, in milliseconds. If so, no
    /// other starts until it has succeeded or failed.
    pub fn start(&mut self, now: f64) -> bool {
        if self.in_flight || now < self.retry_at {
            return false;
        }
        self.in_flight = true;
        true
    }

    /// Whether the attempt that is starting is the first since the GPU was
    /// lost.
    pub fn is_first(&self) -> bool {
        self.failures == 0
    }

    pub fn succeeded(&mut self) {
        *self = Recovery::default();
    }

    /// Records that the attempt failed at `now`, and when to try again.
    pub fn failed(&mut self, now: f64) {
        self.in_flight = false;
        self.failures += 1;
        let wait = FIRST_RETRY_MS * 2f64.powi(self.failures as i32 - 1);
        self.retry_at = now + wait.min(MAX_RETRY_MS);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_attempt_at_a_time() {
        let mut recovery = Recovery::default();
        assert!(recovery.is_first());
        assert!(recovery.start(0.0));
        assert!(!recovery.start(1.0));
        recovery.succeeded();
        assert!(recovery.start(2.0));
    }

    #[test]
    fn failures_wait_longer_each_time_up_to_a_limit() {
        let mut recovery = Recovery::default();
        let mut now = 0.0;
        assert!(recovery.start(now));
        for wait in [250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 8000.0] {
            recovery.failed(now);
            assert!(!recovery.is_first());
            assert!(!recovery.start(now + wait - 1.0));
            now += wait;
            assert!(recovery.start(now));
        }
    }

    #[test]
    fn a_success_starts_over() {
        let mut recovery = Recovery::default();
        recovery.start(0.0);
        recovery.failed(0.0);
        recovery.start(1000.0);
        recovery.succeeded();
        assert!(recovery.is_first());
        assert!(recovery.start(1000.0));
    }
}
