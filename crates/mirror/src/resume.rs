//! A mirror run that checkpoints into the [`History`] and continues an interrupted one.
//!
//! This is what the Go tool's `sync` command does around `MirrorWithOptions`: unless resuming is
//! off, the latest resumable run of the organization is continued and the repositories it already
//! finished become the skip map; otherwise a new run starts. Every result is recorded the moment
//! it is produced. The run ends `completed`, `interrupted` (cancelled, or stopped by the cap) or
//! `failed`, and the closing count is read back from the database.
//!
//! Dry runs never resume, record no repository and so never leave anything resumable.

use std::collections::HashMap;
use std::error::Error as StdError;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::SystemTime;

use crate::history::{History, HistoryError, Run, RunStatus};
use crate::model::{Metadata, Outcome, SyncResult};
use crate::pacer::Waiter;
use crate::sync::{MirrorOptions, Mode, ProgressHook, ResultHook, Service};
use crate::{BoxError, Error};

/// What to mirror and how, for [`run_with_history`].
pub struct HistoryRequest<'a> {
    /// The organization to mirror.
    pub organization: &'a str,
    /// The destination folder; working copies go to `<dest>/<organization>/<name>`.
    pub dest: &'a Path,
    /// Whether git may change anything. A dry run never resumes and records nothing.
    pub mode: Mode,
    /// Start a new run even when an interrupted one exists.
    pub no_resume: bool,
    /// Caps how many repositories this run processes; `None` is no cap.
    pub limit: Option<usize>,
    /// Waited on before each repository that runs git.
    pub pacer: Option<&'a dyn Waiter>,
    /// Checked before each repository; when set the run ends `interrupted`.
    pub cancel: Option<&'a AtomicBool>,
    /// Receives progress events.
    pub report: Option<ProgressHook<'a>>,
    /// Called with every result after it was recorded; an error aborts the run.
    pub on_result: Option<ResultHook<'a>>,
}

impl<'a> HistoryRequest<'a> {
    /// A real (not dry) run with no cap, pacing, cancellation or hooks.
    #[must_use]
    pub fn new(organization: &'a str, dest: &'a Path) -> Self {
        Self {
            organization,
            dest,
            mode: Mode::Apply,
            no_resume: false,
            limit: None,
            pacer: None,
            cancel: None,
            report: None,
            on_result: None,
        }
    }
}

/// How a finished run ended.
#[derive(Debug)]
pub struct HistoryOutcome {
    /// The metadata the mirror produced (not written for a dry run).
    pub metadata: Metadata,
    /// The run's identity in the history.
    pub run_id: i64,
    /// `completed`, or `interrupted` when the cap stopped the run.
    pub status: RunStatus,
    /// Repositories recorded for this run, read from the database (a resumed run counts what its
    /// earlier attempts recorded too). Always 0 for a dry run.
    pub recorded: usize,
    /// True when an earlier interrupted run was continued instead of starting a new one.
    pub resumed: bool,
    /// How many repositories the continued run had already finished (the skip map's size).
    pub already_completed: usize,
}

