//! Whether a source folder can be let go (`liberar`, phase 9 of the consolidation, operator 2026-11-14: "eso tiene que
//! ser una lógica del propio Sounding"): every repository under it is held by the destination, as the plan says, and
//! nothing else under it would be lost. Read-only: it reads the plan, the index, the folder and the repositories'
//! status; it never deletes. The person decides; this only says what deleting the folder would lose.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Component, Path, PathBuf};

use git2::{ObjectType, Oid, Repository, StatusOptions};
use index::Index;
use serde::Serialize;

use crate::OrganizeError;
use crate::keep::{
    own_orgs, reachable_tips, sample, stash_oids, uncommitted_files, worktrees_outside,
};
use crate::plan::{Action, Class, Item, Plan};
use crate::reach::Door;

/// Paths of files outside every repository, and ignored entries per repository, listed before the answer says it
/// was cut.
const SAMPLE: usize = 20;

/// What the destination holds of one repository under the folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum RepoState {
    /// Every branch, tag, stash and uncommitted change of it is in the destination.
    #[serde(rename = "en el destino")]
    Kept,
    /// The destination lacks something of it: the plan still has to write it.
    #[serde(rename = "falta")]
    Missing,
    /// It holds nothing to keep: no history and no files.
    #[serde(rename = "nada que guardar")]
    NothingToKeep,
    /// It could not be compared (unreadable, left out of the plan): deleting it may lose something.
    #[serde(rename = "desconocido")]
    Unknown,
}

impl RepoState {
    /// The word the answer prints.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            RepoState::Kept => "en el destino",
            RepoState::Missing => "falta",
            RepoState::NothingToKeep => "nada que guardar",
            RepoState::Unknown => "desconocido",
        }
    }
}

/// One repository under the folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RepoRelease {
    pub root: String,
    /// The plan's project key; `None` when no plan item names this repository.
    pub project: Option<String>,
    pub target: Option<String>,
    pub state: RepoState,
    /// What the destination lacks of it, or why it is unknown; one phrase each.
    pub missing: Vec<String>,
    /// Entries git ignores (build output, `.env`): no repository keeps them, so deleting the folder loses them. They do
    /// not block the verdict; they are named so the person sees them. Cut at [`SAMPLE`].
    pub ignored: Vec<String>,
    pub ignored_total: usize,
}

/// The answer for one folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Release {
    pub folder: String,
    pub dest: String,
    /// True when deleting the folder loses nothing but the ignored entries: every repository is `en el destino` or
    /// `nada que guardar`, every repository on disk is indexed, and no file lies outside a repository.
    pub releasable: bool,
    pub repos: Vec<RepoRelease>,
    pub by_state: BTreeMap<String, usize>,
    /// Folders with a `.git` under the folder that the index does not hold: nothing is known of them.
    pub not_indexed: Vec<String>,
    /// Files outside every repository: no repository keeps them.
    pub outside_files: u64,
    pub outside_bytes: u64,
    pub outside_sample: Vec<String>,
    /// Folders the walk could not read.
    pub unreadable: Vec<String>,
}

