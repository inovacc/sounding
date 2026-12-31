//! Feature worktrees (operator, 2026-11-14: *"cuando yo quiero crear una feature, él crea el worktree, él se encarga de
//! todo eso"*). A feature is a branch `feat/<name>` from the repository's base branch, checked out in its own folder
//! `<worktrees>\<repo>-<name>`; `done` removes the folder once nothing in it would be lost and deletes the branch once
//! the base holds it. Written with libgit2, as Organizar writes; the shared git crate has no checkout yet.

use std::path::{Path, PathBuf};

use git2::{BranchType, Oid, Repository, StatusOptions, WorktreeAddOptions};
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
    let repo = Repository::discover(path).map_err(|e| {
        if e.code() == git2::ErrorCode::Owner {
            let user = std::env::var("USERNAME").ok();
            ProjectError::OtherOwner(other_owner_message(path, user.as_deref()))
        } else {
            ProjectError::Git(e)
        }
    })?;
    if repo.is_worktree() {
        let common = repo.commondir().to_path_buf();
        let top = common.parent().unwrap_or(&common).to_path_buf();
        return Ok(Repository::open(top)?);
    }
    Ok(repo)
}

/// The text for a folder another Windows account owns (BUG-87, wave 2 item 2.2): names the folder, the account and
/// the two ways to use it. `user` is the current account's name, `None` when it is not known.
pub(crate) fn other_owner_message(folder: &Path, user: Option<&str>) -> String {
    let shown = folder.display().to_string();
    let slashed = shown.replace('\\', "/");
    let who = user.map_or_else(|| "esta cuenta".to_string(), str::to_string);
    format!(
        "{shown} es de otra cuenta de Windows, no de {who}: git no la abre. Para usarla: \
         `git config --global --add safe.directory \"{slashed}\"`, o tomar la propiedad de la carpeta"
    )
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

/// The branch new work starts from and how it was chosen: what `origin/HEAD` names when this clone has it, as a local
/// branch or as `refs/remotes/origin/<name>` alone (BUG-163: a clone made before the default branch changed has no
/// local branch of the new name), else the local branch `main`, else the local branch `master`, else the branch the
/// main checkout is on, else `main`. The base may therefore have no local branch: [`base_resolved`] names what to
/// read.
#[must_use]
pub fn base_choice(repo: &Repository) -> (String, BaseSource) {
    if let Ok(r) = repo.find_reference("refs/remotes/origin/HEAD")
        && let Some(t) = r.symbolic_target()
        && let Some(name) = t.strip_prefix("refs/remotes/origin/")
        && (repo.find_branch(name, BranchType::Local).is_ok() || repo.find_reference(t).is_ok())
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

/// Where the base stands for new work and for measuring a branch: `origin/<base>` when the remote branch is known,
/// else the local `<base>`. A local base can be ahead of or behind its remote (commits nobody pushed, a fetch with no
/// pull): a feature started there would carry those commits, and a count against it would be wrong (BUG-114,
/// BUG-115).
#[must_use]
pub fn base_ref(repo: &Repository, base: &str) -> String {
    let remote = format!("origin/{base}");
    if repo.find_branch(&remote, BranchType::Remote).is_ok() {
        remote
    } else {
        base.to_owned()
    }
}

/// The ref to resolve for what [`base_ref`] names: `refs/remotes/origin/<base>` in full when the remote branch is
/// known, so a tag named `origin/<base>` cannot stand in for it (B-90 b: the short name reads as the tag); else
/// `base` as it is. [`base_ref`] stays the name to print.
#[must_use]
pub fn base_resolved(repo: &Repository, base: &str) -> String {
    let full = format!("refs/remotes/origin/{base}");
    if repo.find_reference(&full).is_ok() {
        full
    } else {
        base.to_owned()
    }
}

/// The ref to resolve for what [`start_ref`] names: as [`base_resolved`], and a base given as `origin/<x>` that is a
/// remote branch is read as `refs/remotes/origin/<x>`, never as a tag of that name (B-90 b).
#[must_use]
pub fn start_resolved(repo: &Repository, base: &str, given: bool) -> String {
    if given && repo.find_branch(base, BranchType::Local).is_err() {
        if base.starts_with("origin/") && repo.find_branch(base, BranchType::Remote).is_ok() {
            format!("refs/remotes/{base}")
        } else {
            base.to_owned()
        }
    } else {
        base_resolved(repo, base)
    }
}

/// What a new branch made from `base` starts at, and what `feature` says after «desde» (B-90 d): the default base
/// from its remote ([`base_ref`]); a base given with `--from` (`given`) from its remote when it names a local branch
/// the remote holds (BUG-91 a), else as given: a ref (`origin/x`, `refs/...`) or a commit id names no local branch.
#[must_use]
pub fn start_ref(repo: &Repository, base: &str, given: bool) -> String {
    if given && repo.find_branch(base, BranchType::Local).is_err() {
        base.to_owned()
    } else {
        base_ref(repo, base)
    }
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
    /// The folder exists and holds no file at all (no entries, or only empty directories): what a removal that failed
    /// half way leaves (BUG-78). It is no worktree: git's record of it is prunable.
    pub leftover: bool,
}

/// Whether `name` addresses this worktree by its git id, its folder, or the suffix used to create the feature. A folder
/// whose branch says a longer name that only ends in this one (`feat/sso-login` for `login`) is another feature's.
#[must_use]
pub fn matches_name(feature: &Feature, name: &str) -> bool {
    if whole_name(feature, name) {
        return true;
    }
    let (new, old) = (format!("_{name}"), format!("-{name}"));
    let longer = feature
        .branch
        .as_deref()
        .and_then(|b| b.rsplit('/').next())
        .is_some_and(|leaf| leaf.ends_with(&new) || leaf.ends_with(&old));
    !longer && (feature.name.ends_with(&new) || feature.name.ends_with(&old))
}

/// Whether `name` is the whole name of this worktree: its git id or its folder.
fn whole_name(feature: &Feature, name: &str) -> bool {
    feature.name == name
        || feature
            .path
            .file_name()
            .is_some_and(|n| n.to_string_lossy() == name)
}

/// The one worktree of `all` that `name` means, to end or remove it: the one with that whole name, else the only one
/// [`matches_name`] accepts. `None` with none.
///
/// # Errors
/// Two or more answer to `name` (`feat/login` and `docs/login`): they are listed and none is chosen (BUG-200).
pub fn named<'a>(all: &'a [Feature], name: &str) -> Result<Option<&'a Feature>, ProjectError> {
    if let Some(whole) = all.iter().find(|f| whole_name(f, name)) {
        return Ok(Some(whole));
    }
    let hits: Vec<&Feature> = all.iter().filter(|f| matches_name(f, name)).collect();
    if hits.len() > 1 {
        let names: Vec<&str> = hits.iter().map(|f| f.name.as_str()).collect();
        return Err(ProjectError::WorktreeRule(format!(
            "hay varios worktrees «{name}»: {}; ninguno se tocó: usa el nombre entero de la carpeta",
            names.join(", ")
        )));
    }
    Ok(hits.first().copied())
}

impl Feature {
    /// The feature has ended and its folder has no reason to stay: nothing uncommitted, the base holds the branch,
    /// and the branch went through the remote (its remote branch holds the tip, or was deleted after the merge).
    /// A worktree just started (on the base, never pushed) is not finished, and neither is one only pushed
    /// (BUG-122): every turn ends pushed, so a pushed worktree is one still being worked on.
    #[must_use]
    pub fn finished(&self) -> bool {
        self.delivered() && self.merged && (self.pushed || self.gone)
    }

    /// Nothing would be lost if the folder went: nothing uncommitted, and the remote holds the branch, or the base
    /// holds it and its remote branch is gone. Removing such a folder is the owner's call (`--finish <name>`): the
    /// bulk `--finish` and the new-worktree rule wait for [`Feature::finished`].
    #[must_use]
    pub fn delivered(&self) -> bool {
        !self.missing
            && !self.leftover
            && self.dirty == Some(0)
            && self.branch.is_some()
            && (self.pushed || (self.merged && self.gone))
    }

