//! Mirroring: syncing one repository, and driving a whole organization.
//!
//! The git rule here: a working copy is cloned, fetched, or fast-forwarded and nothing else.
//! No reset, no stash, no checkout, no delete. Anything that a fast-forward could disturb is
//! reported as a conflict and left exactly as found.

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::metadata::{now_rfc3339, write_metadata};
use crate::model::{Metadata, Outcome, Repository, SyncResult};
use crate::pacer::Waiter;
use crate::progress::{ProgressEvent, ProgressKind};
use crate::retry::{RetryPolicy, is_transient_git_failure};
use crate::runner::{RunError, Runner};
use crate::{BoxError, Error};

/// Discovers the repositories of an organization.
pub trait RepositorySource {
    /// Lists every repository of `organization`.
    ///
    /// # Errors
    /// Whatever the source reports.
    fn list_repositories(&self, organization: &str) -> Result<Vec<Repository>, BoxError>;
}

/// Whether git is allowed to change anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    /// Clone and fast-forward.
    #[default]
    Apply,
    /// Inspect and report what would happen; run no network command and write no metadata.
    DryRun,
}

/// A progress callback.
pub type ProgressHook<'a> = Box<dyn FnMut(&ProgressEvent) + 'a>;
/// A per-result checkpoint callback; an error aborts the run.
pub type ResultHook<'a> = Box<dyn FnMut(&SyncResult) -> Result<(), BoxError> + 'a>;

/// Options for one mirror run.
#[derive(Default)]
pub struct MirrorOptions<'a> {
    /// Receives progress events.
    pub report: Option<ProgressHook<'a>>,
    /// Waited on before each repository that runs git (skips do not wait).
    pub pacer: Option<&'a dyn Waiter>,
    /// Maps a repository's full name (`owner/name`) to the reason it is skipped.
    pub skip: HashMap<String, String>,
    /// Caps how many repositories this run processes, not counting skips. `None` is no cap;
    /// `Some(0)` processes none and reports the run as truncated.
    pub limit: Option<usize>,
    /// Called with every result as it is produced, before the next repository starts. An error
    /// aborts the run, because a checkpoint that cannot be written makes resume unsafe.
    pub on_result: Option<ResultHook<'a>>,
    /// Checked before each repository; when set, the run stops with [`Error::Cancelled`].
    pub cancel: Option<&'a AtomicBool>,
}

/// Mirrors repositories using a [`Runner`] and, for discovery, a [`RepositorySource`].
pub struct Service<'a> {
    runner: &'a dyn Runner,
    source: Option<&'a dyn RepositorySource>,
    retry: RetryPolicy,
}

impl<'a> Service<'a> {
    /// A service that can [`sync`](Self::sync) but not discover.
    #[must_use]
    pub fn new(runner: &'a dyn Runner) -> Self {
        Self {
            runner,
            source: None,
            retry: RetryPolicy::none(),
        }
    }

    /// Adds discovery.
    #[must_use]
    pub fn with_source(mut self, source: &'a dyn RepositorySource) -> Self {
        self.source = Some(source);
        self
    }

    /// Retries transient failures of network-touching git commands (clone, fetch).
    #[must_use]
    pub fn with_retry(mut self, retry: RetryPolicy) -> Self {
        self.retry = retry;
        self
    }

    /// Syncs one repository into `root/<name>`. Failures become an [`Outcome::Error`] result, so
    /// one bad repository never stops a run.
    #[must_use]
    pub fn sync(&self, repository: &Repository, root: &Path, mode: Mode) -> SyncResult {
        let path = root.join(&repository.name);
        let path_text = path.to_string_lossy().into_owned();
        let mut result = SyncResult::new(repository.clone(), path_text.clone(), Outcome::Error);

        if !is_safe_component(&repository.name) {
            result.message = "repository name is not a safe directory name".to_owned();
            return result;
        }

        match path.try_exists() {
            Ok(false) => {
                if mode == Mode::DryRun {
                    result.outcome = Outcome::Cloned;
                    result.message = "dry-run: would clone repository".to_owned();
                    return result;
                }
                if let Err(error) = self.run_git(
                    None,
                    &["clone", repository.clone_url.as_str(), path_text.as_str()],
                ) {
                    result.message = format!("clone repository: {error}");
                    return result;
                }
                result.outcome = Outcome::Cloned;
                (result.local_sha, result.remote_sha) = self.repository_shas(&path);
                return result;
            }
            Err(error) => {
                result.message = format!("inspect repository path: {error}");
                return result;
            }
            Ok(true) => {}
        }

        let status =
            match self
                .runner
                .run(Some(&path), "git", &["status", "--branch", "--porcelain"])
            {
                Ok(status) => status,
                Err(error) => {
                    result.message = format!("inspect Git status: {error}");
                    return result;
                }
            };
        (result.local_sha, result.remote_sha) = self.repository_shas(&path);
        if let Some(message) = conflict_message(&status) {
            result.outcome = Outcome::Conflict;
            result.message = message.to_owned();
            return result;
        }
        if mode == Mode::DryRun {
            result.outcome = Outcome::Updated;
            result.message = "dry-run: would fetch and fast-forward".to_owned();
            return result;
        }
        if let Err(error) = self.run_git(Some(&path), &["fetch", "origin"]) {
            result.message = format!("fetch origin: {error}");
            return result;
        }
        let merged = match self
            .runner
            .run(Some(&path), "git", &["merge", "--ff-only", "@{u}"])
        {
            Ok(output) => output,
            Err(error) => {
                result.message = format!("fast-forward working copy: {error}");
                return result;
            }
        };
        (result.local_sha, result.remote_sha) = self.repository_shas(&path);
        // Deviation: Go always reported `updated`; a fast-forward that moved nothing is `unchanged` here.
        result.outcome = if merged.contains("Already up to date") {
            Outcome::Unchanged
        } else {
            Outcome::Updated
        };
        result
    }

