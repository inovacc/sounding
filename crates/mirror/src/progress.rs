//! Progress events a mirror run reports to an optional callback.

use crate::model::{Repository, SyncResult};

/// What a [`ProgressEvent`] announces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProgressKind {
    /// Discovery is about to start.
    DiscoveryStarted,
    /// Discovery finished; `total` is set.
    DiscoveryCompleted,
    /// A repository is about to be synced.
    RepositoryStarted,
    /// A repository finished (or was skipped); `result` is set.
    RepositoryCompleted,
    /// `metadata.json` was written; `path` is set.
    MetadataWritten,
}

/// One progress report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgressEvent {
    /// What happened.
    pub kind: ProgressKind,
    /// The organization being mirrored.
    pub organization: String,
    /// The repository concerned, for repository events.
    pub repository: Option<Repository>,
    /// The result, for [`ProgressKind::RepositoryCompleted`].
    pub result: Option<SyncResult>,
    /// Repositories finished so far (counting skips).
    pub completed: usize,
    /// Repositories discovered.
    pub total: usize,
    /// The file written, for [`ProgressKind::MetadataWritten`].
    pub path: Option<String>,
}

impl ProgressEvent {
    pub(crate) fn new(kind: ProgressKind, organization: &str) -> Self {
        Self {
            kind,
            organization: organization.to_owned(),
            repository: None,
            result: None,
            completed: 0,
            total: 0,
            path: None,
        }
    }
}
