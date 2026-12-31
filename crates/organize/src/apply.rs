//! Organizar slice 3: writes the plan into the destination tree (`docs/ORGANIZE.md` R-13 to R-23, ADR-0002).
//!
//! The one place Sounding writes a repository, and only ever under the destination: a source is opened to read its
//! refs, its objects and its working tree, and is never written, fetched into or checked out. Objects travel from a
//! source to the target as a pack built from the commits the target lacks; refs are created, never moved.
//!
//! Every project is a list of steps. A step is recorded in the index's journal as `started` before it writes
//! anything and as `done` or `failed` after, and verifies the refs it wrote against the source's. A re-run skips a
//! step the journal calls done whose result still holds in the destination, and redoes one that was interrupted.
//! A failure stops that project only.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write as _;
use std::ops::ControlFlow as Flow;
use std::path::{Path, PathBuf};

use domain::origin::without_credentials;
use git2::{
    ErrorCode, IndexEntry, IndexTime, ObjectType, Oid, Repository, Signature, Status,
    StatusOptions, build::CheckoutBuilder,
};
use index::Index;
use serde::Serialize;

use crate::plan::{Action, AddKind, BranchAdd, Class, Item, is_inside};
use crate::{OrganizeError, Plan, now_rfc3339, recover, reftable};

pub use std::ops::ControlFlow;

/// How one project ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectStatus {
    /// Every step is done and verified.
    Done,
    /// Nothing to write for it (`ya está`, `omitir`, `recuperable` without a target, `conflicto`).
    Skipped,
    /// A step failed; the rest of the project was not attempted.
    Failed,
    /// The caller stopped before the project finished; a re-run continues it.
    Cancelled,
}

/// What apply did for one project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProjectResult {
    pub key: String,
    pub target: Option<String>,
    pub action: Action,
    pub status: ProjectStatus,
    pub steps_done: usize,
    pub steps_skipped: usize,
    /// Refs created.
    pub refs_written: usize,
    /// Refs that already existed with the wanted target.
    pub refs_present: usize,
    /// Refs read back from the target and compared with the source's.
    pub refs_verified: usize,
    /// Refs that exist with another target: left as they are.
    pub conflicts: Vec<String>,
    /// What a step left out on purpose (BUG-100: build output of a copy's uncommitted work), one line per step.
    pub notes: Vec<String>,
    pub error: Option<String>,
    /// For a project that was not written: why.
    pub reason: Option<String>,
}

/// What apply did, per project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Outcome {
    pub dest: String,
    pub projects: Vec<ProjectResult>,
    /// The caller stopped it; running it again continues.
    pub cancelled: bool,
}

/// Progress, reported before each project and each step. The callback's answer is a stop request: `Break` ends
/// the run at that point (the journal keeps what is done).
pub enum Event<'a> {
    Project {
        key: &'a str,
    },
    Step {
        project: &'a str,
        step: &'a str,
        /// The journal says it is done and the destination still shows it.
        skipped: bool,
    },
}

enum Stop {
    Cancelled,
    Failed(String),
}

impl<E: std::fmt::Display> From<E> for Stop {
    fn from(e: E) -> Self {
        Stop::Failed(e.to_string())
    }
}

/// The text of a failed `git init` of `target`. A folder another Windows account owns (BUG-5) is named with the two
/// ways to use it, worded as `project`'s `other_owner_message`; every other error keeps libgit2's text. `user` is the
/// current account's name, `None` when it is not known. Ownership validation stays on.
fn init_failure(error: &git2::Error, target: &Path, user: Option<&str>) -> String {
    if error.code() != ErrorCode::Owner {
        return error.to_string();
    }
    let shown = target.display().to_string();
    let slashed = shown.replace('\\', "/");
    let who = user.unwrap_or("esta cuenta");
    format!(
        "{shown} es de otra cuenta de Windows, no de {who}: git no la abre. Para usarla: \
         `git config --global --add safe.directory \"{slashed}\"`, o tomar la propiedad de la carpeta"
    )
}

#[derive(Default)]
struct Stats {
    written: usize,
    present: usize,
    verified: usize,
    conflicts: Vec<String>,
    notes: Vec<String>,
    detail: String,
}

/// Whether `item` is the project `only` names: `org/repo`, its key or its target path, without regard to case.
fn selected(item: &Item, only: &str) -> bool {
    let only = only.trim().to_lowercase();
    let org_repo = match (&item.org, &item.repo) {
        (Some(o), Some(r)) => format!("{o}/{r}").to_lowercase(),
        _ => String::new(),
    };
    org_repo == only
        || item.key.to_lowercase() == only
        || item
            .target
            .as_deref()
            .is_some_and(|t| t.replace('\\', "/").to_lowercase() == only.replace('\\', "/"))
}

/// Writes `plan` under its destination. `only` limits it to one project. `on_event` sees every project and step.
///
/// # Errors
/// Fails before writing when the plan was refused, the destination cannot be made, or the index cannot be written;
/// a failure inside one project is that project's result, not an error here.
pub fn apply(
    index: &Index,
    plan: &Plan,
    only: Option<&str>,
    on_event: &mut dyn FnMut(&Event<'_>) -> Flow<()>,
) -> Result<Outcome, OrganizeError> {
    apply_part(index, plan, only, "1/1", on_event)
}

/// What apply writes for `item`: `crear`, `añadir ramas`, and a `recuperable` that has a target.
pub(crate) fn writes(item: &Item) -> bool {
    matches!(item.action, Action::Create | Action::AddBranches)
        || (item.action == Action::Recoverable && item.target.is_some())
}

/// The part of `parts` a plan item belongs to: FNV-1a over its destination path (its key when it has none),
/// lowercased and forward-slashed, so every process agrees and one target always lands in one part.
pub fn shard_of(item: &Item, parts: u64) -> u64 {
    let text = item.target.as_deref().unwrap_or(&item.key);
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.replace('\\', "/").to_lowercase().bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h % parts.max(1)
}

/// `plan` cut into `parts` plans by destination path ([`shard_of`]): applied at the same time, no two write the
/// same target.
pub fn split(plan: &Plan, parts: u64) -> Vec<Plan> {
    (0..parts.max(1))
        .map(|p| {
            let mut part = plan.clone();
            part.items.retain(|i| shard_of(i, parts) == p);
            part
        })
        .collect()
}

/// `plan` kept to the projects with a repository under `folder` (operator, 2026-11-14: "entra en el disco B … y
/// adiciónalos"): each kept project keeps all its copies, wherever they are, so its target is still made from the
/// whole project. BUG-13.
#[must_use]
pub fn scoped(plan: &Plan, folder: &Path) -> Plan {
    let folder = folder.to_string_lossy();
    let mut kept = plan.clone();
    kept.items.retain(|i| {
        std::iter::once(&i.source)
            .chain(i.copies.iter().map(|c| &c.root))
            .any(|r| crate::release::under(r, &folder))
    });
    kept.by_action = BTreeMap::new();
    kept.by_class = BTreeMap::new();
    for i in &kept.items {
        *kept
            .by_action
            .entry(i.action.as_str().to_owned())
            .or_default() += 1;
        *kept
            .by_class
            .entry(i.class.as_str().to_owned())
            .or_default() += 1;
    }
    kept.nested
        .retain(|n| crate::release::under(&n.root, &folder));
    kept
}

/// How often a run says it is alive while a long step runs.
const HEARTBEAT: std::time::Duration = std::time::Duration::from_secs(20);

/// [`apply`] as part `part` (`I/N`, or `1/1`) of a run: the run is recorded in the index (`organize_runs`) with the
/// projects it will write, where it is, and a heartbeat, so any window on the same index shows its progress.
///
/// # Errors
/// As [`apply`].
pub fn apply_part(
    index: &Index,
    plan: &Plan,
    only: Option<&str>,
    part: &str,
    on_event: &mut dyn FnMut(&Event<'_>) -> Flow<()>,
) -> Result<Outcome, OrganizeError> {
    if plan.refused.is_some() {
        return apply_tracked(index, plan, only, None, on_event);
    }
    let total = plan
        .items
        .iter()
        .filter(|i| writes(i) && only.is_none_or(|o| selected(i, o)))
        .count();
    let run = index
        .run_start(
            &plan.dest,
            part,
            i64::try_from(total).unwrap_or(i64::MAX),
            &now_rfc3339(),
        )
        .ok();
    let stop = std::sync::atomic::AtomicBool::new(false);
    let out = std::thread::scope(|s| {
        if let (Some(id), Some(path)) = (run, index.path()) {
            let stop = &stop;
            s.spawn(move || {
                let Ok(own) = Index::open(Path::new(&path)) else {
                    return;
                };
                let mut waited = std::time::Duration::ZERO;
                while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                    std::thread::sleep(std::time::Duration::from_millis(250));
                    waited += std::time::Duration::from_millis(250);
                    if waited >= HEARTBEAT {
                        waited = std::time::Duration::ZERO;
                        let _ = own.run_beat(id, &now_rfc3339());
                    }
                }
            });
        }
        let out = apply_tracked(index, plan, only, run, on_event);
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        out
    });
    if let Some(id) = run {
        let _ = index.run_finish(id, &now_rfc3339());
    }
    out
}

fn apply_tracked(
    index: &Index,
    plan: &Plan,
    only: Option<&str>,
    run_id: Option<i64>,
    on_event: &mut dyn FnMut(&Event<'_>) -> Flow<()>,
) -> Result<Outcome, OrganizeError> {
    // Progress is recorded best effort: a run that cannot write its row still applies.
    let on_event = &mut |event: &Event<'_>| {
        if let Some(id) = run_id {
            let (project, step) = match event {
                Event::Project { key } => (*key, ""),
                Event::Step { project, step, .. } => (*project, *step),
            };
            let _ = index.run_at(id, project, step, &now_rfc3339());
        }
        on_event(event)
    };
    if let Some(why) = &plan.refused {
        return Err(OrganizeError::Refused(why.clone()));
    }
    let dest = PathBuf::from(&plan.dest);
    if let Some(item) = plan.items.iter().find(|i| is_inside(&dest, &i.source)) {
        return Err(OrganizeError::Refused(format!(
            "el destino está dentro de la fuente {}",
            item.source
        )));
    }
    if let Some(o) = only
        && !plan.items.iter().any(|i| selected(i, o))
    {
        return Err(OrganizeError::Refused(format!(
            "ningún proyecto del plan coincide con «{}»: usa <org>/<repo>, la clave o la ruta del destino",
            o.trim()
        )));
    }
    fs::create_dir_all(&dest)?;
    index.register_destination(&plan.dest, &now_rfc3339())?;
    let mut out = Outcome {
        dest: plan.dest.clone(),
        projects: Vec::new(),
        cancelled: false,
    };
    for item in &plan.items {
        if only.is_some_and(|o| !selected(item, o)) {
            continue;
        }
        let mut r = ProjectResult {
            key: item.key.clone(),
            target: item.target.clone(),
            action: item.action,
            status: ProjectStatus::Skipped,
            steps_done: 0,
            steps_skipped: 0,
            refs_written: 0,
            refs_present: 0,
            refs_verified: 0,
            conflicts: Vec::new(),
            notes: Vec::new(),
            error: None,
            reason: None,
        };
        if !writes(item) {
            r.reason = Some(item.reason.clone());
            out.projects.push(r);
            continue;
        }
        if on_event(&Event::Project { key: &item.key }).is_break() {
            r.status = ProjectStatus::Cancelled;
            out.cancelled = true;
            out.projects.push(r);
            break;
        }
        let mut run = Run {
            index,
            dest_key: &plan.dest,
            dest: &dest,
            item,
            on_event: &mut *on_event,
            r: &mut r,
        };
        match run.item().and_then(|()| run.complete()) {
            Ok(()) => r.status = ProjectStatus::Done,
            Err(Stop::Cancelled) => {
                r.status = ProjectStatus::Cancelled;
                out.cancelled = true;
            }
            Err(Stop::Failed(e)) => {
                r.status = ProjectStatus::Failed;
                r.error = Some(e);
            }
        }
        let stop = r.status == ProjectStatus::Cancelled;
        if let Some(id) = run_id
            && !stop
        {
            let _ = index.run_project_end(id, r.status == ProjectStatus::Failed, &now_rfc3339());
        }
        out.projects.push(r);
        if stop {
            break;
        }
    }
    Ok(out)
}

struct Run<'a, 'e> {
    index: &'a Index,
    dest_key: &'a str,
    dest: &'a Path,
    item: &'a Item,
    on_event: &'e mut dyn FnMut(&Event<'_>) -> Flow<()>,
    r: &'a mut ProjectResult,
}

