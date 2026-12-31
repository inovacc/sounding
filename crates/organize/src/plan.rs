//! Organizar slice 2: where each project goes in the destination tree and what has to be written there
//! (`docs/ORGANIZE.md` R-10 to R-18). The decisions about which repositories are one project come from
//! [`crate::group_min`] over the index; this module adds the destination: a path per project, an action, the
//! branches to add and a reason, and it reads (never writes) two things off the disk: whether a source `.git` that
//! holds nothing still has files beside it, and the repository that already sits at a target path, so an apply
//! completes it instead of overwriting it.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use domain::origin::{normalize_origin, without_credentials};
use domain::{RefKind, UnreadableState};
use git2::{ObjectType, Oid, Repository};
use index::{Index, RepositoryRow, UnreadableRow};
use serde::Serialize;

use crate::report::{Copy, Nested, PossibleFork, Verdict};
use crate::{OrganizeError, group_min, history_of, now_rfc3339, recover, reftable, slug};

/// The folder for the repositories with no `origin` until the person names their account
/// ([`index::SETTING_OWNER_WITHOUT_ORIGIN`], read by [`plan`]). An option of the plan, not a constant of the logic:
/// [`PlanOptions::owner`]. No person's name is written in the product (operator, 2026-11-14).
pub const OWNER_WITHOUT_ORIGIN: &str = "sin-origen";

/// What the plan decides for one project.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum Action {
    /// The target does not exist: make it from the canonical copy.
    #[serde(rename = "crear")]
    Create,
    /// The target exists: add the refs it lacks as branches, touch nothing else.
    #[serde(rename = "añadir ramas")]
    AddBranches,
    /// The target exists and holds everything.
    #[serde(rename = "ya está")]
    Present,
    /// Objects exist but HEAD, refs or config are gone. With a target, apply recovers it: every object is copied
    /// and each tip with a complete history gets a `recuperado/<oid>` branch; without one, nothing is written.
    #[serde(rename = "recuperable")]
    Recoverable,
    /// Nothing to bring: no history and no files, a gitfile into a missing gitdir, a linked worktree.
    #[serde(rename = "omitir")]
    Skip,
    /// The target cannot be read or its name is not safe: nothing is written for this project.
    #[serde(rename = "conflicto")]
    Conflict,
}

impl Action {
    /// The word the plan prints.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Action::Create => "crear",
            Action::AddBranches => "añadir ramas",
            Action::Present => "ya está",
            Action::Recoverable => "recuperable",
            Action::Skip => "omitir",
            Action::Conflict => "conflicto",
        }
    }
}

/// What kind of source a project comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Class {
    /// A repository with history, with or without an origin.
    Normal,
    /// Files and no history: a `.git` with no objects (or none), or an unborn repository with files.
    NoHistory,
    /// Objects but no HEAD, refs or config.
    Recoverable,
    /// No history and no files.
    Nothing,
    LinkedWorktree,
    BrokenGitfile,
    /// A repository none of whose branches has its whole history in the source: an apply refused to create it (BUG-10).
    IncompleteHistory,
    Unknown,
}

impl Class {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Class::Normal => "normal",
            Class::NoHistory => "sin_historia",
            Class::Recoverable => "recuperable",
            Class::Nothing => "nada",
            Class::LinkedWorktree => "worktree_enlazado",
            Class::BrokenGitfile => "gitfile_roto",
            Class::IncompleteHistory => "historia_incompleta",
            Class::Unknown => "desconocido",
        }
    }
}

/// What a ref to add comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AddKind {
    /// A local branch of a source repository.
    Branch,
    /// A stash entry, kept as a ref to its commit.
    Stash,
    /// A commit only a detached `HEAD` of the source reaches, kept as `copia/<slug>/head`.
    Head,
    /// The uncommitted work of a copy, committed over its HEAD on the destination side.
    Wip,
    /// A commit tip recovered from a source with objects and no refs: `recuperado/<12 characters of the id>`.
    Recovered,
    /// Operator, 2026-11-13, for the person's own organizations: the target's existing branch `name` moves forward to
    /// the source's commit when that commit descends from it (fast-forward, nothing of the target is lost); when the
    /// two diverged, the source's commit becomes the `fallback` branch instead and the target's branch is not touched.
    Advance,
}

/// A ref the target must get.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BranchAdd {
    /// The branch name in the target, without `refs/heads/`: `copia/<slug>/<branch>` (R-14), or the branch's own
    /// name for a branch of the canonical copy the target lacks.
    pub name: String,
    pub kind: AddKind,
    /// The source repository it comes from.
    pub source: String,
    /// The source ref (`refs/heads/x`, or `HEAD` for [`AddKind::Head`]); `None` for a stash or the uncommitted work.
    pub source_ref: Option<String>,
    /// The commit as the index knew it; apply reads the source again.
    pub oid: Option<String>,
    /// For [`AddKind::Advance`]: the branch the commit gets when it does not descend from the target's branch.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fallback: Option<String>,
    /// For [`AddKind::Wip`]: the fingerprint the scan read for the uncommitted work ([`RepositoryRow::dirty_hash`]),
    /// which apply writes in the commit ([`DIRTY_HASH_TRAILER`]); `None` when unknown.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dirty_hash: Option<String>,
}

/// The trailer of a wip commit that carries the fingerprint of the uncommitted work it was made for.
pub(crate) const DIRTY_HASH_TRAILER: &str = "Sounding-Dirty-Hash: ";

/// The fingerprint a commit message carries in its [`DIRTY_HASH_TRAILER`] line (the last one, if several). The subject
/// is never read as a trailer.
fn dirty_hash_trailer(message: &str) -> Option<&str> {
    message
        .lines()
        .skip(1)
        .filter_map(|l| l.strip_prefix(DIRTY_HASH_TRAILER))
        .map(str::trim)
        .filter(|h| !h.is_empty())
        .last()
}

/// A copy of the project other than the canonical one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CopyRef {
    pub root: String,
    pub slug: String,
    pub verdict: Verdict,
}

/// One project's place in the destination.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Item {
    /// The project key (`github:org/repo`, `root:<commit>`), `ruta:<root>` for a repository that could not be
    /// grouped, or the path of what was left out.
    pub key: String,
    pub org: Option<String>,
    pub repo: Option<String>,
    /// Where it goes; `None` when nothing is written for it.
    pub target: Option<String>,
    pub action: Action,
    pub class: Class,
    /// The canonical copy, or the folder the files come from.
    pub source: String,
    /// The canonical copy's origin without credentials.
    pub origin: Option<String>,
    /// The ref HEAD points at in the canonical copy.
    pub head_ref: Option<String>,
    /// Local branches of the canonical copy a `crear` brings (all of them, with their tags).
    pub mirrored_branches: usize,
    pub branches: Vec<BranchAdd>,
    pub copies: Vec<CopyRef>,
    /// Things apply leaves alone and says so: a ref that exists with another target, a redundant copy.
    pub notes: Vec<String>,
    /// Refs of a copy an earlier apply could not bring, after that copy's last scan: their history is incomplete in
    /// it. Not asked for again until a scan reads the copy again; `liberar` keeps that copy `desconocido`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub unbringable: Vec<BranchAdd>,
    pub reason: String,
}

/// The destination plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Plan {
    pub generated_at: String,
    pub dest: String,
    /// Why no plan was made: the destination is not acceptable (R-12).
    pub refused: Option<String>,
    pub items: Vec<Item>,
    /// Count per action word.
    pub by_action: BTreeMap<String, usize>,
    /// Count per class.
    pub by_class: BTreeMap<String, usize>,
    pub nested: Vec<Nested>,
    pub possible_forks: Vec<PossibleFork>,
}

impl Plan {
    /// A fingerprint of what [`crate::apply()`] would write for this plan (BUG-110): the destination, the refusal and,
    /// per item, every field apply reads to write. The time of the plan and the texts that decide no write are left
    /// out, and neither the items' nor the branches' order counts. The same in every process.
    ///
    /// # Errors
    /// Fails when libgit2 cannot hash the text.
    pub fn fingerprint(&self) -> Result<String, OrganizeError> {
        let mut items: Vec<String> = self
            .items
            .iter()
            .map(|item| {
                // every field is named, so a new one does not compile until it is classed here
                let Item {
                    key,
                    org,
                    repo,
                    target,
                    action,
                    class,
                    source,
                    origin,
                    head_ref,
                    branches,
                    mirrored_branches: _,
                    copies: _,
                    notes: _,
                    unbringable: _,
                    reason: _,
                } = item;
                let mut adds: Vec<String> = branches
                    .iter()
                    .map(|add| {
                        let BranchAdd {
                            name,
                            kind,
                            source,
                            source_ref,
                            oid,
                            fallback,
                            dirty_hash,
                        } = add;
                        format!(
                            "{:?}",
                            (name, kind, source, source_ref, oid, fallback, dirty_hash)
                        )
                    })
                    .collect();
                adds.sort_unstable();
                format!(
                    "{:?}",
                    (
                        key, org, repo, target, action, class, source, origin, head_ref, adds
                    )
                )
            })
            .collect();
        items.sort_unstable();
        let text = format!("{:?}", (&self.dest, &self.refused, items));
        Ok(Oid::hash_object(ObjectType::Blob, text.as_bytes())?.to_string())
    }
}

/// Options the person chooses.
#[derive(Debug, Clone)]
pub struct PlanOptions {
    /// The folder under the destination for repositories with no usable origin.
    pub owner: String,
    /// Organizations that live under a root of their own instead of the destination (`org`, `root`); empty means
    /// "read them from the index" (operator, 2026-11-13: B:\platform for the person's own organizations).
    pub homes: Vec<(String, PathBuf)>,
    /// Plan only the projects with a repository under this folder, each with all its copies wherever they are
    /// (`--under`). The rest of the index is not read: a plan of one folder no longer costs a plan of every disk
    /// (BUG-13). `None` plans everything.
    pub only: Option<PathBuf>,
    /// The person's projects home (`sounding projects --set-home`). A destination equal to it is accepted even when an
    /// indexed repository sits at its root (R-12 skips only that repository); any other destination inside an indexed
    /// repository stays refused.
    pub home: Option<PathBuf>,
}

impl Default for PlanOptions {
    fn default() -> Self {
        Self {
            owner: OWNER_WITHOUT_ORIGIN.to_owned(),
            homes: Vec::new(),
            only: None,
            home: None,
        }
    }
}

impl PlanOptions {
    /// The folder that holds `org`'s repositories: its own root when it has one, else the destination.
    fn root_for<'a>(&'a self, dest: &'a Path, org: &str) -> &'a Path {
        self.homes
            .iter()
            .find(|(o, _)| o.eq_ignore_ascii_case(org))
            .map_or(dest, |(_, r)| r.as_path())
    }
}

/// Why a repository whose refs are a reftable is not read as a copy: `apply` opens every source with libgit2.
const REFTABLE_SOURCE: &str = "sus referencias son un reftable: Organizar no la lee como copia";

/// Whether `row` is a reftable repository. A scan leaves the stashes of one unread, so no other row is opened.
fn is_reftable_source(row: &RepositoryRow) -> bool {
    row.stash_count.is_none() && reftable::open(Path::new(&row.root)).is_some()
}

/// The plan for everything the index holds, with the default options.
///
/// # Errors
/// Fails when the index cannot be read.
pub fn plan(index: &Index, dest: &Path) -> Result<Plan, OrganizeError> {
    plan_progress(index, dest, &mut |_| {})
}

/// [`plan`] telling `progress` each step ([`plan_with_progress`]).
///
/// # Errors
/// Fails when the index cannot be read.
pub fn plan_progress(
    index: &Index,
    dest: &Path,
    progress: &mut dyn FnMut(PlanProgress),
) -> Result<Plan, OrganizeError> {
    let mut opts = PlanOptions::default();
    if let Some(owner) = index.setting(index::SETTING_OWNER_WITHOUT_ORIGIN)? {
        opts.owner = owner;
    }
    plan_with_progress(index, dest, &opts, progress)
}

