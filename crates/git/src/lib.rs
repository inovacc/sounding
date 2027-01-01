//! Read-only access to local Git repositories.
//!
//! Nothing in this crate writes to a repository: no index refresh, no checkout,
//! no ref update. The one writer, [`export_head`], writes only into a new directory
//! it is given, never into the source. Repositories are opened without searching parent directories,
//! so a path outside an authorized root is never reached by walking upward.

mod diff;
pub mod reftable;
mod search;

use std::collections::{BinaryHeap, HashMap, HashSet};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;

pub use diff::{DiffLimits, commit_diff, dirty_hash, range_diff, worktree_diff};
use domain::origin::without_credentials;
use domain::{
    CommitInfo, FileEntry, RefInfo, RefKind, RepoSnapshot, StashInfo, Unreadable, UnreadableState,
};
use git2::{ErrorCode, ObjectType, Oid, Repository, RepositoryOpenFlags, Sort, TreeWalkMode};
use github::git::hash::HashAlgo;
pub use search::{
    BlobText, Location, PatternReport, SearchLimits, SearchReport, SearchRequest, search_literals,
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
    #[error("git read failed: {0}")]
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
    github::disk::canonical_root(path).map_err(|source| GitError::Path {
        path: path.to_path_buf(),
        source,
    })
}

// The walk of a disk lives in the shared `github` crate (`github::disk`, 2026-11-14: one place for the logic): which
// folders are repositories, which are skipped, and what a folder holds besides its repositories.
pub use github::disk::{
    Entry as SurveyEntry, Kind as SurveyKind, SKIPPED_DIRS, Step as SurveyStep, Survey,
    is_bare_repository, is_git_entry, is_skipped, survey, survey_with,
};

/// Classifies a folder whose repository could not be read, from its `.git` itself, so it is recorded with a state
/// and never dropped. Reads the file system only.
pub fn diagnose(root: &Path) -> Unreadable {
    // a bare repository is its own gitdir, including one left without a `refs` folder (a test fixture, a copy that
    // lost it), which git refuses to open but whose objects are still there
    let bare =
        !root.join(".git").exists() && root.join("HEAD").is_file() && root.join("objects").is_dir();
    let mut dotgit = if bare {
        root.to_path_buf()
    } else {
        root.join(".git")
    };
    let out = |state, detail: &str, objects| Unreadable {
        state,
        detail: detail.to_owned(),
        objects,
    };
    if dotgit.is_file() {
        let text = fs::read_to_string(&dotgit).unwrap_or_default();
        let Some(target) = text
            .lines()
            .find_map(|l| l.strip_prefix("gitdir:"))
            .map(str::trim)
        else {
            // a worktree's leftover (an agent's `agent-<hex>`): its link to a repository is gone, like a gitdir that
            // no longer exists
            return out(
                UnreadableState::BrokenGitfile,
                ".git file without a gitdir line: its link to a repository is gone",
                0,
            );
        };
        let target = Path::new(target);
        let target = if target.is_absolute() {
            target.to_path_buf()
        } else {
            root.join(target)
        };
        if !target.is_dir() {
            if let Some(repository) = moved_with_repository(root, &target) {
                // Sounding repairs nothing: it names the command that does (BUG-7)
                return out(
                    UnreadableState::BrokenGitfile,
                    &format!(
                        "linked worktree whose repository moved with it: git -C {} worktree repair {}",
                        repository.display(),
                        root.display()
                    ),
                    0,
                );
            }
            return out(
                UnreadableState::BrokenGitfile,
                "the .git file points to a gitdir that is gone",
                0,
            );
        }
        // the gitdir is there (a submodule's under the parent's `modules`, a linked worktree's): judged like any other
        // `.git` folder below, by its objects, HEAD and config
        dotgit = target;
    }
    if !dotgit.is_dir() {
        return out(UnreadableState::Unknown, "no .git", 0);
    }
    let names: Vec<String> = fs::read_dir(&dotgit)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    if !names.is_empty() && names.iter().all(|n| n == "index.lock") {
        return out(UnreadableState::BrokenLock, ".git holds only index.lock", 0);
    }
    // a linked worktree's gitdir keeps its objects and config in the main repository's (`commondir`)
    let common = fs::read_to_string(dotgit.join("commondir"))
        .ok()
        .map(|c| dotgit.join(c.trim()))
        .unwrap_or_else(|| dotgit.clone());
    let objects = count_objects(&common.join("objects"));
    let has_head = dotgit.join("HEAD").is_file();
    let has_config = common.join("config").is_file();
    if objects == 0 {
        out(UnreadableState::Empty, "no usable HEAD and no objects", 0)
    } else if !has_head || !has_config {
        let what = if has_head { "config" } else { "HEAD" };
        out(
            UnreadableState::PartialRecoverable,
            &format!("{what} is missing while objects exist: history may be recoverable"),
            objects,
        )
    } else {
        out(
            UnreadableState::BrokenRefs,
            "objects exist but HEAD, or the history under it, cannot be read",
            objects,
        )
    }
}

/// The components of `path` as text, for a comparison that does not depend on which slash was written: a `.git`
/// file holds forward slashes on Windows while the disk gives backslashes. Without case on Windows.
fn parts(path: &Path) -> Vec<String> {
    path.components()
        .filter(|c| !matches!(c, Component::CurDir))
        .map(|c| {
            let text = c.as_os_str().to_string_lossy();
            if cfg!(windows) {
                text.to_lowercase()
            } else {
                text.into_owned()
            }
        })
        .collect()
}

/// For a linked worktree at `root` whose `.git` file names `old_gitdir`, a folder that is gone: the repository it
/// belongs to, when that repository moved together with the worktree (the folder that held both was renamed or
/// moved). `old_gitdir` must end in `.git`, `worktrees`, `<name>`. Each folder above `root` is tried with each ending
/// of `old_gitdir` that starts at or above its `.git`; a folder found that way counts only when its own `gitdir`
/// file, with the old beginning swapped for the folder tried, names this worktree's `.git` file, so a record of the
/// same name in another repository is never taken. Returns the repository's working folder. Reads only.
fn moved_with_repository(root: &Path, old_gitdir: &Path) -> Option<PathBuf> {
    let old: Vec<Component<'_>> = old_gitdir.components().collect();
    let is = |c: &Component<'_>, name: &str| matches!(c, Component::Normal(s) if s.to_str() == Some(name));
    let [.., dot_git, worktrees, Component::Normal(_)] = old.as_slice() else {
        return None;
    };
    if !(is(dot_git, ".git") && is(worktrees, "worktrees")) {
        return None;
    }
    // where `.git` is in `old`
    let dot_git_at = old.len().checked_sub(3)?;
    let own_gitfile = parts(&root.join(".git"));
    for above in root.ancestors().skip(1) {
        let new_prefix = parts(above);
        // the ending tried grows to the left: `.git/worktrees/<name>`, then `<repo>/.git/worktrees/<name>`, ...
        for start in (0..=dot_git_at).rev() {
            let (old_prefix, ending) = old.split_at(start);
            if !matches!(ending.first(), Some(Component::Normal(_))) {
                // a drive or the root: no folder below `above` is named by it, nor by anything longer
                break;
            }
            let candidate = above.join(ending.iter().collect::<PathBuf>());
            let Ok(recorded) = fs::read_to_string(candidate.join("gitdir")) else {
                continue;
            };
            let recorded = parts(Path::new(recorded.trim()));
            let old_prefix = parts(&old_prefix.iter().collect::<PathBuf>());
            let Some(rest) = recorded.strip_prefix(old_prefix.as_slice()) else {
                continue;
            };
            if new_prefix.iter().chain(rest).eq(own_gitfile.iter()) {
                // the folders of the ending before its `.git`: none when `above` is the repository itself
                let mut repository = above.to_path_buf();
                repository.extend(ending.iter().take(dot_git_at.saturating_sub(start)));
                return Some(repository);
            }
        }
    }
    None
}