impl Run<'_, '_> {
    /// One step: skipped when the journal says done and `verify` still holds, else journaled, run and recorded.
    fn step(
        &mut self,
        name: &str,
        verify: impl FnOnce() -> bool,
        run: impl FnOnce() -> Result<Stats, Stop>,
    ) -> Result<(), Stop> {
        let project = self.item.key.as_str();
        let done = self
            .index
            .journal_status(self.dest_key, project, name)?
            .as_deref()
            == Some("done");
        let skip = done && verify();
        let event = Event::Step {
            project,
            step: name,
            skipped: skip,
        };
        if (self.on_event)(&event).is_break() {
            return Err(Stop::Cancelled);
        }
        if skip {
            self.r.steps_skipped += 1;
            return Ok(());
        }
        self.index
            .journal_start(self.dest_key, project, name, &now_rfc3339())?;
        match run() {
            Ok(stats) => {
                self.index.journal_finish(
                    self.dest_key,
                    project,
                    name,
                    Ok(&stats.detail),
                    &now_rfc3339(),
                )?;
                self.r.steps_done += 1;
                self.r.refs_written += stats.written;
                self.r.refs_present += stats.present;
                self.r.refs_verified += stats.verified;
                self.r.conflicts.extend(stats.conflicts);
                self.r.notes.extend(stats.notes);
                Ok(())
            }
            Err(Stop::Failed(e)) => {
                self.index
                    .journal_finish(self.dest_key, project, name, Err(&e), &now_rfc3339())?;
                Err(Stop::Failed(e))
            }
            Err(Stop::Cancelled) => Err(Stop::Cancelled),
        }
    }

    fn item(&mut self) -> Result<(), Stop> {
        let item = self.item;
        let target = PathBuf::from(item.target.as_deref().ok_or("el plan no da destino")?);
        // A target lies under the destination, or under the root of one of the person's own organizations
        // (operator, 2026-11-13: B:\platform); the same safe-path check holds for both.
        let homes = self.index.homes()?;
        let (root, rel) = target
            .strip_prefix(self.dest)
            .ok()
            .map(|rel| (self.dest, rel))
            .or_else(|| {
                homes.iter().find_map(|(_, root)| {
                    let root = Path::new(root);
                    target.strip_prefix(root).ok().map(|rel| (root, rel))
                })
            })
            .ok_or_else(|| {
                Stop::Failed(format!("{} no está dentro del destino", target.display()))
            })?;
        if rel
            .components()
            .any(|c| !matches!(c, std::path::Component::Normal(_)))
        {
            return Err(Stop::Failed(format!(
                "{} no es una ruta segura",
                target.display()
            )));
        }
        if item.action == Action::Create || item.class == Class::Recoverable {
            // BUG-111, BUG-112: the plan checked this, but the disk may have changed since (a link or a repository
            // appeared on the way). Nothing is written below a link out of the root or inside another Git tree.
            if let Some(reason) = crate::place::refusal(root, &target, true) {
                return Err(Stop::Failed(reason));
            }
            self.create(&target)?;
        }
        if item.class == Class::Recoverable {
            return Ok(());
        }
        let mut groups: Vec<(&str, Vec<&BranchAdd>)> = Vec::new();
        for add in &item.branches {
            match groups.iter_mut().find(|(s, _)| *s == add.source) {
                Some((_, v)) => v.push(add),
                None => groups.push((add.source.as_str(), vec![add])),
            }
        }
        for (source, adds) in groups {
            let refs: Vec<&BranchAdd> = adds
                .iter()
                .copied()
                .filter(|a| a.kind != AddKind::Wip)
                .collect();
            if !refs.is_empty() {
                self.step(
                    &format!("refs:{source}"),
                    || adds_present(&target, &refs),
                    || import_refs(source, &refs, &target),
                )?;
            }
            for wip in adds.iter().filter(|a| a.kind == AddKind::Wip) {
                self.step(
                    &format!("wip:{source}"),
                    || refs_exist(&target, std::slice::from_ref(&wip.name)),
                    || import_wip(source, wip, &target),
                )?;
            }
        }
        Ok(())
    }

    /// The last journal row of a project: every step of it is done, so a later plan sees the target as finished.
    fn complete(&mut self) -> Result<(), Stop> {
        let (dest, project) = (self.dest_key, self.item.key.as_str());
        self.index
            .journal_start(dest, project, "complete", &now_rfc3339())?;
        self.index
            .journal_finish(dest, project, "complete", Ok(""), &now_rfc3339())?;
        Ok(())
    }