/// Why [`run_with_history`] failed.
#[derive(Debug, thiserror::Error)]
pub enum ResumeError {
    /// The history could not be read or written.
    #[error(transparent)]
    History(#[from] HistoryError),
    /// The mirror stopped; the run was marked in the history.
    #[error("mirror run {run_id} ended {status}")]
    Mirror {
        /// The run's identity in the history.
        run_id: i64,
        /// `interrupted` for a cancel, `failed` for anything else.
        status: RunStatus,
        /// Repositories recorded for the run, read from the database; `None` when that read
        /// failed.
        recorded: Option<usize>,
        /// Set when marking the run's final status failed too.
        finish_error: Option<Box<HistoryError>>,
        /// Why the mirror stopped, boxed to keep the `Result` small.
        #[source]
        source: Box<Error>,
    },
}

/// Mirrors an organization through `service`, checkpointing into `history`; see the module
/// documentation for the flow.
///
/// # Errors
/// [`ResumeError::History`] when the history fails outside the mirror, and
/// [`ResumeError::Mirror`] when the mirror stops (after the run was marked `interrupted` or
/// `failed`).
pub fn run_with_history(
    service: &Service<'_>,
    history: &History,
    request: HistoryRequest<'_>,
) -> Result<HistoryOutcome, ResumeError> {
    let HistoryRequest {
        organization,
        dest,
        mode,
        no_resume,
        limit,
        pacer,
        cancel,
        report,
        on_result: mut user_hook,
    } = request;
    let dry_run = mode == Mode::DryRun;

    let (run, skip, resumed) =
        resume_or_start(history, organization, no_resume || dry_run, dry_run)?;
    let already_completed = skip.len();

    let checkpoint = &run;
    let on_result: ResultHook<'_> = Box::new(move |result: &SyncResult| -> Result<(), BoxError> {
        // A repository skipped on resume is already in this run's history; recording it again
        // would count it twice. Deviation from org-mirror, which records it again
        // (cmd/org-mirror/cmd_sync.go OnResult), so its "recorded N" counts skips twice.
        if !dry_run && result.outcome != Outcome::Skipped {
            checkpoint.record_repository(result, SystemTime::now())?;
        }
        if let Some(hook) = user_hook.as_mut() {
            hook(result)?;
        }
        Ok(())
    });
    let options = MirrorOptions {
        report,
        pacer,
        skip,
        limit,
        on_result: Some(on_result),
        cancel,
    };
    let result = service.mirror_with_options(organization, dest, mode, options);

    let (status, error_text) = match &result {
        Ok(metadata) if metadata.truncated => (RunStatus::Interrupted, None),
        Ok(_) => (RunStatus::Completed, None),
        Err(error @ Error::Cancelled) => (RunStatus::Interrupted, Some(error_chain(error))),
        Err(error) => (RunStatus::Failed, Some(error_chain(error))),
    };
    let finished = run.finish(status, SystemTime::now(), error_text.as_deref());

    match result {
        Ok(metadata) => {
            finished?;
            Ok(HistoryOutcome {
                metadata,
                run_id: run.id(),
                status,
                recorded: run.recorded_repositories()?,
                resumed,
                already_completed,
            })
        }
        Err(source) => Err(ResumeError::Mirror {
            run_id: run.id(),
            status,
            recorded: run.recorded_repositories().ok(),
            finish_error: finished.err().map(Box::new),
            source: Box::new(source),
        }),
    }
}

/// Continues the resumable run when allowed and there is one, else starts a new run.
fn resume_or_start<'h>(
    history: &'h History,
    organization: &str,
    disabled: bool,
    dry_run: bool,
) -> Result<(Run<'h>, HashMap<String, String>, bool), HistoryError> {
    if !disabled && let Some(run) = history.resumable_run(organization)? {
        let skip = run.completed_repositories()?;
        return Ok((run, skip, true));
    }
    let run = history.start_run(organization, SystemTime::now(), dry_run)?;
    Ok((run, HashMap::new(), false))
}