/// Whether `folder` can be let go against `plan` (made for the destination with the same index).
///
/// # Errors
/// Fails when the index cannot be read.
pub fn release(index: &Index, plan: &Plan, folder: &Path) -> Result<Release, OrganizeError> {
    let folder_s = folder.to_string_lossy().into_owned();
    let mut repos: BTreeMap<String, RepoRelease> = BTreeMap::new();
    for item in &plan.items {
        for root in roots_of(item) {
            if under(&root, &folder_s) {
                let r = judge(index, item, &root, &folder_s)?;
                repos.entry(norm(&root)).or_insert(r);
            }
        }
    }
    let rows = index.repositories()?;
    for row in rows.iter().filter(|r| under(&r.root, &folder_s)) {
        repos.entry(norm(&row.root)).or_insert_with(|| RepoRelease {
            root: row.root.clone(),
            project: None,
            target: None,
            state: RepoState::Unknown,
            missing: vec!["está en el índice pero el plan no lo nombra".to_owned()],
            ignored: Vec::new(),
            ignored_total: 0,
        });
    }
    for u in index.unreadable()? {
        if under(&u.root, &folder_s) && !repos.contains_key(&norm(&u.root)) {
            repos.insert(
                norm(&u.root),
                RepoRelease {
                    root: u.root.clone(),
                    project: None,
                    target: None,
                    state: RepoState::Unknown,
                    missing: vec![format!("no se pudo leer: {}", u.detail)],
                    ignored: Vec::new(),
                    ignored_total: 0,
                },
            );
        }
    }

    let known: HashSet<String> = repos.keys().cloned().collect();
    let mut walk = Walk::default();
    walk.visit(folder, &known);

    for r in repos.values_mut() {
        if matches!(r.state, RepoState::Kept | RepoState::Missing) {
            (r.ignored, r.ignored_total) = ignored(Path::new(&r.root));
        }
    }
    let repos: Vec<RepoRelease> = repos.into_values().collect();
    let mut by_state = BTreeMap::new();
    for r in &repos {
        let word = r.state.as_str().to_owned();
        *by_state.entry(word).or_insert(0) += 1;
    }
    let releasable = repos
        .iter()
        .all(|r| matches!(r.state, RepoState::Kept | RepoState::NothingToKeep))
        && walk.not_indexed.is_empty()
        && walk.outside_files == 0
        && walk.unreadable.is_empty();
    Ok(Release {
        folder: folder_s,
        dest: plan.dest.clone(),
        releasable,
        repos,
        by_state,
        not_indexed: walk.not_indexed,
        outside_files: walk.outside_files,
        outside_bytes: walk.outside_bytes,
        outside_sample: walk.outside_sample,
        unreadable: walk.unreadable,
    })
}

/// Every repository a plan item stands for: its source and its other copies.
pub(crate) fn roots_of(item: &Item) -> Vec<String> {
    let mut out = vec![item.source.clone()];
    out.extend(item.copies.iter().map(|c| c.root.clone()));
    out
}

