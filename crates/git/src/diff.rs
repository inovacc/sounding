//! The changes one commit introduced, read from the object database only, and
//! the working tree's uncommitted changes against HEAD. Both only read: the
//! index is never refreshed or written.

use std::path::Path;

use domain::{
    CommitDiff, DiffHunk, DiffLine, DiffLineKind, FileChangeKind, FileDiff, WorktreeDiff,
};
use git2::{
    Delta, Diff, DiffFindOptions, DiffOptions, ErrorCode, FileMode, ObjectType, Oid, Patch,
    Repository, Tree,
};

use crate::{GitError, open};

/// Bounds on how much of a diff is materialized.
#[derive(Debug, Clone, Copy)]
pub struct DiffLimits {
    /// Files beyond this count are dropped and `files_truncated` is set.
    pub max_files: usize,
    /// Lines kept per file across all its hunks; the rest set `truncated`.
    pub max_lines_per_file: usize,
}

impl Default for DiffLimits {
    fn default() -> Self {
        Self {
            max_files: 1_000,
            max_lines_per_file: 5_000,
        }
    }
}

fn change_kind(d: Delta) -> FileChangeKind {
    match d {
        Delta::Added | Delta::Untracked => FileChangeKind::Added,
        Delta::Deleted => FileChangeKind::Deleted,
        Delta::Modified => FileChangeKind::Modified,
        Delta::Renamed => FileChangeKind::Renamed,
        Delta::Copied => FileChangeKind::Copied,
        Delta::Typechange => FileChangeKind::TypeChange,
        _ => FileChangeKind::Other,
    }
}

fn path_str(p: Option<&Path>) -> Option<String> {
    p.map(|p| p.to_string_lossy().replace('\\', "/"))
}

fn trim_eol(bytes: &[u8]) -> String {
    let s = String::from_utf8_lossy(bytes);
    s.trim_end_matches(['\n', '\r']).to_owned()
}

/// Diff of `commit` (its id, or the start of it that names one commit) against its first parent (the empty tree for a
/// root commit), with renames detected.
///
/// # Errors
/// Fails when `path` is not a repository, `commit` is not a valid id, or an
/// object cannot be read.
pub fn commit_diff(path: &Path, commit: &str, limits: DiffLimits) -> Result<CommitDiff, GitError> {
    range_diff(path, None, commit, limits)
}

/// The changes from `base` to `commit`, `base` reported as the parent; with no `base`, from the commit's first parent
/// (none for a root commit).
///
/// # Errors
/// Fails when `path` is not a repository, either id is not a commit in it, or a short one names several.
pub fn range_diff(
    path: &Path,
    base: Option<&str>,
    commit: &str,
    limits: DiffLimits,
) -> Result<CommitDiff, GitError> {
    let repo = open(path)?;
    let c = repo.find_commit_by_prefix(commit)?;
    let parent = match base {
        Some(b) => Some(repo.find_commit_by_prefix(b)?),
        None => c.parents().next(),
    };
    let new_tree = c.tree()?;
    let old_tree = parent.as_ref().map(|p| p.tree()).transpose()?;

    let mut opts = DiffOptions::new();
    opts.context_lines(3);
    let mut diff = repo.diff_tree_to_tree(old_tree.as_ref(), Some(&new_tree), Some(&mut opts))?;
    diff.find_similar(Some(DiffFindOptions::new().renames(true)))?;
    let (files, files_truncated) = read_files(&diff, limits, |_| true)?;

    Ok(CommitDiff {
        commit: c.id().to_string(),
        parent: parent.map(|p| p.id().to_string()),
        parent_count: c.parent_count(),
        files,
        files_truncated,
    })
}

