//! Fakes shared by the unit tests: a clock that advances without waiting, a scripted git runner
//! and a throwaway directory. Nothing here touches the network or the Credential Manager.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use crate::clock::Clock;
use crate::runner::{RunError, Runner};

struct FakeState {
    now: Duration,
    sleeps: Vec<Duration>,
}

/// A clock whose `sleep` only records and advances virtual time.
pub(crate) struct FakeClock {
    unix_origin: u64,
    state: Mutex<FakeState>,
}

impl FakeClock {
    pub(crate) fn new(unix_origin: u64) -> Self {
        Self {
            unix_origin,
            state: Mutex::new(FakeState {
                now: Duration::ZERO,
                sleeps: Vec::new(),
            }),
        }
    }

    pub(crate) fn sleeps(&self) -> Vec<Duration> {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .sleeps
            .clone()
    }

    pub(crate) fn advance(&self, by: Duration) {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .now += by;
    }
}

impl Clock for FakeClock {
    fn now(&self) -> Duration {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .now
    }

    fn unix_now(&self) -> u64 {
        self.unix_origin + self.now().as_secs()
    }

    fn sleep(&self, duration: Duration) {
        if duration.is_zero() {
            return;
        }
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.sleeps.push(duration);
        state.now += duration;
    }
}

/// A directory removed on drop.
pub(crate) struct TempDir {
    path: PathBuf,
}

impl TempDir {
    pub(crate) fn new(label: &str) -> Self {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "sounding-mirror-{label}-{}-{n}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        // Best effort: a leftover temp folder must not fail a test.
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

/// The key a scripted response is registered under: `<dir> <program> <args...>`.
pub(crate) fn command_key(dir: Option<&Path>, program: &str, args: &[&str]) -> String {
    let dir = dir
        .map(|d| d.to_string_lossy().into_owned())
        .unwrap_or_default();
    format!("{dir} {program} {}", args.join(" "))
}

struct Scripted {
    output: String,
    error: Option<String>,
}

/// A runner that answers from a script and records every call.
#[derive(Default)]
pub(crate) struct ScriptedRunner {
    responses: HashMap<String, Scripted>,
    succeed_after: HashMap<String, usize>,
    calls: RefCell<Vec<String>>,
    counts: RefCell<HashMap<String, usize>>,
}

impl ScriptedRunner {
    pub(crate) fn respond(&mut self, key: String, output: &str) -> &mut Self {
        self.responses.insert(
            key,
            Scripted {
                output: output.to_owned(),
                error: None,
            },
        );
        self
    }

    pub(crate) fn fail(&mut self, key: String, output: &str, message: &str) -> &mut Self {
        self.responses.insert(
            key,
            Scripted {
                output: output.to_owned(),
                error: Some(message.to_owned()),
            },
        );
        self
    }

    /// From the `attempt`-th call of `key` on, the command succeeds with no output.
    pub(crate) fn succeed_after(&mut self, key: String, attempt: usize) -> &mut Self {
        self.succeed_after.insert(key, attempt);
        self
    }

    pub(crate) fn calls(&self) -> Vec<String> {
        self.calls.borrow().clone()
    }

    pub(crate) fn count(&self, key: &str) -> usize {
        self.counts.borrow().get(key).copied().unwrap_or(0)
    }
}

impl Runner for ScriptedRunner {
    fn run(&self, dir: Option<&Path>, program: &str, args: &[&str]) -> Result<String, RunError> {
        let key = command_key(dir, program, args);
        self.calls.borrow_mut().push(key.clone());
        let count = {
            let mut counts = self.counts.borrow_mut();
            let entry = counts.entry(key.clone()).or_insert(0);
            *entry += 1;
            *entry
        };
        if self
            .succeed_after
            .get(&key)
            .is_some_and(|after| count >= *after)
        {
            return Ok(String::new());
        }
        match self.responses.get(&key) {
            Some(Scripted {
                output,
                error: Some(message),
            }) => Err(RunError::new(message.clone(), output.clone())),
            Some(Scripted {
                output,
                error: None,
            }) => Ok(output.clone()),
            None => Err(RunError::new(
                format!("unexpected command: {key}"),
                String::new(),
            )),
        }
    }
}