    /// `sin carpeta`, `resto vacío`, `terminado` or `abierto`.
    #[must_use]
    pub fn state(&self) -> &'static str {
        if self.missing {
            "sin carpeta"
        } else if self.leftover {
            "resto vacío"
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
    // an empty leftover of a removal is no open worktree (BUG-78), nor is a finished one that only waits for the
    // process holding its folder (BUG-217)
    let counted: Vec<&Feature> = existing
        .iter()
        .filter(|f| {
            !f.leftover && !(f.finished() && crate::janitor::waits_for_holder(repo, &f.name))
        })
        .collect();
    (counted.len() >= MAX_OPEN).then(|| {
        format!(
            "este repositorio ya tiene {} worktrees abiertos ({}) y el máximo es {MAX_OPEN}: entrega uno (commit, push, «sounding feature <nombre> --done») antes de abrir otro",
            counted.len(),
            counted
                .iter()
                .map(|f| f.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        )
    })
}

/// The names of the worktrees of `repo` that are open now (not finished, not missing, not an empty leftover):
/// what `feature` says before it opens another (BUG-76). Sounding cannot know which session owns one, so it says and
/// does not refuse.
///
/// # Errors
/// Fails when git cannot list the worktrees.
pub fn open_names(repo: &Repository) -> Result<Vec<String>, ProjectError> {
    Ok(list(repo)?
        .into_iter()
        .filter(|f| f.state() == "abierto")
        .map(|f| f.name)
        .collect())
}

/// The name and the branch of each worktree of `repo` that is open now, as [`open_names`] counts them: the caller
/// looks up whose each one is by its branch (BUG-136 a).
///
/// # Errors
/// Fails when git cannot list the worktrees.
pub fn open_branches(repo: &Repository) -> Result<Vec<(String, Option<String>)>, ProjectError> {
    Ok(list(repo)?
        .into_iter()
        .filter(|f| f.state() == "abierto")
        .map(|f| (f.name, f.branch))
        .collect())
}

/// The line `feature` prints when the repository already has open worktrees, `None` when it has none. Each entry of
/// `names` is printed as given: a worktree's name, with whose it is when the caller knows.
#[must_use]
pub fn open_notice(names: &[String]) -> Option<String> {
    if names.is_empty() {
        return None;
    }
    Some(format!(
        "aviso: este repositorio ya tiene {} abiertos: {}. La regla es un worktree por repositorio y por sesión; si alguno es de esta sesión, entrégalo antes de abrir otro",
        names.len(),
        names.join(", "),
    ))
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

/// The kind for `name` when none was given: the one whose branch `<kind>/<name>` exists here or on `origin`, so an
/// open branch is reopened instead of a new `feat/<name>` made beside it (BUG-152); `feat` when none exists; refused
/// when more than one does, naming them.
///
/// # Errors
/// [`ProjectError::WorktreeRule`] when several kinds have a branch of that name.
pub fn kind_for(repo: &Repository, name: &str) -> Result<&'static str, ProjectError> {
    kind_among(name, &kinds_known(repo, name))
}

/// The kinds whose branch `<kind>/<name>` this clone knows, local or as of the last fetch of `origin`, in the order
/// of [`KINDS`].
#[must_use]
pub fn kinds_known(repo: &Repository, name: &str) -> Vec<&'static str> {
    KINDS
        .into_iter()
        .filter(|k| {
            let branch = format!("{k}/{name}");
            repo.find_reference(&format!("refs/heads/{branch}")).is_ok()
                || repo
                    .find_reference(&format!("refs/remotes/origin/{branch}"))
                    .is_ok()
        })
        .collect()
}

/// The kind for `name` out of the kinds `found` to have a branch of that name: `feat` when none, the one when one.
///
/// # Errors
/// [`ProjectError::WorktreeRule`] when `found` holds several kinds, naming their branches.
pub fn kind_among(name: &str, found: &[&'static str]) -> Result<&'static str, ProjectError> {
    match found {
        [] => Ok("feat"),
        [one] => Ok(*one),
        many => Err(ProjectError::WorktreeRule(format!(
            "hay varias ramas «{name}»: {}; elige una con --kind",
            many.iter()
                .map(|k| format!("{k}/{name}"))
                .collect::<Vec<_>>()
                .join(", ")
        ))),
    }
}

/// What Sounding answers when asked whether a branch may be made: what it would make, and why not when it may not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Verdict {
    pub branch: String,
    pub worktree: String,
    pub folder: PathBuf,
    pub base: String,
    /// Why the branch may not be made now; `None` when it may.
    pub refusal: Option<String>,
    /// The branch exists already (here or on the remote) and no worktree holds it: the feature is reopened on it,
    /// not made anew. A feature cut with `--done` keeps its branch, and the work continues from it (B-39).
    pub reopen: bool,
}

/// How an existing branch `branch` may be reopened: `Ok(None)` when it does not exist (a new branch is made),
/// `Ok(Some(start))` with the commit the reopened branch stands on, `Err(why)` when it may not be reopened.
/// The tip is the local branch or `origin/<branch>`, whichever holds the other; diverged ones are refused.
fn reopen_tip(
    repo: &Repository,
    branch: &str,
    features: &[Feature],
) -> Result<Option<git2::Oid>, String> {
    let tip = |b: Result<git2::Branch<'_>, git2::Error>| {
        b.ok()
            .and_then(|b| b.get().peel_to_commit().ok())
            .map(|c| c.id())
    };
    let local = tip(repo.find_branch(branch, BranchType::Local));
    let remote = tip(repo.find_branch(&format!("origin/{branch}"), BranchType::Remote));
    let start = match (local, remote) {
        (None, None) => return Ok(None),
        (Some(l), None) => l,
        (None, Some(r)) => r,
        (Some(l), Some(r)) if l == r => l,
        (Some(l), Some(r)) => {
            if repo.graph_descendant_of(r, l).unwrap_or(false) {
                r
            } else if repo.graph_descendant_of(l, r).unwrap_or(false) {
                l
            } else {
                return Err(format!(
                    "la rama {branch} y origin/{branch} se separaron: júntalas antes de reabrirla"
                ));
            }
        }
    };
    if let Some(f) = features
        .iter()
        .find(|f| f.branch.as_deref() == Some(branch))
    {
        return Err(format!(
            "la rama {branch} ya está abierta en {}: sigue allí",
            f.path.display()
        ));
    }
    let held_by_main = repo
        .head()
        .ok()
        .and_then(|h| h.shorthand().map(str::to_owned))
        .is_some_and(|h| h == branch);
    if held_by_main {
        return Err(format!(
            "la rama {branch} está en la copia principal del repositorio: sigue allí"
        ));
    }
    Ok(Some(start))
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
    consult_with_remote(repo, name, kind, from, root, false)
}

/// [`consult`] when `origin` is known to hold the branch `<kind>/<name>` although this clone has not fetched it
/// (`remote_holds`): the branch exists and would be reopened. Nothing is changed.
///
/// # Errors
/// As [`consult`].
pub fn consult_with_remote(
    repo: &Repository,
    name: &str,
    kind: &str,
    from: Option<&str>,
    root: &Path,
    remote_holds: bool,
) -> Result<Verdict, ProjectError> {
    if !crate::valid_name(name) {
        return Err(ProjectError::BadName(name.to_owned()));
    }
    if !KINDS.contains(&kind) {
        // a kind is not a name: the refusal says which kinds there are (BUG-65)
        return Err(ProjectError::WorktreeRule(format!(
            "el tipo «{kind}» no vale: es uno de {}",
            KINDS.join(", ")
        )));
    }
    let base = from.map_or_else(|| base_branch(repo), str::to_owned);
    let branch = format!("{kind}/{name}");
    let worktree = format!("{}_{}_{name}", org_name(repo), repo_name(repo));
    let folder = root.join(&worktree);
    let features = list(repo)?;
    let existing = reopen_tip(repo, &branch, &features);
    let reopen = matches!(existing, Ok(Some(_))) || (remote_holds && matches!(existing, Ok(None)));
    let refusal = if let Some(why) = refusal(repo, &features) {
        Some(why)
    } else if let Err(why) = existing {
        Some(why)
    } else if reopen && from.is_some() {
        Some(format!(
            "la rama {branch} ya existe: se reabre donde está, sin --from"
        ))
    } else if folder.exists() {
        Some(format!("la carpeta {} ya existe", folder.display()))
    } else if !reopen
        && repo
            .revparse_single(&start_resolved(repo, &base, from.is_some()))
            .is_err()
    {
        // read through the full ref: the default base may be on origin only, with no local branch (BUG-163)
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
        reopen,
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
    let (base, branch_name, wt_name, dir, reopen) =
        (v.base, v.branch, v.worktree, v.folder, v.reopen);
    std::fs::create_dir_all(root).map_err(|source| ProjectError::Io {
        path: root.to_path_buf(),
        source,
    })?;
    let had_local = repo.find_branch(&branch_name, BranchType::Local).is_ok();
    let branch = if reopen {
        // the existing branch, moved forward to the remote's tip when the remote holds more
        let tip = match reopen_tip(repo, &branch_name, &list(repo)?) {
            Ok(Some(t)) => repo.find_commit(t)?,
            Ok(None) | Err(_) => {
                return Err(ProjectError::WorktreeRule(format!(
                    "la rama {branch_name} cambió mientras se reabría"
                )));
            }
        };
        let b = repo.branch(&branch_name, &tip, true)?;
        // The upstream is the branch's own remote branch when the remote holds it, so a plain `git push` works
        // (BUG-125). BUG-120 removed it because pushed and clean read as finished; since BUG-122 finished also
        // needs the base to hold the branch, so a reopened branch reads «abierto». With no remote branch, no
        // upstream: the first `git push -u` sets it.
        let mut cfg = repo.config()?;
        if repo
            .find_reference(&format!("refs/remotes/origin/{branch_name}"))
            .is_ok()
        {
            cfg.set_str(&format!("branch.{branch_name}.remote"), "origin")?;
            cfg.set_str(
                &format!("branch.{branch_name}.merge"),
                &format!("refs/heads/{branch_name}"),
            )?;
        } else {
            for key in ["remote", "merge"] {
                let _ = cfg.remove(&format!("branch.{branch_name}.{key}")); // absent is fine
            }
        }
        b
    } else {
        // The base as given with --from; the default base from its remote, never from a local base ahead of it.
        // A branch name given with --from starts at its remote when the remote holds it (BUG-91 a); a ref
        // (`origin/x`, `refs/...`) or a commit id is taken as given: those do not name a local branch.
        let start_at = start_resolved(repo, &base, from.is_some());
        let tip = repo.revparse_single(&start_at)?.peel_to_commit()?;
        repo.branch(&branch_name, &tip, false)?
    };
    let mut opts = WorktreeAddOptions::new();
    opts.reference(Some(branch.get()));
    if let Err(e) = repo.worktree(&wt_name, &dir, Some(&opts)) {
        // leave nothing half made: a branch made just now holds nothing new; a reopened one is kept
        if !had_local && let Ok(mut b) = repo.find_branch(&branch_name, BranchType::Local) {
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
        leftover: false,
    })
}

/// Uncommitted files of the checkout at `dir`, untracked included and ignored left out.
fn dirty_files(dir: &Path) -> Option<usize> {
    let r = Repository::open(dir).ok()?;
    Some(dirty_count(&r)? + submodule_work(&r)?)
}

/// Work inside the submodules of `r` that the parent's own count leaves out: each submodule's uncommitted paths (its
/// own submodules included), plus one for a submodule checked out at a commit the parent has not recorded and that
/// nothing else keeps: neither the recorded commit nor a remote branch of the submodule reaches it. A submodule left
/// behind by a merge (the parent records a newer commit) is not work (BUG-125). `None` when a checked-out submodule
/// cannot be read: the caller then keeps the folder.
fn submodule_work(r: &Repository) -> Option<usize> {
    let mut n = 0;
    for s in r.submodules().ok()? {
        let Some(at) = s.workdir_id() else {
            continue; // not checked out: nothing of it is in the folder
        };
        let sub = s.open().ok()?;
        n += dirty_count(&sub)? + submodule_work(&sub)?;
        if Some(at) != s.index_id() && !kept_elsewhere(&sub, at, s.index_id()) {
            n += 1;
        }
    }
    Some(n)
}

/// Whether commit `at` of submodule `sub` is reached by its recorded commit or by one of its remote branches, so
/// removing the folder loses nothing of it.
fn kept_elsewhere(sub: &Repository, at: git2::Oid, recorded: Option<git2::Oid>) -> bool {
    let reaches = |tip: git2::Oid| tip == at || sub.graph_descendant_of(tip, at).unwrap_or(false);
    if recorded.is_some_and(reaches) {
        return true;
    }
    let Ok(refs) = sub.references_glob("refs/remotes/*") else {
        return false;
    };
    refs.flatten().filter_map(|r| r.target()).any(reaches)
}

/// Uncommitted paths of the checkout of `r`: modified, staged, untracked and conflicted; ignored files and submodules'
/// own state do not count. Counted by git itself (`git status --porcelain`): git refreshes the index's stat data,
/// libgit2 does not, and on a fresh worktree under `core.autocrlf` its `statuses` reports files as modified that git
/// calls clean. `None` when the checkout has no working folder, git cannot answer, or a path git reports cannot be
/// opened: git reports a file another process holds open as modified (` M`, exit 0, seen 2026-12-16), and such a
/// state is unreadable, not uncommitted work (BUG-146). A file modified only in its line endings is not counted
/// (BUG-167).
pub(crate) fn dirty_count(r: &Repository) -> Option<usize> {
    uncommitted_paths(r).ok().map(|paths| paths.len())
}

/// The uncommitted paths of the checkout of `r`, as git names them (a rename by its new path, quotes removed); what
/// counts is what [`dirty_count`] says.
///
/// # Errors
/// The state cannot be read: the reason, with the path of the file that could not be opened when that is the cause.
pub fn uncommitted_paths(r: &Repository) -> Result<Vec<String>, String> {
    let dir = r.workdir().ok_or("no tiene carpeta de trabajo")?;
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "status",
            "--porcelain=v1",
            "--untracked-files=all",
            "--ignore-submodules=all",
        ])
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("no se pudo ejecutar git: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "git status falló: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    // `XY path` or `XY old -> new`; a quoted path is left to git's own reading
    let path_of = |line: &str| {
        let p = line.get(3..).unwrap_or(line);
        p.rsplit(" -> ")
            .next()
            .unwrap_or(p)
            .trim_matches('"')
            .to_owned()
    };
    for line in &lines {
        let path = path_of(line);
        let full = dir.join(&path);
        if full.is_file()
            && let Err(e) = std::fs::File::open(&full)
        {
            return Err(format!("no se pudo abrir {path}: {e}"));
        }
    }
    // a file modified only in the working tree whose diff is empty once a CR at the end of a line is ignored is a
    // line-ending artefact (an attribute that normalises a file committed with CRLF), not work (BUG-167)
    let line_endings_only = |line: &&str| {
        line.starts_with(" M ")
            && line.get(3..).is_some_and(|path| {
                std::process::Command::new("git")
                    .arg("-C")
                    .arg(dir)
                    .args([
                        "diff",
                        "--ignore-cr-at-eol",
                        "--quiet",
                        "--",
                        path.trim_matches('"'),
                    ])
                    .stdin(std::process::Stdio::null())
                    .status()
                    .is_ok_and(|s| s.success())
            })
    };
    Ok(lines
        .iter()
        .filter(|l| !line_endings_only(l))
        .map(|l| path_of(l))
        .collect())
}

/// Uncommitted paths of the checkout of `r`, counted by git (see [`dirty_count`]); `None` when it cannot be read.
#[must_use]
pub fn uncommitted(r: &Repository) -> Option<usize> {
    dirty_count(r)
}

/// Ignored folders a build or a package manager makes again whatever is beside them: removing them loses nothing.
/// `.wrangler` is wrangler's own cache and local state.
const REGENERABLE: [&str; 9] = [
    "target",
    "__pycache__",
    ".venv",
    "venv",
    ".gradle",
    ".next",
    ".turbo",
    ".pytest_cache",
    ".wrangler",
];

/// The config files a Cloudflare Worker's folder holds; the `build/` beside one is `worker-build`'s output.
const WRANGLER_CONFIGS: [&str; 3] = ["wrangler.jsonc", "wrangler.json", "wrangler.toml"];

/// The file names Task looks for; the `.task/` beside one is its own cache.
const TASKFILES: [&str; 6] = [
    "Taskfile.yml",
    "Taskfile.yaml",
    "taskfile.yml",
    "taskfile.yaml",
    "Taskfile.dist.yml",
    "Taskfile.dist.yaml",
];

/// Whether `rel` (a path under the checkout `root`, as git reports an ignored entry) lies inside a folder that a
/// build, a package manager or a generator makes again. By rule: the folder's name is a known generated shape AND the
/// marker that makes it that shape stands beside it: `node_modules` beside a `package.json`; `build` beside a
/// `wrangler.jsonc`, `wrangler.json` or `wrangler.toml`; `.task` beside a Taskfile; `src-tauri/gen` with `src-tauri/tauri.conf.json` or
/// `Tauri.toml` (`tauri-build` writes `gen/schemas` at every compile); and the [`REGENERABLE`] names anywhere.
/// Anything else is work no build brings back.
fn rebuildable(root: &Path, rel: &str) -> bool {
    let parts: Vec<&str> = rel.trim_end_matches('/').split('/').collect();
    (0..parts.len()).any(|i| {
        let beside = parts[..i].iter().fold(root.to_path_buf(), |p, c| p.join(c));
        let has = |f: &str| beside.join(f).is_file();
        match parts[i] {
            c if REGENERABLE.contains(&c) => true,
            "node_modules" => has("package.json"),
            "build" => WRANGLER_CONFIGS.iter().any(|f| has(f)),
            // Task's checksum and fingerprint cache (`sources:`/`generates:`), rebuilt by the next `task` run
            ".task" => TASKFILES.iter().any(|f| has(f)),
            "gen" => {
                i > 0
                    && parts[i - 1] == "src-tauri"
                    && (has("tauri.conf.json") || has("Tauri.toml"))
            }
            // Vite's default output folder, beside a Vite config
            "dist" if !vite_configs(&beside).is_empty() => true,
            c => vite_out_dir(&beside, &parts[i..].join("/")) || build_script_out_dir(&beside, c),
        }
    })
}

/// Whether the `build` script of the `package.json` in `dir` writes the folder `name` (wave 3 item 3.1, BUG-130): the
/// value of `--outdir`/`-o` (`esbuild … --outdir=dist`), or the folder of the output of a `sass <input> <output>` pair.
/// A folder the script names only as an input is not its output, and stays work.
fn build_script_out_dir(dir: &Path, name: &str) -> bool {
    let Ok(text) = std::fs::read_to_string(dir.join("package.json")) else {
        return false;
    };
    let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) else {
        return false;
    };
    let Some(script) = json
        .get("scripts")
        .and_then(|s| s.get("build"))
        .and_then(serde_json::Value::as_str)
    else {
        return false;
    };
    // the first folder of a path as a script writes it: `./dist/x.css` → `dist`
    let top = |p: &str| -> Option<String> {
        p.trim_matches(['"', '\''])
            .trim_start_matches("./")
            .split(['/', '\\'])
            .next()
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    };
    let mut outs: Vec<String> = Vec::new();
    for command in script.split(['&', ';', '|']).map(str::trim) {
        let mut words: Vec<&str> = command.split_whitespace().collect();
        // `npx <tool>` runs the same tool
        if words.first() == Some(&"npx") {
            words.remove(0);
        }
        let tool = words.first().copied().unwrap_or_default();
        // esbuild's `--outdir` names the folder it writes (its `--outfile` names one file, and another tool's `-o` may too: Codex
        // review of #137, `tsc -o dist/bundle.js`), so only esbuild's `--outdir` is read
        if tool == "esbuild" {
            let mut i = 0;
            while i < words.len() {
                let w = words[i];
                if let Some(v) = w.strip_prefix("--outdir=") {
                    outs.extend(top(v));
                } else if w == "--outdir" && i + 1 < words.len() {
                    outs.extend(top(words[i + 1]));
                    i += 1;
                }
                i += 1;
            }
        }
        // `sass <input>.scss <output>.css`: the output is a `.css` that follows a `.scss`/`.sass` input, so a flag's
        // separate value (`--load-path dist`) is never taken for it (Codex review of #137)
        if tool == "sass" {
            let words: Vec<&str> = words[1..]
                .iter()
                .map(|w| w.trim_matches(['"', '\'']))
                .collect();
            // the sass options that take their value as the next word: that word is never an input
            const TAKES_VALUE: [&str; 8] = [
                "--load-path",
                "-I",
                "--style",
                "-s",
                "--pkg-importer",
                "--silence-deprecation",
                "--fatal-deprecation",
                "--future-deprecation",
            ];
            for (i, pair) in words.windows(2).enumerate() {
                let (input, output) = (pair[0], pair[1]);
                // a word that starts with `-` is an option, with or without its value after `=`
                if input.starts_with('-')
                    || output.starts_with('-')
                    || (i > 0 && TAKES_VALUE.contains(&words[i - 1]))
                {
                    continue;
                }
                if (input.ends_with(".scss") || input.ends_with(".sass"))
                    && output.ends_with(".css")
                    && Path::new(output)
                        .parent()
                        .is_some_and(|p| !p.as_os_str().is_empty())
                {
                    outs.extend(top(output));
                }
            }
        }
    }
    outs.iter().any(|o| o == name)
}

/// The Vite config files in `dir`: `vite.config.<ext>` and `vite.<name>.config.<ext>`.
fn vite_configs(dir: &Path) -> Vec<PathBuf> {
    const EXTS: [&str; 5] = ["ts", "js", "mjs", "mts", "cjs"];
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    rd.flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
                    n.starts_with("vite.")
                        && n.rsplit_once('.').is_some_and(|(stem, ext)| {
                            EXTS.contains(&ext) && stem.ends_with(".config")
                        })
                })
        })
        .collect()
}

/// Whether a Vite config in `dir` names `rel` (a folder under `dir`) as its `outDir`, quoted on the `outDir` line, so
/// `vite build` with that config writes it again (casement's `src-tauri/watchers-dist`).
fn vite_out_dir(dir: &Path, rel: &str) -> bool {
    if rel.is_empty() {
        return false;
    }
    let quoted: Vec<String> = ['"', '\'', '`']
        .iter()
        .flat_map(|q| [format!("{q}{rel}{q}"), format!("{q}./{rel}{q}")])
        .collect();
    vite_configs(dir).iter().any(|f| {
        std::fs::read_to_string(f).is_ok_and(|text| {
            text.lines()
                .any(|l| l.contains("outDir") && quoted.iter().any(|q| l.contains(q.as_str())))
        })
    })
}

/// Whether `p` is a real folder that holds no file at all: no entries, or only folders that are themselves empty
/// (the same test all the way down). A link, a junction or any file anywhere makes it `false`: such a folder holds
/// something.
pub(crate) fn is_empty_tree(p: &Path) -> bool {
    if !is_real_dir(p) {
        return false;
    }
    let Ok(rd) = std::fs::read_dir(p) else {
        return false;
    };
    rd.into_iter()
        .all(|e| e.is_ok_and(|e| is_empty_tree(&e.path())))
}

/// Build outputs specific to Sounding that are ignored but recreated from tracked sources.
const SOUNDING_BUILD_OUTPUTS: [&str; 3] = ["crates/app/gen", "ui/dist", "ui/tsconfig.tsbuildinfo"];

fn known_ignored_output(path: &str) -> bool {
    let path = path.trim_end_matches('/').replace('\\', "/");
    path == ".scripts"
        || SOUNDING_BUILD_OUTPUTS.contains(&path.as_str())
        || path
            .split('/')
            .any(|component| REGENERABLE.contains(&component))
}

fn ignored_paths(dir: &Path) -> Option<Vec<String>> {
    let r = Repository::open(dir).ok()?;
    let mut o = StatusOptions::new();
    // untracked entries are asked for too (and then filtered out): without them libgit2 does not descend into an
    // untracked folder, and an ignored file inside it (a `.env`) would go unseen and be deleted with the folder
    o.include_untracked(true)
        .recurse_untracked_dirs(true)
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
            .filter(|path| !known_ignored_output(path) && !rebuildable(dir, path))
            .collect()
    })
}

