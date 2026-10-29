//! Read-only access to local Git repositories.
//!
//! Nothing in this crate writes to a repository: no index refresh, no checkout,
//! no ref update. The one writer, [`export_head`], writes only into a new directory
//! it is given, never into the source. Repositories are opened without searching parent directories,
//! so a path outside an authorized root is never reached by walking upward.

mod diff;
mod search;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub use diff::{DiffLimits, commit_diff, range_diff, worktree_diff};
use domain::{CommitInfo, FileEntry, RefInfo, RefKind, RepoSnapshot};
use git2::{ErrorCode, ObjectType, Oid, Repository, RepositoryOpenFlags, Sort, TreeWalkMode};
pub use search::{
    Location, PatternReport, SearchLimits, SearchReport, SearchRequest, search_literals,
};

// libgit2 exposes owner validation as a process-wide option, not a per-repository
// setting. Serialize every open and turn the check off only for that open; restore
// it before releasing the lock. Paths passed to `open` come from an explicit scan
// request or the local index populated by one.
static REPOSITORY_OPEN_LOCK: Mutex<()> = Mutex::new(());

struct OwnerValidationGuard;

impl OwnerValidationGuard {
    #[allow(unsafe_code)]
    fn disable_for_explicit_open() -> Result<Self, git2::Error> {
        // SAFETY: REPOSITORY_OPEN_LOCK is held by the caller; this crate is the
        // only libgit2 repository opener in Sounding. Drop restores validation.
        unsafe { git2::opts::set_verify_owner_validation(false)? };
        Ok(Self)
    }
}

impl Drop for OwnerValidationGuard {
    #[allow(unsafe_code)]
    fn drop(&mut self) {
        // SAFETY: the guard is created only while REPOSITORY_OPEN_LOCK is held,
        // and its lifetime ends before the lock guard is dropped.
        let _ = unsafe { git2::opts::set_verify_owner_validation(true) };
    }
}

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum GitError {
    #[error("{path} is not a git repository")]
    NotARepository { path: PathBuf },
    #[error("cannot resolve {path}")]
    Path {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("git read failed")]
    Git(#[from] git2::Error),
    #[error("repository open lock poisoned")]
    OpenLockPoisoned,
}

/// Limits applied to one scan.
#[derive(Debug, Clone, Copy)]
pub struct ScanLimits {
    pub max_commits: usize,
}

/// GitHub owner and repository parsed from an existing local Git remote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitHubRepository {
    pub owner: String,
    pub name: String,
}

/// One matching line in an indexed HEAD blob; the source text itself is not returned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeSearchHit {
    pub path: String,
    pub line: usize,
    pub matched_terms: Vec<String>,
    pub score: usize,
}

/// Bounded result from searching committed text blobs in a repository's indexed HEAD.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeSearchResult {
    pub hits: Vec<CodeSearchHit>,
    pub files_searched: usize,
    pub truncated: bool,
}

impl Default for ScanLimits {
    fn default() -> Self {
        Self {
            max_commits: 50_000,
        }
    }
}

/// Canonical form of `path` without the `\\?\` verbatim prefix Windows adds,
/// so stored roots compare equal to what a person types.
///
/// # Errors
/// Fails when the path does not exist or cannot be resolved.
pub fn canonical_root(path: &Path) -> Result<PathBuf, GitError> {
    let canon = fs::canonicalize(path).map_err(|source| GitError::Path {
        path: path.to_path_buf(),
        source,
    })?;
    let s = canon.to_string_lossy();
    Ok(match s.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC\\") => PathBuf::from(rest),
        _ => canon,
    })
}

/// Finds Git working trees at or under `root`, descending at most `max_depth`
/// directory levels. Symlinked directories are not followed, and a repository's
/// own subtree is not searched for nested repositories.
///
/// # Errors
/// Fails only when `root` itself cannot be resolved; unreadable subdirectories are skipped.
pub fn discover(root: &Path, max_depth: usize) -> Result<Vec<PathBuf>, GitError> {
    let root = canonical_root(root)?;
    let mut found = Vec::new();
    let mut stack = vec![(root, 0usize)];
    while let Some((dir, depth)) = stack.pop() {
        if dir.join(".git").exists() {
            found.push(dir);
            continue;
        }
        if depth >= max_depth {
            continue;
        }
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(ft) = entry.file_type() else { continue };
            if ft.is_dir() && !ft.is_symlink() {
                stack.push((entry.path(), depth + 1));
            }
        }
    }
    found.sort();
    Ok(found)
}