/// The plan of the projects with a repository under `folder` (a disk too), each with all its copies: [`plan`] limited
/// to them, without reading the rest of the index.
///
/// # Errors
/// Fails when the index cannot be read.
pub fn plan_under(index: &Index, dest: &Path, folder: &Path) -> Result<Plan, OrganizeError> {
    plan_under_progress(index, dest, folder, &mut |_| {})
}

/// [`plan_under`] telling `progress` each step ([`plan_with_progress`]).
///
/// # Errors
/// Fails when the index cannot be read.
pub fn plan_under_progress(
    index: &Index,
    dest: &Path,
    folder: &Path,
    progress: &mut dyn FnMut(PlanProgress),
) -> Result<Plan, OrganizeError> {
    let mut opts = PlanOptions::default();
    if let Some(owner) = index.setting(index::SETTING_OWNER_WITHOUT_ORIGIN)? {
        opts.owner = owner;
    }
    opts.only = Some(folder.to_path_buf());
    Ok(crate::scoped(
        &plan_with_progress(index, dest, &opts, progress)?,
        folder,
    ))
}

/// [`plan_under`] for a move into `dest`: every project goes under `dest`, the person's own organizations too, whose
/// home is otherwise a root of their own (operator, 2026-11-15: the destination is the one source of truth).
///
/// # Errors
/// Fails when the index cannot be read.
pub fn plan_into(index: &Index, dest: &Path, folder: &Path) -> Result<Plan, OrganizeError> {
    plan_into_home(index, dest, folder, None)
}

/// [`plan_into`] knowing the person's projects `home`: a `dest` equal to it is accepted although an indexed repository
/// sits at its root.
///
/// # Errors
/// Fails when the index cannot be read.
pub fn plan_into_home(
    index: &Index,
    dest: &Path,
    folder: &Path,
    home: Option<&Path>,
) -> Result<Plan, OrganizeError> {
    plan_into_home_progress(index, dest, folder, home, &mut |_| {})
}

/// [`plan_into_home`] telling `progress` each step ([`plan_with_progress`]).
///
/// # Errors
/// Fails when the index cannot be read.
pub fn plan_into_home_progress(
    index: &Index,
    dest: &Path,
    folder: &Path,
    home: Option<&Path>,
    progress: &mut dyn FnMut(PlanProgress),
) -> Result<Plan, OrganizeError> {
    // refused before anything is planned or written: a source under the destination is judged only from its intake
    if let Err(why) = crate::release::source_allowed(folder, dest) {
        return Ok(Plan {
            generated_at: crate::now_rfc3339(),
            dest: dest.to_string_lossy().into_owned(),
            refused: Some(why),
            items: Vec::new(),
            by_action: BTreeMap::new(),
            by_class: BTreeMap::new(),
            nested: Vec::new(),
            possible_forks: Vec::new(),
        });
    }
    let mut opts = PlanOptions::default();
    if let Some(owner) = index.setting(index::SETTING_OWNER_WITHOUT_ORIGIN)? {
        opts.owner = owner;
    }
    // a home per organization at the destination itself: none of them is read from the index
    opts.homes = index
        .homes()?
        .into_iter()
        .map(|(org, _)| (org, dest.to_path_buf()))
        .collect();
    if opts.homes.is_empty() {
        opts.homes.push((opts.owner.clone(), dest.to_path_buf()));
    }
    opts.only = Some(folder.to_path_buf());
    opts.home = home.map(Path::to_path_buf);
    Ok(crate::scoped(
        &plan_with_progress(index, dest, &opts, progress)?,
        folder,
    ))
}

/// The rows of the projects with a repository under `folder`: those rows, every row that shares an origin or a root
/// commit with one already kept (repeated until nothing is added, so a copy without origin that joins a project by
/// its root commit comes too), and the repositories the kept ones are nested in.
fn related(rows: Vec<RepositoryRow>, folder: &Path) -> Vec<RepositoryRow> {
    let folder = folder.to_string_lossy();
    let key = |r: &RepositoryRow| {
        r.origin
            .as_deref()
            .and_then(normalize_origin)
            .map(|o| o.key)
    };
    let mut keep: Vec<bool> = rows
        .iter()
        .map(|r| crate::release::under(&r.root, &folder))
        .collect();
    loop {
        let keys: HashSet<String> = rows
            .iter()
            .zip(&keep)
            .filter(|(_, k)| **k)
            .filter_map(|(r, _)| key(r))
            .collect();
        let roots: HashSet<&str> = rows
            .iter()
            .zip(&keep)
            .filter(|(_, k)| **k)
            .filter_map(|(r, _)| r.root_commit.as_deref())
            .collect();
        let parents: HashSet<i64> = rows
            .iter()
            .zip(&keep)
            .filter(|(_, k)| **k)
            .filter_map(|(r, _)| r.nested_in)
            .collect();
        let mut added = false;
        for (i, r) in rows.iter().enumerate() {
            if !keep[i]
                && (key(r).is_some_and(|k| keys.contains(&k))
                    || r.root_commit.as_deref().is_some_and(|c| roots.contains(c))
                    || parents.contains(&r.id))
            {
                keep[i] = true;
                added = true;
            }
        }
        if !added {
            break;
        }
    }
    rows.into_iter()
        .zip(keep)
        .filter_map(|(r, k)| k.then_some(r))
        .collect()
}

/// A step of [`plan_with_progress`], handed to its callback before the step runs (BUG-113 a: the plan said nothing
/// until it returned).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanProgress {
    /// Checking that this many indexed folders are still on disk and still hold a Git tree.
    Checking(usize),
    /// Reading the histories of the repositories that have one.
    ReadingHistories,
    /// Planning this many projects.
    Planning(usize),
    /// `(planned, total)`: one more project is planned.
    Planned(usize, usize),
}

/// [`plan`] with options. Decides from the index; reads the disk only for the two things in the module doc.
///
/// # Errors
/// Fails when the index cannot be read.
pub fn plan_with(index: &Index, dest: &Path, opts: &PlanOptions) -> Result<Plan, OrganizeError> {
    plan_with_progress(index, dest, opts, &mut |_| {})
}

/// [`plan_with`] telling `progress` each stage before it runs and, per project, how many are planned of the total.
/// The callback is a parameter, not a field of [`PlanOptions`], which is `Clone` and rebuilt inside.
///
/// # Errors
/// Fails when the index cannot be read.
pub fn plan_with_progress(
    index: &Index,
    dest: &Path,
    opts: &PlanOptions,
    progress: &mut dyn FnMut(PlanProgress),
) -> Result<Plan, OrganizeError> {
    // A folder that is no longer on disk (moved or removed since it was indexed) is not a source: nothing can be read
    // from it. Operator, 2026-11-13: D:\Github and Downloads\mirror were moved under D:\repos\_origen and indexed there.
    // BUG-9: nor is a folder that no longer holds a Git tree (its contents were moved away after the scan): reading it
    // would fail with «is not a git repository».
    let indexed = index.repositories()?;
    progress(PlanProgress::Checking(indexed.len()));
    let rows: Vec<_> = indexed
        .into_iter()
        .filter(|r| Path::new(&r.root).exists() && crate::place::holds_git_tree(Path::new(&r.root)))
        .collect();
    let loaded;
    let opts = if opts.homes.is_empty() {
        loaded = PlanOptions {
            owner: opts.owner.clone(),
            homes: index
                .homes()?
                .into_iter()
                .map(|(o, r)| (o, PathBuf::from(r)))
                .collect(),
            only: opts.only.clone(),
            home: opts.home.clone(),
        };
        &loaded
    } else {
        opts
    };
    let mut plan = Plan {
        generated_at: now_rfc3339(),
        dest: dest.to_string_lossy().into_owned(),
        refused: None,
        items: Vec::new(),
        by_action: BTreeMap::new(),
        by_class: BTreeMap::new(),
        nested: Vec::new(),
        possible_forks: Vec::new(),
    };
    // R-12: never plan a destination inside a repository Sounding reads.
    // The projects home is the one exception: a repository at its root (the documents repository) does not make the
    // home a refused destination; a row whose root is exactly the home is skipped, and only when dest is the home.
    let same = |a: &Path, b: &Path| {
        is_inside(a, &b.to_string_lossy()) && is_inside(b, &a.to_string_lossy())
    };
    let dest_is_home = opts.home.as_deref().is_some_and(|h| same(dest, h));
    let is_home_root = |root: &str| {
        dest_is_home
            && opts
                .home
                .as_deref()
                .is_some_and(|h| same(Path::new(root), h))
    };
    if let Some(row) = rows
        .iter()
        .find(|r| is_inside(dest, &r.root) && !is_home_root(&r.root))
    {
        plan.refused = Some(format!(
            "el destino está dentro del repositorio indexado {}",
            row.root
        ));
        return Ok(plan);
    }
    // A folder indexed before it broke keeps its row, and its own item already brings it: it is not planned twice.
    let with_row: HashSet<String> = rows.iter().map(|r| norm(&r.root)).collect();
    let rows = match &opts.only {
        Some(folder) => related(rows, folder),
        None => rows,
    };

    let mut items = Vec::new();
    let mut eligible = Vec::new();
    let mut unborn = Vec::new();
    for row in rows {
        if row.linked_worktree == Some(true) {
            items.push(left_out(
                &row.root,
                Class::LinkedWorktree,
                "worktree enlazado: sus ramas viven en el repositorio principal",
            ));
        } else if is_reftable_source(&row) {
            // never canonical and never a source of refs: one such copy would make its whole project fail to apply
            items.push(left_out(&row.root, Class::Unknown, REFTABLE_SOURCE));
        } else if row.head.is_none() && row.commits == 0 {
            unborn.push(row);
        } else {
            eligible.push(row);
        }
    }

    let mut namer = Namer::default();
    progress(PlanProgress::ReadingHistories);
    let report = group_min(&eligible, plan.generated_at.clone(), 1, |row| {
        history_of(index, row)
    })?;
    let by_root: HashMap<&str, &RepositoryRow> =
        eligible.iter().map(|r| (r.root.as_str(), r)).collect();

    let mut candidates: Vec<Candidate<'_>> = Vec::new();
    for p in &report.projects {
        if let Some(canonical) = by_root.get(p.canonical.as_str()) {
            candidates.push(Candidate {
                key: p.key.clone(),
                org: p.org.clone(),
                repo: p.repo.clone(),
                canonical,
                copies: p.copies.clone(),
                note: None,
            });
        }
    }
    for u in &report.unclassified {
        if let Some(row) = by_root.get(u.root.as_str()) {
            candidates.push(Candidate {
                key: format!("ruta:{}", row.root),
                org: row
                    .origin
                    .as_deref()
                    .and_then(normalize_origin)
                    .map(|o| o.org),
                repo: folder_name(&row.root).to_owned(),
                canonical: row,
                copies: Vec::new(),
                note: Some(format!("sin agrupar: {}", u.reason)),
            });
        }
    }
    candidates.sort_by(|a, b| a.key.cmp(&b.key));
    let total = candidates.len().saturating_add(unborn.len());
    progress(PlanProgress::Planning(total));
    if total == 0 {
        // Nothing to plan still ends with the final count, «0 de 0».
        progress(PlanProgress::Planned(0, 0));
    }
    let mut planned = 0usize;
    for c in &candidates {
        items.push(project_item(index, c, dest, opts, &mut namer));
        planned = planned.saturating_add(1);
        progress(PlanProgress::Planned(planned, total));
    }

    let mut unborn_sorted = unborn;
    unborn_sorted.sort_by(|a, b| a.root.cmp(&b.root));
    for row in &unborn_sorted {
        let org = row
            .origin
            .as_deref()
            .and_then(normalize_origin)
            .map(|o| o.org);
        let origin = row.origin.as_deref().map(without_credentials);
        let mut item = no_history_item(index, &row.root, org, origin, dest, opts, &mut namer);
        later_work(index, dest, row, &mut item);
        items.push(item);
        planned = planned.saturating_add(1);
        progress(PlanProgress::Planned(planned, total));
    }

    for u in index
        .unreadable()?
        .into_iter()
        .filter(|u| Path::new(&u.root).exists())
    {
        items.push(match u.state {
            UnreadableState::Empty | UnreadableState::BrokenLock => {
                if has_files(Path::new(&u.root)) {
                    no_history_item(index, &u.root, None, None, dest, opts, &mut namer)
                } else {
                    left_out(
                        &u.root,
                        Class::Nothing,
                        "ni historia ni archivos fuera de las carpetas omitidas",
                    )
                }
            }
            UnreadableState::PartialRecoverable => {
                recoverable_item(index, &u.root, &u.detail, u.objects, dest, opts, &mut namer)
            }
            // A folder already in the destination, or in the place of an organization of the person, is never copied to a
            // second place there: it is named and left as it is.
            UnreadableState::BrokenRefs => match whole_refs(Path::new(&u.root))
                .filter(|_| !with_row.contains(&norm(&u.root)))
                .filter(|_| !in_a_home(&u.root, dest, opts))
            {
                Some(whole) => broken_source_item(index, &u, &whole, dest, opts, &mut namer),
                None => {
                    let mut item = left_out(
                        &u.root,
                        Class::Recoverable,
                        &format!(
                            "recuperable, esta clase (refs rotas) aún no se recupera ({} objetos): {}",
                            u.objects, u.detail
                        ),
                    );
                    item.action = Action::Recoverable;
                    item.org = Some(opts.owner.clone());
                    item.repo = Some(folder_name(&u.root).to_owned());
                    item
                }
            },
            UnreadableState::BrokenGitfile => left_out(&u.root, Class::BrokenGitfile, &u.detail),
            _ => left_out(
                &u.root,
                Class::Unknown,
                &format!("estado desconocido: {}", u.detail),
            ),
        });
    }

    // BUG-111, BUG-112: a target that would be created below a link out of its root, or inside another Git tree, is a
    // conflict: nothing is written for it.
    for item in &mut items {
        let creates = item.action == Action::Create
            || (item.action == Action::Recoverable && item.target.is_some());
        let Some(target) = item.target.as_deref().filter(|_| creates) else {
            continue;
        };
        let org = item.org.clone().unwrap_or_default();
        let root = opts.root_for(dest, &org);
        if let Some(reason) = crate::place::refusal(root, Path::new(target), true) {
            *item = conflict(item.clone(), reason);
        }
    }

    items.sort_by(|a, b| {
        let ka = a.target.as_deref().unwrap_or(&a.source).to_lowercase();
        let kb = b.target.as_deref().unwrap_or(&b.source).to_lowercase();
        ka.cmp(&kb).then_with(|| a.source.cmp(&b.source))
    });
    for item in &items {
        *plan
            .by_action
            .entry(item.action.as_str().to_owned())
            .or_default() += 1;
        *plan
            .by_class
            .entry(item.class.as_str().to_owned())
            .or_default() += 1;
    }
    plan.items = items;
    plan.nested = report.nested;
    plan.possible_forks = report.possible_forks;
    Ok(plan)
}

