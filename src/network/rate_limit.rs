//! A minimal per-key rate limiter (minimum interval between calls).

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Allows at most one call per key every `min_interval`.
#[derive(Debug)]
pub struct RateLimiter {
    min_interval: Duration,
    last: Mutex<HashMap<String, Instant>>,
}

impl RateLimiter {
    pub fn new(min_interval: Duration) -> Self {
        Self {
            min_interval,
            last: Mutex::new(HashMap::new()),
        }
    }

    /// Records a call for `key` now. Returns the remaining wait time when the
    /// call is not allowed yet.
    pub fn check(&self, key: &str) -> Result<(), Duration> {
        self.check_at(key, Instant::now())
    }

    /// Same as [`Self::check`] with an explicit clock (for tests).
    pub fn check_at(&self, key: &str, now: Instant) -> Result<(), Duration> {
        let mut last = self
            .last
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(prev) = last.get(key) {
            let elapsed = now.saturating_duration_since(*prev);
            if elapsed < self.min_interval {
                return Err(self.min_interval.checked_sub(elapsed).unwrap());
            }
        }
        last.insert(key.to_owned(), now);
        Ok(())
    }

    /// Forgets every recorded call.
    pub fn reset(&self) {
        self.last
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_interval_per_key() {
        let limiter = RateLimiter::new(Duration::from_secs(10));
        let t0 = Instant::now();
        assert!(limiter.check_at("a", t0).is_ok());
        assert!(limiter.check_at("b", t0).is_ok());
        let wait = limiter
            .check_at("a", t0 + Duration::from_secs(4))
            .unwrap_err();
        assert_eq!(wait, Duration::from_secs(6));
        assert!(limiter.check_at("a", t0 + Duration::from_secs(10)).is_ok());
        limiter.reset();
        assert!(limiter.check_at("a", t0 + Duration::from_secs(11)).is_ok());
    }
}
