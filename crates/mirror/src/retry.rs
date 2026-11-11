//! Retrying network-touching git commands, and only when the failure is transient.

use std::fmt;
use std::time::Duration;

use crate::runner::RunError;

/// Substrings of git's own output that mean the network failed rather than the request being
/// wrong. Retrying these is safe; retrying anything else wastes time and can look like abuse.
/// Verbatim from the Go original.
const TRANSIENT_MESSAGES: [&str; 22] = [
    "connection reset",
    "connection was reset",
    "connection refused",
    "early eof",
    "the remote end hung up",
    "rpc failed",
    "could not resolve host",
    "could not resolve proxy",
    "operation timed out",
    "timed out",
    "network is unreachable",
    "temporary failure in name resolution",
    "gnutls_handshake() failed",
    "ssl_read",
    "http 429",
    "http 500",
    "http 502",
    "http 503",
    "http 504",
    "unexpected disconnect",
    "transfer closed",
    "empty reply from server",
];

/// Whether a failed git command is worth retrying.
#[must_use]
pub fn is_transient_git_failure(error: &RunError) -> bool {
    let haystack = format!("{} {}", error.output(), error).to_lowercase();
    TRANSIENT_MESSAGES
        .iter()
        .any(|message| haystack.contains(message))
}

/// `base << (attempt - 1)`, capped at `ceiling`. `attempt` counts from 1.
#[must_use]
pub fn exponential_backoff(attempt: u32, base: Duration, ceiling: Duration) -> Duration {
    let shift = attempt.saturating_sub(1).min(30);
    base.checked_mul(1u32 << shift)
        .map_or(ceiling, |delay| delay.min(ceiling))
}

type BackoffFn = Box<dyn Fn(u32) -> Duration + Send + Sync>;
type SleepFn = Box<dyn Fn(Duration) + Send + Sync>;

/// How often a transient git failure is retried. The default performs a single attempt and never
/// sleeps.
#[derive(Default)]
pub struct RetryPolicy {
    attempts: u32,
    backoff: Option<BackoffFn>,
    sleep: Option<SleepFn>,
}

impl RetryPolicy {
    /// One attempt, no waiting.
    #[must_use]
    pub fn none() -> Self {
        Self::default()
    }

    /// `attempts` tries (the first counts) with no waiting between them; add
    /// [`with_backoff`](Self::with_backoff) and [`with_sleep`](Self::with_sleep) to wait.
    #[must_use]
    pub fn with_attempts(attempts: u32) -> Self {
        Self {
            attempts,
            backoff: None,
            sleep: None,
        }
    }

    /// `attempts` tries with exponential backoff from `base` up to `ceiling`, sleeping the thread.
    #[must_use]
    pub fn exponential(attempts: u32, base: Duration, ceiling: Duration) -> Self {
        Self::with_attempts(attempts)
            .with_backoff(move |attempt| exponential_backoff(attempt, base, ceiling))
            .with_sleep(std::thread::sleep)
    }

    /// Sets how long to wait before the retry that follows failed attempt `n` (from 1).
    #[must_use]
    pub fn with_backoff(
        mut self,
        backoff: impl Fn(u32) -> Duration + Send + Sync + 'static,
    ) -> Self {
        self.backoff = Some(Box::new(backoff));
        self
    }

    /// Sets how the wait is performed.
    #[must_use]
    pub fn with_sleep(mut self, sleep: impl Fn(Duration) + Send + Sync + 'static) -> Self {
        self.sleep = Some(Box::new(sleep));
        self
    }

    pub(crate) fn attempts(&self) -> u32 {
        self.attempts.max(1)
    }

    pub(crate) fn wait(&self, attempt: u32) {
        let (Some(backoff), Some(sleep)) = (&self.backoff, &self.sleep) else {
            return;
        };
        let delay = backoff(attempt);
        if !delay.is_zero() {
            sleep(delay);
        }
    }
}

impl fmt::Debug for RetryPolicy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RetryPolicy")
            .field("attempts", &self.attempts())
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn error(output: &str, message: &str) -> RunError {
        RunError::new(message.to_owned(), output.to_owned())
    }

    #[test]
    fn transient_messages_are_recognised_in_output_or_error() {
        let cases = [
            (
                "fatal: unable to access: Could not resolve host: github.com",
                "exit status 128",
            ),
            ("error: RPC failed; curl 56", "exit status 128"),
            ("", "read: Connection reset by peer"),
            (
                "The requested URL returned error: HTTP 503",
                "exit status 128",
            ),
            (
                "fatal: the remote end hung up unexpectedly",
                "exit status 128",
            ),
            ("fatal: early EOF", "exit status 128"),
        ];
        for (output, message) in cases {
            assert!(
                is_transient_git_failure(&error(output, message)),
                "{output} / {message}"
            );
        }
    }

    #[test]
    fn real_failures_are_not_transient() {
        let cases = [
            "remote: Repository not found.",
            "fatal: Authentication failed",
            "fatal: refusing to merge unrelated histories",
            "Your local changes would be overwritten",
        ];
        for output in cases {
            assert!(
                !is_transient_git_failure(&error(output, "exit status 128")),
                "{output}"
            );
        }
    }

    #[test]
    fn the_message_list_has_the_go_originals_entries() {
        assert_eq!(TRANSIENT_MESSAGES.len(), 22);
        assert_eq!(TRANSIENT_MESSAGES[0], "connection reset");
        assert_eq!(TRANSIENT_MESSAGES[21], "empty reply from server");
    }

    #[test]
    fn backoff_doubles_and_caps() {
        let base = Duration::from_secs(1);
        let ceiling = Duration::from_secs(60);
        let seen: Vec<_> = (1..=8)
            .map(|n| exponential_backoff(n, base, ceiling).as_secs())
            .collect();
        assert_eq!(seen, vec![1, 2, 4, 8, 16, 32, 60, 60]);
        assert_eq!(exponential_backoff(500, base, ceiling), ceiling);
    }

    #[test]
    fn zero_value_policy_is_one_attempt() {
        assert_eq!(RetryPolicy::none().attempts(), 1);
        assert_eq!(RetryPolicy::with_attempts(0).attempts(), 1);
        assert_eq!(RetryPolicy::with_attempts(3).attempts(), 3);
        RetryPolicy::none().wait(1);
    }
}