fn open(path: &Path) -> Result<Repository, GitError> {
    let root = canonical_root(path)?;
    let _lock = REPOSITORY_OPEN_LOCK
        .lock()
        .map_err(|_| GitError::OpenLockPoisoned)?;
    let _owner_validation = OwnerValidationGuard::disable_for_explicit_open()?;
    Repository::open_ext(
        &root,
        RepositoryOpenFlags::NO_SEARCH,
        std::iter::empty::<&Path>(),
    )
    .map_err(|e| match e.code() {
        ErrorCode::NotFound => GitError::NotARepository { path: root },
        _ => GitError::Git(e),
    })
}

/// Reads a repository's configured GitHub remote without making a network request.
/// `origin` is preferred; another configured GitHub remote is used if origin is absent.
///
/// # Errors
/// Fails if the path cannot be opened or Git cannot read its remote configuration.
pub fn github_repository(path: &Path) -> Result<Option<GitHubRepository>, GitError> {
    let repo = open(path)?;
    let remotes = repo.remotes()?;
    let mut names = remotes
        .iter()
        .flatten()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    names.sort_by_key(|name| name != "origin");
    for name in names {
        let remote = repo.find_remote(&name)?;
        if let Some(url) = remote.url()
            && let Some(repository) = parse_github_remote(url)
        {
            return Ok(Some(repository));
        }
    }
    Ok(None)
}

/// The URLs of a repository's configured remotes, read from its configuration without a network request.
///
/// # Errors
/// Fails if the path cannot be opened or Git cannot read its remote configuration.
pub fn remote_urls(path: &Path) -> Result<Vec<String>, GitError> {
    let repo = open(path)?;
    let names = repo.remotes()?;
    let mut urls = Vec::new();
    for name in names.iter().flatten() {
        if let Some(url) = repo.find_remote(name)?.url() {
            urls.push(url.to_owned());
        }
    }
    Ok(urls)
}

fn parse_github_remote(url: &str) -> Option<GitHubRepository> {
    let path = if let Some((_, rest)) = url.split_once("://") {
        let (authority, path) = rest.split_once('/')?;
        let host = authority.rsplit('@').next()?;
        host.eq_ignore_ascii_case("github.com").then_some(path)?
    } else if let Some((authority, path)) = url.split_once(':') {
        let host = authority.rsplit('@').next()?;
        host.eq_ignore_ascii_case("github.com").then_some(path)?
    } else {
        return None;
    };
    let path = path
        .trim_end_matches('/')
        .strip_suffix(".git")
        .unwrap_or(path.trim_end_matches('/'));
    let mut parts = path.split('/');
    let owner = parts.next()?.trim();
    let name = parts.next()?.trim();
    if owner.is_empty() || name.is_empty() || parts.next().is_some() {
        return None;
    }
    Some(GitHubRepository {
        owner: owner.to_owned(),
        name: name.to_owned(),
    })
}

/// The text of blob `blob_id` of the repository at `path`, at most `max_bytes` of it (cut on a
/// character boundary); `None` for a binary or non-UTF-8 blob. Reads the object database only.
///
/// # Errors
/// Fails when `path` is not a repository or the blob cannot be read.
pub fn blob_text(path: &Path, blob_id: &str, max_bytes: usize) -> Result<Option<String>, GitError> {
    let repo = open(path)?;
    let blob = repo.find_blob(Oid::from_str(blob_id)?)?;
    if blob.is_binary() {
        return Ok(None);
    }
    let bytes = &blob.content()[..blob.content().len().min(max_bytes)];
    let text = match std::str::from_utf8(bytes) {
        Ok(t) => t,
        Err(e) if e.error_len().is_none() => {
            std::str::from_utf8(&bytes[..e.valid_up_to()]).unwrap_or_default()
        }
        Err(_) => return Ok(None),
    };
    Ok(Some(text.to_owned()))
}