    /// The target is made: a repository from the canonical copy, or from a folder of code.
    fn create(&mut self, target: &Path) -> Result<(), Stop> {
        let item = self.item;
        let started = self
            .index
            .journal_status(self.dest_key, &item.key, "init")?
            .is_some();
        if !started && target.exists() && fs::read_dir(target)?.next().is_some() {
            return Err(Stop::Failed(format!(
                "{} apareció después del plan y no está vacío: no se sobrescribe",
                target.display()
            )));
        }
        self.step(
            "init",
            || git::open_repository(target).is_ok(),
            || {
                fs::create_dir_all(target)?;
                Repository::init(target).map_err(|e| {
                    let user = std::env::var("USERNAME").ok();
                    Stop::Failed(init_failure(&e, target, user.as_deref()))
                })?;
                Ok(Stats {
                    detail: "repositorio creado".to_owned(),
                    ..Stats::default()
                })
            },
        )?;
        let source = item.source.as_str();
        if item.class == Class::Recoverable && item.action == Action::Recoverable {
            return self.recover(Path::new(source), target);
        }
        // BUG-180: a `crear` of this class is a source a scan could not read: only its whole branches and tags come.
        let broken = item.class == Class::Recoverable;
        if item.class == Class::NoHistory {
            self.step(
                "snapshot",
                || has_head(target),
                || snapshot(Path::new(source), target),
            )?;
            return self.step(
                "checkout",
                || has_head(target),
                || copy_files(Path::new(source), target),
            );
        }
        self.step(
            "mirror",
            || mirror_present(source, target),
            || mirror(source, target, broken),
        )?;
        let head_ref = item.head_ref.as_deref();
        self.step(
            "head",
            || has_head(target),
            || set_head(source, head_ref, target, broken),
        )?;
        if broken {
            // said on every run, also when the steps are skipped
            self.r
                .notes
                .push(format!("el árbol de trabajo de {source} no se trae"));
        }
        if let Some(url) = &item.origin {
            let url = without_credentials(url);
            self.step(
                "origin",
                || git::open_repository(target).is_ok_and(|r| r.find_remote("origin").is_ok()),
                || {
                    let dst = git::open_repository(target)?;
                    if dst.find_remote("origin").is_err() {
                        dst.remote("origin", &url)?;
                    }
                    Ok(Stats {
                        detail: "origin igual al de la canónica, sin credenciales".to_owned(),
                        ..Stats::default()
                    })
                },
            )?;
        }
        Ok(())
    }

    /// A source with objects and no refs: every object is copied into the target, then each recovered tip becomes
    /// its `recuperado/*` branch and HEAD follows the newest complete one.
    fn recover(&mut self, source: &Path, target: &Path) -> Result<(), Stop> {
        let item = self.item;
        let adds: Vec<&BranchAdd> = item
            .branches
            .iter()
            .filter(|a| a.kind == AddKind::Recovered)
            .collect();
        let rec = recover::analyse(source)?;
        self.step(
            "objects",
            || recover::holds_all(target, &rec.tips),
            || {
                let stats = recover::copy(source, target, &rec.objects)?;
                if !recover::holds_all(target, &rec.tips) {
                    return Err(Stop::Failed(
                        "verificación: el destino no tiene todos los commits punta".to_owned(),
                    ));
                }
                Ok(Stats {
                    detail: format!(
                        "{} objetos copiados, {} ya estaban",
                        stats.copied, stats.already_present
                    ),
                    ..Stats::default()
                })
            },
        )?;
        if adds.is_empty() {
            return Ok(());
        }
        let names: Vec<String> = adds.iter().map(|a| a.name.clone()).collect();
        let src = source.to_string_lossy().into_owned();
        self.step(
            &format!("refs:{src}"),
            || refs_exist(target, &names),
            || {
                let dst = git::open_repository(target)?;
                let mut stats = Stats::default();
                let mut ok = Vec::new();
                for add in &adds {
                    let oid = Oid::from_str(add.oid.as_deref().ok_or("el plan no da el commit")?)?;
                    let name = format!("refs/heads/{}", add.name);
                    if set_ref(&dst, &name, oid, &mut stats)? {
                        ok.push((name, oid));
                    }
                }
                verify_refs(&dst, &ok, &mut stats)?;
                stats.detail = format!("{} ramas recuperadas", adds.len());
                Ok(stats)
            },
        )?;
        if let Some(head) = item.head_ref.as_deref() {
            self.step(
                "head",
                || has_head(target),
                || {
                    git::open_repository(target)?.set_head(head)?;
                    checkout(target)
                },
            )?;
        }
        Ok(())
    }
}

fn has_head(target: &Path) -> bool {
    git::open_repository(target).is_ok_and(|r| r.head().is_ok())
}

/// Whether every add of a step is already in the target: a new ref by its name; an [`AddKind::Advance`] by the branch
/// being at the planned commit or its fallback branch existing.
fn adds_present(target: &Path, adds: &[&BranchAdd]) -> bool {
    let plain: Vec<String> = adds
        .iter()
        .filter(|a| a.kind != AddKind::Advance)
        .map(|a| a.name.clone())
        .collect();
    if !refs_exist(target, &plain) {
        return false;
    }
    if adds.iter().all(|a| a.kind != AddKind::Advance) {
        return true;
    }
    let Ok(r) = git::open_repository(target) else {
        return false;
    };
    adds.iter().filter(|a| a.kind == AddKind::Advance).all(|a| {
        let at = r
            .find_reference(&format!("refs/heads/{}", a.name))
            .ok()
            .and_then(|b| b.target())
            .map(|o| o.to_string());
        (at.is_some() && at == a.oid)
            || a.fallback
                .as_ref()
                .is_some_and(|f| r.find_reference(&format!("refs/heads/{f}")).is_ok())
    })
}

fn refs_exist(target: &Path, short_names: &[String]) -> bool {
    match git::open_repository(target) {
        Ok(r) => short_names
            .iter()
            .all(|n| r.find_reference(&format!("refs/heads/{n}")).is_ok()),
        Err(_) => reftable::open(target).is_some_and(|r| reftable::refs_exist(&r, short_names)),
    }
}