/// What [`apply_cleanup`] will do with a worktree's folder: where its ignored analytics go, and which known build
/// outputs it removes. Decided by [`plan_cleanup`] on the folder at its own path, before anything is touched.
struct Cleanup {
    /// `<main>/.scripts/analytics/<f.name>`, when the worktree has an ignored `.scripts` to archive.
    archive: Option<PathBuf>,
    /// The known build outputs present and ignored, each with whether it is a folder.
    outputs: Vec<(&'static str, bool)>,
}

/// Decides, reading only, what [`apply_cleanup`] will do: the worktree's ignored analytics are moved into the main
/// repository and only known, ignored build outputs are removed. The destination is unique per git worktree
/// (`<main>/.scripts/analytics/<f.name>`); a collision or a link is kept for a person to resolve. It reads the folder
/// at `f.path`, where git still knows it as this worktree, so it runs before [`remove_checkout`] renames it aside.
fn plan_cleanup(repo: &Repository, f: &Feature) -> Result<Cleanup, ProjectError> {
    let checkout = Repository::open(&f.path).map_err(|_| {
        ProjectError::WorktreeKept(format!(
            "no se pudo leer {}: el worktree se queda",
            f.path.display()
        ))
    })?;

    let mut archive = None;
    let scripts = f.path.join(".scripts");
    // a `.scripts` the repository versions is part of the branch, which the remote holds: nothing to archive. An
    // ignored file beside the versioned ones is still caught by `ignored_work` (BUG-151)
    let versioned = checkout.index().is_ok_and(|idx| {
        idx.iter()
            .any(|e| e.path.starts_with(b".scripts/") || e.path == b".scripts")
    });
    if !versioned && std::fs::symlink_metadata(&scripts).is_ok() {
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
            ProjectError::WorktreeKept(
                "el repositorio principal no tiene carpeta; el worktree se queda".to_owned(),
            )
        })?;
        let scripts_root = root.join(".scripts");
        let analytics_root = scripts_root.join("analytics");
        for folder in [&scripts_root, &analytics_root] {
            if std::fs::symlink_metadata(folder).is_ok() && !is_real_dir(folder) {
                return Err(ProjectError::WorktreeKept(format!(
                    "{} no es una carpeta segura para archivar analítica; el worktree se queda",
                    folder.display()
                )));
            }
        }
        let destination = analytics_root.join(&f.name);
        if std::fs::symlink_metadata(&destination).is_ok() {
            return Err(ProjectError::WorktreeKept(format!(
                "{} ya existe; la analítica no se sobrescribió y el worktree se queda",
                destination.display()
            )));
        }
        archive = Some(destination);
    }

    let mut outputs = Vec::new();
    for relative in SOUNDING_BUILD_OUTPUTS {
        let output = f.path.join(relative);
        let Ok(metadata) = std::fs::symlink_metadata(&output) else {
            continue;
        };
        if !checkout
            .status_should_ignore(Path::new(relative))
            .unwrap_or(false)
        {
            return Err(ProjectError::WorktreeKept(format!(
                "{} no está ignorado por git; el worktree se queda",
                output.display()
            )));
        }
        if metadata.is_dir() {
            if !is_real_dir(&output) {
                return Err(ProjectError::WorktreeKept(format!(
                    "{} es un enlace o punto de reanálisis; el worktree se queda",
                    output.display()
                )));
            }
            outputs.push((relative, true));
        } else if metadata.is_file()
            && !metadata.file_type().is_symlink()
            && !is_reparse_point(&metadata)
        {
            outputs.push((relative, false));
        } else {
            return Err(ProjectError::WorktreeKept(format!(
                "{} no es un archivo o carpeta segura de compilación; el worktree se queda",
                output.display()
            )));
        }
    }
    Ok(Cleanup { archive, outputs })
}

/// Does what [`plan_cleanup`] decided, in `dir`: the worktree's folder after [`remove_checkout`] renamed it aside
/// (proving no process holds it), or the folder itself when no aside name could be made.
fn apply_cleanup(c: &Cleanup, dir: &Path) -> Result<(), ProjectError> {
    if let Some(destination) = &c.archive {
        if let Some(analytics_root) = destination.parent() {
            std::fs::create_dir_all(analytics_root).map_err(|source| ProjectError::Io {
                path: analytics_root.to_path_buf(),
                source,
            })?;
        }
        let scripts = dir.join(".scripts");
        std::fs::rename(&scripts, destination).map_err(|source| ProjectError::Io {
            path: scripts,
            source,
        })?;
    }
    for (relative, is_dir) in &c.outputs {
        let output = dir.join(relative);
        let removed = if *is_dir {
            std::fs::remove_dir_all(&output)
        } else {
            std::fs::remove_file(&output)
        };
        removed.map_err(|source| ProjectError::Io {
            path: output,
            source,
        })?;
    }
    Ok(())
}