/// Writes the tree of commit `head` of the repository at `path` into the new directory `dest`, then makes `dest` a
/// repository of its own whose one commit is that tree, so a tool that expects a Git root can index the copy. The
/// source repository is only read; everything is written under `dest`, which must not exist yet. Submodule entries
/// are skipped. Returns the number of files written.
///
/// # Errors
/// Fails when `path` is not a repository, `head` is not a commit in it, `dest` already exists, or a file cannot be
/// written.
pub fn export_head(path: &Path, head: &str, dest: &Path) -> Result<usize, GitError> {
    let repo = open(path)?;
    let tree = repo.find_commit(Oid::from_str(head)?)?.tree()?;
    let io = |source: std::io::Error| GitError::Path {
        path: dest.to_owned(),
        source,
    };
    if dest.exists() {
        return Err(io(std::io::Error::from(std::io::ErrorKind::AlreadyExists)));
    }
    fs::create_dir_all(dest).map_err(io)?;
    let mut written = 0;
    let mut failure: Option<GitError> = None;
    let walked = tree.walk(TreeWalkMode::PreOrder, |dir, entry| {
        if entry.kind() != Some(ObjectType::Blob) {
            return git2::TreeWalkResult::Ok;
        }
        let Some(name) = entry.name() else {
            return git2::TreeWalkResult::Ok;
        };
        let target = dest.join(dir).join(name);
        let result = repo
            .find_blob(entry.id())
            .map_err(GitError::from)
            .and_then(|blob| {
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent).map_err(io)?;
                }
                fs::write(&target, blob.content()).map_err(io)
            });
        match result {
            Ok(()) => {
                written += 1;
                git2::TreeWalkResult::Ok
            }
            Err(e) => {
                failure = Some(e);
                git2::TreeWalkResult::Abort
            }
        }
    });
    if let Some(e) = failure {
        return Err(e);
    }
    walked?;

    let copy = Repository::init(dest)?;
    let mut index = copy.index()?;
    index.add_all(["*"].iter(), git2::IndexAddOption::FORCE, None)?;
    index.write()?;
    let tree = copy.find_tree(index.write_tree()?)?;
    let signature = git2::Signature::now("sounding", "sounding@localhost")?;
    let message = format!("HEAD {head}");
    copy.commit(Some("HEAD"), &signature, &signature, &message, &tree, &[])?;
    Ok(written)
}

/// Searches a bounded set of text blobs from an indexed HEAD. Only matching paths and line
/// numbers leave this function; source lines are never returned. The repository is opened once.
///
/// # Errors
/// Fails when the repository path cannot be opened.
pub fn search_head(
    path: &Path,
    files: &[FileEntry],
    terms: &[String],
    max_results: usize,
) -> Result<CodeSearchResult, GitError> {
    const MAX_FILES: usize = 10_000;
    const MAX_BLOB_BYTES: u64 = 512 * 1024;
    const MAX_TERMS: usize = 8;

    let terms: Vec<(String, String)> = terms
        .iter()
        .take(MAX_TERMS)
        .filter_map(|term| {
            let term = term.trim();
            (term.chars().count() >= 2 && term.chars().count() <= 64)
                .then(|| (term.to_owned(), term.to_lowercase()))
        })
        .collect();
    if terms.is_empty() {
        return Ok(CodeSearchResult {
            hits: Vec::new(),
            files_searched: 0,
            truncated: false,
        });
    }

    let repo = open(path)?;
    let mut hits = Vec::new();
    let candidates = files.iter().take(MAX_FILES);
    let mut files_searched = 0;
    for file in candidates {
        if file.size > MAX_BLOB_BYTES || !is_searchable_text(&file.path) {
            continue;
        }
        files_searched += 1;
        let Ok(oid) = Oid::from_str(&file.blob_id) else {
            continue;
        };
        let Ok(blob) = repo.find_blob(oid) else {
            continue;
        };
        if blob.is_binary() {
            continue;
        }
        let Ok(text) = std::str::from_utf8(blob.content()) else {
            continue;
        };
        let mut best: Option<(usize, usize, Vec<String>)> = None;
        for (line_index, line) in text.lines().enumerate() {
            let lowered = line.to_lowercase();
            let matched: Vec<String> = terms
                .iter()
                .filter(|(_, needle)| lowered.contains(needle))
                .map(|(original, _)| original.clone())
                .collect();
            if best
                .as_ref()
                .is_none_or(|(score, _, _)| matched.len() > *score)
            {
                best = Some((matched.len(), line_index + 1, matched));
            }
        }
        if let Some((score, line, matched_terms)) = best.filter(|(score, _, _)| *score > 0) {
            hits.push(CodeSearchHit {
                path: file.path.clone(),
                line,
                matched_terms,
                score,
            });
        }
    }
    hits.sort_by(|left, right| {
        right
            .score
            .cmp(&left.score)
            .then_with(|| left.path.cmp(&right.path))
    });
    hits.truncate(max_results.clamp(1, 20));
    Ok(CodeSearchResult {
        hits,
        files_searched,
        truncated: files.len() > MAX_FILES,
    })
}

