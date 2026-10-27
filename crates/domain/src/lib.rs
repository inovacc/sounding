//! Domain model shared by the git reader, the index and every front end.
//! No I/O lives here.

pub mod insight;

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
    /// True when the commit walk stopped at the limit before reaching the root.
    pub commits_truncated: bool,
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