/// Local branches and tags of `src` as `(ref name, direct target, commit it peels to)`.
fn mirror_refs(src: &Repository) -> Result<Vec<(String, Oid, Option<Oid>)>, Stop> {
    let mut out = Vec::new();
    for r in src.references()?.flatten() {
        let Some(name) = r.name().map(str::to_owned) else {
            continue;
        };
        if !(name.starts_with("refs/heads/") || name.starts_with("refs/tags/")) {
            continue;
        }
        let Some(direct) = r.target() else { continue };
        let commit = r.peel(ObjectType::Commit).ok().map(|o| o.id());
        out.push((name, direct, commit));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}

fn mirror_present(source: &str, target: &Path) -> bool {
    let (Ok(src), Ok(dst)) = (
        git::open_repository(Path::new(source)),
        git::open_repository(target),
    ) else {
        return false;
    };
    mirror_refs(&src).is_ok_and(|refs| {
        refs.iter().all(|(name, oid, _)| {
            dst.find_reference(name)
                .is_ok_and(|r| r.target() == Some(*oid))
        })
    }) && shallow_unmarked(&src, &dst).is_empty()
}

/// Writes the pack of what `dst` lacks of the history under `commits` (and `objects` with what they reference).
/// Commits `dst` already has are not walked: its objects came from complete packs.
fn pack(src: &Repository, dst: &Repository, commits: &[Oid], objects: &[Oid]) -> Result<(), Stop> {
    let mut walk = src.revwalk()?;
    let mut pushed = 0;
    for c in commits {
        if dst.find_commit(*c).is_err() {
            walk.push(*c)?;
            pushed += 1;
        }
    }
    let mut builder = src.packbuilder()?;
    if pushed > 0 {
        for r in dst.references()?.flatten() {
            if r.name().is_some_and(|n| n.starts_with("refs/heads/"))
                && let Ok(tip) = r.peel(ObjectType::Commit)
                && src.find_commit(tip.id()).is_ok()
            {
                walk.hide(tip.id())?;
            }
        }
        builder.insert_walk(&mut walk)?;
    }
    for o in objects {
        if dst.find_object(*o, None).is_err() {
            builder.insert_recursive(*o, None)?;
        }
    }
    if builder.object_count() > 0 {
        let odb = dst.odb()?;
        let mut writer = odb.packwriter()?;
        let mut io_error = None;
        builder.foreach(|chunk| match writer.write_all(chunk) {
            Ok(()) => true,
            Err(e) => {
                io_error = Some(e);
                false
            }
        })?;
        if let Some(e) = io_error {
            return Err(e.into());
        }
        writer.commit()?;
    }
    carry_shallow(src, dst)
}

/// The boundary commits of a shallow `src` that `dst` holds but does not mark as its own boundary.
fn shallow_unmarked(src: &Repository, dst: &Repository) -> Vec<Oid> {
    if !src.is_shallow() {
        return Vec::new();
    }
    let marked = git::shallow_boundary(dst);
    git::shallow_boundary(src)
        .into_iter()
        .filter(|o| !marked.contains(o) && dst.find_commit(*o).is_ok())
        .collect()
}

/// BUG-14: a shallow copy's history ends at its boundary commits, whose parents it never had. The boundary travels
/// with the history it bounds: without it the target names parents it lacks, so every later walk of it stops (a plan
/// then finds the copy's own commits missing) and `git fsck` reports the history broken. Only boundary commits the
/// target now holds are added, beside the ones it already marks.
fn carry_shallow(src: &Repository, dst: &Repository) -> Result<(), Stop> {
    let add = shallow_unmarked(src, dst);
    if add.is_empty() {
        return Ok(());
    }
    let mut all = git::shallow_boundary(dst);
    all.extend(add);
    all.sort();
    let text: String = all.iter().map(|o| format!("{o}\n")).collect();
    fs::write(dst.commondir().join("shallow"), text)?;
    Ok(())
}

/// Creates `name` at `oid` unless it exists: the same target counts as present, another as a conflict that is
/// left alone.
fn set_ref(dst: &Repository, name: &str, oid: Oid, stats: &mut Stats) -> Result<bool, Stop> {
    match dst.find_reference(name) {
        Ok(r) if r.target() == Some(oid) => {
            stats.present += 1;
            Ok(true)
        }
        Ok(_) => {
            stats
                .conflicts
                .push(format!("{name}: ya existe con otro destino, no se toca"));
            Ok(false)
        }
        Err(e) if e.code() == ErrorCode::NotFound => {
            dst.reference(name, oid, false, "organizar")?;
            stats.written += 1;
            Ok(true)
        }
        Err(e) => Err(e.into()),
    }
}

/// Reads `wanted` back from `dst`: each ref must point where the source says.
fn verify_refs(dst: &Repository, wanted: &[(String, Oid)], stats: &mut Stats) -> Result<(), Stop> {
    for (name, oid) in wanted {
        let got = dst.find_reference(name)?.target();
        if got != Some(*oid) {
            return Err(Stop::Failed(format!(
                "verificación: {name} apunta a {got:?} y la fuente a {oid}"
            )));
        }
        stats.verified += 1;
    }
    Ok(())
}

/// Removes `target` when it is a repository without a single ref and nothing beside its `.git`: the empty repository a
/// create made, never anything a person or another step put there.
fn remove_if_without_refs(target: &Path) -> Result<(), Stop> {
    let repo = git::open_repository(target)?;
    let has_refs = repo.references()?.flatten().next().is_some();
    drop(repo);
    let only_git = fs::read_dir(target)?
        .flatten()
        .all(|e| e.file_name() == ".git");
    if !has_refs && only_git {
        fs::remove_dir_all(target)?;
    }
    Ok(())
}

/// `broken` (BUG-180): the source was recorded as unreadable, so it may stop opening or lose its refs; then the empty
/// repository this create made is removed. An ordinary source with no refs still gives an empty mirror.
fn mirror(source: &str, target: &Path, broken: bool) -> Result<Stats, Stop> {
    let src = match git::open_repository(Path::new(source)) {
        Ok(src) => src,
        Err(e) if broken => {
            remove_if_without_refs(target)?;
            return Err(Stop::Failed(format!(
                "la fuente {source} ya no se abre: {e:#}"
            )));
        }
        Err(e) => return Err(e.into()),
    };
    let dst = git::open_repository(target)?;
    let refs = mirror_refs(&src)?;
    let commits: Vec<Oid> = refs.iter().filter_map(|(_, _, c)| *c).collect();
    let objects: Vec<Oid> = refs
        .iter()
        .filter(|(_, direct, c)| *c != Some(*direct))
        .map(|(_, direct, _)| *direct)
        .collect();
    let mut stats = Stats::default();
    let mut wanted = Vec::new();
    let mut incomplete = 0;
    match pack(&src, &dst, &commits, &objects) {
        Ok(()) => {
            for (name, oid, _) in &refs {
                if set_ref(&dst, name, *oid, &mut stats)? {
                    wanted.push((name.clone(), *oid));
                }
            }
        }
        // A source with missing objects (BUG-4): bring each branch or tag whose history is complete, one at a time,
        // and name the others; the source's whole set is not lost for one broken ref.
        Err(Stop::Failed(e)) if is_missing_object(&e) => {
            for (name, oid, commit) in &refs {
                let one_commit: Vec<Oid> = commit.iter().copied().collect();
                let one_object: Vec<Oid> = if *commit == Some(*oid) {
                    Vec::new()
                } else {
                    vec![*oid]
                };
                match pack(&src, &dst, &one_commit, &one_object) {
                    Ok(()) => {
                        if set_ref(&dst, name, *oid, &mut stats)? {
                            wanted.push((name.clone(), *oid));
                        }
                    }
                    Err(Stop::Failed(e)) if is_missing_object(&e) => {
                        incomplete += 1;
                        stats.conflicts.push(format!(
                            "{name}: la fuente no tiene toda su historia ({e}); no se trae"
                        ));
                    }
                    Err(e) => return Err(e),
                }
            }
        }
        Err(e) => return Err(e),
    }
    if wanted.is_empty() && incomplete > 0 {
        // BUG-10: nothing of the source could be brought. An empty repository left at the target is not the project's
        // place for a later plan (it has none of its commits), so every apply made another `-N` beside it. The empty
        // repository this create made is removed, and the project fails with the reason.
        drop(dst);
        remove_if_without_refs(target)?;
        return Err(Stop::Failed(format!(
            "ninguna de sus {} ramas y etiquetas {}",
            refs.len(),
            crate::plan::NO_COMPLETE_HISTORY
        )));
    }
    if broken && wanted.is_empty() {
        drop(dst);
        remove_if_without_refs(target)?;
        return Err(Stop::Failed(format!(
            "no llegó ninguna rama ni etiqueta de {source}"
        )));
    }
    verify_refs(&dst, &wanted, &mut stats)?;
    stats.detail = if incomplete == 0 {
        format!("{} ramas y etiquetas", refs.len())
    } else {
        format!(
            "{} de {} ramas y etiquetas; {incomplete} con historia incompleta en la fuente",
            refs.len() - incomplete,
            refs.len()
        )
    };
    Ok(stats)
}

/// Whether a libgit2 error says an object the walk needed is absent from the source.
fn is_missing_object(error: &str) -> bool {
    error.contains("object not found")
}

fn set_head(
    source: &str,
    head_ref: Option<&str>,
    target: &Path,
    broken: bool,
) -> Result<Stats, Stop> {
    let dst = git::open_repository(target)?;
    let complete = |r: &str| {
        dst.find_reference(r)
            .and_then(|x| x.peel(ObjectType::Commit))
            .is_ok()
    };
    let mut said = None;
    match head_ref.filter(|r| complete(r)) {
        Some(name) => dst.set_head(name)?,
        None => {
            let src = git::open_repository(Path::new(source))?;
            // The source's HEAD may itself name a commit it does not have (BUG-4): then it is not brought either.
            let oid = src.head().and_then(|h| h.peel_to_commit()).map(|c| c.id());
            if let Ok(oid) = oid.as_ref().copied()
                && dst.find_commit(oid).is_ok()
            {
                dst.set_head_detached(oid)?;
            } else {
                // The source's HEAD was not brought (its history is incomplete, BUG-4): check out a branch that was.
                let first = dst
                    .references()?
                    .flatten()
                    .filter_map(|r| r.name().map(str::to_owned))
                    .filter(|n| n.starts_with("refs/heads/") && complete(n))
                    .min();
                match first {
                    Some(name) => {
                        dst.set_head(&name)?;
                        // An ordinary source with no commit yet is not one whose HEAD is broken.
                        if let Err(e) = &oid
                            && (broken || e.code() != ErrorCode::UnbornBranch)
                        {
                            let short = name.strip_prefix("refs/heads/").unwrap_or(&name);
                            said = Some(format!(
                                "HEAD de {source} no resuelve: el destino queda en {short}"
                            ));
                        }
                    }
                    None => {
                        return Ok(Stats {
                            detail:
                                "sin rama completa que mostrar; el árbol de trabajo queda vacío"
                                    .to_owned(),
                            ..Stats::default()
                        });
                    }
                }
            }
        }
    }
    let mut stats = checkout(target)?;
    stats.conflicts.extend(said);
    Ok(stats)
}

fn checkout(target: &Path) -> Result<Stats, Stop> {
    let dst = git::open_repository(target)?;
    let Err(e) = dst.checkout_head(Some(CheckoutBuilder::new().force())) else {
        return Ok(Stats {
            detail: "árbol de trabajo de HEAD".to_owned(),
            ..Stats::default()
        });
    };
    if !e.message().contains("invalid path") {
        return Err(e.into());
    }
    // BUG-2: a file whose name Windows refuses (a trailing space or dot, a reserved name, a forbidden character) stops
    // libgit2's checkout. The repository keeps it; the working tree gets every other file and the project names it.
    let tree = dst.head()?.peel_to_tree()?;
    let mut valid = Vec::new();
    let mut refused = Vec::new();
    tree.walk(git2::TreeWalkMode::PreOrder, |dir, entry| {
        if entry.kind() == Some(ObjectType::Tree) {
            return git2::TreeWalkResult::Ok;
        }
        let path = format!("{dir}{}", entry.name().unwrap_or(""));
        if path.split('/').any(windows_refuses) {
            refused.push(path);
        } else {
            valid.push(path);
        }
        git2::TreeWalkResult::Ok
    })?;
    let mut co = CheckoutBuilder::new();
    co.force();
    for p in &valid {
        co.path(p);
    }
    dst.checkout_head(Some(&mut co))?;
    Ok(Stats {
        conflicts: refused
            .iter()
            .map(|p| format!("{p}: Windows no acepta este nombre; queda en el repositorio, no en el árbol de trabajo"))
            .collect(),
        detail: format!(
            "árbol de trabajo de HEAD sin {} archivo(s) cuyo nombre Windows no acepta",
            refused.len()
        ),
        ..Stats::default()
    })
}

/// Whether Windows refuses `name` as one path component: a trailing space or dot, a reserved device name (with or
/// without an extension), or a character it does not allow.
fn windows_refuses(name: &str) -> bool {
    if name.is_empty() {
        return false;
    }
    if name.ends_with(' ') || name.ends_with('.') {
        return true;
    }
    if name.chars().any(|c| c < ' ' || "<>:\"|?*\\".contains(c)) {
        return true;
    }
    let stem = name
        .split('.')
        .next()
        .unwrap_or(name)
        .trim_end()
        .to_ascii_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.len() == 4
            && stem.as_bytes()[3].is_ascii_digit()
            && stem.as_bytes()[3] != b'0')
}