/// Objects in an object database, loose or packed, counted up to a cap (a pack counts as one).
fn count_objects(objects: &Path) -> u64 {
    const CAP: u64 = 1_000;
    let mut n = 0;
    let Ok(dirs) = fs::read_dir(objects) else {
        return 0;
    };
    for dir in dirs.flatten() {
        let name = dir.file_name().to_string_lossy().into_owned();
        let Ok(entries) = fs::read_dir(dir.path()) else {
            continue;
        };
        if name == "pack" {
            n += entries
                .flatten()
                .filter(|e| e.path().extension().is_some_and(|x| x == "pack"))
                .count() as u64;
        } else if name.len() == 2 && name.bytes().all(|b| b.is_ascii_hexdigit()) {
            n += entries.flatten().count() as u64;
        }
        if n >= CAP {
            return CAP;
        }
    }
    n
}

/// The repositories at or under `root` ([`github::disk::discover`]): working trees, bare repositories, submodules and
/// repositories nested in another's working tree, descending at most `max_depth` levels (`usize::MAX` for no limit).
///
/// # Errors
/// Fails only when `root` itself cannot be resolved.
pub fn discover(root: &Path, max_depth: usize) -> Result<Vec<PathBuf>, GitError> {
    github::disk::discover(root, max_depth).map_err(|source| GitError::Path {
        path: root.to_path_buf(),
        source,
    })
}

/// Whether the repository at `parent` tracks `child`, a folder inside its working tree: its index holds `child` as a
/// submodule (a gitlink) or holds files under it (a vendored copy). `None` when `parent` cannot be opened or `child`
/// is not under it. Reads the parent's index only.
pub fn tracks(parent: &Path, child: &Path) -> Option<bool> {
    let rel = child.strip_prefix(parent).ok()?;
    let rel: Vec<String> = rel
        .components()
        .map(|c| c.as_os_str().to_string_lossy().to_lowercase())
        .collect();
    if rel.is_empty() {
        return None;
    }
    let rel = rel.join("/");
    let prefix = format!("{rel}/");
    let index = open(parent).ok()?.index().ok()?;
    Some(index.iter().any(|e| {
        let path = String::from_utf8_lossy(&e.path).to_lowercase();
        path == rel || path.starts_with(&prefix)
    }))
}