/// What the destination holds of `root`, one repository of `item`, when `folder` is what would be let go.
pub(crate) fn judge(
    index: &Index,
    item: &Item,
    root: &str,
    folder: &str,
) -> Result<RepoRelease, OrganizeError> {
    let mut r = RepoRelease {
        root: root.to_owned(),
        project: Some(item.key.clone()),
        target: item.target.clone(),
        state: RepoState::Kept,
        missing: Vec::new(),
        ignored: Vec::new(),
        ignored_total: 0,
    };
    match item.action {
        // BUG-180: a recoverable source brought only history, so «ya está» is not «nothing to lose».
        Action::Present if item.class == Class::Recoverable => {
            let lost = recoverable_not_held(Path::new(root), item.target.as_deref());
            if !lost.is_empty() {
                r.state = RepoState::Missing;
                r.missing = lost;
            }
        }
        Action::Present => {}
        Action::AddBranches => {
            let own: Vec<String> = item
                .branches
                .iter()
                .filter(|b| same(&b.source, root))
                .map(|b| format!("{} ({})", b.name, add_word(b)))
                .collect();
            if !own.is_empty() {
                r.state = RepoState::Missing;
                r.missing = own;
            }
        }
        Action::Create => {
            r.state = RepoState::Missing;
            r.missing.push(format!(
                "el destino {} no existe todavía",
                item.target.as_deref().unwrap_or("?")
            ));
        }
        Action::Recoverable => {
            r.state = if item.target.is_some() {
                RepoState::Missing
            } else {
                RepoState::Unknown
            };
            r.missing.push(item.reason.clone());
        }
        Action::Conflict => {
            r.state = RepoState::Missing;
            r.missing.push(item.reason.clone());
        }
        Action::Skip => match item.class {
            Class::Nothing => r.state = RepoState::NothingToKeep,
            Class::LinkedWorktree => {
                // Its branches live in the main repository, which the plan brings; its uncommitted work and
                // stashes do not travel with it.
                let row = index
                    .repositories()?
                    .into_iter()
                    .find(|row| same(&row.root, root));
                match row.and_then(|row| row.dirty_count) {
                    Some(0) => {}
                    Some(n) => {
                        r.state = RepoState::Missing;
                        r.missing.push(format!(
                            "worktree enlazado con {n} archivos sin commit que Organizar no trae"
                        ));
                    }
                    None => {
                        r.state = RepoState::Unknown;
                        r.missing
                            .push("worktree enlazado cuyo estado no se leyó".to_owned());
                    }
                }
                // a commit only its detached HEAD holds goes with the folder's record: no reference keeps it
                match detached_head(root) {
                    Ok(Some(head)) if !crate::plan::head_reached(root, head, true) => {
                        if r.state != RepoState::Unknown {
                            r.state = RepoState::Missing;
                        }
                        let short: String = head.to_string().chars().take(10).collect();
                        r.missing.push(format!(
                            "worktree enlazado con la HEAD suelta en {short}, que ninguna rama tiene: `git branch <nombre> {short}` la guarda"
                        ));
                    }
                    Ok(_) => {}
                    Err(e) => {
                        r.state = RepoState::Unknown;
                        r.missing
                            .push(format!("worktree enlazado cuya HEAD no se pudo leer: {e}"));
                    }
                }
            }
            _ => {
                r.state = RepoState::Unknown;
                r.missing.push(item.reason.clone());
            }
        },
    }
    // BUG-189: the target has every tip, but its history was cut and this copy has what comes before
    if r.state == RepoState::Kept
        && let Some(target) = item.target.as_deref().filter(|t| !same(t, root))
        && let Ok(holder) = git::open_repository(Path::new(target))
        && let Ok(copy) = git::open_repository(Path::new(root))
        && let Some(line) = cut_line(&copy, &holder, Path::new(target))
            .or_else(|| unmarked_cut_line(&copy, &holder, Path::new(target)))
    {
        r.state = RepoState::Missing;
        r.missing.push(line);
    }
    // BUG-194: the plan says what it would write; only git says what the target holds. A recovered source has its own
    // check above, and a linked worktree has no references of its own.
    if r.state == RepoState::Kept
        && !matches!(item.class, Class::Recoverable | Class::LinkedWorktree)
        && let Some(target) = item.target.as_deref().filter(|t| !same(t, root))
    {
        let owner = index
            .setting(index::SETTING_OWNER_WITHOUT_ORIGIN)?
            .unwrap_or_else(|| crate::plan::OWNER_WITHOUT_ORIGIN.to_owned());
        let own = own_orgs(&index.homes()?, &owner);
        match not_held(index, Path::new(root), Path::new(target), &own) {
            Ok(None) => {}
            Ok(Some(line)) => {
                r.state = RepoState::Missing;
                r.missing.push(line);
            }
            Err(why) => {
                r.state = RepoState::Unknown;
                r.missing.push(why);
            }
        }
    }
    // BUG-197: a worktree elsewhere keeps its commits here, one its detached HEAD alone holds too; a worktree under
    // `folder` is judged on its own
    if r.state == RepoState::Kept
        && let Ok(repo) = git::open_repository(Path::new(root))
        && !repo.is_worktree()
    {
        match worktrees_outside(&repo, folder) {
            Ok(outside) if outside.is_empty() => {}
            Ok(outside) => {
                r.state = RepoState::Missing;
                r.missing.push(format!(
                    "tiene worktrees fuera de su carpeta: {}",
                    sample(&outside)
                ));
            }
            Err(e) => {
                r.state = RepoState::Unknown;
                r.missing
                    .push(format!("no se pudieron leer sus worktrees: {e}"));
            }
        }
    }
    // stashes nobody read (a reftable repository, whose working tree is not read either) are not "no stashes": the
    // copy is never called held, nor empty
    if matches!(r.state, RepoState::Kept | RepoState::NothingToKeep)
        && index.stashes_unknown(root)?
    {
        r.state = RepoState::Unknown;
        r.missing.push(
            "no se sabe si tiene stashes o trabajo sin commit: el escaneo no los pudo leer"
                .to_owned(),
        );
    }
    // branches of this copy an apply could not bring for their incomplete history: deleting it would lose them
    for add in item.unbringable.iter().filter(|a| same(&a.source, root)) {
        r.state = RepoState::Unknown;
        r.missing.push(format!(
            "{}: la copia no tiene toda su historia y no se pudo traer",
            add.source_ref.as_deref().unwrap_or(&add.name)
        ));
    }
    Ok(r)
}