    /// `HEAD` and its upstream, each empty when it cannot be read.
    fn repository_shas(&self, path: &Path) -> (String, String) {
        let read = |revision: &str| {
            self.runner
                .run(Some(path), "git", &["rev-parse", revision])
                .map(|output| output.trim().to_owned())
                .unwrap_or_default()
        };
        (read("HEAD"), read("@{u}"))
    }

    /// Runs a network-touching git command, retrying transient failures. Local commands call the
    /// runner directly, because a local failure is real.
    fn run_git(&self, dir: Option<&Path>, args: &[&str]) -> Result<String, RunError> {
        let attempts = self.retry.attempts();
        let mut attempt = 1;
        loop {
            match self.runner.run(dir, "git", args) {
                Ok(output) => return Ok(output),
                Err(error) => {
                    if attempt >= attempts || !is_transient_git_failure(&error) {
                        return Err(error);
                    }
                    self.retry.wait(attempt);
                    attempt += 1;
                }
            }
        }
    }

    /// Lists the organization's repositories through the configured source.
    ///
    /// # Errors
    /// [`Error::SourceNotConfigured`], or [`Error::Discovery`] when the source fails.
    pub fn discover(&self, organization: &str) -> Result<Vec<Repository>, Error> {
        let source = self.source.ok_or(Error::SourceNotConfigured)?;
        source
            .list_repositories(organization)
            .map_err(|source| Error::Discovery {
                organization: organization.to_owned(),
                source,
            })
    }

    /// Discovers and syncs every repository of `organization` into `root/<organization>/<name>`,
    /// then (unless a dry run) writes `root/<organization>/metadata.json`.
    ///
    /// # Errors
    /// Discovery, pacer, result-hook or metadata failures, an unsafe organization name, or
    /// cancellation. Per-repository git failures are results, not errors.
    pub fn mirror_with_options(
        &self,
        organization: &str,
        root: &Path,
        mode: Mode,
        options: MirrorOptions<'_>,
    ) -> Result<Metadata, Error> {
        let MirrorOptions {
            mut report,
            pacer,
            skip,
            limit,
            mut on_result,
            cancel,
        } = options;
        if !is_safe_component(organization) {
            return Err(Error::UnsafeName {
                kind: "organization",
                name: organization.to_owned(),
            });
        }

        emit(
            &mut report,
            ProgressEvent::new(ProgressKind::DiscoveryStarted, organization),
        );
        let repositories = self.discover(organization)?;
        let total = repositories.len();
        let mut discovered = ProgressEvent::new(ProgressKind::DiscoveryCompleted, organization);
        discovered.total = total;
        emit(&mut report, discovered);

        let mut metadata = Metadata {
            organization: organization.to_owned(),
            generated_at: now_rfc3339(),
            repositories: Vec::with_capacity(total),
            truncated: false,
        };
        let organization_root = root.join(organization);
        let mut processed = 0usize;

        for (index, repository) in repositories.iter().enumerate() {
            if cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
                return Err(Error::Cancelled);
            }

            if let Some(reason) = skip.get(&repository.name_with_owner) {
                let path = organization_root
                    .join(&repository.name)
                    .to_string_lossy()
                    .into_owned();
                let mut result = SyncResult::new(repository.clone(), path, Outcome::Skipped);
                result.message.clone_from(reason);
                notify(&mut on_result, &result)?;
                emit(
                    &mut report,
                    completed_event(organization, &result, index + 1, total),
                );
                metadata.repositories.push(result);
                continue;
            }
            if limit.is_some_and(|max| processed >= max) {
                metadata.truncated = true;
                break;
            }
            if let Some(pacer) = pacer {
                pacer.wait().map_err(Error::Pacer)?;
            }

            let mut started = ProgressEvent::new(ProgressKind::RepositoryStarted, organization);
            started.repository = Some(repository.clone());
            started.completed = index;
            started.total = total;
            emit(&mut report, started);

            let result = self.sync(repository, &organization_root, mode);
            processed += 1;
            notify(&mut on_result, &result)?;
            emit(
                &mut report,
                completed_event(organization, &result, index + 1, total),
            );
            metadata.repositories.push(result);
        }

