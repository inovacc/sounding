//! Where a new repository may be written: never through a link out of the destination, never inside another Git tree
//! (BUG-111, BUG-112; waves decision 6). One check, read by [`crate::plan`] (the item becomes `conflicto`) and by
//! [`crate::apply`] (the item is not created), so both agree. It only reads the disk.

use std::fs;
use std::path::Path;

/// The nearest folder at or above `folder` that is a Git tree: it holds a `.git` (a repository or a worktree), or it
/// is a bare repository (`HEAD`, `objects`, `refs`), whether indexed or not. `None` for an empty `folder`.
#[must_use]
pub fn git_tree_holding(folder: &str) -> Option<String> {
    if folder.is_empty() {
        return None;
    }
    Path::new(folder)
        .ancestors()
        .find(|a| holds_git_tree(a))
        .map(|a| a.to_string_lossy().into_owned())
}

/// `folder` itself holds a Git tree: a `.git` entry, or the layout of a bare repository.
#[must_use]
pub fn holds_git_tree(folder: &Path) -> bool {
    folder.join(".git").exists()
        || (folder.join("HEAD").is_file()
            && folder.join("objects").is_dir()
            && folder.join("refs").is_dir())
}

/// A junction (a Windows reparse point) or a symbolic link.
#[cfg(windows)]
fn is_link(path: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    fs::symlink_metadata(path).is_ok_and(|m| {
        m.file_type().is_symlink() || m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    })
}

#[cfg(not(windows))]
fn is_link(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink())
}

/// The first reason Sounding must not write a repository at `target` under `root`, or `None`.
///
/// Walks from `root` toward `target`, one folder at a time, over the existing folders strictly below `root` and above
/// `target`: each must be neither a link or junction nor a Git tree. `root` itself is the person's choice and is not
/// checked. `target` is checked only for being a link, and only when `creates` (an existing target holding its own
/// repository is an update, and its own `.git` is not a reason). A `target` not under `root` has nothing to check.
#[must_use]
pub fn refusal(root: &Path, target: &Path, creates: bool) -> Option<String> {
    let rel = target.strip_prefix(root).ok()?;
    let steps: Vec<_> = rel.components().collect();
    let mut at = root.to_path_buf();
    for (i, step) in steps.iter().enumerate() {
        at.push(step.as_os_str());
        let last = i + 1 == steps.len();
        if !at.exists() && !is_link(&at) {
            // nothing below a missing folder exists either
            return None;
        }
        if is_link(&at) {
            if last && !creates {
                return None;
            }
            return Some(format!(
                "{} es un enlace o una unión a otra carpeta: Sounding no escribe fuera del destino",
                at.display()
            ));
        }
        if !last && holds_git_tree(&at) {
            let what = if at.join(".git").exists() {
                ".git"
            } else {
                "repositorio bare"
            };
            return Some(format!(
                "{} es un repositorio ({what}): Sounding no crea repositorios dentro de otro",
                at.display()
            ));
        }
    }
    None
}