/// Uncommitted changes of the working tree against HEAD, staged or not, with
/// untracked files listed as added; ignored files are left out.
///
/// # Errors
/// Fails when `path` is not a repository, is bare, or a file cannot be read.
pub fn worktree_diff(path: &Path, limits: DiffLimits) -> Result<WorktreeDiff, GitError> {
    let repo = open(path)?;
    let head = match repo.head() {
        Ok(h) => Some(h.peel_to_commit()?),
        Err(e) if matches!(e.code(), ErrorCode::UnbornBranch | ErrorCode::NotFound) => None,
        Err(e) => return Err(e.into()),
    };
    let head_tree = head.as_ref().map(|c| c.tree()).transpose()?;

    let diff = worktree_changes(&repo, head_tree.as_ref())?;
    let workdir = repo.workdir();
    let (files, files_truncated) = read_files(&diff, limits, |d| carried(d, workdir))?;

    Ok(WorktreeDiff {
        head: head.map(|c| c.id().to_string()),
        files,
        files_truncated,
    })
}

/// The working tree against `head_tree`, staged or not, untracked files included and ignored ones left out,
/// renames paired: the one definition of "uncommitted" shared by [`worktree_diff`] and [`dirty_count`].
fn worktree_changes<'r>(
    repo: &'r Repository,
    head_tree: Option<&Tree<'r>>,
) -> Result<Diff<'r>, GitError> {
    let mut opts = DiffOptions::new();
    opts.context_lines(3)
        .include_untracked(true)
        .recurse_untracked_dirs(true)
        .show_untracked_content(true);
    let mut diff = repo.diff_tree_to_workdir_with_index(head_tree, Some(&mut opts))?;
    diff.find_similar(Some(DiffFindOptions::new().renames(true)))?;
    Ok(diff)
}

/// How many files `worktree_diff` lists for `repo`, without building their hunks and without the file limit, minus a
/// submodule that only has changes of its own inside ([`carried`]). A repository with no working tree has none.
pub(crate) fn dirty_count(repo: &Repository) -> Result<u32, GitError> {
    if repo.is_bare() {
        return Ok(0);
    }
    let head_tree = match repo.head() {
        Ok(h) => Some(h.peel_to_commit()?.tree()?),
        Err(e) if matches!(e.code(), ErrorCode::UnbornBranch | ErrorCode::NotFound) => None,
        Err(e) => return Err(e.into()),
    };
    let workdir = repo.workdir();
    let diff = worktree_changes(repo, head_tree.as_ref())?;
    let n = diff.deltas().filter(|d| carried(d, workdir)).count();
    Ok(u32::try_from(n).unwrap_or(u32::MAX))
}

/// Whether a change belongs to this repository's uncommitted work. A submodule whose folder is still at the commit
/// this repository records, with changes of its own inside (git's `-dirty`), is not: those changes are the submodule's
/// own uncommitted work, read and kept with the submodule's repository, which [`crate::discover`] finds (2026-11-14:
/// Organizar planned a `wip` for such a parent that apply could never write, so the copy never read as held). A
/// submodule that moved to another commit is a change of this repository, and counts.
fn carried(delta: &git2::DiffDelta<'_>, workdir: Option<&Path>) -> bool {
    let (old, new) = (delta.old_file(), delta.new_file());
    if old.mode() == FileMode::Commit && new.mode() == FileMode::Commit && old.id() == new.id() {
        return false;
    }
    // A file git calls modified whose bytes on disk are the committed blob: only its line-ending conversion
    // (`core.autocrlf`, `.gitattributes`) would change it, which is not work of the person. Organizar keeps a copy's
    // work as those bytes, so such a file has nothing to keep (2026-11-14, a submodule's `src-tauri/Cargo.toml`).
    if delta.status() == Delta::Modified
        && old.mode() == new.mode()
        && let (Some(workdir), Some(rel)) = (workdir, new.path())
        && let Ok(bytes) = std::fs::read(workdir.join(rel))
        && Oid::hash_object(ObjectType::Blob, &bytes).is_ok_and(|id| id == old.id())
    {
        return false;
    }
    true
}

