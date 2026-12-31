//! Domain model shared by the git reader, the index and every front end.
//! No I/O lives here.

pub mod insight;
pub mod origin;

use std::path::PathBuf;

use serde::Serialize;

/// One commit as read from a repository's object database.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CommitInfo {
    /// Full hex object id.
    pub id: String,
    pub parents: Vec<String>,
    pub author_name: String,
    pub author_email: String,
    /// Seconds since the Unix epoch.
    pub author_time: i64,
    pub committer_time: i64,
    /// First line of the message.
    pub summary: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RefKind {
    LocalBranch,
    RemoteBranch,
    Tag,
    Other,
}

impl RefKind {
    pub fn as_str(self) -> &'static str {
        match self {
            RefKind::LocalBranch => "local",
            RefKind::RemoteBranch => "remote",
            RefKind::Tag => "tag",
            RefKind::Other => "other",
        }
    }

    pub fn parse(s: &str) -> RefKind {
        match s {
            "local" => RefKind::LocalBranch,
            "remote" => RefKind::RemoteBranch,
            "tag" => RefKind::Tag,
            _ => RefKind::Other,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RefInfo {
    /// Full reference name, e.g. `refs/heads/main`.
    pub name: String,
    pub kind: RefKind,
    /// Commit the reference peels to; `None` when it does not point at a commit.
    pub target: Option<String>,
}

/// A file tracked in the HEAD tree (blobs only; submodule entries are excluded).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FileEntry {
    /// Path relative to the repository root, `/`-separated.
    pub path: String,
    pub size: u64,
    pub blob_id: String,
}

/// One entry of a repository's stash (`refs/stash`), newest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StashInfo {
    /// Position in the stash list: `stash@{index}`.
    pub index: usize,
    /// The stash commit.
    pub oid: String,
    pub message: String,
}

/// Everything one scan reads from a repository.
#[derive(Debug, Clone)]
pub struct RepoSnapshot {
    /// Canonical working-tree root.
    pub root: PathBuf,
    /// HEAD commit; `None` for a repository with no commits.
    pub head: Option<String>,
    /// Branch HEAD points at; `None` when detached or unborn.
    pub head_ref: Option<String>,
    pub refs: Vec<RefInfo>,
    pub files: Vec<FileEntry>,
    /// Commits reachable from HEAD, newest first, capped by the scan limit.
    pub commits: Vec<CommitInfo>,
    /// True when the commit list stops before the root: at the scan limit, or at a parent that is not there.
    pub commits_truncated: bool,
    /// How many commits reachable from HEAD name a parent that is not in the repository; 0 for a whole history and
    /// for a shallow one that git marks.
    pub cut_points: usize,
    /// URL of the `origin` remote exactly as configured; `None` when there is no `origin`.
    /// It is raw: it may carry credentials, so it is never printed as is (see [`origin::normalize_origin`]).
    pub origin: Option<String>,
    /// The oldest commit with no parent reachable from HEAD; `None` when the walk was cut short
    /// (limit or shallow clone) or there is no commit, because the root cannot be told then.
    pub root_commit: Option<String>,
    /// Files `sounding repo status` would list: modified, staged or untracked, ignored left out.
    /// `None` when git could not read the working tree.
    pub dirty_count: Option<u32>,
    /// A fingerprint of those uncommitted changes (sorted relative paths, change kinds and content hashes), equal on
    /// two copies exactly when they hold the same changes; independent of the path they live at. `None` when the tree
    /// is clean or could not be read.
    pub dirty_hash: Option<String>,
    /// The stash, newest first. `None` when it could not be read (a reftable repository): unknown, never "none".
    pub stashes: Option<Vec<StashInfo>>,
    /// A linked worktree (`git worktree add`): its `.git` is a file pointing into another repository's gitdir.
    pub linked_worktree: bool,
}

/// Why a folder with a `.git` could not be read as a repository. Classified from the `.git` itself, never by
/// dropping the folder: a copy with a missing `HEAD` may still hold recoverable history in its objects.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UnreadableState {
    /// No usable `HEAD` and no objects: a `git init` that never held anything.
    Empty,
    /// `HEAD` or `config` is missing while objects exist (copies made from Linux): history may be recoverable.
    PartialRecoverable,
    /// `HEAD` and `config` are there and objects exist, but `HEAD` does not resolve.
    BrokenRefs,
    /// The `.git` file points to a gitdir that is gone (agent worktrees, submodule gitfiles).
    BrokenGitfile,
    /// The `.git` holds only `index.lock`.
    BrokenLock,
    /// Anything else libgit2 refused.
    Unknown,
}

impl UnreadableState {
    pub const ALL: [UnreadableState; 6] = [
        Self::Empty,
        Self::PartialRecoverable,
        Self::BrokenRefs,
        Self::BrokenGitfile,
        Self::BrokenLock,
        Self::Unknown,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::PartialRecoverable => "partial_recoverable",
            Self::BrokenRefs => "broken_refs",
            Self::BrokenGitfile => "broken_gitfile",
            Self::BrokenLock => "broken_lock",
            Self::Unknown => "unknown",
        }
    }

    pub fn parse(s: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|v| v.as_str() == s)
            .unwrap_or(Self::Unknown)
    }
}

/// A folder with a `.git` that was classified instead of indexed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Unreadable {
    pub state: UnreadableState,
    /// One phrase of what was found.
    pub detail: String,
    /// Objects seen in the object database, counted up to a cap; 0 when there are none.
    pub objects: u64,
}

impl RepoSnapshot {
    /// How many stashes there are; `None` when they could not be read.
    pub fn stash_count(&self) -> Option<u32> {
        self.stashes
            .as_ref()
            .map(|s| u32::try_from(s.len()).unwrap_or(u32::MAX))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum DiffLineKind {
    Context,
    Added,
    Removed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DiffLine {
    pub kind: DiffLineKind,
    pub old_no: Option<u32>,
    pub new_no: Option<u32>,
    /// Line content without its trailing newline; invalid UTF-8 is replaced.
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DiffHunk {
    /// The `@@ -a,b +c,d @@ context` header.
    pub header: String,
    pub lines: Vec<DiffLine>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FileChangeKind {
    Added,
    Deleted,
    Modified,
    Renamed,
    Copied,
    TypeChange,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FileDiff {
    /// Path after the change (`/`-separated); the old path for a deletion.
    pub path: String,
    /// Path before the change, set only for renames and copies.
    pub old_path: Option<String>,
    pub change: FileChangeKind,
    pub additions: usize,
    pub deletions: usize,
    /// Binary content: no hunks are produced.
    pub binary: bool,
    /// Hunks were cut at the per-file line limit; `additions`/`deletions` still count every line.
    pub truncated: bool,
    pub hunks: Vec<DiffHunk>,
}

/// Uncommitted changes: the working tree (staged or not, untracked included)
/// against the HEAD commit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WorktreeDiff {
    /// The commit compared against; `None` when the repository has no commit yet.
    pub head: Option<String>,
    pub files: Vec<FileDiff>,
    /// More files changed than the file limit allowed.
    pub files_truncated: bool,
}

/// The changes a commit introduced relative to its first parent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CommitDiff {
    pub commit: String,
    /// First parent; `None` for a root commit (diffed against the empty tree).
    pub parent: Option<String>,
    /// Number of parents; above one the diff is against the first parent only.
    pub parent_count: usize,
    pub files: Vec<FileDiff>,
    /// More files changed than the file limit allowed.
    pub files_truncated: bool,
}