/// `error: cause: cause`, so the stored text keeps the reason the top-level message drops.
fn error_chain(error: &(dyn StdError + 'static)) -> String {
    let mut text = error.to_string();
    let mut next = error.source();
    while let Some(cause) = next {
        text.push_str(": ");
        text.push_str(&cause.to_string());
        next = cause.source();
    }
    text
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::model::{Outcome, Repository};
    use crate::sync::RepositorySource;
    use crate::test_support::{ScriptedRunner, TempDir, command_key};

    struct FixedSource {
        names: Vec<&'static str>,
        fail: bool,
    }

    impl RepositorySource for FixedSource {
        fn list_repositories(&self, _: &str) -> Result<Vec<Repository>, BoxError> {
            if self.fail {
                return Err("listing refused".into());
            }
            Ok(self
                .names
                .iter()
                .map(|name| Repository {
                    name: (*name).to_owned(),
                    name_with_owner: format!("acme/{name}"),
                    clone_url: format!("https://github.com/acme/{name}.git"),
                    ..Repository::default()
                })
                .collect())
        }
    }

    fn source(names: &[&'static str]) -> FixedSource {
        FixedSource {
            names: names.to_vec(),
            fail: false,
        }
    }

    fn clone_key(dest: &Path, name: &str) -> String {
        let path = dest.join("acme").join(name).to_string_lossy().into_owned();
        let url = format!("https://github.com/acme/{name}.git");
        command_key(None, "git", &["clone", url.as_str(), path.as_str()])
    }

    /// A runner whose clone succeeds for `good` and fails (non-transient) for `bad`.
    fn runner(dest: &Path, good: &[&str], bad: &[&str]) -> ScriptedRunner {
        let mut runner = ScriptedRunner::default();
        for name in good {
            runner.respond(clone_key(dest, name), "");
        }
        for name in bad {
            runner.fail(clone_key(dest, name), "fatal: broken", "exit status 128");
        }
        runner
    }

    fn open(dir: &TempDir) -> History {
        History::open(&dir.path().join("mirror.sqlite")).expect("open history")
    }

    fn outcomes(outcome: &HistoryOutcome) -> Vec<Outcome> {
        outcome
            .metadata
            .repositories
            .iter()
            .map(|r| r.outcome)
            .collect()
    }

    #[test]
    fn a_second_run_skips_what_the_first_recorded_and_retries_errors() {
        let dir = TempDir::new("resume-second");
        let dest = TempDir::new("resume-second-dest");
        let history = open(&dir);
        let names = source(&["one", "two", "three"]);

        // First run: one clones, two fails, the cap stops before three.
        let first_runner = runner(dest.path(), &["one"], &["two"]);
        let mut request = HistoryRequest::new("acme", dest.path());
        request.limit = Some(2);
        let first = run_with_history(
            &Service::new(&first_runner).with_source(&names),
            &history,
            request,
        )
        .expect("first run");
        assert_eq!(outcomes(&first), vec![Outcome::Cloned, Outcome::Error]);
        assert_eq!(first.status, RunStatus::Interrupted);
        assert!(!first.resumed);

        // Second run: one is skipped (never cloned again), two is retried, three is cloned.
        let second_runner = runner(dest.path(), &["two", "three"], &[]);
        let second = run_with_history(
            &Service::new(&second_runner).with_source(&names),
            &history,
            HistoryRequest::new("acme", dest.path()),
        )
        .expect("second run");
        assert!(second.resumed);
        assert_eq!(second.run_id, first.run_id);
        assert_eq!(second.already_completed, 1);
        assert_eq!(
            outcomes(&second),
            vec![Outcome::Skipped, Outcome::Cloned, Outcome::Cloned]
        );
        assert_eq!(
            second.metadata.repositories[0].message,
            format!("cloned in run {}", first.run_id)
        );
        assert_eq!(second_runner.count(&clone_key(dest.path(), "one")), 0);
        assert_eq!(second_runner.count(&clone_key(dest.path(), "two")), 1);
        assert_eq!(second.status, RunStatus::Completed);
        assert_eq!(history.status_of(second.run_id), "completed");
        // first: one (cloned) + two (error); second: two (cloned) + three (cloned). The skipped
        // one is not recorded a second time.
        assert_eq!(second.recorded, 4);

        // A completed run is not resumed: the third run starts a new one.
        let third_runner = runner(dest.path(), &[], &[]);
        let third = run_with_history(
            &Service::new(&third_runner).with_source(&names),
            &history,
            HistoryRequest::new("acme", dest.path()),
        );
        // Nothing is scripted, so every clone errors; what matters is that it was a fresh run.
        let third = third.expect("third run");
        assert!(!third.resumed);
        assert_ne!(third.run_id, first.run_id);
    }

    #[test]
    fn no_resume_starts_a_new_run_even_when_one_is_interrupted() {
        let dir = TempDir::new("resume-no");
        let dest = TempDir::new("resume-no-dest");
        let history = open(&dir);
        let names = source(&["one", "two"]);

        let first_runner = runner(dest.path(), &["one"], &[]);
        let mut request = HistoryRequest::new("acme", dest.path());
        request.limit = Some(1);
        let first = run_with_history(
            &Service::new(&first_runner).with_source(&names),
            &history,
            request,
        )
        .expect("first run");
        assert_eq!(first.status, RunStatus::Interrupted);

        let second_runner = runner(dest.path(), &["one", "two"], &[]);
        let mut request = HistoryRequest::new("acme", dest.path());
        request.no_resume = true;
        let second = run_with_history(
            &Service::new(&second_runner).with_source(&names),
            &history,
            request,
        )
        .expect("second run");
        assert!(!second.resumed);
        assert_ne!(second.run_id, first.run_id);
        assert_eq!(outcomes(&second), vec![Outcome::Cloned, Outcome::Cloned]);
    }

    #[test]
    fn a_dry_run_never_resumes_and_leaves_nothing_resumable() {
        let dir = TempDir::new("resume-dry");
        let dest = TempDir::new("resume-dry-dest");
        let history = open(&dir);
        let names = source(&["one", "two"]);

        let first_runner = runner(dest.path(), &["one"], &[]);
        let mut request = HistoryRequest::new("acme", dest.path());
        request.limit = Some(1);
        let first = run_with_history(
            &Service::new(&first_runner).with_source(&names),
            &history,
            request,
        )
        .expect("first run");

        // The dry run sees nothing skipped, records nothing, and runs no git command.
        let dry_runner = runner(dest.path(), &[], &[]);
        let mut request = HistoryRequest::new("acme", dest.path());
        request.mode = Mode::DryRun;
        let dry = run_with_history(
            &Service::new(&dry_runner).with_source(&names),
            &history,
            request,
        )
        .expect("dry run");
        assert!(!dry.resumed);
        assert_ne!(dry.run_id, first.run_id);
        assert_eq!(dry.recorded, 0);
        assert_eq!(outcomes(&dry), vec![Outcome::Cloned, Outcome::Cloned]);
        assert!(dry_runner.calls().is_empty());

        // The dry run's row is final and invisible to resume: the next real run still continues
        // the first one.
        let again_runner = runner(dest.path(), &["two"], &[]);
        let again = run_with_history(
            &Service::new(&again_runner).with_source(&names),
            &history,
            HistoryRequest::new("acme", dest.path()),
        )
        .expect("real run");
        assert!(again.resumed);
        assert_eq!(again.run_id, first.run_id);
    }

    #[test]
    fn the_cancel_flag_marks_the_run_interrupted_and_resumable() {
        let dir = TempDir::new("resume-cancel");
        let dest = TempDir::new("resume-cancel-dest");
        let history = open(&dir);
        let names = source(&["one"]);
        let cancel = AtomicBool::new(true);

        let stopped_runner = runner(dest.path(), &[], &[]);
        let mut request = HistoryRequest::new("acme", dest.path());
        request.cancel = Some(&cancel);
        let error = run_with_history(
            &Service::new(&stopped_runner).with_source(&names),
            &history,
            request,
        )
        .expect_err("cancelled");
        let ResumeError::Mirror {
            run_id,
            status,
            recorded,
            source,
            ..
        } = error
        else {
            panic!("expected a mirror error");
        };
        assert!(matches!(*source, Error::Cancelled), "got {source:?}");
        assert_eq!(status, RunStatus::Interrupted);
        assert_eq!(recorded, Some(0));
        assert_eq!(history.status_of(run_id), "interrupted");
        let resumable = history.resumable_run("acme").expect("find").expect("run");
        assert_eq!(resumable.id(), run_id);
    }

    #[test]
    fn a_discovery_failure_marks_the_run_failed_and_not_resumable() {
        let dir = TempDir::new("resume-failed");
        let dest = TempDir::new("resume-failed-dest");
        let history = open(&dir);
        let failing = FixedSource {
            names: Vec::new(),
            fail: true,
        };
        let idle = runner(dest.path(), &[], &[]);
        let error = run_with_history(
            &Service::new(&idle).with_source(&failing),
            &history,
            HistoryRequest::new("acme", dest.path()),
        )
        .expect_err("discovery fails");
        let ResumeError::Mirror { run_id, status, .. } = error else {
            panic!("expected a mirror error");
        };
        assert_eq!(status, RunStatus::Failed);
        assert_eq!(history.status_of(run_id), "failed");
        assert!(history.resumable_run("acme").expect("find").is_none());
    }

    #[test]
    fn a_failing_result_hook_aborts_the_run_as_failed() {
        let dir = TempDir::new("resume-hook");
        let dest = TempDir::new("resume-hook-dest");
        let history = open(&dir);
        let names = source(&["one", "two"]);
        let scripted = runner(dest.path(), &["one", "two"], &[]);
        let mut request = HistoryRequest::new("acme", dest.path());
        request.on_result = Some(Box::new(|_: &SyncResult| Err("broken pipe".into())));
        let error = run_with_history(
            &Service::new(&scripted).with_source(&names),
            &history,
            request,
        )
        .expect_err("hook fails");
        let ResumeError::Mirror {
            status,
            recorded,
            source,
            ..
        } = error
        else {
            panic!("expected a mirror error");
        };
        assert!(
            matches!(*source, Error::ResultHook { .. }),
            "got {source:?}"
        );
        assert_eq!(status, RunStatus::Failed);
        // The checkpoint is written before the hook runs, so the first repository is recorded.
        assert_eq!(recorded, Some(1));
    }

    #[test]
    fn the_closing_count_comes_from_the_database_not_from_memory() {
        let dir = TempDir::new("resume-count");
        let dest = TempDir::new("resume-count-dest");
        let history = open(&dir);
        let names = source(&["one", "two", "three"]);

        let first_runner = runner(dest.path(), &["one", "two"], &[]);
        let mut request = HistoryRequest::new("acme", dest.path());
        request.limit = Some(2);
        let first = run_with_history(
            &Service::new(&first_runner).with_source(&names),
            &history,
            request,
        )
        .expect("first run");
        assert_eq!(first.recorded, 2);

        // The resumed run hands back three results (two skipped, one cloned) and the database
        // holds three rows for the run: the two cloned earlier plus the one cloned now; the
        // skips are not written again.
        let second_runner = runner(dest.path(), &["three"], &[]);
        let second = run_with_history(
            &Service::new(&second_runner).with_source(&names),
            &history,
            HistoryRequest::new("acme", dest.path()),
        )
        .expect("second run");
        assert_eq!(second.metadata.repositories.len(), 3);
        assert_eq!(second.recorded, 3);
        let run = history.resumable_run("acme").expect("find");
        assert!(run.is_none(), "the completed run is no longer resumable");
    }
}
