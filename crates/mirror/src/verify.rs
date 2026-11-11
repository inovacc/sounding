//! Verifying: how a local repository stands against its remote, without writing to it.
//!
//! The repositories verified here are ANALYSED by Sounding, so nothing may change them. The only
//! git commands this module runs are `rev-parse`, `symbolic-ref`, `config --get`,
//! `status --porcelain`, `cat-file -e`, `merge-base --is-ancestor`, `rev-list --count` and
//! `ls-remote`. No fetch, pull, remote update, gc or checkout. A test pins that list.
//!
//! Because nothing is fetched, git cannot tell "behind" from "diverged" when the remote tip is
//! an object the local repository does not have; that case is reported as behind with
//! `behind_unknown` set.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::BoxError;
use crate::pacer::Waiter;
use crate::retry::{RetryPolicy, is_transient_git_failure};
use crate::runner::{RunError, Runner};

const GITHUB_HOST: &str = "github.com";
const SKIPPED_FOLDERS: [&str; 3] = ["node_modules", "target", ".git"];

/// How a local repository stands against its remote branch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum VerifyState {
    /// The path is not inside a git repository.
    NotARepository,
    /// `HEAD` is not on a branch, so there is no upstream to compare with.
    Detached,
    /// The branch has no configured remote and there is no `origin` with a URL.
    NoRemote,
    /// The remote no longer has the branch.
    BranchGoneUpstream,
    /// The remote could not be reached; carries the reason (never a token).
    RemoteUnreachable(String),
    /// Local and remote tips are the same commit.
    InSync,
    /// The local branch has commits the remote does not.
    Ahead,
    /// The remote has commits the local branch does not.
    Behind,
    /// Both sides have commits the other lacks.
    Diverged,
    /// A local git command failed in a way that stops the comparison; carries the reason.
    Error(String),
}

impl VerifyState {
    /// The snake_case name, as written to JSON (without the reason some states carry).
    #[must_use]
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::NotARepository => "not_a_repository",
            Self::Detached => "detached",
            Self::NoRemote => "no_remote",
            Self::BranchGoneUpstream => "branch_gone_upstream",
            Self::RemoteUnreachable(_) => "remote_unreachable",
            Self::InSync => "in_sync",
            Self::Ahead => "ahead",
            Self::Behind => "behind",
            Self::Diverged => "diverged",
            Self::Error(_) => "error",
        }
    }
}

/// The verdict for one repository.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct VerifyResult {
    /// The path that was verified, as given.
    pub path: String,
    /// The current branch; `None` when detached or not a repository.
    pub branch: Option<String>,
    /// The remote's URL with any `user:pass@` removed.
    pub remote_url: Option<String>,
    /// `HEAD`, when it could be read.
    pub local_sha: Option<String>,
    /// The remote branch tip, when it was read.
    pub remote_sha: Option<String>,
    /// How the repository stands.
    pub state: VerifyState,
    /// Commits only the local branch has, when known.
    pub ahead: Option<u32>,
    /// Commits only the remote has, when known.
    pub behind: Option<u32>,
    /// True when `behind` could not be counted because the remote tip is not present locally.
    pub behind_unknown: bool,
    /// Whether the working tree has uncommitted changes (`status --porcelain` is not empty).
    pub dirty: bool,
    /// Human-readable detail.
    pub message: String,
}

impl VerifyResult {
    fn new(path: &Path, state: VerifyState) -> Self {
        Self {
            path: path.to_string_lossy().into_owned(),
            branch: None,
            remote_url: None,
            local_sha: None,
            remote_sha: None,
            state,
            ahead: None,
            behind: None,
            behind_unknown: false,
            dirty: false,
            message: String::new(),
        }
    }
}

/// A per-result callback for [`Verifier::verify_many`].
pub type VerifyHook<'a> = &'a mut dyn FnMut(&VerifyResult);

/// Verifies repositories using a [`Runner`]. Read-only: see the module documentation.
pub struct Verifier<'a> {
    runner: &'a dyn Runner,
    github: Option<&'a dyn Runner>,
    retry: RetryPolicy,
}

