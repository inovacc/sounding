//! The first step of a move (operator, 2026-11-15: «Paso 1 sería mover el repositorio per se de donde está a un lugar
//! temporal que la aplicación pueda ver y desde ahí hacer los análisis para ajustarlo y para importarlo mejor»): each
//! repository under a folder is carried whole, as the folder it is, into the intake area `<work>\intake`, at
//! `<work>\intake\<drive>\<path below the drive>`, where `<work>` is [`work_area`]. Its history, branches, stashes, submodules, uncommitted
//! work and what git ignores travel with it, because the folder travels, not what git knows of it. Across drives every
//! file is compared by size and content once copied, and only when all of them match is the source deleted, and only
//! with `delete`. On the same drive, with `delete`, the folder is renamed into the intake: nothing is copied, so
//! nothing can differ.
//!
//! Sounding's working folders live outside the destination, never inside it (operator, 2026-11-15: «no es sano tener
//! esas carpetas en la misma raíz de los repositorios … si mañana yo quiero destruir la carpeta repos, ahí me va a
//! llevar lógica de negocio, que no es aceptable»): the destination holds only `<org>\<repo>`, and deleting it deletes
//! repositories and nothing of Sounding's. The work area sits beside it on the same drive, so that a move into the
//! intake is a rename: `<parent of dest>\sounding\<name of dest>` (`D:\repos` → `D:\sounding\repos`), with `intake`
//! and `files` under it. A destination that is the root of a drive has no beside and is refused.
//!
//! Left out of a copy, as what a build makes again: folders named `node_modules` and `target`. A symbolic link is not
//! copied and keeps its repository in place. A file already in the intake with another content is never overwritten and
//! keeps its repository in place too. A second run copies only what is missing, checks everything again and deletes
//! then.

use std::fs;
use std::path::{Component, Path, PathBuf};

use serde::Serialize;

use crate::OrganizeError;

/// The folder beside the destination that holds Sounding's work areas, one per destination.
pub const AREA: &str = "sounding";
/// The folder under [`work_area`] that holds what has been carried and not yet imported.
pub const INTAKE: &str = "intake";
/// The folder under [`work_area`] that holds what is not a repository and was set aside, under English names.
pub const FILES: &str = "files";

/// Sounding's work area for `dest`, beside it and never inside it: `<parent of dest>\sounding\<name of dest>`
/// (`D:\repos` → `D:\sounding\repos`). `None` for a destination with no parent (the root of a drive).
#[must_use]
pub fn work_area(dest: &Path) -> Option<PathBuf> {
    let name = dest.file_name()?;
    Some(dest.parent()?.join(AREA).join(name))
}

/// `<work>\intake`; for a destination with no work area, a path under it nothing is ever carried to (intake refuses
/// such a destination first).
#[must_use]
pub fn intake_area(dest: &Path) -> PathBuf {
    work_area(dest).map_or_else(|| dest.join(AREA).join(INTAKE), |w| w.join(INTAKE))
}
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