/// Copies the files under `from` that `tree_of` put in the commit (no `.git`, none of the skipped folders, no
/// symlinks) into `to`, creating folders.
fn copy_dir(from: &Path, to: &Path, files: &mut usize) -> Result<(), Stop> {
    for entry in fs::read_dir(from)?.flatten() {
        let ft = entry.file_type()?;
        let name = entry.file_name();
        // a submodule's or worktree's `.git` file copied over the target's `.git` folder failed with "Access is
        // denied" (2026-11-14, .scripts/80-D: docsy, kompute, swagger-ui and four more)
        if ft.is_symlink() || git::is_git_entry(&name) {
            continue;
        }
        if ft.is_dir() {
            if git::is_skipped(&name) {
                continue;
            }
            copy_dir(&entry.path(), &to.join(&name), files)?;
        } else if ft.is_file() {
            fs::create_dir_all(to)?;
            let file = to.join(&name);
            // The target is ours: a read-only file left by an earlier attempt must not stop the copy.
            if let Ok(meta) = fs::metadata(&file) {
                let mut perms = meta.permissions();
                if perms.readonly() {
                    #[allow(clippy::permissions_set_readonly_false)]
                    perms.set_readonly(false);
                    fs::set_permissions(&file, perms)?;
                }
            }
            fs::copy(entry.path(), &file)
                .map_err(|e| Stop::Failed(format!("{}: {e}", entry.path().display())))?;
            *files += 1;
        }
    }
    Ok(())
}

/// The working tree of code without history: the files are copied from the folder and the target's index is the
/// commit's tree, so the target is clean. (libgit2's checkout of a large mixed folder stopped on an internal assertion
/// on a real one, `F:_Downloadscroldr`, 2026-11-12.)
fn copy_files(source: &Path, target: &Path) -> Result<Stats, Stop> {
    let dst = git::open_repository(target)?;
    let mut files = 0;
    copy_dir(source, target, &mut files)?;
    let tree = dst.head()?.peel_to_commit()?.tree()?;
    let mut index = dst.index()?;
    index.read_tree(&tree)?;
    index.write()?;
    Ok(Stats {
        detail: format!("{files} archivos copiados al árbol de trabajo"),
        ..Stats::default()
    })
}

/// The commit an [`AddKind::Head`] brings. The source is read again, as for a branch: a `HEAD` still detached that
/// moved on from the planned commit gives the newer one; anywhere else, the planned commit, as a stash does.
fn head_commit(src: &Repository, planned: Oid) -> Result<Oid, git2::Error> {
    src.find_commit(planned)?;
    if src.head_detached()?
        && let Ok(now) = src.head().and_then(|h| h.peel_to_commit())
        && src.graph_descendant_of(now.id(), planned).unwrap_or(false)
    {
        return Ok(now.id());
    }
    Ok(planned)
}

/// The commit a branch add brings: the source is read again, so a branch that moved on since the plan gives its newer
/// commit. A tag gives the planned commit: one that moved no longer leads to it, and nothing else would bring it.
fn branch_commit(src: &Repository, name: &str, planned: Option<&str>) -> Result<Oid, git2::Error> {
    let object = match planned {
        Some(oid) if name.starts_with("refs/tags/") => {
            src.find_object(Oid::from_str(oid)?, None)?
        }
        _ => return Ok(src.find_reference(name)?.peel(ObjectType::Commit)?.id()),
    };
    Ok(object.peel(ObjectType::Commit)?.id())
}

/// Branches, stashes and a detached `HEAD` of one source as refs of the target.
fn import_refs(source: &str, adds: &[&BranchAdd], target: &Path) -> Result<Stats, Stop> {
    let src = git::open_repository(Path::new(source))?;
    let dst = match git::open_repository(target) {
        Ok(dst) => dst,
        Err(e) => {
            // a target libgit2 cannot open because its refs are reftable: the `github` crate writes it
            return match reftable::open(target) {
                Some(repo) => import_refs_reftable(source, adds, &src, &repo),
                None => Err(e.into()),
            };
        }
    };
    let mut wanted = Vec::new();
    let mut advances = Vec::new();
    let mut unreadable = Vec::new();
    // (commit, source ref) of each branch read, to name the ones left out for their history
    let mut source_of: Vec<(Oid, String)> = Vec::new();
    let mut broken_refs: Vec<String> = Vec::new();
    for add in adds {
        let oid = match (&add.kind, &add.source_ref, &add.oid) {
            (AddKind::Branch | AddKind::Advance, Some(r), planned) => {
                // one branch of the source that cannot be read (BUG-3) is named and left out; the rest still go
                match branch_commit(&src, r, planned.as_deref()) {
                    Ok(oid) => {
                        source_of.push((oid, r.clone()));
                        oid
                    }
                    Err(e) => {
                        unreadable.push(format!(
                            "{r}: no se puede leer en la fuente ({e}); no se trae"
                        ));
                        continue;
                    }
                }
            }
            (AddKind::Stash, _, Some(oid)) => {
                let oid = Oid::from_str(oid)?;
                src.find_commit(oid)?;
                oid
            }
            (AddKind::Head, Some(r), Some(oid)) => match head_commit(&src, Oid::from_str(oid)?) {
                Ok(oid) => {
                    source_of.push((oid, r.clone()));
                    oid
                }
                Err(e) => {
                    unreadable.push(format!(
                        "{r}: no se puede leer en la fuente ({e}); no se trae"
                    ));
                    continue;
                }
            },
            _ => {
                return Err(Stop::Failed(format!(
                    "{}: el plan no dice de dónde sale",
                    add.name
                )));
            }
        };
        if add.kind == AddKind::Advance {
            advances.push((*add, oid));
        } else {
            wanted.push((format!("refs/heads/{}", add.name), oid));
        }
    }
    let commits: Vec<Oid> = wanted
        .iter()
        .map(|(_, o)| *o)
        .chain(advances.iter().map(|(_, o)| *o))
        .collect();
    match pack(&src, &dst, &commits, &[]) {
        Ok(()) => {}
        Err(Stop::Failed(e)) if is_missing_object(&e) => {
            // BUG-8: one branch whose history is incomplete in the copy is named and left out; the rest still go,
            // each packed on its own as `mirror` does (BUG-4).
            let mut broken = std::collections::HashSet::new();
            for oid in &commits {
                match pack(&src, &dst, &[*oid], &[]) {
                    Ok(()) => {}
                    Err(Stop::Failed(e)) if is_missing_object(&e) => {
                        broken.insert(*oid);
                    }
                    Err(e) => return Err(e),
                }
            }
            for (name, oid) in &wanted {
                if broken.contains(oid) {
                    unreadable.push(format!(
                        "{name}: la copia no tiene toda su historia; no se trae"
                    ));
                }
            }
            for (add, oid) in &advances {
                if broken.contains(oid) {
                    unreadable.push(format!(
                        "refs/heads/{}: la copia no tiene toda su historia; no avanza",
                        add.name
                    ));
                }
            }
            broken_refs.extend(
                source_of
                    .iter()
                    .filter(|(o, _)| broken.contains(o))
                    .map(|(_, r)| r.clone()),
            );
            wanted.retain(|(_, o)| !broken.contains(o));
            advances.retain(|(_, o)| !broken.contains(o));
        }
        Err(e) => return Err(e),
    }
    let mut stats = Stats {
        conflicts: unreadable,
        ..Stats::default()
    };
    let mut ok = Vec::new();
    for (add, oid) in &advances {
        if let Some(name) = advance(&dst, add, *oid, &mut stats)? {
            ok.push((name, *oid));
        }
    }
    for (name, oid) in &wanted {
        if set_ref(&dst, name, *oid, &mut stats)? {
            ok.push((name.clone(), *oid));
        }
    }
    verify_refs(&dst, &ok, &mut stats)?;
    stats.detail = if advances.is_empty() {
        format!("{} refs de {source}", wanted.len())
    } else {
        format!(
            "{} refs de {source}, {} ramas propias revisadas para avanzar",
            wanted.len(),
            advances.len()
        )
    };
    // the journal names the source refs left out for their history, so a later plan does not ask for them again
    // (BUG-10 for a copy's branches)
    let left: Vec<String> = adds
        .iter()
        .filter_map(|a| a.source_ref.as_deref())
        .filter(|r| broken_refs.iter().any(|b| b == r))
        .map(str::to_owned)
        .collect();
    if !left.is_empty() {
        stats.detail = format!(
            "{}; {}{}",
            stats.detail,
            crate::plan::REFS_WITHOUT_HISTORY,
            left.join(",")
        );
    }
    Ok(stats)
}

