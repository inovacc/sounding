//! The sync history: a SQLite database that checkpoints every repository a run finishes, so a run
//! that is killed, cancelled or capped by `--limit` is continued by the next run of the same
//! organization instead of starting over.
//!
//! Ported from the Go original's `internal/history`. The tables and columns are the same
//! (`sync_runs`, `repositories`). Deviations: timestamps have whole-second precision (Go wrote
//! nanoseconds), and a [`Run`] borrows the [`History`] it came from instead of sharing the
//! connection.
//!
//! This file is separate from Sounding's own index; its default place is
//! `%LOCALAPPDATA%\Sounding\mirror.sqlite` ([`default_history_path`]).

use std::collections::HashMap;
use std::ffi::OsString;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::types::Value;
use rusqlite::{Connection, OptionalExtension, params, params_from_iter};

use crate::metadata::format_rfc3339;
use crate::model::{Outcome, SyncResult};

/// Why the history could not be read or written.
#[derive(Debug, thiserror::Error)]
pub enum HistoryError {
    /// The folder that holds the database could not be created.
    #[error("create database directory {path}")]
    CreateDirectory {
        /// The folder.
        path: String,
        /// What the file system reported.
        #[source]
        source: io::Error,
    },
    /// A database call failed.
    #[error("{action}")]
    Database {
        /// What was being done (`start sync run`, `record repository acme/api`, ...).
        action: String,
        /// SQLite's own error, boxed so every `Result` carrying a `HistoryError` stays small.
        #[source]
        source: Box<rusqlite::Error>,
    },
}

fn database(action: impl Into<String>) -> impl FnOnce(rusqlite::Error) -> HistoryError {
    let action = action.into();
    move |source| HistoryError::Database {
        action,
        source: Box::new(source),
    }
}

/// The lifecycle state of a sync run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RunStatus {
    /// A run in flight. A run left in this state means the process died before finishing it, and
    /// it is resumable.
    Running,
    /// The run processed every repository.
    Completed,
    /// The run stopped on an error. Not resumable: rerunning starts clean.
    Failed,
    /// The run was cancelled or stopped by a repository cap. Resumable, and deliberately distinct
    /// from [`RunStatus::Failed`].
    Interrupted,
}

impl RunStatus {
    /// The lowercase name stored in the `status` column.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Completed => "completed",
            Self::Failed => "failed",
            Self::Interrupted => "interrupted",
        }
    }
}

impl fmt::Display for RunStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(self.as_str())
    }
}

/// The outcomes that mean a repository does not need to be visited again. `Error` is absent on
/// purpose: it may have been the interruption, so it is retried.
const RESUMABLE_OUTCOMES: [Outcome; 5] = [
    Outcome::Cloned,
    Outcome::Updated,
    Outcome::Unchanged,
    Outcome::Conflict,
    Outcome::Skipped,
];

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS sync_runs (
 id INTEGER PRIMARY KEY AUTOINCREMENT,
 organization TEXT NOT NULL,
 started_at TEXT NOT NULL,
 completed_at TEXT NOT NULL,
 status TEXT NOT NULL,
 dry_run INTEGER NOT NULL DEFAULT 0,
 repository_count INTEGER NOT NULL,
 error TEXT
);
CREATE TABLE IF NOT EXISTS repositories (
 id INTEGER PRIMARY KEY AUTOINCREMENT,
 sync_run_id INTEGER NOT NULL REFERENCES sync_runs(id) ON DELETE CASCADE,
 name TEXT NOT NULL,
 full_name TEXT NOT NULL,
 clone_url TEXT,
 default_branch TEXT,
 commit_sha TEXT,
 remote_sha TEXT,
 open_issues INTEGER NOT NULL DEFAULT 0,
 outcome TEXT NOT NULL,
 path TEXT,
 synced_at TEXT NOT NULL,
 message TEXT
);
CREATE INDEX IF NOT EXISTS idx_sync_runs_org_time ON sync_runs(organization, completed_at DESC);
CREATE INDEX IF NOT EXISTS idx_repositories_run ON repositories(sync_run_id);
";

