//! The shapes of the duplicates report: the JSON contract of `docs/ORGANIZE.md` section 5 that the command
//! line, the window and the agents all read. Plain data; the decisions live in `group`.

use serde::Serialize;

/// Whether a copy still holds something the canonical copy lacks (R-8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Verdict {
    /// Nothing is lost by dropping it: its history is in the canonical copy, no stash, no uncommitted file.
    #[serde(rename = "redundante")]
    Redundant,
    /// It holds own commits, a stash or uncommitted files.
    #[serde(rename = "aporta")]
    Adds,
    /// Something could not be compared (truncated history, a branch whose commits are not indexed, an unread
    /// working tree), so it is not safe to call it redundant.
    #[serde(rename = "desconocido")]
    Unknown,
}

/// A local branch of a copy and how many commits it holds that the canonical copy does not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Branch {
    pub name: String,
    /// `None` when it could not be counted. With a truncated history the count is a lower bound.
    pub own_commits: Option<u32>,
}

/// One repository of a project other than the canonical one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Copy {
    pub root: String,
    /// The name this copy's branches get in the destination (R-14).
    pub slug: String,
    pub head: Option<String>,
    /// Local branches with own commits, or whose commits could not be counted; branches wholly inside the
    /// canonical copy are left out.
    pub branches: Vec<Branch>,
    /// `None` when never read.
    pub stashes: Option<u32>,
    /// Uncommitted files; `None` when never read.
    pub dirty: Option<u32>,
    pub verdict: Verdict,
    /// Why, one phrase each, in Spanish like the rest of the product.
    pub reasons: Vec<String>,
}

/// Repositories that are the same project, with their canonical copy (R-9).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Project {
    /// `github:<org>/<repo>`, `<host>:<org>/<repo>` for another host, or `root:<commit>` without an origin.
    pub key: String,
    /// The owner segment of the origin; `None` without an origin: the person's account, an option of the plan,
    /// goes there (R-11).
    pub org: Option<String>,
    pub repo: String,
    pub canonical: String,
    pub canonical_head: Option<String>,
    pub canonical_dirty: Option<u32>,
    pub canonical_stashes: Option<u32>,
    pub copies: Vec<Copy>,
}

/// A repository that lives inside another indexed repository's working tree (R-3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Nested {
    pub root: String,
    pub parent: String,
}

/// Different origins, same root commit (R-4): maybe a fork, never grouped.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PossibleFork {
    pub root_commit: String,
    /// The project keys that share it, sorted.
    pub projects: Vec<String>,
}

/// A repository that no project could take, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Unclassified {
    pub root: String,
    pub reason: String,
}

/// The whole answer: the projects with more than one copy, and what was left out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Report {
    /// RFC 3339, UTC.
    pub generated_at: String,
    pub projects: Vec<Project>,
    pub nested: Vec<Nested>,
    pub possible_forks: Vec<PossibleFork>,
    pub unclassified: Vec<Unclassified>,
    /// Index rows left out because their folder no longer exists (see `folder_is_gone`): they take no part in
    /// anything above. Zero when the caller did not look at the disk.
    pub gone_rows: usize,
}
