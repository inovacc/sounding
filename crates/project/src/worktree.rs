//! Feature worktrees (operator, 2026-11-14: *"cuando yo quiero crear una feature, él crea el worktree, él se encarga de
//! todo eso"*). A feature is a branch `feat/<name>` from the repository's base branch, checked out in its own folder
//! `<worktrees>\<repo>-<name>`; `done` removes the folder once nothing in it would be lost and deletes the branch once
//! the base holds it. Written with libgit2, as Organizar writes; the shared git crate has no checkout yet.

use std::path::{Path, PathBuf};

use git2::{BranchType, Repository, StatusOptions, WorktreeAddOptions};
use serde::Serialize;

use crate::ProjectError;

/// The folder every worktree goes in: `<home>\worktrees` (operator, 2026-11-13), never beside the home.
#[must_use]
pub fn worktrees_root(home: &Path) -> PathBuf {
    home.join("worktrees")
}

/// How many worktrees a repository may have open at once (operator, 2026-11-19: a worktree exists only while its
/// feature is worked on; a hundred at once was called unacceptable). [`start`] refuses beyond it.
pub const MAX_OPEN: usize = 3;

/// The main repository of `path`: the repository itself, or for a linked worktree the one it belongs to.
///
/// # Errors
/// Fails when `path` is in no repository.
pub fn main_repository(path: &Path) -> Result<Repository, ProjectError> {
    let repo = Repository::discover(path)?;
    if repo.is_worktree() {
        let common = repo.commondir().to_path_buf();
        let top = common.parent().unwrap_or(&common).to_path_buf();
        return Ok(Repository::open(top)?);
    }
    Ok(repo)
}

/// How [`base_choice`] found the base.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum BaseSource {
    /// What `origin/HEAD` names.
    OriginHead,
    /// The local branch `main`.
    Main,
    /// The local branch `master`.
    Master,
    /// The branch the main checkout is on: the repository has no trunk the janitor can recognise.
    CheckedOut,
    /// Nothing found: `main` by default.
    Default,
}

impl BaseSource {
    /// Whether the base is a trunk (`origin/HEAD`, `main` or `master`), not a guess.
    #[must_use]
    pub fn is_trunk(self) -> bool {
        matches!(self, Self::OriginHead | Self::Main | Self::Master)
    }
}

/// The branch new work starts from and how it was chosen: what `origin/HEAD` names when it has a local branch, else
/// the local branch `main`, else the local branch `master`, else the branch the main checkout is on, else `main`.
#[must_use]
pub fn base_choice(repo: &Repository) -> (String, BaseSource) {
    if let Ok(r) = repo.find_reference("refs/remotes/origin/HEAD")
        && let Some(t) = r.symbolic_target()
        && let Some(name) = t.strip_prefix("refs/remotes/origin/")
        && repo.find_branch(name, BranchType::Local).is_ok()
    {
        return (name.to_owned(), BaseSource::OriginHead);
    }
    for (name, source) in [("main", BaseSource::Main), ("master", BaseSource::Master)] {
        if repo.find_branch(name, BranchType::Local).is_ok() {
            return (name.to_owned(), source);
        }
    }
    if let Ok(h) = repo.head()
        && h.is_branch()
        && let Some(n) = h.shorthand()
    {
        return (n.to_owned(), BaseSource::CheckedOut);
    }
    ("main".to_owned(), BaseSource::Default)
}

/// The branch new work starts from; see [`base_choice`]. Standing on a feature branch without `origin/HEAD`, `main`
/// or `master` is the only way that branch becomes the base.
#[must_use]
pub fn base_branch(repo: &Repository) -> String {
    base_choice(repo).0
}

fn repo_name(repo: &Repository) -> String {
    repo.workdir()
        .and_then(|w| w.file_name())
        .map_or_else(|| "repo".to_owned(), |n| n.to_string_lossy().into_owned())
}

/// A feature worktree that [`start`] made or [`list`] found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Feature {
    /// The worktree's name in git (`.git\worktrees\<name>`).
    pub name: String,
    pub path: PathBuf,
    pub branch: Option<String>,
    /// The folder no longer exists: git still lists it until it is pruned.
    pub missing: bool,
    /// Files changed and not committed, untracked included; `None` when the folder could not be read.
    pub dirty: Option<usize>,
    /// The base branch already holds the branch's tip.
    pub merged: bool,
    /// Commits on the branch the base lacks.
    pub ahead: usize,
    /// The branch's remote branch holds its tip: the work is on the remote.
    pub pushed: bool,
    /// The branch names a remote branch that no longer exists (deleted there, as after a merged pull request).
    pub gone: bool,
}

/// Whether `name` addresses this worktree by its git id, its folder, or the suffix used to create the feature.
#[must_use]
pub fn matches_name(feature: &Feature, name: &str) -> bool {
    feature.name == name
        || feature.path.file_name().is_some_and(|n| n.to_string_lossy() == name)
        || feature.name.ends_with(&format!("_{name}"))
        || feature.name.ends_with(&format!("-{name}"))
}

impl Feature {
    /// The feature is delivered and its folder has no reason to stay: nothing uncommitted, and the remote holds the
    /// branch, or the base holds it and its remote branch is gone. A worktree just started (on the base, never
    /// pushed) is not finished.
    #[must_use]
    pub fn finished(&self) -> bool {
        !self.missing
            && self.dirty == Some(0)
            && self.branch.is_some()
            && (self.pushed || (self.merged && self.gone))
    }

    /// `sin carpeta`, `terminado` or `abierto`.
    #[must_use]
    pub fn state(&self) -> &'static str {
        if self.missing {
            "sin carpeta"
        } else if self.finished() {
            "terminado"
        } else {
            "abierto"
        }
    }
}