/// [`AddKind::Advance`] on a files-backed target. Operator, 2026-11-13: the person's own branch moves forward to `oid`
/// only when `oid` descends from where it is, so nothing of the target is lost; a branch checked out in the target's
/// working tree moves only with no uncommitted changes, and its files move with it. Otherwise `oid` goes to the
/// fallback branch, create-only. Returns the ref written (to read it back), or `None` when nothing was written.
fn advance(
    dst: &Repository,
    add: &BranchAdd,
    oid: Oid,
    stats: &mut Stats,
) -> Result<Option<String>, Stop> {
    let name = format!("refs/heads/{}", add.name);
    let current = match dst.find_reference(&name) {
        Ok(r) => r.target(),
        Err(e) if e.code() == ErrorCode::NotFound => None,
        Err(e) => return Err(e.into()),
    };
    let Some(current) = current else {
        // the branch is gone since the plan: creating it loses nothing
        return Ok(set_ref(dst, &name, oid, stats)?.then_some(name));
    };
    if current == oid || dst.graph_descendant_of(current, oid)? {
        stats.present += 1;
        return Ok(None);
    }
    let why = if dst.graph_descendant_of(oid, current)? {
        let checked_out = !dst.is_bare()
            && dst
                .head()
                .ok()
                .and_then(|h| h.name().map(str::to_owned))
                .is_some_and(|h| h == name);
        if !checked_out {
            dst.reference_matching(
                &name,
                oid,
                true,
                current,
                "organizar: avance (fast-forward)",
            )?;
            stats.written += 1;
            return Ok(Some(name));
        }
        let mut opts = git2::StatusOptions::new();
        opts.include_untracked(false).include_ignored(false);
        if dst.statuses(Some(&mut opts))?.is_empty() {
            let tree = dst.find_commit(oid)?.tree()?;
            let mut co = git2::build::CheckoutBuilder::new();
            co.safe();
            dst.checkout_tree(tree.as_object(), Some(&mut co))?;
            dst.reference_matching(
                &name,
                oid,
                true,
                current,
                "organizar: avance (fast-forward)",
            )?;
            stats.written += 1;
            return Ok(Some(name));
        }
        "está abierta en el destino con cambios sin confirmar"
    } else {
        "las dos tienen commits propios (divergen)"
    };
    let Some(fallback) = add.fallback.as_ref().map(|f| format!("refs/heads/{f}")) else {
        stats
            .conflicts
            .push(format!("{name}: {why}; sin rama de reserva, no se toca"));
        return Ok(None);
    };
    stats
        .conflicts
        .push(format!("{name}: {why}; queda como {fallback}"));
    Ok(set_ref(dst, &fallback, oid, stats)?.then_some(fallback))
}

/// [`import_refs`] for a reftable target: the objects each branch needs are copied into its object store, each ref is
/// created create-only (an existing one at the same commit counts as present) and read back. No reflog is written.
fn import_refs_reftable(
    source: &str,
    adds: &[&BranchAdd],
    src: &Repository,
    dst: &github::git::repository::Repository,
) -> Result<Stats, Stop> {
    let mut wanted = Vec::new();
    let mut unreadable = Vec::new();
    for add in adds {
        let oid = match (&add.kind, &add.source_ref, &add.oid) {
            (AddKind::Branch | AddKind::Advance, Some(r), planned) => {
                // one branch of the source that cannot be read (BUG-3) is named and left out; the rest still go
                match branch_commit(src, r, planned.as_deref()) {
                    Ok(oid) => oid,
                    Err(e) => {
                        unreadable.push(format!(
                            "{r}: no se puede leer en la fuente ({e}); no se trae"
                        ));
                        continue;
                    }
                }
            }
            (AddKind::Stash, _, Some(oid)) => {
                let oid = Oid::from_str(oid)?;
                src.find_commit(oid)?;
                oid
            }
            (AddKind::Head, Some(r), Some(oid)) => match head_commit(src, Oid::from_str(oid)?) {
                Ok(oid) => oid,
                Err(e) => {
                    unreadable.push(format!(
                        "{r}: no se puede leer en la fuente ({e}); no se trae"
                    ));
                    continue;
                }
            },
            _ => {
                return Err(Stop::Failed(format!(
                    "{}: el plan no dice de dónde sale",
                    add.name
                )));
            }
        };
        // a reftable target has no move-forward write yet: an own branch's commit goes to its fallback branch
        let name = match (&add.kind, &add.fallback) {
            (AddKind::Advance, Some(f)) => f,
            _ => &add.name,
        };
        wanted.push((format!("refs/heads/{name}"), oid));
    }
    let done = reftable::import(src, dst, &wanted)?;
    unreadable.extend(done.conflicts);
    Ok(Stats {
        written: done.written,
        present: done.present,
        verified: done.verified,
        conflicts: unreadable,
        detail: format!(
            "{} refs de {source} (destino reftable; {} objetos copiados, {} ya estaban; sin reflog)",
            wanted.len(),
            done.copied,
            done.already
        ),
        ..Stats::default()
    })
}

fn sounding_signature() -> Result<Signature<'static>, Stop> {
    Ok(Signature::now(
        "Sounding Organizar",
        "organizar@sounding.local",
    )?)
}

/// The message of a wip commit: `subject`, and the fingerprint the plan gave as its trailer, so that a later plan
/// knows this work is brought (R-18). Without a fingerprint, the subject alone; so too when the work of `source` is no
/// longer the one the scan read, or cannot be read again, since that fingerprint could name work the commit does not
/// hold: it is brought once more instead. Call it after the commit's tree is made.
fn wip_message(subject: String, source: &str, add: &BranchAdd) -> String {
    let Some(planned) = &add.dirty_hash else {
        return subject;
    };
    let now = git::open_repository(Path::new(source)).and_then(|repo| git::dirty_hash(&repo));
    if !now.is_ok_and(|now| now.as_ref() == Some(planned)) {
        return subject;
    }
    format!(
        "{subject}\n\n{}{planned}\n",
        crate::plan::DIRTY_HASH_TRAILER
    )
}

/// The uncommitted work of a copy as a commit over its HEAD, written only into the target's object database. The
/// copy's working tree is read, never touched.
fn import_wip(source: &str, add: &BranchAdd, target: &Path) -> Result<Stats, Stop> {
    match import_wip_over_head(source, add, target) {
        // BUG-8: an object the copy's HEAD needs is missing (in its tree, its index or its history), even when the
        // target already had the HEAD commit and nothing was packed: the work is kept as one parentless commit of the
        // whole working tree.
        Err(Stop::Failed(e)) if is_missing_object(&e) => {
            let src = git::open_repository(Path::new(source))?;
            let dst = git::open_repository(target)?;
            let workdir = src.workdir().ok_or("la fuente no tiene árbol de trabajo")?;
            import_wip_without_head(source, add, &dst, workdir)
        }
        other => other,
    }
}

fn import_wip_over_head(source: &str, add: &BranchAdd, target: &Path) -> Result<Stats, Stop> {
    let src = git::open_repository(Path::new(source))?;
    let dst = git::open_repository(target)?;
    let workdir = src.workdir().ok_or("la fuente no tiene árbol de trabajo")?;
    let Ok(head) = src.head().and_then(|h| h.peel_to_commit()) else {
        // The copy's HEAD cannot be read (BUG-3: its branch points at nothing): the work is kept as one commit of the
        // whole working tree, without a parent, so that nothing of it depends on the copy's history.
        return import_wip_without_head(source, add, &dst, workdir);
    };
    match pack(&src, &dst, &[head.id()], &[]) {
        Ok(()) => {}
        // BUG-8: the copy's HEAD exists but its history is incomplete: the work is kept as one commit of the whole
        // working tree without a parent, as when the HEAD cannot be read at all.
        Err(Stop::Failed(e)) if is_missing_object(&e) => {
            return import_wip_without_head(source, add, &dst, workdir);
        }
        Err(e) => return Err(e),
    }
    let (tree_id, files, left_out) =
        wip_tree_report(&src, workdir, &dst, &head.tree()?, &|p| dst.blob_path(p))?;
    let mut stats = Stats::default();
    if tree_id == head.tree_id() {
        stats.detail = format!("{}: no hay commit", crate::plan::WIP_WITHOUT_CHANGES);
        return Ok(stats);
    }
    let sig = sounding_signature()?;
    let parent = dst.find_commit(head.id())?;
    let commit = dst.commit(
        None,
        &sig,
        &sig,
        &wip_message(
            format!("wip: cambios sin confirmar en {source}"),
            source,
            add,
        ),
        &dst.find_tree(tree_id)?,
        &[&parent],
    )?;
    let name = format!("refs/heads/{}", add.name);
    let wanted = if set_ref(&dst, &name, commit, &mut stats)? {
        vec![(name, commit)]
    } else {
        Vec::new()
    };
    verify_refs(&dst, &wanted, &mut stats)?;
    stats.detail = format!("{files} archivos sobre {}", head.id());
    if !left_out.is_empty() {
        let summary = left_out_summary(&left_out);
        stats.detail = format!("{}; {summary}", stats.detail);
        stats.notes.push(format!("{source}: {summary}"));
    }
    Ok(stats)
}

