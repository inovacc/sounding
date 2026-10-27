//! The changes one commit introduced, read from the object database only, and
//! the working tree's uncommitted changes against HEAD. Both only read: the
//! index is never refreshed or written.

use std::path::Path;

use domain::{
    CommitDiff, DiffHunk, DiffLine, DiffLineKind, FileChangeKind, FileDiff, WorktreeDiff,
};
use git2::{Delta, Diff, DiffFindOptions, DiffOptions, ErrorCode, Oid, Patch};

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

/// Diff of `commit` against its first parent (the empty tree for a root
/// commit), with renames detected.
///
/// # Errors
/// Fails when `path` is not a repository, `commit` is not a valid id, or an
/// object cannot be read.
pub fn commit_diff(path: &Path, commit: &str, limits: DiffLimits) -> Result<CommitDiff, GitError> {
    let repo = open(path)?;
    let c = repo.find_commit(Oid::from_str(commit)?)?;
    let parent = c.parents().next();
    let new_tree = c.tree()?;
    let old_tree = parent.as_ref().map(|p| p.tree()).transpose()?;

    let mut opts = DiffOptions::new();
    opts.context_lines(3);
    let mut diff = repo.diff_tree_to_tree(old_tree.as_ref(), Some(&new_tree), Some(&mut opts))?;
    diff.find_similar(Some(DiffFindOptions::new().renames(true)))?;
    let (files, files_truncated) = read_files(&diff, limits)?;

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

    let mut opts = DiffOptions::new();
    opts.context_lines(3)
        .include_untracked(true)
        .recurse_untracked_dirs(true)
        .show_untracked_content(true);
    let mut diff = repo.diff_tree_to_workdir_with_index(head_tree.as_ref(), Some(&mut opts))?;
    diff.find_similar(Some(DiffFindOptions::new().renames(true)))?;
    let (files, files_truncated) = read_files(&diff, limits)?;

    Ok(WorktreeDiff {
        head: head.map(|c| c.id().to_string()),
        files,
        files_truncated,
    })
}

/// Every file of `diff`, up to the limit, with its counts and hunks; the flag
/// says whether files were left out.
fn read_files(diff: &Diff<'_>, limits: DiffLimits) -> Result<(Vec<FileDiff>, bool), GitError> {
    let total = diff.deltas().len();
    let mut files = Vec::with_capacity(total.min(limits.max_files));
    for idx in 0..total.min(limits.max_files) {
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