/// The organization of `repo`: the folder its checkout is in (`<home>\<org>\<repo>`).
fn org_name(repo: &Repository) -> String {
    repo.workdir()
        .and_then(Path::parent)
        .and_then(Path::file_name)
        .map_or_else(|| "org".to_owned(), |n| n.to_string_lossy().into_owned())
}

/// Why `repo` may not get another worktree now, when it may not: it has worktrees that are finished or have no
/// folder (they go first), or [`MAX_OPEN`] are open already.
fn refusal(repo: &Repository, existing: &[Feature]) -> Option<String> {
    // a finished worktree that `janitor::finish` itself keeps (locked, not this repository's, ignored work inside)
    // cannot be taken away by the session asking, so it does not close the repository to it
    let removable = |f: &Feature| {
        repo.find_worktree(&f.name)
            .and_then(|w| w.is_locked())
            .is_ok_and(|s| matches!(s, git2::WorktreeLockStatus::Unlocked))
            && foreign_checkout(repo, f).is_none()
            && keep_reason(f).is_none()
    };
    let over: Vec<&Feature> = existing
        .iter()
        .filter(|f| f.missing || (f.finished() && removable(f)))
        .collect();
    if !over.is_empty() {
        return Some(format!(
            "este repositorio tiene {} worktrees terminados o sin carpeta ({}): quítalos antes de abrir otro con «sounding worktrees --finish»",
            over.len(),
            over.iter()
                .map(|f| f.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    (existing.len() >= MAX_OPEN).then(|| {
        format!(
            "este repositorio ya tiene {} worktrees abiertos ({}) y el máximo es {MAX_OPEN}: entrega uno (commit, push, «sounding feature <nombre> --done») antes de abrir otro",
            existing.len(),
            existing
                .iter()
                .map(|f| f.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        )
    })
}

/// Makes branch `feat/<name>` from `from` (or the base branch) and checks it out in `<root>\<org>_<repo>_<name>`.
/// Refused while the repository has a finished worktree, a worktree record with no folder, or [`MAX_OPEN`] open.
///
/// # Errors
/// Fails when the name is not valid, the rule refuses it, the branch or the folder already exists, or git fails.
pub fn start(
    repo: &Repository,
    name: &str,
    from: Option<&str>,
    root: &Path,
) -> Result<Feature, ProjectError> {
    start_kind(repo, name, "feat", from, root)
}

/// The kinds of branch Sounding makes: the conventional-commit types, each the prefix of its branches.
pub const KINDS: [&str; 7] = ["feat", "fix", "chore", "docs", "refactor", "test", "perf"];

/// What Sounding answers when asked whether a branch may be made: what it would make, and why not when it may not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Verdict {
    pub branch: String,
    pub worktree: String,
    pub folder: PathBuf,
    pub base: String,
    /// Why the branch may not be made now; `None` when it may.
    pub refusal: Option<String>,
}

/// Whether branch `<kind>/<name>` may be made in `repo` now, and what would be made. Nothing is changed.
///
/// # Errors
/// Fails when the name or the kind is not valid, or the repository cannot be read.
pub fn consult(
    repo: &Repository,
    name: &str,
    kind: &str,
    from: Option<&str>,
    root: &Path,
) -> Result<Verdict, ProjectError> {
    if !crate::valid_name(name) {
        return Err(ProjectError::BadName(name.to_owned()));
    }
    if !KINDS.contains(&kind) {
        return Err(ProjectError::BadName(format!(
            "{kind} (el tipo es uno de: {})",
            KINDS.join(", ")
        )));
    }
    let base = from.map_or_else(|| base_branch(repo), str::to_owned);
    let branch = format!("{kind}/{name}");
    let worktree = format!("{}_{}_{name}", org_name(repo), repo_name(repo));
    let folder = root.join(&worktree);
    let refusal = if let Some(why) = refusal(repo, &list(repo)?) {
        Some(why)
    } else if repo.find_branch(&branch, BranchType::Local).is_ok() {
        Some(format!(
            "la rama {branch} ya existe en este repositorio: sigue en ella o elige otro nombre"
        ))
    } else if repo
        .find_branch(&format!("origin/{branch}"), BranchType::Remote)
        .is_ok()
    {
        Some(format!(
            "la rama {branch} ya existe en el remoto: sigue en ella o elige otro nombre"
        ))
    } else if folder.exists() {
        Some(format!("la carpeta {} ya existe", folder.display()))
    } else if repo.revparse_single(&base).is_err() {
        Some(format!("la base {base} no existe en este repositorio"))
    } else {
        None
    };
    Ok(Verdict {
        branch,
        worktree,
        folder,
        base,
        refusal,
    })
}

/// [`start`] for a branch of `kind` (one of [`KINDS`]): branch `<kind>/<name>`.
///
/// # Errors
/// As [`start`]; also when [`consult`] refuses the branch.
pub fn start_kind(
    repo: &Repository,
    name: &str,
    kind: &str,
    from: Option<&str>,
    root: &Path,
) -> Result<Feature, ProjectError> {
    let v = consult(repo, name, kind, from, root)?;
    if let Some(why) = v.refusal {
        return Err(ProjectError::WorktreeRule(why));
    }
    let (base, branch_name, wt_name, dir) = (v.base, v.branch, v.worktree, v.folder);
    std::fs::create_dir_all(root).map_err(|source| ProjectError::Io {
        path: root.to_path_buf(),
        source,
    })?;
    let tip = repo.revparse_single(&base)?.peel_to_commit()?;
    let branch = repo.branch(&branch_name, &tip, false)?;
    let mut opts = WorktreeAddOptions::new();
    opts.reference(Some(branch.get()));
    if let Err(e) = repo.worktree(&wt_name, &dir, Some(&opts)) {
        // leave nothing half made: the branch was made just now and holds nothing new
        if let Ok(mut b) = repo.find_branch(&branch_name, BranchType::Local) {
            let _ = b.delete();
        }
        return Err(e.into());
    }
    Ok(Feature {
        name: wt_name,
        path: dir,
        branch: Some(branch_name),
        missing: false,
        dirty: Some(0),
        merged: true,
        ahead: 0,
        pushed: false,
        gone: false,
    })
}

/// Uncommitted files of the checkout at `dir`, untracked included and ignored left out.
fn dirty_files(dir: &Path) -> Option<usize> {
    let r = Repository::open(dir).ok()?;
    Some(dirty_count(&r)? + submodule_work(&r)?)
}

/// Work inside the submodules of `r` that the parent's own count leaves out: each submodule's uncommitted paths (its
/// own submodules included), plus one for a submodule checked out at a commit the parent has not recorded. `None`
/// when a checked-out submodule cannot be read: the caller then keeps the folder.
fn submodule_work(r: &Repository) -> Option<usize> {
    let mut n = 0;
    for s in r.submodules().ok()? {
        if s.workdir_id().is_none() {
            continue; // not checked out: nothing of it is in the folder
        }
        let sub = s.open().ok()?;
        n += dirty_count(&sub)? + submodule_work(&sub)?;
        if s.workdir_id() != s.index_id() {
            n += 1;
        }
    }
    Some(n)
}

/// Uncommitted paths of the checkout of `r`: modified, staged, untracked and conflicted; ignored files do not count.
pub(crate) fn dirty_count(r: &Repository) -> Option<usize> {
    let mut o = StatusOptions::new();
    o.include_untracked(true)
        .recurse_untracked_dirs(true)
        .include_ignored(false)
        .exclude_submodules(true);
    Some(r.statuses(Some(&mut o)).ok()?.len())
}

/// Ignored folders a build or a package manager makes again: removing them loses nothing.
const REGENERABLE: [&str; 9] = [
    "target",
    "node_modules",
    "__pycache__",
    ".venv",
    "venv",
    ".gradle",
    ".next",
    ".turbo",
    ".pytest_cache",
];

/// Build outputs specific to Sounding that are ignored but recreated from tracked sources.
const SOUNDING_BUILD_OUTPUTS: [&str; 3] = [
    "crates/app/gen",
    "ui/dist",
    "ui/tsconfig.tsbuildinfo",
];

fn known_ignored_output(path: &str) -> bool {
    let path = path.trim_end_matches('/').replace('\\', "/");
    path == ".scripts"
        || SOUNDING_BUILD_OUTPUTS.contains(&path.as_str())
        || path.split('/').any(|component| REGENERABLE.contains(&component))
}

fn ignored_paths(dir: &Path) -> Option<Vec<String>> {
    let r = Repository::open(dir).ok()?;
    let mut o = StatusOptions::new();
    o.include_untracked(false)
        .include_ignored(true)
        .recurse_ignored_dirs(false)
        .exclude_submodules(true);
    let st = r.statuses(Some(&mut o)).ok()?;
    Some(
        st.iter()
            .filter(|e| e.status().contains(git2::Status::IGNORED))
            .filter_map(|e| e.path().map(str::to_owned))
            .collect(),
    )
}

/// The files and folders in `dir` that git ignores and no build makes again (a `.env`, local data): uncommitted work
/// that the uncommitted count does not see. Ignored folders are listed whole, not walked.
fn ignored_work(dir: &Path) -> Option<Vec<String>> {
    ignored_paths(dir).map(|paths| {
        paths
            .into_iter()
            .filter(|path| !known_ignored_output(path))
            .collect()
    })
}

/// Moves this worktree's ignored analytics into the main repository, then removes only known, ignored build outputs.
/// The destination is unique per git worktree; a collision or a link is kept for a person to resolve.
fn preserve_analytics_and_clean_build_outputs(
    repo: &Repository,
    f: &Feature,
) -> Result<(), ProjectError> {
    let checkout = Repository::open(&f.path).map_err(|_| {
        ProjectError::WorktreeKept(format!(
            "no se pudo leer {}: el worktree se queda",
            f.path.display()
        ))
    })?;

    let scripts = f.path.join(".scripts");
    if std::fs::symlink_metadata(&scripts).is_ok() {
        if !checkout
            .status_should_ignore(Path::new(".scripts"))
            .unwrap_or(false)
            || !is_real_dir(&scripts)
        {
            return Err(ProjectError::WorktreeKept(format!(
                "{} no es una carpeta de analítica ignorada segura; el worktree se queda",
                scripts.display()
            )));
        }
        let root = repo.workdir().ok_or_else(|| {
            ProjectError::WorktreeKept("el repositorio principal no tiene carpeta; el worktree se queda".to_owned())
        })?;
        let scripts_root = root.join(".scripts");
        if std::fs::symlink_metadata(&scripts_root).is_ok() && !is_real_dir(&scripts_root) {
            return Err(ProjectError::WorktreeKept(format!(
                "{} no es una carpeta segura para archivar analítica; el worktree se queda",
                scripts_root.display()
            )));
        }
        std::fs::create_dir_all(&scripts_root).map_err(|source| ProjectError::Io {
            path: scripts_root.clone(),
            source,
        })?;
        let analytics_root = scripts_root.join("analytics");
        if std::fs::symlink_metadata(&analytics_root).is_ok() && !is_real_dir(&analytics_root) {
            return Err(ProjectError::WorktreeKept(format!(
                "{} no es una carpeta segura para archivar analítica; el worktree se queda",
                analytics_root.display()
            )));
        }
        std::fs::create_dir_all(&analytics_root).map_err(|source| ProjectError::Io {
            path: analytics_root.clone(),
            source,
        })?;
        let destination = analytics_root.join(&f.name);
        if std::fs::symlink_metadata(&destination).is_ok() {
            return Err(ProjectError::WorktreeKept(format!(
                "{} ya existe; la analítica no se sobrescribió y el worktree se queda",
                destination.display()
            )));
        }
        std::fs::rename(&scripts, &destination).map_err(|source| ProjectError::Io {
            path: scripts,
            source,
        })?;
    }

    for relative in SOUNDING_BUILD_OUTPUTS {
        let output = f.path.join(relative);
        if std::fs::symlink_metadata(&output).is_err() {
            continue;
        }
        if !checkout
            .status_should_ignore(Path::new(relative))
            .unwrap_or(false)
        {
            return Err(ProjectError::WorktreeKept(format!(
                "{} no está ignorado por git; el worktree se queda",
                output.display()
            )));
        }
        let metadata = std::fs::symlink_metadata(&output).map_err(|source| ProjectError::Io {
            path: output.clone(),
            source,
        })?;
        if metadata.is_dir() {
            if !is_real_dir(&output) {
                return Err(ProjectError::WorktreeKept(format!(
                    "{} es un enlace o punto de reanálisis; el worktree se queda",
                    output.display()
                )));
            }
            std::fs::remove_dir_all(&output).map_err(|source| ProjectError::Io {
                path: output,
                source,
            })?;
        } else if metadata.is_file() && !metadata.file_type().is_symlink() && !is_reparse_point(&metadata) {
            std::fs::remove_file(&output).map_err(|source| ProjectError::Io {
                path: output,
                source,
            })?;
        } else {
            return Err(ProjectError::WorktreeKept(format!(
                "{} no es un archivo o carpeta segura de compilación; el worktree se queda",
                output.display()
            )));
        }
    }
    Ok(())
}

/// How the branch `name` stands against `base`: whether the base holds its tip, and how many commits it has beyond.
fn against_base(repo: &Repository, name: &str, base: &str) -> (bool, usize) {
    let (Ok(b), Ok(t)) = (
        repo.revparse_single(base).and_then(|o| o.peel_to_commit()),
        repo.find_branch(name, BranchType::Local)
            .and_then(|b| b.get().peel_to_commit()),
    ) else {
        return (false, 0);
    };
    let merged = b.id() == t.id() || repo.graph_descendant_of(b.id(), t.id()).unwrap_or(false);
    let ahead = repo
        .graph_ahead_behind(t.id(), b.id())
        .map_or(0, |(a, _)| a);
    (merged, ahead)
}

/// The linked worktrees of `repo`, each with its branch and how it stands.
///
/// # Errors
/// Fails when git cannot list them.
pub fn list(repo: &Repository) -> Result<Vec<Feature>, ProjectError> {
    let base = base_branch(repo);
    let mut out = Vec::new();
    for name in repo.worktrees()?.iter().flatten() {
        let Ok(wt) = repo.find_worktree(name) else {
            continue;
        };
        let path = wt.path().to_path_buf();
        let missing = !path.exists();
        let branch = if missing {
            None
        } else {
            Repository::open(&path)
                .ok()
                .and_then(|r| r.head().ok().and_then(|h| h.shorthand().map(str::to_owned)))
        };
        let (merged, ahead) = branch
            .as_deref()
            .map_or((false, 0), |b| against_base(repo, b, &base));
        let (pushed, gone) = branch
            .as_deref()
            .map_or((false, false), |b| crate::janitor::on_remote(repo, b));
        out.push(Feature {
            pushed,
            gone,
            name: name.to_owned(),
            dirty: if missing { None } else { dirty_files(&path) },
            path,
            branch,
            missing,
            merged,
            ahead,
        });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

/// Why the folder of `f` may not go yet, when it may not: uncommitted files, or ignored files no build makes again.
/// `None` means the folder holds nothing a build or a checkout would not bring back; this is [`done`]'s rule, and
/// the janitor's `--worktrees` uses it as it is.
pub(crate) fn keep_reason(f: &Feature) -> Option<String> {
    match f.dirty {
        Some(0) => {}
        Some(n) => {
            return Some(format!(
                "{} tiene {n} archivos sin commit: el worktree se queda",
                f.path.display()
            ));
        }
        None if f.missing => {}
        None => {
            return Some(format!(
                "no se pudo leer {}: el worktree se queda",
                f.path.display()
            ));
        }
    }
    if f.missing {
        return None;
    }
    match ignored_work(&f.path) {
        Some(v) if v.is_empty() => None,
        Some(v) => Some(format!(
            "{} tiene archivos que git ignora y ningún build rehace ({}{}): el worktree se queda",
            f.path.display(),
            v.iter().take(5).cloned().collect::<Vec<_>>().join(", "),
            if v.len() > 5 {
                format!(" y {} más", v.len() - 5)
            } else {
                String::new()
            }
        )),
        None => Some(format!(
            "no se pudo leer {}: el worktree se queda",
            f.path.display()
        )),
    }
}

#[cfg(windows)]
fn is_reparse_point(m: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt as _;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

#[cfg(not(windows))]
fn is_reparse_point(_: &std::fs::Metadata) -> bool {
    false
}

/// Whether `p` itself is a directory: not a symbolic link, and on Windows not a junction or any other reparse point.
/// The link is looked at, never what it points to.
pub(crate) fn is_real_dir(p: &Path) -> bool {
    std::fs::symlink_metadata(p)
        .is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink() && !is_reparse_point(&m))
}

/// The path a `gitdir` pointer file names (`gitdir: <path>` in a worktree's `.git`, the bare path in the record's
/// `gitdir`), resolved against `relative_to` and canonicalised. `None` when the file cannot be read, does not carry
/// `prefix`, or names nothing that exists.
fn pointer_target(file: &Path, prefix: &str, relative_to: &Path) -> Option<PathBuf> {
    let text = std::fs::read_to_string(file).ok()?;
    let named = text.lines().next()?.strip_prefix(prefix)?.trim();
    if named.is_empty() {
        return None;
    }
    std::fs::canonicalize(relative_to.join(named)).ok()
}

/// Why the folder of `f` is not provably the linked worktree its record names, when it is not. `None` only when all
/// hold: the folder is a directory itself ([`is_real_dir`]); its `.git` is a file whose `gitdir:` line resolves to this
/// repository's `<commondir>/worktrees/<name>`; and that record's `gitdir` file points back at this folder's `.git`.
/// A record rewritten to name another directory fails the second check, whatever that directory holds.
/// [`remove_checkout`] removes nothing recursively without it.
pub(crate) fn foreign_checkout(repo: &Repository, f: &Feature) -> Option<String> {
    let shown = f.path.display();
    if f.name.is_empty() || f.name.contains(['/', '\\']) || f.name == "." || f.name == ".." {
        return Some(format!(
            "«{}» no es un nombre de registro de worktree: {shown} se queda",
            f.name
        ));
    }
    if !is_real_dir(&f.path) {
        return Some(format!(
            "{shown} no es una carpeta propia (es un enlace, una unión o no es una carpeta): se queda"
        ));
    }
    let dotgit = f.path.join(".git");
    let plain_file = std::fs::symlink_metadata(&dotgit)
        .is_ok_and(|m| m.is_file() && !m.file_type().is_symlink() && !is_reparse_point(&m));
    if !plain_file {
        return Some(format!(
            "{} no es un archivo: {shown} no es un worktree enlazado, se queda",
            dotgit.display()
        ));
    }
    let record = repo.commondir().join("worktrees").join(&f.name);
    let record_real = std::fs::canonicalize(&record).ok();
    if record_real.is_none() || pointer_target(&dotgit, "gitdir:", &f.path) != record_real {
        return Some(format!(
            "{} no apunta al registro {} de este repositorio: {shown} se queda",
            dotgit.display(),
            f.name
        ));
    }
    let dotgit_real = std::fs::canonicalize(&dotgit).ok();
    if dotgit_real.is_none() || pointer_target(&record.join("gitdir"), "", &record) != dotgit_real {
        return Some(format!(
            "el registro {} no apunta de vuelta a {}: {shown} se queda",
            f.name,
            dotgit.display()
        ));
    }
    None
}

/// Removes the folder of `f` (when it still exists) and its worktree record. The caller has checked [`keep_reason`].
/// The folder goes only when [`foreign_checkout`] finds nothing against it, checked here again just before the
/// removal; `remove_dir_all` removes a link inside the folder as a link and does not enter it. The record is pruned
/// without libgit2's working-tree flag, so git removes no folder of its own accord.
///
/// [`keep_reason`] is asked a second time here, after the identity check and immediately before the removal, on the
/// folder as it is now (the uncommitted count in `f` is as old as the listing that made it): a file an editor or a
/// build wrote since the caller's check keeps the folder ([`ProjectError::WorktreeKept`]). This narrows the window
/// and does not close it: nothing locks the folder, so a file written after this second check and before the
/// removal ends is removed with it.
///
/// # Errors
/// Fails when the folder is not provably this worktree's, holds something to keep, cannot be removed, or git cannot
/// prune the record. In the first two cases nothing was removed.
pub(crate) fn remove_checkout(repo: &Repository, f: &Feature) -> Result<(), ProjectError> {
    if !f.missing {
        if let Some(why) = foreign_checkout(repo, f) {
            return Err(ProjectError::NotThisWorktree(why));
        }
        let as_it_is_now = Feature {
            dirty: dirty_files(&f.path),
            ..f.clone()
        };
        if let Some(why) = keep_reason(&as_it_is_now) {
            return Err(ProjectError::WorktreeKept(why));
        }
        preserve_analytics_and_clean_build_outputs(repo, f)?;
        std::fs::remove_dir_all(&f.path).map_err(|source| ProjectError::Io {
            path: f.path.clone(),
            source,
        })?;
    }
    let wt = repo.find_worktree(&f.name)?;
    wt.prune(None)?;
    Ok(())
}

/// What [`done`] did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Done {
    pub worktree: String,
    pub removed_folder: bool,
    pub deleted_branch: Option<String>,
    /// Why something was kept; empty when everything went.
    pub kept: Vec<String>,
}

/// Ends the feature worktree named `name` (its git name, or the feature name it was started with): removes its folder
/// when nothing in it is uncommitted, and deletes its branch when the base holds the branch's tip. Nothing that is not
/// held elsewhere is removed: an uncommitted file keeps the folder, an unmerged commit keeps the branch.
///
/// # Errors
/// Fails when no such worktree exists or git fails.
pub fn done(repo: &Repository, name: &str) -> Result<Done, ProjectError> {
    let all = list(repo)?;
    let (suffix, old_suffix) = (format!("_{name}"), format!("-{name}"));
    let f = all
        .iter()
        .find(|f| f.name == name || f.name.ends_with(&suffix) || f.name.ends_with(&old_suffix))
        .ok_or_else(|| git2::Error::from_str(&format!("no hay un worktree «{name}»")))?;
    let mut out = Done {
        worktree: f.name.clone(),
        removed_folder: false,
        deleted_branch: None,
        kept: Vec::new(),
    };
    if let Some(why) = keep_reason(f) {
        out.kept.push(why);
        return Ok(out);
    }
    if !f.missing
        && let Some(why) = foreign_checkout(repo, f)
    {
        out.kept.push(why);
        return Ok(out);
    }
    match remove_checkout(repo, f) {
        Ok(()) => out.removed_folder = !f.missing,
        // something to keep appeared in the folder after the check above: nothing was removed
        Err(ProjectError::WorktreeKept(why)) => {
            out.kept.push(why);
            return Ok(out);
        }
        Err(e) => return Err(e),
    }
    if let Some(b) = &f.branch {
        if f.merged {
            repo.find_branch(b, BranchType::Local)?.delete()?;
            out.deleted_branch = Some(b.clone());
        } else {
            out.kept.push(format!(
                "la rama {b} tiene {} commits que {} no tiene: se queda",
                f.ahead,
                base_branch(repo)
            ));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("sounding-wt-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).expect("mkdir");
        d
    }

    fn commit(repo: &Repository, dir: &Path, file: &str, text: &str) {
        fs::write(dir.join(file), text).expect("write");
        let mut idx = repo.index().expect("index");
        idx.add_path(Path::new(file)).expect("add");
        idx.write().expect("write");
        let tree = repo
            .find_tree(idx.write_tree().expect("tree"))
            .expect("tree");
        let sig = git2::Signature::now("t", "t@example.invalid").expect("sig");
        let parent = repo.head().ok().and_then(|h| h.peel_to_commit().ok());
        let parents: Vec<&git2::Commit<'_>> = parent.iter().collect();
        repo.commit(Some("HEAD"), &sig, &sig, "c", &tree, &parents)
            .expect("commit");
    }

    fn main_repo(base: &Path) -> (PathBuf, Repository) {
        let dir = base.join("app");
        fs::create_dir_all(&dir).expect("mkdir");
        let mut o = git2::RepositoryInitOptions::new();
        o.initial_head("main");
        let r = Repository::init_opts(&dir, &o).expect("init");
        commit(&r, &dir, "a.txt", "a\n");
        (dir, r)
    }

    #[test]
    fn a_worktree_name_accepts_the_feature_suffix_and_folder_name() {
        let feature = Feature {
            name: "team-a_repo-one_motus-fixture".to_owned(),
            path: PathBuf::from(r"C:\worktrees\team-a_repo-one_motus-fixture"),
            branch: Some("feat/motus-fixture".to_owned()),
            missing: false,
            dirty: Some(0),
            merged: true,
            ahead: 0,
            pushed: false,
            gone: false,
        };
        assert!(matches_name(&feature, "motus-fixture"));
        assert!(matches_name(&feature, "team-a_repo-one_motus-fixture"));
        assert!(matches_name(&feature, &feature.name));
        assert!(!matches_name(&feature, "another-feature"));
    }

    #[test]
    fn the_base_is_main_then_master_before_the_checked_out_branch_without_origin_head() {
        let base = scratch("basepick");
        let (_dir, repo) = main_repo(&base);
        let tip = repo.head().expect("head").peel_to_commit().expect("c");
        repo.branch("feat/x", &tip, false).expect("branch");
        repo.set_head("refs/heads/feat/x").expect("head");
        assert_eq!(base_branch(&repo), "main");

        let other = scratch("basepick-master");
        let dir = other.join("app");
        fs::create_dir_all(&dir).expect("mkdir");
        let mut o = git2::RepositoryInitOptions::new();
        o.initial_head("master");
        let r = Repository::init_opts(&dir, &o).expect("init");
        commit(&r, &dir, "a.txt", "a\n");
        let tip = r.head().expect("head").peel_to_commit().expect("c");
        r.branch("feat/x", &tip, false).expect("branch");
        r.set_head("refs/heads/feat/x").expect("head");
        assert_eq!(base_branch(&r), "master");
        let _ = fs::remove_dir_all(base);
        let _ = fs::remove_dir_all(other);
    }

    #[test]
    fn a_feature_gets_its_branch_and_folder_and_done_removes_both_once_merged() {
        let base = scratch("merged");
        let (_dir, repo) = main_repo(&base);
        let root = base.join("wts");
        let f = start(&repo, "login", None, &root).expect("start");
        assert_eq!(f.branch.as_deref(), Some("feat/login"));
        let org = base.file_name().expect("name").to_string_lossy();
        assert_eq!(f.path, root.join(format!("{org}_app_login")));
        assert!(f.path.join("a.txt").is_file(), "checked out");
        let listed = list(&repo).expect("list");
        assert_eq!(listed.len(), 1);
        assert!(
            listed[0].merged && listed[0].dirty == Some(0),
            "{listed:#?}"
        );
        let d = done(&repo, "login").expect("done");
        assert!(d.removed_folder, "{d:#?}");
        assert_eq!(d.deleted_branch.as_deref(), Some("feat/login"));
        assert!(!f.path.exists());
        assert!(repo.find_branch("feat/login", BranchType::Local).is_err());
        assert!(list(&repo).expect("list").is_empty());
        let _ = fs::remove_dir_all(base);
    }

    /// Gives the worktree's branch a remote branch at its tip, as a push would.
    fn pushed(repo: &Repository, branch: &str) {
        let tip = repo
            .find_branch(branch, BranchType::Local)
            .expect("branch")
            .get()
            .peel_to_commit()
            .expect("tip");
        let short = branch.replace('/', "-");
        repo.reference(&format!("refs/remotes/origin/{short}"), tip.id(), true, "t")
            .expect("ref");
        let mut cfg = repo.config().expect("config");
        cfg.set_str(&format!("branch.{branch}.remote"), "origin")
            .expect("cfg");
        cfg.set_str(
            &format!("branch.{branch}.merge"),
            &format!("refs/heads/{short}"),
        )
        .expect("cfg");
    }

    #[test]
    fn a_worktree_is_finished_once_its_branch_is_on_the_remote_and_nothing_is_uncommitted() {
        let base = scratch("finished");
        let (_dir, repo) = main_repo(&base);
        let root = base.join("wts");
        let f = start(&repo, "one", None, &root).expect("start");
        let just_started = &list(&repo).expect("list")[0];
        assert!(!just_started.finished(), "{just_started:#?}");
        assert_eq!(just_started.state(), "abierto");
        pushed(&repo, "feat/one");
        fs::write(f.path.join("loose.txt"), "x\n").expect("write");
        assert!(!list(&repo).expect("list")[0].finished(), "uncommitted");
        fs::remove_file(f.path.join("loose.txt")).expect("rm");
        let now = &list(&repo).expect("list")[0];
        assert!(now.pushed && now.finished(), "{now:#?}");
        assert_eq!(now.state(), "terminado");
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn a_finished_worktree_that_finish_keeps_does_not_close_the_repository() {
        // BUG-53: ignored work inside keeps the folder at `finish`, so no session could remove it to open another
        let base = scratch("kept-open");
        let (dir, repo) = main_repo(&base);
        commit(&repo, &dir, ".gitignore", ".env\n");
        let root = base.join("wts");
        let first = start(&repo, "one", None, &root).expect("start");
        pushed(&repo, "feat/one");
        fs::write(first.path.join(".env"), "k=v\n").expect("write");
        let one = &list(&repo).expect("list")[0];
        assert!(one.finished() && keep_reason(one).is_some(), "{one:#?}");
        start(&repo, "two", None, &root).expect("a second one is made");
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn sounding_answers_whether_a_branch_may_be_made_and_makes_it_under_its_kind() {
        let base = scratch("consult");
        let (_dir, repo) = main_repo(&base);
        let root = base.join("wts");
        let v = consult(&repo, "login", "fix", None, &root).expect("consult");
        assert_eq!((v.branch.as_str(), v.refusal.as_deref()), ("fix/login", None));
        assert!(repo.find_branch("fix/login", BranchType::Local).is_err(), "asking makes nothing");
        assert!(!v.folder.exists());
        let f = start_kind(&repo, "login", "fix", None, &root).expect("start");
        assert_eq!(f.branch.as_deref(), Some("fix/login"));
        let again = consult(&repo, "login", "fix", None, &root).expect("consult");
        assert!(again.refusal.is_some_and(|w| w.contains("ya existe")));
        assert!(consult(&repo, "x", "wip", None, &root).is_err(), "an unknown kind");
        let gone = consult(&repo, "y", "feat", Some("no-such-base"), &root).expect("consult");
        assert!(gone.refusal.is_some_and(|w| w.contains("no-such-base")));
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn a_new_worktree_is_refused_while_a_finished_one_stays_and_made_once_it_is_gone() {
        let base = scratch("rule");
        let (dir, repo) = main_repo(&base);
        let root = base.join("wts");
        let first = start(&repo, "one", None, &root).expect("start");
        pushed(&repo, "feat/one");
        let Err(ProjectError::WorktreeRule(why)) = start(&repo, "two", None, &root) else {
            panic!("a second worktree was made beside a finished one");
        };
        assert!(why.contains("_app_one"), "{why}");
        assert!(repo.find_branch("feat/two", BranchType::Local).is_err());
        let acts = crate::janitor::finish(&dir, 0).expect("finish");
        assert_eq!(acts.done.len(), 1, "{acts:#?}");
        assert!(!first.path.exists());
        assert!(
            repo.find_branch("feat/one", BranchType::Local).is_ok(),
            "the branch stays"
        );
        start(&repo, "two", None, &root).expect("start after the finished one went");
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn finish_leaves_an_open_worktree_and_prunes_a_record_without_folder() {
        let base = scratch("finish");
        let (dir, repo) = main_repo(&base);
        let root = base.join("wts");
        let open = start(&repo, "open", None, &root).expect("start");
        let lost = start(&repo, "lost", None, &root).expect("start");
        fs::remove_dir_all(&lost.path).expect("rm");
        assert!(matches!(
            start(&repo, "more", None, &root),
            Err(ProjectError::WorktreeRule(_))
        ));
        let acts = crate::janitor::finish(&dir, 0).expect("finish");
        assert_eq!(acts.done.len(), 1, "{acts:#?}");
        assert_eq!(acts.done[0].class, "worktree-record");
        assert!(open.path.join("a.txt").is_file(), "the open one stays");
        assert_eq!(list(&repo).expect("list").len(), 1);
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn a_change_inside_a_submodule_keeps_a_pushed_worktree_open() {
        let base = scratch("submodule");
        let (_dir, repo) = main_repo(&base);
        let lib_dir = base.join("lib-src");
        fs::create_dir_all(&lib_dir).expect("mkdir");
        let lib = Repository::init(&lib_dir).expect("init");
        commit(&lib, &lib_dir, "l.txt", "lib\n");
        let root = base.join("wts");
        let f = start(&repo, "sub", None, &root).expect("start");
        let wt = Repository::open(&f.path).expect("open");
        let url = lib_dir.to_string_lossy().replace('\\', "/");
        let mut s = wt
            .submodule(&url, Path::new("lib"), true)
            .expect("submodule");
        s.clone(None).expect("clone");
        s.add_finalize().expect("finalize");
        commit(&wt, &f.path, "b.txt", "with a submodule\n");
        pushed(&repo, "feat/sub");
        let clean = &list(&repo).expect("list")[0];
        assert!(clean.finished(), "{clean:#?}");
        fs::write(f.path.join("lib").join("l.txt"), "changed\n").expect("write");
        let changed = &list(&repo).expect("list")[0];
        assert!(!changed.finished(), "{changed:#?}");
        assert!(keep_reason(changed).is_some());
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn no_more_than_the_maximum_are_open_in_one_repository() {
        let base = scratch("max");
        let (_dir, repo) = main_repo(&base);
        let root = base.join("wts");
        for i in 0..MAX_OPEN {
            start(&repo, &format!("f{i}"), None, &root).expect("start");
        }
        let Err(ProjectError::WorktreeRule(why)) = start(&repo, "over", None, &root) else {
            panic!("one more than the maximum was made");
        };
        assert!(why.contains("máximo"), "{why}");
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn done_keeps_uncommitted_work_and_an_unmerged_branch() {
        let base = scratch("kept");
        let (_dir, repo) = main_repo(&base);
        let root = base.join("wts");
        let f = start(&repo, "pay", None, &root).expect("start");
        let wt = Repository::open(&f.path).expect("open wt");
        commit(&wt, &f.path, "b.txt", "b\n");
        fs::write(f.path.join("c.txt"), "loose\n").expect("write");
        let d = done(&repo, "pay").expect("done");
        assert!(!d.removed_folder && d.deleted_branch.is_none(), "{d:#?}");
        assert!(f.path.join("c.txt").exists(), "the uncommitted file stays");
        fs::remove_file(f.path.join("c.txt")).expect("rm");
        let d = done(&repo, "pay").expect("done");
        assert!(d.removed_folder, "{d:#?}");
        assert!(
            d.deleted_branch.is_none(),
            "an unmerged commit keeps the branch: {d:#?}"
        );
        assert!(repo.find_branch("feat/pay", BranchType::Local).is_ok());
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn done_keeps_ignored_work_and_removes_only_what_a_build_makes_again() {
        let base = scratch("ignored");
        let (dir, repo) = main_repo(&base);
        commit(&repo, &dir, ".gitignore", ".env\nlocal/\ntarget/\n");
        let root = base.join("wts");
        let f = start(&repo, "env", None, &root).expect("start");
        fs::write(f.path.join(".env"), "SECRET_PLACEHOLDER=1\n").expect("write");
        fs::create_dir_all(f.path.join("target").join("debug")).expect("mkdir");
        fs::write(f.path.join("target").join("debug").join("x"), "x").expect("write");
        let d = done(&repo, "env").expect("done");
        assert!(!d.removed_folder, "{d:#?}");
        assert!(d.kept[0].contains(".env"), "{d:#?}");
        assert!(f.path.join(".env").exists());
        fs::remove_file(f.path.join(".env")).expect("rm");
        fs::create_dir_all(f.path.join("local")).expect("mkdir");
        fs::write(f.path.join("local").join("data.db"), "d").expect("write");
        let d = done(&repo, "env").expect("done");
        assert!(!d.removed_folder && d.kept[0].contains("local/"), "{d:#?}");
        fs::remove_dir_all(f.path.join("local")).expect("rm");
        let d = done(&repo, "env").expect("done");
        assert!(d.removed_folder, "target/ alone is rebuilt: {d:#?}");
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn finishing_archives_analytics_and_removes_known_build_outputs() {
        let base = scratch("analytics");
        let (dir, repo) = main_repo(&base);
        commit(
            &repo,
            &dir,
            ".gitignore",
            ".scripts/\n/crates/app/gen/\n/ui/dist/\n*.tsbuildinfo\n",
        );
        let root = base.join("wts");
        let f = start(&repo, "analytics", None, &root).expect("start");
        fs::create_dir_all(f.path.join(".scripts")).expect("scripts dir");
        fs::write(f.path.join(".scripts/run.log"), "analytics\n").expect("analytics");
        fs::create_dir_all(f.path.join("crates/app/gen")).expect("generated source dir");
        fs::write(f.path.join("crates/app/gen/out.rs"), "generated\n").expect("generated source");
        fs::create_dir_all(f.path.join("ui/dist")).expect("dist dir");
        fs::write(f.path.join("ui/dist/app.js"), "generated\n").expect("dist file");
        fs::write(f.path.join("ui/tsconfig.tsbuildinfo"), "generated\n").expect("tsbuildinfo");

        let d = done(&repo, "analytics").expect("done");

        assert!(d.removed_folder, "{d:#?}");
        assert!(!f.path.exists());
        assert!(dir.join(".scripts/analytics").join(&f.name).join("run.log").is_file());
        let archived = dir.join(".scripts/analytics").join(&f.name).join("run.log");
        assert!(ignored_work(&dir).expect("ignored work").is_empty());
        assert!(archived.is_file());
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn a_file_written_after_the_callers_check_keeps_the_folder_at_the_removal() {
        let base = scratch("recheck");
        let (dir, repo) = main_repo(&base);
        commit(&repo, &dir, ".gitignore", ".env\ntarget/\n");
        let root = base.join("wts");
        let made = start(&repo, "late", None, &root).expect("start");
        // what the caller holds: the worktree as it was listed, clean, with nothing to keep
        let listed = list(&repo).expect("list");
        let f = &listed[0];
        assert_eq!(f.dirty, Some(0), "{f:#?}");
        assert_eq!(keep_reason(f), None, "the caller's check found nothing");

        // an editor writes an untracked file before the removal
        fs::write(made.path.join("late.txt"), "work\n").expect("write");
        let e = remove_checkout(&repo, f).expect_err("the folder stays");
        assert!(
            matches!(&e, ProjectError::WorktreeKept(why) if why.contains("1 archivos sin commit")),
            "{e:?}"
        );
        assert!(
            made.path.join("late.txt").is_file(),
            "the untracked file is still there"
        );
        assert!(made.path.join("a.txt").is_file(), "and so is the checkout");
        assert!(repo.find_worktree(&f.name).is_ok(), "the record stays");

        // a tool writes an ignored file no build makes again
        fs::remove_file(made.path.join("late.txt")).expect("rm");
        fs::write(made.path.join(".env"), "PLACEHOLDER=1\n").expect("write");
        let e = remove_checkout(&repo, f).expect_err("the folder stays");
        assert!(
            matches!(&e, ProjectError::WorktreeKept(why) if why.contains(".env")),
            "{e:?}"
        );
        assert!(made.path.join(".env").is_file(), "the ignored file stays");

        // with nothing to keep, the same stale listing lets the folder go
        fs::remove_file(made.path.join(".env")).expect("rm");
        remove_checkout(&repo, f).expect("removed");
        assert!(!made.path.exists());
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn the_base_is_what_origin_head_names_else_the_checked_out_branch() {
        let base = scratch("base");
        let (_dir, repo) = main_repo(&base);
        assert_eq!(base_branch(&repo), "main");
        let tip = repo.head().expect("head").peel_to_commit().expect("c");
        repo.branch("monorepo", &tip, false).expect("branch");
        repo.reference_symbolic(
            "refs/remotes/origin/HEAD",
            "refs/remotes/origin/monorepo",
            true,
            "t",
        )
        .expect("origin head");
        assert_eq!(base_branch(&repo), "monorepo");
        let _ = fs::remove_dir_all(base);
    }
}
