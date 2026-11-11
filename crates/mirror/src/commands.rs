//! The two command-line workflows built on this crate, shared by the `mirror` and `verify`
//! examples and by Sounding's `mirror` and `verify` subcommands so the logic exists once.
//!
//! Results go to the `out` writer (one line per repository, then counts); diagnostics (rate-limit
//! waits, discovery totals, a missing token) go to standard error. The token is resolved the way
//! the GitHub CLI does and is never printed.

use std::collections::BTreeMap;
use std::io::{self, Write};
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use crate::history::{History, HistoryError, RunStatus};
use crate::resume::{HistoryRequest, ResumeError, run_with_history};
use crate::{
    AuthError, BoxError, Error, GithubError, GithubSource, Mode, OsRunner, Outcome, Pacer,
    PacerOptions, ProgressEvent, ProgressKind, RateLimited, ReqwestGetter, Resolved, Resolver,
    RetryPolicy, Service, SyncResult, Verifier, VerifyResult, find_repositories,
};

/// The host every command talks to.
pub const GITHUB_HOST: &str = "github.com";

/// Why a command failed.
#[derive(Debug, thiserror::Error)]
pub enum CommandError {
    /// No GitHub token could be resolved.
    #[error("resolve a GitHub token")]
    Auth(#[from] AuthError),
    /// The GitHub client could not be built.
    #[error("build the GitHub client")]
    Github(#[from] GithubError),
    /// The history database could not be opened.
    #[error("open the sync history")]
    History(#[from] HistoryError),
    /// The mirror run stopped.
    #[error("mirror {organization}")]
    Mirror {
        /// The organization being mirrored.
        organization: String,
        /// Why it stopped.
        #[source]
        source: ResumeError,
    },
    /// The verification run stopped.
    #[error("verify repositories")]
    Verify(#[from] Error),
    /// Writing a result line failed.
    #[error("write output")]
    Output(#[from] io::Error),
}

/// Resolves the GitHub token for [`GITHUB_HOST`] from the environment, `hosts.yml` or the
/// Credential Manager.
///
/// # Errors
/// [`AuthError`] when nothing yields a token.
pub fn authenticate() -> Result<Resolved, AuthError> {
    Resolver::system().resolve(GITHUB_HOST)
}

/// `authenticated as <user> (token from <source>)`; the source names where the token was found,
/// never the token.
#[must_use]
pub fn authentication_line(resolved: &Resolved) -> String {
    match &resolved.user {
        Some(user) => format!("authenticated as {user} (token from {:?})", resolved.source),
        None => format!("authenticated (token from {:?})", resolved.source),
    }
}

/// `outcome<TAB>full_name<TAB>message`.
#[must_use]
pub fn result_line(result: &SyncResult) -> String {
    format!(
        "{}\t{}\t{}",
        result.outcome, result.repository.name_with_owner, result.message
    )
}

/// `state<TAB>ahead/behind<TAB>dirty|clean<TAB>path<TAB>message`; an unknown count is `?`.
#[must_use]
pub fn verify_line(result: &VerifyResult) -> String {
    let count = |value: Option<u32>| value.map_or_else(|| "?".to_owned(), |n| n.to_string());
    format!(
        "{}\t{}/{}\t{}\t{}\t{}",
        result.state.as_str(),
        count(result.ahead),
        count(result.behind),
        if result.dirty { "dirty" } else { "clean" },
        result.path,
        result.message
    )
}

/// What [`mirror_organization`] needs besides the token.
pub struct MirrorRequest<'a> {
    /// The organization to mirror.
    pub organization: &'a str,
    /// The destination folder.
    pub dest: &'a Path,
    /// Apply, or only report what would happen.
    pub mode: Mode,
    /// Caps how many repositories are processed; `None` is no cap.
    pub limit: Option<usize>,
    /// Minimum interval between repositories; zero disables pacing.
    pub delay: Duration,
    /// Start a new run even when an interrupted one exists.
    pub no_resume: bool,
    /// The history database file.
    pub history_path: &'a Path,
    /// Raised to stop the run between repositories; it then ends `interrupted`.
    pub cancel: Option<&'a AtomicBool>,
}

/// The result of a mirror run that reached its end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MirrorReport {
    /// The run's identity in the history.
    pub run_id: i64,
    /// `completed`, or `interrupted` when the cap stopped the run.
    pub status: RunStatus,
    /// Repositories recorded for the run, read from the database; 0 for a dry run.
    pub recorded: usize,
    /// Results per outcome in this run.
    pub counts: BTreeMap<Outcome, usize>,
    /// True when the cap stopped the run before every repository was processed.
    pub truncated: bool,
    /// True when an earlier interrupted run was continued.
    pub resumed: bool,
}

impl MirrorReport {
    /// How many repositories ended in `error`.
    #[must_use]
    pub fn failed(&self) -> usize {
        self.counts.get(&Outcome::Error).copied().unwrap_or(0)
    }
}

/// Mirrors an organization with history, resume, pacing and a three-attempt retry, writing one
/// line per repository (see [`result_line`]), then a count per outcome and the number of
/// repositories recorded in the run (read from the database).
///
/// # Errors
/// [`CommandError`] when the client or the history cannot be set up, the run stops, or output
/// cannot be written. A repository that ended in `error` is not an error here: see
/// [`MirrorReport::failed`].
pub fn mirror_organization(
    resolved: &Resolved,
    request: &MirrorRequest<'_>,
    out: &mut dyn Write,
) -> Result<MirrorReport, CommandError> {
    let client = RateLimited::new(ReqwestGetter::new(GITHUB_HOST, resolved.token.clone())?)
        .with_notify(|reason, wait| eprintln!("waiting {}s: {reason}", wait.as_secs()));
    let source = GithubSource::new(client);
    match source.rate_limit() {
        Ok(core) => writeln!(
            out,
            "rate limit: {}/{} remaining, resets at unix {}",
            core.remaining, core.limit, core.reset
        )?,
        Err(error) => eprintln!("could not read the rate limit: {error}"),
    }

    let history = History::open(request.history_path)?;
    let runner = OsRunner::new(Some(resolved.token.clone()));
    let pacer = Pacer::new(PacerOptions {
        interval: request.delay,
        jitter: 0.3,
        ..PacerOptions::default()
    });
    let retry = RetryPolicy::exponential(3, Duration::from_secs(2), Duration::from_secs(60));
    let service = Service::new(&runner).with_source(&source).with_retry(retry);

    let mut counts: BTreeMap<Outcome, usize> = BTreeMap::new();
    let mut history_request = HistoryRequest::new(request.organization, request.dest);
    history_request.mode = request.mode;
    history_request.no_resume = request.no_resume;
    history_request.limit = request.limit;
    history_request.pacer = Some(&pacer);
    history_request.cancel = request.cancel;
    history_request.report = Some(Box::new(|event: &ProgressEvent| {
        if event.kind == ProgressKind::DiscoveryCompleted {
            eprintln!("discovered {} repositories", event.total);
        }
    }));
    history_request.on_result = Some(Box::new(|result: &SyncResult| -> Result<(), BoxError> {
        writeln!(out, "{}", result_line(result))?;
        *counts.entry(result.outcome).or_insert(0) += 1;
        Ok(())
    }));
    let outcome = run_with_history(&service, &history, history_request);

    writeln!(out)?;
    for (outcome, count) in &counts {
        writeln!(out, "{outcome}\t{count}")?;
    }
    let dry_run = request.mode == Mode::DryRun;
    match outcome {
        Ok(done) => {
            if done.metadata.truncated {
                writeln!(
                    out,
                    "truncated: the limit stopped the run; run again to continue"
                )?;
            }
            if dry_run {
                writeln!(out, "dry run: nothing recorded (run {})", done.run_id)?;
            } else {
                writeln!(
                    out,
                    "recorded {} repositories in run {}",
                    done.recorded, done.run_id
                )?;
            }
            Ok(MirrorReport {
                run_id: done.run_id,
                status: done.status,
                recorded: done.recorded,
                counts,
                truncated: done.metadata.truncated,
                resumed: done.resumed,
            })
        }
        Err(error) => {
            if let ResumeError::Mirror {
                run_id,
                status,
                recorded,
                finish_error,
                ..
            } = &error
            {
                match recorded {
                    Some(n) if !dry_run => writeln!(
                        out,
                        "{status}: recorded {n} repositories in run {run_id}; run again to continue"
                    )?,
                    _ => writeln!(out, "{status}: run {run_id}")?,
                }
                if let Some(finish_error) = finish_error {
                    eprintln!("could not record the run's final status: {finish_error}");
                }
            }
            Err(CommandError::Mirror {
                organization: request.organization.to_owned(),
                source: error,
            })
        }
    }
}

/// What [`verify_folder`] needs.
pub struct VerifyRequest<'a> {
    /// The folder to search for repositories.
    pub folder: &'a Path,
    /// How many folder levels to search.
    pub depth: usize,
    /// Minimum interval between remote calls; zero disables pacing.
    pub delay: Duration,
}

/// The result of a verification run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifyReport {
    /// Repositories per state name.
    pub counts: BTreeMap<&'static str, usize>,
}

/// Reports how each git repository under the folder stands against its remote, one line each
/// (see [`verify_line`]) then a count per state. Read-only: nothing is fetched, checked out or
/// written. A missing token is not an error: public repositories still verify.
///
/// # Errors
/// [`CommandError`] when the run stops or output cannot be written.
pub fn verify_folder(
    request: &VerifyRequest<'_>,
    out: &mut dyn Write,
) -> Result<VerifyReport, CommandError> {
    let token = match authenticate() {
        Ok(resolved) => {
            eprintln!("token from {:?}", resolved.source);
            Some(resolved.token)
        }
        Err(error) => {
            eprintln!("no GitHub token ({error}); continuing without one");
            None
        }
    };
    let plain = OsRunner::new(None);
    let github = OsRunner::new(token);
    let retry = RetryPolicy::exponential(3, Duration::from_secs(2), Duration::from_secs(60));
    let verifier = Verifier::new(&plain)
        .with_github_runner(&github)
        .with_retry(retry);
    let pacer = Pacer::new(PacerOptions {
        interval: request.delay,
        jitter: 0.3,
        ..PacerOptions::default()
    });

    let paths = find_repositories(request.folder, request.depth);
    eprintln!("found {} repositories", paths.len());

    let mut counts: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut write_error: Option<io::Error> = None;
    verifier.verify_many(&paths, Some(&pacer), &mut |result: &VerifyResult| {
        if let Err(error) = writeln!(out, "{}", verify_line(result)) {
            write_error.get_or_insert(error);
        }
        *counts.entry(result.state.as_str()).or_insert(0) += 1;
    })?;
    if let Some(error) = write_error {
        return Err(error.into());
    }

    writeln!(out)?;
    for (state, count) in &counts {
        writeln!(out, "{state}\t{count}")?;
    }
    Ok(VerifyReport { counts })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Repository, TokenSource, VerifyState};