/// How the branch `name` stands against `base`: whether the base holds its tip (the remote base where it exists, else the local one), and how many
/// commits it has beyond the base on the remote ([`base_ref`]).
fn against_base(repo: &Repository, name: &str, base: &str) -> (bool, usize) {
    // `base_ref` is `origin/<base>` where it exists, else the local base: only that one decides (BUG-91 b)
    let (Ok(b), Ok(t)) = (
        repo.revparse_single(&base_resolved(repo, base))
            .and_then(|o| o.peel_to_commit()),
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

/// Whether the base holds the branch `name` by content though not by ancestry (a squash or a rebase merge made
/// elsewhere): the branch changes at least one path since its merge base with `base`, merging it into `base` in memory
/// gives no conflict, and the merged tree is the tree `base` already has (BUG-109, BUG-139 c). A branch that changes
/// no path (only empty commits) is never held by content. Called only where ancestry did not call the branch merged
/// ([`done`], [`done_branch_only`]); [`against_base`] stays ancestry-only. `earlier` is the tip `base` had before a
/// forced update (BUG-118): the merge then starts from the merge base of the branch and that tip, and `base` is the
/// rewritten one.
fn held_by_content(repo: &Repository, name: &str, base: &str, earlier: Option<Oid>) -> bool {
    let check = || -> Result<bool, git2::Error> {
        let base_commit = repo.revparse_single(base)?.peel_to_commit()?;
        let tip = repo
            .find_branch(name, BranchType::Local)?
            .get()
            .peel_to_commit()?;
        let (base_tree, tip_tree) = (base_commit.tree()?, tip.tree()?);
        let since = repo.find_commit(repo.merge_base(base_commit.id(), tip.id())?)?;
        let touched = repo.diff_tree_to_tree(Some(&since.tree()?), Some(&tip_tree), None)?;
        if touched.deltas().len() == 0 {
            return Ok(false);
        }
        let ancestor = match earlier {
            Some(e) => repo.find_commit(repo.merge_base(e, tip.id())?)?,
            None => since,
        };
        let changes = repo.diff_tree_to_tree(Some(&ancestor.tree()?), Some(&tip_tree), None)?;
        // A path the branch added and the base holds, changed there afterwards, is an add/add conflict against the
        // merge base. The merge base the test uses carries the branch's version of such a path, so that later change
        // merges as one side's edit; a path the base lacks stays out and shows up as a difference. A path is seeded
        // only when the base's history since the ancestor held the branch's exact blob at it (a squash commit does);
        // a path the base added on its own with other content is not seeded, so it conflicts and the branch is kept.
        let history_holds = |path: &Path, blob: Oid| -> Result<bool, git2::Error> {
            let mut walk = repo.revwalk()?;
            walk.push(base_commit.id())?;
            walk.hide(ancestor.id())?;
            for id in walk {
                let tree = repo.find_commit(id?)?.tree()?;
                if tree.get_path(path).is_ok_and(|e| e.id() == blob) {
                    return Ok(true);
                }
            }
            Ok(false)
        };
        let mut seed = git2::Index::new()?;
        seed.read_tree(&ancestor.tree()?)?;
        for delta in changes
            .deltas()
            .filter(|d| d.status() == git2::Delta::Added)
        {
            let Some(path) = delta.new_file().path() else {
                continue;
            };
            if let (Ok(held), Ok(mine)) = (base_tree.get_path(path), tip_tree.get_path(path))
                && held.kind() == mine.kind()
                && history_holds(path, mine.id())?
            {
                seed.add(&git2::IndexEntry {
                    ctime: git2::IndexTime::new(0, 0),
                    mtime: git2::IndexTime::new(0, 0),
                    dev: 0,
                    ino: 0,
                    mode: u32::try_from(mine.filemode()).unwrap_or(0o100_644),
                    uid: 0,
                    gid: 0,
                    file_size: 0,
                    id: mine.id(),
                    flags: 0,
                    flags_extended: 0,
                    path: path.to_string_lossy().replace('\\', "/").into_bytes(),
                })?;
            }
        }
        let seeded = repo.find_tree(seed.write_tree_to(repo)?)?;
        let mut merged = repo.merge_trees(&seeded, &base_tree, &tip_tree, None)?;
        if merged.has_conflicts() {
            return Ok(false);
        }
        Ok(merged.write_tree_to(repo)? == base_tree.id())
    };
    check().unwrap_or(false)
}

/// The line `done` gives for a branch the base holds by content whose remote branch no longer holds its tip.
fn content_kept_line(repo: &Repository, branch: &str, base: &str) -> String {
    format!(
        "la rama {branch} ya está en {} por contenido (squash) y origin ya no tiene su punta: se queda",
        base_ref(repo, base)
    )
}

/// The linked worktrees of `repo`, each with its branch and how it stands.
///
/// # Errors
/// Fails when git cannot list them.
pub fn list(repo: &Repository) -> Result<Vec<Feature>, ProjectError> {
    let base = base_branch(repo);
    let mut out = Vec::new();
    for name in repo.worktrees()?.iter().flatten() {
        out.extend(read_one(repo, &base, name));
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

/// Whether `repo` has a worktree [`matches_name`] accepts for `name`. Only one whose git id or folder could be that
/// name is read: reading a worktree asks git for its uncommitted files, and this is asked of every indexed repository.
///
/// # Errors
/// Fails when git cannot list them.
pub fn has_named(repo: &Repository, name: &str) -> Result<bool, ProjectError> {
    let mut base = None;
    for id in repo.worktrees()?.iter().flatten() {
        let folder = repo.find_worktree(id).ok().is_some_and(|w| {
            w.path()
                .file_name()
                .is_some_and(|n| n.to_string_lossy() == name)
        });
        if !(folder || id.ends_with(name)) {
            continue;
        }
        let base = base.get_or_insert_with(|| base_branch(repo));
        if read_one(repo, base, id).is_some_and(|f| matches_name(&f, name)) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The linked worktree `name` as it stands now, judged against `base`; `None` when git does not know it.
fn read_one(repo: &Repository, base: &str, name: &str) -> Option<Feature> {
    let wt = repo.find_worktree(name).ok()?;
    let path = wt.path().to_path_buf();
    let missing = !path.exists();
    let leftover = !missing && is_empty_tree(&path);
    let branch = if missing || leftover {
        None
    } else {
        Repository::open(&path)
            .ok()
            .and_then(|r| r.head().ok().and_then(|h| h.shorthand().map(str::to_owned)))
    };
    let (merged, ahead) = branch
        .as_deref()
        .map_or((false, 0), |b| against_base(repo, b, base));
    let (pushed, gone) = branch
        .as_deref()
        .map_or((false, false), |b| crate::janitor::on_remote(repo, b));
    Some(Feature {
        pushed,
        gone,
        name: name.to_owned(),
        dirty: if missing || leftover {
            None
        } else {
            dirty_files(&path)
        },
        path,
        branch,
        missing,
        leftover,
        merged,
        ahead,
    })
}

/// Reads the worktree `listed` again, just before its folder goes, and says why it stays when what it was judged on
/// no longer stands (BUG-47): git no longer knows it, it is on another branch, the branch is not at `tip` (the one
/// read with the listing), or `holds` refuses its state as it is now. `None` lets the removal go on. «Pushed» is
/// read from the local remote-tracking reference: the remote itself is not asked.
pub(crate) fn changed_since_listed(
    repo: &Repository,
    listed: &Feature,
    tip: Option<Oid>,
    holds: impl Fn(&Feature) -> bool,
) -> Option<String> {
    let same = read_one(repo, &base_branch(repo), &listed.name).is_some_and(|now| {
        now.branch == listed.branch
            && now
                .branch
                .as_deref()
                .and_then(|b| crate::janitor::tip_of(repo, b))
                == tip
            && holds(&now)
    });
    (!same).then(|| {
        format!(
            "{} cambió desde que se leyó: el worktree no se quitó",
            listed.path.display()
        )
    })
}

/// Why the folder of `f` may not go yet, when it may not: uncommitted files, or ignored files no build makes again.
/// `None` means the folder holds nothing a build or a checkout would not bring back; this is [`done`]'s rule, and
/// the janitor's `--worktrees` uses it as it is.
pub(crate) fn keep_reason(f: &Feature) -> Option<String> {
    if f.leftover {
        return None; // holds no file: nothing to keep
    }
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
/// The order is: rename the folder aside first ([`rename_aside`]; a holder refuses it and nothing was touched,
/// [`ProjectError::Held`]), then archive the analytics and clean build outputs from the renamed folder, then delete
/// it; on any failure after the rename the folder is renamed back ([`rename_back`]).
///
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
    // git refuses to prune a locked worktree, but only after its folder would be gone (BUG-213)
    if let Some(why) = crate::janitor::locked_by_other(repo, &f.name) {
        return Err(ProjectError::WorktreeKept(format!(
            "{} está bloqueado{}: el worktree se queda",
            f.path.display(),
            if why.is_empty() {
                String::new()
            } else {
                format!(" ({why})")
            }
        )));
    }
    if f.leftover {
        return clear_leftover(repo, f);
    }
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
        // decided on the folder where git still knows it as this worktree, before anything is touched
        let cleanup = plan_cleanup(repo, f)?;
        leave_folder(repo, &f.path);
        // nothing is archived, cleaned or deleted in place: only from the renamed folder, and any failure puts it back
        let aside = rename_aside(&f.path)?;
        if let Err(e) = apply_cleanup(&cleanup, &aside) {
            rename_back(&aside, &f.path)?;
            return Err(e);
        }
        if let Err(e) = remove_all(&aside) {
            rename_back(&aside, &f.path)?;
            return Err(e);
        }
    }
    let wt = repo.find_worktree(&f.name)?;
    // only Sounding's own lock can still be there
    if matches!(wt.is_locked(), Ok(git2::WorktreeLockStatus::Locked(_))) {
        wt.unlock()?;
    }
    wt.prune(None)?;
    Ok(())
}

/// Deletes the local branch `name` of a feature that ended, its tip written first to the janitor's log (class
/// `done`): `git branch <name> <tip>` brings it back.
///
/// # Errors
/// The branch cannot be read or deleted, or the line cannot be written; then it stays.
fn delete_ended(repo: &Repository, name: &str) -> Result<(), ProjectError> {
    let mut branch = repo.find_branch(name, BranchType::Local)?;
    let tip = branch.get().peel_to_commit()?.id().to_string();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX));
    crate::janitor::write_log(repo.commondir(), now, &tip, "done", name).map_err(|source| {
        ProjectError::Io {
            path: repo.commondir().join("sounding-janitor.log"),
            source,
        }
    })?;
    branch.delete()?;
    Ok(())
}

/// Proves the folder `path` can go (BUG-73) by renaming it to a sibling name in the same parent (never another
/// drive): a process that holds the folder (a working directory, an open file) refuses the rename, and that refusal
/// stops [`remove_checkout`] before anything was touched ([`ProjectError::Held`]). Returns the renamed folder. When
/// no free aside name can be made (no parent, or every name tried is taken) nothing is touched and the folder stays
/// ([`ProjectError::WorktreeKept`]): the folder is never cleaned or deleted in place.
fn rename_aside(path: &Path) -> Result<PathBuf, ProjectError> {
    const TRIES: u32 = 100;
    let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
        return Err(ProjectError::WorktreeKept(format!(
            "{} no tiene carpeta padre donde apartarla: no se tocó nada",
            path.display()
        )));
    };
    let base = format!(
        ".{}.sounding-removing-{}",
        name.to_string_lossy(),
        std::process::id()
    );
    let Some(aside) = (0..TRIES)
        .map(|n| {
            if n == 0 {
                parent.join(&base)
            } else {
                parent.join(format!("{base}-{n}"))
            }
        })
        .find(|p| !p.exists())
    else {
        return Err(ProjectError::WorktreeKept(format!(
            "{}: los {TRIES} nombres para apartarla ya existen junto a ella: no se tocó nada",
            path.display()
        )));
    };
    std::fs::rename(path, &aside).map_err(|e| ProjectError::Held {
        path: path.to_path_buf(),
        holders: crate::holders::describe(&crate::holders::holders(path)),
        why: e.to_string(),
    })?;
    Ok(aside)
}

/// Moves Sounding's own working directory out of `folder` (when it is that folder or inside it) to the main
/// repository's workdir, so Sounding itself never holds the folder it is about to remove. Best effort.
fn leave_folder(repo: &Repository, folder: &Path) {
    let Ok(cwd) = std::env::current_dir() else {
        return;
    };
    if !cwd.starts_with(folder) {
        return;
    }
    if let Some(home) = repo.workdir() {
        let _ = std::env::set_current_dir(home);
    }
}

/// Undoes [`rename_aside`]: the folder keeps its own name with whatever was not deleted, so the worktree record
/// still points at it.
fn rename_back(aside: &Path, path: &Path) -> Result<(), ProjectError> {
    std::fs::rename(aside, path).map_err(|back| ProjectError::Io {
        path: aside.to_path_buf(),
        source: std::io::Error::new(
            back.kind(),
            format!(
                "no se pudo devolver la carpeta a {}: {back}",
                path.display()
            ),
        ),
    })
}

fn remove_all(path: &Path) -> Result<(), ProjectError> {
    std::fs::remove_dir_all(path).map_err(|source| ProjectError::Io {
        path: path.to_path_buf(),
        source,
    })
}

/// Removes the empty folder of a half-finished removal and prunes its record. The folder is checked again just
/// before: a file in it keeps it ([`ProjectError::WorktreeKept`]). When it cannot be removed (a process holds it) the
/// record stays and the error is [`ProjectError::LeftoverHeld`]: the folder is empty and harmless.
fn clear_leftover(repo: &Repository, f: &Feature) -> Result<(), ProjectError> {
    if !is_empty_tree(&f.path) {
        return Err(ProjectError::WorktreeKept(format!(
            "{} ya no está vacía: se queda",
            f.path.display()
        )));
    }
    leave_folder(repo, &f.path);
    if let Err(e) = std::fs::remove_dir_all(&f.path) {
        return Err(ProjectError::LeftoverHeld {
            path: f.path.clone(),
            holders: crate::holders::describe(&crate::holders::holders(&f.path)),
            why: e.to_string(),
        });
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
    /// What was removed was the empty leftover of an earlier removal that failed half way (`resto vacío`), and its
    /// record was pruned.
    pub cleared_leftover: bool,
    pub deleted_branch: Option<String>,
    /// Why something was kept; empty when everything went.
    pub kept: Vec<String>,
    /// No worktree answered to the name: only its branch was judged (an earlier `--done` removed the folder).
    pub branch_only: bool,
    /// A process holds the folder: nothing was deleted, and the folder, its record and its branch stay (BUG-150 a).
    /// A finished one is also locked with [`crate::janitor::HELD_LOCK`] (BUG-217).
    pub held: bool,
    /// The worktree's branch, when it has one.
    pub branch: Option<String>,
}

/// Ends the feature worktree named `name` (its git name, or the feature name it was started with): removes its folder
/// when nothing in it is uncommitted, and deletes its branch when the base holds the branch's tip. Nothing that is not
/// held elsewhere is removed: an uncommitted file keeps the folder, an unmerged commit keeps the branch.
///
/// A finished worktree ([`Feature::finished`]) whose folder a process holds is locked with
/// [`crate::janitor::HELD_LOCK`], so it does not stop another one from being opened; a later `done` or `--finish`
/// takes it once the folder is free (BUG-217).
///
/// # Errors
/// Fails when no such worktree exists, when two or more answer to `name`, or git fails.
pub fn done(repo: &Repository, name: &str) -> Result<Done, ProjectError> {
    done_against(repo, name, None)
}

/// [`done`] when `origin/<base>` was rewritten by a forced update: `earlier` is the tip it had before, and a branch the
/// rewritten base holds by content is judged from the merge base of the branch and that tip (BUG-118). Nothing is
/// pulled, merged or moved.
///
/// # Errors
/// Fails when no such worktree exists or git fails.
pub fn done_against(
    repo: &Repository,
    name: &str,
    earlier: Option<Oid>,
) -> Result<Done, ProjectError> {
    let all = list(repo)?;
    let Some(f) = named(&all, name)? else {
        return done_branch_only(repo, name, earlier);
    };
    // the tip as listed: `f.merged`, which decides below whether the branch goes, was judged on it
    let tip = f
        .branch
        .as_deref()
        .and_then(|b| crate::janitor::tip_of(repo, b));
    let mut out = Done {
        worktree: f.name.clone(),
        removed_folder: false,
        cleared_leftover: false,
        deleted_branch: None,
        kept: Vec::new(),
        branch_only: false,
        held: false,
        branch: f.branch.clone(),
    };
    if f.leftover {
        match remove_checkout(repo, f) {
            Ok(()) => {
                out.removed_folder = true;
                out.cleared_leftover = true;
            }
            Err(e @ ProjectError::LeftoverHeld { .. }) => {
                out.held = true;
                out.kept.push(e.to_string());
            }
            Err(e @ ProjectError::WorktreeKept(_)) => {
                out.kept.push(e.to_string());
            }
            Err(e) => return Err(e),
        }
        return Ok(out);
    }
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
    // a commit or a switch since the listing: the branch must not be ended on what was read before it (BUG-47).
    // Uncommitted and ignored files are read again by `remove_checkout`
    let still = |now: &Feature| !f.merged || now.merged;
    if let Some(why) = changed_since_listed(repo, f, tip, still) {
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
        // a process holds the folder: nothing was deleted
        Err(e @ ProjectError::Held { .. }) => {
            out.held = true;
            let mut line = e.to_string();
            // only a finished one: an unfinished worktree still counts as open (BUG-217)
            if f.finished() {
                match crate::janitor::lock_for_holder(repo, &f.name) {
                    Ok(()) => line.push_str(
                        "; queda bloqueado y ya no impide abrir otro: lo quita el próximo --done o --finish cuando se libere",
                    ),
                    Err(e) => line = format!("{line}; tampoco se pudo bloquear: {e}"),
                }
            }
            out.kept.push(line);
            return Ok(out);
        }
        Err(e) => return Err(e),
    }
    if let Some(b) = &f.branch {
        let base_at = base_resolved(repo, &base_branch(repo));
        let by_content = !f.merged && held_by_content(repo, b, &base_at, earlier);
        if f.merged || (by_content && crate::janitor::origin_holds(repo, b)) {
            delete_ended(repo, b)?;
            out.deleted_branch = Some(b.clone());
        } else if by_content {
            out.kept
                .push(content_kept_line(repo, b, &base_branch(repo)));
        } else {
            out.kept.push(format!(
                "la rama {b} tiene {} commits que {} no tiene: se queda",
                f.ahead,
                base_ref(repo, &base_branch(repo))
            ));
        }
    }
    Ok(out)
}

/// `done` when no worktree answers to `name` (wave 4 item 4.2, BUG-127 b): an earlier `--done` removed the folder and
/// kept the branch, and the merge came later. The local branch the name means (`<kind>/<name>`, the only branch that
/// ends in `/<name>`) is ended by [`done_branch`]; two or more are listed and none is ended.
fn done_branch_only(
    repo: &Repository,
    name: &str,
    earlier: Option<Oid>,
) -> Result<Done, ProjectError> {
    let tail = format!("/{name}");
    let mut found: Vec<String> = repo
        .branches(Some(BranchType::Local))?
        .flatten()
        .filter_map(|(b, _)| b.name().ok().flatten().map(str::to_owned))
        .filter(|n| n.ends_with(&tail))
        .collect();
    found.sort();
    let branch = match found.len() {
        0 => {
            return Err(git2::Error::from_str(&format!(
                "no hay un worktree «{name}» ni una rama que termine en /{name}"
            ))
            .into());
        }
        1 => found.remove(0),
        _ => {
            return Err(git2::Error::from_str(&format!(
                "no hay un worktree «{name}» y hay varias ramas con ese nombre: {}; ninguna se tocó",
                found.join(", ")
            ))
            .into());
        }
    };
    let mut out = done_branch(repo, &branch, earlier)?;
    out.worktree = name.to_owned();
    Ok(out)
}

/// Ends the local branch `branch`, named whole, that has no folder of its own to remove: it is deleted when the base
/// holds it, and kept with its line when it does not or when a worktree has it checked out.
///
/// # Errors
/// `branch` is the one the main checkout is on or the base, which are never deleted, or git fails.
pub fn done_branch(
    repo: &Repository,
    branch: &str,
    earlier: Option<Oid>,
) -> Result<Done, ProjectError> {
    // the checked-out branch of the main checkout is never deleted
    if repo
        .head()
        .ok()
        .and_then(|h| h.shorthand().map(str::to_owned))
        .is_some_and(|h| h == branch)
    {
        return Err(git2::Error::from_str(&format!(
            "la rama {branch} es la del checkout principal: no se borra"
        ))
        .into());
    }
    let base = base_branch(repo);
    // the base itself is never ended here (Codex review of #138)
    if branch == base {
        return Err(
            git2::Error::from_str(&format!("la rama {branch} es la base: no se borra")).into(),
        );
    }
    let mut out = Done {
        worktree: branch.to_owned(),
        removed_folder: false,
        cleared_leftover: false,
        deleted_branch: None,
        kept: Vec::new(),
        branch_only: true,
        held: false,
        branch: Some(branch.to_owned()),
    };
    // a worktree of another name may have it: deleting it would leave that folder on no branch
    if crate::janitor::checked_out(repo)
        .iter()
        .any(|b| b == branch)
    {
        out.kept.push(format!(
            "la rama {branch} está puesta en un worktree: se queda"
        ));
        return Ok(out);
    }
    let (merged, ahead) = against_base(repo, branch, &base);
    let by_content = !merged && held_by_content(repo, branch, &base_resolved(repo, &base), earlier);
    if merged || (by_content && crate::janitor::origin_holds(repo, branch)) {
        delete_ended(repo, branch)?;
        out.deleted_branch = Some(branch.to_owned());
    } else if by_content {
        out.kept.push(content_kept_line(repo, branch, &base));
    } else {
        out.kept.push(format!(
            "la rama {branch} tiene {ahead} commits que {} no tiene: se queda",
            base_ref(repo, &base)
        ));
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

    #[test]
    fn a_folder_another_windows_account_owns_is_named_with_the_two_ways_to_use_it() {
        // wave 2 item 2.2 (BUG-87): libgit2's text for code Owner, built the way libgit2 builds it
        let e = git2::Error::new(
            git2::ErrorCode::Owner,
            git2::ErrorClass::Config,
            "repository path 'B:/platform' is not owned by current user",
        );
        assert_eq!(e.code(), git2::ErrorCode::Owner);
        let text = other_owner_message(Path::new(r"B:\platform"), Some("dyamm"));
        assert!(
            text.contains(r"B:\platform es de otra cuenta de Windows, no de dyamm"),
            "{text}"
        );
        assert!(
            text.contains("`git config --global --add safe.directory \"B:/platform\"`"),
            "{text}"
        );
        assert!(text.contains("tomar la propiedad de la carpeta"), "{text}");
        let anon = other_owner_message(Path::new(r"B:\platform"), None);
        assert!(anon.contains("no de esta cuenta"), "{anon}");
        assert!(!text.contains("class=Config"), "{text}");
    }

    #[test]
    fn a_folder_the_packages_build_script_writes_is_rebuildable() {
        // wave 3 item 3.1 (BUG-130): the build scripts of specs' lumi/core/web packages, as they are on
        // feat/harness-learning
        let root = scratch("build-script");
        let pkg = |dir: &str, build: &str| {
            let d = root.join(dir);
            fs::create_dir_all(d.join("dist")).expect("dist");
            fs::create_dir_all(d.join("vendor")).expect("vendor");
            fs::write(
                d.join("package.json"),
                format!("{{\"scripts\":{{\"build\":{}}}}}", serde_json::json!(build)),
            )
            .expect("package.json");
        };
        pkg(
            "web/page",
            "esbuild src/snapshot.ts src/act.ts --bundle --format=esm --target=es2022 --outdir=dist",
        );
        pkg(
            "web/panel",
            "sass --no-source-map src/panel.scss dist/panel.css && sass --no-source-map src/team.scss dist/team.css",
        );
        pkg("web/vendor-in", "esbuild vendor/x.js --outdir=out");
        pkg("web/plain", "tsc");
        // Codex review of #137: a sass `--load-path` value is not an output, and `-o` of another tool names a file
        pkg("web/loadpath", "sass --load-path dist dist/theme.scss");
        pkg("web/tsc-o", "tsc -o dist/bundle.js");
        pkg(
            "web/esb-file",
            "esbuild src/x.ts -o dist/bundle.js --outfile=dist/b.js",
        );
        assert!(!rebuildable(&root, "web/esb-file/dist/"));
        assert!(!rebuildable(&root, "web/loadpath/dist/"));
        assert!(!rebuildable(&root, "web/tsc-o/dist/"));
        assert!(rebuildable(&root, "web/page/dist/"));
        assert!(rebuildable(&root, "web/panel/dist/"));
        // a dist no build script names stays work
        assert!(!rebuildable(&root, "web/plain/dist/"));
        // a folder named only as an input stays work
        assert!(!rebuildable(&root, "web/vendor-in/vendor/"));
        let _ = fs::remove_dir_all(root);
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

    #[test]
    fn a_file_modified_only_in_its_line_endings_is_not_uncommitted_work() {
        // BUG-167: a fresh worktree showed ` M cli/tests/.gitattributes`, `git diff --ignore-cr-at-eol` was empty,
        // and `--done` kept it for «1 archivos sin commit»
        let base = scratch("crlf");
        let dir = base.join("app");
        fs::create_dir_all(&dir).expect("mkdir");
        let repo = Repository::init(&dir).expect("init");
        repo.config()
            .expect("config")
            .set_bool("core.autocrlf", false)
            .expect("autocrlf");
        commit(&repo, &dir, "a.txt", "one\r\ntwo\r\n");
        commit(&repo, &dir, ".gitattributes", "a.txt text eol=lf\n");
        // the same bytes written again: git now reads the file through the attribute and calls it modified
        std::thread::sleep(std::time::Duration::from_millis(1100));
        fs::write(dir.join("a.txt"), "one\r\ntwo\r\n").expect("rewrite");
        let status = std::process::Command::new("git")
            .arg("-C")
            .arg(&dir)
            .args(["status", "--porcelain=v1"])
            .output()
            .expect("git status");
        assert!(
            String::from_utf8_lossy(&status.stdout).contains(" M a.txt"),
            "precondition: git calls it modified"
        );
        assert_eq!(dirty_count(&repo), Some(0));
        fs::write(dir.join("a.txt"), "one\r\nthree\r\n").expect("edit");
        assert_eq!(dirty_count(&repo), Some(1), "a real change still counts");
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn the_uncommitted_paths_are_the_changed_and_the_untracked_ones() {
        // BUG-143: the skipped base checkout is named by its file
        let base = scratch("paths");
        let dir = base.join("app");
        fs::create_dir_all(&dir).expect("mkdir");
        let repo = Repository::init(&dir).expect("init");
        repo.config()
            .expect("config")
            .set_bool("core.autocrlf", false)
            .expect("autocrlf");
        commit(&repo, &dir, "a.txt", "one\n");
        commit(&repo, &dir, "eol.txt", "one\r\ntwo\r\n");
        commit(&repo, &dir, ".gitattributes", "eol.txt text eol=lf\n");
        std::thread::sleep(std::time::Duration::from_millis(1100));
        fs::write(dir.join("eol.txt"), "one\r\ntwo\r\n").expect("rewrite");
        fs::write(dir.join("a.txt"), "changed\n").expect("edit");
        fs::write(dir.join("new file.txt"), "x\n").expect("untracked");
        let mut paths = uncommitted_paths(&repo).expect("paths");
        paths.sort();
        assert_eq!(
            paths,
            ["a.txt", "new file.txt"],
            "no quotes, no line endings"
        );
        assert_eq!(dirty_count(&repo), Some(2));

        // a changed file another process holds: the state is unreadable and the file is named (BUG-146)
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt as _;
            let _hold = fs::OpenOptions::new()
                .read(true)
                .share_mode(0)
                .open(dir.join("a.txt"))
                .expect("hold");
            let why = uncommitted_paths(&repo).expect_err("unreadable");
            assert!(why.contains("no se pudo abrir a.txt"), "{why}");
            assert_eq!(dirty_count(&repo), None);
        }
        let _ = fs::remove_dir_all(base);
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
    fn a_fresh_worktree_under_autocrlf_counts_no_uncommitted_files() {
        let base = scratch("autocrlf");
        let (dir, repo) = main_repo(&base);
        repo.config()
            .expect("config")
            .set_bool("core.autocrlf", true)
            .expect("autocrlf");
        commit(&repo, &dir, "notes.txt", "one\ntwo\nthree\nfour\n");
        let f = start_kind(&repo, "crlf", "fix", None, &base.join("wts")).expect("start");
        assert_eq!(dirty_files(&f.path), Some(0));
        fs::write(f.path.join("new.txt"), "x\n").expect("write");
        assert_eq!(dirty_files(&f.path), Some(1));
        let _ = fs::remove_dir_all(base);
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
            leftover: false,
        };
        assert!(matches_name(&feature, "motus-fixture"));
        assert!(matches_name(&feature, "team-a_repo-one_motus-fixture"));
        assert!(matches_name(&feature, &feature.name));
        assert!(!matches_name(&feature, "another-feature"));
        // the end of a longer name is another feature (BUG-200)
        assert!(!matches_name(&feature, "fixture"));
    }

    /// BUG-222: the question asked of every indexed repository answers as [`matches_name`] over the whole list does.
    #[test]
    fn a_repository_says_whether_it_has_a_worktree_of_a_name() {
        let base = scratch("has-named");
        let (_dir, repo) = main_repo(&base);
        let at = repo.head().expect("head").peel_to_commit().expect("commit");
        // in the last one the git id and the folder differ
        for (id, folder, branch) in [
            ("o_app_login", "o_app_login", "feat/login"),
            ("o_app_sso-token", "o_app_sso-token", "feat/sso-token"),
            ("record", "o_app_moved", "feat/moved"),
        ] {
            let b = repo
                .branch(branch, &at, false)
                .expect("branch")
                .into_reference();
            let mut opts = git2::WorktreeAddOptions::new();
            opts.reference(Some(&b));
            repo.worktree(id, &base.join(folder), Some(&opts))
                .expect("worktree");
        }
        let all = list(&repo).expect("list");
        for (name, has) in [
            ("login", true),
            ("o_app_login", true),
            ("o_app_moved", true),
            ("record", true),
            ("token", false),
            ("gin", false),
            ("nobody", false),
            ("", false),
        ] {
            assert_eq!(has_named(&repo, name).expect(name), has, "{name}");
            assert_eq!(all.iter().any(|f| matches_name(f, name)), has, "{name}");
        }
        drop(at);
        drop(repo);
        let _ = fs::remove_dir_all(base);
    }

    /// BUG-200: two worktrees answer to one name, or one only ends in it: `--done` ends none of them, and the whole
    /// name of a folder ends that one.
    #[test]
    fn done_never_picks_among_worktrees_of_one_name_nor_a_longer_name() {
        let base = scratch("same-name");
        let (dir, repo) = main_repo(&base);
        let at = repo.head().expect("head").peel_to_commit().expect("commit");
        for (folder, branch) in [
            ("o_app_login", "docs/login"),
            ("o_app_x_login", "fix/login"),
            ("o_app_sso-token", "feat/sso-token"),
        ] {
            let b = repo
                .branch(branch, &at, false)
                .expect("branch")
                .into_reference();
            let mut opts = git2::WorktreeAddOptions::new();
            opts.reference(Some(&b));
            repo.worktree(folder, &base.join(folder), Some(&opts))
                .expect("worktree");
        }
        let e = done(&repo, "login").expect_err("two answer").to_string();
        assert!(
            e.contains("o_app_login") && e.contains("o_app_x_login"),
            "{e}"
        );
        assert!(done(&repo, "token").is_err());
        for folder in ["o_app_login", "o_app_x_login", "o_app_sso-token"] {
            assert!(base.join(folder).exists(), "{folder}");
        }

        let d = done(&repo, "o_app_x_login").expect("done");
        assert!(
            d.removed_folder && !base.join("o_app_x_login").exists(),
            "{d:#?}"
        );
        assert!(base.join("o_app_login").exists() && dir.exists(), "{d:#?}");
        let _ = fs::remove_dir_all(base);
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

    #[test]
    fn a_feature_starts_from_the_remote_base_not_from_a_local_base_ahead_of_it() {
        let base = scratch("from-origin");
        let (dir, repo) = main_repo(&base);
        let published = repo.head().expect("head").peel_to_commit().expect("c").id();
        repo.reference("refs/remotes/origin/main", published, true, "t")
            .expect("ref");
        commit(&repo, &dir, "local.txt", "nobody pushed this\n");
        let local = repo.head().expect("head").peel_to_commit().expect("c").id();
        assert_ne!(local, published);

        let f = start_kind(&repo, "one", "fix", None, &base.join("wts")).expect("start");
        let tip = |b: &str| {
            repo.find_branch(b, BranchType::Local)
                .expect("b")
                .get()
                .peel_to_commit()
                .expect("c")
                .id()
        };
        assert_eq!(
            tip("fix/one"),
            published,
            "the local-only commit is not carried"
        );
        assert_eq!(base_ref(&repo, "main"), "origin/main");

        // one commit of the feature: one ahead of origin/main, whatever the local main holds
        let wt = Repository::open(&f.path).expect("wt");
        commit(&wt, &f.path, "f.txt", "feature\n");
        let (merged, ahead) = against_base(&repo, "fix/one", "main");
        assert!(!merged);
        assert_eq!(ahead, 1, "counted against origin/main");

        // --from <branch> starts at the remote's tip when the remote holds it (BUG-91 a)
        let g = start_kind(&repo, "two", "fix", Some("main"), &base.join("wts")).expect("start");
        assert_eq!(tip("fix/two"), published);
        // --from <commit id> is taken as given
        let h = start_kind(
            &repo,
            "three",
            "fix",
            Some(&local.to_string()),
            &base.join("wts"),
        )
        .expect("start");
        assert_eq!(tip("fix/three"), local);
        drop((wt, g, h));
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn without_a_remote_base_the_local_one_is_used() {
        let base = scratch("no-origin");
        let (_dir, repo) = main_repo(&base);
        assert_eq!(base_ref(&repo, "main"), "main");
        let head = repo.head().expect("head").peel_to_commit().expect("c").id();
        start_kind(&repo, "one", "fix", None, &base.join("wts")).expect("start");
        let tip = repo
            .find_branch("fix/one", BranchType::Local)
            .expect("b")
            .get()
            .peel_to_commit()
            .expect("c")
            .id();
        assert_eq!(tip, head);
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
    fn a_pushed_worktree_is_open_until_the_base_holds_its_branch() {
        // BUG-122: every turn ends pushed, so «pushed and clean» read as finished a worktree still being worked on;
        // any session's `--finish` could take its folder, and it closed the repository to other branches
        let base = scratch("pushed-open");
        let (dir, repo) = main_repo(&base);
        let root = base.join("wts");
        let f = start(&repo, "one", None, &root).expect("start");
        let wt = Repository::open(&f.path).expect("open");
        commit(&wt, &f.path, "b.txt", "work\n");
        drop(wt);
        pushed(&repo, "feat/one");
        let one = &list(&repo).expect("list")[0];
        assert!(one.pushed && one.delivered() && !one.finished(), "{one:#?}");
        assert_eq!(one.state(), "abierto");
        let acts = crate::janitor::finish(&dir, 0).expect("finish");
        assert!(acts.done.is_empty() && f.path.exists(), "{acts:#?}");
        start(&repo, "two", None, &root).expect("a pushed worktree does not close the repository");

        // the base takes the branch (a merged pull request): now it is finished and `--finish` takes it
        let tip = repo
            .find_branch("feat/one", BranchType::Local)
            .expect("branch")
            .get()
            .peel_to_commit()
            .expect("tip")
            .id();
        repo.reference("refs/remotes/origin/main", tip, true, "merged")
            .expect("ref");
        let merged = list(&repo).expect("list");
        let one = merged
            .iter()
            .find(|w| w.branch.as_deref() == Some("feat/one"))
            .expect("one");
        assert!(one.merged && one.finished(), "{one:#?}");
        let acts = crate::janitor::finish(&dir, 0).expect("finish");
        assert!(!f.path.exists(), "{acts:#?}");
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn the_owner_may_finish_a_pushed_worktree_by_name() {
        let base = scratch("named-pushed");
        let (dir, repo) = main_repo(&base);
        let root = base.join("wts");
        let f = start(&repo, "one", None, &root).expect("start");
        let wt = Repository::open(&f.path).expect("open");
        commit(&wt, &f.path, "b.txt", "work\n");
        drop(wt);
        pushed(&repo, "feat/one");
        let acts = crate::janitor::finish_named(&dir, "one", 0).expect("finish one");
        assert!(!f.path.exists(), "{acts:#?}");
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

    #[cfg(windows)]
    #[test]
    fn a_finished_worktree_a_process_holds_is_locked_and_does_not_close_the_repository() {
        // BUG-121: motus's merged worktree was held by a process; `--finish` could not remove it and every new
        // branch of the repository was refused because of it
        use std::os::windows::fs::OpenOptionsExt as _;
        let base = scratch("held-open");
        let (dir, repo) = main_repo(&base);
        let root = base.join("wts");
        let f = start(&repo, "one", None, &root).expect("start");
        pushed(&repo, "feat/one");
        assert!(list(&repo).expect("list")[0].finished());
        let hold = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(f.path.join("a.txt"))
            .expect("hold");

        let acts = crate::janitor::finish(&dir, 0).expect("finish");
        assert!(acts.done.iter().all(|a| a.class != "worktree"), "{acts:#?}");
        assert!(
            acts.refused
                .iter()
                .any(|r| r.reason.contains("queda bloqueado")),
            "{acts:#?}"
        );
        assert!(f.path.join("a.txt").is_file(), "nothing deleted while held");
        let status = repo
            .find_worktree(&f.name)
            .expect("wt")
            .is_locked()
            .expect("lock");
        assert_eq!(
            status,
            git2::WorktreeLockStatus::Locked(Some(crate::janitor::HELD_LOCK.to_owned()))
        );
        let v = consult(&repo, "two", "feat", None, &root).expect("consult");
        assert_eq!(
            v.refusal, None,
            "the held one no longer closes the repository"
        );

        // freed: the next finish lifts Sounding's lock and removes it
        drop(hold);
        let acts = crate::janitor::finish(&dir, 0).expect("finish");
        assert!(acts.done.iter().any(|a| a.class == "worktree"), "{acts:#?}");
        assert!(!f.path.exists());
        let _ = fs::remove_dir_all(base);
    }

    #[cfg(windows)]
    #[test]
    fn done_locks_a_finished_worktree_a_process_holds_and_ends_it_once_free() {
        // BUG-217: `--done` left the held worktree unlocked, so the repository was closed to every new branch
        let base = scratch("done-held");
        let (_dir, repo) = main_repo(&base);
        let root = base.join("wts");
        let f = start(&repo, "one", None, &root).expect("start");
        pushed(&repo, "feat/one");
        assert!(list(&repo).expect("list")[0].finished());
        // held like a process whose working directory it is
        let handle = hold(&f.path, true);

        // twice: a second `done` while still held keeps the lock it finds
        for _ in 0..2 {
            let d = done(&repo, "one").expect("done");
            assert!(
                d.held && !d.removed_folder && d.deleted_branch.is_none(),
                "{d:#?}"
            );
            assert!(
                d.kept[0].contains("no se borró nada") && d.kept[0].contains("ya no impide abrir"),
                "{d:#?}"
            );
        }
        assert!(f.path.join("a.txt").is_file(), "nothing deleted while held");
        let status = repo
            .find_worktree(&f.name)
            .expect("wt")
            .is_locked()
            .expect("lock");
        assert_eq!(
            status,
            git2::WorktreeLockStatus::Locked(Some(crate::janitor::HELD_LOCK.to_owned()))
        );
        let v = consult(&repo, "two", "feat", None, &root).expect("consult");
        assert_eq!(
            v.refusal, None,
            "the held one does not close the repository"
        );
        // nor does it take one of the places: as many as the maximum still open beside it
        for i in 0..MAX_OPEN {
            start(&repo, &format!("f{i}"), None, &root).expect("start beside the held one");
        }

        drop(handle);
        let d = done(&repo, "one").expect("done");
        assert!(d.removed_folder && !f.path.exists(), "{d:#?}");
        assert_eq!(d.deleted_branch.as_deref(), Some("feat/one"));
        assert!(repo.find_worktree(&f.name).is_err(), "the record goes");
        let _ = fs::remove_dir_all(base);
    }

    #[cfg(windows)]
    #[test]
    fn done_does_not_lock_a_held_worktree_that_is_not_finished() {
        let base = scratch("done-held-open");
        let (_dir, repo) = main_repo(&base);
        let root = base.join("wts");
        let f = start(&repo, "one", None, &root).expect("start");
        let wt = Repository::open(&f.path).expect("open");
        commit(&wt, &f.path, "b.txt", "work\n");
        drop(wt);
        // pushed and clean, but the base does not hold the branch
        pushed(&repo, "feat/one");
        assert!(!list(&repo).expect("list")[0].finished());
        let handle = hold(&f.path, true);

        let d = done(&repo, "one").expect("done");
        assert!(d.held && !d.removed_folder, "{d:#?}");
        assert!(!d.kept[0].contains("bloque"), "{d:#?}");
        let status = repo
            .find_worktree(&f.name)
            .expect("wt")
            .is_locked()
            .expect("lock");
        assert_eq!(status, git2::WorktreeLockStatus::Unlocked);
        assert_eq!(open_names(&repo).expect("open").len(), 1, "still open");
        drop(handle);
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn a_locked_worktree_is_not_ended_and_a_deleted_branch_is_in_the_log() {
        // BUG-213: `--done` deleted the folder of a locked worktree, and only then git refused to prune its record
        let base = scratch("done-locked");
        let (_dir, repo) = main_repo(&base);
        let root = base.join("wts");
        let f = start(&repo, "one", None, &root).expect("start");
        let tip = repo
            .find_branch("feat/one", BranchType::Local)
            .expect("branch")
            .get()
            .peel_to_commit()
            .expect("tip")
            .id()
            .to_string();
        let wt = repo.find_worktree(&f.name).expect("wt");
        wt.lock(Some("agente en marcha")).expect("lock");
        let ended = done(&repo, "one").expect("done");
        assert!(!ended.removed_folder && ended.deleted_branch.is_none());
        assert!(
            ended.kept.iter().any(|k| k.contains("agente en marcha")),
            "{ended:#?}"
        );
        assert!(f.path.join("a.txt").is_file(), "the folder is whole");

        // Sounding's own lock does not hold it
        wt.unlock().expect("unlock");
        wt.lock(Some(crate::janitor::HELD_LOCK)).expect("lock");
        let ended = done(&repo, "one").expect("done");
        assert!(ended.removed_folder && !f.path.exists(), "{ended:#?}");
        assert_eq!(ended.deleted_branch.as_deref(), Some("feat/one"));
        let log = fs::read_to_string(repo.commondir().join("sounding-janitor.log")).expect("log");
        assert!(log.contains(&format!("{tip}\tdone\tfeat/one")), "{log}");
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn sounding_answers_whether_a_branch_may_be_made_and_makes_it_under_its_kind() {
        let base = scratch("consult");
        let (_dir, repo) = main_repo(&base);
        let root = base.join("wts");
        let v = consult(&repo, "login", "fix", None, &root).expect("consult");
        assert_eq!(
            (v.branch.as_str(), v.refusal.as_deref()),
            ("fix/login", None)
        );
        assert!(
            repo.find_branch("fix/login", BranchType::Local).is_err(),
            "asking makes nothing"
        );
        assert!(!v.folder.exists());
        let f = start_kind(&repo, "login", "fix", None, &root).expect("start");
        assert_eq!(f.branch.as_deref(), Some("fix/login"));
        let again = consult(&repo, "login", "fix", None, &root).expect("consult");
        assert!(again.refusal.is_some_and(|w| w.contains("ya está abierta")));
        assert!(
            consult(&repo, "x", "wip", None, &root).is_err(),
            "an unknown kind"
        );
        let gone = consult(&repo, "y", "feat", Some("no-such-base"), &root).expect("consult");
        assert!(gone.refusal.is_some_and(|w| w.contains("no-such-base")));
        let _ = fs::remove_dir_all(base);
    }

    /// Cuts a feature as `--done` leaves it: the folder and its record gone, the branch kept.
    fn cut(repo: &Repository, f: &Feature) {
        let mut o = git2::WorktreePruneOptions::new();
        o.valid(true).working_tree(true);
        repo.find_worktree(&f.name)
            .expect("wt")
            .prune(Some(&mut o))
            .expect("prune");
        let _ = fs::remove_dir_all(&f.path);
    }

    fn tip_of(repo: &Repository, branch: &str, kind: BranchType) -> git2::Oid {
        repo.find_branch(branch, kind)
            .expect("b")
            .get()
            .peel_to_commit()
            .expect("c")
            .id()
    }

    #[test]
    fn a_cut_feature_is_reopened_on_its_branch_with_its_commits() {
        // BUG-119: a feature cut with --done kept its branch, and `feature <name>` refused it as existing
        let base = scratch("reopen");
        let (_dir, repo) = main_repo(&base);
        let root = base.join("wts");
        let f = start_kind(&repo, "net", "feat", None, &root).expect("start");
        let wt = Repository::open(&f.path).expect("wt");
        commit(&wt, &f.path, "n.txt", "work\n");
        drop(wt);
        let work = tip_of(&repo, "feat/net", BranchType::Local);
        repo.reference("refs/remotes/origin/feat/net", work, true, "t")
            .expect("ref");
        // pushed without -u (or from another clone): the branch carries no upstream before the cut
        cut(&repo, &f);

        let v = consult(&repo, "net", "feat", None, &root).expect("consult");
        assert_eq!((v.reopen, v.refusal.as_deref()), (true, None), "{v:#?}");
        let again = start_kind(&repo, "net", "feat", None, &root).expect("reopen");
        assert_eq!(again.branch.as_deref(), Some("feat/net"));
        assert!(
            again.path.join("n.txt").is_file(),
            "the branch's work is checked out"
        );
        assert_eq!(tip_of(&repo, "feat/net", BranchType::Local), work);
        // BUG-125: the reopened branch tracks its remote branch, so a plain `git push` works
        let cfg = repo.config().expect("cfg").snapshot().expect("snapshot");
        assert_eq!(
            (
                cfg.get_str("branch.feat/net.remote").ok(),
                cfg.get_str("branch.feat/net.merge").ok()
            ),
            (Some("origin"), Some("refs/heads/feat/net"))
        );

        // BUG-120: equal to its remote, the reopened worktree must not read as finished, or any `--finish` takes it
        let open = list(&repo).expect("list");
        assert!(open.iter().all(|f| !f.finished()), "{open:#?}");
        // held by a worktree now: not reopened twice
        let twice = consult(&repo, "net", "feat", None, &root).expect("consult");
        assert!(
            twice
                .refusal
                .as_deref()
                .is_some_and(|w| w.contains("ya está abierta")),
            "{twice:#?}"
        );
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn a_branch_only_on_the_remote_is_reopened_at_the_remote_tip() {
        let base = scratch("reopen-remote");
        let (dir, repo) = main_repo(&base);
        let root = base.join("wts");
        let f = start_kind(&repo, "net", "feat", None, &root).expect("start");
        let first = tip_of(&repo, "feat/net", BranchType::Local);
        cut(&repo, &f);
        // the remote moved on (pushed from elsewhere); the local branch is behind it
        commit(&repo, &dir, "later.txt", "later\n");
        let later = repo.head().expect("h").peel_to_commit().expect("c");
        assert!(repo.graph_descendant_of(later.id(), first).expect("graph"));
        repo.reference("refs/remotes/origin/feat/net", later.id(), true, "t")
            .expect("ref");
        let reopened = start_kind(&repo, "net", "feat", None, &root).expect("reopen");
        assert_eq!(
            tip_of(&repo, "feat/net", BranchType::Local),
            later.id(),
            "moved to the remote tip"
        );
        cut(&repo, &reopened);

        // no local branch at all: made from origin/<branch>
        repo.find_branch("feat/net", BranchType::Local)
            .expect("b")
            .delete()
            .expect("del");
        let v = consult(&repo, "net", "feat", None, &root).expect("consult");
        assert!(v.reopen && v.refusal.is_none(), "{v:#?}");
        start_kind(&repo, "net", "feat", None, &root).expect("reopen from remote");
        assert_eq!(tip_of(&repo, "feat/net", BranchType::Local), later.id());
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn a_diverged_branch_or_one_asked_with_from_is_not_reopened() {
        let base = scratch("reopen-refused");
        let (dir, repo) = main_repo(&base);
        let root = base.join("wts");
        let f = start_kind(&repo, "net", "feat", None, &root).expect("start");
        let wt = Repository::open(&f.path).expect("wt");
        commit(&wt, &f.path, "local.txt", "local\n");
        drop(wt);
        cut(&repo, &f);
        let v = consult(&repo, "net", "feat", Some("main"), &root).expect("consult");
        assert!(v.refusal.is_some_and(|w| w.contains("sin --from")));
        // the remote holds a commit the local branch lacks, and the local one a commit the remote lacks
        commit(&repo, &dir, "other.txt", "other\n");
        let other = repo.head().expect("h").peel_to_commit().expect("c").id();
        repo.reference("refs/remotes/origin/feat/net", other, true, "t")
            .expect("ref");
        let v = consult(&repo, "net", "feat", None, &root).expect("consult");
        assert!(
            !v.reopen
                && v.refusal
                    .as_deref()
                    .is_some_and(|w| w.contains("se separaron")),
            "{v:#?}"
        );
        assert!(start_kind(&repo, "net", "feat", None, &root).is_err());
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
        assert!(clean.delivered(), "{clean:#?}");
        fs::write(f.path.join("lib").join("l.txt"), "changed\n").expect("write");
        let changed = &list(&repo).expect("list")[0];
        assert!(!changed.delivered(), "{changed:#?}");
        assert!(keep_reason(changed).is_some());
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn a_submodule_left_behind_by_a_merge_is_not_work_and_an_unkept_commit_is() {
        let base = scratch("submodule-behind");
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
        // the parent records a newer commit of the submodule (what a merge of the base brings)
        let sub_dir = f.path.join("lib");
        let sub = Repository::open(&sub_dir).expect("open sub");
        let first = sub.head().expect("head").target().expect("oid");
        commit(&sub, &sub_dir, "l2.txt", "two\n");
        let mut idx = wt.index().expect("index");
        idx.add_path(Path::new("lib")).expect("add gitlink");
        idx.write().expect("write");
        commit(&wt, &f.path, "c.txt", "newer submodule\n");
        pushed(&repo, "feat/sub");
        // the submodule's checkout stays at the older commit, as after `git merge` without `git submodule update`
        sub.set_head_detached(first).expect("detach");
        sub.checkout_head(Some(git2::build::CheckoutBuilder::new().force()))
            .expect("checkout");
        let behind = &list(&repo).expect("list")[0];
        assert!(
            behind.delivered(),
            "a submodule behind its recorded commit loses nothing: {behind:#?}"
        );
        // a commit in the submodule that neither the recorded commit nor a remote branch reaches is work
        commit(&sub, &sub_dir, "l3.txt", "three\n");
        let ahead = &list(&repo).expect("list")[0];
        assert!(!ahead.delivered(), "{ahead:#?}");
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

    /// A feature with one commit, then the local `main` moved to its tip (a local merge nobody pushed).
    fn feature_merged_into_local_main(base: &Path, repo: &Repository) -> PathBuf {
        let f = start_kind(repo, "fetch-f", "docs", None, &base.join("wts")).expect("start");
        let wt = Repository::open(&f.path).expect("wt");
        commit(&wt, &f.path, "f.txt", "feature\n");
        let tip = repo
            .find_branch("docs/fetch-f", BranchType::Local)
            .expect("b")
            .get()
            .peel_to_commit()
            .expect("c")
            .id();
        repo.reference("refs/heads/main", tip, true, "t")
            .expect("local merge");
        f.path
    }

    #[test]
    fn done_keeps_a_branch_merged_only_into_the_local_base_when_origin_base_exists() {
        let base = scratch("local-merge-origin");
        let (_dir, repo) = main_repo(&base);
        let published = repo.head().expect("head").peel_to_commit().expect("c").id();
        repo.reference("refs/remotes/origin/main", published, true, "t")
            .expect("ref");
        let _ = feature_merged_into_local_main(&base, &repo);
        let d = done(&repo, "fetch-f").expect("done");
        assert!(d.removed_folder, "{d:#?}");
        assert!(d.deleted_branch.is_none(), "{d:#?}");
        assert!(
            d.kept.iter().any(|k| k.contains(
                "la rama docs/fetch-f tiene 1 commits que origin/main no tiene: se queda"
            )),
            "{d:#?}"
        );
        assert!(repo.find_branch("docs/fetch-f", BranchType::Local).is_ok());
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn a_second_done_ends_the_branch_whose_folder_an_earlier_done_removed() {
        // wave 4 item 4.2 (BUG-127 b): the first `--done` removed the folder and kept the unmerged branch; the
        // merge came later; a second `--done` stopped at «no hay un worktree»
        let base = scratch("second-done");
        let (_dir, repo) = main_repo(&base);
        let published = repo.head().expect("head").peel_to_commit().expect("c").id();
        repo.reference("refs/remotes/origin/main", published, true, "t")
            .expect("ref");
        let root = base.join("wts");
        let f = start_kind(&repo, "gone-a", "docs", None, &root).expect("start");
        let wt = Repository::open(&f.path).expect("wt");
        commit(&wt, &f.path, "g.txt", "g\n");
        let first = done(&repo, "gone-a").expect("first done");
        assert!(
            first.removed_folder && first.deleted_branch.is_none(),
            "{first:#?}"
        );
        // a branch the base does not hold stays, with today's line
        let d = done(&repo, "gone-a").expect("second done, not merged");
        assert!(d.deleted_branch.is_none(), "{d:#?}");
        assert!(
            d.kept
                .iter()
                .any(|k| k.contains("docs/gone-a") && k.contains("se queda")),
            "{d:#?}"
        );
        // the remote base moves to the branch's tip (merged on GitHub)
        let tip = repo
            .find_branch("docs/gone-a", BranchType::Local)
            .expect("b")
            .get()
            .peel_to_commit()
            .expect("c")
            .id();
        repo.reference("refs/remotes/origin/main", tip, true, "merged")
            .expect("merge");
        let d = done(&repo, "gone-a").expect("second done, merged");
        assert_eq!(d.deleted_branch.as_deref(), Some("docs/gone-a"), "{d:#?}");
        // two branches of one name are listed and none is ended
        let c = repo.head().expect("h").peel_to_commit().expect("c");
        repo.branch("feat/dup", &c, false).expect("b1");
        repo.branch("fix/dup", &c, false).expect("b2");
        // a bare branch named like the argument is not one: only `<kind>/<name>` matches (Codex review of #138)
        repo.branch("solo", &c, false).expect("bare");
        assert!(done(&repo, "solo").is_err());
        assert!(repo.find_branch("solo", BranchType::Local).is_ok());
        let e = done(&repo, "dup").expect_err("two branches");
        let text = e.to_string();
        assert!(
            text.contains("feat/dup") && text.contains("fix/dup"),
            "{text}"
        );
        assert!(repo.find_branch("feat/dup", BranchType::Local).is_ok());
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn done_deletes_a_branch_merged_into_the_local_base_when_there_is_no_origin() {
        let base = scratch("local-merge-no-origin");
        let (_dir, repo) = main_repo(&base);
        let _ = feature_merged_into_local_main(&base, &repo);
        let d = done(&repo, "fetch-f").expect("done");
        assert_eq!(d.deleted_branch.as_deref(), Some("docs/fetch-f"), "{d:#?}");
        assert!(repo.find_branch("docs/fetch-f", BranchType::Local).is_err());
        let _ = fs::remove_dir_all(base);
    }

    /// Runs git in `dir` with an identity, and fails the test when git fails.
    fn gitc(dir: &Path, args: &[&str]) {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
            .args(args)
            .stdin(std::process::Stdio::null())
            .output()
            .expect("git");
        assert!(
            out.status.success(),
            "git {}: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr)
        );
    }

    /// A bare remote with `main`, a home clone of it, and a feature `docs/<name>` of two commits on two files, pushed
    /// with its upstream set. Returns `(base, home, remote, other)`: `other` is a second clone of the remote.
    fn squash_fixture(tag: &str, name: &str) -> (PathBuf, Repository, PathBuf, PathBuf) {
        let base = scratch(tag);
        let (dir, repo) = main_repo(&base);
        let remote = base.join("remote.git");
        let mut o = git2::RepositoryInitOptions::new();
        o.bare(true).initial_head("main");
        Repository::init_opts(&remote, &o).expect("bare");
        gitc(
            &dir,
            &["remote", "add", "origin", &remote.to_string_lossy()],
        );
        gitc(&dir, &["push", "origin", "main"]);
        let f = start_kind(&repo, name, "docs", None, &base.join("wts")).expect("start");
        let wt = Repository::open(&f.path).expect("wt");
        commit(&wt, &f.path, "f1.txt", "one\n");
        commit(&wt, &f.path, "f2.txt", "two\n");
        gitc(&f.path, &["push", "-u", "origin", &format!("docs/{name}")]);
        let other = base.join("other");
        gitc(&base, &["clone", &remote.to_string_lossy(), "other"]);
        (base, repo, remote, other)
    }

    /// In `other`: squash `docs/<name>` into `main`, optionally a later commit on `f1.txt`, and push `main`.
    fn squash_elsewhere(other: &Path, name: &str, later: bool) {
        gitc(other, &["fetch", "origin"]);
        gitc(
            other,
            &["merge", "--squash", &format!("origin/docs/{name}")],
        );
        gitc(other, &["commit", "-m", name]);
        if later {
            let mut text = fs::read_to_string(other.join("f1.txt")).expect("read");
            text.push_str("later\n");
            fs::write(other.join("f1.txt"), text).expect("write");
            gitc(other, &["commit", "-am", "later"]);
        }
        gitc(other, &["push", "origin", "main"]);
    }

    #[test]
    fn done_deletes_a_branch_the_base_holds_by_content_when_origin_holds_its_tip() {
        // wave 1 item 1.1 (BUG-109): squash-merged elsewhere, the branch's tip is no ancestor of origin/main
        let (base, repo, _remote, other) = squash_fixture("squash-a", "sq-a");
        squash_elsewhere(&other, "sq-a", false);
        gitc(
            repo.workdir().expect("dir"),
            &["fetch", "--prune", "origin"],
        );
        let d = done(&repo, "sq-a").expect("done");
        assert_eq!(d.deleted_branch.as_deref(), Some("docs/sq-a"), "{d:#?}");
        assert!(repo.find_branch("docs/sq-a", BranchType::Local).is_err());
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn done_deletes_a_squashed_branch_whose_file_the_base_changed_later() {
        let (base, repo, _remote, other) = squash_fixture("squash-later", "sq-a");
        squash_elsewhere(&other, "sq-a", true);
        gitc(
            repo.workdir().expect("dir"),
            &["fetch", "--prune", "origin"],
        );
        let d = done(&repo, "sq-a").expect("done");
        assert_eq!(d.deleted_branch.as_deref(), Some("docs/sq-a"), "{d:#?}");
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn done_keeps_a_branch_whose_added_file_the_base_added_on_its_own() {
        // wave 1 item 1.1 (BUG-109, Codex CRITICAL): the base added `x.txt` independently with other content; its
        // history never held the branch's blob, so the branch is not held by content
        let (base, repo, _remote, other) = squash_fixture("squash-own", "sq-a");
        let f = start_kind(&repo, "own", "docs", None, &base.join("wts")).expect("start");
        let wt = Repository::open(&f.path).expect("wt");
        commit(&wt, &f.path, "x.txt", "mine\n");
        gitc(&f.path, &["push", "-u", "origin", "docs/own"]);
        gitc(&other, &["pull", "origin", "main"]);
        fs::write(other.join("x.txt"), "theirs\n").expect("write");
        gitc(&other, &["add", "x.txt"]);
        gitc(&other, &["commit", "-m", "theirs"]);
        gitc(&other, &["push", "origin", "main"]);
        gitc(
            repo.workdir().expect("dir"),
            &["fetch", "--prune", "origin"],
        );
        let d = done(&repo, "own").expect("done");
        assert!(d.deleted_branch.is_none(), "{d:#?}");
        assert!(
            !d.kept.iter().any(|k| k.contains("por contenido (squash)")),
            "{d:#?}"
        );
        assert!(repo.find_branch("docs/own", BranchType::Local).is_ok());
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn done_keeps_a_squashed_branch_whose_remote_branch_is_gone_and_says_why() {
        let (base, repo, _remote, other) = squash_fixture("squash-gone", "sq-b");
        squash_elsewhere(&other, "sq-b", false);
        gitc(&other, &["push", "origin", "--delete", "docs/sq-b"]);
        gitc(
            repo.workdir().expect("dir"),
            &["fetch", "--prune", "origin"],
        );
        let d = done(&repo, "sq-b").expect("done");
        assert!(d.deleted_branch.is_none(), "{d:#?}");
        assert!(
            d.kept.iter().any(|k| k
                == "la rama docs/sq-b ya está en origin/main por contenido (squash) y origin ya no tiene su punta: se queda"),
            "{d:#?}"
        );
        assert!(repo.find_branch("docs/sq-b", BranchType::Local).is_ok());
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn done_keeps_a_branch_of_one_empty_commit_as_before() {
        // decision 7: a branch that changes no path is judged by ancestry only
        let (base, repo, _remote, _other) = squash_fixture("squash-empty", "sq-a");
        let f = start_kind(&repo, "empty", "docs", None, &base.join("wts")).expect("start");
        gitc(&f.path, &["commit", "--allow-empty", "-m", "done-signal"]);
        gitc(&f.path, &["push", "-u", "origin", "docs/empty"]);
        gitc(
            repo.workdir().expect("dir"),
            &["fetch", "--prune", "origin"],
        );
        let d = done(&repo, "empty").expect("done");
        assert!(d.deleted_branch.is_none(), "{d:#?}");
        assert!(
            d.kept
                .iter()
                .any(|k| k
                    == "la rama docs/empty tiene 1 commits que origin/main no tiene: se queda"),
            "{d:#?}"
        );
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
        assert!(
            dir.join(".scripts/analytics")
                .join(&f.name)
                .join("run.log")
                .is_file()
        );
        let archived = dir.join(".scripts/analytics").join(&f.name).join("run.log");
        assert!(ignored_work(&dir).expect("ignored work").is_empty());
        assert!(archived.is_file());
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn a_versioned_scripts_folder_is_part_of_the_branch_and_does_not_keep_the_worktree() {
        let base = scratch("versioned-scripts");
        let (dir, repo) = main_repo(&base);
        fs::create_dir_all(dir.join(".scripts")).expect("scripts dir");
        commit(&repo, &dir, ".scripts/00-A_gates.ps1", "task check\n");
        let root = base.join("wts");
        let f = start(&repo, "versioned", None, &root).expect("start");
        assert!(f.path.join(".scripts/00-A_gates.ps1").is_file());

        let d = done(&repo, "versioned").expect("done");

        assert!(d.removed_folder, "{d:#?}");
        assert!(!f.path.exists());
        assert!(
            !dir.join(".scripts/analytics").exists(),
            "nothing versioned is archived"
        );
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn without_a_kind_the_existing_branch_of_that_name_gives_it() {
        let base = scratch("kind-for");
        let (_dir, repo) = main_repo(&base);
        let head = repo.head().expect("head").peel_to_commit().expect("commit");
        assert_eq!(kind_for(&repo, "serde").expect("none"), "feat");
        repo.branch("fix/serde", &head, false).expect("fix branch");
        assert_eq!(kind_for(&repo, "serde").expect("one"), "fix");
        // a branch only on origin counts too
        repo.reference(
            "refs/remotes/origin/docs/notes",
            head.id(),
            false,
            "remote branch",
        )
        .expect("remote ref");
        assert_eq!(kind_for(&repo, "notes").expect("remote"), "docs");
        repo.branch("chore/serde", &head, false)
            .expect("chore branch");
        let refused = kind_for(&repo, "serde").expect_err("two kinds");
        assert!(
            refused.to_string().contains("fix/serde")
                && refused.to_string().contains("chore/serde"),
            "{refused}"
        );
        let _ = fs::remove_dir_all(base);
    }

    /// BUG-65: a kind that is not one of `KINDS` is named as a kind, with the kinds there are, and no branch is made;
    /// every kind of `KINDS` passes.
    #[test]
    fn an_unknown_kind_is_refused_as_a_kind_and_every_known_kind_passes() {
        let base = scratch("bad-kind");
        let (_dir, repo) = main_repo(&base);
        let root = base.join("wts");
        let refused = consult(&repo, "x", "wip", None, &root).expect_err("unknown kind");
        assert!(
            matches!(refused, ProjectError::WorktreeRule(_)),
            "es un fallo de regla, no de nombre: {refused:?}"
        );
        assert_eq!(
            refused.to_string(),
            "el tipo «wip» no vale: es uno de feat, fix, chore, docs, refactor, test, perf"
        );
        assert!(
            repo.find_branch("wip/x", BranchType::Local).is_err(),
            "se hizo una rama de un tipo que no existe"
        );
        for kind in KINDS {
            let v = consult(&repo, "x", kind, None, &root).expect("a known kind");
            assert_eq!(v.refusal, None, "{kind}");
            assert_eq!(v.branch, format!("{kind}/x"));
        }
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

    fn touch(root: &Path, rel: &str) {
        let p = root.join(rel);
        fs::create_dir_all(p.parent().expect("parent")).expect("mkdir");
        fs::write(p, "x").expect("write");
    }

    #[test]
    fn a_generated_folder_is_rebuildable_only_beside_its_marker() {
        let root = scratch("rebuildable");
        // names that are rebuildable wherever they are
        assert!(rebuildable(&root, ".wrangler/"));
        assert!(rebuildable(&root, "workers/core/.wrangler/"));
        assert!(rebuildable(&root, "target/"));
        // node_modules needs a package.json beside it
        assert!(!rebuildable(&root, "web/node_modules/"));
        touch(&root, "web/package.json");
        assert!(rebuildable(&root, "web/node_modules/"));
        assert!(
            !rebuildable(&root, "other/node_modules/"),
            "its marker is not beside it"
        );
        // .task (Task's cache) needs a Taskfile beside it
        assert!(!rebuildable(&root, "svc/.task/"));
        touch(&root, "svc/Taskfile.yml");
        assert!(rebuildable(&root, "svc/.task/checksum/build"));
        assert!(!rebuildable(&root, "lone/.task/"), "no Taskfile beside it");
        // build needs a wrangler config beside it, any of the three
        for (i, cfg) in ["wrangler.jsonc", "wrangler.json", "wrangler.toml"]
            .iter()
            .enumerate()
        {
            let w = format!("w{i}");
            assert!(!rebuildable(&root, &format!("{w}/build/")), "{cfg} absent");
            touch(&root, &format!("{w}/{cfg}"));
            assert!(rebuildable(&root, &format!("{w}/build/")), "{cfg}");
        }
        assert!(
            !rebuildable(&root, "plain/build/"),
            "a build/ with no wrangler config"
        );
        // src-tauri/gen needs tauri.conf.json or Tauri.toml in src-tauri
        assert!(!rebuildable(&root, "src-tauri/gen/"));
        touch(&root, "src-tauri/tauri.conf.json");
        assert!(rebuildable(&root, "src-tauri/gen/"));
        assert!(rebuildable(&root, "src-tauri/gen/schemas/"));
        touch(&root, "t2/src-tauri/Tauri.toml");
        assert!(rebuildable(&root, "t2/src-tauri/gen/"));
        assert!(!rebuildable(&root, "gen/"), "gen is not beside a src-tauri");
        touch(&root, "t3/tauri.conf.json");
        assert!(
            !rebuildable(&root, "t3/gen/"),
            "the marker is not in a src-tauri"
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn vite_outputs_are_rebuildable_by_its_config() {
        // casement's shape, 2026-12-04: vite.config.ts with the default dist/, vite.watchers.config.ts writing
        // src-tauri/watchers-dist
        let root = scratch("vite");
        assert!(!rebuildable(&root, "dist/"), "no vite config");
        fs::write(
            root.join("vite.config.ts"),
            "export default defineConfig({ plugins: [] });\n",
        )
        .expect("w");
        assert!(rebuildable(&root, "dist/"));
        assert!(
            !rebuildable(&root, "src-tauri/watchers-dist/"),
            "no config names it"
        );
        fs::write(
            root.join("vite.watchers.config.ts"),
            "  build: {\n    outDir: fileURLToPath(new URL(\"src-tauri/watchers-dist\", import.meta.url)),\n  },\n",
        )
        .expect("w");
        assert!(rebuildable(&root, "src-tauri/watchers-dist/"));
        assert!(
            !rebuildable(&root, "src-tauri/other-dist/"),
            "only the folder the config names"
        );
        assert!(
            !rebuildable(&root, "src-tauri/"),
            "not the folder that holds it"
        );
        fs::write(root.join("vite.notes.txt"), "outDir: \"notes\"\n").expect("w");
        assert!(
            !rebuildable(&root, "notes/"),
            "a file that is not a vite config"
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn done_removes_a_worktree_whose_only_ignored_files_are_generated_by_rule() {
        let base = scratch("generated");
        let (dir, repo) = main_repo(&base);
        commit(
            &repo,
            &dir,
            ".gitignore",
            ".wrangler/\nbuild/\nnode_modules/\ngen/\nlocal/\n",
        );
        let root = base.join("wts");
        let f = start(&repo, "gen", None, &root).expect("start");
        for rel in [
            "workers/core/.wrangler/state/x",
            "workers/core/wrangler.jsonc",
            "workers/core/build/index.js",
            "web/package.json",
            "web/node_modules/m/i.js",
            "src-tauri/tauri.conf.json",
            "src-tauri/gen/schemas/s.json",
        ] {
            touch(&f.path, rel);
        }
        // the three marker files are untracked: commit them in the worktree so only ignored files remain
        let wt = Repository::open(&f.path).expect("open");
        let mut idx = wt.index().expect("index");
        for rel in [
            "workers/core/wrangler.jsonc",
            "web/package.json",
            "src-tauri/tauri.conf.json",
        ] {
            idx.add_path(Path::new(rel)).expect("add");
        }
        idx.write().expect("write");
        let tree = wt.find_tree(idx.write_tree().expect("tree")).expect("tree");
        let sig = git2::Signature::now("t", "t@example.invalid").expect("sig");
        let head = wt.head().expect("head").peel_to_commit().expect("c");
        wt.commit(Some("HEAD"), &sig, &sig, "m", &tree, &[&head])
            .expect("commit");
        drop(tree);
        let d = done(&repo, "gen").expect("done");
        assert!(
            d.removed_folder,
            "generated folders alone do not keep it: {d:#?}"
        );
        assert!(!f.path.exists());
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn done_keeps_and_names_an_ignored_file_that_no_build_remakes_beside_generated_folders() {
        let base = scratch("generated-plus-env");
        let (dir, repo) = main_repo(&base);
        commit(&repo, &dir, ".gitignore", ".wrangler/\n.env\nlocal/\n");
        let root = base.join("wts");
        let f = start(&repo, "plus", None, &root).expect("start");
        touch(&f.path, "workers/core/.wrangler/state/x");
        // an ignored file inside a folder git does not track at all must not go unseen
        touch(&f.path, "scratch/.env");
        let d = done(&repo, "plus").expect("done");
        assert!(
            !d.removed_folder && d.kept[0].contains("scratch/.env"),
            "{d:#?}"
        );
        assert!(
            f.path.join("scratch/.env").is_file()
                && f.path.join("workers/core/.wrangler/state/x").is_file()
        );
        fs::remove_dir_all(f.path.join("scratch")).expect("rm");
        touch(&f.path, "workers/core/local/data.db");
        let d = done(&repo, "plus").expect("done");
        assert!(!d.removed_folder && d.kept[0].contains("local/"), "{d:#?}");
        assert!(f.path.join("workers/core/local/data.db").is_file());
        fs::remove_dir_all(f.path.join("workers/core/local")).expect("rm");
        let d = done(&repo, "plus").expect("done");
        assert!(
            d.removed_folder,
            "only the generated folder is left: {d:#?}"
        );
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn done_keeps_a_build_folder_without_a_wrangler_config_and_a_gen_folder_without_tauri() {
        let base = scratch("generated-no-marker");
        let (dir, repo) = main_repo(&base);
        commit(&repo, &dir, ".gitignore", "build/\ngen/\nnode_modules/\n");
        let root = base.join("wts");
        let f = start(&repo, "nomark", None, &root).expect("start");
        touch(&f.path, "svc/build/out.js");
        let d = done(&repo, "nomark").expect("done");
        assert!(
            !d.removed_folder && d.kept[0].contains("svc/build/"),
            "{d:#?}"
        );
        fs::remove_dir_all(f.path.join("svc")).expect("rm");
        touch(&f.path, "src-tauri/gen/schemas/s.json");
        let d = done(&repo, "nomark").expect("done");
        assert!(
            !d.removed_folder && d.kept[0].contains("src-tauri/gen/"),
            "{d:#?}"
        );
        fs::remove_dir_all(f.path.join("src-tauri")).expect("rm");
        touch(&f.path, "node_modules/m/i.js");
        let d = done(&repo, "nomark").expect("done");
        assert!(
            !d.removed_folder && d.kept[0].contains("node_modules/"),
            "{d:#?}"
        );
        let _ = fs::remove_dir_all(base);
    }

    /// What a removal that failed half way leaves: the folder emptied (with an empty folder inside), the record kept.
    fn half_removed(repo: &Repository, name: &str, root: &Path) -> PathBuf {
        let f = start(repo, name, None, root).expect("start");
        fs::remove_dir_all(&f.path).expect("rm");
        fs::create_dir_all(f.path.join("empty").join("deeper")).expect("mkdir");
        f.path
    }

    #[test]
    fn an_empty_folder_with_a_prunable_record_is_a_leftover_not_an_open_worktree() {
        let base = scratch("leftover");
        let (_dir, repo) = main_repo(&base);
        let root = base.join("wts");
        let gone = half_removed(&repo, "half", &root);
        let l = &list(&repo).expect("list")[0];
        let record = l.name.clone();
        assert!(l.leftover && !l.missing && !l.finished(), "{l:#?}");
        assert_eq!(l.state(), "resto vacío");
        assert_eq!(keep_reason(l), None);
        assert!(
            open_names(&repo).expect("open").is_empty(),
            "not counted as open"
        );
        // not counted against the maximum: MAX_OPEN real ones still fit beside it
        for i in 0..MAX_OPEN {
            start(&repo, &format!("real{i}"), None, &root).expect("start beside a leftover");
        }
        assert!(matches!(
            start(&repo, "over", None, &root),
            Err(ProjectError::WorktreeRule(_))
        ));
        // `done` clears the folder and the record
        let d = done(&repo, "half").expect("done");
        assert!(
            d.cleared_leftover && d.removed_folder && d.kept.is_empty(),
            "{d:#?}"
        );
        assert!(!gone.exists());
        assert!(repo.find_worktree(&record).is_err(), "the record is pruned");
        assert!(
            list(&repo)
                .expect("list")
                .iter()
                .all(|f| !f.name.ends_with("_half"))
        );
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn finish_and_the_janitor_sweep_remove_an_empty_leftover_and_its_record() {
        let base = scratch("leftover-finish");
        let (dir, repo) = main_repo(&base);
        let root = base.join("wts");
        let a = half_removed(&repo, "one", &root);
        let acts = crate::janitor::finish(&dir, 0).expect("finish");
        assert_eq!(acts.done.len(), 1, "{acts:#?}");
        assert_eq!(acts.done[0].class, "resto-vacio");
        assert!(!a.exists() && list(&repo).expect("list").is_empty());

        let b = half_removed(&repo, "two", &root);
        let found = crate::janitor::inspect(&dir, 90, 0).expect("inspect");
        assert_eq!(found.leftover_worktrees.len(), 1, "{found:#?}");
        assert_eq!(found.worktrees, 0, "not counted");
        let swept = crate::janitor::sweep(&dir, &found, crate::janitor::SweepClasses::default(), 0)
            .expect("sweep");
        assert_eq!(swept.pruned_worktrees.len(), 1, "{swept:#?}");
        assert!(swept.failed.is_empty(), "{swept:#?}");
        assert!(!b.exists() && list(&repo).expect("list").is_empty());
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn a_folder_with_any_file_is_never_treated_as_a_leftover() {
        let base = scratch("leftover-file");
        let (_dir, repo) = main_repo(&base);
        let root = base.join("wts");
        let path = half_removed(&repo, "full", &root);
        fs::write(path.join("empty").join("deeper").join("keep.txt"), "mine").expect("write");
        let l = &list(&repo).expect("list")[0];
        assert!(!l.leftover, "{l:#?}");
        let d = done(&repo, "full").expect("done");
        assert!(!d.removed_folder && !d.kept.is_empty(), "{d:#?}");
        assert!(path.join("empty").join("deeper").join("keep.txt").is_file());
        assert!(repo.find_worktree(&l.name).is_ok(), "the record stays");
        let acts = crate::janitor::finish(&_dir, 0).expect("finish");
        assert!(acts.done.is_empty(), "{acts:#?}");
        assert!(path.join("empty").join("deeper").join("keep.txt").is_file());
        let _ = fs::remove_dir_all(base);
    }

    #[cfg(windows)]
    fn hold(p: &Path, dir: bool) -> fs::File {
        use std::os::windows::fs::OpenOptionsExt as _;
        const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
        let mut o = fs::OpenOptions::new();
        // read and write shared, delete not: what a working directory or an open file does to a folder
        o.read(true).share_mode(3);
        if dir {
            o.custom_flags(FILE_FLAG_BACKUP_SEMANTICS);
        }
        o.open(p).expect("hold")
    }

    #[cfg(windows)]
    #[test]
    fn a_held_empty_leftover_is_reported_harmless_and_stays_uncounted() {
        let base = scratch("leftover-held");
        let (_dir, repo) = main_repo(&base);
        let root = base.join("wts");
        let path = half_removed(&repo, "held", &root);
        let handle = hold(&path, true);
        let d = done(&repo, "held").expect("done");
        assert!(!d.removed_folder && !d.cleared_leftover, "{d:#?}");
        assert!(
            d.kept[0].contains("vacía")
                && d.kept[0].contains("inofensiva")
                && d.kept[0].contains("held"),
            "{d:#?}"
        );
        assert!(path.exists(), "the folder is still there");
        let l = &list(&repo).expect("list")[0];
        assert!(
            l.leftover && open_names(&repo).expect("open").is_empty(),
            "{l:#?}"
        );
        drop(handle);
        let d = done(&repo, "held").expect("done");
        assert!(d.cleared_leftover, "{d:#?}");
        assert!(!path.exists());
        let _ = fs::remove_dir_all(base);
    }

    #[cfg(windows)]
    #[test]
    fn a_folder_a_process_holds_is_proved_unremovable_before_anything_is_deleted() {
        let base = scratch("held");
        let (_dir, repo) = main_repo(&base);
        let root = base.join("wts");
        let f = start(&repo, "busy", None, &root).expect("start");
        // a held file that git ignores and a build remakes: the folder may go by the rules, the process refuses it
        let gi = f.path.join("target").join("debug");
        fs::create_dir_all(&gi).expect("mkdir");
        let held_file = gi.join("held.bin");
        fs::write(&held_file, "x").expect("write");
        let handle = hold(&held_file, false);
        let wt = Repository::open(&f.path).expect("open");
        commit(&wt, &f.path, ".gitignore", "target/\n");
        let listed = list(&repo).expect("list");
        let d = done(&repo, "busy").expect("done");
        assert!(!d.removed_folder, "{d:#?}");
        assert!(
            d.kept[0].contains("en uso") && d.kept[0].contains("no se borró nada"),
            "{d:#?}"
        );
        assert!(
            f.path.join("a.txt").is_file(),
            "the checkout is intact: {listed:#?}"
        );
        assert!(
            f.path.join(".git").is_file(),
            "the link to the record is intact"
        );
        assert!(held_file.is_file());
        assert!(
            repo.find_worktree(&listed[0].name).is_ok(),
            "the record stays"
        );
        assert!(list(&repo).expect("list")[0].dirty == Some(0));
        drop(handle);
        let d = done(&repo, "busy").expect("done");
        assert!(d.removed_folder, "once released it goes: {d:#?}");
        let _ = fs::remove_dir_all(base);
    }

    #[cfg(windows)]
    #[test]
    fn a_held_folder_keeps_its_scripts_and_build_output_and_archives_nothing() {
        let base = scratch("held-scripts");
        let (dir, repo) = main_repo(&base);
        let root = base.join("wts");
        let f = start(&repo, "held-a", None, &root).expect("start");
        let wt = Repository::open(&f.path).expect("open");
        commit(&wt, &f.path, ".gitignore", ".scripts/\n/ui/dist/\n");
        fs::create_dir_all(f.path.join(".scripts")).expect("scripts dir");
        fs::write(f.path.join(".scripts/note.txt"), "note\n").expect("note");
        fs::create_dir_all(f.path.join("ui/dist")).expect("dist dir");
        fs::write(f.path.join("ui/dist/index.html"), "<html>\n").expect("dist file");
        // the folder itself is held, like a process whose working directory it is
        let handle = hold(&f.path, true);

        let d = done(&repo, "held-a").expect("done");
        assert!(!d.removed_folder, "{d:#?}");
        assert!(!d.cleared_leftover && !d.branch_only, "{d:#?}");
        assert!(d.kept[0].contains("no se borró nada"), "{d:#?}");
        assert!(
            f.path.join(".scripts/note.txt").is_file(),
            "scripts untouched"
        );
        assert!(
            f.path.join("ui/dist/index.html").is_file(),
            "build output untouched"
        );
        assert!(
            !dir.join(".scripts/analytics").join(&f.name).exists(),
            "nothing archived"
        );

        drop(handle);
        let d = done(&repo, "held-a").expect("done");
        assert!(d.removed_folder, "once released it goes: {d:#?}");
        assert!(!f.path.exists());
        assert!(
            dir.join(".scripts/analytics")
                .join(&f.name)
                .join("note.txt")
                .is_file()
        );
        let _ = fs::remove_dir_all(base);
    }

    #[cfg(windows)]
    #[test]
    fn a_taken_aside_name_moves_to_the_next_one_and_leaves_it_alone() {
        let base = scratch("aside-taken");
        let (dir, repo) = main_repo(&base);
        let root = base.join("wts");
        let f = start(&repo, "aside-a", None, &root).expect("start");
        let wt = Repository::open(&f.path).expect("open");
        commit(&wt, &f.path, ".gitignore", ".scripts/\n");
        fs::create_dir_all(f.path.join(".scripts")).expect("scripts dir");
        fs::write(f.path.join(".scripts/note.txt"), "note\n").expect("note");
        // the first aside name is already there, with something of someone else's in it
        let taken = root.join(format!(
            ".{}.sounding-removing-{}",
            f.name,
            std::process::id()
        ));
        fs::create_dir_all(&taken).expect("taken");
        fs::write(taken.join("other.txt"), "other\n").expect("other");

        // held: the next name is refused too, and nothing is archived or cleaned in place
        let handle = hold(&f.path, true);
        let d = done(&repo, "aside-a").expect("done");
        assert!(!d.removed_folder, "{d:#?}");
        assert!(
            f.path.join(".scripts/note.txt").is_file(),
            "scripts untouched"
        );
        assert!(
            !dir.join(".scripts/analytics").join(&f.name).exists(),
            "nothing archived"
        );
        drop(handle);

        let d = done(&repo, "aside-a").expect("done");
        assert!(d.removed_folder, "{d:#?}");
        assert!(!f.path.exists());
        assert!(
            dir.join(".scripts/analytics")
                .join(&f.name)
                .join("note.txt")
                .is_file()
        );
        assert!(
            taken.join("other.txt").is_file(),
            "the taken name is left alone"
        );
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn the_notice_names_how_many_worktrees_are_open_and_which() {
        assert_eq!(open_notice(&[]), None);
        let one = open_notice(&["a_b_c".to_owned()]).expect("notice");
        assert!(
            one.contains("ya tiene 1 abiertos") && one.contains("a_b_c"),
            "{one}"
        );
        let base = scratch("notice");
        let (_dir, repo) = main_repo(&base);
        let root = base.join("wts");
        assert!(open_names(&repo).expect("open").is_empty());
        start(&repo, "first", None, &root).expect("start");
        let names = open_names(&repo).expect("open");
        assert_eq!(names.len(), 1, "{names:?}");
        // creating is not refused: a second one is still made
        start(&repo, "second", None, &root).expect("start");
        assert_eq!(open_names(&repo).expect("open").len(), 2);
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

    /// The tip of the local branch `branch`.
    fn local_tip(repo: &Repository, branch: &str) -> Oid {
        repo.find_branch(branch, BranchType::Local)
            .expect("branch")
            .get()
            .peel_to_commit()
            .expect("tip")
            .id()
    }

    /// A repository whose `main` and `refs/remotes/origin/main` stand on a second commit, with a tag named
    /// `origin/main` on the first one: the short name `origin/main` reads as the tag. Returns `(base, repository,
    /// the tag's commit, the remote branch's commit)`.
    fn tagged_like_the_remote_base(tag: &str) -> (PathBuf, Repository, Oid, Oid) {
        let base = scratch(tag);
        let (dir, repo) = main_repo(&base);
        let old = repo.head().expect("head").peel_to_commit().expect("c").id();
        commit(&repo, &dir, "b.txt", "published\n");
        let published = repo.head().expect("head").peel_to_commit().expect("c").id();
        repo.reference("refs/remotes/origin/main", published, true, "t")
            .expect("remote branch");
        repo.reference("refs/tags/origin/main", old, true, "t")
            .expect("tag");
        let short = repo
            .revparse_single("origin/main")
            .expect("short name")
            .peel_to_commit()
            .expect("c")
            .id();
        assert_eq!(
            short, old,
            "precondition: the short name origin/main reads as the tag"
        );
        (base, repo, old, published)
    }

    /// Wave 2 item 2.1 (B-90 b): a tag named `origin/main` does not stand in for the branch
    /// `refs/remotes/origin/main` when a creation takes its start from the base.
    #[test]
    fn a_tag_named_origin_main_does_not_give_a_new_branch_its_start() {
        let (base, repo, old, published) = tagged_like_the_remote_base("tag-start");
        start_kind(&repo, "one", "fix", None, &base.join("wts")).expect("start");
        let tip = local_tip(&repo, "fix/one");
        assert_ne!(tip, old, "fix/one started at the tag origin/main");
        assert_eq!(tip, published, "fix/one starts at refs/remotes/origin/main");
        let _ = fs::remove_dir_all(base);
    }

    /// Wave 2 item 2.1 (B-90 b): the readers of [`base_ref`] that judge a branch (`against_base`, and through it
    /// `done`) measure against `refs/remotes/origin/main`, not against a tag named `origin/main`.
    #[test]
    fn a_tag_named_origin_main_does_not_judge_a_branch_in_place_of_the_remote_branch() {
        let (base, repo, _old, published) = tagged_like_the_remote_base("tag-judge");
        let at = repo.find_commit(published).expect("commit");
        repo.branch("fix/two", &at, false).expect("branch");
        assert_eq!(
            against_base(&repo, "fix/two", "main"),
            (true, 0),
            "fix/two stands on refs/remotes/origin/main and was measured against the tag"
        );
        let d = done(&repo, "two").expect("done");
        assert_eq!(d.deleted_branch.as_deref(), Some("fix/two"), "{d:#?}");
        let _ = fs::remove_dir_all(base);
    }

    /// A clone whose `origin/HEAD` names `trunk`: `refs/remotes/origin/trunk` exists and there is no local `trunk`.
    /// The local `main` stands one commit beyond it. Returns `(base, repository, the tip of origin/trunk, the tip of
    /// main)`.
    fn trunk_only_on_origin(tag: &str) -> (PathBuf, Repository, Oid, Oid) {
        let base = scratch(tag);
        let (dir, repo) = main_repo(&base);
        let trunk = repo.head().expect("head").peel_to_commit().expect("c").id();
        repo.reference("refs/remotes/origin/trunk", trunk, true, "t")
            .expect("origin/trunk");
        repo.reference_symbolic(
            "refs/remotes/origin/HEAD",
            "refs/remotes/origin/trunk",
            true,
            "t",
        )
        .expect("origin head");
        commit(&repo, &dir, "local.txt", "only on the old local base\n");
        let main = repo.head().expect("head").peel_to_commit().expect("c").id();
        assert!(repo.find_branch("trunk", BranchType::Local).is_err());
        (base, repo, trunk, main)
    }

    /// Wave 2 item 2.2 (BUG-163): the branch `origin/HEAD` names is the base when only
    /// `refs/remotes/origin/<name>` exists here, with no local branch of that name.
    #[test]
    fn the_base_is_what_origin_head_names_when_there_is_no_local_branch_of_that_name() {
        let (base, repo, _trunk, _main) = trunk_only_on_origin("trunk-base");
        let (name, source) = base_choice(&repo);
        assert_eq!(name, "trunk", "the old local base was kept");
        assert_eq!(source, BaseSource::OriginHead);
        assert_eq!(base_branch(&repo), "trunk");
        let _ = fs::remove_dir_all(base);
    }

    /// Wave 2 item 2.2 (BUG-163): with the base only on `origin`, a creation is not refused for its base and the new
    /// branch starts at `refs/remotes/origin/<base>`.
    #[test]
    fn a_creation_starts_from_the_remote_default_branch_that_has_no_local_branch() {
        let (base, repo, trunk, main) = trunk_only_on_origin("trunk-start");
        let root = base.join("wts");
        let v = consult(&repo, "trk-a", "fix", None, &root).expect("consult");
        assert_eq!(v.refusal, None, "{v:#?}");
        start_kind(&repo, "trk-a", "fix", None, &root).expect("start");
        let tip = local_tip(&repo, "fix/trk-a");
        assert_ne!(tip, main, "fix/trk-a started at the local main");
        assert_eq!(tip, trunk, "fix/trk-a starts at origin/trunk");
        let _ = fs::remove_dir_all(base);
    }

    /// Wave 2 item 2.2 (BUG-163): `done` judges a branch against the base that is only on `origin`: a branch with a
    /// commit `origin/trunk` lacks stays and the line names `origin/trunk`, though the local `main` holds it; once
    /// `origin/trunk` holds it, the branch is ended.
    #[test]
    fn done_judges_against_the_remote_default_branch_that_has_no_local_branch() {
        let (base, repo, _trunk, main) = trunk_only_on_origin("trunk-done");
        let root = base.join("wts");
        // the branch stands on the commit of the local main: one commit beyond origin/trunk
        let f = start_kind(&repo, "trk-c", "fix", Some(&main.to_string()), &root).expect("start");
        let one = &list(&repo).expect("list")[0];
        assert!(!one.merged, "judged against the local main: {one:#?}");
        assert_eq!(one.ahead, 1, "{one:#?}");
        let d = done(&repo, "trk-c").expect("done");
        assert!(d.removed_folder && !f.path.exists(), "{d:#?}");
        assert!(d.deleted_branch.is_none(), "{d:#?}");
        assert!(
            d.kept.iter().any(|k| k.contains("fix/trk-c")
                && k.contains("origin/trunk")
                && k.contains("se queda")),
            "{d:#?}"
        );
        assert!(repo.find_branch("fix/trk-c", BranchType::Local).is_ok());
        // origin/trunk takes the commit (merged on the remote and fetched): the branch is ended
        repo.reference("refs/remotes/origin/trunk", main, true, "merged")
            .expect("merge");
        let d = done(&repo, "trk-c").expect("second done");
        assert_eq!(d.deleted_branch.as_deref(), Some("fix/trk-c"), "{d:#?}");
        let _ = fs::remove_dir_all(base);
    }

    /// Wave 2 item 2.2 (BUG-163), a guard that passes today: an `origin/HEAD` that names a branch this clone has
    /// neither as a local branch nor as `refs/remotes/origin/<name>` gives no base; the local `main` stays.
    #[test]
    fn an_origin_head_that_names_a_branch_this_clone_does_not_have_leaves_the_local_base() {
        let base = scratch("trunk-ghost");
        let (_dir, repo) = main_repo(&base);
        repo.reference_symbolic(
            "refs/remotes/origin/HEAD",
            "refs/remotes/origin/ghost",
            true,
            "t",
        )
        .expect("origin head");
        let (name, source) = base_choice(&repo);
        assert_eq!(name, "main");
        assert_eq!(source, BaseSource::Main);
        let _ = fs::remove_dir_all(base);
    }
}
