//! The first step of a move (operator, 2026-11-15: «Paso 1 sería mover el repositorio per se de donde está a un lugar
//! temporal que la aplicación pueda ver y desde ahí hacer los análisis para ajustarlo y para importarlo mejor»): each
//! repository under a folder is carried whole, as the folder it is, into the intake area `<dest>\_entrada`, at
//! `<dest>\_entrada\<drive>\<path below the drive>`. Its history, branches, stashes, submodules, uncommitted work and
//! what git ignores travel with it, because the folder travels, not what git knows of it. Every file is compared by
//! size and content once copied; only when all of them match is the source deleted, and only with `delete`.
//!
//! Left out, as what a build makes again: folders named `node_modules` and `target`. A symbolic link is not copied and
//! keeps its repository in place. A file already in the intake with another content is never overwritten and keeps
//! its repository in place too. A second run copies only what is missing, checks everything again and deletes then.

use std::fs;
use std::path::{Component, Path, PathBuf};

use serde::Serialize;

use crate::OrganizeError;

/// The folder under the destination that holds what has been carried and not yet imported.
pub const INTAKE: &str = "_entrada";
/// Folders a build or a package manager makes again: not carried.
const REGENERATED: [&str; 2] = ["node_modules", "target"];
/// Paths named in one reason before it says how many more there are.
const SAMPLE: usize = 5;

/// What happened to one repository.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Carried {
    /// Every file is in the intake and matches, and the source was deleted.
    #[serde(rename = "en la entrada")]
    Moved,
    /// Every file is in the intake and matches; the source is still there (no `delete`).
    #[serde(rename = "copiado")]
    Copied,
    /// Something could not be carried or does not match: the source stays, named with what.
    #[serde(rename = "se queda")]
    Kept,
}

impl Carried {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Carried::Moved => "en la entrada",
            Carried::Copied => "copiado",
            Carried::Kept => "se queda",
        }
    }
}

/// One repository carried.
#[derive(Debug, Clone, Serialize)]
pub struct Taken {
    pub root: String,
    pub staged: String,
    pub outcome: Carried,
    pub files: u64,
    pub bytes: u64,
    /// What kept it in place, or what was left out on purpose.
    pub why: Vec<String>,
}

/// The answer for one folder.
#[derive(Debug, Clone, Serialize)]
pub struct Intake {
    pub folder: String,
    pub intake: String,
    pub repos: Vec<Taken>,
}