/// What the repository at `target` lacks of the one at `copy`, as one line, by the check `keep` makes: the branches,
/// tags, stashes and detached `HEAD` ([`reachable_tips`] against [`Door::reached`], `own` saying whose
/// remote-tracking branches count) or, for a copy with no commit, the files of its working tree (BUG-195).
///
/// # Errors
/// Why the copy or the target could not be read or compared.
fn not_held(
    index: &Index,
    copy: &Path,
    target: &Path,
    own: &HashSet<String>,
) -> Result<Option<String>, String> {
    let repo =
        git::open_repository(copy).map_err(|e| format!("no se pudo abrir la copia: {e:#}"))?;
    let stashes = stash_oids(&repo)
        .map_err(|e| format!("no se pudieron leer sus stashes: {}", e.message()))?;
    let wanted = reachable_tips(&repo, &stashes, own)
        .map_err(|e| format!("no se pudieron leer sus refs: {}", e.message()))?;
    let unborn = matches!(repo.head(), Err(e) if e.code() == git2::ErrorCode::UnbornBranch);
    let files = if wanted.is_empty() && unborn && !repo.is_bare() {
        // every indexed repository: one nested in this folder is judged on its own, and an unindexed one shows to
        // git as a folder, never as a file
        let known: HashSet<String> = index
            .repositories()
            .map_err(|e| e.to_string())?
            .iter()
            .map(|row| norm(&row.root))
            .collect();
        uncommitted_files(&repo, copy, &known)
            .map_err(|e| format!("no se pudo leer su estado: {}", e.message()))?
    } else {
        Vec::new()
    };
    if wanted.is_empty() && files.is_empty() {
        return Ok(None);
    }
    let unread = |e: String| format!("no se pudo leer {}: {e}", target.display());
    let door = Door::open(target).map_err(unread)?;
    let held = door.reached().map_err(unread)?;
    if !files.is_empty() {
        // a file is looked for in the commits' trees, which only libgit2 reads here
        let Door::Git(holder) = &door else {
            return Err(format!(
                "{} guarda sus referencias como reftable: no se pudo comparar el trabajo sin commit",
                target.display()
            ));
        };
        let lacking: Vec<String> = files
            .into_iter()
            .filter(|(path, oid)| !held.holds_file(holder, path, *oid))
            .map(|(path, _)| path)
            .collect();
        return Ok((!lacking.is_empty()).then(|| {
            format!(
                "{} no tiene su trabajo sin commit: {}",
                target.display(),
                sample(&lacking)
            )
        }));
    }
    let missing: Vec<String> = wanted
        .into_iter()
        .filter(|(_, oid)| !held.holds(*oid))
        .map(|(name, _)| name)
        .collect();
    Ok((!missing.is_empty())
        .then(|| format!("{} no tiene: {}", target.display(), sample(&missing))))
}

/// The commit of the detached `HEAD` of the repository at `root`; `None` when `HEAD` is on a branch.
fn detached_head(root: &str) -> Result<Option<Oid>, String> {
    let repo = git::open_repository(Path::new(root)).map_err(|e| format!("{e:#}"))?;
    if !repo.head_detached().map_err(|e| e.to_string())? {
        return Ok(None);
    }
    let commit = repo.head().and_then(|h| h.peel_to_commit());
    Ok(Some(commit.map_err(|e| e.to_string())?.id()))
}

/// Why `holder` (at `at`) does not hold `copy` although it may have its tips (BUG-189), or `None` when nothing of its
/// history is cut: a shallow repository ends at its boundary commits, and the copy may have what comes before one; a
/// partial clone has commits whose files stayed at its remote. A boundary that cannot be read counts as cut.
pub(crate) fn cut_line(copy: &Repository, holder: &Repository, at: &Path) -> Option<String> {
    if is_partial(holder) {
        return Some(format!(
            "{} es un clon parcial: le faltan archivos de su historia, que esta copia puede tener",
            at.display()
        ));
    }
    if !holder.is_shallow() {
        return None;
    }
    let boundary = git::shallow_boundary(holder);
    let cut = boundary.is_empty()
        || boundary.iter().any(|b| {
            copy.find_commit(*b)
                .is_ok_and(|c| has_any(copy, c.parent_ids()))
        });
    cut.then(|| history_cut(at, "git fetch --unshallow"))
}

/// [`cut_line`] for a history that stops without git's mark: a commit under a reference or `HEAD` of `holder` names a
/// parent that is not there, and the copy has it. A holder that cannot be walked for another reason counts as cut.
/// `keep` holds the copy without it, because its own walk of such a holder fails, and asks it to say why.
pub(crate) fn unmarked_cut_line(
    copy: &Repository,
    holder: &Repository,
    at: &Path,
) -> Option<String> {
    let cut = lacks_what_copy_has(copy, holder).unwrap_or(true);
    // `--unshallow` is refused on a repository without the mark
    cut.then(|| history_cut(at, "git fetch --refetch origin"))
}