        if mode == Mode::DryRun {
            return Ok(metadata);
        }
        let metadata_path = organization_root.join("metadata.json");
        write_metadata(&metadata_path, &metadata)?;
        let mut written = ProgressEvent::new(ProgressKind::MetadataWritten, organization);
        written.completed = metadata.repositories.len();
        written.total = total;
        written.path = Some(metadata_path.to_string_lossy().into_owned());
        emit(&mut report, written);
        Ok(metadata)
    }
}

fn completed_event(
    organization: &str,
    result: &SyncResult,
    completed: usize,
    total: usize,
) -> ProgressEvent {
    let mut event = ProgressEvent::new(ProgressKind::RepositoryCompleted, organization);
    event.repository = Some(result.repository.clone());
    event.result = Some(result.clone());
    event.completed = completed;
    event.total = total;
    event
}

fn emit(report: &mut Option<ProgressHook<'_>>, event: ProgressEvent) {
    if let Some(hook) = report.as_mut() {
        hook(&event);
    }
}

fn notify(hook: &mut Option<ResultHook<'_>>, result: &SyncResult) -> Result<(), Error> {
    if let Some(hook) = hook.as_mut() {
        hook(result).map_err(|source| Error::ResultHook {
            repository: result.repository.name_with_owner.clone(),
            source,
        })?;
    }
    Ok(())
}

/// A single path component: no separators, no drive colon, not `.` or `..`.
fn is_safe_component(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.contains(['/', '\\', ':', '\0'])
}