/// A fingerprint of the uncommitted changes the snapshot counts, over the same diff: every change as its kind,
/// its old and new relative path and the git blob hash of the file's current content, sorted, then hashed. Nothing
/// in it depends on where the repository lives, so two copies hold the same changes exactly when it is equal.
/// `None` when there are no changes (or no working tree).
///
/// # Errors
/// Fails when a changed file or the HEAD's tree cannot be read, which the caller keeps as unknown.
pub fn dirty_hash(repo: &Repository) -> Result<Option<String>, GitError> {
    if repo.is_bare() {
        return Ok(None);
    }
    let Some(workdir) = repo.workdir() else {
        return Ok(None);
    };
    let head_tree = match repo.head() {
        Ok(h) => Some(h.peel_to_commit()?.tree()?),
        Err(e) if matches!(e.code(), ErrorCode::UnbornBranch | ErrorCode::NotFound) => None,
        Err(e) => return Err(e.into()),
    };
    let diff = worktree_changes(repo, head_tree.as_ref())?;
    if !diff.deltas().any(|d| carried(&d, Some(workdir))) {
        return Ok(None);
    }
    let mut lines = Vec::with_capacity(diff.deltas().len());
    for delta in diff.deltas().filter(|d| carried(d, Some(workdir))) {
        let old = path_str(delta.old_file().path()).unwrap_or_default();
        let new = path_str(delta.new_file().path()).unwrap_or_default();
        let content = if delta.status() == Delta::Deleted {
            String::from("-")
        } else if delta.new_file().mode() == FileMode::Commit {
            // A submodule: the commit its folder is at.
            delta.new_file().id().to_string()
        } else {
            let full = workdir.join(&new);
            if full.is_dir() {
                // An untracked folder git lists as one entry (a nested repository): it is its own indexed
                // repository, so only its presence is part of this one's changes.
                lines.push(format!("{:?}	{old}	{new}	folder", delta.status()));
                continue;
            }
            let bytes = if delta.new_file().mode() == FileMode::Link {
                std::fs::read_link(&full)
                    .map_err(|e| git2::Error::from_str(&e.to_string()))?
                    .to_string_lossy()
                    .into_owned()
                    .into_bytes()
            } else {
                std::fs::read(&full).map_err(|e| git2::Error::from_str(&e.to_string()))?
            };
            Oid::hash_object(ObjectType::Blob, &bytes)?.to_string()
        };
        lines.push(format!("{:?}	{old}	{new}	{content}", delta.status()));
    }
    lines.sort();
    let joined = lines.join(
        "
",
    );
    Ok(Some(
        Oid::hash_object(ObjectType::Blob, joined.as_bytes())?.to_string(),
    ))
}