impl<'a> Verifier<'a> {
    /// A verifier whose every git call goes through `runner`. Build `runner` without a token:
    /// [`OsRunner`](crate::OsRunner) injects its token into every git call it makes.
    #[must_use]
    pub fn new(runner: &'a dyn Runner) -> Self {
        Self {
            runner,
            github: None,
            retry: RetryPolicy::none(),
        }
    }

    /// Uses `runner` (normally one carrying the GitHub token) for `ls-remote` when the remote's
    /// host is `github.com`. Local commands and other hosts never see that runner.
    #[must_use]
    pub fn with_github_runner(mut self, runner: &'a dyn Runner) -> Self {
        self.github = Some(runner);
        self
    }

    /// Retries transient `ls-remote` failures.
    #[must_use]
    pub fn with_retry(mut self, retry: RetryPolicy) -> Self {
        self.retry = retry;
        self
    }

    /// Verifies one repository. Failures become a state, never a panic or an early stop.
    #[must_use]
    pub fn verify(&self, path: &Path) -> VerifyResult {
        match self.verify_inner(path, &mut || Ok(())) {
            Ok(result) => result,
            Err(error) => {
                let mut result = VerifyResult::new(path, VerifyState::Error(error.to_string()));
                result.message = format!("verify: {error}");
                result
            }
        }
    }

    /// Verifies each path in turn, calling `on_result` with every result as it is produced. The
    /// pacer is waited on right before each network call, so repositories that never reach the
    /// network are not delayed. A failing repository never stops the rest.
    ///
    /// # Errors
    /// Only a pacer failure, which stops the run.
    pub fn verify_many(
        &self,
        paths: &[PathBuf],
        pacer: Option<&dyn Waiter>,
        on_result: VerifyHook<'_>,
    ) -> Result<Vec<VerifyResult>, crate::Error> {
        let mut results = Vec::with_capacity(paths.len());
        for path in paths {
            let mut before_network = || match pacer {
                Some(pacer) => pacer.wait(),
                None => Ok(()),
            };
            let result = self
                .verify_inner(path, &mut before_network)
                .map_err(crate::Error::Pacer)?;
            on_result(&result);
            results.push(result);
        }
        Ok(results)
    }

    fn git(&self, path: &Path, args: &[&str]) -> Result<String, RunError> {
        self.runner
            .run(Some(path), "git", args)
            .map(|output| output.trim().to_owned())
    }

    /// A config value, `None` when unset or empty.
    fn config(&self, path: &Path, key: &str) -> Option<String> {
        self.git(path, &["config", "--get", key])
            .ok()
            .filter(|value| !value.is_empty())
    }

    fn verify_inner(
        &self,
        path: &Path,
        before_network: &mut dyn FnMut() -> Result<(), BoxError>,
    ) -> Result<VerifyResult, BoxError> {
        if self.git(path, &["rev-parse", "--show-toplevel"]).is_err() {
            let mut result = VerifyResult::new(path, VerifyState::NotARepository);
            "not a git repository".clone_into(&mut result.message);
            return Ok(result);
        }
        let mut result = VerifyResult::new(path, VerifyState::Detached);
        // `GIT_OPTIONAL_LOCKS=0` is set by the runner, so this does not refresh the index.
        // A status that fails is reported as clean: the comparison below does not depend on it.
        result.dirty = self
            .git(path, &["status", "--porcelain"])
            .is_ok_and(|output| !output.is_empty());
        result.local_sha = self
            .git(path, &["rev-parse", "HEAD"])
            .ok()
            .filter(|sha| !sha.is_empty());

        let Ok(branch) = self.git(path, &["symbolic-ref", "--quiet", "--short", "HEAD"]) else {
            "HEAD is detached; there is no upstream branch to compare with"
                .clone_into(&mut result.message);
            return Ok(result);
        };
        result.branch = Some(branch.clone());

        let remote = self
            .config(path, &format!("branch.{branch}.remote"))
            .unwrap_or_else(|| "origin".to_owned());
        let Some(raw_url) = self.config(path, &format!("remote.{remote}.url")) else {
            result.state = VerifyState::NoRemote;
            result.message = format!("no URL configured for remote {remote}");
            return Ok(result);
        };
        let url = strip_userinfo(&raw_url);
        result.remote_url = Some(url.clone());
        let upstream = self
            .config(path, &format!("branch.{branch}.merge"))
            .map(|merge| {
                merge
                    .strip_prefix("refs/heads/")
                    .unwrap_or(&merge)
                    .to_owned()
            })
            .unwrap_or_else(|| branch.clone());

        before_network()?;
        let listing = match self.ls_remote(path, &raw_url, &upstream) {
            Ok(listing) => listing,
            Err(error) => {
                let reason = redact(&describe(&error), &raw_url, &url);
                result.message = format!("cannot reach {url}: {reason}");
                result.state = VerifyState::RemoteUnreachable(reason);
                return Ok(result);
            }
        };
        let wanted = format!("refs/heads/{upstream}");
        let remote_sha = listing.lines().find_map(|line| {
            let mut parts = line.split_whitespace();
            let sha = parts.next()?;
            (parts.next() == Some(wanted.as_str())).then(|| sha.to_owned())
        });
        let Some(remote_sha) = remote_sha else {
            result.state = VerifyState::BranchGoneUpstream;
            result.message = format!("{remote} no longer has branch {upstream}");
            return Ok(result);
        };
        result.remote_sha = Some(remote_sha.clone());

        self.classify(path, &remote_sha, &mut result);
        Ok(result)
    }