/// Whether `copy` has a parent that `holder` names under its references or `HEAD` and lacks.
fn lacks_what_copy_has(copy: &Repository, holder: &Repository) -> Result<bool, git::GitError> {
    let mut tips = Vec::new();
    for reference in holder.references()? {
        if let Ok(commit) = reference?.peel_to_commit() {
            tips.push(commit.id());
        }
    }
    if let Ok(head) = holder.head().and_then(|h| h.peel_to_commit()) {
        tips.push(head.id());
    }
    for point in git::cut_points(holder, &tips)? {
        let commit = holder.find_commit(point)?;
        let missing = commit
            .parent_ids()
            .filter(|p| holder.find_commit(*p).is_err());
        if has_any(copy, missing) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether `copy` has one of `commits`.
fn has_any(copy: &Repository, mut commits: impl Iterator<Item = Oid>) -> bool {
    commits.any(|c| copy.find_commit(c).is_ok())
}

fn history_cut(at: &Path, command: &str) -> String {
    format!(
        "{} tiene la historia recortada y le falta la anterior, que esta copia tiene: `{command}` allí la trae de su origin",
        at.display()
    )
}

/// A clone made with `--filter`: git fetches its missing objects from the remote marked as promisor.
fn is_partial(repo: &Repository) -> bool {
    let Ok(config) = repo.config() else {
        return false;
    };
    config.get_string("extensions.partialclone").is_ok()
        || repo.remotes().is_ok_and(|names| {
            names.iter().flatten().any(|n| {
                config
                    .get_bool(&format!("remote.{n}.promisor"))
                    .unwrap_or(false)
            })
        })
}

/// What deleting a recoverable source would lose although `target` holds what apply brought from it: its working tree,
/// and every branch, tag, stash or `HEAD` commit the target lacks or that cannot be read.
fn recoverable_not_held(root: &Path, target: Option<&str>) -> Vec<String> {
    let mut lost = Vec::new();
    // a bare repository is its own gitdir: it has no working tree
    if !git::is_bare_repository(root) {
        match fs::read_dir(root) {
            Ok(mut entries) => {
                if entries.any(|e| !e.is_ok_and(|e| git::is_git_entry(&e.file_name()))) {
                    lost.push("su árbol de trabajo no se trae".to_owned());
                }
            }
            Err(e) => lost.push(format!("no se pudo leer la carpeta: {e}")),
        }
    }
    let src = match git::open_repository(root) {
        Ok(src) => src,
        Err(e) => {
            // a folder of objects only lacks HEAD or config and has no refs to lose
            let dot = root.join(".git");
            if dot.join("HEAD").is_file() && dot.join("config").is_file() {
                lost.push(format!("no se pudieron leer sus refs: {e:#}"));
            }
            return lost;
        }
    };
    let dst = target.and_then(|t| git::open_repository(Path::new(t)).ok());
    let held = |oid| dst.as_ref().is_some_and(|d| d.find_commit(oid).is_ok());
    let refs = match src.references() {
        Ok(refs) => refs,
        Err(e) => {
            lost.push(format!("no se pudieron leer sus refs: {e}"));
            return lost;
        }
    };
    for r in refs {
        let Ok(r) = r else {
            lost.push("no se pudieron leer sus refs".to_owned());
            continue;
        };
        let name = String::from_utf8_lossy(r.name_bytes()).into_owned();
        if name == "refs/stash" {
            lost.push("sus stashes no se traen".to_owned());
        } else if (name.starts_with("refs/heads/") || name.starts_with("refs/tags/"))
            && !r.peel(ObjectType::Commit).is_ok_and(|c| held(c.id()))
        {
            lost.push(format!("{name}: no está en el destino"));
        }
    }
    if let Ok(head) = src.head().and_then(|h| h.peel_to_commit())
        && !held(head.id())
    {
        lost.push("el commit de HEAD no está en el destino".to_owned());
    }
    lost
}

fn add_word(b: &crate::plan::BranchAdd) -> &'static str {
    match b.kind {
        crate::plan::AddKind::Branch => "rama",
        crate::plan::AddKind::Stash => "stash",
        crate::plan::AddKind::Head => "HEAD suelta",
        crate::plan::AddKind::Wip => "cambios sin commit",
        crate::plan::AddKind::Recovered => "historia recuperada",
        crate::plan::AddKind::Advance => "avance de rama",
    }
}

/// Entries git ignores in the repository at `root`, without descending into an ignored folder.
fn ignored(root: &Path) -> (Vec<String>, usize) {
    let Ok(repo) = git::open_repository(root) else {
        return (Vec::new(), 0);
    };
    let mut opts = StatusOptions::new();
    opts.include_ignored(true)
        .include_untracked(false)
        .recurse_ignored_dirs(false)
        .exclude_submodules(true);
    let Ok(st) = repo.statuses(Some(&mut opts)) else {
        return (Vec::new(), 0);
    };
    let all: Vec<String> = st
        .iter()
        .filter(|e| e.status().is_ignored())
        .filter_map(|e| e.path().map(str::to_owned))
        .collect();
    let total = all.len();
    (all.into_iter().take(SAMPLE).collect(), total)
}

/// The walk of the folder: repositories on disk the index lacks, and files outside every repository.
#[derive(Default)]
struct Walk {
    not_indexed: Vec<String>,
    outside_files: u64,
    outside_bytes: u64,
    outside_sample: Vec<String>,
    unreadable: Vec<String>,
}

impl Walk {
    fn visit(&mut self, start: &Path, known: &HashSet<String>) {
        // (folder, inside a repository)
        let mut stack: Vec<(PathBuf, bool)> = vec![(start.to_path_buf(), false)];
        while let Some((dir, inside)) = stack.pop() {
            let key = norm(&dir.to_string_lossy());
            let is_repo = dir.join(".git").exists() || git::is_bare_repository(&dir);
            if is_repo && !known.contains(&key) {
                self.not_indexed.push(dir.to_string_lossy().into_owned());
            }
            let inside = inside || is_repo || known.contains(&key);
            let entries = match fs::read_dir(&dir) {
                Ok(e) => e,
                Err(_) => {
                    self.unreadable.push(dir.to_string_lossy().into_owned());
                    continue;
                }
            };
            for e in entries.flatten() {
                let Ok(ft) = e.file_type() else { continue };
                let path = e.path();
                if ft.is_dir() {
                    if !git::is_git_entry(&e.file_name()) {
                        stack.push((path, inside));
                    }
                } else if !inside {
                    self.outside_files += 1;
                    self.outside_bytes += e.metadata().map(|m| m.len()).unwrap_or(0);
                    if self.outside_sample.len() < SAMPLE {
                        self.outside_sample
                            .push(path.to_string_lossy().into_owned());
                    }
                }
            }
        }
        self.not_indexed.sort();
        self.outside_sample.sort();
    }
}

/// A path compared the way Windows does: one separator, no trailing one, without regard to case.
pub(crate) fn norm(p: &str) -> String {
    p.replace('/', "\\").trim_end_matches('\\').to_lowercase()
}

pub(crate) fn same(a: &str, b: &str) -> bool {
    norm(a) == norm(b)
}

/// Whether `root` is `folder` or lies under it.
pub(crate) fn under(root: &str, folder: &str) -> bool {
    let (r, f) = (norm(root), norm(folder));
    r == f || r.starts_with(&format!("{f}\\"))
}

/// Whether `root` is a repository in its place under `dest`: exactly `<dest>\<org>\<repo>`, `org` starting with a
/// letter or a digit as every GitHub account name does. A leftover folder of an
/// older layout (`_origen`, `_sin-origin`, …) is ever a place, so a copy there never holds a source (design
/// `docs/designs/2026-11-15-destination-and-repo.md`).
#[must_use]
pub fn canonical(root: &str, dest: &str) -> bool {
    let (r, d) = (norm(root), norm(dest));
    let Some(rest) = r.strip_prefix(&format!("{d}\\")) else {
        return false;
    };
    let parts: Vec<&str> = rest.split('\\').collect();
    parts.len() == 2
        && !parts[1].is_empty()
        && parts[0]
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphanumeric())
}