/// Every file of `diff`, up to the limit, with its counts and hunks; the flag
/// says whether files were left out.
fn read_files(
    diff: &Diff<'_>,
    limits: DiffLimits,
    keep: impl Fn(&git2::DiffDelta<'_>) -> bool,
) -> Result<(Vec<FileDiff>, bool), GitError> {
    let kept: Vec<usize> = (0..diff.deltas().len())
        .filter(|&i| diff.get_delta(i).is_some_and(|d| keep(&d)))
        .collect();
    let total = kept.len();
    let mut files = Vec::with_capacity(total.min(limits.max_files));
    for &idx in kept.iter().take(limits.max_files) {
        let Some(delta) = diff.get_delta(idx) else {
            continue;
        };
        let change = change_kind(delta.status());
        let new_path = path_str(delta.new_file().path());
        let old_path = path_str(delta.old_file().path());
        let path = match change {
            FileChangeKind::Deleted => old_path.clone(),
            _ => new_path.clone(),
        }
        .unwrap_or_default();
        let old_path = matches!(change, FileChangeKind::Renamed | FileChangeKind::Copied)
            .then_some(old_path)
            .flatten();

        let mut file = FileDiff {
            path,
            old_path,
            change,
            additions: 0,
            deletions: 0,
            binary: delta.flags().is_binary(),
            truncated: false,
            hunks: Vec::new(),
        };
        if let Some(patch) = Patch::from_diff(diff, idx)? {
            let (_, adds, dels) = patch.line_stats()?;
            file.additions = adds;
            file.deletions = dels;
            file.binary |= patch.delta().flags().is_binary();
            if !file.binary {
                read_hunks(&patch, limits.max_lines_per_file, &mut file)?;
            }
        }
        files.push(file);
    }
    Ok((files, total > limits.max_files))
}

fn read_hunks(patch: &Patch<'_>, max_lines: usize, file: &mut FileDiff) -> Result<(), GitError> {
    let mut kept = 0usize;
    for h in 0..patch.num_hunks() {
        if kept == max_lines {
            file.truncated = true;
            break;
        }
        let (hunk, n) = patch.hunk(h)?;
        let mut out = DiffHunk {
            header: trim_eol(hunk.header()),
            lines: Vec::with_capacity(n.min(max_lines - kept)),
        };
        for l in 0..n {
            if kept == max_lines {
                file.truncated = true;
                break;
            }
            let line = patch.line_in_hunk(h, l)?;
            let kind = match line.origin() {
                '+' => DiffLineKind::Added,
                '-' => DiffLineKind::Removed,
                ' ' => DiffLineKind::Context,
                // '=', '>', '<': end-of-file newline markers, not content.
                _ => continue,
            };
            out.lines.push(DiffLine {
                kind,
                old_no: line.old_lineno(),
                new_no: line.new_lineno(),
                text: trim_eol(line.content()),
            });
            kept += 1;
        }
        file.hunks.push(out);
        if file.truncated {
            break;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Commits `steps` in order, each writing its files, in a fresh temporary repository; their ids.
    fn history(steps: &[&[(&str, &str)]]) -> (std::path::PathBuf, Vec<String>) {
        let dir = std::env::temp_dir().join(format!("sounding-git-range-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create folder");
        let repo = git2::Repository::init(&dir).expect("init");
        let sig = git2::Signature::now("test", "test@example.invalid").expect("signature");
        let mut ids: Vec<String> = Vec::new();
        for files in steps {
            let mut index = repo.index().expect("index");
            for (rel, text) in *files {
                std::fs::write(dir.join(rel), text).expect("write");
                index.add_path(Path::new(rel)).expect("add");
            }
            index.write().expect("write index");
            let tree = repo
                .find_tree(index.write_tree().expect("tree"))
                .expect("find tree");
            let parents: Vec<git2::Commit<'_>> = ids
                .last()
                .map(|id| {
                    repo.find_commit(Oid::from_str(id).expect("oid"))
                        .expect("parent")
                })
                .into_iter()
                .collect();
            let refs: Vec<&git2::Commit<'_>> = parents.iter().collect();
            let id = repo
                .commit(Some("HEAD"), &sig, &sig, "step", &tree, &refs)
                .expect("commit");
            ids.push(id.to_string());
        }
        (dir, ids)
    }

    #[test]
    fn a_range_spans_every_commit_after_the_base() {
        let (dir, ids) = history(&[
            &[("a.txt", "1\n")],
            &[("b.txt", "1\n")],
            &[("c.txt", "1\n")],
        ]);
        let one = commit_diff(&dir, &ids[2], DiffLimits::default()).expect("commit");
        assert_eq!(one.parent.as_deref(), Some(ids[1].as_str()));
        // the ten characters `sounding repo log` prints (BUG-204)
        let short = commit_diff(&dir, &ids[2][..10], DiffLimits::default()).expect("short id");
        assert_eq!(short.commit, ids[2]);
        assert!(commit_diff(&dir, "", DiffLimits::default()).is_err());
        assert_eq!(
            one.files
                .iter()
                .map(|f| f.path.as_str())
                .collect::<Vec<_>>(),
            ["c.txt"]
        );
        let range = range_diff(&dir, Some(&ids[0]), &ids[2], DiffLimits::default()).expect("range");
        assert_eq!(range.parent.as_deref(), Some(ids[0].as_str()));
        assert_eq!(
            range
                .files
                .iter()
                .map(|f| f.path.as_str())
                .collect::<Vec<_>>(),
            ["b.txt", "c.txt"]
        );
        assert!(
            range_diff(
                &dir,
                Some("0123456789012345678901234567890123456789"),
                &ids[2],
                DiffLimits::default()
            )
            .is_err()
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}