    /// Fills in the state and counts from the local and remote tips.
    fn classify(&self, path: &Path, remote_sha: &str, result: &mut VerifyResult) {
        let local = result.local_sha.clone();
        if local.as_deref() == Some(remote_sha) {
            result.state = VerifyState::InSync;
            result.ahead = Some(0);
            result.behind = Some(0);
            "local and remote are at the same commit".clone_into(&mut result.message);
            return;
        }
        let present = self
            .git(
                path,
                &["cat-file", "-e", &format!("{remote_sha}^{{commit}}")],
            )
            .is_ok();
        if local.is_none() || !present {
            result.state = VerifyState::Behind;
            result.behind_unknown = true;
            "upstream has commits not present locally; fetch is not done by design"
                .clone_into(&mut result.message);
            return;
        }
        let outcome = match self.is_ancestor(path, remote_sha, "HEAD") {
            Ok(true) => Ok((true, false)),
            Ok(false) => self
                .is_ancestor(path, "HEAD", remote_sha)
                .map(|behind| (false, behind)),
            Err(error) => Err(error),
        };
        match outcome {
            Ok((true, _)) => {
                result.state = VerifyState::Ahead;
                result.ahead = self.count(path, &format!("{remote_sha}..HEAD"));
                result.behind = Some(0);
                result.message = format!("{} commits ahead of upstream", show(result.ahead));
            }
            Ok((false, true)) => {
                result.state = VerifyState::Behind;
                result.behind = self.count(path, &format!("HEAD..{remote_sha}"));
                result.ahead = Some(0);
                result.message = format!("{} commits behind upstream", show(result.behind));
            }
            Ok((false, false)) => {
                result.state = VerifyState::Diverged;
                result.ahead = self.count(path, &format!("{remote_sha}..HEAD"));
                result.behind = self.count(path, &format!("HEAD..{remote_sha}"));
                result.message = format!(
                    "diverged: {} ahead, {} behind",
                    show(result.ahead),
                    show(result.behind)
                );
            }
            Err(error) => {
                let reason = describe(&error);
                result.message = format!("compare with upstream: {reason}");
                result.state = VerifyState::Error(reason);
            }
        }
    }

    /// `git merge-base --is-ancestor`: exit 1 is a plain "no"; any other failure is an error.
    fn is_ancestor(&self, path: &Path, ancestor: &str, descendant: &str) -> Result<bool, RunError> {
        match self.git(path, &["merge-base", "--is-ancestor", ancestor, descendant]) {
            Ok(_) => Ok(true),
            Err(error) if error.to_string() == "exit status 1" => Ok(false),
            Err(error) => Err(error),
        }
    }