/// Why a working copy must not be touched, from `git status --branch --porcelain`.
///
/// Checked in the Go original's order: detached, diverged, ahead, then any file entry.
/// Deviation: git prints a diverged branch as `[ahead N, behind M]`, never the word "diverged", so the Go check
/// never matched and reported it as ahead; here ahead-and-behind is diverged.
pub(crate) fn conflict_message(status: &str) -> Option<&'static str> {
    let trimmed = status.strip_suffix('\n').unwrap_or(status);
    let mut lines = trimmed.split('\n');
    let branch = lines.next().filter(|line| !line.is_empty())?;
    if branch.contains("HEAD (no branch)") {
        return Some("working copy is detached from a branch");
    }
    if branch.contains("diverged") || (branch.contains("ahead ") && branch.contains("behind ")) {
        return Some("working copy has diverged from its upstream");
    }
    if branch.contains("ahead ") {
        return Some("working copy is ahead of its upstream");
    }
    if lines.next().is_some() {
        return Some("working tree has uncommitted changes");
    }
    None
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::error::Error as _;
    use std::fs;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use super::*;
    use crate::test_support::{ScriptedRunner, TempDir, command_key};

    fn repo(name: &str) -> Repository {
        Repository {
            name: name.to_owned(),
            name_with_owner: format!("acme/{name}"),
            clone_url: format!("https://github.com/acme/{name}.git"),
            ..Repository::default()
        }
    }

    fn text(path: &Path) -> String {
        path.to_string_lossy().into_owned()
    }

    fn rev_parse_keys(path: &Path) -> (String, String) {
        (
            command_key(Some(path), "git", &["rev-parse", "HEAD"]),
            command_key(Some(path), "git", &["rev-parse", "@{u}"]),
        )
    }

    /// Clone plus both `rev-parse` answers for each name under `root/acme`.
    fn clones_for(root: &Path, names: &[&str]) -> ScriptedRunner {
        let mut runner = ScriptedRunner::default();
        for name in names {
            let path = root.join("acme").join(name);
            let url = format!("https://github.com/acme/{name}.git");
            let path_text = text(&path);
            runner.respond(
                command_key(None, "git", &["clone", url.as_str(), path_text.as_str()]),
                "",
            );
            let (head, upstream) = rev_parse_keys(&path);
            runner
                .respond(head, "local\n")
                .respond(upstream, "remote\n");
        }
        runner
    }

    struct ScriptedSource {
        repositories: Vec<Repository>,
        organization: RefCell<String>,
        error: Option<&'static str>,
    }

    impl ScriptedSource {
        fn new(repositories: Vec<Repository>) -> Self {
            Self {
                repositories,
                organization: RefCell::new(String::new()),
                error: None,
            }
        }

        fn three() -> Self {
            Self::new(vec![repo("one"), repo("two"), repo("three")])
        }
    }

    impl RepositorySource for ScriptedSource {
        fn list_repositories(&self, organization: &str) -> Result<Vec<Repository>, BoxError> {
            *self.organization.borrow_mut() = organization.to_owned();
            match self.error {
                Some(message) => Err(message.into()),
                None => Ok(self.repositories.clone()),
            }
        }
    }

    struct CountingWaiter {
        waits: Cell<usize>,
        fail: bool,
    }

    impl CountingWaiter {
        fn new(fail: bool) -> Self {
            Self {
                waits: Cell::new(0),
                fail,
            }
        }
    }

    impl Waiter for CountingWaiter {
        fn wait(&self) -> Result<(), BoxError> {
            self.waits.set(self.waits.get() + 1);
            if self.fail {
                Err("cancelled".into())
            } else {
                Ok(())
            }
        }
    }

    const STATUS_KEY_ARGS: [&str; 3] = ["status", "--branch", "--porcelain"];

    #[test]
    fn mirror_writes_a_result_for_every_discovered_repository() {
        let root = TempDir::new("mirror-all");
        let runner = clones_for(root.path(), &["api"]);
        let source = ScriptedSource::new(vec![repo("api")]);
        let metadata = Service::new(&runner)
            .with_source(&source)
            .mirror_with_options("acme", root.path(), Mode::Apply, MirrorOptions::default())
            .expect("mirror");

        assert_eq!(metadata.repositories.len(), 1);
        assert_eq!(metadata.repositories[0].outcome, Outcome::Cloned);
        assert_eq!(*source.organization.borrow(), "acme");
        let written = fs::read_to_string(root.path().join("acme").join("metadata.json"))
            .expect("metadata file");
        assert!(written.contains("\"outcome\": \"cloned\""));
    }

    #[test]
    fn sync_clones_a_missing_repository() {
        let root = TempDir::new("clone");
        let path = root.path().join("api");
        let mut runner = ScriptedRunner::default();
        let url = "https://github.com/acme/api.git";
        let path_text = text(&path);
        runner.respond(
            command_key(None, "git", &["clone", url, path_text.as_str()]),
            "",
        );
        let (head, upstream) = rev_parse_keys(&path);
        runner
            .respond(head, "local-sha\n")
            .respond(upstream, "remote-sha\n");

        let result = Service::new(&runner).sync(&repo("api"), root.path(), Mode::Apply);
        assert_eq!(result.outcome, Outcome::Cloned);
        assert_eq!(result.path, path_text);
        assert_eq!(
            (result.local_sha.as_str(), result.remote_sha.as_str()),
            ("local-sha", "remote-sha")
        );
    }

    #[test]
    fn sync_fast_forwards_a_clean_behind_working_copy() {
        let root = TempDir::new("ff");
        let path = root.path().join("api");
        fs::create_dir(&path).expect("mkdir");
        let mut runner = ScriptedRunner::default();
        runner
            .respond(
                command_key(Some(&path), "git", &STATUS_KEY_ARGS),
                "## main...origin/main [behind 1]\n",
            )
            .respond(command_key(Some(&path), "git", &["fetch", "origin"]), "")
            .respond(
                command_key(Some(&path), "git", &["merge", "--ff-only", "@{u}"]),
                "",
            );
        let (head, upstream) = rev_parse_keys(&path);
        runner
            .respond(head, "local-sha\n")
            .respond(upstream, "remote-sha\n");

        let result = Service::new(&runner).sync(&repo("api"), root.path(), Mode::Apply);
        assert_eq!(result.outcome, Outcome::Updated, "{result:?}");
        assert_eq!(
            (result.local_sha.as_str(), result.remote_sha.as_str()),
            ("local-sha", "remote-sha")
        );
        let calls = runner.calls();
        assert!(calls.iter().any(|call| call.ends_with("fetch origin")));
        assert!(
            calls
                .iter()
                .any(|call| call.ends_with("merge --ff-only @{u}"))
        );
    }

    #[test]
    fn a_fast_forward_that_moves_nothing_is_unchanged() {
        let root = TempDir::new("ff-noop");
        let path = root.path().join("api");
        fs::create_dir(&path).expect("mkdir");
        let mut runner = ScriptedRunner::default();
        runner
            .respond(
                command_key(Some(&path), "git", &STATUS_KEY_ARGS),
                "## main...origin/main\n",
            )
            .respond(command_key(Some(&path), "git", &["fetch", "origin"]), "")
            .respond(
                command_key(Some(&path), "git", &["merge", "--ff-only", "@{u}"]),
                "Already up to date.\n",
            );
        let (head, upstream) = rev_parse_keys(&path);
        runner
            .respond(head, "same-sha\n")
            .respond(upstream, "same-sha\n");

        let result = Service::new(&runner).sync(&repo("api"), root.path(), Mode::Apply);
        assert_eq!(result.outcome, Outcome::Unchanged, "{result:?}");
    }

    #[test]
    fn sync_preserves_a_dirty_working_copy_as_a_conflict_and_never_fetches() {
        let root = TempDir::new("dirty");
        let path = root.path().join("api");
        fs::create_dir(&path).expect("mkdir");
        let mut runner = ScriptedRunner::default();
        runner.respond(
            command_key(Some(&path), "git", &STATUS_KEY_ARGS),
            "## main...origin/main\n M README.md\n",
        );
        let (head, upstream) = rev_parse_keys(&path);
        runner
            .respond(head, "local-sha\n")
            .respond(upstream, "remote-sha\n");

        let result = Service::new(&runner).sync(&repo("api"), root.path(), Mode::Apply);
        assert_eq!(result.outcome, Outcome::Conflict);
        assert!(result.message.contains("uncommitted"));
        assert_eq!(
            runner.calls().len(),
            3,
            "a conflicted repository must not fetch or merge"
        );
    }

    #[test]
    fn conflict_classification_covers_detached_diverged_ahead_and_dirty() {
        assert_eq!(
            conflict_message("## HEAD (no branch)\n"),
            Some("working copy is detached from a branch")
        );
        assert_eq!(
            conflict_message("## main...origin/main [diverged]\n"),
            Some("working copy has diverged from its upstream")
        );
        assert_eq!(
            conflict_message("## main...origin/main [ahead 2]\n"),
            Some("working copy is ahead of its upstream")
        );
        assert_eq!(
            conflict_message("## main...origin/main\n?? new.txt\n"),
            Some("working tree has uncommitted changes")
        );
        // Detached outranks a dirty tree.
        assert_eq!(
            conflict_message("## HEAD (no branch)\n M a\n"),
            Some("working copy is detached from a branch")
        );
        // git's real output for a diverged branch (deviation from Go, which reported it as ahead).
        assert_eq!(
            conflict_message("## main...origin/main [ahead 1, behind 1]\n"),
            Some("working copy has diverged from its upstream")
        );
    }

    #[test]
    fn clean_and_empty_statuses_are_not_conflicts() {
        assert_eq!(conflict_message("## main...origin/main [behind 3]\n"), None);
        assert_eq!(conflict_message("## main...origin/main\n"), None);
        assert_eq!(conflict_message("## main"), None);
        assert_eq!(conflict_message(""), None);
        assert_eq!(conflict_message("\n"), None);
    }

    #[test]
    fn dry_run_of_a_missing_repository_runs_nothing() {
        let root = TempDir::new("dry-clone");
        let runner = ScriptedRunner::default();
        let result = Service::new(&runner).sync(&repo("api"), root.path(), Mode::DryRun);
        assert_eq!(result.outcome, Outcome::Cloned);
        assert_eq!(result.message, "dry-run: would clone repository");
        assert!(runner.calls().is_empty());
    }

    #[test]
    fn dry_run_of_an_existing_repository_inspects_but_never_fetches() {
        let root = TempDir::new("dry-update");
        let path = root.path().join("api");
        fs::create_dir(&path).expect("mkdir");
        let mut runner = ScriptedRunner::default();
        runner.respond(
            command_key(Some(&path), "git", &STATUS_KEY_ARGS),
            "## main...origin/main [behind 1]\n",
        );
        let (head, upstream) = rev_parse_keys(&path);
        runner.respond(head, "l\n").respond(upstream, "r\n");

        let result = Service::new(&runner).sync(&repo("api"), root.path(), Mode::DryRun);
        assert_eq!(result.outcome, Outcome::Updated);
        assert_eq!(result.message, "dry-run: would fetch and fast-forward");
        assert!(
            runner
                .calls()
                .iter()
                .all(|call| !call.contains("fetch") && !call.contains("merge"))
        );
    }

    #[test]
    fn dry_run_mirror_writes_no_metadata() {
        let root = TempDir::new("dry-mirror");
        let runner = ScriptedRunner::default();
        let source = ScriptedSource::new(vec![repo("api")]);
        let metadata = Service::new(&runner)
            .with_source(&source)
            .mirror_with_options("acme", root.path(), Mode::DryRun, MirrorOptions::default())
            .expect("mirror");
        assert_eq!(metadata.repositories.len(), 1);
        assert!(!root.path().join("acme").join("metadata.json").exists());
    }

    #[test]
    fn a_failed_clone_is_an_error_result_with_the_go_message() {
        let root = TempDir::new("clone-fail");
        let path = root.path().join("api");
        let mut runner = ScriptedRunner::default();
        let path_text = text(&path);
        runner.fail(
            command_key(
                None,
                "git",
                &[
                    "clone",
                    "https://github.com/acme/api.git",
                    path_text.as_str(),
                ],
            ),
            "remote: Repository not found.",
            "exit status 128",
        );
        let result = Service::new(&runner).sync(&repo("api"), root.path(), Mode::Apply);
        assert_eq!(result.outcome, Outcome::Error);
        assert_eq!(result.message, "clone repository: exit status 128");
    }

    #[test]
    fn unsafe_repository_names_are_refused_before_any_git_call() {
        let root = TempDir::new("unsafe");
        let runner = ScriptedRunner::default();
        for name in ["..", "a/b", "a\\b", "", "c:evil"] {
            let result = Service::new(&runner).sync(&repo(name), root.path(), Mode::Apply);
            assert_eq!(result.outcome, Outcome::Error, "{name:?}");
        }
        assert!(runner.calls().is_empty());
    }

    #[test]
    fn unsafe_organization_names_are_refused() {
        let root = TempDir::new("unsafe-org");
        let runner = ScriptedRunner::default();
        let source = ScriptedSource::three();
        let error = Service::new(&runner)
            .with_source(&source)
            .mirror_with_options("../x", root.path(), Mode::Apply, MirrorOptions::default())
            .expect_err("must fail");
        assert!(matches!(error, Error::UnsafeName { .. }));
    }

    #[test]
    fn progress_reports_discovery_and_each_repository() {
        let root = TempDir::new("progress");
        let runner = ScriptedRunner::default();
        let source = ScriptedSource::new(vec![repo("api"), repo("web")]);
        let events = RefCell::new(Vec::new());
        let options = MirrorOptions {
            report: Some(Box::new(|event: &ProgressEvent| {
                events.borrow_mut().push(event.clone())
            })),
            ..MirrorOptions::default()
        };
        Service::new(&runner)
            .with_source(&source)
            .mirror_with_options("acme", root.path(), Mode::DryRun, options)
            .expect("mirror");

        let events = events.into_inner();
        let kinds: Vec<_> = events.iter().map(|event| event.kind).collect();
        assert_eq!(
            kinds,
            vec![
                ProgressKind::DiscoveryStarted,
                ProgressKind::DiscoveryCompleted,
                ProgressKind::RepositoryStarted,
                ProgressKind::RepositoryCompleted,
                ProgressKind::RepositoryStarted,
                ProgressKind::RepositoryCompleted,
            ]
        );
        assert_eq!(events[1].total, 2);
        assert_eq!(events[3].completed, 1);
        assert_eq!(events[5].completed, 2);
    }

    #[test]
    fn a_real_run_reports_the_metadata_file_last() {
        let root = TempDir::new("progress-meta");
        let runner = clones_for(root.path(), &["api"]);
        let source = ScriptedSource::new(vec![repo("api")]);
        let events = RefCell::new(Vec::new());
        let options = MirrorOptions {
            report: Some(Box::new(|event: &ProgressEvent| {
                events.borrow_mut().push(event.clone())
            })),
            ..MirrorOptions::default()
        };
        Service::new(&runner)
            .with_source(&source)
            .mirror_with_options("acme", root.path(), Mode::Apply, options)
            .expect("mirror");
        let events = events.into_inner();
        let last = events.last().expect("events");
        assert_eq!(last.kind, ProgressKind::MetadataWritten);
        assert!(
            last.path
                .as_deref()
                .is_some_and(|p| p.ends_with("metadata.json"))
        );
    }

    #[test]
    fn discover_uses_the_source_and_requires_one() {
        let runner = ScriptedRunner::default();
        let source = ScriptedSource::new(vec![Repository {
            private: true,
            ..repo("api")
        }]);
        let found = Service::new(&runner)
            .with_source(&source)
            .discover("acme")
            .expect("discover");
        assert_eq!(found.len(), 1);
        assert!(found[0].private);
        assert_eq!(*source.organization.borrow(), "acme");
        assert!(runner.calls().is_empty(), "discovery must not run commands");

        let error = Service::new(&runner)
            .discover("acme")
            .expect_err("no source");
        assert!(matches!(error, Error::SourceNotConfigured));
    }

    #[test]
    fn a_failing_source_is_a_discovery_error_with_its_cause() {
        let runner = ScriptedRunner::default();
        let mut source = ScriptedSource::three();
        source.error = Some("boom");
        let error = Service::new(&runner).discover("acme").err();
        assert!(error.is_some());
        let error = Service::new(&runner)
            .with_source(&source)
            .discover("acme")
            .expect_err("must fail");
        assert!(matches!(error, Error::Discovery { .. }));
        assert_eq!(error.source().expect("cause").to_string(), "boom");
    }

    #[test]
    fn pacer_runs_once_per_repository_that_runs_git() {
        let root = TempDir::new("pace");
        let runner = clones_for(root.path(), &["one", "two", "three"]);
        let source = ScriptedSource::three();
        let waiter = CountingWaiter::new(false);
        let metadata = Service::new(&runner)
            .with_source(&source)
            .mirror_with_options(
                "acme",
                root.path(),
                Mode::Apply,
                MirrorOptions {
                    pacer: Some(&waiter),
                    ..MirrorOptions::default()
                },
            )
            .expect("mirror");
        assert_eq!(metadata.repositories.len(), 3);
        assert_eq!(waiter.waits.get(), 3);
    }

    #[test]
    fn pacer_still_runs_after_a_failed_repository() {
        let root = TempDir::new("pace-fail");
        let mut runner = clones_for(root.path(), &["two", "three"]);
        let failed = root.path().join("acme").join("one");
        let failed_text = text(&failed);
        runner.fail(
            command_key(
                None,
                "git",
                &[
                    "clone",
                    "https://github.com/acme/one.git",
                    failed_text.as_str(),
                ],
            ),
            "remote: Repository not found.",
            "exit status 128",
        );
        let source = ScriptedSource::three();
        let waiter = CountingWaiter::new(false);
        let metadata = Service::new(&runner)
            .with_source(&source)
            .mirror_with_options(
                "acme",
                root.path(),
                Mode::Apply,
                MirrorOptions {
                    pacer: Some(&waiter),
                    ..MirrorOptions::default()
                },
            )
            .expect("mirror");
        assert_eq!(metadata.repositories[0].outcome, Outcome::Error);
        assert_eq!(waiter.waits.get(), 3);
    }

    #[test]
    fn skipped_repositories_carry_the_reason_and_do_not_pace() {
        let root = TempDir::new("skip");
        let runner = clones_for(root.path(), &["two", "three"]);
        let source = ScriptedSource::three();
        let waiter = CountingWaiter::new(false);
        let skip = HashMap::from([("acme/one".to_owned(), "completed in run 7".to_owned())]);
        let metadata = Service::new(&runner)
            .with_source(&source)
            .mirror_with_options(
                "acme",
                root.path(),
                Mode::Apply,
                MirrorOptions {
                    pacer: Some(&waiter),
                    skip,
                    ..MirrorOptions::default()
                },
            )
            .expect("mirror");
        assert_eq!(metadata.repositories[0].outcome, Outcome::Skipped);
        assert_eq!(metadata.repositories[0].message, "completed in run 7");
        assert_eq!(waiter.waits.get(), 2);
        assert!(!metadata.truncated);
    }

    #[test]
    fn the_limit_stops_the_run_and_flags_truncation() {
        let root = TempDir::new("limit");
        let runner = clones_for(root.path(), &["one", "two"]);
        let source = ScriptedSource::three();
        let metadata = Service::new(&runner)
            .with_source(&source)
            .mirror_with_options(
                "acme",
                root.path(),
                Mode::Apply,
                MirrorOptions {
                    limit: Some(2),
                    ..MirrorOptions::default()
                },
            )
            .expect("mirror");
        assert_eq!(metadata.repositories.len(), 2);
        assert!(metadata.truncated);
        let written =
            fs::read_to_string(root.path().join("acme").join("metadata.json")).expect("metadata");
        assert!(written.contains("\"truncated\": true"));
    }

    #[test]
    fn the_limit_counts_only_processed_repositories() {
        let root = TempDir::new("limit-skip");
        let runner = clones_for(root.path(), &["two"]);
        let source = ScriptedSource::three();
        let skip = HashMap::from([("acme/one".to_owned(), "already done".to_owned())]);
        let metadata = Service::new(&runner)
            .with_source(&source)
            .mirror_with_options(
                "acme",
                root.path(),
                Mode::Apply,
                MirrorOptions {
                    limit: Some(1),
                    skip,
                    ..MirrorOptions::default()
                },
            )
            .expect("mirror");
        assert_eq!(metadata.repositories.len(), 2);
        assert_eq!(metadata.repositories[1].repository.name, "two");
        assert!(metadata.truncated);
    }

    #[test]
    fn a_limit_that_covers_everything_is_not_truncated() {
        let root = TempDir::new("limit-all");
        let runner = clones_for(root.path(), &["one", "two", "three"]);
        let source = ScriptedSource::three();
        let metadata = Service::new(&runner)
            .with_source(&source)
            .mirror_with_options(
                "acme",
                root.path(),
                Mode::Apply,
                MirrorOptions {
                    limit: Some(3),
                    ..MirrorOptions::default()
                },
            )
            .expect("mirror");
        assert_eq!(metadata.repositories.len(), 3);
        assert!(!metadata.truncated);
    }

    #[test]
    fn the_result_hook_sees_every_repository_in_order() {
        let root = TempDir::new("hook");
        let runner = clones_for(root.path(), &["two", "three"]);
        let source = ScriptedSource::three();
        let recorded = RefCell::new(Vec::new());
        let skip = HashMap::from([("acme/one".to_owned(), "already done".to_owned())]);
        let options = MirrorOptions {
            skip,
            on_result: Some(Box::new(|result: &SyncResult| {
                recorded
                    .borrow_mut()
                    .push(format!("{} {}", result.outcome, result.repository.name));
                Ok(())
            })),
            ..MirrorOptions::default()
        };
        Service::new(&runner)
            .with_source(&source)
            .mirror_with_options("acme", root.path(), Mode::Apply, options)
            .expect("mirror");
        assert_eq!(
            recorded.into_inner(),
            vec!["skipped one", "cloned two", "cloned three"]
        );
    }

    #[test]
    fn a_failing_result_hook_aborts_the_run_and_writes_no_metadata() {
        let root = TempDir::new("hook-abort");
        let runner = clones_for(root.path(), &["one"]);
        let source = ScriptedSource::three();
        let options = MirrorOptions {
            on_result: Some(Box::new(|_: &SyncResult| Err("disk full".into()))),
            ..MirrorOptions::default()
        };
        let error = Service::new(&runner)
            .with_source(&source)
            .mirror_with_options("acme", root.path(), Mode::Apply, options)
            .expect_err("must abort");
        assert!(matches!(&error, Error::ResultHook { repository, .. } if repository == "acme/one"));
        assert_eq!(error.source().expect("cause").to_string(), "disk full");
        assert!(!root.path().join("acme").join("metadata.json").exists());
    }

    #[test]
    fn a_pacer_error_stops_the_run() {
        let root = TempDir::new("pacer-stop");
        let runner = clones_for(root.path(), &["one", "two", "three"]);
        let source = ScriptedSource::three();
        let waiter = CountingWaiter::new(true);
        let error = Service::new(&runner)
            .with_source(&source)
            .mirror_with_options(
                "acme",
                root.path(),
                Mode::Apply,
                MirrorOptions {
                    pacer: Some(&waiter),
                    ..MirrorOptions::default()
                },
            )
            .expect_err("must stop");
        assert!(matches!(error, Error::Pacer(_)));
        assert_eq!(waiter.waits.get(), 1);
    }

    #[test]
    fn the_cancel_flag_stops_the_run_before_the_next_repository() {
        let root = TempDir::new("cancel");
        let runner = clones_for(root.path(), &["one"]);
        let source = ScriptedSource::three();
        let cancel = AtomicBool::new(true);
        let error = Service::new(&runner)
            .with_source(&source)
            .mirror_with_options(
                "acme",
                root.path(),
                Mode::Apply,
                MirrorOptions {
                    cancel: Some(&cancel),
                    ..MirrorOptions::default()
                },
            )
            .expect_err("must stop");
        assert!(matches!(error, Error::Cancelled));
        assert!(runner.calls().is_empty());
    }

    // --- retry ---

    const TRANSIENT_OUTPUT: &str = "fatal: unable to access 'https://github.com/acme/api.git/': Could not resolve host: github.com";

    fn recording_policy(attempts: u32) -> (RetryPolicy, Arc<Mutex<Vec<Duration>>>) {
        let sleeps = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&sleeps);
        let policy = RetryPolicy::with_attempts(attempts)
            .with_backoff(|attempt| Duration::from_secs(u64::from(attempt)))
            .with_sleep(move |wait| sink.lock().expect("lock").push(wait));
        (policy, sleeps)
    }

    fn api_clone(root: &Path) -> (std::path::PathBuf, String) {
        let path = root.join("api");
        let key = command_key(
            None,
            "git",
            &[
                "clone",
                "https://github.com/acme/api.git",
                text(&path).as_str(),
            ],
        );
        (path, key)
    }

    #[test]
    fn a_transient_clone_failure_is_retried_until_it_succeeds() {
        let root = TempDir::new("retry-ok");
        let (path, key) = api_clone(root.path());
        let mut runner = ScriptedRunner::default();
        runner
            .fail(key.clone(), TRANSIENT_OUTPUT, "exit status 128")
            .succeed_after(key.clone(), 2);
        let (head, upstream) = rev_parse_keys(&path);
        runner.respond(head, "l\n").respond(upstream, "r\n");
        let (policy, sleeps) = recording_policy(3);

        let result =
            Service::new(&runner)
                .with_retry(policy)
                .sync(&repo("api"), root.path(), Mode::Apply);
        assert_eq!(result.outcome, Outcome::Cloned, "{result:?}");
        assert_eq!(runner.count(&key), 2);
        assert_eq!(*sleeps.lock().expect("lock"), vec![Duration::from_secs(1)]);
    }

    #[test]
    fn a_permanent_clone_failure_is_not_retried() {
        let root = TempDir::new("retry-permanent");
        let (_, key) = api_clone(root.path());
        let mut runner = ScriptedRunner::default();
        runner.fail(
            key.clone(),
            "remote: Repository not found.",
            "exit status 128",
        );
        let (policy, sleeps) = recording_policy(3);

        let result =
            Service::new(&runner)
                .with_retry(policy)
                .sync(&repo("api"), root.path(), Mode::Apply);
        assert_eq!(result.outcome, Outcome::Error);
        assert_eq!(runner.count(&key), 1);
        assert!(sleeps.lock().expect("lock").is_empty());
    }

    #[test]
    fn retrying_gives_up_after_the_budget() {
        let root = TempDir::new("retry-budget");
        let (_, key) = api_clone(root.path());
        let mut runner = ScriptedRunner::default();
        runner.fail(key.clone(), TRANSIENT_OUTPUT, "exit status 128");
        let (policy, sleeps) = recording_policy(3);

        let result =
            Service::new(&runner)
                .with_retry(policy)
                .sync(&repo("api"), root.path(), Mode::Apply);
        assert_eq!(result.outcome, Outcome::Error);
        assert_eq!(result.message, "clone repository: exit status 128");
        assert_eq!(runner.count(&key), 3);
        assert_eq!(
            *sleeps.lock().expect("lock"),
            vec![Duration::from_secs(1), Duration::from_secs(2)]
        );
    }

    #[test]
    fn local_git_commands_are_never_retried() {
        let root = TempDir::new("retry-local");
        let path = root.path().join("api");
        fs::create_dir(&path).expect("mkdir");
        let mut runner = ScriptedRunner::default();
        let status_key = command_key(Some(&path), "git", &STATUS_KEY_ARGS);
        runner.fail(status_key.clone(), TRANSIENT_OUTPUT, "exit status 128");
        let (policy, _) = recording_policy(3);

        let result =
            Service::new(&runner)
                .with_retry(policy)
                .sync(&repo("api"), root.path(), Mode::Apply);
        assert_eq!(result.outcome, Outcome::Error);
        assert!(result.message.starts_with("inspect Git status: "));
        assert_eq!(runner.count(&status_key), 1);
    }
}