/// Where `root` lands in the intake under `dest`: `<dest>\_entrada\<drive>\<rest>` (`B:\lensr` → `…\_entrada\B\lensr`).
#[must_use]
pub fn staged_path(dest: &Path, root: &Path) -> PathBuf {
    let mut out = dest.join(INTAKE);
    for c in root.components() {
        match c {
            Component::Prefix(p) => {
                let s = p.as_os_str().to_string_lossy();
                out.push(s.trim_start_matches(r"\\?\").trim_end_matches(':'));
            }
            Component::Normal(n) => out.push(n),
            _ => {}
        }
    }
    out
}

/// Carries every repository under `folder` (the outermost ones; a nested one travels inside its parent) into the
/// intake under `dest`. `roots` are the repositories found on disk under `folder`. With `delete`, a source whose every
/// file is in the intake and matches is deleted.
///
/// # Errors
/// Fails when `folder` and `dest` overlap, or the intake cannot be made.
pub fn intake(
    folder: &Path,
    dest: &Path,
    roots: &[PathBuf],
    delete: bool,
) -> Result<Intake, OrganizeError> {
    let folder_s = folder.to_string_lossy().into_owned();
    let dest_s = dest.to_string_lossy().into_owned();
    if crate::release::under(&folder_s, &dest_s) || crate::release::under(&dest_s, &folder_s) {
        return Err(OrganizeError::Refused(format!(
            "{folder_s} y el destino {dest_s} se solapan"
        )));
    }
    let area = dest.join(INTAKE);
    fs::create_dir_all(&area)?;
    let mut outer: Vec<&PathBuf> = roots
        .iter()
        .filter(|r| {
            !roots.iter().any(|o| {
                o != *r && crate::release::under(&r.to_string_lossy(), &o.to_string_lossy())
            })
        })
        .collect();
    outer.sort();
    let mut repos = Vec::new();
    for root in outer {
        repos.push(carry(root, &staged_path(dest, root), delete));
    }
    Ok(Intake {
        folder: folder_s,
        intake: area.to_string_lossy().into_owned(),
        repos,
    })
}

/// Copies `root` into `staged`, checks every file and, with `delete`, removes `root`.
fn carry(root: &Path, staged: &Path, delete: bool) -> Taken {
    let mut t = Taken {
        root: root.to_string_lossy().into_owned(),
        staged: staged.to_string_lossy().into_owned(),
        outcome: Carried::Kept,
        files: 0,
        bytes: 0,
        why: Vec::new(),
    };
    // Beside the copy, the source it came from: a copy made from this same source is brought up to date from it when
    // the source changed after it was copied; anything else already in the intake is never written over.
    let marker = marker_of(staged);
    let fresh = !staged.exists() || fs::read_dir(staged).is_ok_and(|mut d| d.next().is_none());
    if fresh {
        if let Some(dir) = marker.parent()
            && let Err(e) = fs::create_dir_all(dir).and_then(|()| fs::write(&marker, &t.root))
        {
            t.why.push(format!("no se pudo marcar la copia: {e}"));
            return t;
        }
    }
    let ours = fs::read_to_string(&marker).is_ok_and(|s| s == t.root);
    let mut links = Vec::new();
    let mut clash = Vec::new();
    let mut failed = Vec::new();
    let mut files: Vec<PathBuf> = Vec::new();
    let mut stack = vec![PathBuf::new()];
    while let Some(rel) = stack.pop() {
        let dir = root.join(&rel);
        if let Err(e) = fs::create_dir_all(staged.join(&rel)) {
            failed.push(format!("{}: {e}", rel.display()));
            continue;
        }
        let entries = match fs::read_dir(&dir) {
            Ok(e) => e,
            Err(e) => {
                failed.push(format!("{}: {e}", dir.display()));
                continue;
            }
        };
        for e in entries.flatten() {
            let name = e.file_name();
            let child = rel.join(&name);
            let Ok(md) = fs::symlink_metadata(e.path()) else {
                failed.push(child.display().to_string());
                continue;
            };
            if md.file_type().is_symlink() {
                links.push(child.display().to_string());
            } else if md.is_dir() {
                if REGENERATED.iter().any(|r| name.eq_ignore_ascii_case(r)) {
                    continue;
                }
                stack.push(child);
            } else {
                files.push(child);
            }
        }
    }
    for rel in &files {
        let (from, to) = (root.join(rel), staged.join(rel));
        if to.exists() {
            if same_content(&from, &to) {
                continue;
            }
            if !ours {
                clash.push(rel.display().to_string());
                continue;
            }
            // the source changed after this copy was made from it: the copy takes the source's content
            if let Err(e) = writable(&to) {
                failed.push(format!("{}: {e}", rel.display()));
                continue;
            }
        }
        if let Err(e) = fs::copy(&from, &to) {
            failed.push(format!("{}: {e}", rel.display()));
        }
    }
    // checked again after every copy: what is deleted is only what is in the intake, byte for byte
    let mut differ = Vec::new();
    for rel in &files {
        let (from, to) = (root.join(rel), staged.join(rel));
        if same_content(&from, &to) {
            t.files += 1;
            t.bytes += fs::metadata(&from).map_or(0, |m| m.len());
        } else if !clash.iter().any(|c| c == &rel.display().to_string()) {
            differ.push(rel.display().to_string());
        }
    }
    let mut push = |what: &str, list: &[String]| {
        if !list.is_empty() {
            t.why.push(format!("{what}: {}", sample(list)));
        }
    };
    push("enlaces simbólicos que no se copian", &links);
    push("ya en la entrada con otro contenido", &clash);
    push("no se pudieron copiar", &failed);
    push("no coinciden tras copiarlos", &differ);
    if !t.why.is_empty() {
        return t;
    }
    t.outcome = Carried::Copied;
    if delete {
        match crate::keep::remove_tree(root) {
            Ok(()) => t.outcome = Carried::Moved,
            Err(e) => t.why.push(format!("no se pudo borrar el origen: {e}")),
        }
    }
    t
}

/// The file beside a copy that names the source it was made from: `<staged>.sounding-intake`.
fn marker_of(staged: &Path) -> PathBuf {
    let name = staged
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    staged.with_file_name(format!("{name}.sounding-intake"))
}

/// Clears the read-only attribute git sets on its objects, so the file can be written over.
fn writable(path: &Path) -> std::io::Result<()> {
    let mut perm = fs::metadata(path)?.permissions();
    if perm.readonly() {
        #[allow(
            clippy::permissions_set_readonly_false,
            reason = "on Windows this clears the read-only attribute git sets on its objects"
        )]
        perm.set_readonly(false);
        fs::set_permissions(path, perm)?;
    }
    Ok(())
}

/// Whether two files have the same size and the same content.
fn same_content(a: &Path, b: &Path) -> bool {
    let (Ok(ma), Ok(mb)) = (fs::metadata(a), fs::metadata(b)) else {
        return false;
    };
    if ma.len() != mb.len() {
        return false;
    }
    match (
        git2::Oid::hash_file(git2::ObjectType::Blob, a),
        git2::Oid::hash_file(git2::ObjectType::Blob, b),
    ) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

fn sample(names: &[String]) -> String {
    let mut s = names
        .iter()
        .take(SAMPLE)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    if names.len() > SAMPLE {
        s.push_str(&format!(" y {} más", names.len() - SAMPLE));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_root_lands_under_its_drive_letter() {
        let p = staged_path(Path::new(r"D:\repos"), Path::new(r"B:\lensr\x"));
        assert_eq!(p, PathBuf::from(r"D:\repos\_entrada\B\lensr\x"));
    }
}
