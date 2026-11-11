//! Spacing between operations, so a long run trips neither GitHub's limits nor local
//! endpoint-protection heuristics.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use crate::BoxError;
use crate::clock::{Clock, SystemClock};

/// Something the mirror waits on before each repository that runs git.
pub trait Waiter {
    /// Blocks until the next operation may start. An error stops the run.
    ///
    /// # Errors
    /// Whatever the implementation reports; [`Pacer`] never fails.
    fn wait(&self) -> Result<(), BoxError>;
}

/// A source of numbers in `[0, 1)`.
pub type RandomSource = Arc<dyn Fn() -> f64 + Send + Sync>;

/// Configuration for a [`Pacer`]. The default paces nothing.
#[derive(Default)]
pub struct PacerOptions {
    /// Minimum time between two operations. Zero disables pacing.
    pub interval: Duration,
    /// Fraction of `interval` that may be added at random; `0.3` means up to 30 percent extra.
    pub jitter: f64,
    /// Defaults to [`SystemClock`].
    pub clock: Option<Arc<dyn Clock>>,
    /// Returns a value in `[0, 1)`. Defaults to a std-seeded generator; tests pin it.
    pub random: Option<RandomSource>,
}

struct PacerState {
    last: Duration,
    started: bool,
}

/// Enforces a minimum interval between operations. The first call never waits.
pub struct Pacer {
    interval: Duration,
    jitter: f64,
    clock: Arc<dyn Clock>,
    random: RandomSource,
    state: Mutex<PacerState>,
}

impl Pacer {
    /// Builds a pacer; a negative or NaN jitter counts as zero.
    #[must_use]
    pub fn new(options: PacerOptions) -> Self {
        let jitter = if options.jitter.is_finite() {
            options.jitter.max(0.0)
        } else {
            0.0
        };
        Self {
            interval: options.interval,
            jitter,
            clock: options
                .clock
                .unwrap_or_else(|| Arc::new(SystemClock::new())),
            random: options.random.unwrap_or_else(|| Arc::new(system_random)),
            state: Mutex::new(PacerState {
                last: Duration::ZERO,
                started: false,
            }),
        }
    }

    /// Blocks until enough time has passed since the previous call returned.
    pub fn pace(&self) {
        // The lock is held while sleeping, as in the Go original: concurrent callers queue.
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if self.interval.is_zero() || !state.started {
            state.started = true;
            state.last = self.clock.now();
            return;
        }
        let factor = (self.jitter * (self.random)()).clamp(0.0, 1000.0);
        let factor = if factor.is_nan() { 0.0 } else { factor };
        let gap = self.interval + self.interval.mul_f64(factor);
        let remaining = (state.last + gap).saturating_sub(self.clock.now());
        if !remaining.is_zero() {
            self.clock.sleep(remaining);
        }
        state.last = self.clock.now();
    }
}

impl Waiter for Pacer {
    fn wait(&self) -> Result<(), BoxError> {
        self.pace();
        Ok(())
    }
}

fn system_random() -> f64 {
    use std::hash::{BuildHasher, Hasher, RandomState};
    // RandomState is seeded from the OS per instance, which is all the jitter needs.
    let bits = RandomState::new().build_hasher().finish() >> 11;
    bits as f64 / (1u64 << 53) as f64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::FakeClock;

    fn pacer(interval: Duration, jitter: f64, random: f64) -> (Pacer, Arc<FakeClock>) {
        let clock = Arc::new(FakeClock::new(0));
        let pacer = Pacer::new(PacerOptions {
            interval,
            jitter,
            clock: Some(Arc::clone(&clock) as Arc<dyn Clock>),
            random: Some(Arc::new(move || random)),
        });
        (pacer, clock)
    }

    #[test]
    fn does_not_wait_before_the_first_operation() {
        let (pacer, clock) = pacer(Duration::from_secs(1), 0.0, 0.0);
        pacer.pace();
        assert!(clock.sleeps().is_empty());
    }

    #[test]
    fn spaces_subsequent_operations_by_the_interval() {
        let (pacer, clock) = pacer(Duration::from_millis(750), 0.0, 0.0);
        for _ in 0..3 {
            pacer.pace();
        }
        assert_eq!(clock.sleeps(), vec![Duration::from_millis(750); 2]);
    }

    #[test]
    fn adds_jitter_within_its_bound() {
        let (pacer, clock) = pacer(Duration::from_secs(1), 0.3, 1.0);
        pacer.pace();
        pacer.pace();
        let sleeps = clock.sleeps();
        assert_eq!(sleeps.len(), 1);
        let expected = Duration::from_millis(1300);
        let diff = sleeps[0].abs_diff(expected);
        assert!(diff < Duration::from_micros(1), "slept {:?}", sleeps[0]);
    }

    #[test]
    fn zero_interval_never_waits() {
        let (pacer, clock) = pacer(Duration::ZERO, 0.5, 1.0);
        for _ in 0..5 {
            pacer.pace();
        }
        assert!(clock.sleeps().is_empty());
    }

    #[test]
    fn time_already_elapsed_counts_toward_the_interval() {
        let (pacer, clock) = pacer(Duration::from_secs(2), 0.0, 0.0);
        pacer.pace();
        clock.advance(Duration::from_millis(1500));
        pacer.pace();
        assert_eq!(clock.sleeps(), vec![Duration::from_millis(500)]);
    }

    #[test]
    fn default_random_stays_in_unit_range() {
        for _ in 0..100 {
            let value = system_random();
            assert!((0.0..1.0).contains(&value));
        }
    }

    #[test]
    fn waiter_impl_never_fails() {
        let (pacer, _clock) = pacer(Duration::from_secs(1), 0.0, 0.0);
        assert!(pacer.wait().is_ok());
    }
}