/// `%LOCALAPPDATA%\Sounding\mirror.sqlite`, or `None` when `LOCALAPPDATA` is not set.
#[must_use]
pub fn default_history_path() -> Option<PathBuf> {
    history_path_in(std::env::var_os("LOCALAPPDATA"))
}

fn history_path_in(local_app_data: Option<OsString>) -> Option<PathBuf> {
    local_app_data
        .filter(|base| !base.is_empty())
        .map(|base| PathBuf::from(base).join("Sounding").join("mirror.sqlite"))
}

/// Whole-second RFC 3339 text for a point in time; a time before 1970 reads as the epoch.
fn stamp(at: SystemTime) -> String {
    format_rfc3339(at.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()))
}

/// The open history database.
pub struct History {
    conn: Connection,
}

impl fmt::Debug for History {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("History").finish_non_exhaustive()
    }
}

impl History {
    /// Opens (creating the file, its folder and the tables when missing) the database at `path`.
    ///
    /// # Errors
    /// [`HistoryError`] when the folder or the database cannot be created or initialized.
    pub fn open(path: &Path) -> Result<Self, HistoryError> {
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent).map_err(|source| HistoryError::CreateDirectory {
                path: parent.to_string_lossy().into_owned(),
                source,
            })?;
        }
        let conn = Connection::open(path).map_err(database("open sync database"))?;
        conn.execute_batch(SCHEMA)
            .map_err(database("initialize sync database"))?;
        Ok(Self { conn })
    }

    /// Opens a run in the [`RunStatus::Running`] state. The repository count and the completion
    /// time are filled in by [`Run::finish`].
    ///
    /// # Errors
    /// [`HistoryError`] when the row cannot be written.
    pub fn start_run(
        &self,
        organization: &str,
        started: SystemTime,
        dry_run: bool,
    ) -> Result<Run<'_>, HistoryError> {
        self.conn
            .execute(
                "INSERT INTO sync_runs (organization, started_at, completed_at, status, dry_run, \
                 repository_count, error) VALUES (?1, ?2, '', ?3, ?4, 0, NULL)",
                params![
                    organization,
                    stamp(started),
                    RunStatus::Running.as_str(),
                    dry_run
                ],
            )
            .map_err(database("start sync run"))?;
        Ok(Run {
            conn: &self.conn,
            id: self.conn.last_insert_rowid(),
        })
    }

    /// The most recent real (not dry) run of `organization` that is `running` or `interrupted`:
    /// what a killed process or an operator-cancelled or `--limit`-capped run leaves behind. A
    /// `failed` run is not resumable: it stopped on a real error, not an operator's choice.
    ///
    /// # Errors
    /// [`HistoryError`] when the query fails.
    pub fn resumable_run(&self, organization: &str) -> Result<Option<Run<'_>>, HistoryError> {
        let id: Option<i64> = self
            .conn
            .query_row(
                "SELECT id FROM sync_runs WHERE organization = ?1 AND status IN (?2, ?3) \
                 AND dry_run = 0 ORDER BY id DESC LIMIT 1",
                params![
                    organization,
                    RunStatus::Running.as_str(),
                    RunStatus::Interrupted.as_str()
                ],
                |row| row.get(0),
            )
            .optional()
            .map_err(database("find resumable run"))?;
        Ok(id.map(|id| Run {
            conn: &self.conn,
            id,
        }))
    }

    /// Writes a whole run at once, for callers that already have complete results and do not need
    /// checkpointing. The status is `completed`, or `failed` when `error` is given.
    ///
    /// # Errors
    /// [`HistoryError`] when a row cannot be written.
    pub fn record(
        &self,
        organization: &str,
        started: SystemTime,
        finished: SystemTime,
        dry_run: bool,
        results: &[SyncResult],
        error: Option<&str>,
    ) -> Result<(), HistoryError> {
        let run = self.start_run(organization, started, dry_run)?;
        for result in results {
            run.record_repository(result, finished)?;
        }
        let status = if error.is_some() {
            RunStatus::Failed
        } else {
            RunStatus::Completed
        };
        run.finish(status, finished, error)
    }

    /// The `status` column of run `id`, for tests.
    #[cfg(test)]
    pub(crate) fn status_of(&self, id: i64) -> String {
        self.conn
            .query_row("SELECT status FROM sync_runs WHERE id = ?1", [id], |row| {
                row.get(0)
            })
            .expect("run row")
    }
}