    fn count(&self, path: &Path, range: &str) -> Option<u32> {
        self.git(path, &["rev-list", "--count", range])
            .ok()?
            .parse()
            .ok()
    }

    /// `ls-remote`, retrying transient failures. The GitHub runner is used only for GitHub URLs.
    fn ls_remote(&self, path: &Path, url: &str, upstream: &str) -> Result<String, RunError> {
        let runner = if host_of(url).is_some_and(|host| host == GITHUB_HOST) {
            self.github.unwrap_or(self.runner)
        } else {
            self.runner
        };
        let reference = format!("refs/heads/{upstream}");
        let args = ["ls-remote", url, reference.as_str()];
        let attempts = self.retry.attempts();
        let mut attempt = 1;
        loop {
            match runner.run(Some(path), "git", &args) {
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
}

fn show(count: Option<u32>) -> String {
    count.map_or_else(|| "?".to_owned(), |n| n.to_string())
}

/// The reason plus git's last line of output; carries no token (the token travels in the
/// environment).
fn describe(error: &RunError) -> String {
    let last = error
        .output()
        .lines()
        .map(str::trim)
        .rfind(|line| !line.is_empty());
    match last {
        Some(line) => format!("{error}: {line}"),
        None => error.to_string(),
    }
}

fn redact(text: &str, raw_url: &str, clean_url: &str) -> String {
    if raw_url == clean_url {
        text.to_owned()
    } else {
        text.replace(raw_url, clean_url)
    }
}

/// Removes `user:pass@` from a `scheme://` URL. Other forms (`git@host:path`) pass through.
fn strip_userinfo(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.to_owned();
    };
    let authority_end = rest.find('/').unwrap_or(rest.len());
    match rest[..authority_end].rfind('@') {
        Some(at) => format!("{scheme}://{}", &rest[at + 1..]),
        None => url.to_owned(),
    }
}

/// The lower-cased host of a `scheme://` or scp-like (`git@host:path`) URL.
fn host_of(url: &str) -> Option<String> {
    let authority = match url.split_once("://") {
        Some((_, rest)) => rest.split('/').next()?,
        None => url.split(':').next()?,
    };
    let host_port = authority.rsplit('@').next()?;
    let host = host_port.split(':').next()?;
    (!host.is_empty()).then(|| host.to_ascii_lowercase())
}

/// Finds repositories under `root`, looking at most `depth` folder levels down (`root` is level
/// 0). A folder containing `.git` (a directory, or a file for worktrees) is a repository and is
/// not descended into. `node_modules`, `target` and `.git` are never entered. Unreadable folders
/// are skipped. The result is sorted.
#[must_use]
pub fn find_repositories(root: &Path, depth: usize) -> Vec<PathBuf> {
    let mut found = Vec::new();
    walk(root, depth, &mut found);
    found.sort();
    found
}

fn walk(folder: &Path, remaining: usize, found: &mut Vec<PathBuf>) {
    if folder.join(".git").exists() {
        found.push(folder.to_path_buf());
        return;
    }
    if remaining == 0 {
        return;
    }
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let is_folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
        let name = entry.file_name();
        if is_folder && !SKIPPED_FOLDERS.iter().any(|skipped| name == *skipped) {
            walk(&entry.path(), remaining - 1, found);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;
    use crate::test_support::{ScriptedRunner, TempDir, command_key};

    const REPO: &str = "/work/repo";
    const LOCAL: &str = "1111111111111111111111111111111111111111";
    const REMOTE: &str = "2222222222222222222222222222222222222222";
    const URL: &str = "https://github.com/acme/repo.git";

    fn key(args: &[&str]) -> String {
        command_key(Some(Path::new(REPO)), "git", args)
    }

    fn ls_args() -> [&'static str; 3] {
        ["ls-remote", URL, "refs/heads/main"]
    }

    /// A clean, on-branch repository whose remote tip is `REMOTE`.
    fn scripted() -> ScriptedRunner {
        let mut runner = ScriptedRunner::default();
        runner
            .respond(key(&["rev-parse", "--show-toplevel"]), REPO)
            .respond(key(&["status", "--porcelain"]), "")
            .respond(key(&["rev-parse", "HEAD"]), &format!("{LOCAL}\n"))
            .respond(
                key(&["symbolic-ref", "--quiet", "--short", "HEAD"]),
                "main\n",
            )
            .fail(
                key(&["config", "--get", "branch.main.remote"]),
                "",
                "exit status 1",
            )
            .respond(
                key(&["config", "--get", "remote.origin.url"]),
                &format!("{URL}\n"),
            )
            .respond(
                key(&["config", "--get", "branch.main.merge"]),
                "refs/heads/main\n",
            )
            .respond(key(&ls_args()), &format!("{REMOTE}\trefs/heads/main\n"));
        runner
    }

    fn verify(runner: &ScriptedRunner) -> VerifyResult {
        Verifier::new(runner).verify(Path::new(REPO))
    }

    fn not_ancestor(runner: &mut ScriptedRunner, ancestor: &str, descendant: &str) {
        runner.fail(
            key(&["merge-base", "--is-ancestor", ancestor, descendant]),
            "",
            "exit status 1",
        );
    }

    fn object_present(runner: &mut ScriptedRunner) {
        runner.respond(
            key(&["cat-file", "-e", &format!("{REMOTE}^{{commit}}")]),
            "",
        );
    }

    #[test]
    fn not_a_repository() {
        let mut runner = ScriptedRunner::default();
        runner.fail(
            key(&["rev-parse", "--show-toplevel"]),
            "fatal: not a git repository",
            "exit status 128",
        );
        let result = verify(&runner);
        assert_eq!(result.state, VerifyState::NotARepository);
        assert_eq!(runner.calls().len(), 1);
    }

    #[test]
    fn detached_head_reports_the_local_sha() {
        let mut runner = scripted();
        runner.fail(
            key(&["symbolic-ref", "--quiet", "--short", "HEAD"]),
            "",
            "exit status 1",
        );
        let result = verify(&runner);
        assert_eq!(result.state, VerifyState::Detached);
        assert_eq!(result.local_sha.as_deref(), Some(LOCAL));
        assert_eq!(result.branch, None);
        assert_eq!(runner.count(&key(&ls_args())), 0);
    }

    #[test]
    fn no_remote() {
        let mut runner = scripted();
        runner.fail(
            key(&["config", "--get", "remote.origin.url"]),
            "",
            "exit status 1",
        );
        let result = verify(&runner);
        assert_eq!(result.state, VerifyState::NoRemote);
        assert_eq!(result.branch.as_deref(), Some("main"));
        assert_eq!(runner.count(&key(&ls_args())), 0);
    }

    #[test]
    fn configured_remote_and_upstream_name_are_used() {
        let mut runner = scripted();
        runner
            .respond(
                key(&["config", "--get", "branch.main.remote"]),
                "upstream\n",
            )
            .respond(
                key(&["config", "--get", "remote.upstream.url"]),
                "https://example.com/x.git\n",
            )
            .respond(
                key(&["config", "--get", "branch.main.merge"]),
                "refs/heads/trunk\n",
            )
            .respond(
                key(&["ls-remote", "https://example.com/x.git", "refs/heads/trunk"]),
                &format!("{LOCAL}\trefs/heads/trunk\n"),
            );
        let result = verify(&runner);
        assert_eq!(result.state, VerifyState::InSync);
    }

    #[test]
    fn branch_gone_upstream() {
        let mut runner = scripted();
        runner.respond(key(&ls_args()), "");
        let result = verify(&runner);
        assert_eq!(result.state, VerifyState::BranchGoneUpstream);
        assert_eq!(result.remote_sha, None);
    }

    #[test]
    fn unreachable_retries_transient_failures_and_names_no_token() {
        let mut runner = scripted();
        runner.fail(
            key(&ls_args()),
            "fatal: unable to access: Could not resolve host: github.com\n",
            "exit status 128",
        );
        let verifier = Verifier::new(&runner).with_retry(RetryPolicy::with_attempts(3));
        let result = verifier.verify(Path::new(REPO));
        assert_eq!(runner.count(&key(&ls_args())), 3);
        let VerifyState::RemoteUnreachable(reason) = &result.state else {
            panic!("unexpected state {:?}", result.state);
        };
        assert!(reason.contains("Could not resolve host"));
        assert!(result.message.contains(URL));
    }

    #[test]
    fn unreachable_does_not_retry_a_permanent_failure() {
        let mut runner = scripted();
        runner.fail(
            key(&ls_args()),
            "fatal: repository not found\n",
            "exit status 128",
        );
        let verifier = Verifier::new(&runner).with_retry(RetryPolicy::with_attempts(3));
        let result = verifier.verify(Path::new(REPO));
        assert_eq!(runner.count(&key(&ls_args())), 1);
        assert!(matches!(result.state, VerifyState::RemoteUnreachable(_)));
    }

    #[test]
    fn in_sync() {
        let mut runner = scripted();
        runner.respond(key(&ls_args()), &format!("{LOCAL}\trefs/heads/main\n"));
        let result = verify(&runner);
        assert_eq!(result.state, VerifyState::InSync);
        assert_eq!((result.ahead, result.behind), (Some(0), Some(0)));
        assert!(!result.dirty);
    }

    #[test]
    fn behind_with_the_object_present_is_counted() {
        let mut runner = scripted();
        object_present(&mut runner);
        not_ancestor(&mut runner, REMOTE, "HEAD");
        runner
            .respond(key(&["merge-base", "--is-ancestor", "HEAD", REMOTE]), "")
            .respond(
                key(&["rev-list", "--count", &format!("HEAD..{REMOTE}")]),
                "4\n",
            );
        let result = verify(&runner);
        assert_eq!(result.state, VerifyState::Behind);
        assert_eq!(result.behind, Some(4));
        assert_eq!(result.ahead, Some(0));
        assert!(!result.behind_unknown);
    }

    #[test]
    fn behind_with_the_object_absent_says_it_cannot_count() {
        let mut runner = scripted();
        runner.fail(
            key(&["cat-file", "-e", &format!("{REMOTE}^{{commit}}")]),
            "",
            "exit status 1",
        );
        let result = verify(&runner);
        assert_eq!(result.state, VerifyState::Behind);
        assert!(result.behind_unknown);
        assert_eq!(result.behind, None);
        assert!(
            result
                .message
                .contains("upstream has commits not present locally; fetch is not done by design")
        );
    }

    #[test]
    fn ahead_is_counted() {
        let mut runner = scripted();
        object_present(&mut runner);
        runner
            .respond(key(&["merge-base", "--is-ancestor", REMOTE, "HEAD"]), "")
            .respond(
                key(&["rev-list", "--count", &format!("{REMOTE}..HEAD")]),
                "2\n",
            );
        let result = verify(&runner);
        assert_eq!(result.state, VerifyState::Ahead);
        assert_eq!((result.ahead, result.behind), (Some(2), Some(0)));
    }

    #[test]
    fn diverged_counts_both_sides() {
        let mut runner = scripted();
        object_present(&mut runner);
        not_ancestor(&mut runner, REMOTE, "HEAD");
        not_ancestor(&mut runner, "HEAD", REMOTE);
        runner
            .respond(
                key(&["rev-list", "--count", &format!("{REMOTE}..HEAD")]),
                "3\n",
            )
            .respond(
                key(&["rev-list", "--count", &format!("HEAD..{REMOTE}")]),
                "5\n",
            );
        let result = verify(&runner);
        assert_eq!(result.state, VerifyState::Diverged);
        assert_eq!((result.ahead, result.behind), (Some(3), Some(5)));
    }

    #[test]
    fn an_unexpected_merge_base_failure_is_an_error_not_a_guess() {
        let mut runner = scripted();
        object_present(&mut runner);
        runner.fail(
            key(&["merge-base", "--is-ancestor", REMOTE, "HEAD"]),
            "fatal: bad object",
            "exit status 128",
        );
        let result = verify(&runner);
        assert!(matches!(result.state, VerifyState::Error(_)));
    }

    #[test]
    fn dirty_is_recorded_separately_from_the_state() {
        let mut runner = scripted();
        runner
            .respond(key(&["status", "--porcelain"]), " M src/lib.rs\n")
            .respond(key(&ls_args()), &format!("{LOCAL}\trefs/heads/main\n"));
        let result = verify(&runner);
        assert!(result.dirty);
        assert_eq!(result.state, VerifyState::InSync);
    }

    #[test]
    fn userinfo_is_stripped_from_the_stored_url_and_the_message() {
        let raw = "https://user:hunter2@github.com/acme/repo.git";
        let mut runner = scripted();
        runner
            .respond(
                key(&["config", "--get", "remote.origin.url"]),
                &format!("{raw}\n"),
            )
            .fail(
                key(&["ls-remote", raw, "refs/heads/main"]),
                &format!("fatal: unable to access '{raw}': HTTP 403\n"),
                "exit status 128",
            );
        let result = verify(&runner);
        assert_eq!(result.remote_url.as_deref(), Some(URL));
        let json = serde_json::to_string(&result).expect("serialize");
        assert!(!json.contains("hunter2"), "{json}");
        assert!(!result.message.contains("hunter2"));
    }

    #[test]
    fn strip_userinfo_handles_each_url_shape() {
        assert_eq!(strip_userinfo("https://a:b@host/p"), "https://host/p");
        assert_eq!(
            strip_userinfo("https://a@host:8443/p"),
            "https://host:8443/p"
        );
        assert_eq!(strip_userinfo("https://host/p@x"), "https://host/p@x");
        assert_eq!(
            strip_userinfo("git@github.com:acme/r.git"),
            "git@github.com:acme/r.git"
        );
        assert_eq!(strip_userinfo("/local/path"), "/local/path");
    }

    #[test]
    fn host_of_reads_both_url_forms() {
        assert_eq!(
            host_of("https://u:p@GitHub.com/a/b").as_deref(),
            Some("github.com")
        );
        assert_eq!(
            host_of("git@github.com:a/b.git").as_deref(),
            Some("github.com")
        );
        assert_eq!(
            host_of("https://gitlab.com:443/a").as_deref(),
            Some("gitlab.com")
        );
    }

    #[test]
    fn the_github_runner_is_used_only_for_github_urls() {
        let local = scripted();
        let mut github = ScriptedRunner::default();
        github.respond(key(&ls_args()), &format!("{LOCAL}\trefs/heads/main\n"));
        let verifier = Verifier::new(&local).with_github_runner(&github);
        let result = verifier.verify(Path::new(REPO));
        assert_eq!(result.state, VerifyState::InSync);
        assert_eq!(github.calls().len(), 1);
        assert_eq!(local.count(&key(&ls_args())), 0);

        let mut other = scripted();
        other
            .respond(
                key(&["config", "--get", "remote.origin.url"]),
                "https://example.com/x.git\n",
            )
            .respond(
                key(&["ls-remote", "https://example.com/x.git", "refs/heads/main"]),
                &format!("{LOCAL}\trefs/heads/main\n"),
            );
        let untouched = ScriptedRunner::default();
        let verifier = Verifier::new(&other).with_github_runner(&untouched);
        assert_eq!(verifier.verify(Path::new(REPO)).state, VerifyState::InSync);
        assert!(untouched.calls().is_empty());
    }

    #[test]
    fn only_read_only_git_commands_run() {
        let mut ahead = scripted();
        object_present(&mut ahead);
        ahead
            .respond(key(&["merge-base", "--is-ancestor", REMOTE, "HEAD"]), "")
            .respond(
                key(&["rev-list", "--count", &format!("{REMOTE}..HEAD")]),
                "1\n",
            );
        let mut diverged = scripted();
        object_present(&mut diverged);
        not_ancestor(&mut diverged, REMOTE, "HEAD");
        not_ancestor(&mut diverged, "HEAD", REMOTE);
        diverged
            .respond(
                key(&["rev-list", "--count", &format!("{REMOTE}..HEAD")]),
                "1\n",
            )
            .respond(
                key(&["rev-list", "--count", &format!("HEAD..{REMOTE}")]),
                "1\n",
            );
        let mut gone = scripted();
        gone.respond(key(&ls_args()), "");
        let scenarios = [scripted(), ahead, diverged, gone];

        let mut seen = 0;
        for runner in &scenarios {
            let _ = verify(runner);
            for call in runner.calls() {
                let (_, args) = call.split_once(" git ").expect("a git call");
                let words: Vec<&str> = args.split_whitespace().collect();
                let allowed = matches!(
                    words.as_slice(),
                    [
                        "rev-parse"
                            | "symbolic-ref"
                            | "cat-file"
                            | "merge-base"
                            | "rev-list"
                            | "ls-remote",
                        ..
                    ] | ["config", "--get", ..]
                        | ["status", "--porcelain"]
                );
                assert!(allowed, "not on the read-only allowlist: git {args}");
                seen += 1;
            }
        }
        assert!(seen > 20, "the scenarios barely ran: {seen} calls");
    }

    struct CountingWaiter(Cell<usize>);

    impl Waiter for CountingWaiter {
        fn wait(&self) -> Result<(), BoxError> {
            self.0.set(self.0.get() + 1);
            Ok(())
        }
    }

    #[test]
    fn verify_many_paces_only_network_calls_and_keeps_going() {
        let runner = scripted();
        // `/work/missing` has no scripted answers, so it is "not a repository" without network.
        let paths = vec![
            PathBuf::from("/work/missing"),
            PathBuf::from(REPO),
            PathBuf::from("/work/missing"),
        ];
        let waiter = CountingWaiter(Cell::new(0));
        let mut seen = Vec::new();
        let results = Verifier::new(&runner)
            .verify_many(&paths, Some(&waiter), &mut |result| {
                seen.push(result.state.as_str());
            })
            .expect("no pacer error");
        assert_eq!(results.len(), 3);
        assert_eq!(seen, ["not_a_repository", "behind", "not_a_repository"]);
        assert_eq!(waiter.0.get(), 1);
    }

    #[test]
    fn state_serializes_as_snake_case() {
        let json = serde_json::to_string(&VerifyState::BranchGoneUpstream).expect("serialize");
        assert_eq!(json, "\"branch_gone_upstream\"");
        let json =
            serde_json::to_string(&VerifyState::RemoteUnreachable("x".into())).expect("serialize");
        assert_eq!(json, "{\"remote_unreachable\":\"x\"}");
    }

    fn make_repo(root: &Path, relative: &str) {
        fs::create_dir_all(root.join(relative).join(".git")).expect("create repo");
    }

    #[test]
    fn find_repositories_respects_depth_skips_and_does_not_descend() {
        let temp = TempDir::new("find");
        let root = temp.path();
        make_repo(root, "a");
        make_repo(root, "b/c");
        make_repo(root, "a/inner");
        make_repo(root, "node_modules/dep");
        make_repo(root, "target/debug/x");
        make_repo(root, "b/c/d/e/f");
        make_repo(root, "x/y/z/deep");
        fs::create_dir_all(root.join("plain/empty")).expect("create folder");
        // A worktree-style `.git` file marks a repository too.
        fs::create_dir_all(root.join("wt")).expect("create folder");
        fs::write(root.join("wt/.git"), "gitdir: elsewhere").expect("write file");

        let found = find_repositories(root, 2);
        assert_eq!(found, [root.join("a"), root.join("b/c"), root.join("wt")]);

        let shallow = find_repositories(root, 1);
        assert_eq!(shallow, [root.join("a"), root.join("wt")]);

        let deep = find_repositories(root, 4);
        assert!(deep.contains(&root.join("x/y/z/deep")));
        assert!(!deep.contains(&root.join("a/inner")));
        assert!(!deep.contains(&root.join("node_modules/dep")));
        assert!(!deep.contains(&root.join("target/debug/x")));
    }

    #[test]
    fn find_repositories_returns_the_root_when_it_is_a_repository() {
        let temp = TempDir::new("find-root");
        fs::create_dir_all(temp.path().join(".git")).expect("create repo");
        make_repo(temp.path(), "child");
        assert_eq!(
            find_repositories(temp.path(), 3),
            [temp.path().to_path_buf()]
        );
    }
}