/// Opens the repository at `path` (no search upward) with the same owner-validation rule as every other open here.
/// Organizar's apply step reads its sources with it and opens and writes its own destination repositories with it.
///
/// # Errors
/// Fails when `path` is not a repository or cannot be opened.
pub fn open_repository(path: &Path) -> Result<Repository, GitError> {
    open(path)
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

/// Reads file contents by id from the object database of the repository at `path`, handing each to `each` in the
/// order given. A repository whose refs are a reftable is read through [`reftable`].
///
/// # Errors
/// Fails when `path` is not a repository; a content that cannot be read is reported to `each` as [`BlobText::Gone`].
pub fn read_texts(
    path: &Path,
    blobs: &[String],
    max_bytes: usize,
    mut each: impl FnMut(&str, BlobText<'_>),
) -> Result<(), GitError> {
    // the only failure is the open, before `each` is told anything
    let Err(refused) = search::read_texts(path, blobs, max_bytes, &mut each) else {
        return Ok(());
    };
    let Some(repo) = reftable::open(&canonical_root(path)?) else {
        return Err(refused);
    };
    for id in blobs {
        reftable::read_text(&repo, id, max_bytes, &mut each);
    }
    Ok(())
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
/// `limits.max_commits` commits reachable from HEAD. A repository whose refs are
/// a reftable is read through [`reftable`]; its changes and stashes are unknown.
///
/// # Errors
/// Fails when `path` is not a repository or its object database cannot be read.
pub fn snapshot(path: &Path, limits: ScanLimits) -> Result<RepoSnapshot, GitError> {
    let mut repo = match open(path) {
        Ok(repo) => repo,
        Err(refused) => {
            // libgit2 cannot open a reftable repository; libgit2 and this crate's ids are SHA-1
            let root = canonical_root(path)?;
            return match reftable::open(&root).filter(|r| r.odb.algo == HashAlgo::Sha1) {
                Some(repo) => reftable::snapshot(&repo, root, limits),
                None => Err(refused),
            };
        }
    };
    // a gitdir opened directly whose config says `bare = false` (or says nothing, as git's test fixtures `simple.git`
    // and gitea's `repo_external_tracker.git` do) gets its parent as a working tree from libgit2; the repository is
    // the folder itself, never the folder that holds it (2026-11-14, .scripts/83-D: `cli\git\fixtures`, `org26`)
    let root = if is_bare_repository(path) {
        path.to_path_buf()
    } else {
        repo.workdir()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| repo.path().to_path_buf())
    };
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
    let mut cut_count = 0;
    let (files, commits, commits_truncated) = match &head {
        Some(id) => {
            let oid = Oid::from_str(id)?;
            let (commits, truncated, cut) = read_history(&repo, oid, limits.max_commits)?;
            cut_count = cut;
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
        root_commit: root_commit(&commits, commits_truncated, repo.is_shallow()),
        origin: read_origin(&repo)?,
        // Git could not read the working tree (a path too long, a denied folder): unknown, and the index
        // keeps it unknown instead of calling the copy clean.
        dirty_count: diff::dirty_count(&repo).ok(),
        dirty_hash: diff::dirty_hash(&repo).ok().flatten(),
        stashes: Some(read_stashes(&mut repo)?),
        linked_worktree: repo.is_worktree(),
        commits,
        commits_truncated,
        cut_points: cut_count,
    })
}

/// The URL of the `origin` remote as configured, without the user and password of an `http(s)` URL (they can be
/// a token, and the index is not a place for one); `None` when there is no `origin` or it has no URL.
fn read_origin(repo: &Repository) -> Result<Option<String>, GitError> {
    match repo.find_remote("origin") {
        Ok(remote) => Ok(remote.url().map(without_credentials)),
        Err(e) if e.code() == ErrorCode::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// The stash, newest first.
fn read_stashes(repo: &mut Repository) -> Result<Vec<StashInfo>, GitError> {
    let mut stashes = Vec::new();
    // `stash_foreach` takes `&mut Repository` because libgit2's `git_stash_foreach` does; it only reads
    // `refs/stash` and its reflog. Nothing is written, which the `.git` bytes test in this file checks.
    repo.stash_foreach(|index, message, oid| {
        stashes.push(StashInfo {
            index,
            oid: oid.to_string(),
            message: message.to_owned(),
        });
        true
    })?;
    Ok(stashes)
}

/// The oldest commit with no parent among `commits`; with several, the earliest by committer time. `None`
/// when the walk was cut or the clone is shallow (the commit found would only be the cut's edge), or there is
/// no commit.
fn root_commit(commits: &[CommitInfo], truncated: bool, shallow: bool) -> Option<String> {
    if truncated || shallow {
        return None;
    }
    commits
        .iter()
        .filter(|c| c.parents.is_empty())
        .min_by(|a, b| {
            a.committer_time
                .cmp(&b.committer_time)
                .then_with(|| a.id.cmp(&b.id))
        })
        .map(|c| c.id.clone())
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

/// The commits from HEAD (at most `max`), whether the list stops before the root, and at how many commits the history
/// stops at a parent that is not there. libgit2's walk fails at such a parent; only then is the history read by a walk
/// of our own, so a whole history pays nothing for it.
fn read_history(
    repo: &Repository,
    head: Oid,
    max: usize,
) -> Result<(Vec<CommitInfo>, bool, usize), GitError> {
    match read_commits(repo, max) {
        Ok((commits, truncated)) => Ok((commits, truncated, 0)),
        Err(GitError::Git(e)) if e.code() == ErrorCode::NotFound => Ok((
            read_cut_commits(repo, head, max)?,
            true,
            cut_points(repo, &[head])?.len(),
        )),
        Err(e) => Err(e),
    }
}

/// The commits reachable from `head` through the parents that are there, newest first by committer time (ties by id),
/// each once, at most `max`.
///
/// # Errors
/// Fails when `head` is not there, or a commit cannot be read for any other reason than being missing.
fn read_cut_commits(repo: &Repository, head: Oid, max: usize) -> Result<Vec<CommitInfo>, GitError> {
    let boundary: HashSet<Oid> = shallow_boundary(repo).into_iter().collect();
    let first = repo.find_commit(head)?;
    let mut seen = HashSet::from([head]);
    let mut queue = BinaryHeap::from([(first.committer().when().seconds(), head)]);
    let mut waiting = HashMap::from([(head, first)]);
    let mut out = Vec::new();
    while out.len() < max {
        let Some((_, id)) = queue.pop() else { break };
        let Some(commit) = waiting.remove(&id) else {
            continue;
        };
        out.push(commit_info(&commit));
        if boundary.contains(&id) {
            continue;
        }
        for parent in commit.parent_ids() {
            if seen.insert(parent)
                && let Some(found) = present(repo, parent)?
            {
                queue.push((found.committer().when().seconds(), parent));
                waiting.insert(parent, found);
            }
        }
    }
    Ok(out)
}

/// The commit `id`, or `None` when it is not in the repository.
fn present(repo: &Repository, id: Oid) -> Result<Option<git2::Commit<'_>>, GitError> {
    match repo.find_commit(id) {
        Ok(commit) => Ok(Some(commit)),
        Err(e) if e.code() == ErrorCode::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// The commits where a shallow repository's history is marked to stop: the `shallow` file of its common git directory.
#[must_use]
pub fn shallow_boundary(repo: &Repository) -> Vec<Oid> {
    fs::read_to_string(repo.commondir().join("shallow"))
        .map(|s| {
            s.lines()
                .filter_map(|l| Oid::from_str(l.trim()).ok())
                .collect()
        })
        .unwrap_or_default()
}

/// The commits at which the history under `tips` stops without git's mark: each commit reachable from them that names
/// a parent that is not in the repository. A boundary of a shallow clone is marked, so it is not one of them. Sorted,
/// each once. A tip that is not there reaches nothing.
///
/// # Errors
/// Fails when a commit cannot be read for any other reason than being missing.
pub fn cut_points(repo: &Repository, tips: &[Oid]) -> Result<Vec<Oid>, GitError> {
    let boundary: HashSet<Oid> = shallow_boundary(repo).into_iter().collect();
    let mut seen = HashSet::new();
    let mut missing = HashSet::new();
    let mut stack = Vec::new();
    for tip in tips {
        if seen.insert(*tip) {
            match present(repo, *tip)? {
                Some(commit) => stack.push(commit),
                None => {
                    missing.insert(*tip);
                }
            }
        }
    }
    let mut cut = Vec::new();
    while let Some(commit) = stack.pop() {
        // libgit2 gives a marked boundary no parents, except in a linked worktree, where it does not read the mark
        if boundary.contains(&commit.id()) {
            continue;
        }
        let mut lacks = false;
        for parent in commit.parent_ids() {
            if seen.insert(parent) {
                match present(repo, parent)? {
                    Some(found) => stack.push(found),
                    None => {
                        missing.insert(parent);
                    }
                }
            }
            lacks |= missing.contains(&parent);
        }
        if lacks {
            cut.push(commit.id());
        }
    }
    cut.sort_unstable();
    Ok(cut)
}

fn commit_info(c: &git2::Commit<'_>) -> CommitInfo {
    let author = c.author();
    CommitInfo {
        id: c.id().to_string(),
        parents: c.parent_ids().map(|p| p.to_string()).collect(),
        author_name: String::from_utf8_lossy(author.name_bytes()).into_owned(),
        author_email: String::from_utf8_lossy(author.email_bytes()).into_owned(),
        author_time: author.when().seconds(),
        committer_time: c.committer().when().seconds(),
        summary: String::from_utf8_lossy(c.summary_bytes().unwrap_or_default()).into_owned(),
    }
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
        out.push(commit_info(&repo.find_commit(oid?)?));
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

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sounding-git-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create folder");
        dir
    }

    fn sig() -> git2::Signature<'static> {
        git2::Signature::now("test", "test@example.invalid").expect("signature")
    }

    /// Stages everything in the working tree and commits it on HEAD; the commit id.
    fn commit_all(repo: &Repository, message: &str) -> String {
        let mut index = repo.index().expect("index");
        index
            .add_all(["*"].iter(), git2::IndexAddOption::DEFAULT, None)
            .expect("add");
        index.write().expect("write index");
        let tree = repo
            .find_tree(index.write_tree().expect("tree"))
            .expect("find tree");
        let parent = repo.head().ok().and_then(|h| h.peel_to_commit().ok());
        let parents: Vec<&git2::Commit<'_>> = parent.iter().collect();
        let id = repo
            .commit(Some("HEAD"), &sig(), &sig(), message, &tree, &parents)
            .expect("commit");
        id.to_string()
    }

    /// Every file under `.git` with its bytes.
    fn dot_git_bytes(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        fn walk(dir: &Path, out: &mut Vec<(PathBuf, Vec<u8>)>) {
            for entry in fs::read_dir(dir).expect("read dir").flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(&path, out);
                } else {
                    out.push((path.clone(), fs::read(&path).expect("read")));
                }
            }
        }
        let mut out = Vec::new();
        walk(&dir.join(".git"), &mut out);
        out.sort();
        out
    }

    #[test]
    fn a_bare_repository_is_found_and_read_like_any_other() {
        let dir = scratch("bare");
        let work = dir.join("work");
        fs::create_dir_all(&work).expect("mkdir");
        let repo = Repository::init(&work).expect("init");
        fs::write(work.join("a.txt"), "a").expect("write");
        let head = commit_all(&repo, "first");
        let bare = dir.join("store").join("schemas.git");
        Repository::init_bare(&bare).expect("init bare");
        let mut remote = repo
            .remote_anonymous(&bare.to_string_lossy())
            .expect("remote");
        remote
            .push(&["refs/heads/master:refs/heads/master"], None)
            .or_else(|_| remote.push(&["refs/heads/main:refs/heads/main"], None))
            .expect("push");
        let found = discover(&dir.join("store"), usize::MAX).expect("discover");
        assert_eq!(
            found,
            vec![canonical_root(&bare).expect("canon")],
            "{found:?}"
        );
        let snap = snapshot(&bare, ScanLimits { max_commits: 100 })
            .expect("snapshot of a bare repository");
        assert_eq!(snap.head.as_deref(), Some(head.as_str()));
        // git's own fixtures keep `bare = false` in a `<name>.git` folder: libgit2 gives it the parent as working
        // tree, and the root must still be the folder itself
        let cfg = bare.join("config");
        let text = fs::read_to_string(&cfg).expect("config");
        fs::write(&cfg, text.replace("bare = true", "bare = false")).expect("config");
        let snap = snapshot(&bare, ScanLimits { max_commits: 100 }).expect("snapshot");
        assert_eq!(
            Path::new(&snap.root),
            canonical_root(&bare).expect("canon"),
            "the root is the gitdir, not {}",
            snap.root.display()
        );
        assert!(
            snap.files.iter().any(|f| f.path == "a.txt"),
            "{:?}",
            snap.files
        );
        // a bare repository whose HEAD names a commit it does not hold is recorded as unreadable, not lost as a failure
        let broken = dir.join("store").join("broken.git");
        Repository::init_bare(&broken).expect("init bare");
        fs::write(
            broken.join("refs").join("heads").join("main"),
            format!(
                "{head}
"
            ),
        )
        .expect("ref");
        fs::write(
            broken.join("HEAD"),
            "ref: refs/heads/main
",
        )
        .expect("HEAD");
        fs::create_dir_all(broken.join("objects").join("ab")).expect("mkdir");
        fs::write(broken.join("objects").join("ab").join("cdef"), "x").expect("object");
        assert!(snapshot(&broken, ScanLimits { max_commits: 100 }).is_err());
        assert_eq!(
            diagnose(&broken).state,
            UnreadableState::BrokenRefs,
            "{:?}",
            diagnose(&broken)
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_snapshot_reads_origin_root_commit_uncommitted_files_and_the_stash() {
        let dir = scratch("identity");
        let mut repo = Repository::init(&dir).expect("init");
        fs::write(dir.join(".gitignore"), "ignored.log\n").expect("write");
        fs::write(dir.join("a.txt"), "one\n").expect("write");
        let root_commit = commit_all(&repo, "root");
        fs::write(dir.join("b.txt"), "b\n").expect("write");
        let head = commit_all(&repo, "second");
        repo.remote("origin", "https://github.com/Inovacc/Omni.git")
            .expect("remote");
        repo.remote("backup", "https://example.invalid/other.git")
            .expect("remote");
        fs::write(dir.join("a.txt"), "stashed change\n").expect("write");
        repo.stash_save(&sig(), "wip one", None).expect("stash");
        // Left in the working tree: a modified tracked file, an untracked one, one inside a new folder,
        // and an ignored one that must not count.
        fs::write(dir.join("a.txt"), "three\n").expect("write");
        fs::write(dir.join("untracked.txt"), "u\n").expect("write");
        fs::create_dir_all(dir.join("sub")).expect("mkdir");
        fs::write(dir.join("sub").join("deep.txt"), "d\n").expect("write");
        fs::write(dir.join("ignored.log"), "i\n").expect("write");

        let before = dot_git_bytes(&dir);
        let snap = snapshot(&dir, ScanLimits::default()).expect("snapshot");

        assert_eq!(snap.head.as_deref(), Some(head.as_str()));
        assert_eq!(
            snap.origin.as_deref(),
            Some("https://github.com/Inovacc/Omni.git"),
            "origin, not another remote"
        );
        assert_eq!(snap.root_commit.as_deref(), Some(root_commit.as_str()));
        assert_eq!(
            snap.dirty_count,
            Some(3),
            "a.txt, untracked.txt and sub/deep.txt; not ignored.log"
        );
        let status = worktree_diff(&dir, DiffLimits::default()).expect("status");
        assert_eq!(
            snap.dirty_count,
            Some(status.files.len() as u32),
            "the count is what `sounding repo status` lists"
        );
        assert_eq!(snap.stash_count(), Some(1));
        let stashes = snap.stashes.as_deref().expect("stashes");
        assert_eq!(stashes[0].index, 0);
        assert!(stashes[0].message.contains("wip one"), "{:?}", stashes[0]);
        assert_eq!(stashes[0].oid.len(), 40);
        assert_eq!(
            dot_git_bytes(&dir),
            before,
            "reading must not write under .git"
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn the_origin_kept_has_no_credentials() {
        let dir = scratch("creds");
        let repo = Repository::init(&dir).expect("init");
        let password = "pass-word-123";
        repo.remote(
            "origin",
            &format!("https://someone:{password}@github.com/inovacc/omni.git"),
        )
        .expect("remote");
        fs::write(
            dir.join("a.txt"),
            "one
",
        )
        .expect("write");
        commit_all(&repo, "root");
        let snap = snapshot(&dir, ScanLimits::default()).expect("snapshot");
        assert_eq!(
            snap.origin.as_deref(),
            Some("https://github.com/inovacc/omni.git")
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_clean_repository_without_origin_has_none_of_it() {
        let dir = scratch("clean");
        let repo = Repository::init(&dir).expect("init");
        fs::write(dir.join("a.txt"), "one\n").expect("write");
        commit_all(&repo, "root");
        let snap = snapshot(&dir, ScanLimits::default()).expect("snapshot");
        assert_eq!(snap.origin, None);
        assert_eq!(snap.dirty_count, Some(0));
        assert_eq!(snap.stash_count(), Some(0));
        assert!(snap.root_commit.is_some());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_cut_walk_has_no_root_commit() {
        let dir = scratch("cut");
        let repo = Repository::init(&dir).expect("init");
        for n in 0..3 {
            fs::write(dir.join("a.txt"), format!("{n}\n")).expect("write");
            commit_all(&repo, "step");
        }
        let cut = snapshot(&dir, ScanLimits { max_commits: 2 }).expect("snapshot");
        assert!(cut.commits_truncated);
        assert_eq!(
            cut.root_commit, None,
            "the root cannot be told from a cut walk"
        );
        let whole = snapshot(&dir, ScanLimits::default()).expect("snapshot");
        assert!(whole.root_commit.is_some());
        let _ = fs::remove_dir_all(dir);
    }

    /// Removes the loose object `id`; git writes them read-only.
    fn remove_object(dir: &Path, id: &str) {
        let path = dir
            .join(".git")
            .join("objects")
            .join(&id[..2])
            .join(&id[2..]);
        let mut perm = fs::metadata(&path).expect("meta").permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        perm.set_readonly(false);
        fs::set_permissions(&path, perm).expect("perm");
        fs::remove_file(path).expect("remove object");
    }

    fn three_commits(name: &str) -> (PathBuf, Vec<String>) {
        let dir = scratch(name);
        let repo = Repository::init(&dir).expect("init");
        let ids = (0..3)
            .map(|n| {
                fs::write(dir.join("a.txt"), format!("{n}\n")).expect("write");
                commit_all(&repo, "step")
            })
            .collect();
        (dir, ids)
    }

    #[test]
    fn a_history_cut_without_a_mark_is_read_down_to_the_cut() {
        let (dir, ids) = three_commits("unmarked");
        remove_object(&dir, &ids[0]);
        let snap = snapshot(&dir, ScanLimits::default()).expect("snapshot");
        let read: Vec<&str> = snap.commits.iter().map(|c| c.id.as_str()).collect();
        // the three share a second or not: the child is always reached before its parent
        assert_eq!(read, [ids[2].as_str(), ids[1].as_str()]);
        assert_eq!(snap.cut_points, 1);
        assert!(snap.commits_truncated);
        assert_eq!(snap.root_commit, None);

        let limited = snapshot(&dir, ScanLimits { max_commits: 1 }).expect("snapshot");
        assert_eq!(limited.commits.len(), 1);
        assert_eq!(limited.cut_points, 1, "counted beyond the limit");
        assert!(limited.commits_truncated);

        remove_object(&dir, &ids[2]);
        assert!(
            snapshot(&dir, ScanLimits::default()).is_err(),
            "HEAD's own commit is missing"
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_merge_with_one_parent_missing_follows_the_other() {
        let (dir, ids) = three_commits("merge-cut");
        let repo = Repository::open(&dir).expect("open");
        let tree = repo
            .find_commit(Oid::from_str(&ids[2]).expect("oid"))
            .and_then(|c| c.tree())
            .expect("tree");
        let gone = repo
            .commit(None, &sig(), &sig(), "gone", &tree, &[])
            .expect("gone");
        let kept = repo
            .find_commit(Oid::from_str(&ids[2]).expect("oid"))
            .expect("kept");
        let side = repo.find_commit(gone).expect("side");
        let merge = repo
            .commit(
                Some("HEAD"),
                &sig(),
                &sig(),
                "merge",
                &tree,
                &[&kept, &side],
            )
            .expect("merge");
        drop((side, kept, tree));
        drop(repo);
        remove_object(&dir, &gone.to_string());
        let snap = snapshot(&dir, ScanLimits::default()).expect("snapshot");
        assert_eq!(snap.commits.len(), 4, "the merge and the three under it");
        assert_eq!(snap.cut_points, 1);
        let repo = Repository::open(&dir).expect("open");
        assert_eq!(cut_points(&repo, &[merge]).expect("cut"), [merge]);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_marked_shallow_history_has_no_cut_points() {
        let (dir, ids) = three_commits("marked");
        fs::write(dir.join(".git").join("shallow"), format!("{}\n", ids[1])).expect("shallow");
        remove_object(&dir, &ids[0]);
        let snap = snapshot(&dir, ScanLimits::default()).expect("snapshot");
        assert_eq!(snap.cut_points, 0);
        assert_eq!(snap.commits.len(), 2);
        let repo = Repository::open(&dir).expect("open");
        let head = Oid::from_str(&ids[2]).expect("oid");
        assert!(cut_points(&repo, &[head]).expect("cut").is_empty());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn with_several_parentless_commits_the_oldest_is_the_root() {
        let commit = |id: &str, parents: &[&str], time: i64| CommitInfo {
            id: id.to_owned(),
            parents: parents.iter().map(|p| (*p).to_owned()).collect(),
            author_name: String::new(),
            author_email: String::new(),
            author_time: time,
            committer_time: time,
            summary: String::new(),
        };
        let commits = [
            commit("m", &["a", "b"], 30),
            commit("a", &[], 20),
            commit("b", &[], 10),
        ];
        assert_eq!(root_commit(&commits, false, false).as_deref(), Some("b"));
        assert_eq!(root_commit(&commits, true, false), None, "cut walk");
        assert_eq!(root_commit(&commits, false, true), None, "shallow clone");
        assert_eq!(root_commit(&[], false, false), None, "no commits");
    }

    #[test]
    fn discover_skips_junk_folders_and_goes_as_deep_as_asked() {
        let dir = scratch("discover");
        for rel in [
            "top/.git",
            "a/b/c/d/deep/.git",
            "node_modules/pkg/.git",
            "x/target/inner/.git",
            "$RECYCLE.BIN/s/.git",
            "System Volume Information/r/.git",
        ] {
            fs::create_dir_all(dir.join(rel)).expect("mkdir");
        }
        let root = canonical_root(&dir).expect("root");
        let shown = |max_depth| -> Vec<String> {
            discover(&dir, max_depth)
                .expect("discover")
                .iter()
                .map(|p| {
                    p.strip_prefix(&root)
                        .expect("inside")
                        .to_string_lossy()
                        .replace('\\', "/")
                })
                .collect()
        };
        assert_eq!(
            shown(usize::MAX),
            ["a/b/c/d/deep", "top"],
            "no limit; junk folders skipped"
        );
        assert_eq!(shown(1), ["top"], "depth still limits when it is asked to");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn every_repository_is_searched_below_the_chosen_one_and_the_ones_found() {
        let dir = scratch("discover-root-repo");
        for rel in [
            ".git",
            "org/one/.git",
            "org/one/vendor/inner/.git",
            "org/two/.git",
        ] {
            fs::create_dir_all(dir.join(rel)).expect("mkdir");
        }
        let root = canonical_root(&dir).expect("root");
        let found: Vec<String> = discover(&dir, usize::MAX)
            .expect("discover")
            .iter()
            .map(|p| {
                p.strip_prefix(&root)
                    .expect("inside")
                    .to_string_lossy()
                    .replace('\\', "/")
            })
            .collect();
        // whether org/one/vendor/inner belongs to org/one is the parent's index's to say ([`tracks`]), not discover's
        assert_eq!(found, ["", "org/one", "org/one/vendor/inner", "org/two"]);
        let _ = fs::remove_dir_all(dir);
    }

    /// A repository with `a.txt` committed, then `extra` written into the working tree.
    fn dirty_copy(name: &str, files: &[(&str, &str)]) -> PathBuf {
        let dir = scratch(name);
        let repo = Repository::init(&dir).expect("init");
        fs::write(
            dir.join("a.txt"),
            "one
",
        )
        .expect("write");
        // Same commit id on every copy: fixed signature time.
        let sig = git2::Signature::new("t", "t@example.invalid", &git2::Time::new(1_000_000, 0))
            .expect("sig");
        let mut index = repo.index().expect("index");
        index
            .add_all(["*"].iter(), git2::IndexAddOption::DEFAULT, None)
            .expect("add");
        index.write().expect("write");
        let tree = repo
            .find_tree(index.write_tree().expect("tree"))
            .expect("find");
        repo.commit(Some("HEAD"), &sig, &sig, "root", &tree, &[])
            .expect("commit");
        for (path, body) in files {
            if let Some(parent) = Path::new(path).parent() {
                fs::create_dir_all(dir.join(parent)).expect("mkdir");
            }
            fs::write(dir.join(path), body).expect("write");
        }
        dir
    }

    #[test]
    fn the_same_uncommitted_changes_have_the_same_hash_at_any_path() {
        let files = [
            (
                "a.txt", "edited
",
            ),
            (
                "sub/new.txt",
                "n
",
            ),
        ];
        let one = dirty_copy("hash-same-1", &files);
        let two = dirty_copy("hash-same-2", &files);
        let a = snapshot(&one, ScanLimits::default()).expect("snapshot");
        let b = snapshot(&two, ScanLimits::default()).expect("snapshot");
        assert_eq!(a.head, b.head, "the fixture commits are identical");
        assert_eq!(a.dirty_count, Some(2));
        assert!(a.dirty_hash.is_some(), "a dirty tree has a fingerprint");
        assert_eq!(a.dirty_hash, b.dirty_hash);
        let _ = fs::remove_dir_all(one);
        let _ = fs::remove_dir_all(two);
    }

    #[test]
    fn different_uncommitted_changes_have_different_hashes() {
        let one = dirty_copy(
            "hash-diff-1",
            &[(
                "a.txt", "edited
",
            )],
        );
        let content = dirty_copy(
            "hash-diff-2",
            &[(
                "a.txt",
                "edited differently
",
            )],
        );
        let path = dirty_copy(
            "hash-diff-3",
            &[(
                "b.txt", "edited
",
            )],
        );
        let h = |d: &Path| {
            snapshot(d, ScanLimits::default())
                .expect("snapshot")
                .dirty_hash
        };
        assert!(h(&one).is_some());
        assert_ne!(h(&one), h(&content), "same path, other content");
        assert_ne!(h(&one), h(&path), "same content, other path");
        for d in [one, content, path] {
            let _ = fs::remove_dir_all(d);
        }
    }

    #[test]
    fn a_clean_tree_has_no_hash_and_an_ignored_file_does_not_make_one() {
        let clean = dirty_copy("hash-clean", &[]);
        let ignored = dirty_copy("hash-ignored", &[]);
        fs::write(
            ignored.join(".gitignore"),
            "*.log
",
        )
        .expect("write");
        let before = snapshot(&ignored, ScanLimits::default()).expect("snapshot");
        fs::write(
            ignored.join("x.log"),
            "i
",
        )
        .expect("write");
        let after = snapshot(&ignored, ScanLimits::default()).expect("snapshot");
        assert_eq!(
            snapshot(&clean, ScanLimits::default())
                .expect("snapshot")
                .dirty_hash,
            None
        );
        assert_eq!(
            before.dirty_hash, after.dirty_hash,
            "ignored files stay out"
        );
        let _ = fs::remove_dir_all(clean);
        let _ = fs::remove_dir_all(ignored);
    }

    #[test]
    fn an_untracked_nested_repository_still_gets_a_hash() {
        let dir = dirty_copy(
            "hash-nested",
            &[(
                "a.txt", "edited
",
            )],
        );
        let inner = dir.join("vendor").join("inner");
        fs::create_dir_all(&inner).expect("mkdir");
        let inner_repo = Repository::init(&inner).expect("init inner");
        fs::write(
            inner.join("x.txt"),
            "x
",
        )
        .expect("write");
        commit_all(&inner_repo, "inner root");
        let snap = snapshot(&dir, ScanLimits::default()).expect("snapshot");
        assert_eq!(snap.dirty_count, Some(2), "a.txt and the nested repository");
        assert!(
            snap.dirty_hash.is_some(),
            "a changed entry that is a folder is not an unreadable file"
        );
        let _ = fs::remove_dir_all(dir);
    }

    /// A repository with one commit whose `.git` is then damaged by the caller.
    fn committed(name: &str) -> PathBuf {
        let dir = scratch(name);
        let repo = Repository::init(&dir).expect("init");
        fs::write(
            dir.join("a.txt"),
            "one
",
        )
        .expect("write");
        commit_all(&repo, "root");
        dir
    }

    #[test]
    fn an_unborn_repository_is_indexable_with_no_head_and_no_commits() {
        let dir = scratch("unborn");
        Repository::init(&dir).expect("init");
        let snap =
            snapshot(&dir, ScanLimits::default()).expect("an unborn repository is not an error");
        assert_eq!(snap.head, None);
        assert!(snap.commits.is_empty());
        assert!(!snap.linked_worktree);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_linked_worktree_is_told_from_a_normal_clone() {
        let main = committed("wt-main");
        let linked = scratch("wt-linked").join("wt");
        let repo = Repository::open(&main).expect("open");
        repo.worktree("wt", &linked, None).expect("worktree");
        assert!(
            snapshot(&linked, ScanLimits::default())
                .expect("linked")
                .linked_worktree
        );
        assert!(
            !snapshot(&main, ScanLimits::default())
                .expect("main")
                .linked_worktree
        );
        let _ = fs::remove_dir_all(main);
        let _ = fs::remove_dir_all(linked.parent().expect("parent"));
    }

    #[test]
    fn a_gitfile_into_a_missing_gitdir_is_a_broken_gitfile() {
        let dir = scratch("gitfile");
        fs::write(
            dir.join(".git"),
            "gitdir: C:/gone/.git/worktrees/agent-ab12
",
        )
        .expect("write");
        assert!(snapshot(&dir, ScanLimits::default()).is_err());
        let found = discover(
            &dir.parent()
                .expect("parent")
                .join(dir.file_name().expect("name")),
            0,
        )
        .expect("discover");
        assert_eq!(found.len(), 1, "discovery keeps it so it can be classified");
        let u = diagnose(&dir);
        assert_eq!(u.state, UnreadableState::BrokenGitfile, "{u:?}");
        let _ = fs::remove_dir_all(dir);
    }

    /// BUG-7: the folder that holds a repository and its linked worktree is renamed, so the worktree's `.git` file
    /// names a gitdir that is gone while the repository is beside it as before.
    #[test]
    fn a_linked_worktree_whose_repository_moved_with_it_is_named_with_its_repair() {
        let base = scratch("moved-together");
        let (old, new) = (base.join("old"), base.join("new"));
        let main = old.join("m");
        fs::create_dir_all(&main).expect("mkdir");
        let repo = Repository::init(&main).expect("init");
        fs::write(main.join("a.txt"), "one\n").expect("write");
        commit_all(&repo, "root");
        repo.worktree("w", &old.join("w"), None).expect("worktree");
        drop(repo);
        fs::rename(&old, &new).expect("rename");

        let (main, linked) = (new.join("m"), new.join("w"));
        let u = diagnose(&linked);
        assert_eq!(u.state, UnreadableState::BrokenGitfile, "{u:?}");
        assert_eq!(
            u.detail,
            format!(
                "linked worktree whose repository moved with it: git -C {} worktree repair {}",
                main.display(),
                linked.display()
            )
        );
        let _ = fs::remove_dir_all(base);
    }

    /// BUG-7: a folder above the worktree holds a repository with a worktree record of the same name, which names
    /// another folder: it is not this worktree's repository, and the detail stays the plain one.
    #[test]
    fn a_same_named_worktree_record_of_another_repository_is_not_taken() {
        let base = scratch("moved-other");
        let (old, new) = (base.join("old"), base.join("new"));
        let linked = new.join("w");
        fs::create_dir_all(&linked).expect("mkdir");
        let slashes = |p: &Path| p.to_string_lossy().replace('\\', "/");
        fs::write(
            linked.join(".git"),
            format!(
                "gitdir: {}\n",
                slashes(&old.join("m").join(".git").join("worktrees").join("w"))
            ),
        )
        .expect("gitfile");
        // `new/m` has a record named `w`, of a worktree that was at `old/elsewhere/w`
        let record = new.join("m").join(".git").join("worktrees").join("w");
        fs::create_dir_all(&record).expect("mkdir");
        fs::write(
            record.join("gitdir"),
            format!(
                "{}\n",
                slashes(&old.join("elsewhere").join("w").join(".git"))
            ),
        )
        .expect("gitdir");

        let u = diagnose(&linked);
        assert_eq!(u.state, UnreadableState::BrokenGitfile, "{u:?}");
        assert_eq!(u.detail, "the .git file points to a gitdir that is gone");

        // the same record naming this worktree's `.git` file as it was before the move is taken
        fs::write(
            record.join("gitdir"),
            format!("{}\n", slashes(&old.join("w").join(".git"))),
        )
        .expect("gitdir");
        let u = diagnose(&linked);
        assert!(u.detail.contains("worktree repair"), "{u:?}");
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn every_unreadable_shape_found_on_f_gets_a_state_not_unknown() {
        let dir = scratch("shapes");
        // a .git file with no gitdir line (an agent worktree's leftover)
        let empty_link = dir.join("agent-a0c4ce76");
        fs::create_dir_all(&empty_link).expect("mkdir");
        fs::write(empty_link.join(".git"), "").expect("write");
        assert_eq!(diagnose(&empty_link).state, UnreadableState::BrokenGitfile);
        // a submodule whose gitdir under the parent's modules is there but lacks the commit HEAD names
        let modules = dir.join("parent").join(".git").join("modules").join("sub");
        Repository::init_bare(&modules).expect("init");
        fs::write(
            modules.join("HEAD"),
            "0123456789012345678901234567890123456789\n",
        )
        .expect("HEAD");
        fs::create_dir_all(modules.join("objects").join("ab")).expect("mkdir");
        fs::write(modules.join("objects").join("ab").join("cdef"), "x").expect("object");
        let sub = dir.join("parent").join("sub");
        fs::create_dir_all(&sub).expect("mkdir");
        fs::write(sub.join(".git"), "gitdir: ../.git/modules/sub\n").expect("gitfile");
        assert!(snapshot(&sub, ScanLimits { max_commits: 10 }).is_err());
        assert_eq!(
            diagnose(&sub).state,
            UnreadableState::BrokenRefs,
            "{:?}",
            diagnose(&sub)
        );
        // a bare copy that lost its refs folder: git will not open it, its objects are still there
        let norefs = dir.join("renderer.git");
        Repository::init_bare(&norefs).expect("init");
        fs::create_dir_all(norefs.join("objects").join("ab")).expect("mkdir");
        fs::write(norefs.join("objects").join("ab").join("cdef"), "x").expect("object");
        fs::remove_dir_all(norefs.join("refs")).expect("rm refs");
        assert_ne!(
            diagnose(&norefs).state,
            UnreadableState::Unknown,
            "{:?}",
            diagnose(&norefs)
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_dot_git_without_head_but_with_objects_is_partial_and_recoverable() {
        for missing in ["HEAD", "config"] {
            let dir = committed("partial");
            fs::remove_file(dir.join(".git").join(missing)).expect("remove");
            // libgit2 still opens a copy that only lost its config: that one is indexed, not classified.
            assert_eq!(
                snapshot(&dir, ScanLimits::default()).is_err(),
                missing == "HEAD"
            );
            let u = diagnose(&dir);
            assert_eq!(
                u.state,
                UnreadableState::PartialRecoverable,
                "{missing}: {u:?}"
            );
            assert!(u.objects > 0, "{missing}: history is in the objects");
            let _ = fs::remove_dir_all(dir);
        }
    }

    #[test]
    fn a_dot_git_without_head_and_without_objects_is_empty() {
        let dir = scratch("empty");
        Repository::init(&dir).expect("init");
        fs::remove_file(dir.join(".git").join("HEAD")).expect("remove");
        let u = diagnose(&dir);
        assert_eq!(u.state, UnreadableState::Empty, "{u:?}");
        assert_eq!(u.objects, 0);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_head_that_points_at_a_missing_object_is_broken_refs() {
        let dir = committed("brokenrefs");
        let head = Repository::open(&dir)
            .expect("open")
            .head()
            .expect("head")
            .target()
            .expect("oid");
        fs::write(
            dir.join(".git").join("HEAD"),
            format!(
                "{head}
"
            ),
        )
        .expect("write");
        let objects = dir.join(".git").join("objects");
        let hex = head.to_string();
        fs::remove_file(objects.join(&hex[..2]).join(&hex[2..])).expect("remove commit object");
        let u = diagnose(&dir);
        assert_eq!(u.state, UnreadableState::BrokenRefs, "{u:?}");
        assert!(u.objects > 0);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_dot_git_holding_only_index_lock_is_broken() {
        let dir = scratch("lock");
        fs::create_dir_all(dir.join(".git")).expect("mkdir");
        fs::write(dir.join(".git").join("index.lock"), "").expect("write");
        assert_eq!(diagnose(&dir).state, UnreadableState::BrokenLock);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn the_skip_table_names_the_junk_folders() {
        let dir = scratch("skips");
        for rel in [".stversions/x/.git", "Trash/x/.git", "keep/.git"] {
            fs::create_dir_all(dir.join(rel)).expect("mkdir");
        }
        let found = discover(&dir, usize::MAX).expect("discover");
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].ends_with("keep"));
        let _ = fs::remove_dir_all(dir);
    }

    /// A repository `parent` whose `mod` folder is a submodule (its own repository, recorded as a gitlink at its first
    /// commit, declared in `.gitmodules`). Returns the parent and the submodule folders.
    fn with_submodule(name: &str) -> (PathBuf, PathBuf) {
        let parent = scratch(name).join("parent");
        fs::create_dir_all(&parent).expect("mkdir");
        let p = Repository::init(&parent).expect("init parent");
        let sub = parent.join("mod");
        fs::create_dir_all(&sub).expect("mkdir");
        let s = Repository::init(&sub).expect("init sub");
        fs::write(
            sub.join("s.txt"),
            "one
",
        )
        .expect("write");
        let at = Oid::from_str(&commit_all(&s, "sub one")).expect("oid");
        fs::write(
            parent.join(".gitmodules"),
            "[submodule \"mod\"]
	path = mod
	url = ./mod
",
        )
        .expect("write");
        fs::write(
            parent.join("p.txt"),
            "p
",
        )
        .expect("write");
        let mut idx = p.index().expect("index");
        idx.add_path(Path::new(".gitmodules")).expect("add");
        idx.add_path(Path::new("p.txt")).expect("add");
        idx.add(&git2::IndexEntry {
            ctime: git2::IndexTime::new(0, 0),
            mtime: git2::IndexTime::new(0, 0),
            dev: 0,
            ino: 0,
            mode: 0o160_000,
            uid: 0,
            gid: 0,
            file_size: 0,
            id: at,
            flags: 3,
            flags_extended: 0,
            path: b"mod".to_vec(),
        })
        .expect("gitlink");
        idx.write().expect("write index");
        let tree = p.find_tree(idx.write_tree().expect("tree")).expect("tree");
        p.commit(Some("HEAD"), &sig(), &sig(), "parent", &tree, &[])
            .expect("commit");
        (parent, sub)
    }

    #[test]
    fn discover_finds_the_submodules_and_the_untracked_clones_inside_a_repository() {
        let (parent, sub) = with_submodule("discover-sub");
        let above = parent.parent().expect("above").to_path_buf();
        let found = discover(&above, 6).expect("discover");
        let canon = |p: &Path| canonical_root(p).expect("canonical");
        assert!(found.contains(&canon(&parent)), "{found:?}");
        assert!(
            found.contains(&canon(&sub)),
            "the submodule is found: {found:?}"
        );
        // a clone inside the parent's working tree that the parent does not track (B:\platform\<org>\<repo>) is
        // found too, and only the submodule is tracked by the parent
        let clone = parent.join("orgs").join("own");
        fs::create_dir_all(&clone).expect("mkdir");
        let r = Repository::init(&clone).expect("init");
        fs::write(clone.join("o.txt"), "o\n").expect("write");
        commit_all(&r, "own");
        let found = discover(&above, 6).expect("discover");
        assert!(found.contains(&canon(&clone)), "{found:?}");
        assert_eq!(tracks(&canon(&parent), &canon(&clone)), Some(false));
        assert_eq!(tracks(&canon(&parent), &canon(&sub)), Some(true));
        let _ = fs::remove_dir_all(above);
    }

    #[test]
    fn changes_inside_a_submodule_are_the_submodules_and_a_moved_submodule_is_the_parents() {
        let (parent, sub) = with_submodule("dirty-sub");
        let count = || diff::dirty_count(&Repository::open(&parent).expect("open")).expect("count");
        let hash = || diff::dirty_hash(&Repository::open(&parent).expect("open")).expect("hash");
        assert_eq!(count(), 0, "clean");
        // changes inside the submodule, which stays at the recorded commit
        fs::write(
            sub.join("s.txt"),
            "changed
",
        )
        .expect("write");
        assert_eq!(count(), 0, "the change is the submodule's own");
        assert_eq!(hash(), None);
        assert_eq!(
            diff::dirty_count(&Repository::open(&sub).expect("open")).expect("count"),
            1,
            "the submodule counts it"
        );
        // the submodule moves to another commit: the parent's gitlink changed
        commit_all(&Repository::open(&sub).expect("open"), "sub two");
        assert_eq!(count(), 1, "a moved submodule is a change of the parent");
        assert!(hash().is_some());
        let _ = fs::remove_dir_all(parent.parent().expect("above"));
    }

    #[test]
    fn worktree_diff_leaves_out_a_submodule_at_its_recorded_commit_with_a_change_of_its_own() {
        let (parent, sub) = with_submodule("status-sub");
        fs::write(sub.join("s.txt"), "changed\n").expect("write");
        let listed = diff::worktree_diff(&parent, diff::DiffLimits::default()).expect("diff");
        let paths: Vec<&str> = listed.files.iter().map(|f| f.path.as_str()).collect();
        assert!(
            paths.is_empty(),
            "the change is the submodule's own, listed: {paths:?}"
        );
        let _ = fs::remove_dir_all(parent.parent().expect("above"));
    }

    #[test]
    fn a_file_only_line_ending_conversion_would_change_is_not_uncommitted_work() {
        let dir = scratch("eol-only");
        let repo = Repository::init(&dir).expect("init");
        fs::write(
            dir.join("a.toml"),
            "x = 1
y = 2
",
        )
        .expect("write");
        commit_all(&repo, "lf committed");
        // As in a copy last checked out with CRLF and its file since rewritten with LF: the index records the CRLF
        // size, so libgit2 calls the file modified without reading it, though its bytes are the committed blob.
        let mut idx = repo.index().expect("index");
        let mut e = idx.get_path(Path::new("a.toml"), 0).expect("entry");
        e.file_size += 2;
        idx.add(&e).expect("stale size");
        idx.write().expect("write index");
        let repo = Repository::open(&dir).expect("reopen");
        assert_eq!(
            diff::dirty_count(&repo).expect("count"),
            0,
            "the bytes are the committed blob"
        );
        assert_eq!(diff::dirty_hash(&repo).expect("hash"), None);
        // a real change still counts
        fs::write(
            dir.join("a.toml"),
            "x = 3
y = 2
",
        )
        .expect("write");
        assert_eq!(diff::dirty_count(&repo).expect("count"), 1);
        let _ = fs::remove_dir_all(dir);
    }
}