/// Whether `folder` may be judged against `dest` as a source (`move`, `keep`, `move-review`): outside the destination,
/// its intake beside it included (`<parent>\sounding\<dest name>\intake`). Never the destination, a folder that holds it, an organization's
/// place or a leftover folder in it: those are carried into the intake first (`sounding organize intake`, a rename on the
/// same drive).
///
/// # Errors
/// The reason `folder` is refused.
pub fn source_allowed(folder: &Path, dest: &Path) -> Result<(), String> {
    let (f, d) = (folder.to_string_lossy(), dest.to_string_lossy());
    if under(&d, &f) {
        return Err(format!("{f} es el destino {d} o lo contiene"));
    }
    if !under(&f, &d) {
        return Ok(());
    }
    // the intake is beside the destination, so nothing under the destination is ever judged as a source
    let area = crate::intake::intake_area(dest);
    let area = area.to_string_lossy();
    Err(format!(
        "{f} está dentro del destino {d}: solo se juzga lo que está en {area}; llévalo antes con `sounding organize intake {f} --dest {d} --delete`"
    ))
}

/// For a `folder` that [`source_allowed`] refuses only for lying under `dest`: whether it is the checkout of a
/// submodule inside a repository in its place (`<dest>\<org>\<repo>`), which `keep` judges in place (BUG-153). Its
/// `.git` is a file whose `gitdir:` names a folder inside that repository's `.git\modules`, no other repository lies
/// between the two, and that repository does not track it. `None` when `folder` is not such a checkout.
///
/// # Errors
/// The checkout is one the repository tracks, or whether it tracks it cannot be read: why `folder` is not judged.
pub(crate) fn leftover_checkout(folder: &Path, dest: &Path) -> Option<Result<PathBuf, String>> {
    if folder.components().any(|c| c == Component::ParentDir) {
        return None;
    }
    let d = dest.to_string_lossy();
    let parent = folder
        .ancestors()
        .skip(1)
        .find(|a| canonical(&a.to_string_lossy(), &d))?;
    let nested = folder
        .ancestors()
        .skip(1)
        .take_while(|a| *a != parent)
        .any(|a| a.join(".git").exists());
    if nested {
        return None;
    }
    let text = fs::read_to_string(folder.join(".git")).ok()?;
    let gitdir = text.lines().find_map(|l| l.strip_prefix("gitdir:"))?.trim();
    let gitdir = by_name(&folder.join(gitdir));
    let modules = parent.join(".git").join("modules");
    let (gitdir, modules) = (gitdir.to_string_lossy(), modules.to_string_lossy());
    if same(&gitdir, &modules) || !under(&gitdir, &modules) {
        return None;
    }
    Some(match git::tracks(parent, folder) {
        Some(false) => Ok(parent.to_path_buf()),
        _ => Err(format!(
            "{} está dentro del destino {d} y es un submódulo de {}: no se juzga solo",
            folder.display(),
            parent.display()
        )),
    })
}