/// One sync run's row, open for checkpointing.
pub struct Run<'h> {
    conn: &'h Connection,
    id: i64,
}

impl Run<'_> {
    /// The run's identity.
    #[must_use]
    pub fn id(&self) -> i64 {
        self.id
    }

    /// Maps each already-finished repository (`owner/name`) to the reason a resumed run gives for
    /// skipping it (`<outcome> in run <id>`). Only the outcomes that need no second visit are
    /// returned; an `error` is absent so it is retried.
    ///
    /// # Errors
    /// [`HistoryError`] when the query fails.
    pub fn completed_repositories(&self) -> Result<HashMap<String, String>, HistoryError> {
        const ACTION: &str = "read completed repositories";
        let placeholders = vec!["?"; RESUMABLE_OUTCOMES.len()].join(",");
        let sql = format!(
            "SELECT full_name, outcome FROM repositories WHERE sync_run_id = ? \
             AND outcome IN ({placeholders})"
        );
        let values = std::iter::once(Value::Integer(self.id)).chain(
            RESUMABLE_OUTCOMES
                .iter()
                .map(|outcome| Value::Text(outcome.as_str().to_owned())),
        );
        let mut statement = self.conn.prepare(&sql).map_err(database(ACTION))?;
        let rows = statement
            .query_map(params_from_iter(values), |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(database(ACTION))?;
        let mut completed = HashMap::new();
        for row in rows {
            let (full_name, outcome) = row.map_err(database(ACTION))?;
            completed.insert(full_name, format!("{outcome} in run {}", self.id));
        }
        Ok(completed)
    }

    /// Commits one repository immediately, so a process killed at any instant leaves behind
    /// exactly the work that finished.
    ///
    /// # Errors
    /// [`HistoryError`] when the row cannot be written.
    pub fn record_repository(
        &self,
        result: &SyncResult,
        at: SystemTime,
    ) -> Result<(), HistoryError> {
        let repository = &result.repository;
        self.conn
            .execute(
                "INSERT INTO repositories (sync_run_id, name, full_name, clone_url, \
                 default_branch, commit_sha, remote_sha, open_issues, outcome, path, synced_at, \
                 message) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![
                    self.id,
                    repository.name,
                    repository.name_with_owner,
                    repository.clone_url,
                    repository.default_branch,
                    result.local_sha,
                    result.remote_sha,
                    repository.open_issues,
                    result.outcome.as_str(),
                    result.path,
                    stamp(at),
                    result.message,
                ],
            )
            .map_err(database(format!(
                "record repository {}",
                repository.name_with_owner
            )))?;
        Ok(())
    }

    /// How many repositories this run has checkpointed so far. It reads the database, never an
    /// in-memory tally, because an interrupted front end may never hand its results back.
    ///
    /// # Errors
    /// [`HistoryError`] when the query fails.
    pub fn recorded_repositories(&self) -> Result<usize, HistoryError> {
        let total: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM repositories WHERE sync_run_id = ?1",
                [self.id],
                |row| row.get(0),
            )
            .map_err(database("count run repositories"))?;
        Ok(usize::try_from(total).unwrap_or_default())
    }

    /// Closes the run with `status`, storing the repository count read from the database and the
    /// error text, if any. The run stays resumable only when the status says so.
    ///
    /// # Errors
    /// [`HistoryError`] when the count or the update fails.
    pub fn finish(
        &self,
        status: RunStatus,
        finished: SystemTime,
        error: Option<&str>,
    ) -> Result<(), HistoryError> {
        let total = i64::try_from(self.recorded_repositories()?).unwrap_or(i64::MAX);
        self.conn
            .execute(
                "UPDATE sync_runs SET status = ?1, completed_at = ?2, repository_count = ?3, \
                 error = ?4 WHERE id = ?5",
                params![status.as_str(), stamp(finished), total, error, self.id],
            )
            .map_err(database("finish sync run"))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::model::Repository;
    use crate::test_support::TempDir;

    fn at(seconds: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(seconds)
    }

    fn open(dir: &TempDir) -> History {
        History::open(&dir.path().join("mirror.sqlite")).expect("open history")
    }

    fn result_for(full_name: &str, outcome: Outcome) -> SyncResult {
        let repository = Repository {
            name: full_name.to_owned(),
            name_with_owner: full_name.to_owned(),
            default_branch: "main".to_owned(),
            ..Repository::default()
        };
        SyncResult::new(repository, String::new(), outcome)
    }

    #[test]
    fn record_stores_run_and_repository_history() {
        let dir = TempDir::new("history-record");
        let history = open(&dir);
        let mut result = result_for("acme/repo", Outcome::Updated);
        result.repository.name = "repo".to_owned();
        result.repository.open_issues = 3;
        result.local_sha = "abc".to_owned();
        result.remote_sha = "def".to_owned();
        history
            .record("acme", at(1), at(2), false, &[result], None)
            .expect("record");

        let count: i64 = history
            .conn
            .query_row("SELECT repository_count FROM sync_runs", [], |r| r.get(0))
            .expect("count");
        let issues: i64 = history
            .conn
            .query_row("SELECT open_issues FROM repositories", [], |r| r.get(0))
            .expect("issues");
        assert_eq!((count, issues), (1, 3));
    }

    #[test]
    fn start_run_records_a_running_row() {
        let dir = TempDir::new("history-start");
        let history = open(&dir);
        let run = history.start_run("acme", at(1), false).expect("start");
        assert_ne!(run.id(), 0, "a started run must have an identity");

        let (status, count): (String, i64) = history
            .conn
            .query_row(
                "SELECT status, repository_count FROM sync_runs WHERE id = ?1",
                [run.id()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .expect("row");
        assert_eq!((status.as_str(), count), ("running", 0));
    }

    #[test]
    fn finish_sets_the_status_and_the_repository_count() {
        let dir = TempDir::new("history-finish");
        let history = open(&dir);
        let run = history.start_run("acme", at(1), false).expect("start");
        run.record_repository(&result_for("acme/one", Outcome::Cloned), at(2))
            .expect("record");
        run.finish(RunStatus::Completed, at(3), None)
            .expect("finish");

        let (status, count, completed_at): (String, i64, String) = history
            .conn
            .query_row(
                "SELECT status, repository_count, completed_at FROM sync_runs WHERE id = ?1",
                [run.id()],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .expect("row");
        assert_eq!((status.as_str(), count), ("completed", 1));
        assert!(!completed_at.is_empty());
    }

    #[test]
    fn finish_stores_the_error_text() {
        let dir = TempDir::new("history-error");
        let history = open(&dir);
        let run = history.start_run("acme", at(1), false).expect("start");
        run.finish(RunStatus::Failed, at(3), Some("discovery failed"))
            .expect("finish");

        let text: String = history
            .conn
            .query_row(
                "SELECT error FROM sync_runs WHERE id = ?1",
                [run.id()],
                |r| r.get(0),
            )
            .expect("error text");
        assert_eq!(text, "discovery failed");
    }

    #[test]
    fn resumable_run_finds_an_interrupted_run_and_its_completed_repositories() {
        let dir = TempDir::new("history-resume");
        let path = dir.path().join("mirror.sqlite");
        let first_id = {
            let history = History::open(&path).expect("open");
            let run = history.start_run("acme", at(1), false).expect("start");
            for (name, outcome) in [
                ("acme/one", Outcome::Cloned),
                ("acme/two", Outcome::Conflict),
                ("acme/three", Outcome::Error),
            ] {
                run.record_repository(&result_for(name, outcome), at(2))
                    .expect("record");
            }
            // Simulate a crash: the process dies without finishing the run.
            run.id()
        };

        let reopened = History::open(&path).expect("reopen");
        let resumed = reopened
            .resumable_run("acme")
            .expect("find")
            .expect("an interrupted run");
        assert_eq!(resumed.id(), first_id);

        let completed = resumed.completed_repositories().expect("completed");
        assert_eq!(
            completed.len(),
            2,
            "cloned and conflicted only: {completed:?}"
        );
        assert!(
            !completed.contains_key("acme/three"),
            "an errored repository must be retried, not skipped"
        );
        assert_eq!(completed["acme/one"], format!("cloned in run {first_id}"));
    }

    #[test]
    fn resumable_run_ignores_finished_failed_dry_and_other_runs() {
        let dir = TempDir::new("history-ignore");
        let history = open(&dir);
        history
            .start_run("acme", at(1), false)
            .expect("start")
            .finish(RunStatus::Completed, at(2), None)
            .expect("finish");
        history.start_run("acme", at(3), true).expect("dry");
        history.start_run("other", at(4), false).expect("other");
        history
            .start_run("acme", at(5), false)
            .expect("start")
            .finish(RunStatus::Failed, at(6), Some("discovery failed"))
            .expect("finish");

        assert!(history.resumable_run("acme").expect("find").is_none());
    }

    #[test]
    fn resumable_run_finds_a_run_finished_as_interrupted() {
        let dir = TempDir::new("history-interrupted");
        let history = open(&dir);
        let run = history.start_run("acme", at(1), false).expect("start");
        run.record_repository(&result_for("acme/one", Outcome::Cloned), at(2))
            .expect("record");
        run.finish(RunStatus::Interrupted, at(3), None)
            .expect("finish");

        let resumed = history
            .resumable_run("acme")
            .expect("find")
            .expect("an interrupted run");
        assert_eq!(resumed.id(), run.id());
        let completed = resumed.completed_repositories().expect("completed");
        assert!(!completed["acme/one"].is_empty());
    }

    #[test]
    fn resumable_run_prefers_the_most_recent_run() {
        let dir = TempDir::new("history-recent");
        let history = open(&dir);
        history.start_run("acme", at(1), false).expect("older");
        let newer = history.start_run("acme", at(2), false).expect("newer");

        let resumed = history.resumable_run("acme").expect("find").expect("a run");
        assert_eq!(resumed.id(), newer.id());
    }

    #[test]
    fn recorded_repositories_is_zero_for_a_fresh_run() {
        let dir = TempDir::new("history-zero");
        let history = open(&dir);
        let run = history.start_run("acme", at(1), false).expect("start");
        assert_eq!(run.recorded_repositories().expect("count"), 0);
    }

    #[test]
    fn recorded_repositories_counts_what_was_checkpointed() {
        let dir = TempDir::new("history-count");
        let history = open(&dir);
        let run = history.start_run("acme", at(1), false).expect("start");
        for name in ["acme/one", "acme/two", "acme/three"] {
            run.record_repository(&result_for(name, Outcome::Cloned), at(2))
                .expect("record");
        }
        assert_eq!(run.recorded_repositories().expect("count"), 3);
    }

    #[test]
    fn recorded_repositories_is_not_polluted_by_another_run() {
        let dir = TempDir::new("history-isolated");
        let history = open(&dir);
        let other = history.start_run("acme", at(1), false).expect("other");
        for name in ["acme/one", "acme/two"] {
            other
                .record_repository(&result_for(name, Outcome::Cloned), at(2))
                .expect("record");
        }
        let run = history.start_run("acme", at(3), false).expect("run");
        run.record_repository(&result_for("acme/three", Outcome::Cloned), at(4))
            .expect("record");
        assert_eq!(
            run.recorded_repositories().expect("count"),
            1,
            "this run's own row only, not the other run's two"
        );
    }

    #[test]
    fn the_default_path_is_under_local_app_data() {
        let path =
            history_path_in(Some(OsString::from("C:\\Users\\x\\AppData\\Local"))).expect("a path");
        assert!(path.ends_with(Path::new("Sounding").join("mirror.sqlite")));
        assert!(path.starts_with("C:\\Users\\x\\AppData\\Local"));
        assert!(history_path_in(None).is_none());
        assert!(history_path_in(Some(OsString::new())).is_none());
    }
}