/// [`import_wip`] for a copy whose HEAD cannot be read: the whole working tree as a commit without a parent.
fn import_wip_without_head(
    source: &str,
    add: &BranchAdd,
    dst: &Repository,
    workdir: &Path,
) -> Result<Stats, Stop> {
    let mut files = 0usize;
    // BUG-100: with no HEAD there is no committed `.gitignore`; build output and huge files are still left out
    let mut left_out = Some(Vec::new());
    let tree_id = tree_of_in(dst, workdir, workdir, &mut files, &mut left_out)?
        .ok_or("la carpeta no tiene archivos")?;
    let left_out = left_out.unwrap_or_default();
    let sig = sounding_signature()?;
    let commit = dst.commit(
        None,
        &sig,
        &sig,
        &wip_message(
            format!("wip: árbol de trabajo de {source} (su HEAD no se puede leer)"),
            source,
            add,
        ),
        &dst.find_tree(tree_id)?,
        &[],
    )?;
    let mut stats = Stats::default();
    let name = format!("refs/heads/{}", add.name);
    let wanted = if set_ref(dst, &name, commit, &mut stats)? {
        vec![(name, commit)]
    } else {
        Vec::new()
    };
    verify_refs(dst, &wanted, &mut stats)?;
    stats.detail =
        format!("{files} archivos; el HEAD de la fuente no se puede leer, commit sin padre");
    if !left_out.is_empty() {
        let summary = left_out_summary(&left_out);
        stats.detail = format!("{}; {summary}", stats.detail);
        stats.notes.push(format!("{source}: {summary}"));
    }
    Ok(stats)
}

/// A tree of the files under `dir` written into `dst`: no `.git`, none of the skipped folders, no empty folders.
fn tree_of(dst: &Repository, dir: &Path, files: &mut usize) -> Result<Option<Oid>, Stop> {
    tree_of_in(dst, dir, dir, files, &mut None)
}

/// [`tree_of`] below `root`. With `left_out` set, a file that is build output or over [`WIP_BIG`] stays out of the
/// tree and its path relative to `root` is recorded there (BUG-100).
fn tree_of_in(
    dst: &Repository,
    root: &Path,
    dir: &Path,
    files: &mut usize,
    left_out: &mut Option<Vec<String>>,
) -> Result<Option<Oid>, Stop> {
    let mut entries: Vec<_> = fs::read_dir(dir)?.flatten().collect();
    entries.sort_by_key(fs::DirEntry::file_name);
    let mut builder = dst.treebuilder(None)?;
    let mut n = 0;
    for entry in entries {
        let ft = entry.file_type()?;
        let name = entry.file_name();
        // `.git` is never content, as a folder or as the file a submodule or worktree leaves (a git tree refuses
        // the name; journal 2026-11-13: issrc, etcher, gpt-code-clippy failed on it)
        if ft.is_symlink() || git::is_git_entry(&name) {
            continue;
        }
        if ft.is_dir() {
            if git::is_skipped(&name) {
                continue;
            }
            if let Some(sub) = tree_of_in(dst, root, &entry.path(), files, left_out)? {
                builder.insert(&name, sub, 0o040_000)?;
                n += 1;
            }
        } else if ft.is_file() {
            if let Some(out) = left_out.as_mut() {
                let rel = entry
                    .path()
                    .strip_prefix(root)
                    .map(|p| p.to_string_lossy().replace('\\', "/"))
                    .unwrap_or_default();
                let len = entry.metadata().map_or(0, |m| m.len());
                if !rel.is_empty() && is_build_output(&rel, len) {
                    out.push(rel);
                    continue;
                }
            }
            let blob = dst.blob_path(&entry.path())?;
            builder.insert(&name, blob, 0o100_644)?;
            *files += 1;
            n += 1;
        }
    }
    Ok((n > 0).then(|| builder.write()).transpose()?)
}

/// The message of the initial commit [`snapshot`] makes of `source`; a later plan knows by it that a target was made
/// from that folder (BUG-195).
pub(crate) fn snapshot_subject(source: &Path) -> String {
    format!(
        "Commit inicial del código sin historia de {}",
        source.display()
    )
}

/// Code without history: one initial commit of the folder's files on `main`.
fn snapshot(source: &Path, target: &Path) -> Result<Stats, Stop> {
    let dst = git::open_repository(target)?;
    let mut stats = Stats::default();
    if dst.find_reference("refs/heads/main").is_ok() {
        stats.present += 1;
        stats.detail = "main ya existe".to_owned();
        dst.set_head("refs/heads/main")?;
        return Ok(stats);
    }
    let mut files = 0;
    let tree_id = tree_of(&dst, source, &mut files)?.ok_or("la carpeta no tiene archivos")?;
    let mut blobs = 0usize;
    dst.find_tree(tree_id)?
        .walk(git2::TreeWalkMode::PreOrder, |_, e| {
            if e.kind() == Some(ObjectType::Blob) {
                blobs += 1;
            }
            0
        })?;
    if blobs != files {
        return Err(Stop::Failed(format!(
            "verificación: el árbol tiene {blobs} archivos y la carpeta {files}"
        )));
    }
    let sig = sounding_signature()?;
    dst.set_head("refs/heads/main")?;
    dst.commit(
        Some("HEAD"),
        &sig,
        &sig,
        &snapshot_subject(source),
        &dst.find_tree(tree_id)?,
        &[],
    )?;
    stats.written = 1;
    stats.verified = blobs;
    stats.detail = format!("{files} archivos");
    Ok(stats)
}

/// The tree of the work in `src`'s working tree (`workdir`) laid over `head_tree`: what `sounding organize join` commits as a
/// `wip` branch. Blobs and trees are written into `dst`, each blob made by `blob` (`join`: `dst.blob_path`, the file's bytes as they are, since `dst` is not the copy); `keep` passes a handle whose object database has an in-memory
/// backend first, so that judging a copy writes nothing. Also returns how many files were changed or added.
pub(crate) fn wip_tree(
    src: &Repository,
    workdir: &Path,
    dst: &Repository,
    head_tree: &git2::Tree<'_>,
    blob: &dyn Fn(&Path) -> Result<Oid, git2::Error>,
) -> Result<(Oid, usize), git2::Error> {
    wip_tree_report(src, workdir, dst, head_tree, blob).map(|(id, files, _)| (id, files))
}

/// Largest untracked file a wip commit carries (BUG-100).
const WIP_BIG: u64 = 100 * 1024 * 1024;

/// Whether an untracked file of `len` bytes at `rel` is build output or too big to carry in a wip commit: a folder
/// or an extension [`crate::keep::regenerable`] knows, a `.exe`, `.dll` or `.jar`, or a file over [`WIP_BIG`].
pub(crate) fn is_build_output(rel: &str, len: u64) -> bool {
    len > WIP_BIG
        || crate::keep::regenerable(rel)
        || Path::new(rel)
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| {
                ["exe", "dll", "jar"]
                    .iter()
                    .any(|x| e.eq_ignore_ascii_case(x))
            })
}

/// What the step says about the paths a wip tree left out: how many, and at most eight names (a folder once, as
/// `dist/`), then how many more.
fn left_out_summary(paths: &[String]) -> String {
    let mut names: Vec<String> = Vec::new();
    for p in paths {
        let n = p
            .split_once('/')
            .map_or_else(|| p.clone(), |(top, _)| format!("{top}/"));
        if !names.contains(&n) {
            names.push(n);
        }
    }
    let shown: Vec<&str> = names.iter().take(8).map(String::as_str).collect();
    let mut s = format!("fuera: {} ({}", paths.len(), shown.join(", "));
    if names.len() > 8 {
        s.push_str(&format!(", y {} más", names.len() - 8));
    }
    s.push(')');
    s
}

