//! What the window is doing right now, for the activity line under the top bar. Operator, 2026-11-13: "no tengo cómo
//! saber que está en ejecución alguna cosa": an index walk Lumi started, a Lumi turn or an Organizar plan ran for
//! minutes with nothing on screen. Every long task holds a [`Busy`] while it works; the window polls [`current`].

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

/// One task in progress.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Activity {
    pub id: u64,
    /// What it does, in the person's words: "Indexando B:\platform".
    pub label: String,
    /// Units done and the total; `total` 0 when the size is not known yet.
    pub done: u64,
    pub total: u64,
    /// The unit it is on, when there is one (a repository's path).
    pub current: Option<String>,
    /// Seconds since the epoch when it started.
    pub started: u64,
    /// A task that ended in an error: it stays on screen for [`FAILED_SHOWN_SECS`] so the person sees why.
    pub failed: bool,
}

/// How long a failed task stays listed.
const FAILED_SHOWN_SECS: u64 = 600;

static ITEMS: Mutex<Vec<Activity>> = Mutex::new(Vec::new());
static NEXT: AtomicU64 = AtomicU64::new(1);

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn with<T>(f: impl FnOnce(&mut Vec<Activity>) -> T) -> T {
    let mut items = ITEMS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    f(&mut items)
}

/// A task in progress; it leaves the list when dropped, whether the task ended, failed or panicked.
pub(crate) struct Busy(u64);

/// Records a task as started.
pub(crate) fn start(label: impl Into<String>) -> Busy {
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let label = label.into();
    with(|items| {
        items.push(Activity {
            id,
            label,
            done: 0,
            total: 0,
            current: None,
            started: now(),
            failed: false,
        });
    });
    Busy(id)
}

/// Records that a task in the background ended in an error the person would not otherwise see.
pub(crate) fn failed(label: impl Into<String>) {
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let label = label.into();
    with(|items| {
        items.push(Activity {
            id,
            label,
            done: 0,
            total: 0,
            current: None,
            started: now(),
            failed: true,
        });
    });
}

impl Busy {
    /// Where the task is: `done` of `total`, on `current`.
    pub(crate) fn progress(&self, done: u64, total: u64, current: Option<&str>) {
        with(|items| {
            if let Some(a) = items.iter_mut().find(|a| a.id == self.0) {
                a.done = done;
                a.total = total;
                a.current = current.map(str::to_owned);
            }
        });
    }
}

impl Drop for Busy {
    fn drop(&mut self) {
        let id = self.0;
        with(|items| items.retain(|a| a.id != id));
    }
}

/// Everything in progress, oldest first.
pub(crate) fn current() -> Vec<Activity> {
    let cutoff = now().saturating_sub(FAILED_SHOWN_SECS);
    with(|items| {
        items.retain(|a| !a.failed || a.started >= cutoff);
        items.clone()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_task_shows_while_it_works_and_leaves_when_it_ends() {
        let before = current().len();
        {
            let busy = start("Indexando X");
            busy.progress(3, 10, Some(r"X\a"));
            let mine: Vec<_> = current().into_iter().filter(|a| a.id == busy.0).collect();
            assert_eq!(mine.len(), 1);
            assert_eq!((mine[0].done, mine[0].total), (3, 10));
            assert_eq!(mine[0].current.as_deref(), Some(r"X\a"));
        }
        assert_eq!(current().len(), before);
    }
}