struct Candidate<'a> {
    key: String,
    org: Option<String>,
    repo: String,
    canonical: &'a RepositoryRow,
    copies: Vec<Copy>,
    note: Option<String>,
}

/// Target paths already given to a project of this plan, compared without regard to case (Windows).
#[derive(Default)]
struct Namer {
    claimed: HashSet<String>,
}

impl Namer {
    /// The first of `base`, `base-2`, `base-3`… that no other project of this plan took and, when `same_project`
    /// is given, that is free on disk or holds the same project (R-11).
    fn pick(&mut self, base: &Path, same_project: impl Fn(&Path) -> bool) -> PathBuf {
        let name = base
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let parent = base.parent().map(Path::to_path_buf).unwrap_or_default();
        let mut n = 1;
        loop {
            let candidate = if n == 1 {
                base.to_path_buf()
            } else {
                parent.join(format!("{name}-{n}"))
            };
            let lowered = candidate.to_string_lossy().to_lowercase();
            if !self.claimed.contains(&lowered) && (!candidate.exists() || same_project(&candidate))
            {
                self.claimed.insert(lowered);
                return candidate;
            }
            n += 1;
        }
    }
}

fn left_out(root: &str, class: Class, reason: &str) -> Item {
    Item {
        key: root.to_owned(),
        org: None,
        repo: None,
        target: None,
        action: Action::Skip,
        class,
        source: root.to_owned(),
        origin: None,
        head_ref: None,
        mirrored_branches: 0,
        branches: Vec::new(),
        copies: Vec::new(),
        notes: Vec::new(),
        unbringable: Vec::new(),
        reason: reason.to_owned(),
    }
}

fn conflict(mut item: Item, reason: String) -> Item {
    item.action = Action::Conflict;
    item.target = None;
    item.reason = reason;
    item
}

/// A name that is one folder name and cannot climb out of the destination.
fn safe_component(s: &str) -> bool {
    !s.is_empty()
        && s != "."
        && s != ".."
        && !s.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
        && !s.ends_with(['.', ' '])
}

use crate::group::folder_name;

fn norm(p: &str) -> String {
    p.replace('\\', "/").trim_end_matches('/').to_lowercase()
}

/// `path` is `root` or below it.
pub(crate) fn is_inside(path: &Path, root: &str) -> bool {
    let path = norm(&path.to_string_lossy());
    let root = norm(root);
    path == root
        || path
            .strip_prefix(&root)
            .is_some_and(|rest| rest.starts_with('/'))
}

/// Files below `root` that an import would take: not inside `.git` or the skipped folders.
fn has_files(root: &Path) -> bool {
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(ft) = entry.file_type() else { continue };
            let name = entry.file_name();
            // a `.git` file is not content: apply never imports it, so it must not make a folder count as code
            if git::is_git_entry(&name) {
                continue;
            }
            if ft.is_file() {
                return true;
            }
            if ft.is_dir() && !ft.is_symlink() && !git::is_skipped(&name) {
                stack.push(entry.path());
            }
        }
    }
    false
}

/// The detail apply's `wip` step ends with when the copy's uncommitted work equals its HEAD (BUG-12).
pub(crate) const WIP_WITHOUT_CHANGES: &str = "sin cambios reales sobre HEAD";

/// What apply's `refs` step adds to its detail before the source refs it left out for their incomplete history,
/// comma-separated.
pub(crate) const REFS_WITHOUT_HISTORY: &str = "sin historia completa en la fuente: ";

/// The adds of one source (`row`) without those an apply already found it could not write after the source's last
/// scan: a `wip` without real changes is dropped with a note (it holds nothing); a branch whose history the source
/// lacks goes to `unbringable`. Every later apply would otherwise do the same step again and write nothing.
fn settled(
    journal: &[index::JournalRow],
    adds: Vec<BranchAdd>,
    row: &RepositoryRow,
    unbringable: &mut Vec<BranchAdd>,
    notes: &mut Vec<String>,
) -> Vec<BranchAdd> {
    let scanned = crate::rfc3339_utc(row.scanned_at);
    let done = |step: String| {
        journal.iter().find(|r| {
            r.step == step
                && r.status == "done"
                && r.finished_at.as_deref().is_some_and(|f| *f >= *scanned)
        })
    };
    let wip_empty = done(format!("wip:{}", row.root))
        .is_some_and(|r| r.detail.starts_with(WIP_WITHOUT_CHANGES));
    let without_history: Vec<String> = done(format!("refs:{}", row.root))
        .and_then(|r| {
            r.detail
                .split_once(REFS_WITHOUT_HISTORY)
                .map(|(_, list)| list.to_owned())
        })
        .map(|list| list.split(',').map(str::to_owned).collect())
        .unwrap_or_default();
    let mut kept = Vec::new();
    for add in adds {
        if add.kind == AddKind::Wip && wip_empty {
            notes.push(format!(
                "cambios sin commit de {}: el apply anterior no encontró cambios reales sobre HEAD",
                row.root
            ));
        } else if add
            .source_ref
            .as_ref()
            .is_some_and(|r| without_history.iter().any(|w| w == r))
        {
            unbringable.push(add);
        } else {
            kept.push(add);
        }
    }
    for add in unbringable
        .iter()
        .filter(|a| same_root(&a.source, &row.root))
    {
        notes.push(format!(
            "{} de {}: la copia no tiene toda su historia; no se pide hasta reescanearla",
            add.source_ref.as_deref().unwrap_or(&add.name),
            row.root
        ));
    }
    kept
}