/// One line of a `.gitignore`.
struct IgnoreRule {
    negate: bool,
    dir_only: bool,
    anchored: bool,
    segs: Vec<String>,
}

fn parse_ignore(text: &str) -> Vec<IgnoreRule> {
    text.lines()
        .filter_map(|line| {
            let mut l = line.trim_end().to_owned();
            if l.is_empty() || l.starts_with('#') {
                return None;
            }
            let negate = l.starts_with('!');
            if negate {
                l.remove(0);
            }
            if l.starts_with("\\#") || l.starts_with("\\!") {
                l.remove(0);
            }
            let dir_only = l.ends_with('/');
            let body = l.trim_end_matches('/');
            if body.is_empty() {
                return None;
            }
            let anchored = body.contains('/');
            let body = body.trim_start_matches('/');
            Some(IgnoreRule {
                negate,
                dir_only,
                anchored,
                segs: body.split('/').map(str::to_owned).collect(),
            })
        })
        .collect()
}

impl IgnoreRule {
    /// Whether the rule matches `parts`, a path below the folder the `.gitignore` is in.
    fn matches(&self, parts: &[&str], is_dir: bool) -> bool {
        if self.dir_only && !is_dir {
            return false;
        }
        if self.anchored {
            seg_match(&self.segs, parts)
        } else {
            parts
                .last()
                .zip(self.segs.first())
                .is_some_and(|(name, pat)| glob(pat, name))
        }
    }
}

/// `pat`, a path split in segments with `**` for any number of them, against `parts`.
fn seg_match(pat: &[String], parts: &[&str]) -> bool {
    match pat.split_first() {
        None => parts.is_empty(),
        Some((p, rest)) if p == "**" => (0..=parts.len()).any(|k| seg_match(rest, &parts[k..])),
        Some((p, rest)) => parts
            .split_first()
            .is_some_and(|(head, tail)| glob(p, head) && seg_match(rest, tail)),
    }
}

/// `*` and `?` within one name; a backslash makes the next character literal. Character classes are not read.
fn glob(pat: &str, name: &str) -> bool {
    fn go(p: &[char], t: &[char]) -> bool {
        match p.split_first() {
            None => t.is_empty(),
            Some((&'*', rest)) => (0..=t.len()).any(|k| go(rest, &t[k..])),
            Some((&'?', rest)) => t.split_first().is_some_and(|(_, tail)| go(rest, tail)),
            Some((&'\\', rest)) if !rest.is_empty() => {
                t.first() == Some(&rest[0]) && go(&rest[1..], &t[1..])
            }
            Some((c, rest)) => t.first() == Some(c) && go(rest, t.get(1..).unwrap_or_default()),
        }
    }
    let p: Vec<char> = pat.chars().collect();
    let t: Vec<char> = name.chars().collect();
    go(&p, &t)
}

/// The `.gitignore` files committed in a head tree, read when first needed.
struct HeadIgnore<'a, 'b> {
    repo: &'a Repository,
    tree: &'a git2::Tree<'b>,
    files: BTreeMap<String, Vec<IgnoreRule>>,
}

impl HeadIgnore<'_, '_> {
    fn load(&mut self, dir: &str) {
        if self.files.contains_key(dir) {
            return;
        }
        let path = if dir.is_empty() {
            ".gitignore".to_owned()
        } else {
            format!("{dir}/.gitignore")
        };
        let rules = self
            .tree
            .get_path(Path::new(&path))
            .ok()
            .and_then(|e| self.repo.find_blob(e.id()).ok())
            .map(|b| parse_ignore(&String::from_utf8_lossy(b.content())))
            .unwrap_or_default();
        self.files.insert(dir.to_owned(), rules);
    }

    /// Whether the `.gitignore` files of the head, the root one and those of the folders on the way, ignore `rel`
    /// or a folder above it. The last matching rule of a path wins, as git reads them.
    fn is_ignored(&mut self, rel: &str) -> bool {
        let parts: Vec<&str> = rel.split('/').collect();
        for n in 1..=parts.len() {
            let is_dir = n < parts.len();
            let mut ignored = false;
            for d in 0..n {
                let dir = parts[..d].join("/");
                self.load(&dir);
                for rule in self.files.get(&dir).into_iter().flatten() {
                    if rule.matches(&parts[d..n], is_dir) {
                        ignored = !rule.negate;
                    }
                }
            }
            if ignored {
                return true;
            }
        }
        false
    }
}

/// [`wip_tree`] and the paths it left out (BUG-100): an untracked file, one the head's tree does not hold, stays
/// out when the head's own `.gitignore` ignores it, when it is build output or when it is over [`WIP_BIG`]. A
/// tracked file that changed is always carried.
pub(crate) fn wip_tree_report(
    src: &Repository,
    workdir: &Path,
    dst: &Repository,
    head_tree: &git2::Tree<'_>,
    blob: &dyn Fn(&Path) -> Result<Oid, git2::Error>,
) -> Result<(Oid, usize, Vec<String>), git2::Error> {
    let mut ignore = HeadIgnore {
        repo: src,
        tree: head_tree,
        files: BTreeMap::new(),
    };
    let mut left_out: Vec<String> = Vec::new();
    let mut tree_index = git2::Index::new()?;
    tree_index.read_tree(head_tree)?;
    let mut opts = StatusOptions::new();
    opts.include_untracked(true)
        .recurse_untracked_dirs(true)
        .include_ignored(false);
    let mut files = 0usize;
    for entry in src.statuses(Some(&mut opts))?.iter() {
        let Some(rel) = entry.path() else { continue };
        let full = workdir.join(rel);
        let meta = fs::symlink_metadata(&full);
        let gone = entry.status().contains(Status::WT_DELETED)
            || meta
                .as_ref()
                .is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound);
        if gone {
            let _ = tree_index.remove_path(Path::new(rel));
            continue;
        }
        let Ok(meta) = meta else { continue };
        if meta.is_dir() {
            // A submodule that moved to another commit is a change of this repository: its gitlink takes the commit
            // the submodule's folder is at. Changes inside a submodule are the submodule's own (its repository is
            // indexed on its own), and an untracked folder is left to its own repository too.
            if let Some(e) = tree_index.get_path(Path::new(rel), 0)
                && e.mode == 0o160_000
                && let Some(at) = git::open_repository(&full)
                    .ok()
                    .and_then(|r| r.head().ok().and_then(|h| h.target()))
                && at != e.id
            {
                let moved = IndexEntry {
                    ctime: IndexTime::new(0, 0),
                    mtime: IndexTime::new(0, 0),
                    dev: 0,
                    ino: 0,
                    mode: 0o160_000,
                    uid: 0,
                    gid: 0,
                    file_size: 0,
                    id: at,
                    flags: e.flags,
                    flags_extended: 0,
                    path: e.path.clone(),
                };
                tree_index.add(&moved)?;
                files += 1;
            }
            continue;
        }
        if !meta.is_file() {
            continue;
        }
        if tree_index.get_path(Path::new(rel), 0).is_none()
            && (is_build_output(rel, meta.len()) || ignore.is_ignored(rel))
        {
            left_out.push(rel.to_owned());
            continue;
        }
        let id = blob(&full)?;
        let mode = tree_index
            .get_path(Path::new(rel), 0)
            .map_or(0o100_644, |e| e.mode);
        tree_index.add(&IndexEntry {
            ctime: IndexTime::new(0, 0),
            mtime: IndexTime::new(0, 0),
            dev: 0,
            ino: 0,
            mode,
            uid: 0,
            gid: 0,
            file_size: u32::try_from(meta.len()).unwrap_or(u32::MAX),
            id,
            flags: u16::try_from(rel.len().min(0x0FFF)).unwrap_or(0x0FFF),
            flags_extended: 0,
            path: rel.as_bytes().to_vec(),
        })?;
        files += 1;
    }
    let tree_id = tree_index.write_tree_to(dst)?;
    Ok((tree_id, files, left_out))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use git2::{Error, ErrorClass, ErrorCode};

    use super::init_failure;

    #[test]
    fn a_folder_of_another_account_is_named_with_the_two_ways_out() {
        let e = Error::new(
            ErrorCode::Owner,
            ErrorClass::Config,
            "repository path is not owned by current user",
        );
        let text = init_failure(&e, Path::new(r"C:\mi casa\org\repo"), Some("ana"));
        assert!(text.starts_with(r"C:\mi casa\org\repo es de otra cuenta de Windows, no de ana:"));
        assert!(
            text.contains("`git config --global --add safe.directory \"C:/mi casa/org/repo\"`")
        );
        assert!(text.contains("tomar la propiedad de la carpeta"));
        assert!(!text.contains("not owned by current user"));
    }

    #[test]
    fn any_other_init_error_keeps_its_own_text() {
        let e = Error::new(ErrorCode::Locked, ErrorClass::Os, "disco lleno");
        let text = init_failure(&e, Path::new(r"C:\casa\org\repo"), Some("ana"));
        assert_eq!(text, e.to_string());
    }
}
