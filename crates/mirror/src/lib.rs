//! Mirrors every repository of a GitHub organization into a local folder.
//!
//! Ported from the Go tool `inovacc/org-mirror`. The rule that governs every git call here: a
//! working copy is only ever cloned, fetched, or fast-forwarded. Nothing is reset, stashed,
//! deleted, or force-updated; a copy that cannot be fast-forwarded is reported as a conflict and
//! left alone. The only paths written are under the destination folder the caller passes in.
//!
//! The crate is blocking and has no async runtime. Time, randomness, HTTP and the Credential
//! Manager are injected so that the tests touch neither the network nor the machine's secrets.

pub mod auth;
pub mod clock;
pub mod commands;
pub mod github;
pub mod history;
pub mod hosts;
pub mod metadata;
pub mod model;
pub mod pacer;
pub mod progress;
pub mod resume;
pub mod retry;
pub mod runner;
pub mod sync;
pub mod verify;

#[cfg(test)]
mod test_support;

use std::io;

/// A boxed error for the places where a caller supplies the failing code (a repository source, a
/// pacer, a result hook) and this crate only needs to carry the failure through.
pub type BoxError = Box<dyn std::error::Error + Send + Sync>;

pub use auth::{AuthError, CredentialError, Resolved, Resolver, Token, TokenSource};
pub use clock::{Clock, SystemClock};
pub use commands::{
    CommandError, GITHUB_HOST, MirrorReport, MirrorRequest, VerifyReport, VerifyRequest,
    authenticate, authentication_line, mirror_organization, result_line, verify_folder,
    verify_line,
};
pub use github::{
    CoreRateLimit, GithubError, GithubSource, HttpGet, HttpResponse, RateLimited, ReqwestGetter,
};
pub use history::{History, HistoryError, RunStatus, default_history_path};
pub use model::{Metadata, Outcome, Repository, SyncResult};
pub use pacer::{Pacer, PacerOptions, Waiter};
pub use progress::{ProgressEvent, ProgressKind};
pub use resume::{HistoryOutcome, HistoryRequest, ResumeError, run_with_history};
pub use retry::{RetryPolicy, is_transient_git_failure};
pub use runner::{OsRunner, RunError, Runner};
pub use sync::{MirrorOptions, Mode, RepositorySource, Service};
pub use verify::{Verifier, VerifyHook, VerifyResult, VerifyState, find_repositories};

/// Why a mirror run stopped.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The service was built without a repository source, so there is nothing to discover from.
    #[error("repository source is not configured")]
    SourceNotConfigured,
    /// The organization or repository name would not be a single safe directory name.
    #[error("{kind} name {name:?} is not a safe directory name")]
    UnsafeName {
        /// What the name was for (`organization`).
        kind: &'static str,
        /// The rejected name.
        name: String,
    },
    /// The repository source failed.
    #[error("discover repositories for {organization}")]
    Discovery {
        /// The organization being listed.
        organization: String,
        /// The source's own error.
        #[source]
        source: BoxError,
    },
    /// The pacer reported a failure, which stops the run.
    #[error("pacer failed")]
    Pacer(#[source] BoxError),
    /// The result hook failed. A checkpoint that cannot be written makes resume unsafe, so the
    /// run aborts.
    #[error("result hook failed for {repository}")]
    ResultHook {
        /// Full name of the repository whose result the hook rejected.
        repository: String,
        /// The hook's own error.
        #[source]
        source: BoxError,
    },
    /// `metadata.json` could not be written.
    #[error("write metadata {path}: {message}")]
    Metadata {
        /// The metadata file path.
        path: String,
        /// What failed.
        message: String,
    },
    /// The caller's cancel flag was raised between repositories.
    #[error("mirror run cancelled")]
    Cancelled,
}

impl Error {
    pub(crate) fn metadata_io(path: &std::path::Path, step: &str, source: &io::Error) -> Self {
        Self::Metadata {
            path: path.to_string_lossy().into_owned(),
            message: format!("{step}: {source}"),
        }
    }
}