/// `path` with `.` and `..` worked out by name, without asking the disk.
fn by_name(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for step in path.components() {
        match step {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

#[cfg(test)]
mod place_tests {
    use super::*;

    #[test]
    fn only_org_and_repo_directly_under_the_destination_is_a_place() {
        let d = r"D:\repos";
        assert!(canonical(r"D:\repos\acme\tool", d));
        assert!(canonical(r"d:/Repos/Acme/Tool/", d));
        assert!(canonical(r"D:\repos\sin-origen\x", d));
        for no in [
            r"D:\repos\_origen\x\y",
            r"D:\repos\_sin-origin\x",
            r"D:\repos\.sounding\intake\D\x",
            r"D:\repos\acme\tool\sub",
            r"D:\repos\acme",
            r"D:\repos",
            r"E:\repos\acme\tool",
            r"D:\reposx\acme\tool",
        ] {
            assert!(!canonical(no, d), "{no} is not a place");
        }
    }

    #[test]
    fn a_source_under_the_destination_is_judged_only_from_the_intake() {
        let d = Path::new(r"D:\repos");
        for no in [
            r"D:\repos",
            r"D:\",
            r"D:\repos\_origen",
            r"D:\repos\acme\tool",
            r"D:\repos\.sounding\intake\D\repos\_origen",
        ] {
            assert!(source_allowed(Path::new(no), d).is_err(), "{no} refused");
        }
        for yes in [
            r"D:\sounding\repos\intake",
            r"D:\sounding\repos\intake\D\repos\_origen",
            r"B:\weaver-sync",
            r"D:\reposx",
        ] {
            assert!(source_allowed(Path::new(yes), d).is_ok(), "{yes} allowed");
        }
    }
}