fn same_root(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// The text apply's mirror step fails with when no branch or tag of the source has its whole history there.
pub(crate) const NO_COMPLETE_HISTORY: &str =
    "tiene la historia completa en la fuente; no se crea el repositorio";

/// Whether an apply to `dest` refused to create `key` because no branch of its source has a complete history, after
/// the source was last scanned (`scanned_at`, Unix seconds).
fn refused_for_incomplete_history(index: &Index, dest: &Path, key: &str, scanned_at: i64) -> bool {
    let scanned = crate::rfc3339_utc(scanned_at);
    index
        .journal(&dest.to_string_lossy(), Some(key))
        .unwrap_or_default()
        .iter()
        .any(|r| {
            r.step == "mirror"
                && r.status == "failed"
                && r.error
                    .as_deref()
                    .is_some_and(|e| e.contains(NO_COMPLETE_HISTORY))
                && r.finished_at.as_deref().is_some_and(|f| *f >= *scanned)
        })
}

/// A create of this project began in an earlier apply and did not reach its last step: the target that is there is
/// ours and half made, so the plan resumes it as a `crear` (apply skips the steps that are done) instead of calling it
/// an existing destination.
fn unfinished_create(index: &Index, dest: &Path, key: &str) -> bool {
    let rows = index
        .journal(&dest.to_string_lossy(), Some(key))
        .unwrap_or_default();
    rows.iter().any(|r| r.step == "init")
        && !rows
            .iter()
            .any(|r| r.step == "complete" && r.status == "done")
}

fn is_empty_dir(path: &Path) -> bool {
    path.is_dir() && fs::read_dir(path).is_ok_and(|mut d| d.next().is_none())
}

/// A repository that already sits at a target: its refs, for comparing with what a source holds.
struct DestRepo {
    backend: Backend,
    /// Local branch tips.
    tips: Vec<Oid>,
    /// `refs/heads/<name>` → tip, by the name after `refs/heads/`.
    heads: HashMap<String, Oid>,
    /// Every ref name.
    refs: HashSet<String>,
    /// Every commit reachable from a local branch, walked once on first use (BUG-1: one walk per target instead of a
    /// graph search per source branch and target tip).
    reachable: std::cell::OnceCell<HashSet<Oid>>,
    /// The commits the tags point at (libgit2 only).
    tag_tips: Vec<Oid>,
    /// Every commit reachable from a tag (of a reftable target, from any reference), walked once on first use.
    tagged: std::cell::OnceCell<HashSet<Oid>>,
}

/// How the target's refs and objects are read: libgit2, or the `github` crate for a repository libgit2 cannot open
/// because it stores its refs as reftable (`crate::reftable`).
enum Backend {
    Libgit(Repository),
    Reftable(Box<github::git::repository::Repository>),
}

impl DestRepo {
    /// libgit2 first; when it fails and the crate opens the target as a reftable repository, the crate. Every other
    /// failure is libgit2's own, unchanged.
    fn open(path: &Path) -> Result<Self, String> {
        match git::open_repository(path) {
            Ok(repo) => Self::from_libgit(repo),
            Err(e) => match reftable::open(path) {
                Some(repo) => Self::from_reftable(repo),
                None => Err(format!("{e:#}")),
            },
        }
    }

    fn from_reftable(repo: github::git::repository::Repository) -> Result<Self, String> {
        let (list, names) = reftable::refs(&repo)?;
        let tips = list.iter().map(|(_, o)| *o).collect();
        Ok(Self {
            backend: Backend::Reftable(Box::new(repo)),
            tips,
            heads: list.into_iter().collect(),
            refs: names.into_iter().collect(),
            reachable: std::cell::OnceCell::new(),
            tag_tips: Vec::new(),
            tagged: std::cell::OnceCell::new(),
        })
    }

    /// The target is the repository at `root` itself.
    fn is_at(&self, root: &str) -> bool {
        match &self.backend {
            Backend::Libgit(repo) => repo.workdir().is_some_and(|w| {
                // a junction gives one folder two spellings
                crate::release::same(&w.to_string_lossy(), root)
                    || fs::canonicalize(w)
                        .is_ok_and(|w| fs::canonicalize(root).is_ok_and(|r| r == w))
            }),
            Backend::Reftable(_) => false,
        }
    }

    /// The refs are reftable: libgit2 cannot write them, and uncommitted work is not brought in.
    fn is_reftable(&self) -> bool {
        matches!(self.backend, Backend::Reftable(_))
    }

    fn from_libgit(repo: Repository) -> Result<Self, String> {
        let mut tips = Vec::new();
        let mut heads = HashMap::new();
        let mut refs = HashSet::new();
        let mut tag_tips = Vec::new();
        {
            let all = repo
                .references()
                .map_err(|e| format!("no se pueden leer sus refs: {e}"))?;
            for r in all.flatten() {
                let Some(name) = r.name().map(str::to_owned) else {
                    continue;
                };
                refs.insert(name.clone());
                if name.starts_with("refs/tags/")
                    && let Ok(commit) = r.peel(ObjectType::Commit)
                {
                    tag_tips.push(commit.id());
                }
                if let Some(short) = name.strip_prefix("refs/heads/")
                    && let Ok(commit) = r.peel(ObjectType::Commit)
                {
                    tips.push(commit.id());
                    heads.insert(short.to_owned(), commit.id());
                }
            }
        }
        Ok(Self {
            backend: Backend::Libgit(repo),
            tips,
            heads,
            refs,
            reachable: std::cell::OnceCell::new(),
            tag_tips,
            tagged: std::cell::OnceCell::new(),
        })
    }

    /// The tips of the branches `copia/<slug>/wip` and `copia/<slug>/wip-<n>`.
    fn wip_tips(&self, slug: &str) -> Vec<Oid> {
        let wip = format!("copia/{slug}/wip");
        self.heads
            .iter()
            .filter(|(name, _)| {
                name.strip_prefix(&wip).is_some_and(|rest| {
                    rest.is_empty()
                        || rest
                            .strip_prefix('-')
                            .is_some_and(|n| n.parse::<u64>().is_ok())
                })
            })
            .map(|(_, &tip)| tip)
            .collect()
    }

    /// The commit at `tip` carries `hash` as the fingerprint of the work it holds. A reftable target is never asked:
    /// uncommitted work is not brought into one.
    fn carries(&self, tip: Oid, hash: &str) -> bool {
        match &self.backend {
            Backend::Libgit(repo) => repo
                .find_commit(tip)
                .ok()
                .and_then(|c| c.message().and_then(dirty_hash_trailer).map(|h| h == hash))
                .unwrap_or(false),
            Backend::Reftable(_) => false,
        }
    }

    fn has_commit(&self, oid: Oid) -> bool {
        match &self.backend {
            Backend::Libgit(repo) => repo.find_commit(oid).is_ok(),
            Backend::Reftable(repo) => reftable::has_commit(repo, oid),
        }
    }

    /// The commit is in the history of a local branch.
    fn represented(&self, oid: Oid) -> bool {
        if !self.has_commit(oid) {
            return false;
        }
        match &self.backend {
            Backend::Libgit(repo) => self
                .reachable
                .get_or_init(|| reachable_from(repo, &self.tips))
                .contains(&oid),
            Backend::Reftable(repo) => self
                .tips
                .iter()
                .any(|&tip| reftable::reaches(repo, tip, oid)),
        }
    }

    /// The target keeps the commit: it is in the history of a local branch or of a tag (of a reftable target, of any
    /// reference).
    fn keeps(&self, oid: Oid) -> bool {
        self.represented(oid)
            || self
                .tagged
                .get_or_init(|| match &self.backend {
                    Backend::Libgit(repo) => reachable_from(repo, &self.tag_tips),
                    Backend::Reftable(repo) => reftable::reached(repo)
                        .map(|(commits, _)| commits)
                        .unwrap_or_default(),
                })
                .contains(&oid)
    }
}

/// Every commit reachable from `tips`, in one revwalk. A commit the walk cannot read ends the walk there; what was
/// reached so far is kept.
fn reachable_from(repo: &Repository, tips: &[Oid]) -> HashSet<Oid> {
    let mut seen = HashSet::new();
    let Ok(mut walk) = repo.revwalk() else {
        return seen;
    };
    for tip in tips {
        let _ = walk.push(*tip);
    }
    for oid in walk {
        match oid {
            Ok(o) => {
                seen.insert(o);
            }
            Err(_) => break,
        }
    }
    seen
}

fn parse_oid(oid: &str) -> Option<Oid> {
    Oid::from_str(oid).ok()
}

fn branch_tip(row_refs: &[domain::RefInfo], row: &RepositoryRow, name: &str) -> Option<String> {
    let full = format!("refs/heads/{name}");
    row_refs
        .iter()
        .find(|r| r.name == full)
        .and_then(|r| r.target.clone())
        .or_else(|| {
            (name == "HEAD" || row.head_ref.as_deref() == Some(full.as_str()))
                .then(|| row.head.clone())
                .flatten()
        })
}

/// Whether the history under the `HEAD` of the source stops without git's mark (BUG-188): `mirror` then leaves out
/// every branch that passes the cut. Only a truncated row can be cut, so the history of the others is not walked.
fn head_is_cut(row: &RepositoryRow) -> bool {
    row.commits_truncated
        && row.head.as_deref().and_then(parse_oid).is_some_and(|head| {
            git::open_repository(Path::new(&row.root))
                .is_ok_and(|repo| git::cut_points(&repo, &[head]).is_ok_and(|c| !c.is_empty()))
        })
}

/// Whether a branch of the repository at `root` (with `tags`, a tag too) reaches `oid`. When it cannot be known the
/// answer is no: one ref more loses nothing.
pub(crate) fn head_reached(root: &str, oid: Oid, tags: bool) -> bool {
    let Ok(repo) = git::open_repository(Path::new(root)) else {
        return false;
    };
    let Ok(refs) = repo.references() else {
        return false;
    };
    let Ok(mut walk) = repo.revwalk() else {
        return false;
    };
    for r in refs.flatten() {
        let counts = r
            .name()
            .is_some_and(|n| n.starts_with("refs/heads/") || (tags && n.starts_with("refs/tags/")));
        if counts && let Ok(commit) = r.peel(ObjectType::Commit) {
            let _ = walk.push(commit.id());
        }
    }
    walk.map_while(Result::ok).any(|o| o == oid)
}

/// Every branch name the target has or this plan writes, and those of `mirrored` (the branches a new target gets from
/// the canonical copy). In lower case: a files-backed ref is a path on Windows.
fn taken_names(
    adds: &[BranchAdd],
    dest: Option<&DestRepo>,
    mirrored: &[domain::RefInfo],
) -> Vec<String> {
    adds.iter()
        .flat_map(|a| std::iter::once(a.name.as_str()).chain(a.fallback.as_deref()))
        .chain(
            dest.into_iter()
                .flat_map(|d| d.refs.iter().filter_map(|r| r.strip_prefix("refs/heads/"))),
        )
        .chain(
            mirrored
                .iter()
                .filter_map(|r| r.name.strip_prefix("refs/heads/")),
        )
        .map(str::to_lowercase)
        .collect()
}

/// The first of `base`, `base-1`, `base-2`… that no name of `taken` holds, equal or as a folder of it.
fn free_name(base: &str, taken: &[String]) -> Option<String> {
    let collides = |n: &str| {
        let n = n.to_lowercase();
        taken
            .iter()
            .any(|t| *t == n || t.starts_with(&format!("{n}/")) || n.starts_with(&format!("{t}/")))
    };
    (0..=1000)
        .map(|i| match i {
            0 => base.to_owned(),
            i => format!("{base}-{i}"),
        })
        .find(|n| !collides(n))
}

/// Adds the stashes of the source `row` the target lacks, each as `copia/<slug>/stash-<n>` (R-15), for the canonical
/// copy as for the others. A stash list shifts when one is dropped, so a name held by another commit gives the next
/// free one. A repository already in its place keeps its stashes where they are (R-18a).
fn stash_adds(
    index: &Index,
    slug: &str,
    row: &RepositoryRow,
    dest: Option<&DestRepo>,
    mirrored: &[domain::RefInfo],
    adds: &mut Vec<BranchAdd>,
) {
    if !row.stash_count.is_some_and(|n| n > 0) || dest.is_some_and(|d| d.is_at(&row.root)) {
        return;
    }
    for stash in index.stashes(row.id).unwrap_or_default() {
        // held only when a branch reaches it: an object no reference names is cleaned up by git
        if dest.is_some_and(|d| parse_oid(&stash.oid).is_some_and(|o| d.represented(o))) {
            continue;
        }
        let base = format!("copia/{slug}/stash-{}", stash.index);
        let Some(name) = free_name(&base, &taken_names(adds, dest, mirrored)) else {
            continue;
        };
        adds.push(BranchAdd {
            name,
            kind: AddKind::Stash,
            fallback: None,
            source: row.root.clone(),
            source_ref: None,
            oid: Some(stash.oid),
            dirty_hash: None,
        });
    }
}

/// The commit only the detached `HEAD` of the source `row` holds, as the first free of `copia/<slug>/head`,
/// `head-1`… (R-15a, BUG-192). `canonical`: a new target mirrors this source, its branches and tags; of any other
/// copy only the branches come.
fn head_add(
    slug: &str,
    row: &RepositoryRow,
    row_refs: &[domain::RefInfo],
    dest: Option<&DestRepo>,
    canonical: bool,
    adds: &[BranchAdd],
) -> Option<BranchAdd> {
    if row.head_ref.is_some() {
        return None;
    }
    let head = row.head.as_ref()?;
    let oid = parse_oid(head)?;
    match dest {
        // R-18a: a repository already in its place keeps its HEAD where the person left it
        Some(d) if d.is_at(&row.root) || d.represented(oid) => return None,
        None if head_reached(&row.root, oid, canonical) => return None,
        _ => {}
    }
    let mirrored = if canonical && dest.is_none() {
        row_refs
    } else {
        &[]
    };
    let name = free_name(
        &format!("copia/{slug}/head"),
        &taken_names(adds, dest, mirrored),
    )?;
    Some(BranchAdd {
        name,
        kind: AddKind::Head,
        fallback: None,
        source: row.root.clone(),
        source_ref: Some("HEAD".to_owned()),
        oid: Some(head.clone()),
        dirty_hash: None,
    })
}

/// The commits only a tag of the source `row` brings to an existing target (BUG-194), each as the branch
/// `copia/<slug>/tag/<tag>` (or the first free `-<n>`): a tag whose commit the target does not keep and that no
/// branch, stash or detached `HEAD` already in `adds` (those of this source) brings. No tag is written in the target.
fn tag_adds(
    slug: &str,
    row: &RepositoryRow,
    row_refs: &[domain::RefInfo],
    dest: &DestRepo,
    adds: &mut Vec<BranchAdd>,
    notes: &mut Vec<String>,
) {
    // a repository already in its place keeps its tags where they are
    if dest.is_at(&row.root) {
        return;
    }
    let mut lacking = Vec::new();
    for r in row_refs.iter().filter(|r| r.kind == RefKind::Tag) {
        let tag = r.name.strip_prefix("refs/tags/").unwrap_or(&r.name);
        match r.target.as_deref().and_then(parse_oid) {
            None => notes.push(format!(
                "{}: la etiqueta {tag} no apunta a un commit que se pueda leer: no se trae",
                row.root
            )),
            Some(oid) if !dest.keeps(oid) => lacking.push((r, tag, oid)),
            Some(_) => {}
        }
    }
    if lacking.is_empty() {
        return;
    }
    let brought = git::open_repository(Path::new(&row.root))
        .map(|repo| {
            let tips: Vec<Oid> = adds
                .iter()
                .filter_map(|a| a.oid.as_deref().and_then(parse_oid))
                .collect();
            reachable_from(&repo, &tips)
        })
        .unwrap_or_default();
    for (r, tag, oid) in lacking {
        if brought.contains(&oid) {
            continue;
        }
        let base = format!("copia/{slug}/tag/{tag}");
        let Some(name) = free_name(&base, &taken_names(adds, Some(dest), &[])) else {
            notes.push(format!(
                "{}: la etiqueta {tag} no se trae: no hay un nombre de rama libre para {base}",
                row.root
            ));
            continue;
        };
        adds.push(BranchAdd {
            name,
            kind: AddKind::Branch,
            fallback: None,
            source: row.root.clone(),
            source_ref: Some(r.name.clone()),
            oid: r.target.clone(),
            dirty_hash: None,
        });
    }
}

/// The refs a copy would add to an existing target: its branches with commits of their own, its stashes, a commit
/// only its detached `HEAD` or a tag holds and its uncommitted work, minus what the target already has.
fn copy_adds(
    index: &Index,
    copy: &Copy,
    row: &RepositoryRow,
    dest: Option<&DestRepo>,
    own: bool,
    notes: &mut Vec<String>,
) -> Vec<BranchAdd> {
    let mut adds = Vec::new();
    let ref_exists =
        |name: &str| dest.is_some_and(|d| d.refs.contains(&format!("refs/heads/{name}")));
    // read once per copy, not once per branch (BUG-1)
    let row_refs = index.refs(row.id).unwrap_or_default();
    for branch in &copy.branches {
        // grouping names a detached HEAD `HEAD` among a copy's tips; there is no such branch, `head_add` brings it
        if branch.name == "HEAD"
            && row.head_ref.is_none()
            && !row_refs.iter().any(|r| r.name == "refs/heads/HEAD")
        {
            continue;
        }
        let Some(oid) = branch_tip(&row_refs, row, &branch.name) else {
            notes.push(format!(
                "{}: la rama {} no tiene commit indexado: no se trae",
                copy.root, branch.name
            ));
            continue;
        };
        // BUG-94: a branch that is already one of Sounding's own (`copia/…`) keeps its name, so a round never adds
        // another `copia/<slug>/` level. It is skipped when the target has its commit, and takes a free `-<n>` when
        // its name is held by another history.
        if branch.name.starts_with("copia/") {
            if dest.is_some_and(|d| parse_oid(&oid).is_some_and(|o| d.represented(o))) {
                continue;
            }
            let taken = |n: &str| {
                ref_exists(n)
                    || adds.iter().any(|a: &BranchAdd| {
                        a.name == n
                            || a.name.starts_with(&format!("{n}/"))
                            || n.starts_with(&format!("{}/", a.name))
                    })
                    || dest.is_some_and(|d| {
                        d.refs
                            .iter()
                            .filter_map(|r| r.strip_prefix("refs/heads/"))
                            .any(|r| {
                                r.starts_with(&format!("{n}/")) || n.starts_with(&format!("{r}/"))
                            })
                    })
            };
            let name = if taken(&branch.name) {
                let Some(free) = (1..=1000)
                    .map(|k| format!("{}-{k}", branch.name))
                    .find(|n| !taken(n))
                else {
                    continue;
                };
                free
            } else {
                branch.name.clone()
            };
            adds.push(BranchAdd {
                name,
                kind: AddKind::Branch,
                fallback: None,
                source: copy.root.clone(),
                source_ref: Some(format!("refs/heads/{}", branch.name)),
                oid: Some(oid),
                dirty_hash: None,
            });
            continue;
        }
        let name = format!("copia/{}/{}", copy.slug, branch.name);
        // One of the person's own organizations: a branch the target already has moves forward when it can.
        if own
            && let Some(d) = dest
            && d.heads.contains_key(&branch.name)
            && !parse_oid(&oid).is_some_and(|o| d.represented(o))
            && !ref_exists(&name)
        {
            adds.push(BranchAdd {
                name: branch.name.clone(),
                kind: AddKind::Advance,
                fallback: Some(name),
                source: copy.root.clone(),
                source_ref: Some(format!("refs/heads/{}", branch.name)),
                oid: Some(oid),
                dirty_hash: None,
            });
            continue;
        }
        if let Some(d) = dest
            && (parse_oid(&oid).is_some_and(|o| d.represented(o)) || ref_exists(&name))
        {
            if ref_exists(&name) && d.heads.get(&name).map(ToString::to_string) != Some(oid) {
                notes.push(format!("{name} ya existe con otro destino: no se toca"));
            }
            continue;
        }
        adds.push(BranchAdd {
            name,
            kind: AddKind::Branch,
            fallback: None,
            source: copy.root.clone(),
            source_ref: Some(format!("refs/heads/{}", branch.name)),
            oid: Some(oid),
            dirty_hash: None,
        });
    }
    stash_adds(index, &copy.slug, row, dest, &[], &mut adds);
    if let Some(h) = head_add(&copy.slug, row, &row_refs, dest, false, &adds) {
        adds.push(h);
    }
    if let Some(d) = dest {
        tag_adds(&copy.slug, row, &row_refs, d, &mut adds, notes);
    }
    if let Some(w) = wip_add(&copy.slug, row, dest, &adds, notes) {
        adds.push(w);
    }
    adds
}

/// The uncommitted work of the source `row` as the first free of `copia/<slug>/wip`, `wip-1`…, when it has some and
/// no `wip` branch of this copy in the target carries its fingerprint (R-18). The canonical copy's work comes this way
/// too: a move deletes the source, so nothing of it may stay behind.
fn wip_add(
    slug: &str,
    row: &RepositoryRow,
    dest: Option<&DestRepo>,
    adds: &[BranchAdd],
    notes: &mut Vec<String>,
) -> Option<BranchAdd> {
    if !row.dirty_count.is_some_and(|n| n > 0) {
        return None;
    }
    // BUG-190: a repository already in its place holds its own work where the person left it
    if dest.is_some_and(|d| d.is_at(&row.root)) {
        return None;
    }
    if dest.is_some_and(DestRepo::is_reftable) {
        notes.push(format!(
            "{}: trabajo sin confirmar: no se trae a un destino reftable",
            row.root
        ));
        return None;
    }
    if let Some(d) = dest {
        let tips = d.wip_tips(slug);
        match &row.dirty_hash {
            Some(hash) if tips.iter().any(|&tip| d.carries(tip, hash)) => return None,
            None if !tips.is_empty() => {
                notes.push(format!(
                    "{}: trabajo sin confirmar: ya hay una rama wip y no se pudo comparar con él: no se trae",
                    row.root
                ));
                return None;
            }
            _ => {}
        }
    }
    // `wip` cannot sit beside a branch `wip/...` of the same copy (git keeps refs as paths: journal
    // 2026-11-13, auditor and api-fixes), so the first free of `wip`, `wip-1`, `wip-2`… is used
    // every name this plan may write: an add's own name and its fallback, which apply writes when the name cannot
    // move forward (BUG-19: `copia/<slug>/wip/<branch>` written as a fallback left no room for `copia/<slug>/wip`)
    let planned: Vec<&str> = adds
        .iter()
        .flat_map(|a| std::iter::once(a.name.as_str()).chain(a.fallback.as_deref()))
        .collect();
    let existing: Vec<&str> = planned
        .iter()
        .copied()
        .chain(
            dest.into_iter()
                .flat_map(|d| d.refs.iter().filter_map(|r| r.strip_prefix("refs/heads/"))),
        )
        .collect();
    // taken: a name the target has (an older work stays where it is) or one this plan writes, equal or as a folder
    let collides = |n: &str| {
        existing
            .iter()
            .any(|r| *r == n || r.starts_with(&format!("{n}/")) || n.starts_with(&format!("{r}/")))
    };
    let name = (0..)
        .map(|i| match i {
            0 => format!("copia/{slug}/wip"),
            i => format!("copia/{slug}/wip-{i}"),
        })
        .find(|n| !collides(n))?;
    Some(BranchAdd {
        name,
        kind: AddKind::Wip,
        fallback: None,
        source: row.root.clone(),
        source_ref: None,
        oid: None,
        dirty_hash: row.dirty_hash.clone(),
    })
}

/// BUG-19: each source's `wip` name is chosen against its own adds only, so two sources of one item can plan names
/// git cannot hold together (`copia/<slug>/wip` beside `copia/<slug>/wip/<branch>`, seen on maildrop 2026-11-15:
/// `…/wip-1` and `…/wip/acer-projects-maildrop` written, then `…/wip` refused). Once every add of the item is known,
/// a `wip` (or a stash, or a detached `head`) whose name another add or a ref of the target takes, equal or as a folder of it,
/// moves to the next free `-<n>`.
fn distinct_wip_names(adds: &mut [BranchAdd], dest: Option<&DestRepo>) {
    let on_disk: Vec<String> = dest
        .into_iter()
        .flat_map(|d| d.refs.iter().filter_map(|r| r.strip_prefix("refs/heads/")))
        .map(str::to_owned)
        .collect();
    for i in 0..adds.len() {
        if !matches!(adds[i].kind, AddKind::Wip | AddKind::Head | AddKind::Stash) {
            continue;
        }
        let taken: Vec<String> = adds
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .flat_map(|(_, a)| std::iter::once(a.name.clone()).chain(a.fallback.clone()))
            .chain(on_disk.iter().cloned())
            .collect();
        let clash = |n: &str| {
            taken.iter().any(|t| {
                t == n || t.starts_with(&format!("{n}/")) || n.starts_with(&format!("{t}/"))
            })
        };
        if !clash(&adds[i].name) {
            continue;
        }
        let name = &adds[i].name;
        let base = match name.rsplit_once('-') {
            Some((stem, n))
                if (stem.ends_with("/wip") || stem.ends_with("/head"))
                    && n.chars().all(|c| c.is_ascii_digit()) =>
            {
                stem.to_owned()
            }
            _ => name.clone(),
        };
        if let Some(free) = (1..)
            .map(|k| format!("{base}-{k}"))
            .take(1000)
            .find(|n| !clash(n))
        {
            adds[i].name = free;
        }
    }
}

/// Branches of the canonical copy an existing target lacks: under their own name when the name is free, under
/// `copia/<slug>/` when the name is taken by another history.
fn canonical_adds(
    index: &Index,
    row: &RepositoryRow,
    dest: &DestRepo,
    own: bool,
    notes: &mut Vec<String>,
) -> Vec<BranchAdd> {
    let slug = slug(&row.root, None);
    let mut adds = Vec::new();
    for r in index.refs(row.id).unwrap_or_default() {
        if r.kind != RefKind::LocalBranch {
            continue;
        }
        let Some(short) = r.name.strip_prefix("refs/heads/") else {
            continue;
        };
        let Some(oid) = r.target.clone() else {
            continue;
        };
        if parse_oid(&oid).is_some_and(|o| dest.represented(o)) {
            continue;
        }
        let name = if dest.heads.contains_key(short) {
            format!("copia/{slug}/{short}")
        } else {
            short.to_owned()
        };
        if own
            && dest.heads.contains_key(short)
            && !dest.refs.contains(&format!("refs/heads/{name}"))
        {
            adds.push(BranchAdd {
                name: short.to_owned(),
                kind: AddKind::Advance,
                fallback: Some(name),
                source: row.root.clone(),
                source_ref: Some(r.name.clone()),
                oid: Some(oid),
                dirty_hash: None,
            });
            continue;
        }
        if dest.refs.contains(&format!("refs/heads/{name}")) {
            notes.push(format!("{name} ya existe con otro destino: no se toca"));
            continue;
        }
        adds.push(BranchAdd {
            name,
            kind: AddKind::Branch,
            fallback: None,
            source: row.root.clone(),
            source_ref: Some(r.name.clone()),
            oid: Some(oid),
            dirty_hash: None,
        });
    }
    adds
}

fn project_item(
    index: &Index,
    c: &Candidate<'_>,
    dest: &Path,
    opts: &PlanOptions,
    namer: &mut Namer,
) -> Item {
    let row = c.canonical;
    let org = c.org.clone().unwrap_or_else(|| opts.owner.clone());
    // The person's own organizations (a root of their own): their branches move forward instead of only gaining copies.
    let own = opts.root_for(dest, &org) != dest;
    let mut item = Item {
        key: c.key.clone(),
        org: Some(org.clone()),
        repo: Some(c.repo.clone()),
        target: None,
        action: Action::Create,
        class: Class::Normal,
        source: row.root.clone(),
        origin: row.origin.as_deref().map(without_credentials),
        head_ref: row.head_ref.clone(),
        mirrored_branches: index
            .refs(row.id)
            .map(|refs| {
                refs.iter()
                    .filter(|r| r.kind == RefKind::LocalBranch)
                    .count()
            })
            .unwrap_or(0),
        branches: Vec::new(),
        copies: c
            .copies
            .iter()
            .map(|k| CopyRef {
                root: k.root.clone(),
                slug: k.slug.clone(),
                verdict: k.verdict,
            })
            .collect(),
        notes: c.note.iter().cloned().collect(),
        unbringable: Vec::new(),
        reason: String::new(),
    };
    if !safe_component(&org) || !safe_component(&c.repo) {
        return conflict(
            item,
            format!("el nombre {org}/{} no es una carpeta segura", c.repo),
        );
    }
    // Without an origin two repositories of one folder name are not one project unless they share history.
    let root_commit = c.key.strip_prefix("root:").map(str::to_owned);
    let target = namer.pick(
        &opts.root_for(dest, &org).join(&org).join(&c.repo),
        |existing| match (
            &root_commit,
            c.key.starts_with("github:") || !c.key.contains(':'),
        ) {
            (Some(commit), _) => parse_oid(commit)
                .is_some_and(|o| DestRepo::open(existing).is_ok_and(|d| d.has_commit(o))),
            _ => true,
        },
    );
    item.target = Some(target.to_string_lossy().into_owned());

    let existing =
        if target.exists() && !is_empty_dir(&target) && !unfinished_create(index, dest, &c.key) {
            match DestRepo::open(&target) {
                Ok(d) => Some(d),
                Err(e) => {
                    return conflict(
                        item,
                        format!(
                            "el destino {} existe y no se puede leer: {e}",
                            target.display()
                        ),
                    );
                }
            }
        } else {
            None
        };

    let mut notes = Vec::new();
    let mut adds = Vec::new();
    let journal = index
        .journal(&dest.to_string_lossy(), Some(&c.key))
        .unwrap_or_default();
    let mut unbringable = Vec::new();
    let mut own_adds = match &existing {
        Some(d) => canonical_adds(index, row, d, own, &mut notes),
        None => Vec::new(),
    };
    // its stashes and a commit only its detached HEAD holds, into a new target as into an existing one (R-15, R-15a)
    let row_refs = index.refs(row.id).unwrap_or_default();
    let mirrored: &[domain::RefInfo] = if existing.is_none() { &row_refs } else { &[] };
    stash_adds(
        index,
        &slug(&row.root, None),
        row,
        existing.as_ref(),
        mirrored,
        &mut own_adds,
    );
    if let Some(h) = head_add(
        &slug(&row.root, None),
        row,
        &row_refs,
        existing.as_ref(),
        true,
        &own_adds,
    ) {
        own_adds.push(h);
    }
    if let Some(d) = &existing {
        let slug = slug(&row.root, None);
        tag_adds(&slug, row, &row_refs, d, &mut own_adds, &mut notes);
    }
    // the canonical copy's own uncommitted work comes too, into a new target as into an existing one
    if let Some(w) = wip_add(
        &slug(&row.root, None),
        row,
        existing.as_ref(),
        &own_adds,
        &mut notes,
    ) {
        own_adds.push(w);
    }
    adds.extend(settled(
        &journal,
        own_adds,
        row,
        &mut unbringable,
        &mut notes,
    ));
    for k in &c.copies {
        let Some(copy_row) = index
            .repositories()
            .ok()
            .and_then(|rows| rows.into_iter().find(|r| r.root == k.root))
        else {
            continue;
        };
        let copy = if k.verdict == Verdict::Redundant {
            // grouping does not look at tags: one may still hold a commit of its own
            let mut tags = Vec::new();
            if let Some(d) = &existing {
                let refs = index.refs(copy_row.id).unwrap_or_default();
                tag_adds(&k.slug, &copy_row, &refs, d, &mut tags, &mut notes);
            }
            if tags.is_empty() {
                notes.push(format!("copia redundante {}: no aporta nada", k.root));
            }
            tags
        } else {
            copy_adds(index, k, &copy_row, existing.as_ref(), own, &mut notes)
        };
        adds.extend(settled(
            &journal,
            copy,
            &copy_row,
            &mut unbringable,
            &mut notes,
        ));
    }
    item.unbringable = unbringable;
    item.notes.extend(notes);
    item.reason = match (&existing, adds.len()) {
        (None, 0) => format!(
            "repositorio nuevo desde {} con sus {} ramas",
            row.root, item.mirrored_branches
        ),
        (None, n) => format!(
            "repositorio nuevo desde {} con sus {} ramas y {n} refs de otras copias",
            row.root, item.mirrored_branches
        ),
        (Some(_), 0) => "el destino ya tiene todo lo que aportan las fuentes".to_owned(),
        (Some(_), n) => {
            format!("el destino existe: se añaden {n} refs que le faltan, sin tocar lo demás")
        }
    };
    if existing.is_none() && head_is_cut(row) {
        item.reason
            .push_str("; le falta parte de su historia: las ramas cortadas no se traen");
    }
    item.action = match (&existing, adds.is_empty()) {
        (None, _) => Action::Create,
        (Some(_), true) => Action::Present,
        (Some(_), false) => Action::AddBranches,
    };
    distinct_wip_names(&mut adds, existing.as_ref());
    item.branches = adds;
    // BUG-10: a create whose mirror found no branch with its whole history in the source, after the source's last
    // scan, would fail the same way on every apply. The project is named in its own class and left out until a scan
    // reads the source again; `liberar` keeps it `desconocido`, so nothing of it is proposed for deletion.
    if item.action == Action::Create
        && refused_for_incomplete_history(index, dest, &item.key, row.scanned_at)
    {
        item.action = Action::Skip;
        item.class = Class::IncompleteHistory;
        item.target = None;
        item.reason = format!(
            "ninguna rama de {} tiene la historia completa en la fuente (apply anterior); no se crea hasta reescanearla",
            row.root
        );
    }
    item
}

/// Whether `root` lies in the destination, or where an organization of the person keeps its repositories.
fn in_a_home(root: &str, dest: &Path, opts: &PlanOptions) -> bool {
    crate::release::under(root, &dest.to_string_lossy())
        || opts
            .homes
            .iter()
            .any(|(org, home)| crate::release::under(root, &home.join(org).to_string_lossy()))
}

/// What a source that a scan could not read still holds under `refs/heads` and `refs/tags` (BUG-180).
struct WholeRefs {
    /// Each branch and tag, with the commit it peels to when it can be read.
    refs: Vec<(String, Option<Oid>)>,
    /// Whether `HEAD` names a commit that can be read; when it does, what cannot be read is the history under it.
    head: bool,
    /// Branches that peel to a commit.
    branches: usize,
    /// `origin`, without credentials.
    origin: Option<String>,
}

/// `None` when nothing can be brought branch by branch: the source does not open, is a linked worktree (its refs are
/// the main repository's, so it is never a project of its own) or has no branch or tag that names a commit.
fn whole_refs(root: &Path) -> Option<WholeRefs> {
    let repo = git::open_repository(root).ok()?;
    if repo.is_worktree() {
        return None;
    }
    let mut refs = Vec::new();
    for r in repo.references().ok()?.flatten() {
        let Some(name) = r.name() else { continue };
        if name.starts_with("refs/heads/") || name.starts_with("refs/tags/") {
            let commit = r.peel(ObjectType::Commit).ok().map(|o| o.id());
            refs.push((name.to_owned(), commit));
        }
    }
    if refs.iter().all(|(_, c)| c.is_none()) {
        return None;
    }
    refs.sort_by(|a, b| a.0.cmp(&b.0));
    let branches = refs
        .iter()
        .filter(|(n, c)| n.starts_with("refs/heads/") && c.is_some())
        .count();
    let origin = repo
        .find_remote("origin")
        .ok()
        .and_then(|r| r.url().map(without_credentials));
    let head = repo.head().and_then(|h| h.peel_to_commit()).is_ok();
    Some(WholeRefs {
        head,
        refs,
        branches,
        origin,
    })
}

/// A source whose `HEAD` does not resolve but has branches or tags: apply brings them with the same `mirror` step as any
/// source, which takes them one at a time when history is missing.
fn broken_source_item(
    index: &Index,
    u: &UnreadableRow,
    whole: &WholeRefs,
    dest: &Path,
    opts: &PlanOptions,
    namer: &mut Namer,
) -> Item {
    let root = u.root.as_str();
    let org = opts.owner.clone();
    let repo = folder_name(root).to_owned();
    let mut item = left_out(root, Class::Recoverable, "");
    item.key = format!("ruta:{root}");
    item.org = Some(org.clone());
    item.repo = Some(repo.clone());
    item.action = Action::Create;
    item.mirrored_branches = whole.branches;
    if !safe_component(&org) || !safe_component(&repo) {
        return conflict(
            item,
            format!("el nombre {org}/{repo} no es una carpeta segura"),
        );
    }
    let key = item.key.clone();
    // Any one commit, never all of them: a branch with missing history is never brought, so asking for all would make
    // another `<name>-2` on every plan (BUG-10).
    let holds_any = |existing: &Path| {
        DestRepo::open(existing).is_ok_and(|d| {
            whole
                .refs
                .iter()
                .any(|(_, c)| c.is_some_and(|c| d.has_commit(c)))
        })
    };
    let target = namer.pick(
        &opts.root_for(dest, &org).join(&org).join(&repo),
        |existing| {
            unfinished_create(index, dest, &key) || is_empty_dir(existing) || holds_any(existing)
        },
    );
    item.target = Some(target.to_string_lossy().into_owned());
    let held = if target.exists() && !is_empty_dir(&target) && !unfinished_create(index, dest, &key)
    {
        DestRepo::open(&target).ok()
    } else {
        None
    };
    if let Some(d) = held {
        item.action = Action::Present;
        for (name, commit) in &whole.refs {
            if !commit.is_some_and(|c| d.has_commit(c)) {
                item.notes.push(format!("{name}: no está en el destino"));
            }
        }
        // Whether a ref is absent for its missing history or because it is newer is not known here: the count says it,
        // and `release` keeps the folder.
        item.reason = if item.notes.is_empty() {
            "el destino ya tiene las ramas y etiquetas de la fuente".to_owned()
        } else {
            format!(
                "el destino tiene parte de las ramas y etiquetas de la fuente; faltan {}, que no se traen",
                item.notes.len()
            )
        };
        return item;
    }
    item.reason = format!(
        "{}; se traen sus ramas y etiquetas completas",
        if whole.head {
            "le falta parte de su historia"
        } else {
            "HEAD no resuelve"
        }
    );
    item.notes
        .push(format!("el árbol de trabajo de {root} no se trae"));
    if let Some(url) = &whole.origin {
        item.notes.push(format!(
            "su origin {url} no se usa: el proyecto va a {org} sin origin"
        ));
    }
    if refused_for_incomplete_history(index, dest, &item.key, u.seen_at) {
        item.action = Action::Skip;
        item.class = Class::IncompleteHistory;
        item.target = None;
        item.reason = format!(
            "ninguna rama de {root} tiene la historia completa en la fuente (apply anterior); no se crea hasta reescanearla"
        );
    }
    item
}

/// A folder whose `.git` holds objects and no HEAD, refs or config. The objects are read through the `github` crate
/// (`crate::recover`); each tip whose whole history is present becomes a `recuperado/<oid>` branch, each other tip
/// is named in a note. Every object is copied by apply, so nothing found is lost.
fn recoverable_item(
    index: &Index,
    root: &str,
    detail: &str,
    objects: u64,
    dest: &Path,
    opts: &PlanOptions,
    namer: &mut Namer,
) -> Item {
    let mut item = left_out(root, Class::Recoverable, "");
    item.action = Action::Recoverable;
    // Owner and folder name are known before the objects are read, so `apply --only <owner>/<folder>` finds this
    // item even when it turns out to hold nothing to write.
    item.org = Some(opts.owner.clone());
    item.repo = Some(folder_name(root).to_owned());
    let rec = match recover::analyse(Path::new(root)) {
        Ok(r) => r,
        Err(e) => {
            item.reason =
                format!("recuperable ({objects} objetos: {detail}), pero no se pueden leer: {e}");
            return item;
        }
    };
    if rec.commits == 0 {
        item.reason = format!(
            "{} objetos y ningún commit: no hay historia que recuperar ({detail})",
            rec.objects.len()
        );
        return item;
    }
    let org = opts.owner.clone();
    let repo = folder_name(root).to_owned();
    item.key = format!("ruta:{root}");
    item.org = Some(org.clone());
    item.repo = Some(repo.clone());
    if !safe_component(&org) || !safe_component(&repo) {
        return conflict(
            item,
            format!("el nombre {org}/{repo} no es una carpeta segura"),
        );
    }
    let key = item.key.clone();
    let target = namer.pick(
        &opts.root_for(dest, &org).join(&org).join(&repo),
        |existing| {
            unfinished_create(index, dest, &key)
                || is_empty_dir(existing)
                || recover::holds_all(existing, &rec.tips)
        },
    );
    item.target = Some(target.to_string_lossy().into_owned());
    let done = target.exists()
        && !is_empty_dir(&target)
        && !unfinished_create(index, dest, &key)
        && recover::holds_all(&target, &rec.tips);
    for t in rec.tips.iter().filter(|t| t.missing.is_some()) {
        if let Some(m) = &t.missing {
            item.notes.push(format!(
                "historia incompleta: falta {m} (punta {}): sin rama",
                t.oid
            ));
        }
    }
    if done {
        item.action = Action::Present;
        item.reason = format!(
            "el destino ya tiene los {} commits punta de la historia recuperable",
            rec.tips.len()
        );
        return item;
    }
    for t in rec.complete() {
        item.branches.push(BranchAdd {
            name: recover::branch_name(&t.oid),
            kind: AddKind::Recovered,
            fallback: None,
            source: root.to_owned(),
            source_ref: None,
            oid: Some(t.oid.to_hex()),
            dirty_hash: None,
        });
    }
    item.head_ref = rec
        .complete()
        .next()
        .map(|t| format!("refs/heads/{}", recover::branch_name(&t.oid)));
    item.reason = format!(
        "historia recuperable: {} objetos, {} commits, {} puntas ({} con historia completa, ramas recuperado/*)",
        rec.objects.len(),
        rec.commits,
        rec.tips.len(),
        item.branches.len()
    );
    item
}

fn no_history_item(
    index: &Index,
    root: &str,
    org: Option<String>,
    origin: Option<String>,
    dest: &Path,
    opts: &PlanOptions,
    namer: &mut Namer,
) -> Item {
    if !has_files(Path::new(root)) {
        return left_out(
            root,
            Class::Nothing,
            "ni historia ni archivos fuera de las carpetas omitidas",
        );
    }
    let org = org.unwrap_or_else(|| opts.owner.clone());
    let repo = folder_name(root).to_owned();
    let mut item = Item {
        key: format!("ruta:{root}"),
        org: Some(org.clone()),
        repo: Some(repo.clone()),
        target: None,
        action: Action::Create,
        class: Class::NoHistory,
        source: root.to_owned(),
        origin,
        head_ref: None,
        mirrored_branches: 0,
        branches: Vec::new(),
        copies: Vec::new(),
        notes: Vec::new(),
        unbringable: Vec::new(),
        reason: String::new(),
    };
    if !safe_component(&org) || !safe_component(&repo) {
        return conflict(
            item,
            format!("el nombre {org}/{repo} no es una carpeta segura"),
        );
    }
    let target = namer.pick(&opts.root_for(dest, &org).join(&org).join(&repo), |_| true);
    item.target = Some(target.to_string_lossy().into_owned());
    if target.exists() && !is_empty_dir(&target) && !unfinished_create(index, dest, &item.key) {
        match DestRepo::open(&target) {
            Ok(_) => {
                item.action = Action::Present;
                item.reason = "el destino ya existe: no se sobrescribe".to_owned();
            }
            Err(e) => {
                return conflict(
                    item,
                    format!(
                        "el destino {} existe y no se puede leer: {e}",
                        target.display()
                    ),
                );
            }
        }
    } else {
        item.reason =
            "código sin historia: un repositorio nuevo con un commit inicial del árbol de trabajo"
                .to_owned();
    }
    item
}

/// BUG-195: what a repository with no commit got after its target was made from it comes as a `wip` branch, named as
/// any other ([`wip_add`]). Only into a target this source made: the journal says so and the target holds the initial
/// commit of this folder. Otherwise `item` stays as it is.
fn later_work(index: &Index, dest: &Path, row: &RepositoryRow, item: &mut Item) {
    if item.action != Action::Present {
        return;
    }
    let Some(target) = item.target.as_deref() else {
        return;
    };
    let made_here = index
        .journal(&dest.to_string_lossy(), Some(&item.key))
        .unwrap_or_default()
        .iter()
        .any(|r| r.step == "snapshot" && r.status == "done");
    if !made_here {
        return;
    }
    let Ok(d) = DestRepo::open(Path::new(target)) else {
        return;
    };
    if d.is_at(&row.root) {
        return;
    }
    let Backend::Libgit(holder) = &d.backend else {
        item.notes.push(format!(
            "{}: trabajo sin confirmar: no se compara con un destino reftable",
            row.root
        ));
        return;
    };
    let subject = crate::apply::snapshot_subject(Path::new(&row.root));
    let from_here = reachable_from(holder, &d.tips).into_iter().any(|id| {
        holder.find_commit(id).is_ok_and(|c| {
            c.parent_count() == 0 && c.message().map(str::trim_end) == Some(subject.as_str())
        })
    });
    if !from_here {
        return;
    }
    match lacks_files(index, holder, Path::new(&row.root)) {
        Ok(true) => {}
        Ok(false) => return,
        Err(e) => {
            item.notes.push(format!(
                "{}: no se pudo comparar su trabajo con el destino: {e}",
                row.root
            ));
            return;
        }
    }
    let slug = slug(&row.root, None);
    let Some(wip) = wip_add(&slug, row, Some(&d), &[], &mut item.notes) else {
        return;
    };
    item.action = Action::AddBranches;
    item.branches = vec![wip];
    item.reason =
        "el destino existe: se añade el trabajo posterior al commit inicial como rama wip, sin tocar lo demás"
            .to_owned();
}

/// Whether the working tree at `root` has a file that no tip of `holder` has at its path, among those a `wip` commit
/// carries (not in a skipped folder, not build output, not ignored). A file that differs only by CRLF line ends is
/// held: git may have stored it with LF (`core.autocrlf`).
///
/// # Errors
/// Git's words when the source or the target cannot be read.
fn lacks_files(index: &Index, holder: &Repository, root: &Path) -> Result<bool, String> {
    let repo = git::open_repository(root).map_err(|e| format!("{e:#}"))?;
    let known: HashSet<String> = index
        .repositories()
        .map_err(|e| e.to_string())?
        .iter()
        .map(|r| crate::release::norm(&r.root))
        .collect();
    let files =
        crate::keep::uncommitted_files(&repo, root, &known).map_err(|e| e.message().to_owned())?;
    let held = crate::reach::Reached::of(holder).map_err(|e| e.message().to_owned())?;
    Ok(files.into_iter().any(|(rel, blob)| {
        let skipped = Path::new(&rel)
            .parent()
            .is_some_and(|p| p.components().any(|c| git::is_skipped(c.as_os_str())));
        let full = root.join(&rel);
        let len = full.metadata().map_or(0, |m| m.len());
        if skipped
            || crate::apply::is_build_output(&rel, len)
            || held.holds_file(holder, &rel, blob)
        {
            return false;
        }
        let as_stored = fs::read(&full)
            .ok()
            .and_then(|b| Oid::hash_object(ObjectType::Blob, &with_lf(&b)).ok());
        !as_stored.is_some_and(|o| held.holds_file(holder, &rel, o))
    }))
}

/// `bytes` with every CRLF read as LF.
fn with_lf(bytes: &[u8]) -> Vec<u8> {
    bytes
        .split_inclusive(|&b| b == b'\n')
        .flat_map(|line| match line.strip_suffix(b"\r\n") {
            Some(text) => [text, &b"\n"[..]],
            None => [line, &b""[..]],
        })
        .flatten()
        .copied()
        .collect()
}

/// A plan of one item that brings `sources` into the existing repository `target` (operator, 2026-11-14: "trae todo
/// aquí B:\platform\inovacc\lensr"): copies of a project the grouping keeps apart (another origin, another root commit)
/// are joined by the person's choice. Each source's local branches come in as `copia/<slug>/<branch>`, its stashes as
/// `copia/<slug>/stash-<n>` and its uncommitted work as `copia/<slug>/wip`, by the same rules as a copy of a project
/// (`copy_adds`); what the target already has is left out; the target's own branches are never touched. No tag is
/// written: a commit only a tag of a source reaches comes as `copia/<slug>/tag/<tag>` (BUG-194). Apply writes it like
/// any `añadir ramas` item: only into `target`, never into a source.
///
/// # Errors
/// Fails when the index cannot be read; a target that cannot be opened, or a source the index does not hold, refuses
/// the plan with the reason.
pub fn join(index: &Index, target: &Path, sources: &[PathBuf]) -> Result<Plan, OrganizeError> {
    let dest = target.parent().unwrap_or(target);
    let mut plan = Plan {
        generated_at: now_rfc3339(),
        dest: dest.to_string_lossy().into_owned(),
        refused: None,
        items: Vec::new(),
        by_action: BTreeMap::new(),
        by_class: BTreeMap::new(),
        nested: Vec::new(),
        possible_forks: Vec::new(),
    };
    let existing = match DestRepo::open(target) {
        Ok(d) => d,
        Err(e) => {
            plan.refused = Some(format!(
                "el destino {} no se puede abrir: {e}",
                target.display()
            ));
            return Ok(plan);
        }
    };
    let rows = index.repositories()?;
    let target_s = target.to_string_lossy();
    let mut adds = Vec::new();
    let mut notes = Vec::new();
    for source in sources {
        let source_s = source.to_string_lossy();
        if source_s.eq_ignore_ascii_case(&target_s) {
            continue;
        }
        let Some(row) = rows.iter().find(|r| r.root.eq_ignore_ascii_case(&source_s)) else {
            plan.refused = Some(format!(
                "{source_s} no está en el índice: añádelo con add_folder o sounding scan"
            ));
            return Ok(plan);
        };
        if is_reftable_source(row) {
            plan.refused = Some(format!("{source_s}: {REFTABLE_SOURCE}"));
            return Ok(plan);
        }
        let row_refs = index.refs(row.id)?;
        let copy = Copy {
            root: row.root.clone(),
            slug: slug(&row.root, None),
            head: row.head.clone(),
            branches: row_refs
                .iter()
                .filter(|r| r.kind == RefKind::LocalBranch)
                .filter_map(|r| r.name.strip_prefix("refs/heads/"))
                .map(|n| crate::report::Branch {
                    name: n.to_owned(),
                    own_commits: None,
                })
                .collect(),
            stashes: row.stash_count,
            dirty: row.dirty_count,
            verdict: Verdict::Adds,
            reasons: Vec::new(),
        };
        adds.extend(copy_adds(
            index,
            &copy,
            row,
            Some(&existing),
            false,
            &mut notes,
        ));
    }
    distinct_wip_names(&mut adds, Some(&existing));
    let n = adds.len();
    let item = Item {
        key: format!("unir:{target_s}"),
        org: target
            .parent()
            .and_then(Path::file_name)
            .map(|s| s.to_string_lossy().into_owned()),
        repo: target.file_name().map(|s| s.to_string_lossy().into_owned()),
        target: Some(target_s.into_owned()),
        action: if n == 0 {
            Action::Present
        } else {
            Action::AddBranches
        },
        class: Class::Normal,
        source: sources
            .first()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default(),
        origin: None,
        head_ref: None,
        mirrored_branches: 0,
        branches: adds,
        copies: Vec::new(),
        notes,
        unbringable: Vec::new(),
        reason: if n == 0 {
            "el destino ya tiene todo lo que aportan las fuentes".to_owned()
        } else {
            format!(
                "se unen {} fuentes al destino: se añaden {n} refs, sin tocar sus ramas",
                sources.len()
            )
        },
    };
    *plan
        .by_action
        .entry(item.action.as_str().to_owned())
        .or_insert(0) += 1;
    *plan
        .by_class
        .entry(item.class.as_str().to_owned())
        .or_insert(0) += 1;
    plan.items.push(item);
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// BUG-113 a: the plan tells its three stages in order, then how many projects are planned of the total.
    #[test]
    fn plan_with_progress_reports_the_stages_then_each_project() {
        let dir =
            std::env::temp_dir().join(format!("sounding-plan-progress-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut idx = Index::open_in_memory().expect("index");
        for (name, origin) in [("a", "Acme/One"), ("b", "Acme/Two")] {
            let root = dir.join("src").join(name);
            std::fs::create_dir_all(&root).expect("mkdir");
            let repo = git2::Repository::init(&root).expect("init");
            repo.remote("origin", &format!("https://github.com/{origin}.git"))
                .expect("remote");
            std::fs::write(root.join("f.txt"), "1\n").expect("write");
            let mut gi = repo.index().expect("index");
            gi.add_path(Path::new("f.txt")).expect("add");
            gi.write().expect("write index");
            let tree = repo
                .find_tree(gi.write_tree().expect("tree"))
                .expect("find");
            let sig = git2::Signature::new("t", "t@example.invalid", &git2::Time::new(1_000, 0))
                .expect("sig");
            repo.commit(Some("HEAD"), &sig, &sig, "step", &tree, &[])
                .expect("commit");
            idx.save_snapshot(&git::snapshot(&root, git::ScanLimits::default()).expect("snapshot"))
                .expect("save");
        }
        let mut seen = Vec::new();
        let plan = plan_with_progress(&idx, &dir.join("dest"), &PlanOptions::default(), &mut |p| {
            seen.push(p)
        })
        .expect("plan");
        assert_eq!(plan.items.len(), 2, "{plan:?}");
        assert_eq!(
            seen,
            [
                PlanProgress::Checking(2),
                PlanProgress::ReadingHistories,
                PlanProgress::Planning(2),
                PlanProgress::Planned(1, 2),
                PlanProgress::Planned(2, 2),
            ]
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    /// BUG-113 a (Codex, wave 3): an empty index still ends with the final count, «0 de 0».
    #[test]
    fn plan_with_progress_of_an_empty_index_ends_with_zero_of_zero() {
        let idx = Index::open_in_memory().expect("index");
        let dest = std::env::temp_dir().join(format!(
            "sounding-plan-progress-empty-{}",
            std::process::id()
        ));
        let mut seen = Vec::new();
        plan_with_progress(&idx, &dest, &PlanOptions::default(), &mut |p| seen.push(p))
            .expect("plan");
        assert_eq!(
            seen,
            [
                PlanProgress::Checking(0),
                PlanProgress::ReadingHistories,
                PlanProgress::Planning(0),
                PlanProgress::Planned(0, 0),
            ]
        );
    }

    #[test]
    fn a_name_that_climbs_or_is_not_one_folder_is_not_safe() {
        for bad in ["", ".", "..", "a/b", "a\\b", "c:", "x.", "x "] {
            assert!(!safe_component(bad), "{bad:?}");
        }
        for good in ["omni", "my repo", "a-b_c.d"] {
            assert!(safe_component(good), "{good:?}");
        }
    }

    #[test]
    fn an_organization_with_a_home_goes_there_and_the_rest_to_the_destination() {
        let opts = PlanOptions {
            owner: OWNER_WITHOUT_ORIGIN.to_owned(),
            homes: vec![("inovacc".to_owned(), PathBuf::from(r"B:\platform"))],
            only: None,
            home: None,
        };
        let dest = Path::new(r"D:\repos");
        assert_eq!(opts.root_for(dest, "InovAcc"), Path::new(r"B:\platform"));
        assert_eq!(opts.root_for(dest, "tauri-apps"), dest);
    }

    #[test]
    fn inside_means_the_folder_itself_or_below_it_by_whole_names() {
        assert!(is_inside(Path::new(r"F:\a\b"), r"f:/A/"));
        assert!(is_inside(Path::new(r"F:\a\b\c"), r"F:\a\b"));
        assert!(!is_inside(Path::new(r"F:\a\bc"), r"F:\a\b"));
    }

    #[test]
    fn the_namer_gives_each_project_its_own_folder_and_counts_up_on_a_collision() {
        let mut namer = Namer::default();
        let base = Path::new(r"Z:\no\such\dest\org\repo");
        assert_eq!(namer.pick(base, |_| true), base);
        assert_eq!(
            namer.pick(Path::new(r"Z:\no\such\dest\ORG\Repo"), |_| true),
            Path::new(r"Z:\no\such\dest\ORG\Repo-2")
        );
    }

    fn add(name: &str, fallback: Option<&str>) -> BranchAdd {
        BranchAdd {
            name: name.to_owned(),
            kind: if fallback.is_some() {
                AddKind::Advance
            } else {
                AddKind::Branch
            },
            fallback: fallback.map(str::to_owned),
            source: r"D:\src".to_owned(),
            source_ref: None,
            oid: None,
            dirty_hash: None,
        }
    }

    #[test]
    fn the_fingerprint_is_read_from_its_trailer_line_and_never_from_the_subject() {
        assert_eq!(
            dirty_hash_trailer("wip: x\n\nSounding-Dirty-Hash: abc\n"),
            Some("abc")
        );
        assert_eq!(dirty_hash_trailer("wip: x\n"), None);
        assert_eq!(
            dirty_hash_trailer("wip: x\n\nSounding-Dirty-Hash: abc\nSounding-Dirty-Hash: def\n"),
            Some("def")
        );
        assert_eq!(dirty_hash_trailer("Sounding-Dirty-Hash: abc"), None);
        assert_eq!(
            dirty_hash_trailer("wip: cambios en D:\\Sounding-Dirty-Hash: abc"),
            None
        );
    }

    /// A plan with one item that writes one branch, built by hand for the fingerprint tests.
    fn shown_plan() -> Plan {
        let mut item = left_out(r"D:\src", Class::Normal, "copia");
        item.action = Action::AddBranches;
        item.target = Some(r"D:\dest\acme\one".to_owned());
        let mut branch = add("copia/s/main", None);
        branch.oid = Some("1".repeat(40));
        item.branches.push(branch);
        Plan {
            generated_at: "2026-12-31T00:00:00Z".to_owned(),
            dest: r"D:\dest".to_owned(),
            refused: None,
            items: vec![item],
            by_action: BTreeMap::new(),
            by_class: BTreeMap::new(),
            nested: Vec::new(),
            possible_forks: Vec::new(),
        }
    }

    /// BUG-110: what does not decide a write does not make Aplicar refuse.
    #[test]
    fn the_plan_fingerprint_ignores_the_time_and_the_texts() {
        let shown = shown_plan().fingerprint().expect("hash");
        assert_eq!(shown_plan().fingerprint().expect("hash"), shown);
        let mut later = shown_plan();
        later.generated_at = "2027-01-01T00:00:00Z".to_owned();
        later.items[0].reason = "otra".to_owned();
        later.items[0].notes.push("nota".to_owned());
        assert_eq!(later.fingerprint().expect("hash"), shown);
    }

    /// BUG-110: another destination path, action or commit is another plan.
    #[test]
    fn the_plan_fingerprint_changes_with_what_apply_would_write() {
        let shown = shown_plan().fingerprint().expect("hash");
        let changes: [fn(&mut Plan); 5] = [
            |p| p.items[0].target = Some(r"D:\other\acme\one".to_owned()),
            |p| p.items[0].action = Action::Create,
            |p| p.items[0].branches[0].oid = Some("2".repeat(40)),
            |p| p.items[0].branches[0].name = "copia/t/main".to_owned(),
            |p| p.items.clear(),
        ];
        for (n, change) in changes.into_iter().enumerate() {
            let mut now = shown_plan();
            change(&mut now);
            assert_ne!(now.fingerprint().expect("hash"), shown, "change {n}");
        }
    }

    /// BUG-19: a branch `wip/<x>` of the person's own organization that cannot move forward is written under its
    /// fallback `copia/<slug>/wip/<x>`; the work not committed then cannot be `copia/<slug>/wip` (git keeps refs as
    /// paths), and a branch add of that very name takes it too.
    #[test]
    fn the_wip_name_avoids_every_name_the_plan_may_write_fallbacks_included() {
        let row = RepositoryRow {
            root: r"D:\src".to_owned(),
            dirty_count: Some(1),
            ..Default::default()
        };
        let mut notes = Vec::new();
        let beside_fallback = [add("wip/x", Some("copia/s/wip/x"))];
        let w = wip_add("s", &row, None, &beside_fallback, &mut notes).expect("wip");
        assert_eq!(w.name, "copia/s/wip-1", "a fallback below `wip` takes it");

        let same_name = [add("copia/s/wip", None)];
        let w = wip_add("s", &row, None, &same_name, &mut notes).expect("wip");
        assert_eq!(
            w.name, "copia/s/wip-1",
            "a branch add of the same name takes it"
        );
    }

    /// BUG-19 as seen on maildrop: one item planned `…/wip/acer-projects-maildrop`, `…/wip-1` and `…/wip` for the same
    /// slug; the last cannot be written beside the first.
    #[test]
    fn the_wip_names_of_one_item_are_distinct_from_every_other_name_it_writes() {
        let wip = |n: &str| {
            let mut a = add(n, None);
            a.kind = AddKind::Wip;
            a
        };
        let mut adds = vec![
            add("copia/s/wip/acer-projects-maildrop", None),
            wip("copia/s/wip-1"),
            wip("copia/s/wip"),
            add("copia/t/wip-1", None),
            wip("copia/t/wip-1"),
        ];
        distinct_wip_names(&mut adds, None);
        let names: Vec<&str> = adds.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "copia/s/wip/acer-projects-maildrop",
                "copia/s/wip-1",
                "copia/s/wip-2",
                "copia/t/wip-1",
                "copia/t/wip-2",
            ]
        );
    }
}