    #[test]
    fn a_mirror_result_is_one_tab_separated_line() {
        let repository = Repository {
            name: "api".into(),
            name_with_owner: "acme/api".into(),
            ..Repository::default()
        };
        let mut result = SyncResult::new(repository, String::new(), Outcome::Conflict);
        result.message = "working tree has uncommitted changes".into();
        assert_eq!(
            result_line(&result),
            "conflict\tacme/api\tworking tree has uncommitted changes"
        );
    }

    #[test]
    fn a_verify_result_is_one_tab_separated_line_with_unknown_counts_as_a_question_mark() {
        let mut result = VerifyResult {
            path: "B:\\repos\\api".into(),
            branch: None,
            remote_url: None,
            local_sha: None,
            remote_sha: None,
            state: VerifyState::Ahead,
            ahead: Some(2),
            behind: None,
            behind_unknown: false,
            dirty: true,
            message: "two unpushed commits".into(),
        };
        assert_eq!(
            verify_line(&result),
            "ahead\t2/?\tdirty\tB:\\repos\\api\ttwo unpushed commits"
        );
        result.dirty = false;
        result.behind = Some(0);
        assert!(verify_line(&result).contains("\t2/0\tclean\t"));
    }

    #[test]
    fn the_authentication_line_names_the_source_and_never_the_token() {
        let resolved = Resolved {
            token: crate::Token::new("not-a-real-token"),
            user: Some("dyamm".into()),
            source: TokenSource::HostsFile,
        };
        let line = authentication_line(&resolved);
        assert_eq!(line, "authenticated as dyamm (token from HostsFile)");
        assert!(!line.contains("not-a-real-token"));
    }

    #[test]
    fn failed_counts_only_error_outcomes() {
        let report = MirrorReport {
            run_id: 1,
            status: RunStatus::Completed,
            recorded: 3,
            counts: BTreeMap::from([(Outcome::Cloned, 2), (Outcome::Error, 1)]),
            truncated: false,
            resumed: false,
        };
        assert_eq!(report.failed(), 1);
    }
}