fn is_searchable_text(path: &str) -> bool {
    Path::new(path)
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            matches!(
                extension.to_ascii_lowercase().as_str(),
                "rs" | "js"
                    | "jsx"
                    | "ts"
                    | "tsx"
                    | "py"
                    | "go"
                    | "java"
                    | "kt"
                    | "cs"
                    | "cpp"
                    | "h"
                    | "hpp"
                    | "md"
                    | "toml"
                    | "yaml"
                    | "yml"
                    | "json"
            )
        })
}

/// Reads HEAD, references, the HEAD tree's files and up to
/// `limits.max_commits` commits reachable from HEAD.
///
/// # Errors
/// Fails when `path` is not a repository or its object database cannot be read.
pub fn snapshot(path: &Path, limits: ScanLimits) -> Result<RepoSnapshot, GitError> {
    let repo = open(path)?;
    let root = repo
        .workdir()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| repo.path().to_path_buf());
    let root = canonical_root(&root)?;

    let (head, head_ref) = match repo.head() {
        Ok(h) => (
            h.target().map(|o| o.to_string()),
            h.is_branch().then(|| h.name().map(str::to_owned)).flatten(),
        ),
        Err(e) if e.code() == ErrorCode::UnbornBranch || e.code() == ErrorCode::NotFound => {
            (None, None)
        }
        Err(e) => return Err(e.into()),
    };

    let refs = read_refs(&repo)?;
    let (files, commits, commits_truncated) = match &head {
        Some(id) => {
            let oid = Oid::from_str(id)?;
            let (commits, truncated) = read_commits(&repo, limits.max_commits)?;
            (read_files(&repo, oid)?, commits, truncated)
        }
        None => (Vec::new(), Vec::new(), false),
    };

    Ok(RepoSnapshot {
        root,
        head,
        head_ref,
        refs,
        files,
        commits,
        commits_truncated,
    })
}

fn read_refs(repo: &Repository) -> Result<Vec<RefInfo>, GitError> {
    let mut out = Vec::new();
    for r in repo.references()? {
        let r = r?;
        let Some(name) = r.name() else { continue };
        let kind = if r.is_branch() {
            RefKind::LocalBranch
        } else if r.is_remote() {
            RefKind::RemoteBranch
        } else if r.is_tag() {
            RefKind::Tag
        } else {
            RefKind::Other
        };
        let target = r.peel_to_commit().ok().map(|c| c.id().to_string());
        out.push(RefInfo {
            name: name.to_owned(),
            kind,
            target,
        });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

fn read_commits(repo: &Repository, max: usize) -> Result<(Vec<CommitInfo>, bool), GitError> {
    let mut walk = repo.revwalk()?;
    walk.set_sorting(Sort::TOPOLOGICAL | Sort::TIME)?;
    walk.push_head()?;
    let mut out = Vec::new();
    for oid in walk {
        if out.len() == max {
            return Ok((out, true));
        }
        let c = repo.find_commit(oid?)?;
        let author = c.author();
        out.push(CommitInfo {
            id: c.id().to_string(),
            parents: c.parent_ids().map(|p| p.to_string()).collect(),
            author_name: String::from_utf8_lossy(author.name_bytes()).into_owned(),
            author_email: String::from_utf8_lossy(author.email_bytes()).into_owned(),
            author_time: author.when().seconds(),
            committer_time: c.committer().when().seconds(),
            summary: String::from_utf8_lossy(c.summary_bytes().unwrap_or_default()).into_owned(),
        });
    }
    Ok((out, false))
}

fn read_files(repo: &Repository, commit: Oid) -> Result<Vec<FileEntry>, GitError> {
    let tree = repo.find_commit(commit)?.tree()?;
    let odb = repo.odb()?;
    let mut out = Vec::new();
    let mut failure = None;
    tree.walk(TreeWalkMode::PreOrder, |dir, entry| {
        if entry.kind() != Some(ObjectType::Blob) {
            return git2::TreeWalkResult::Ok;
        }
        let name = String::from_utf8_lossy(entry.name_bytes());
        match odb.read_header(entry.id()) {
            Ok((size, _)) => out.push(FileEntry {
                path: format!("{dir}{name}"),
                size: size as u64,
                blob_id: entry.id().to_string(),
            }),
            Err(e) => {
                failure = Some(e);
                return git2::TreeWalkResult::Abort;
            }
        }
        git2::TreeWalkResult::Ok
    })?;
    if let Some(e) = failure {
        return Err(e.into());
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(out)
}
