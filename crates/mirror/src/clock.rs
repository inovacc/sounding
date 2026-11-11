//! The crate's only source of time, so that pacing and rate-limit waits are testable instantly.

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Time and sleeping. A fake implementation advances without waiting.
pub trait Clock: Send + Sync {
    /// Monotonic time since an arbitrary origin; only differences are meaningful.
    fn now(&self) -> Duration;
    /// Wall-clock seconds since the Unix epoch, for comparing with `X-RateLimit-Reset`.
    fn unix_now(&self) -> u64;
    /// Blocks for `duration`. A zero duration returns immediately.
    fn sleep(&self, duration: Duration);
}

/// The real clock.
#[derive(Debug)]
pub struct SystemClock {
    origin: Instant,
}

impl SystemClock {
    /// A clock whose monotonic origin is now.
    #[must_use]
    pub fn new() -> Self {
        Self {
            origin: Instant::now(),
        }
    }
}

impl Default for SystemClock {
    fn default() -> Self {
        Self::new()
    }
}

impl Clock for SystemClock {
    fn now(&self) -> Duration {
        self.origin.elapsed()
    }

    fn unix_now(&self) -> u64 {
        // A clock set before 1970 reads as 0; the only consumer compares it with a reset time
        // and falls back to exponential backoff when the difference is not positive.
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_secs())
    }

    fn sleep(&self, duration: Duration) {
        if !duration.is_zero() {
            std::thread::sleep(duration);
        }
    }
}