/// Where `root` lands in the intake under `dest`: `<dest>\.sounding\intake\<drive>\<rest>` (`B:\lensr` →
/// `…\.sounding\intake\B\lensr`).
#[must_use]
pub fn staged_path(dest: &Path, root: &Path) -> PathBuf {
    let mut out = intake_area(dest);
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
    let Some(own) = work_area(dest) else {
        return Err(OrganizeError::Refused(format!(
            "{dest_s} es la raíz de una unidad: el área de trabajo de Sounding va al lado del destino, nunca dentro"
        )));
    };
    let own_s = own.to_string_lossy().into_owned();
    // a folder under the destination may be carried (the leftovers of an older layout, such as D:\repos\_sin-origin);
    // the destination itself, a folder that holds it and Sounding's own area may not
    if crate::release::under(&dest_s, &folder_s)
        || crate::release::under(&folder_s, &own_s)
        || crate::release::under(&own_s, &folder_s)
    {
        return Err(OrganizeError::Refused(format!(
            "{folder_s} contiene el destino {dest_s} o está en su área {own_s}"
        )));
    }
    let area = intake_area(dest);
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
        let taken = carry(root, &staged_path(dest, root), delete);
        if !root.exists() {
            tidy_after(root, folder);
        }
        repos.push(taken);
    }
    // a leftover folder of an older layout under the destination, emptied, goes too: the layout keeps none
    if crate::release::under(&folder_s, &dest_s) && is_empty(folder) {
        let _ = fs::remove_dir(folder);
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
    // A `.git` that is a file names a gitdir somewhere else (a submodule's checkout, a linked worktree): the folder
    // alone is not the repository, and a copy whose relative gitdir points nowhere cannot be read (BUG-153)
    let dot_git = root.join(".git");
    if fs::symlink_metadata(&dot_git).is_ok_and(|m| m.is_file()) {
        let names = fs::read_to_string(&dot_git).unwrap_or_default();
        t.why.push(format!(
            "su .git es un archivo ({}): es el checkout de un submódulo o un worktree y su historia está en otro sitio; no se lleva",
            names.trim()
        ));
        return t;
    }
    // Beside the copy, the source it came from: a copy made from this same source is brought up to date from it when
    // the source changed after it was copied; anything else already in the intake is never written over.
    let marker = marker_of(staged);
    let fresh = !staged.exists() || fs::read_dir(staged).is_ok_and(|mut d| d.next().is_none());
    if fresh
        && let Some(dir) = marker.parent()
        && let Err(e) = fs::create_dir_all(dir).and_then(|()| fs::write(&marker, &t.root))
    {
        t.why.push(format!("no se pudo marcar la copia: {e}"));
        return t;
    }
    let ours = fs::read_to_string(&marker).is_ok_and(|s| s == t.root);
    // On the same drive a move is a rename: the folder itself goes, every byte as it was, and nothing is left behind.
    let mut note = None;
    if delete && !staged.exists() && same_drive(root, staged) {
        if let Some(parent) = staged.parent()
            && let Err(e) = fs::create_dir_all(parent)
        {
            t.why
                .push(format!("no se pudo crear {}: {e}", parent.display()));
            return t;
        }
        match fs::rename(root, staged) {
            Ok(()) => {
                (t.files, t.bytes) = tally(staged);
                t.outcome = Carried::Moved;
                return t;
            }
            // a rename the system refuses (a file held open, for one) falls back to the copy below
            Err(e) => note = Some(format!("no se pudo renombrar y se copió: {e}")),
        }
    }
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
        t.why.extend(note);
        return t;
    }
    t.outcome = Carried::Copied;
    if delete {
        match crate::keep::remove_tree(root) {
            Ok(()) => t.outcome = Carried::Moved,
            Err(e) => t.why.push(format!("no se pudo borrar el origen: {e}")),
        }
    }
    t.why.extend(note);
    t
}

/// Whether two paths are on the same drive, so that one can be renamed into the other.
fn same_drive(a: &Path, b: &Path) -> bool {
    let drive = |p: &Path| match p.components().next() {
        Some(Component::Prefix(x)) => Some(x.as_os_str().to_string_lossy().to_lowercase()),
        _ => None,
    };
    drive(a).is_some() && drive(a) == drive(b)
}

/// The files below `dir` and their bytes, symbolic links not followed.
fn tally(dir: &Path) -> (u64, u64) {
    let (mut files, mut bytes) = (0, 0);
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(entries) = fs::read_dir(&d) else {
            continue;
        };
        for e in entries.flatten() {
            let Ok(md) = fs::symlink_metadata(e.path()) else {
                continue;
            };
            if md.is_dir() {
                stack.push(e.path());
            } else if md.is_file() {
                files += 1;
                bytes += md.len();
            }
        }
    }
    (files, bytes)
}

fn is_empty(dir: &Path) -> bool {
    fs::read_dir(dir).is_ok_and(|mut d| d.next().is_none())
}

/// After the repository folder `root` is gone (moved into the intake or deleted): the note beside it naming its
/// source, when it was an intake copy, and every folder above it it left empty, up to `stop`, which stays.
pub(crate) fn tidy_after(root: &Path, stop: &Path) {
    let marker = marker_of(root);
    if marker.is_file() {
        let _ = fs::remove_file(&marker);
    }
    let stop_s = stop.to_string_lossy();
    let mut dir = root.parent();
    while let Some(d) = dir {
        let d_s = d.to_string_lossy();
        if !crate::release::under(&d_s, &stop_s)
            || crate::release::same(&d_s, &stop_s)
            || !is_empty(d)
        {
            break;
        }
        if fs::remove_dir(d).is_err() {
            break;
        }
        dir = d.parent();
    }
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
        assert_eq!(p, PathBuf::from(r"D:\sounding\repos\intake\B\lensr\x"));
    }

    #[test]
    fn the_work_area_is_beside_the_destination_never_inside_it() {
        let d = Path::new(r"D:\repos");
        let w = work_area(d).expect("work area");
        assert_eq!(w, PathBuf::from(r"D:\sounding\repos"));
        assert!(
            !w.starts_with(d),
            "deleting the destination deletes nothing of Sounding's"
        );
        assert!(!intake_area(d).starts_with(d));
        assert_eq!(
            work_area(Path::new(r"D:\")),
            None,
            "a drive root has no beside"
        );
    }
}
