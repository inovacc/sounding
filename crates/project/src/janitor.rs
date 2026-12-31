//! The branch janitor (operator, 2026-11-14: *"evitar el blast radius que yo tengo con tantas branches, workstreams"*):
//! per repository, which branches the base already holds, which its remote holds in full, which lost their upstream,
//! which went stale, the copies Organizar brought, and the worktrees whose folder or record is gone. It reads;
//! [`sweep`] removes the branches of the classes the caller names (the merged ones always), writing each tip to
//! `sounding-janitor.log` first, and the worktree records that point nowhere. [`rename_master`] gives `master` the name
//! `main`.

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use git2::{BranchType, Config, Oid, Repository};
use serde::Serialize;

use crate::ProjectError;
use crate::worktree::{BaseSource, base_choice, list};

/// One branch the janitor names, with its last commit's time (seconds since the epoch).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BranchNote {
    pub name: String,
    pub last_commit: i64,
    /// Commits the base lacks.
    pub ahead: usize,
    /// The tip commit id, hex.
    pub tip: String,
}

/// What one repository holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Janitor {
    pub repo: PathBuf,
    pub base: String,
    /// How the base was chosen; without a trunk ([`BaseSource::is_trunk`]) [`sweep`] deletes only merged branches.
    pub base_source: BaseSource,
    pub branches: usize,
    /// Branches the base holds, checked out nowhere: deleting them loses nothing.
    pub merged: Vec<BranchNote>,
    /// Branches the base lacks whose upstream remote branch holds every commit of theirs, checked out nowhere: the
    /// remote recreates them.
    pub pushed: Vec<BranchNote>,
    /// Branches whose upstream branch no longer exists on the remote they track.
    pub gone: Vec<BranchNote>,
    /// Branches the base does not hold whose last commit is older than the stale age.
    pub stale: Vec<BranchNote>,
    /// Branches a worktree has checked out that the base holds or that their remote holds whole, with which of the two
    /// (`ya en la base`, `respaldada en su remoto`): the sweep leaves them while the worktree has them (wave 6 item
    /// 6.3, BUG-138).
    pub in_use: Vec<(BranchNote, String)>,
    /// Every other branch that is not the base or a copy: recent, neither in the base nor fully on a remote.
    pub recent: Vec<BranchNote>,
    /// `copia/*` branches Organizar brought from other copies.
    pub copies: usize,
    pub worktrees: usize,
    /// Worktrees git lists whose folder is gone.
    pub missing_worktrees: Vec<String>,
    /// Worktrees whose folder is empty (a removal that failed half way left it; git's record is prunable): [`sweep`]
    /// removes the folder and the record. Not counted in `worktrees`.
    pub leftover_worktrees: Vec<String>,
    /// Folders of `.git/worktrees` with no `gitdir` file: git does not list them, and they still block branches.
    pub broken_worktrees: Vec<String>,
    /// Linked worktree records whose branch could be read neither through git nor from their `HEAD` file: [`sweep`]
    /// deletes no branch while one exists.
    pub unreadable_worktrees: Vec<String>,
}

impl Janitor {
    /// The branches and worktrees beyond the base that the person has to keep in mind: every branch but the base and
    /// the copies, plus every worktree.
    #[must_use]
    pub fn blast_radius(&self) -> usize {
        self.branches.saturating_sub(1 + self.copies) + self.worktrees
    }
}

/// What a linked worktree's `HEAD` file says.
enum HeadFile {
    Branch(String),
    Detached,
    Unknown,
}

fn read_head_file(common: &Path, name: &str) -> HeadFile {
    let Ok(text) = fs::read_to_string(common.join("worktrees").join(name).join("HEAD")) else {
        return HeadFile::Unknown;
    };
    let text = text.trim();
    if let Some(b) = text
        .strip_prefix("ref: refs/heads/")
        .filter(|b| !b.is_empty())
    {
        return HeadFile::Branch(b.to_owned());
    }
    if matches!(text.len(), 40 | 64) && text.bytes().all(|c| c.is_ascii_hexdigit()) {
        return HeadFile::Detached;
    }
    HeadFile::Unknown
}

/// The folders of `<commondir>/worktrees`, sorted.
fn worktree_records(common: &Path) -> Vec<String> {
    let mut out: Vec<String> = fs::read_dir(common.join("worktrees"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    out.sort();
    out
}

/// The branches checked out in the main checkout or a worktree: what git lists, plus what every worktree record's
/// `HEAD` file names (a worktree git cannot open still holds its branch).
pub(crate) fn checked_out(repo: &Repository) -> Vec<String> {
    let mut out: Vec<String> = head_branch(repo).into_iter().collect();
    out.extend(linked_checked_out(repo));
    out
}

/// The local branch `HEAD` of the main checkout names (also when it has no commit yet); `None` when detached.
fn head_branch(repo: &Repository) -> Option<String> {
    repo.find_reference("HEAD")
        .ok()?
        .symbolic_target()?
        .strip_prefix("refs/heads/")
        .map(str::to_owned)
}

/// The branches checked out in linked worktrees: what git lists, plus what every record's `HEAD` file names.
fn linked_checked_out(repo: &Repository) -> Vec<String> {
    let mut out = Vec::new();
    for f in list(repo).unwrap_or_default() {
        if let Some(b) = f.branch {
            out.push(b);
        }
    }
    for name in worktree_records(repo.commondir()) {
        if let HeadFile::Branch(b) = read_head_file(repo.commondir(), &name) {
            out.push(b);
        }
    }
    out
}

/// Linked worktree records (with a `gitdir` file) whose branch git does not give and whose `HEAD` file neither names a
/// branch nor holds a commit id.
fn unreadable_worktree_records(repo: &Repository) -> Vec<String> {
    let common = repo.commondir();
    let listed: Vec<String> = list(repo)
        .unwrap_or_default()
        .into_iter()
        .filter(|f| f.branch.is_some())
        .map(|f| f.name)
        .collect();
    worktree_records(common)
        .into_iter()
        .filter(|n| common.join("worktrees").join(n).join("gitdir").exists())
        .filter(|n| !listed.contains(n))
        .filter(|n| matches!(read_head_file(common, n), HeadFile::Unknown))
        .collect()
}

/// Worktree records WITHOUT a `gitdir` file whose `HEAD` file neither names a branch nor holds a commit id. git lists
/// none of them, and the linked checkout such a record belonged to may still stand on disk, on a branch nothing can
/// name. A subset of [`broken_worktree_records`]; [`sweep`] removes these records as it removes every broken one.
fn headless_broken_records(common: &Path) -> Vec<String> {
    broken_worktree_records(common)
        .into_iter()
        .filter(|n| matches!(read_head_file(common, n), HeadFile::Unknown))
        .collect()
}

/// Why an act that must know which branch every linked worktree holds cannot go on, when it cannot: a record of
/// [`unreadable_worktree_records`] or of [`headless_broken_records`] may hold the very branch the act would move or
/// rename. Names every such record. Only [`rename_master`], [`sync_main`] and [`adopt`] ask this; what [`inspect`]
/// reports and what [`sweep`] removes do not change with it.
fn unreadable_refusal(repo: &Repository) -> Option<String> {
    let mut why = Vec::new();
    let unreadable = unreadable_worktree_records(repo);
    if !unreadable.is_empty() {
        why.push(format!(
            "el worktree {} no se puede leer: no se sabe qué rama tiene",
            unreadable.join(", ")
        ));
    }
    let headless = headless_broken_records(repo.commondir());
    if !headless.is_empty() {
        why.push(format!(
            "el registro de worktree {} no tiene gitdir ni un HEAD legible: no se sabe qué rama tiene (--sweep quita ese registro)",
            headless.join(", ")
        ));
    }
    (!why.is_empty()).then(|| why.join("; "))
}

/// The remote-tracking reference the upstream of `name` names, when one is configured.
fn upstream_ref(cfg: &Config, name: &str) -> Option<String> {
    let remote = cfg.get_string(&format!("branch.{name}.remote")).ok()?;
    let merge = cfg.get_string(&format!("branch.{name}.merge")).ok()?;
    let short = merge.strip_prefix("refs/heads/")?;
    (remote != ".").then(|| format!("refs/remotes/{remote}/{short}"))
}

/// Whether the remote-tracking reference `name` holds commit `tip`: it is at it or a descendant of it.
fn remote_holds(repo: &Repository, remote_ref: &str, tip: Oid) -> bool {
    repo.find_reference(remote_ref)
        .ok()
        .and_then(|r| r.peel_to_commit().ok())
        .is_some_and(|c| c.id() == tip || repo.graph_descendant_of(c.id(), tip).unwrap_or(false))
}

/// How the local branch `name` stands on its remote: whether its remote branch holds its tip, and whether it names a
/// remote branch that no longer exists. `(false, false)` for a branch with no remote branch configured.
pub(crate) fn on_remote(repo: &Repository, name: &str) -> (bool, bool) {
    let Some(upstream) = repo.config().ok().and_then(|c| upstream_ref(&c, name)) else {
        return (false, false);
    };
    let gone = repo.find_reference(&upstream).is_err();
    let pushed = tip_of(repo, name).is_some_and(|tip| remote_holds(repo, &upstream, tip));
    (pushed, gone)
}

/// Whether the remote holds the tip of the local branch `name`: by its upstream, or by `origin/<name>` for a branch
/// pushed without `-u`, which has none (BUG-212).
pub(crate) fn origin_holds(repo: &Repository, name: &str) -> bool {
    on_remote(repo, name).0
        || tip_of(repo, name)
            .is_some_and(|tip| remote_holds(repo, &format!("refs/remotes/origin/{name}"), tip))
}

/// Folders of `<commondir>/worktrees` without a `gitdir` file.
fn broken_worktree_records(common: &Path) -> Vec<String> {
    let mut out: Vec<String> = fs::read_dir(common.join("worktrees"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir() && !e.path().join("gitdir").exists())
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    out.sort();
    out
}

/// Reads the branches and worktrees of `path`; a branch is stale when unmerged and its last commit is older than
/// `stale_days` before `now` (seconds since the epoch).
///
/// # Errors
/// Fails when `path` is not a repository or its branches cannot be read.
pub fn inspect(path: &Path, stale_days: i64, now: i64) -> Result<Janitor, ProjectError> {
    let repo = crate::worktree::main_repository(path)?;
    let (base, base_source) = base_choice(&repo);
    let base_tip = judged_tip(&repo, &base);
    let busy = checked_out(&repo);
    let cfg = repo.config()?;
    let mut j = Janitor {
        repo: repo.workdir().unwrap_or_else(|| repo.path()).to_path_buf(),
        base: base.clone(),
        base_source,
        branches: 0,
        merged: Vec::new(),
        pushed: Vec::new(),
        gone: Vec::new(),
        stale: Vec::new(),
        in_use: Vec::new(),
        recent: Vec::new(),
        copies: 0,
        worktrees: 0,
        missing_worktrees: Vec::new(),
        leftover_worktrees: Vec::new(),
        broken_worktrees: broken_worktree_records(repo.commondir()),
        unreadable_worktrees: unreadable_worktree_records(&repo),
    };
    for b in repo.branches(Some(BranchType::Local))? {
        let (b, _) = b?;
        let Some(name) = b.name().ok().flatten().map(str::to_owned) else {
            continue;
        };
        j.branches += 1;
        if name == base {
            continue;
        }
        if name.starts_with("copia/") {
            j.copies += 1;
            continue;
        }
        let Ok(tip) = b.get().peel_to_commit() else {
            continue;
        };
        let (merged, ahead) = match base_tip {
            Some(bt) => (
                bt == tip.id() || repo.graph_descendant_of(bt, tip.id()).unwrap_or(false),
                repo.graph_ahead_behind(tip.id(), bt).map_or(0, |(a, _)| a),
            ),
            None => (false, 0),
        };
        let note = BranchNote {
            name: name.clone(),
            last_commit: tip.time().seconds(),
            ahead,
            tip: tip.id().to_string(),
        };
        let remote_ref = upstream_ref(&cfg, &name);
        // an upstream configured whose remote-tracking branch is gone
        let gone = remote_ref
            .as_deref()
            .is_some_and(|r| repo.find_reference(r).is_err());
        if gone {
            j.gone.push(note.clone());
        }
        let is_busy = busy.contains(&name);
        let mut listed = gone;
        if merged {
            if is_busy {
                j.in_use.push((note.clone(), "ya en la base".to_owned()));
            } else {
                j.merged.push(note.clone());
            }
            listed = true;
        } else {
            if remote_ref
                .as_deref()
                .is_some_and(|r| remote_holds(&repo, r, tip.id()))
            {
                if is_busy {
                    j.in_use
                        .push((note.clone(), "respaldada en su remoto".to_owned()));
                } else {
                    j.pushed.push(note.clone());
                }
                listed = true;
            }
            if now - tip.time().seconds() > stale_days * 86_400 {
                j.stale.push(note.clone());
                listed = true;
            }
        }
        if !listed {
            j.recent.push(note);
        }
    }
    for f in list(&repo)? {
        if f.leftover {
            j.leftover_worktrees.push(f.name);
            continue;
        }
        j.worktrees += 1;
        if f.missing {
            j.missing_worktrees.push(f.name);
        }
    }
    Ok(j)
}

/// The classes of unmerged branch [`sweep`] may delete besides the merged ones, which always go.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SweepClasses {
    pub pushed: bool,
    pub gone: bool,
    pub stale: bool,
    /// Not a class: before a branch whose tip the base does not hold is deleted, its tip is kept as the lightweight
    /// tag `archive/<branch>` (see [`Swept::archived_tags`]). A branch the base holds gets no tag.
    pub archive: bool,
}

/// One branch [`sweep`] deleted, with the commit it pointed at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Deleted {
    pub name: String,
    pub tip: String,
    /// `merged`, `pushed`, `gone`, `stale` or `named`.
    pub class: String,
}

/// Something [`sweep`] could not do; the sweep went on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Failure {
    pub what: String,
    pub error: String,
}

/// What [`sweep`] removed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Swept {
    pub deleted_branches: Vec<String>,
    pub deleted: Vec<Deleted>,
    pub pruned_worktrees: Vec<String>,
    pub failed: Vec<Failure>,
    /// Set when classes were asked for and the repository has no trunk, so only the merged branches were swept.
    pub skipped_classes: Option<String>,
    /// Branches of the unmerged classes left alone for their name (see [`KEPT_PREFIXES`]).
    pub kept_archives: Vec<String>,
    /// The tags (`archive/<branch>`) that keep the tip of a deleted branch the base did not hold; only with
    /// [`SweepClasses::archive`] or the `archive` of [`sweep_named`].
    pub archived_tags: Vec<String>,
    /// One line per deleted branch whose configuration (`branch.<name>.*`) could not be read or removed; the branch
    /// is gone all the same.
    pub config_left: Vec<String>,
}

/// Name prefixes of branches kept as archives: never deleted as `pushed`, `gone` or `stale` (as `merged` they go,
/// nothing is lost).
pub const KEPT_PREFIXES: [&str; 4] = ["archive/", "wip/", "backup/", "snapshot/"];

/// Said in [`Swept::skipped_classes`].
pub const NO_TRUNK: &str = "sin rama troncal (origin/HEAD, main o master): solo las integradas";

/// Clears the read-only attribute on `dir` and every directory under it (a read-only folder makes git's own
/// `rmdir` fail on Windows). Links (symlinks, junctions, any other reparse point) are neither followed nor changed:
/// every directory is checked with `worktree::is_real_dir` before it is entered.
fn clear_readonly(dir: &Path) {
    if !crate::worktree::is_real_dir(dir) {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    set_writable(dir);
    for e in rd.flatten() {
        if e.file_type().is_ok_and(|t| t.is_dir() && !t.is_symlink()) {
            clear_readonly(&e.path());
        }
    }
}

#[allow(
    clippy::permissions_set_readonly_false,
    reason = "the attribute is a Windows one; the folders belong to the repository being cleaned"
)]
fn set_writable(p: &Path) {
    if let Ok(m) = fs::metadata(p) {
        let mut perm = m.permissions();
        if perm.readonly() {
            perm.set_readonly(false);
            let _ = fs::set_permissions(p, perm);
        }
    }
}

/// Deletes the local branch `name` only while it still stands on `tip`, the commit the sweep judged: the branch is
/// looked up by name twice (the second time after clearing the read-only folders), and at each look-up one found on
/// another commit is left where it is (BUG-177 e).
///
/// # Errors
/// The reason the branch stays, in the words the answer shows: it moved, or git's own message.
fn delete_branch(repo: &Repository, common: &Path, name: &str, tip: Oid) -> Result<(), String> {
    if let Ok(mut b) = repo.find_branch(name, BranchType::Local)
        && delete_on_tip(&mut b, name, tip)?.is_ok()
    {
        return Ok(());
    }
    clear_ref_dirs(common);
    match repo.find_branch(name, BranchType::Local) {
        Ok(mut b) => delete_on_tip(&mut b, name, tip)?.map_err(|e| e.message().to_owned()),
        // only a branch that is not there counts as gone; one that cannot be read may still exist
        Err(e) if e.code() == git2::ErrorCode::NotFound => Ok(()),
        Err(e) => Err(e.message().to_owned()),
    }
}

/// `Branch::delete` on `b`, the branch found as `name`, when its reference still points at `tip`. The outer error is
/// the reason a branch that moved stays; the inner result is git's answer to the deletion.
fn delete_on_tip(
    b: &mut git2::Branch<'_>,
    name: &str,
    tip: Oid,
) -> Result<Result<(), git2::Error>, String> {
    let now = b.get().target();
    if now == Some(tip) {
        return Ok(b.delete());
    }
    let new = now.map_or_else(|| "otra referencia".to_owned(), |o| o.to_string());
    Err(format!(
        "la rama {name} se movió mientras se barría (ahora en {new}): se queda"
    ))
}

/// Clears the read-only attribute under the folders of `common` a branch deletion writes in.
fn clear_ref_dirs(common: &Path) {
    for sub in [
        &["refs", "heads"][..],
        &["logs", "refs", "heads"][..],
        &["worktrees"][..],
    ] {
        clear_readonly(&sub.iter().fold(common.to_path_buf(), |p, s| p.join(s)));
    }
}

/// Deletes the local branch `name`, whose tip is `tip`. With `archive`, the tip is first kept as the lightweight tag
/// `archive/<name>`: the tag is written, read back and checked against `tip`, and only then the branch goes. A tag of
/// that name already on `tip` is taken as it is; one on another commit, one that cannot be written or one that does
/// not check leaves the branch where it is. The branch is then removed by [`delete_locked`], with the tag and the
/// branch both locked and read again: a tag that changed or a branch that moved off `tip` leaves the branch, and so
/// does a lock another process holds; what remains is only a process that ignores git's lock files. The branch's
/// configuration (`branch.<name>.*`) goes with it. Without `archive` the branch is deleted by [`delete_branch`], only
/// while it is still on `tip`. Either way, the reflog file of a branch that went is removed
/// ([`forget_branch_reflog`]). Returns the tag (`archive/<name>`) when one keeps the tip, and the line of
/// [`forget_branch_config`] when the configuration of the deleted branch stayed.
///
/// # Errors
/// The reason the branch stays, in the words the answer shows.
fn archive_then_delete(
    repo: &Repository,
    common: &Path,
    name: &str,
    tip: Oid,
    archive: bool,
) -> Result<(Option<String>, Option<String>), String> {
    let done = delete_judged(repo, common, name, tip, archive)?;
    forget_branch_reflog(common, name);
    Ok(done)
}

/// Removes what is left of the reflog of the deleted branch `name`: the file `<common>/logs/refs/heads/<name>`, which
/// a reference removed in a transaction leaves behind (seen 2026-12-22 after an `--archive` deletion), and then its
/// parent folders while they are empty, never `<common>/logs/refs/heads` itself. What cannot be removed is left: the
/// branch is gone either way.
fn forget_branch_reflog(common: &Path, name: &str) {
    let heads = common.join("logs").join("refs").join("heads");
    let file = name.split('/').fold(heads.clone(), |p, s| p.join(s));
    let _ = fs::remove_file(&file);
    let mut dir = file.parent();
    while let Some(d) = dir.filter(|d| *d != heads && d.starts_with(&heads)) {
        // a folder that still holds something is not removed, and the walk ends there
        if fs::remove_dir(d).is_err() {
            break;
        }
        dir = d.parent();
    }
}

/// The deletion [`archive_then_delete`] describes, without its tail.
fn delete_judged(
    repo: &Repository,
    common: &Path,
    name: &str,
    tip: Oid,
    archive: bool,
) -> Result<(Option<String>, Option<String>), String> {
    if !archive {
        return delete_branch(repo, common, name, tip).map(|()| (None, None));
    }
    let tag = format!("archive/{name}");
    let full = format!("refs/tags/{tag}");
    let at = |r: git2::Reference<'_>| r.peel_to_commit().map(|c| c.id());
    match repo.find_reference(&full).map(at) {
        Ok(Ok(have)) if have == tip => {}
        Ok(Ok(_)) => {
            return Err(format!(
                "ya hay una etiqueta {tag} en otro commit: la rama se queda"
            ));
        }
        Ok(Err(e)) => {
            return Err(format!(
                "la etiqueta {tag} que ya existe no se puede leer ({}): la rama se queda",
                e.message()
            ));
        }
        Err(e) if e.code() == git2::ErrorCode::NotFound => {
            if let Err(e) = repo.reference(&full, tip, false, "sounding janitor: archive") {
                return Err(format!(
                    "no se pudo escribir la etiqueta {tag} ({}): la rama se queda",
                    e.message()
                ));
            }
        }
        Err(e) => {
            return Err(format!(
                "la etiqueta {tag} no se puede leer ({}): la rama se queda",
                e.message()
            ));
        }
    }
    // read back: the branch goes only when the tag is there, on its tip
    if repo.find_reference(&full).and_then(at).ok() != Some(tip) {
        return Err(format!(
            "la etiqueta {tag} no apunta a {tip}: la rama se queda"
        ));
    }
    // a bare reference removal does not refuse a checked-out branch as `Branch::delete` does: the callers skip those
    // before they come here, and this keeps it true for one checked out since they looked
    if checked_out(repo).iter().any(|b| b == name) {
        return Err(format!(
            "está en un checkout o worktree: la rama se queda (la etiqueta {tag} guarda su commit {tip})"
        ));
    }
    let done = match delete_locked(repo, name, tip) {
        // the lock or the removal failed: as in `delete_branch`, once more after clearing the read-only folders
        Err(_) => {
            clear_ref_dirs(common);
            delete_locked(repo, name, tip)
        }
        r => r,
    };
    match done {
        Ok(Ok(())) => Ok((Some(tag), forget_branch_config(repo, name))),
        Ok(Err(why)) => Err(why),
        Err(e) => Err(format!(
            "{} (la etiqueta {tag} guarda su commit {tip})",
            e.message()
        )),
    }
}

/// The commit the reference `refname` points at, through an annotated tag too.
fn commit_of(repo: &Repository, refname: &str) -> Result<Oid, git2::Error> {
    Ok(repo.find_reference(refname)?.peel_to_commit()?.id())
}

/// Removes the local branch `name` under git's own reference locks: `refs/tags/archive/<name>` and
/// `refs/heads/<name>` are both locked in one transaction, then both are read again, and the branch is removed only
/// when the tag and the branch are on `tip`. Only the branch's removal is queued; the tag is locked and left as it
/// is. The outer error is git's (a lock another process holds, a removal that failed): nothing was removed. The inner
/// one is the reason the branch stays: the tag is no longer on `tip`, or the branch moved. A branch that is not there
/// any more counts as gone, the tag being on `tip`. Every lock is released when the transaction is committed or
/// dropped. What remains is only a process that ignores git's lock files.
///
/// Under the locks the branch is also looked for again in the main checkout and the worktrees ([`checked_out`]), and
/// one checked out since the caller looked stays (BUG-177 a). This narrows the window and does not close it:
/// `git switch` takes no lock on the branch reference, so a checkout made between this look and the removal is not
/// seen.
fn delete_locked(
    repo: &Repository,
    name: &str,
    tip: Oid,
) -> Result<Result<(), String>, git2::Error> {
    let tag = format!("archive/{name}");
    let tag_ref = format!("refs/tags/{tag}");
    let branch_ref = format!("refs/heads/{name}");
    let mut tx = repo.transaction()?;
    tx.lock_ref(&tag_ref)?;
    tx.lock_ref(&branch_ref)?;
    if commit_of(repo, &tag_ref).ok() != Some(tip) {
        return Ok(Err(format!(
            "la etiqueta {tag} cambió mientras se borraba la rama: la rama se queda"
        )));
    }
    match commit_of(repo, &branch_ref) {
        Ok(now) if now == tip => {}
        Ok(now) => {
            return Ok(Err(format!(
                "la rama {name} se movió mientras se guardaba (ahora en {now}): se queda; la etiqueta {tag} guarda {tip}"
            )));
        }
        // only a branch that is not there counts as gone
        Err(e) if e.code() == git2::ErrorCode::NotFound => return Ok(Ok(())),
        Err(e) => return Err(e),
    }
    if checked_out(repo).iter().any(|b| b == name) {
        return Ok(Err(format!(
            "está en un checkout o worktree: la rama se queda (la etiqueta {tag} guarda su commit {tip})"
        )));
    }
    tx.remove(&branch_ref)?;
    tx.commit()?;
    Ok(Ok(()))
}

/// Removes the configuration of the deleted branch `name` (`branch.<name>.*` of the repository's own file), which
/// `Branch::delete` removes and a bare reference removal leaves. What cannot be read or removed is left, since the
/// branch is gone either way, and is returned as one line that says so with the first reason.
fn forget_branch_config(repo: &Repository, name: &str) -> Option<String> {
    let left = |e: git2::Error| {
        format!(
            "la configuración de {name} no se pudo quitar: {}",
            e.message()
        )
    };
    let mut cfg = match repo
        .config()
        .and_then(|c| c.open_level(git2::ConfigLevel::Local))
    {
        Ok(cfg) => cfg,
        Err(e) => return Some(left(e)),
    };
    let prefix = format!("branch.{name}.");
    let mut keys: Vec<String> = Vec::new();
    let mut failed = None;
    match cfg.entries(None) {
        Ok(mut entries) => {
            while let Some(entry) = entries.next() {
                match entry {
                    Ok(entry) => {
                        if let Some(key) = entry.name()
                            && key.starts_with(&prefix)
                            && !keys.iter().any(|k| k == key)
                        {
                            keys.push(key.to_owned());
                        }
                    }
                    Err(e) => {
                        failed = Some(left(e));
                        break;
                    }
                }
            }
        }
        Err(e) => failed = Some(left(e)),
    }
    for key in keys {
        if let Err(e) = cfg.remove_multivar(&key, ".*") {
            failed.get_or_insert_with(|| left(e));
        }
    }
    failed
}

/// Appends `{now}\t{sha}\t{class}\t{field}` to `<commondir>/sounding-janitor.log`. Every act of the janitor calls this
/// first, and an act whose line cannot be written does not happen. The one class written after an act's own line is
/// `worktree-refused`: the removal that `worktree` line announced was refused at the last check and did not happen.
pub(crate) fn write_log(
    common: &Path,
    now: i64,
    sha: &str,
    class: &str,
    field: &str,
) -> std::io::Result<()> {
    let line = format!("{now}\t{sha}\t{class}\t{field}\n");
    fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(common.join("sounding-janitor.log"))
        .and_then(|mut f| f.write_all(line.as_bytes()))
}

fn fail(out: &mut Swept, what: String, error: String) {
    out.failed.push(Failure { what, error });
}

fn collect<'a>(c: &mut Vec<(&'a str, &'static str)>, notes: &'a [BranchNote], class: &'static str) {
    for n in notes {
        if !c.iter().any(|(x, _)| *x == n.name) {
            c.push((n.name.as_str(), class));
        }
    }
}

fn plain_name(name: &str) -> bool {
    !name.is_empty() && !name.contains(['/', '\\']) && name != ".." && name != "."
}

/// Cleans the worktree records, then deletes the branches `inspect` found: the merged ones, plus the classes named in
/// `what`. Never the base, a branch named `main`, a branch checked out anywhere or a `copia/*` branch. Each branch is
/// checked again just before it goes, and its tip is appended to `<commondir>/sounding-janitor.log` first as
/// `{now}\t{tip}\t{class}\t{name}`; a branch whose line cannot be written stays. Without a trunk in the repository
/// (`base_source`) only the merged branches go; a name under [`KEPT_PREFIXES`] is never deleted as pushed, gone or
/// stale; a worktree record git cannot read stops every deletion. A failure on one branch or record is
/// reported in [`Swept::failed`] and the sweep goes on.
///
/// # Errors
/// Fails when the repository or the base branch cannot be read.
pub fn sweep(
    path: &Path,
    found: &Janitor,
    what: SweepClasses,
    now: i64,
) -> Result<Swept, ProjectError> {
    let repo = crate::worktree::main_repository(path)?;
    let common = repo.commondir().to_path_buf();
    let base_tip = judged_tip(&repo, &found.base)
        .ok_or_else(|| git2::Error::from_str("la rama base no se puede leer"))?;
    let mut out = Swept {
        deleted_branches: Vec::new(),
        deleted: Vec::new(),
        pruned_worktrees: Vec::new(),
        failed: Vec::new(),
        skipped_classes: None,
        kept_archives: Vec::new(),
        archived_tags: Vec::new(),
        config_left: Vec::new(),
    };
    // 1. worktree records
    for name in &found.broken_worktrees {
        let dir = common.join("worktrees").join(name);
        if !plain_name(name) || dir.join("gitdir").exists() {
            continue;
        }
        let mut r = fs::remove_dir_all(&dir);
        if r.is_err() {
            clear_readonly(&dir);
            r = fs::remove_dir_all(&dir);
        }
        match r {
            Ok(()) => out.pruned_worktrees.push(name.clone()),
            Err(e) => fail(
                &mut out,
                format!("quitar el registro de worktree {name}"),
                e.to_string(),
            ),
        }
    }
    for name in &found.missing_worktrees {
        if let Ok(wt) = repo.find_worktree(name)
            && !wt.path().exists()
        {
            match wt.prune(None) {
                Ok(()) => out.pruned_worktrees.push(name.clone()),
                Err(e) => fail(
                    &mut out,
                    format!("quitar el worktree {name}"),
                    e.to_string(),
                ),
            }
        }
    }
    // an empty folder left by a removal that failed half way: it holds no file, so it goes with its record
    if !found.leftover_worktrees.is_empty() {
        for f in list(&repo)?.into_iter().filter(|f| f.leftover) {
            if !found.leftover_worktrees.contains(&f.name) {
                continue;
            }
            match crate::worktree::remove_checkout(&repo, &f) {
                Ok(()) => out.pruned_worktrees.push(f.name.clone()),
                Err(e) => fail(
                    &mut out,
                    format!("quitar el resto vacío {} ({})", f.name, f.path.display()),
                    e.to_string(),
                ),
            }
        }
    }
    // 2. what is checked out now; a worktree git cannot read stops every deletion here
    let unreadable = unreadable_worktree_records(&repo);
    if !unreadable.is_empty() {
        fail(
            &mut out,
            "borrar ramas".to_owned(),
            format!("el worktree {} no se puede leer", unreadable.join(", ")),
        );
        return Ok(out);
    }
    let busy = checked_out(&repo);
    // without a trunk only the merged branches are swept
    let mut what = what;
    if !found.base_source.is_trunk() && (what.pushed || what.gone || what.stale) {
        what = SweepClasses {
            archive: what.archive,
            ..SweepClasses::default()
        };
        out.skipped_classes = Some(NO_TRUNK.to_owned());
    }
    // 3. candidates, each once, by the first class that names it
    let mut candidates: Vec<(&str, &'static str)> = Vec::new();
    collect(&mut candidates, &found.merged, "merged");
    if what.pushed {
        collect(&mut candidates, &found.pushed, "pushed");
    }
    if what.gone {
        collect(&mut candidates, &found.gone, "gone");
    }
    if what.stale {
        collect(&mut candidates, &found.stale, "stale");
    }
    let cfg = repo.config()?;
    for (name, class) in candidates {
        if name == found.base
            || name == "main"
            || name.starts_with("copia/")
            || busy.iter().any(|b| b == name)
        {
            continue;
        }
        if class != "merged" && KEPT_PREFIXES.iter().any(|p| name.starts_with(p)) {
            out.kept_archives.push(name.to_owned());
            continue;
        }
        // 5. re-check
        let Ok(b) = repo.find_branch(name, BranchType::Local) else {
            continue;
        };
        let Ok(tip) = b.get().peel_to_commit().map(|c| c.id()) else {
            continue;
        };
        let holds = match class {
            "merged" => tip == base_tip || repo.graph_descendant_of(base_tip, tip).unwrap_or(false),
            "pushed" => upstream_ref(&cfg, name).is_some_and(|r| remote_holds(&repo, &r, tip)),
            _ => true,
        };
        if !holds {
            continue;
        }
        // 6. the log line first
        if let Err(e) = write_log(&common, now, &tip.to_string(), class, name) {
            fail(
                &mut out,
                format!("anotar la rama {name} en el registro"),
                e.to_string(),
            );
            continue;
        }
        // 7. delete; with `archive`, a tip the base does not hold is kept as a tag first
        drop(b);
        let archive = what.archive && !held_by(&repo, tip, base_tip);
        match archive_then_delete(&repo, &common, name, tip, archive) {
            Ok((tag, left)) => {
                out.deleted_branches.push(name.to_owned());
                out.deleted.push(Deleted {
                    name: name.to_owned(),
                    tip: tip.to_string(),
                    class: class.to_owned(),
                });
                out.archived_tags.extend(tag);
                out.config_left.extend(left);
            }
            Err(e) => fail(&mut out, format!("borrar la rama {name}"), e),
        }
    }
    Ok(out)
}

/// Renames `master` to `main` in the main repository of `path` when no local `main` exists. The main checkout follows
/// when it was on `master`. Nothing to do (no `master`, or `main` exists) gives empty [`Acts`]. Refused, each with its
/// reason: a worktree record whose `HEAD` cannot be read, `master` checked out in a linked worktree, a log line that
/// cannot be written, git refusing the rename. Logged first as `rename`, `master->main`, with `master`'s tip.
///
/// # Errors
/// Fails when `path` is not a repository.
pub fn rename_master(path: &Path, now: i64) -> Result<Acts, ProjectError> {
    let repo = crate::worktree::main_repository(path)?;
    let mut out = Acts::default();
    let has = |n: &str| repo.find_branch(n, BranchType::Local).is_ok();
    if has("main") || !has("master") {
        return Ok(out);
    }
    let what = "master->main";
    let Some(tip) = tip_of(&repo, "master") else {
        out.refuse(what, "la rama master no tiene commits");
        return Ok(out);
    };
    if let Some(why) = unreadable_refusal(&repo) {
        out.refuse(what, why);
        return Ok(out);
    }
    if linked_checked_out(&repo).iter().any(|b| b == "master") {
        out.refuse(what, "master está en un worktree enlazado: se salta");
        return Ok(out);
    }
    let on_master = head_branch(&repo).as_deref() == Some("master");
    if let Err(e) = write_log(repo.commondir(), now, &tip.to_string(), "rename", what) {
        out.refuse(what, format!("no se pudo anotar en el registro: {e}"));
        return Ok(out);
    }
    let renamed = repo
        .find_branch("master", BranchType::Local)
        .and_then(|mut b| b.rename("main", false).map(|_| ()))
        .and_then(|()| {
            if on_master && head_branch(&repo).as_deref() != Some("main") {
                repo.set_head("refs/heads/main")
            } else {
                Ok(())
            }
        });
    match renamed {
        Ok(()) => out.done.push(Act {
            class: "rename".to_owned(),
            what: what.to_owned(),
        }),
        Err(e) => out.refuse(what, e.message()),
    }
    Ok(out)
}

impl Swept {
    /// Adds what `other` did to this one.
    pub fn absorb(&mut self, other: Swept) {
        self.deleted_branches.extend(other.deleted_branches);
        self.deleted.extend(other.deleted);
        self.pruned_worktrees.extend(other.pruned_worktrees);
        self.failed.extend(other.failed);
        self.kept_archives.extend(other.kept_archives);
        self.archived_tags.extend(other.archived_tags);
        self.config_left.extend(other.config_left);
        if self.skipped_classes.is_none() {
            self.skipped_classes = other.skipped_classes;
        }
    }
}

/// One act of the janitor besides deleting branches: what it did, with the log class it was written under.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Act {
    /// `rename`, `trunk`, `sync`, `adopt` or `worktree`.
    pub class: String,
    /// The branch field of the log line (`master->main`, `main={branch}`, `main<-origin/main`, `main<-{branch}`,
    /// `{branch}@{path}`).
    pub what: String,
}

/// Something one of those acts declined to do, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Refusal {
    pub what: String,
    pub reason: String,
}

/// What `rename_master`, `make_trunk`, `sync_main`, `adopt` and `remove_worktrees` did and refused in one repository.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Acts {
    pub done: Vec<Act>,
    pub refused: Vec<Refusal>,
}

impl Acts {
    /// Adds what `other` did to this one.
    pub fn absorb(&mut self, other: Acts) {
        self.done.extend(other.done);
        self.refused.extend(other.refused);
    }

    /// Whether nothing was done and nothing refused.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.done.is_empty() && self.refused.is_empty()
    }

    fn refuse(&mut self, what: &str, reason: impl Into<String>) {
        self.refused.push(Refusal {
            what: what.to_owned(),
            reason: reason.into(),
        });
    }
}

/// The commit branches are judged against: the tip of `origin/<base>` where it exists, else the local base (what
/// `worktree::base_ref` names). No fetch moves the local base, the remote's tip is the one the others merge into.
fn judged_tip(repo: &Repository, base: &str) -> Option<Oid> {
    // the full ref: a tag named `origin/<base>` must not be read for the remote branch (B-90 b), and the base may
    // have no local branch (BUG-163)
    let r = crate::worktree::base_resolved(repo, base);
    repo.revparse_single(&r)
        .ok()
        .and_then(|o| o.peel_to_commit().ok())
        .map(|c| c.id())
}

/// The commit the local branch `name` points at.
pub(crate) fn tip_of(repo: &Repository, name: &str) -> Option<Oid> {
    repo.refname_to_id(&format!("refs/heads/{name}")).ok()
}

/// Whether `a` is `b` or an ancestor of it.
fn held_by(repo: &Repository, a: Oid, b: Oid) -> bool {
    a == b || repo.graph_descendant_of(b, a).unwrap_or(false)
}

/// A safe checkout of `commit`: files that differ from `HEAD`'s tree and are unmodified are updated, anything else
/// stops it.
fn safe_checkout(repo: &Repository, commit: Oid) -> Result<(), git2::Error> {
    let obj = repo.find_commit(commit)?;
    let mut co = git2::build::CheckoutBuilder::new();
    co.safe();
    repo.checkout_tree(obj.as_object(), Some(&mut co))
}

/// Moves the local branch `name` to `to`.
fn move_branch(repo: &Repository, name: &str, to: Oid, why: &str) -> Result<(), git2::Error> {
    repo.find_reference(&format!("refs/heads/{name}"))?
        .set_target(to, why)
        .map(|_| ())
}

/// Creates `main` at the tip of `branch` when the repository has no local `main`, and leaves `HEAD` alone. Logged as
/// `trunk`, `main={branch}`. No-op on a bare repository.
///
/// # Errors
/// Fails when `path` is not a repository.
pub fn make_trunk(path: &Path, branch: &str, now: i64) -> Result<Acts, ProjectError> {
    let repo = crate::worktree::main_repository(path)?;
    let mut out = Acts::default();
    if repo.is_bare() {
        return Ok(out);
    }
    let what = format!("main={branch}");
    if tip_of(&repo, "main").is_some() {
        out.refuse(&what, "ya existe la rama main");
        return Ok(out);
    }
    let Some(tip) = tip_of(&repo, branch) else {
        out.refuse(&what, format!("no existe la rama {branch}"));
        return Ok(out);
    };
    if let Err(e) = write_log(repo.commondir(), now, &tip.to_string(), "trunk", &what) {
        out.refuse(&what, format!("no se pudo anotar en el registro: {e}"));
        return Ok(out);
    }
    let made = repo
        .find_commit(tip)
        .and_then(|c| repo.branch("main", &c, false).map(|_| ()));
    match made {
        Ok(()) => out.done.push(Act {
            class: "trunk".to_owned(),
            what,
        }),
        Err(e) => out.refuse(&what, e.message()),
    }
    Ok(out)
}

/// Moves local `main` to `refs/remotes/origin/main` when `main` is a strict ancestor of it (no fetch). With `main`
/// checked out in the main checkout the working tree must be clean and is updated by a safe checkout; checked out in a
/// linked worktree it is skipped, and so is the whole act while a worktree record's `HEAD` cannot be read (it may hold
/// `main`). Logged as `sync`, `main<-origin/main`, with the old tip. No-op on a bare repository.
///
/// # Errors
/// Fails when `path` is not a repository.
pub fn sync_main(path: &Path, now: i64) -> Result<Acts, ProjectError> {
    let repo = crate::worktree::main_repository(path)?;
    let mut out = Acts::default();
    if repo.is_bare() {
        return Ok(out);
    }
    let what = "main<-origin/main";
    let (Some(main), Ok(remote)) = (
        tip_of(&repo, "main"),
        repo.refname_to_id("refs/remotes/origin/main"),
    ) else {
        return Ok(out);
    };
    if main == remote {
        return Ok(out);
    }
    if !repo.graph_descendant_of(remote, main).unwrap_or(false) {
        let (ahead, behind) = repo.graph_ahead_behind(main, remote).unwrap_or((0, 0));
        out.refuse(
            what,
            format!(
                "main tiene {ahead} commits que origin/main no tiene (y le faltan {behind}): no se mueve"
            ),
        );
        return Ok(out);
    }
    if let Some(why) = unreadable_refusal(&repo) {
        out.refuse(what, why);
        return Ok(out);
    }
    if linked_checked_out(&repo).iter().any(|b| b == "main") {
        out.refuse(what, "main está en un worktree enlazado: se salta");
        return Ok(out);
    }
    let on_main = head_branch(&repo).as_deref() == Some("main");
    if on_main {
        match crate::worktree::dirty_count(&repo) {
            Some(0) => {}
            Some(n) => {
                out.refuse(
                    what,
                    format!("main está en el checkout y hay {n} archivos sin commit"),
                );
                return Ok(out);
            }
            None => {
                out.refuse(what, "no se pudo leer el estado del checkout");
                return Ok(out);
            }
        }
    }
    if let Err(e) = write_log(repo.commondir(), now, &main.to_string(), "sync", what) {
        out.refuse(what, format!("no se pudo anotar en el registro: {e}"));
        return Ok(out);
    }
    let moved = if on_main {
        safe_checkout(&repo, remote)
    } else {
        Ok(())
    }
    .and_then(|()| move_branch(&repo, "main", remote, "sounding janitor: sync-main"));
    match moved {
        Ok(()) => out.done.push(Act {
            class: "sync".to_owned(),
            what: what.to_owned(),
        }),
        Err(e) => out.refuse(what, e.message()),
    }
    Ok(out)
}

/// Puts the main checkout on `main` (the flag `--adopt`): when `main` is held by the branch `HEAD` is on, `main` moves
/// to that tip and `HEAD` follows it without touching the index or the working tree; when that branch is held by `main`
/// (or is in `named`) and the tree is clean, a safe checkout of `main`. Anything else is refused with its reason, as is
/// the whole act while a linked worktree has `main` or a worktree record's `HEAD` cannot be read. No-op on a bare
/// repository.
///
/// # Errors
/// Fails when `path` is not a repository.
pub fn adopt(path: &Path, named: &[String], now: i64) -> Result<Acts, ProjectError> {
    let repo = crate::worktree::main_repository(path)?;
    let mut out = Acts::default();
    if repo.is_bare() {
        return Ok(out);
    }
    let Some(main) = tip_of(&repo, "main") else {
        out.refuse("adopt", "no hay rama main local");
        return Ok(out);
    };
    let Some(b) = head_branch(&repo) else {
        out.refuse("adopt", "HEAD no está en una rama local");
        return Ok(out);
    };
    if b == "main" {
        return Ok(out);
    }
    let what = format!("main<-{b}");
    if let Some(why) = unreadable_refusal(&repo) {
        out.refuse(&what, why);
        return Ok(out);
    }
    if linked_checked_out(&repo).iter().any(|x| x == "main") {
        out.refuse(&what, "main está en un worktree enlazado");
        return Ok(out);
    }
    let Some(tip) = tip_of(&repo, &b) else {
        out.refuse(&what, format!("la rama {b} no tiene commits"));
        return Ok(out);
    };
    let common = repo.commondir().to_path_buf();
    if held_by(&repo, main, tip) {
        // (i) main moves up to B's tip; HEAD follows; index and working tree stay
        if let Ok(origin) = repo.refname_to_id("refs/remotes/origin/main")
            && !held_by(&repo, tip, origin)
        {
            out.refuse(&what, "main quedaría por delante de origin/main");
            return Ok(out);
        }
        if let Err(e) = write_log(&common, now, &main.to_string(), "adopt", &what) {
            out.refuse(&what, format!("no se pudo anotar en el registro: {e}"));
            return Ok(out);
        }
        let r = move_branch(&repo, "main", tip, "sounding janitor: adopt")
            .and_then(|()| repo.set_head("refs/heads/main"));
        match r {
            Ok(()) => out.done.push(Act {
                class: "adopt".to_owned(),
                what,
            }),
            Err(e) => out.refuse(&what, e.message()),
        }
        return Ok(out);
    }
    if held_by(&repo, tip, main) || named.contains(&b) {
        // (ii) the branch has nothing main lacks (or the person named it): only from a clean tree
        match crate::worktree::dirty_count(&repo) {
            Some(0) => {}
            Some(n) => {
                out.refuse(&what, format!("hay {n} archivos sin commit en el checkout"));
                return Ok(out);
            }
            None => {
                out.refuse(&what, "no se pudo leer el estado del checkout");
                return Ok(out);
            }
        }
        let field = format!("HEAD={b}->main");
        if let Err(e) = write_log(&common, now, &tip.to_string(), "adopt", &field) {
            out.refuse(&what, format!("no se pudo anotar en el registro: {e}"));
            return Ok(out);
        }
        let r = safe_checkout(&repo, main).and_then(|()| repo.set_head("refs/heads/main"));
        match r {
            Ok(()) => out.done.push(Act {
                class: "adopt".to_owned(),
                what: field,
            }),
            Err(e) => out.refuse(&what, e.message()),
        }
        return Ok(out);
    }
    out.refuse(
        &what,
        "divergida: la rama tiene commits que main no tiene y main los suyos",
    );
    Ok(out)
}

/// Removes the linked worktrees whose work is finished (the flag `--worktrees`): not locked, on a branch, nothing in
/// the folder that `worktree::keep_reason` keeps (the rule of `done`), and the branch held by the base, named in
/// `named`, or pushed or gone when `what` says so. A folder that is not provably the record's own worktree
/// (`worktree::foreign_checkout`: a link, a `.git` that names another record or repository, a record that does not
/// point back) is refused before anything in it is read. Logged as `worktree`, `{branch}@{path}`, with the branch tip;
/// a folder that gained something to keep after that line was written stays, and a `worktree-refused` line with the
/// same fields follows it (`log_then_remove`). The branch itself is left to [`sweep`]. No-op on a bare repository.
///
/// # Errors
/// Fails when `path` is not a repository or its worktrees cannot be listed.
pub fn remove_worktrees(
    path: &Path,
    what: SweepClasses,
    named: &[String],
    now: i64,
) -> Result<Acts, ProjectError> {
    let repo = crate::worktree::main_repository(path)?;
    let mut out = Acts::default();
    if repo.is_bare() {
        return Ok(out);
    }
    let cfg = repo.config()?;
    for f in list(&repo)? {
        if f.missing || f.leftover {
            continue; // an empty leftover is removed by `sweep` and `finish`
        }
        let label = format!("worktree {} ({})", f.name, f.path.display());
        let unlocked = repo
            .find_worktree(&f.name)
            .and_then(|w| w.is_locked())
            .is_ok_and(|s| matches!(s, git2::WorktreeLockStatus::Unlocked));
        if !unlocked {
            out.refuse(&label, "bloqueado");
            continue;
        }
        // before anything in the folder is read or logged: the folder must be this record's worktree
        if let Some(why) = crate::worktree::foreign_checkout(&repo, &f) {
            out.refuse(&label, why);
            continue;
        }
        let Ok(wt) = Repository::open(&f.path) else {
            out.refuse(&label, "no se pudo abrir");
            continue;
        };
        let Some(branch) = head_branch(&wt) else {
            out.refuse(&label, "HEAD suelto, sin rama");
            continue;
        };
        drop(wt);
        if let Some(why) = crate::worktree::keep_reason(&f) {
            out.refuse(&label, why);
            continue;
        }
        let Some(tip) = tip_of(&repo, &branch) else {
            out.refuse(&label, format!("la rama {branch} no tiene commits"));
            continue;
        };
        let upstream = upstream_ref(&cfg, &branch);
        let gone = upstream
            .as_deref()
            .is_some_and(|r| repo.find_reference(r).is_err());
        let pushed = upstream
            .as_deref()
            .is_some_and(|r| remote_holds(&repo, r, tip));
        let ok =
            f.merged || named.contains(&branch) || (what.pushed && pushed) || (what.gone && gone);
        if !ok {
            out.refuse(
                &label,
                format!(
                    "la rama {branch} no está en la base, ni nombrada con --branch, ni respaldada con --pushed/--gone"
                ),
            );
            continue;
        }
        // a commit or a switch since the listing: what let it go may no longer hold (BUG-47)
        let still = |fresh: &crate::worktree::Feature| !f.merged || fresh.merged;
        if let Some(why) = crate::worktree::changed_since_listed(&repo, &f, Some(tip), still) {
            out.refuse(&label, why);
            continue;
        }
        let field = format!("{branch}@{}", f.path.display());
        match log_then_remove(&repo, &f, tip, &field, now) {
            Ok(()) => out.done.push(Act {
                class: "worktree".to_owned(),
                what: field,
            }),
            Err(why) => out.refuse(&label, why),
        }
    }
    Ok(out)
}

/// Removes the worktrees of `path` whose feature is delivered (`Feature::finished`: nothing uncommitted, and the
/// remote holds the branch, or the base holds it and its remote branch is gone) and the records whose folder is gone
/// (class `worktree-record`). An open worktree is left alone and not named. A finished one that is locked, not
/// provably this record's, or holding something to keep is refused with its reason. Each one is read again just before
/// it is removed, and stays when it changed since it was listed. Logged as [`remove_worktrees`] logs; the branches
/// stay. No-op on a bare repository.
///
/// # Errors
/// Fails when `path` is not a repository or its worktrees cannot be listed.
pub fn finish(path: &Path, now: i64) -> Result<Acts, ProjectError> {
    let repo = crate::worktree::main_repository(path)?;
    let mut out = Acts::default();
    if repo.is_bare() {
        return Ok(out);
    }
    for f in list(&repo)? {
        let label = format!("worktree {} ({})", f.name, f.path.display());
        if f.missing {
            match repo.find_worktree(&f.name).and_then(|w| w.prune(None)) {
                Ok(()) => out.done.push(Act {
                    class: "worktree-record".to_owned(),
                    what: f.name.clone(),
                }),
                Err(e) => out.refuse(&label, e.to_string()),
            }
            continue;
        }
        if f.leftover {
            match crate::worktree::remove_checkout(&repo, &f) {
                Ok(()) => out.done.push(Act {
                    class: "resto-vacio".to_owned(),
                    what: f.name.clone(),
                }),
                Err(e) => out.refuse(&label, e.to_string()),
            }
            continue;
        }
        // BUG-146: a file another process holds open makes the state unreadable (`dirty` is `None`); merged and
        // pushed otherwise, it is the held worktree of BUG-121 and is locked the same way, never skipped in silence
        let unreadable =
            f.dirty.is_none() && f.branch.is_some() && f.merged && (f.pushed || f.gone);
        if unreadable && may_take(&repo, &f.name) {
            lock_held(
                &repo,
                &f,
                "no se pudo leer su estado: otro proceso tiene abierto un archivo suyo",
                &label,
                &mut out,
            );
            continue;
        }
        if !f.finished() {
            continue;
        }
        if !may_take(&repo, &f.name) {
            out.refuse(&label, "bloqueado");
            continue;
        }
        if let Some(why) = crate::worktree::foreign_checkout(&repo, &f) {
            out.refuse(&label, why);
            continue;
        }
        if let Some(why) = crate::worktree::keep_reason(&f) {
            out.refuse(&label, why);
            continue;
        }
        let Some((branch, tip)) = f
            .branch
            .as_deref()
            .and_then(|b| tip_of(&repo, b).map(|t| (b, t)))
        else {
            out.refuse(&label, "sin rama con commits");
            continue;
        };
        let field = format!("{branch}@{}", f.path.display());
        let holds = crate::worktree::Feature::finished;
        remove_finished(&repo, &f, tip, field, holds, now, &mut out);
    }
    Ok(out)
}

/// Removes exactly one named finished worktree, with the same checks and durable journal as [`finish`].
pub fn finish_named(path: &Path, name: &str, now: i64) -> Result<Acts, ProjectError> {
    let repo = crate::worktree::main_repository(path)?;
    if repo.is_bare() {
        return Ok(Acts::default());
    }
    let all = list(&repo)?;
    let Some(f) = crate::worktree::named(&all, name)?.cloned() else {
        return Err(ProjectError::WorktreeRule(format!(
            "no existe un worktree llamado «{name}» en {}",
            path.display()
        )));
    };
    let label = format!("worktree {} ({})", f.name, f.path.display());
    if f.missing {
        return match repo.find_worktree(&f.name).and_then(|w| w.prune(None)) {
            Ok(()) => Ok(Acts {
                done: vec![Act {
                    class: "worktree-record".to_owned(),
                    what: f.name,
                }],
                refused: Vec::new(),
            }),
            Err(e) => {
                let mut out = Acts::default();
                out.refuse(&label, e.to_string());
                Ok(out)
            }
        };
    }
    let mut out = Acts::default();
    // named by its owner: a branch only pushed may go too, the remote keeps it (BUG-122)
    if !f.delivered() {
        out.refuse(
            &label,
            "el worktree tiene trabajo que el remoto no guarda; no se quitó",
        );
        return Ok(out);
    }
    if !may_take(&repo, &f.name) {
        out.refuse(&label, "bloqueado");
        return Ok(out);
    }
    if let Some(why) = crate::worktree::foreign_checkout(&repo, &f) {
        out.refuse(&label, why);
        return Ok(out);
    }
    if let Some(why) = crate::worktree::keep_reason(&f) {
        out.refuse(&label, why);
        return Ok(out);
    }
    let Some((branch, tip)) = f
        .branch
        .as_deref()
        .and_then(|b| tip_of(&repo, b).map(|t| (b, t)))
    else {
        out.refuse(&label, "sin rama con commits");
        return Ok(out);
    };
    let field = format!("{branch}@{}", f.path.display());
    let holds = crate::worktree::Feature::delivered;
    remove_finished(&repo, &f, tip, field, holds, now, &mut out);
    Ok(out)
}

/// Writes the `worktree` line of `f` (`{now}\t{tip}\tworktree\t{field}`), then removes its checkout; the reason when
/// either is not done. `worktree::remove_checkout` checks the folder once more after the line is written (it is this
/// worktree's, and it holds nothing to keep): when that check refuses, nothing was removed and a second line,
/// `{now}\t{tip}\tworktree-refused\t{field}`, is appended, so the log holds both and reads as an act that was
/// announced and not done. When that second line cannot be written either, the reason says the log still holds the
/// first one alone. A removal that fails part-way (the folder or the record could not be removed) leaves the
/// `worktree` line alone, with the failure in the reason.
fn log_then_remove(
    repo: &Repository,
    f: &crate::worktree::Feature,
    tip: Oid,
    field: &str,
    now: i64,
) -> Result<(), String> {
    removal(repo, f, tip, field, now).map_err(|(why, _)| why)
}

/// [`log_then_remove`], also saying whether the folder was held by another process (nothing in it deleted).
fn removal(
    repo: &Repository,
    f: &crate::worktree::Feature,
    tip: Oid,
    field: &str,
    now: i64,
) -> Result<(), (String, bool)> {
    let common = repo.commondir();
    let tip = tip.to_string();
    write_log(common, now, &tip, "worktree", field)
        .map_err(|e| (format!("no se pudo anotar en el registro: {e}"), false))?;
    match crate::worktree::remove_checkout(repo, f) {
        Ok(()) => Ok(()),
        Err(
            e @ (ProjectError::NotThisWorktree(_)
            | ProjectError::WorktreeKept(_)
            | ProjectError::Held { .. }),
        ) => {
            let held = matches!(e, ProjectError::Held { .. });
            match write_log(common, now, &tip, "worktree-refused", field) {
                Ok(()) => Err((e.to_string(), held)),
                Err(log) => Err((
                    format!(
                        "{e} (el registro guarda la línea «worktree» de este acto y no se pudo anotar que no se hizo: {log})"
                    ),
                    held,
                )),
            }
        }
        Err(e) => Err((e.to_string(), false)),
    }
}

/// The lock reason Sounding writes on a finished worktree whose folder another process holds. A worktree locked
/// with it does not close the repository to a new one ([`crate::worktree`]'s rule counts only unlocked ones), and
/// [`finish`] tries its removal again each time, unlocking it once the folder is free (BUG-121).
pub const HELD_LOCK: &str =
    "sounding: otro proceso tiene la carpeta; se quita en el próximo --finish cuando se libere";

/// Why the worktree `name` is locked by someone other than Sounding, when it is (BUG-213); an empty reason when git
/// holds none.
pub(crate) fn locked_by_other(repo: &Repository, name: &str) -> Option<String> {
    match repo.find_worktree(name).and_then(|w| w.is_locked()) {
        Ok(git2::WorktreeLockStatus::Locked(r)) if r.as_deref() != Some(HELD_LOCK) => {
            Some(r.unwrap_or_default().trim().to_owned())
        }
        _ => None,
    }
}

/// Whether the worktree `name` may be taken by `finish`: unlocked, or locked by Sounding itself with [`HELD_LOCK`].
/// `false` for any other lock. Nothing is changed.
fn may_take(repo: &Repository, name: &str) -> bool {
    repo.find_worktree(name)
        .and_then(|w| w.is_locked())
        .is_ok_and(|s| match s {
            git2::WorktreeLockStatus::Unlocked => true,
            git2::WorktreeLockStatus::Locked(r) => r.as_deref() == Some(HELD_LOCK),
        })
}

/// Whether the worktree `name` is locked by Sounding itself with [`HELD_LOCK`]. Nothing is changed.
pub(crate) fn waits_for_holder(repo: &Repository, name: &str) -> bool {
    repo.find_worktree(name)
        .and_then(|w| w.is_locked())
        .is_ok_and(
            |s| matches!(s, git2::WorktreeLockStatus::Locked(r) if r.as_deref() == Some(HELD_LOCK)),
        )
}

/// Locks the worktree `name` with [`HELD_LOCK`]; a lock it already has is left as it is.
///
/// # Errors
/// The worktree cannot be found or locked.
pub(crate) fn lock_for_holder(repo: &Repository, name: &str) -> Result<(), git2::Error> {
    let wt = repo.find_worktree(name)?;
    if matches!(wt.is_locked(), Ok(git2::WorktreeLockStatus::Locked(_))) {
        return Ok(());
    }
    wt.lock(Some(HELD_LOCK))
}

/// Locks a worktree another process holds ([`lock_for_holder`]: it no longer blocks a new one) and refuses it with
/// `why`.
fn lock_held(
    repo: &Repository,
    f: &crate::worktree::Feature,
    why: &str,
    label: &str,
    out: &mut Acts,
) {
    match lock_for_holder(repo, &f.name) {
        Ok(()) => out.refuse(
            label,
            format!("{why}; queda bloqueado y ya no impide abrir otro: se quita en el próximo --finish cuando se libere"),
        ),
        Err(e) => out.refuse(label, format!("{why}; tampoco se pudo bloquear: {e}")),
    }
}

/// Removes a finished worktree for [`finish`] and [`finish_named`]: the act done, or refused with its reason; a
/// folder held by another process is locked with [`HELD_LOCK`] so it no longer blocks a new worktree.
///
/// `f` and `tip` are what the listing read. Before the lock is lifted or anything is logged, the worktree is read
/// again ([`crate::worktree`]'s `changed_since_listed`): it goes only when its branch and tip are still those and
/// `holds` (the condition the caller judged it by) still holds, else it is refused and stays (BUG-47). The remote is
/// not asked: «pushed» is the local remote-tracking reference.
fn remove_finished(
    repo: &Repository,
    f: &crate::worktree::Feature,
    tip: Oid,
    field: String,
    holds: fn(&crate::worktree::Feature) -> bool,
    now: i64,
    out: &mut Acts,
) {
    let label = &format!("worktree {} ({})", f.name, f.path.display());
    if let Some(why) = crate::worktree::changed_since_listed(repo, f, Some(tip), holds) {
        out.refuse(label, why);
        return;
    }
    // Sounding's own lock from an earlier held attempt is lifted for this one; any other lock was refused before
    if let Ok(wt) = repo.find_worktree(&f.name)
        && matches!(wt.is_locked(), Ok(git2::WorktreeLockStatus::Locked(_)))
        && let Err(e) = wt.unlock()
    {
        out.refuse(
            label,
            format!("no se pudo quitar el bloqueo de Sounding: {e}"),
        );
        return;
    }
    match removal(repo, f, tip, &field, now) {
        Ok(()) => out.done.push(Act {
            class: "worktree".to_owned(),
            what: field,
        }),
        Err((why, true)) => lock_held(repo, f, &why, label, out),
        Err((why, false)) => out.refuse(label, why),
    }
}

/// Deletes exactly the local branches in `names`, whatever their class (log class `named`): this overrides
/// [`KEPT_PREFIXES`], the class flags and the no-trunk restriction. Refused, each into [`Swept::failed`] with its
/// reason: the base, `main`, a branch checked out in the main checkout or any worktree, `copia/*`, a name that does
/// not exist. With `archive`, a branch whose tip the base does not hold is kept first as the tag `archive/<branch>`
/// (named in [`Swept::archived_tags`]); when that tag cannot be written or checked, or exists on another commit, the
/// branch stays and is in [`Swept::failed`]. No-op on a bare repository.
///
/// # Errors
/// Fails when `path` is not a repository.
pub fn sweep_named(
    path: &Path,
    names: &[String],
    archive: bool,
    now: i64,
) -> Result<Swept, ProjectError> {
    let repo = crate::worktree::main_repository(path)?;
    let common = repo.commondir().to_path_buf();
    let mut out = Swept::default();
    if repo.is_bare() {
        return Ok(out);
    }
    let unreadable = unreadable_worktree_records(&repo);
    let (base, _) = base_choice(&repo);
    let busy = checked_out(&repo);
    let mut seen: Vec<&str> = Vec::new();
    for name in names {
        if seen.contains(&name.as_str()) {
            continue;
        }
        seen.push(name);
        let what = format!("borrar la rama {name}");
        let refusal = if !unreadable.is_empty() {
            Some(format!(
                "el worktree {} no se puede leer",
                unreadable.join(", ")
            ))
        } else if *name == base {
            Some("es la rama base".to_owned())
        } else if name == "main" {
            Some("es main".to_owned())
        } else if name.starts_with("copia/") {
            Some("es una copia de Organizar (copia/*)".to_owned())
        } else if busy.iter().any(|b| b == name) {
            Some("está en un checkout o worktree".to_owned())
        } else if tip_of(&repo, name).is_none() {
            Some("no existe esa rama local".to_owned())
        } else {
            None
        };
        if let Some(r) = refusal {
            fail(&mut out, what, r);
            continue;
        }
        let Some(tip) = tip_of(&repo, name) else {
            continue;
        };
        if let Err(e) = write_log(&common, now, &tip.to_string(), "named", name) {
            fail(
                &mut out,
                format!("anotar la rama {name} en el registro"),
                e.to_string(),
            );
            continue;
        }
        // a base that cannot be read holds nothing: the tip is kept
        let in_base = judged_tip(&repo, &base).is_some_and(|b| held_by(&repo, tip, b));
        match archive_then_delete(&repo, &common, name, tip, archive && !in_base) {
            Ok((tag, left)) => {
                out.deleted_branches.push(name.clone());
                out.deleted.push(Deleted {
                    name: name.clone(),
                    tip: tip.to_string(),
                    class: "named".to_owned(),
                });
                out.archived_tags.extend(tag);
                out.config_left.extend(left);
            }
            Err(e) => fail(&mut out, what, e),
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    const DAY: i64 = 86_400;
    const NOW: i64 = 1_000 * DAY;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("sounding-jan-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).expect("mkdir");
        d
    }

    fn commit_at(repo: &Repository, dir: &Path, file: &str, when: i64) -> git2::Oid {
        fs::write(dir.join(file), file).expect("write");
        let mut idx = repo.index().expect("index");
        idx.add_path(Path::new(file)).expect("add");
        idx.write().expect("write");
        let tree = repo
            .find_tree(idx.write_tree().expect("tree"))
            .expect("tree");
        let sig =
            git2::Signature::new("t", "t@example.invalid", &git2::Time::new(when, 0)).expect("sig");
        let parent = repo.head().ok().and_then(|h| h.peel_to_commit().ok());
        let parents: Vec<&git2::Commit<'_>> = parent.iter().collect();
        repo.commit(Some("HEAD"), &sig, &sig, "c", &tree, &parents)
            .expect("commit")
    }

    fn init(dir: &Path, head: &str) -> Repository {
        let mut o = git2::RepositoryInitOptions::new();
        o.initial_head(head);
        Repository::init_opts(dir, &o).expect("init")
    }

    fn names(v: &[BranchNote]) -> Vec<String> {
        v.iter().map(|n| n.name.clone()).collect()
    }

    /// A branch `name` off `first` with one commit of its own made at `when`.
    fn own_commit(
        repo: &Repository,
        dir: &Path,
        first: &git2::Commit<'_>,
        name: &str,
        when: i64,
    ) -> git2::Oid {
        repo.branch(name, first, false).expect("branch");
        repo.set_head(&format!("refs/heads/{name}")).expect("head");
        commit_at(repo, dir, &format!("f-{}", name.replace('/', "_")), when)
    }

    fn upstream(repo: &Repository, name: &str, at: git2::Oid, make_ref: bool) {
        let mut cfg = repo.config().expect("cfg");
        cfg.set_str(&format!("branch.{name}.remote"), "origin")
            .expect("cfg");
        cfg.set_str(
            &format!("branch.{name}.merge"),
            &format!("refs/heads/{name}"),
        )
        .expect("cfg");
        if make_ref {
            repo.reference(&format!("refs/remotes/origin/{name}"), at, true, "t")
                .expect("ref");
        }
    }

    /// The repository every sweep test uses: base `develop` (named by `origin/HEAD`), `main` and `done` merged,
    /// `pushed-b` fully on its remote, `gone-b` whose upstream vanished, `old-b` stale, `recent-b` untouched,
    /// `copia/x/main`, and `wip` stale but checked out.
    fn scenario(name: &str) -> (PathBuf, Repository) {
        let dir = scratch(name);
        let repo = init(&dir, "main");
        let first = repo
            .find_commit(commit_at(&repo, &dir, "a", NOW - 400 * DAY))
            .expect("c");
        for b in ["develop", "done", "copia/x/main"] {
            repo.branch(b, &first, false).expect("branch");
        }
        let dev = repo
            .find_branch("develop", BranchType::Local)
            .expect("dev")
            .get()
            .target()
            .expect("t");
        repo.reference("refs/remotes/origin/develop", dev, true, "t")
            .expect("ref");
        repo.reference_symbolic(
            "refs/remotes/origin/HEAD",
            "refs/remotes/origin/develop",
            true,
            "t",
        )
        .expect("sym");
        let p = own_commit(&repo, &dir, &first, "pushed-b", NOW - 3 * DAY);
        upstream(&repo, "pushed-b", p, true);
        let g = own_commit(&repo, &dir, &first, "gone-b", NOW - 3 * DAY);
        upstream(&repo, "gone-b", g, false);
        own_commit(&repo, &dir, &first, "old-b", NOW - 200 * DAY);
        own_commit(&repo, &dir, &first, "recent-b", NOW - DAY);
        own_commit(&repo, &dir, &first, "wip", NOW - 300 * DAY);
        drop(first);
        (dir, repo)
    }

    fn tip(repo: &Repository, b: &str) -> String {
        repo.find_branch(b, BranchType::Local)
            .expect("branch")
            .get()
            .peel_to_commit()
            .expect("c")
            .id()
            .to_string()
    }

    fn exists(repo: &Repository, b: &str) -> bool {
        repo.find_branch(b, BranchType::Local).is_ok()
    }

    #[test]
    fn inspect_names_pushed_and_recent_branches_and_keeps_the_other_lists() {
        let (dir, repo) = scenario("inspect");
        let j = inspect(&dir, 90, NOW).expect("inspect");
        assert_eq!(j.base, "develop");
        assert_eq!(names(&j.merged), ["done", "main"], "{j:#?}");
        assert_eq!(names(&j.pushed), ["pushed-b"], "{j:#?}");
        assert_eq!(names(&j.gone), ["gone-b"], "{j:#?}");
        assert_eq!(names(&j.stale), ["old-b", "wip"], "{j:#?}");
        assert_eq!(names(&j.recent), ["recent-b"], "{j:#?}");
        assert_eq!(j.copies, 1);
        assert_eq!(
            j.merged[0].tip,
            tip(&repo, "done"),
            "the tip is the commit id"
        );
        // every non-base non-copy branch is named in some list
        for b in repo.branches(Some(BranchType::Local)).expect("branches") {
            let (b, _) = b.expect("b");
            let n = b.name().expect("n").expect("n").to_owned();
            if n == "develop" || n.starts_with("copia/") {
                continue;
            }
            let all = [&j.merged, &j.pushed, &j.gone, &j.stale, &j.recent];
            let listed = all.iter().any(|l| l.iter().any(|x| x.name == n));
            // `wip` is checked out: it is stale, so it is listed there
            assert!(listed, "{n} is in no list: {j:#?}");
        }
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn sweep_with_every_class_deletes_what_each_class_names_and_logs_each_tip() {
        let (dir, repo) = scenario("sweep-all");
        let j = inspect(&dir, 90, NOW).expect("inspect");
        let tips: Vec<(String, String)> = ["done", "pushed-b", "gone-b", "old-b"]
            .iter()
            .map(|b| ((*b).to_owned(), tip(&repo, b)))
            .collect();
        let s = sweep(
            &dir,
            &j,
            SweepClasses {
                pushed: true,
                gone: true,
                stale: true,
                archive: false,
            },
            NOW,
        )
        .expect("sweep");
        assert!(s.failed.is_empty(), "{s:#?}");
        let mut got = s.deleted_branches.clone();
        got.sort();
        assert_eq!(got, ["done", "gone-b", "old-b", "pushed-b"], "{s:#?}");
        for kept in ["develop", "main", "wip", "copia/x/main", "recent-b"] {
            assert!(exists(&repo, kept), "{kept} stays");
        }
        let log = fs::read_to_string(repo.commondir().join("sounding-janitor.log")).expect("log");
        let lines: Vec<&str> = log.lines().collect();
        assert_eq!(lines.len(), 4, "{log}");
        for (b, t) in &tips {
            let class = match b.as_str() {
                "done" => "merged",
                "pushed-b" => "pushed",
                "gone-b" => "gone",
                _ => "stale",
            };
            let want = format!("{NOW}\t{t}\t{class}\t{b}");
            assert!(lines.contains(&want.as_str()), "{want} not in {log}");
        }
        let _ = fs::remove_dir_all(dir);
    }

    /// `main` at c1 (local), `feat` one commit ahead; HEAD back on `main`. Returns `feat`'s tip.
    fn feat_off_main(name: &str) -> (PathBuf, Repository, git2::Oid) {
        let (dir, repo, c1) = with_main(name);
        let first = repo.find_commit(c1).expect("c");
        let c2 = own_commit(&repo, &dir, &first, "feat", NOW - 5 * DAY);
        drop(first);
        repo.set_head("refs/heads/main").expect("head");
        (dir, repo, c2)
    }

    #[test]
    fn a_branch_held_by_origin_main_but_not_by_a_stale_local_main_is_held_by_the_base_and_swept() {
        let (dir, repo, c2) = feat_off_main("jan-origin-base");
        repo.reference("refs/remotes/origin/main", c2, true, "t")
            .expect("ref");
        let j = inspect(&dir, 90, NOW).expect("inspect");
        assert_eq!(names(&j.merged), ["feat"], "{j:#?}");
        let s = sweep(&dir, &j, SweepClasses::default(), NOW).expect("sweep");
        assert_eq!(s.deleted_branches, ["feat"], "{s:#?}");
        assert!(!exists(&repo, "feat"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_branch_held_only_by_a_local_main_ahead_of_origin_main_is_kept() {
        let (dir, repo, c1) = with_main("jan-local-ahead");
        repo.reference("refs/remotes/origin/main", c1, true, "t")
            .expect("ref");
        let c2 = commit_at(&repo, &dir, "only-local", NOW - DAY);
        let second = repo.find_commit(c2).expect("c");
        repo.branch("feat", &second, false).expect("branch");
        drop(second);
        let j = inspect(&dir, 90, NOW).expect("inspect");
        assert!(names(&j.merged).is_empty(), "{j:#?}");
        let s = sweep(&dir, &j, SweepClasses::default(), NOW).expect("sweep");
        assert!(s.deleted_branches.is_empty(), "{s:#?}");
        assert!(exists(&repo, "feat"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn sweep_with_the_default_classes_deletes_only_the_merged_branches() {
        let (dir, repo) = scenario("sweep-default");
        let j = inspect(&dir, 90, NOW).expect("inspect");
        let s = sweep(&dir, &j, SweepClasses::default(), NOW).expect("sweep");
        assert_eq!(s.deleted_branches, ["done"], "{s:#?}");
        for kept in [
            "develop",
            "main",
            "pushed-b",
            "gone-b",
            "old-b",
            "recent-b",
            "wip",
            "copia/x/main",
        ] {
            assert!(exists(&repo, kept), "{kept} stays");
        }
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_worktree_record_without_gitdir_is_named_and_removed_and_the_sweep_goes_on() {
        let (dir, repo) = scenario("ghost");
        let ghost = repo.commondir().join("worktrees").join("ghost");
        fs::create_dir_all(&ghost).expect("mkdir");
        fs::write(ghost.join("ORIG_HEAD"), "0000").expect("write");
        let j = inspect(&dir, 90, NOW).expect("inspect");
        assert_eq!(j.broken_worktrees, ["ghost"], "{j:#?}");
        let s = sweep(&dir, &j, SweepClasses::default(), NOW).expect("sweep");
        assert!(!ghost.exists(), "the record is gone");
        assert!(s.failed.is_empty(), "{s:#?}");
        assert_eq!(s.deleted_branches, ["done"], "{s:#?}");
        let _ = fs::remove_dir_all(dir);
    }

    #[cfg(windows)]
    #[test]
    fn a_read_only_directory_under_refs_does_not_stop_the_sweep() {
        let dir = scratch("readonly");
        let repo = init(&dir, "main");
        let first = repo
            .find_commit(commit_at(&repo, &dir, "a", NOW - DAY))
            .expect("c");
        repo.branch("docs/a", &first, false).expect("branch");
        repo.branch("docs/b", &first, false).expect("branch");
        let common = repo.commondir().to_path_buf();
        let dirs = [
            common.join("refs").join("heads").join("docs"),
            common.join("logs").join("refs").join("heads").join("docs"),
        ];
        let lock = |ro: bool| {
            for d in &dirs {
                if let Ok(m) = fs::metadata(d) {
                    let mut p = m.permissions();
                    p.set_readonly(ro);
                    fs::set_permissions(d, p).expect("perm");
                }
            }
        };
        let j = inspect(&dir, 90, NOW).expect("inspect");
        assert_eq!(names(&j.merged), ["docs/a", "docs/b"], "{j:#?}");
        lock(true);
        let s = sweep(&dir, &j, SweepClasses::default(), NOW);
        lock(false);
        let s = s.expect("sweep");
        assert!(s.failed.is_empty(), "{s:#?}");
        assert_eq!(s.deleted_branches, ["docs/a", "docs/b"], "{s:#?}");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn master_is_renamed_to_main_and_head_follows_unless_main_exists() {
        let dir = scratch("rename");
        let repo = init(&dir, "master");
        let first = repo
            .find_commit(commit_at(&repo, &dir, "a", NOW - DAY))
            .expect("c");
        let a = rename_master(&dir, NOW).expect("rename");
        assert_eq!(a.done.len(), 1, "{a:#?}");
        assert_eq!(a.done[0].class, "rename");
        assert!(exists(&repo, "main") && !exists(&repo, "master"));
        assert_eq!(repo.head().expect("head").shorthand(), Some("main"));

        repo.branch("master", &first, false).expect("branch");
        let a = rename_master(&dir, NOW).expect("rename");
        assert!(a.is_empty(), "main exists: {a:#?}");
        assert!(exists(&repo, "main") && exists(&repo, "master"));
        assert_eq!(repo.head().expect("head").shorthand(), Some("main"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn rename_master_logs_the_tip_of_master_first_and_does_not_rename_when_the_line_cannot_be_written()
     {
        let dir = scratch("rename-log");
        let repo = init(&dir, "master");
        let c1 = commit_at(&repo, &dir, "a", NOW - DAY);
        // a folder where the log file goes: the line cannot be written
        let log = repo.commondir().join("sounding-janitor.log");
        fs::create_dir(&log).expect("mkdir");
        let a = rename_master(&dir, NOW).expect("rename");
        assert!(a.done.is_empty(), "{a:#?}");
        assert!(reasons(&a).contains("registro"), "{a:#?}");
        assert!(exists(&repo, "master") && !exists(&repo, "main"));
        fs::remove_dir(&log).expect("rmdir");

        let a = rename_master(&dir, NOW).expect("rename");
        assert_eq!(a.done.len(), 1, "{a:#?}");
        assert_eq!(
            log_of(&dir),
            format!("{NOW}\t{c1}\trename\tmaster->main\n"),
            "one line, with the tip master had"
        );
        assert!(exists(&repo, "main") && !exists(&repo, "master"));
        assert_eq!(tip(&repo, "main"), c1.to_string());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn rename_master_is_refused_while_a_linked_worktree_has_master_or_cannot_be_read() {
        let dir = scratch("rename-wt");
        let repo = init(&dir, "master");
        let c1 = commit_at(&repo, &dir, "a", NOW - DAY);
        let first = repo.find_commit(c1).expect("c");
        repo.branch("dev", &first, false).expect("branch");
        drop(first);
        repo.set_head("refs/heads/dev").expect("head");
        let wt = dir.parent().expect("p").join(format!(
            "{}-wt",
            dir.file_name().expect("n").to_string_lossy()
        ));
        add_worktree(&repo, "w-master", &wt, "master");
        let a = rename_master(&dir, NOW).expect("rename");
        assert!(
            a.done.is_empty() && reasons(&a).contains("worktree enlazado"),
            "{a:#?}"
        );
        let head = repo
            .commondir()
            .join("worktrees")
            .join("w-master")
            .join("HEAD");
        fs::write(&head, "not a head\n").expect("head");
        let a = rename_master(&dir, NOW).expect("rename");
        assert!(a.done.is_empty(), "{a:#?}");
        assert!(reasons(&a).contains("w-master"), "{a:#?}");
        assert!(exists(&repo, "master") && !exists(&repo, "main"));
        assert!(log_of(&dir).is_empty(), "no log line for a refusal");
        let _ = fs::remove_dir_all(dir);
        let _ = fs::remove_dir_all(wt);
    }

    /// `main` with a first commit and `branches` pointing at it.
    fn trunk_with(name: &str, branches: &[&str]) -> (PathBuf, Repository) {
        let dir = scratch(name);
        let repo = init(&dir, "main");
        let first = repo
            .find_commit(commit_at(&repo, &dir, "a", NOW - 400 * DAY))
            .expect("c");
        for b in branches {
            repo.branch(b, &first, false).expect("branch");
        }
        drop(first);
        (dir, repo)
    }

    fn record(repo: &Repository, name: &str, head: Option<&str>) -> PathBuf {
        let d = repo.commondir().join("worktrees").join(name);
        fs::create_dir_all(&d).expect("mkdir");
        fs::write(d.join("gitdir"), "C:/nowhere/.git\n").expect("gitdir");
        if let Some(h) = head {
            fs::write(d.join("HEAD"), h).expect("head");
        }
        d
    }

    #[test]
    fn a_branch_named_by_a_worktree_head_file_is_never_swept_even_if_git_cannot_open_it() {
        let (dir, repo) = trunk_with("headfile", &["done", "held"]);
        record(&repo, "held-wt", Some("ref: refs/heads/held\n"));
        let mut j = inspect(&dir, 90, NOW).expect("inspect");
        assert_eq!(names(&j.merged), ["done"], "{j:#?}");
        assert!(j.unreadable_worktrees.is_empty(), "{j:#?}");
        // a stale list that still names it: the sweep checks again
        let mut held = j.merged[0].clone();
        held.name = "held".to_owned();
        j.merged.push(held);
        let s = sweep(&dir, &j, SweepClasses::default(), NOW).expect("sweep");
        assert_eq!(s.deleted_branches, ["done"], "{s:#?}");
        assert!(exists(&repo, "held"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_worktree_record_whose_head_cannot_be_read_stops_every_deletion() {
        let (dir, repo) = trunk_with("unreadable", &["done"]);
        record(&repo, "odd", None);
        record(
            &repo,
            "detached",
            Some("0123456789abcdef0123456789abcdef01234567\n"),
        );
        let j = inspect(&dir, 90, NOW).expect("inspect");
        assert_eq!(j.unreadable_worktrees, ["odd"], "{j:#?}");
        let s = sweep(&dir, &j, SweepClasses::default(), NOW).expect("sweep");
        assert!(s.deleted_branches.is_empty(), "{s:#?}");
        assert!(exists(&repo, "done"));
        assert_eq!(s.failed.len(), 1, "{s:#?}");
        assert_eq!(s.failed[0].what, "borrar ramas");
        assert_eq!(s.failed[0].error, "el worktree odd no se puede leer");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn without_a_trunk_only_the_merged_branches_go_and_the_skip_is_said() {
        let dir = scratch("notrunk");
        let repo = init(&dir, "feat/x");
        let first = repo
            .find_commit(commit_at(&repo, &dir, "a", NOW - 400 * DAY))
            .expect("c");
        repo.branch("done", &first, false).expect("branch");
        own_commit(&repo, &dir, &first, "old", NOW - 200 * DAY);
        repo.set_head("refs/heads/feat/x").expect("head");
        drop(first);
        let j = inspect(&dir, 90, NOW).expect("inspect");
        assert_eq!(j.base, "feat/x");
        assert_eq!(j.base_source, BaseSource::CheckedOut);
        assert_eq!(names(&j.stale), ["old"], "{j:#?}");
        let all = SweepClasses {
            pushed: true,
            gone: true,
            stale: true,
            archive: false,
        };
        let s = sweep(&dir, &j, all, NOW).expect("sweep");
        assert_eq!(s.deleted_branches, ["done"], "{s:#?}");
        assert!(exists(&repo, "old"));
        assert_eq!(s.skipped_classes.as_deref(), Some(NO_TRUNK));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn archive_like_names_are_kept_by_the_unmerged_classes_but_go_when_merged() {
        let (dir, repo) = trunk_with("archives", &["archive/done"]);
        let first = repo
            .find_branch("archive/done", BranchType::Local)
            .expect("b")
            .get()
            .peel_to_commit()
            .expect("c");
        own_commit(&repo, &dir, &first, "archive/old/main", NOW - 200 * DAY);
        let w = own_commit(&repo, &dir, &first, "wip/x", NOW - DAY);
        upstream(&repo, "wip/x", w, false);
        own_commit(&repo, &dir, &first, "plain-old", NOW - 200 * DAY);
        repo.set_head("refs/heads/main").expect("head");
        drop(first);
        let j = inspect(&dir, 90, NOW).expect("inspect");
        let all = SweepClasses {
            pushed: true,
            gone: true,
            stale: true,
            archive: false,
        };
        let s = sweep(&dir, &j, all, NOW).expect("sweep");
        let mut gone = s.deleted_branches.clone();
        gone.sort();
        assert_eq!(gone, ["archive/done", "plain-old"], "{s:#?}");
        let mut kept = s.kept_archives.clone();
        kept.sort();
        assert_eq!(kept, ["archive/old/main", "wip/x"], "{s:#?}");
        assert!(exists(&repo, "archive/old/main") && exists(&repo, "wip/x"));
        let _ = fs::remove_dir_all(dir);
    }

    #[cfg(windows)]
    #[test]
    fn clear_readonly_does_not_follow_a_junction() {
        let base = scratch("junction");
        let outside = base.join("outside");
        let root = base.join("root");
        fs::create_dir_all(&outside).expect("mkdir");
        fs::create_dir_all(root.join("sub")).expect("mkdir");
        let link = root.join("link");
        let made = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&link)
            .arg(&outside)
            .output()
            .is_ok_and(|o| o.status.success());
        if !made {
            eprintln!("no junction could be made here: link test not run");
            let _ = fs::remove_dir_all(base);
            return;
        }
        let ro = |p: &Path, on: bool| {
            let mut perm = fs::metadata(p).expect("meta").permissions();
            perm.set_readonly(on);
            fs::set_permissions(p, perm).expect("perm");
        };
        ro(&outside, true);
        ro(&root.join("sub"), true);
        clear_readonly(&root);
        let outside_ro = fs::metadata(&outside)
            .expect("meta")
            .permissions()
            .readonly();
        let sub_ro = fs::metadata(root.join("sub"))
            .expect("meta")
            .permissions()
            .readonly();
        ro(&outside, false);
        fs::remove_dir(&link).expect("unlink");
        let _ = fs::remove_dir_all(base);
        assert!(!sub_ro, "a real sub-directory is cleared");
        assert!(outside_ro, "the junction target was left alone");
    }

    // ---- the five acts that reach what the classes do not ----

    fn log_of(dir: &Path) -> String {
        fs::read_to_string(dir.join(".git").join("sounding-janitor.log")).unwrap_or_default()
    }

    fn head_name(repo: &Repository) -> Option<String> {
        head_branch(repo)
    }

    /// `main` with one commit, HEAD on it.
    fn with_main(name: &str) -> (PathBuf, Repository, git2::Oid) {
        let dir = scratch(name);
        let repo = init(&dir, "main");
        let c1 = commit_at(&repo, &dir, "a", NOW - 10 * DAY);
        (dir, repo, c1)
    }

    fn reasons(a: &Acts) -> String {
        a.refused
            .iter()
            .map(|r| format!("{}: {}", r.what, r.reason))
            .collect::<Vec<_>>()
            .join(" | ")
    }

    #[test]
    fn named_branches_go_whatever_their_class_but_never_the_protected_ones() {
        let (dir, repo, c1) = with_main("named");
        let first = repo.find_commit(c1).expect("c");
        repo.branch("copia/y", &first, false).expect("branch");
        own_commit(&repo, &dir, &first, "wip/x", NOW - DAY);
        own_commit(&repo, &dir, &first, "work", NOW - DAY);
        drop(first);
        let want = tip(&repo, "wip/x");
        let names: Vec<String> = ["wip/x", "main", "copia/y", "work", "ghost"]
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
        let s = sweep_named(&dir, &names, false, NOW).expect("named");
        assert_eq!(s.deleted_branches, ["wip/x"], "{s:#?}");
        assert_eq!(s.deleted[0].class, "named");
        assert!(!exists(&repo, "wip/x"));
        for kept in ["main", "copia/y", "work"] {
            assert!(exists(&repo, kept), "{kept} stays");
        }
        let failed: Vec<&str> = s.failed.iter().map(|f| f.what.as_str()).collect();
        for n in ["main", "copia/y", "work", "ghost"] {
            assert!(
                failed.iter().any(|w| w.ends_with(n)),
                "{n} is refused with a reason: {s:#?}"
            );
        }
        assert!(s.failed.iter().all(|f| !f.error.is_empty()));
        assert!(
            log_of(&dir).contains(&format!("\t{want}\tnamed\twip/x\n")),
            "{}",
            log_of(&dir)
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn named_deletes_in_a_repository_without_a_trunk() {
        let dir = scratch("named-notrunk");
        let repo = init(&dir, "topic");
        let c1 = commit_at(&repo, &dir, "a", NOW - DAY);
        let first = repo.find_commit(c1).expect("c");
        repo.branch("archive/old", &first, false).expect("branch");
        drop(first);
        let s = sweep_named(&dir, &["archive/old".to_owned()], false, NOW).expect("named");
        assert_eq!(s.deleted_branches, ["archive/old"], "{s:#?}");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn trunk_makes_main_where_there_is_none_and_refuses_when_it_exists_or_the_branch_is_missing() {
        let dir = scratch("trunk");
        let repo = init(&dir, "dev");
        let c1 = commit_at(&repo, &dir, "a", NOW - DAY);
        let a = make_trunk(&dir, "ghost", NOW).expect("trunk");
        assert!(a.done.is_empty() && reasons(&a).contains("ghost"), "{a:#?}");
        let a = make_trunk(&dir, "dev", NOW).expect("trunk");
        assert_eq!(a.done.len(), 1, "{a:#?}");
        assert_eq!(tip(&repo, "main"), c1.to_string());
        assert_eq!(head_name(&repo).as_deref(), Some("dev"), "HEAD untouched");
        assert!(
            log_of(&dir).contains(&format!("\t{c1}\ttrunk\tmain=dev\n")),
            "{}",
            log_of(&dir)
        );
        let a = make_trunk(&dir, "dev", NOW).expect("trunk");
        assert!(a.done.is_empty() && reasons(&a).contains("main"), "{a:#?}");
        assert_eq!(
            log_of(&dir).lines().count(),
            1,
            "a refusal writes no log line"
        );
        let _ = fs::remove_dir_all(dir);
    }

    /// `main` at c1, `dev` one commit ahead (c2) with HEAD on it, `origin/main` at c2.
    fn behind_origin(name: &str) -> (PathBuf, Repository, git2::Oid, git2::Oid) {
        let (dir, repo, c1) = with_main(name);
        let first = repo.find_commit(c1).expect("c");
        let c2 = own_commit(&repo, &dir, &first, "dev", NOW - 5 * DAY);
        drop(first);
        repo.reference("refs/remotes/origin/main", c2, true, "t")
            .expect("ref");
        (dir, repo, c1, c2)
    }

    #[test]
    fn sync_main_moves_a_main_that_is_behind_origin_and_logs_the_old_tip() {
        let (dir, repo, c1, c2) = behind_origin("sync");
        let a = sync_main(&dir, NOW).expect("sync");
        assert_eq!(a.done.len(), 1, "{a:#?}");
        assert_eq!(tip(&repo, "main"), c2.to_string());
        assert!(
            log_of(&dir).contains(&format!("\t{c1}\tsync\tmain<-origin/main\n")),
            "{}",
            log_of(&dir)
        );
        let again = sync_main(&dir, NOW).expect("sync");
        assert!(again.is_empty(), "nothing left to move: {again:#?}");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn sync_main_refuses_a_main_with_commits_origin_lacks() {
        let (dir, repo, _c1, c2) = behind_origin("sync-div");
        repo.set_head("refs/heads/main").expect("head");
        let c3 = commit_at(&repo, &dir, "own-on-main", NOW - DAY);
        let a = sync_main(&dir, NOW).expect("sync");
        assert!(a.done.is_empty(), "{a:#?}");
        assert!(reasons(&a).contains("no tiene"), "{a:#?}");
        assert_eq!(tip(&repo, "main"), c3.to_string(), "main did not move");
        assert_ne!(c3, c2);
        assert!(!log_of(&dir).contains("sync"), "no log line for a refusal");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn sync_main_in_the_checkout_needs_a_clean_tree_and_updates_the_files() {
        let (dir, repo, _c1, c2) = behind_origin("sync-wt");
        repo.set_head("refs/heads/main").expect("head");
        repo.checkout_head(Some(git2::build::CheckoutBuilder::new().force()))
            .expect("checkout");
        fs::write(dir.join("loose.txt"), "x").expect("write");
        let a = sync_main(&dir, NOW).expect("sync");
        assert!(
            a.done.is_empty() && reasons(&a).contains("sin commit"),
            "{a:#?}"
        );
        assert!(!dir.join("f-dev").exists());
        fs::remove_file(dir.join("loose.txt")).expect("rm");
        let a = sync_main(&dir, NOW).expect("sync");
        assert_eq!(a.done.len(), 1, "{a:#?}");
        assert_eq!(tip(&repo, "main"), c2.to_string());
        assert!(dir.join("f-dev").is_file(), "the checkout follows main");
        assert_eq!(head_name(&repo).as_deref(), Some("main"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn adopt_moves_main_up_and_leaves_uncommitted_files_byte_identical() {
        let (dir, repo, c1) = with_main("adopt-i");
        let first = repo.find_commit(c1).expect("c");
        let c2 = own_commit(&repo, &dir, &first, "feat", NOW - DAY);
        drop(first);
        fs::write(dir.join("a"), "edited, not committed").expect("write");
        fs::write(dir.join("u.txt"), "untracked").expect("write");
        let a = adopt(&dir, &[], NOW).expect("adopt");
        assert_eq!(a.done.len(), 1, "{a:#?}");
        assert_eq!(head_name(&repo).as_deref(), Some("main"));
        assert_eq!(tip(&repo, "main"), c2.to_string());
        assert_eq!(
            fs::read_to_string(dir.join("a")).expect("read"),
            "edited, not committed"
        );
        assert_eq!(
            fs::read_to_string(dir.join("u.txt")).expect("read"),
            "untracked"
        );
        assert_eq!(
            crate::worktree::dirty_count(&repo),
            Some(2),
            "still one modified and one untracked path"
        );
        assert!(
            log_of(&dir).contains(&format!("\t{c1}\tadopt\tmain<-feat\n")),
            "{}",
            log_of(&dir)
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn adopt_does_nothing_when_main_would_be_ahead_of_origin_main() {
        let (dir, repo, c1) = with_main("adopt-guard");
        let first = repo.find_commit(c1).expect("c");
        own_commit(&repo, &dir, &first, "feat", NOW - DAY);
        drop(first);
        repo.reference("refs/remotes/origin/main", c1, true, "t")
            .expect("ref");
        let a = adopt(&dir, &[], NOW).expect("adopt");
        assert!(a.done.is_empty(), "{a:#?}");
        assert!(reasons(&a).contains("por delante de origin/main"), "{a:#?}");
        assert_eq!(head_name(&repo).as_deref(), Some("feat"));
        assert_eq!(tip(&repo, "main"), c1.to_string());
        assert!(log_of(&dir).is_empty(), "no log line for a refusal");
        // once origin/main holds the tip, the same call goes through
        let t = repo.refname_to_id("refs/heads/feat").expect("tip");
        repo.reference("refs/remotes/origin/main", t, true, "t")
            .expect("ref");
        let a = adopt(&dir, &[], NOW).expect("adopt");
        assert_eq!(a.done.len(), 1, "{a:#?}");
        let _ = fs::remove_dir_all(dir);
    }

    /// `main` one commit past `old`, HEAD on `old`, working tree as `old` has it.
    fn main_ahead_of_checkout(name: &str) -> (PathBuf, Repository, git2::Oid) {
        let (dir, repo, c1) = with_main(name);
        let first = repo.find_commit(c1).expect("c");
        repo.branch("old", &first, false).expect("branch");
        drop(first);
        commit_at(&repo, &dir, "on-main", NOW - DAY);
        repo.set_head("refs/heads/old").expect("head");
        repo.checkout_head(Some(git2::build::CheckoutBuilder::new().force()))
            .expect("checkout");
        (dir, repo, c1)
    }

    #[test]
    fn adopt_moves_the_checkout_to_main_only_from_a_clean_tree() {
        let (dir, repo, c1) = main_ahead_of_checkout("adopt-ii");
        fs::write(dir.join("loose.txt"), "x").expect("write");
        let a = adopt(&dir, &[], NOW).expect("adopt");
        assert!(a.done.is_empty(), "{a:#?}");
        assert!(reasons(&a).contains("1 archivos sin commit"), "{a:#?}");
        assert_eq!(head_name(&repo).as_deref(), Some("old"));
        fs::remove_file(dir.join("loose.txt")).expect("rm");
        let a = adopt(&dir, &[], NOW).expect("adopt");
        assert_eq!(a.done.len(), 1, "{a:#?}");
        assert_eq!(head_name(&repo).as_deref(), Some("main"));
        assert!(dir.join("on-main").is_file(), "the tree is main's");
        assert!(
            log_of(&dir).contains(&format!("\t{c1}\tadopt\tHEAD=old->main\n")),
            "{}",
            log_of(&dir)
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn adopt_leaves_a_diverged_branch_unless_it_is_named() {
        let (dir, repo, c1) = with_main("adopt-iii");
        let first = repo.find_commit(c1).expect("c");
        own_commit(&repo, &dir, &first, "feat", NOW - DAY);
        drop(first);
        repo.set_head("refs/heads/main").expect("head");
        repo.checkout_head(Some(git2::build::CheckoutBuilder::new().force()))
            .expect("checkout");
        commit_at(&repo, &dir, "on-main", NOW - DAY);
        repo.set_head("refs/heads/feat").expect("head");
        repo.checkout_head(Some(git2::build::CheckoutBuilder::new().force()))
            .expect("checkout");
        let a = adopt(&dir, &[], NOW).expect("adopt");
        assert!(
            a.done.is_empty() && reasons(&a).contains("divergida"),
            "{a:#?}"
        );
        assert_eq!(head_name(&repo).as_deref(), Some("feat"));
        let a = adopt(&dir, &["feat".to_owned()], NOW).expect("adopt");
        assert_eq!(a.done.len(), 1, "{a:#?}");
        assert_eq!(head_name(&repo).as_deref(), Some("main"));
        assert!(exists(&repo, "feat"), "adopt never deletes the branch");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn adopt_refuses_when_a_linked_worktree_has_main() {
        let (dir, repo, c1) = with_main("adopt-wt");
        let first = repo.find_commit(c1).expect("c");
        own_commit(&repo, &dir, &first, "feat", NOW - DAY);
        drop(first);
        let wt = dir.parent().expect("p").join(format!(
            "{}-wt",
            dir.file_name().expect("n").to_string_lossy()
        ));
        add_worktree(&repo, "w-main", &wt, "main");
        let a = adopt(&dir, &[], NOW).expect("adopt");
        assert!(
            a.done.is_empty() && reasons(&a).contains("worktree"),
            "{a:#?}"
        );
        let _ = fs::remove_dir_all(dir);
        let _ = fs::remove_dir_all(wt);
    }

    fn add_worktree(repo: &Repository, name: &str, path: &Path, branch: &str) {
        let b = repo.find_branch(branch, BranchType::Local).expect("branch");
        let mut o = git2::WorktreeAddOptions::new();
        o.reference(Some(b.get()));
        repo.worktree(name, path, Some(&o)).expect("worktree");
    }

    #[test]
    fn a_checked_out_branch_the_base_holds_is_listed_as_in_use_and_not_as_recent() {
        // wave 6 item 6.3 (BUG-138): `feature jan-f` with no commit sat under «recientes»
        let (dir, repo, c1) = with_main("in-use");
        let c = repo.find_commit(c1).expect("c");
        repo.branch("docs/jan-f", &c, false).expect("b");
        add_worktree(&repo, "jan-f", &beside(&dir, "jan-f"), "docs/jan-f");
        let j = inspect(&dir, 30, NOW).expect("inspect");
        assert!(j.recent.iter().all(|n| n.name != "docs/jan-f"), "{j:#?}");
        assert!(j.merged.iter().all(|n| n.name != "docs/jan-f"), "{j:#?}");
        assert_eq!(
            j.in_use
                .iter()
                .map(|(n, why)| (n.name.as_str(), why.as_str()))
                .collect::<Vec<_>>(),
            [("docs/jan-f", "ya en la base")],
            "{j:#?}"
        );
        let _ = fs::remove_dir_all(beside(&dir, "jan-f"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn worktrees_go_only_when_clean_unlocked_on_a_branch_and_finished() {
        let (dir, repo, c1) = with_main("wts");
        let first = repo.find_commit(c1).expect("c");
        for b in [
            "done-ok",
            "done-dirty",
            "done-locked",
            "done-detached",
            "feat-u",
        ] {
            repo.branch(b, &first, false).expect("branch");
        }
        drop(first);
        let root = dir.parent().expect("p").join(format!(
            "{}-wts",
            dir.file_name().expect("n").to_string_lossy()
        ));
        fs::create_dir_all(&root).expect("mkdir");
        let at = |n: &str| root.join(n);
        add_worktree(&repo, "w-ok", &at("w-ok"), "done-ok");
        add_worktree(&repo, "w-dirty", &at("w-dirty"), "done-dirty");
        add_worktree(&repo, "w-locked", &at("w-locked"), "done-locked");
        add_worktree(&repo, "w-detached", &at("w-detached"), "done-detached");
        add_worktree(&repo, "w-unmerged", &at("w-unmerged"), "feat-u");
        fs::write(at("w-dirty").join("loose.txt"), "x").expect("write");
        repo.find_worktree("w-locked")
            .expect("wt")
            .lock(Some("in use"))
            .expect("lock");
        let wr = Repository::open(at("w-detached")).expect("open");
        let head = wr.head().expect("h").peel_to_commit().expect("c").id();
        wr.set_head_detached(head).expect("detach");
        drop(wr);
        let wr = Repository::open(at("w-unmerged")).expect("open");
        commit_at(&wr, &at("w-unmerged"), "u", NOW - DAY);
        drop(wr);

        let a = remove_worktrees(&dir, SweepClasses::default(), &[], NOW).expect("wts");
        assert_eq!(a.done.len(), 1, "{a:#?}");
        assert_eq!(a.done[0].class, "worktree");
        assert!(a.done[0].what.starts_with("done-ok@"), "{a:#?}");
        assert!(!at("w-ok").exists(), "the folder went");
        assert!(exists(&repo, "done-ok"), "the branch is left to the sweep");
        for kept in ["w-dirty", "w-locked", "w-detached", "w-unmerged"] {
            assert!(at(kept).exists(), "{kept} stays");
        }
        let why = reasons(&a);
        for key in ["sin commit", "bloqueado", "suelto", "no está en la base"] {
            assert!(why.contains(key), "{key} is said: {why}");
        }
        let line = format!("\t{}\tworktree\tdone-ok@", c1);
        assert!(log_of(&dir).contains(&line), "{}", log_of(&dir));
        assert_eq!(log_of(&dir).lines().count(), 1);

        // naming the unmerged branch lets its (clean) worktree go; still not the dirty one
        fs::remove_file(at("w-dirty").join("loose.txt")).expect("rm");
        let a = remove_worktrees(&dir, SweepClasses::default(), &["feat-u".to_owned()], NOW)
            .expect("wts");
        let gone: Vec<&str> = a.done.iter().map(|d| d.what.as_str()).collect();
        assert!(gone.iter().any(|w| w.starts_with("feat-u@")), "{a:#?}");
        assert!(gone.iter().any(|w| w.starts_with("done-dirty@")), "{a:#?}");
        assert!(at("w-locked").exists() && at("w-detached").exists());
        let _ = fs::remove_dir_all(dir);
        let _ = fs::remove_dir_all(root);
    }

    fn beside(dir: &Path, suffix: &str) -> PathBuf {
        let p = dir.parent().expect("p").join(format!(
            "{}-{suffix}",
            dir.file_name().expect("n").to_string_lossy()
        ));
        let _ = fs::remove_dir_all(&p);
        p
    }

    #[test]
    fn a_worktree_record_rewritten_to_name_another_folder_removes_nothing_there() {
        let (dir, repo, c1) = with_main("wt-foreign");
        let first = repo.find_commit(c1).expect("c");
        repo.branch("done-ok", &first, false).expect("branch");
        drop(first);
        let root = beside(&dir, "wts");
        fs::create_dir_all(&root).expect("mkdir");
        add_worktree(&repo, "w-ok", &root.join("w-ok"), "done-ok");
        // an unrelated checkout that passes every other rule: its `.git` is a file (naming a git directory of its
        // own), it is clean, and it stands on a branch of the same name
        let other = root.join("other");
        let other_git = root.join("other-gitdir");
        fs::create_dir_all(&other).expect("mkdir");
        let mut o = git2::RepositoryInitOptions::new();
        o.initial_head("done-ok")
            .no_dotgit_dir(true)
            .workdir_path(&other);
        let unrelated = Repository::init_opts(&other_git, &o).expect("init");
        commit_at(&unrelated, &other, "marker.txt", NOW - DAY);
        drop(unrelated);
        assert!(other.join(".git").is_file(), "the folder has a .git file");
        let record = repo.commondir().join("worktrees").join("w-ok");
        fs::write(
            record.join("gitdir"),
            format!(
                "{}\n",
                other.join(".git").to_string_lossy().replace('\\', "/")
            ),
        )
        .expect("gitdir");
        let listed = list(&repo).expect("list");
        assert_eq!(listed.len(), 1, "{listed:#?}");
        assert!(
            listed[0].merged && listed[0].dirty == Some(0) && !listed[0].missing,
            "the record reads as a finished worktree: {listed:#?}"
        );
        assert_eq!(
            fs::canonicalize(&listed[0].path).expect("real"),
            fs::canonicalize(&other).expect("real"),
            "and names the unrelated folder"
        );

        let a = remove_worktrees(&dir, SweepClasses::default(), &[], NOW).expect("wts");
        assert!(
            other.join("marker.txt").is_file(),
            "the unrelated folder keeps its file: {a:#?}"
        );
        assert!(a.done.is_empty(), "{a:#?}");
        assert!(reasons(&a).contains("no apunta al registro w-ok"), "{a:#?}");
        assert!(record.is_dir(), "the record stays");
        assert!(log_of(&dir).is_empty(), "no log line for a refusal");
        let _ = fs::remove_dir_all(dir);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_linked_worktree_whose_head_cannot_be_read_stops_sync_main_and_adopt() {
        let (dir, repo, c1, _c2) = behind_origin("sync-unreadable");
        let wt = beside(&dir, "wt");
        add_worktree(&repo, "w-main", &wt, "main");
        let head = repo
            .commondir()
            .join("worktrees")
            .join("w-main")
            .join("HEAD");
        fs::write(&head, "not a head\n").expect("head");

        let a = sync_main(&dir, NOW).expect("sync");
        assert_eq!(tip(&repo, "main"), c1.to_string(), "main did not move");
        assert!(a.done.is_empty(), "{a:#?}");
        assert!(
            reasons(&a).contains("el worktree w-main no se puede leer"),
            "the refusal names the record: {a:#?}"
        );
        assert!(log_of(&dir).is_empty(), "no log line for a refusal");

        let a = adopt(&dir, &[], NOW).expect("adopt");
        assert_eq!(tip(&repo, "main"), c1.to_string(), "main did not move");
        assert_eq!(head_name(&repo).as_deref(), Some("dev"));
        assert!(
            a.done.is_empty() && reasons(&a).contains("w-main"),
            "{a:#?}"
        );
        let _ = fs::remove_dir_all(dir);
        let _ = fs::remove_dir_all(wt);
    }

    #[test]
    fn a_record_without_gitdir_or_a_readable_head_stops_the_three_acts_until_the_sweep_removes_it()
    {
        let (dir, repo, c1, c2) = behind_origin("sync-headless");
        let ghost = repo.commondir().join("worktrees").join("ghost");
        fs::create_dir_all(&ghost).expect("mkdir");
        fs::write(ghost.join("HEAD"), "").expect("head");

        // the reading is what it was: a broken record, and not one of the unreadable ones
        let j = inspect(&dir, 90, NOW).expect("inspect");
        assert_eq!(j.broken_worktrees, ["ghost"], "{j:#?}");
        assert!(j.unreadable_worktrees.is_empty(), "{j:#?}");

        let a = sync_main(&dir, NOW).expect("sync");
        assert_eq!(tip(&repo, "main"), c1.to_string(), "main did not move");
        assert!(a.done.is_empty(), "{a:#?}");
        assert!(
            reasons(&a).contains("el registro de worktree ghost no tiene gitdir"),
            "the refusal names the record: {a:#?}"
        );
        assert!(log_of(&dir).is_empty(), "no log line for a refusal");

        let a = adopt(&dir, &[], NOW).expect("adopt");
        assert_eq!(tip(&repo, "main"), c1.to_string(), "main did not move");
        assert_eq!(head_name(&repo).as_deref(), Some("dev"));
        assert!(a.done.is_empty() && reasons(&a).contains("ghost"), "{a:#?}");

        // the sweep removes the record as it always did, and the next call moves main
        let s = sweep(&dir, &j, SweepClasses::default(), NOW).expect("sweep");
        assert_eq!(s.pruned_worktrees, ["ghost"], "{s:#?}");
        let a = sync_main(&dir, NOW).expect("sync");
        assert_eq!(a.done.len(), 1, "{a:#?}");
        assert_eq!(tip(&repo, "main"), c2.to_string());

        let other = scratch("rename-headless");
        let repo = init(&other, "master");
        commit_at(&repo, &other, "a", NOW - DAY);
        let ghost = repo.commondir().join("worktrees").join("ghost");
        fs::create_dir_all(&ghost).expect("mkdir");
        let a = rename_master(&other, NOW).expect("rename");
        assert!(a.done.is_empty() && reasons(&a).contains("ghost"), "{a:#?}");
        assert!(exists(&repo, "master") && !exists(&repo, "main"));
        assert!(log_of(&other).is_empty(), "no log line for a refusal");
        // a record without gitdir whose HEAD holds a commit id holds no branch: nothing to refuse
        fs::write(
            ghost.join("HEAD"),
            "0123456789abcdef0123456789abcdef01234567\n",
        )
        .expect("head");
        let a = rename_master(&other, NOW).expect("rename");
        assert_eq!(a.done.len(), 1, "{a:#?}");
        assert!(exists(&repo, "main") && !exists(&repo, "master"));
        let _ = fs::remove_dir_all(dir);
        let _ = fs::remove_dir_all(other);
    }

    #[test]
    fn a_worktree_that_gains_a_file_after_its_log_line_stays_and_the_log_says_it_was_refused() {
        let (dir, repo, c1) = with_main("wt-late");
        let first = repo.find_commit(c1).expect("c");
        repo.branch("done-ok", &first, false).expect("branch");
        drop(first);
        let wt = beside(&dir, "wt");
        add_worktree(&repo, "w-ok", &wt, "done-ok");
        // the worktree as the act listed and checked it: clean, nothing to keep
        let listed = list(&repo).expect("list");
        let f = &listed[0];
        assert_eq!(crate::worktree::keep_reason(f), None, "{f:#?}");
        // an editor writes a file before the removal
        fs::write(wt.join("late.txt"), "work").expect("write");

        let field = format!("done-ok@{}", f.path.display());
        let why = log_then_remove(&repo, f, c1, &field, NOW).expect_err("refused");
        assert!(why.contains("1 archivos sin commit"), "{why}");
        assert!(wt.join("late.txt").is_file(), "the file stays");
        assert!(repo.find_worktree("w-ok").is_ok(), "the record stays");
        assert_eq!(
            log_of(&dir),
            format!("{NOW}\t{c1}\tworktree\t{field}\n{NOW}\t{c1}\tworktree-refused\t{field}\n"),
            "the line of the act, then the line that says it was not done"
        );
        let _ = fs::remove_dir_all(dir);
        let _ = fs::remove_dir_all(wt);
    }

    #[test]
    fn a_worktree_that_changed_after_the_listing_is_not_removed_as_finished() {
        // BUG-47: `--finish` judged the listing; a change made before the removal lost its folder
        let (dir, repo, c1) = with_main("wt-changed");
        let first = repo.find_commit(c1).expect("c");
        repo.branch("done-ok", &first, false).expect("branch");
        drop(first);
        upstream(&repo, "done-ok", c1, true);
        let wt = beside(&dir, "wt");
        add_worktree(&repo, "w-ok", &wt, "done-ok");
        // Sounding's own lock of a held attempt: it is lifted only when the removal goes on
        lock_for_holder(&repo, "w-ok").expect("lock");
        let listed = list(&repo).expect("list")[0].clone();
        assert!(listed.finished(), "{listed:#?}");
        let finished = crate::worktree::Feature::finished;
        let attempt = |f: &crate::worktree::Feature, tip: Oid| {
            let mut out = Acts::default();
            let field = format!("done-ok@{}", f.path.display());
            remove_finished(&repo, f, tip, field, finished, NOW, &mut out);
            out
        };
        let stays = |out: &Acts| {
            assert!(out.done.is_empty(), "{out:#?}");
            assert!(
                reasons(out).contains("cambió desde que se leyó"),
                "{out:#?}"
            );
            assert!(waits_for_holder(&repo, "w-ok"), "the lock stays");
            assert_eq!(log_of(&dir), "", "nothing was announced");
        };

        // a file written after the listing
        fs::write(wt.join("late.txt"), "work").expect("write");
        stays(&attempt(&listed, c1));
        assert!(wt.join("late.txt").is_file(), "the file stays");
        fs::remove_file(wt.join("late.txt")).expect("rm");

        // a commit after the listing
        let linked = Repository::open(&wt).expect("open");
        let c2 = commit_at(&linked, &wt, "late", NOW);
        drop(linked);
        stays(&attempt(&listed, c1));
        // pushed and in the base too: it still reads finished, and is not the tip that was listed
        upstream(&repo, "done-ok", c2, true);
        repo.reference("refs/heads/main", c2, true, "t")
            .expect("main");
        assert!(list(&repo).expect("list")[0].finished());
        stays(&attempt(&listed, c1));
        assert!(wt.join("late").is_file(), "the folder stays");
        assert_eq!(tip_of(&repo, "done-ok"), Some(c2), "and so does the commit");

        // listed again and unchanged: it goes
        let again = list(&repo).expect("list")[0].clone();
        let out = attempt(&again, c2);
        assert_eq!(out.done.len(), 1, "{out:#?}");
        assert!(!wt.exists(), "{out:#?}");
        let _ = fs::remove_dir_all(dir);
        let _ = fs::remove_dir_all(wt);
    }

    #[test]
    fn the_new_acts_do_nothing_on_a_bare_repository() {
        let dir = scratch("bare");
        let repo = Repository::init_bare(&dir).expect("init");
        drop(repo);
        assert!(make_trunk(&dir, "dev", NOW).expect("t").is_empty());
        assert!(sync_main(&dir, NOW).expect("s").is_empty());
        assert!(adopt(&dir, &[], NOW).expect("a").is_empty());
        assert!(
            remove_worktrees(&dir, SweepClasses::default(), &[], NOW)
                .expect("w")
                .is_empty()
        );
        let s = sweep_named(&dir, &["x".to_owned()], false, NOW).expect("n");
        assert_eq!(s, Swept::default());
        let _ = fs::remove_dir_all(dir);
    }

    // ---- `--archive`: a tip the base does not hold is kept as a tag before its branch goes (B-61) ----

    /// The commit the tag `archive/<branch>` points at, when the tag exists.
    fn archive_tag(repo: &Repository, branch: &str) -> Option<git2::Oid> {
        let full = format!("refs/tags/archive/{branch}");
        repo.refname_to_id(&full).ok()
    }

    #[test]
    fn a_named_branch_with_its_own_commit_is_tagged_at_its_tip_before_it_goes() {
        let (dir, repo, c2) = feat_off_main("archive-named");
        let s = sweep_named(&dir, &["feat".to_owned()], true, NOW).expect("named");
        assert!(s.failed.is_empty(), "{s:#?}");
        assert_eq!(s.deleted_branches, ["feat"], "{s:#?}");
        assert_eq!(s.archived_tags, ["archive/feat"], "{s:#?}");
        assert!(!exists(&repo, "feat"), "the branch is gone");
        assert_eq!(
            archive_tag(&repo, "feat"),
            Some(c2),
            "the tag is at the old tip"
        );
        assert!(
            log_of(&dir).contains(&format!("\t{c2}\tnamed\tfeat\n")),
            "the deletion's log line is as before: {}",
            log_of(&dir)
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn an_archive_tag_on_another_commit_keeps_the_branch_and_is_named_in_the_failure() {
        let (dir, repo, c2) = feat_off_main("archive-clash");
        let c1 = tip_of(&repo, "main").expect("main");
        assert_ne!(c1, c2);
        repo.reference("refs/tags/archive/feat", c1, false, "t")
            .expect("tag");
        let s = sweep_named(&dir, &["feat".to_owned()], true, NOW).expect("named");
        assert!(s.deleted_branches.is_empty(), "{s:#?}");
        assert!(s.deleted.is_empty(), "{s:#?}");
        assert!(s.archived_tags.is_empty(), "{s:#?}");
        assert_eq!(s.failed.len(), 1, "{s:#?}");
        assert!(s.failed[0].what.ends_with("feat"), "{s:#?}");
        assert!(s.failed[0].error.contains("archive/feat"), "{s:#?}");
        assert_eq!(
            tip_of(&repo, "feat"),
            Some(c2),
            "the branch stays at its tip"
        );
        assert_eq!(
            archive_tag(&repo, "feat"),
            Some(c1),
            "the tag was not moved"
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn an_archive_tag_already_at_the_tip_is_taken_and_the_branch_goes() {
        let (dir, repo, c2) = feat_off_main("archive-same");
        repo.reference("refs/tags/archive/feat", c2, false, "t")
            .expect("tag");
        let s = sweep_named(&dir, &["feat".to_owned()], true, NOW).expect("named");
        assert!(s.failed.is_empty(), "{s:#?}");
        assert_eq!(s.archived_tags, ["archive/feat"], "{s:#?}");
        assert!(!exists(&repo, "feat"));
        assert_eq!(archive_tag(&repo, "feat"), Some(c2));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_merged_branch_swept_with_archive_goes_without_a_tag() {
        let (dir, repo) = scenario("archive-merged");
        let j = inspect(&dir, 90, NOW).expect("inspect");
        let archive = SweepClasses {
            archive: true,
            ..SweepClasses::default()
        };
        let s = sweep(&dir, &j, archive, NOW).expect("sweep");
        assert!(s.failed.is_empty(), "{s:#?}");
        assert_eq!(s.deleted_branches, ["done"], "{s:#?}");
        assert!(s.archived_tags.is_empty(), "{s:#?}");
        assert!(!exists(&repo, "done"));
        assert_eq!(
            archive_tag(&repo, "done"),
            None,
            "no tag for a merged branch"
        );
        // the same through a name: `done` is in the base, so no tag either
        let (dir2, repo2, c1) = with_main("archive-merged-named");
        let first = repo2.find_commit(c1).expect("c");
        repo2.branch("done", &first, false).expect("branch");
        drop(first);
        let s = sweep_named(&dir2, &["done".to_owned()], true, NOW).expect("named");
        assert_eq!(s.deleted_branches, ["done"], "{s:#?}");
        assert!(s.archived_tags.is_empty(), "{s:#?}");
        assert!(!exists(&repo2, "done"));
        assert_eq!(archive_tag(&repo2, "done"), None);
        let _ = fs::remove_dir_all(dir);
        let _ = fs::remove_dir_all(dir2);
    }

    #[test]
    fn the_classes_swept_with_archive_leave_a_tag_at_each_tip_the_base_lacks() {
        let (dir, repo) = scenario("archive-classes");
        let j = inspect(&dir, 90, NOW).expect("inspect");
        let branches = ["pushed-b", "gone-b", "old-b"];
        let tips: Vec<Option<git2::Oid>> = branches.iter().map(|b| tip_of(&repo, b)).collect();
        let all = SweepClasses {
            pushed: true,
            gone: true,
            stale: true,
            archive: true,
        };
        let s = sweep(&dir, &j, all, NOW).expect("sweep");
        assert!(s.failed.is_empty(), "{s:#?}");
        let mut tags = s.archived_tags.clone();
        tags.sort();
        assert_eq!(
            tags,
            ["archive/gone-b", "archive/old-b", "archive/pushed-b"],
            "{s:#?}"
        );
        for (b, t) in branches.iter().zip(&tips) {
            assert!(t.is_some(), "{b} had a tip");
            assert!(!exists(&repo, b), "{b} is gone");
            assert_eq!(archive_tag(&repo, b), *t, "{b} is kept at its tip");
        }
        assert_eq!(archive_tag(&repo, "done"), None, "merged: no tag");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_branch_that_moved_after_its_tip_was_taken_stays_and_the_tag_keeps_the_old_tip() {
        let (dir, repo, old) = feat_off_main("archive-moved");
        // the branch gets one more commit after its tip was read
        repo.set_head("refs/heads/feat").expect("head");
        let new = commit_at(&repo, &dir, "later", NOW - DAY);
        repo.set_head("refs/heads/main").expect("head");
        assert_ne!(old, new);
        let common = repo.commondir().to_path_buf();
        let err = archive_then_delete(&repo, &common, "feat", old, true)
            .expect_err("a moved branch is not deleted");
        assert!(err.contains("feat") && err.contains("se movió"), "{err}");
        assert!(err.contains(&new.to_string()), "{err}");
        assert!(err.contains("archive/feat"), "{err}");
        assert_eq!(
            tip_of(&repo, "feat"),
            Some(new),
            "the branch stays at its new commit"
        );
        assert_eq!(
            archive_tag(&repo, "feat"),
            Some(old),
            "the tag is at the old tip"
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_tag_found_on_another_commit_under_the_locks_keeps_the_branch() {
        let (dir, repo, c2) = feat_off_main("archive-tag-changed");
        let c1 = tip_of(&repo, "main").expect("main");
        repo.reference("refs/tags/archive/feat", c1, false, "t")
            .expect("tag");
        let why = delete_locked(&repo, "feat", c2)
            .expect("no git failure")
            .expect_err("the branch stays");
        assert!(
            why.contains("archive/feat") && why.contains("cambió"),
            "{why}"
        );
        assert_eq!(
            tip_of(&repo, "feat"),
            Some(c2),
            "the branch stays at its tip"
        );
        assert_eq!(
            archive_tag(&repo, "feat"),
            Some(c1),
            "the tag was not touched"
        );
        let locks = repo.commondir().join("refs");
        assert!(
            !locks.join("heads").join("feat.lock").exists(),
            "the lock is released"
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_branch_whose_lock_another_process_holds_stays_and_its_tag_is_written() {
        let (dir, repo, c2) = feat_off_main("archive-locked");
        let common = repo.commondir().to_path_buf();
        let lock = common.join("refs").join("heads").join("feat.lock");
        fs::write(&lock, b"").expect("lock");
        let got = archive_then_delete(&repo, &common, "feat", c2, true);
        let _ = fs::remove_file(&lock);
        let err = got.expect_err("a locked branch is not deleted");
        assert!(err.contains("archive/feat"), "{err}");
        assert_eq!(
            tip_of(&repo, "feat"),
            Some(c2),
            "the branch stays at its tip"
        );
        assert_eq!(
            archive_tag(&repo, "feat"),
            Some(c2),
            "the tag is at the tip"
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn an_archived_branch_takes_its_configuration_with_it() {
        let (dir, repo, c2) = feat_off_main("archive-config");
        upstream(&repo, "feat", c2, false);
        let before = repo.config().expect("cfg");
        assert!(
            before.get_string("branch.feat.remote").is_ok(),
            "set beforehand"
        );
        drop(before);
        let s = sweep_named(&dir, &["feat".to_owned()], true, NOW).expect("named");
        assert!(s.failed.is_empty(), "{s:#?}");
        assert!(!exists(&repo, "feat"));
        assert_eq!(archive_tag(&repo, "feat"), Some(c2));
        let after = Repository::open(&dir).expect("open").config().expect("cfg");
        for key in ["branch.feat.remote", "branch.feat.merge"] {
            assert!(after.get_string(key).is_err(), "{key} is gone");
        }
        let _ = fs::remove_dir_all(dir);
    }

    /// BUG-177 (b): the branch goes, and the configuration that could not be removed is said once.
    #[test]
    fn a_configuration_that_cannot_be_removed_is_said() {
        let (dir, repo, c2) = feat_off_main("archive-config-locked");
        upstream(&repo, "feat", c2, false);
        let lock = repo.commondir().join("config.lock");
        fs::write(&lock, b"").expect("lock");
        let got = sweep_named(&dir, &["feat".to_owned()], true, NOW);
        let _ = fs::remove_file(&lock);
        let s = got.expect("named");
        assert!(s.failed.is_empty(), "{s:#?}");
        assert_eq!(s.deleted_branches, ["feat"], "{s:#?}");
        assert!(!exists(&repo, "feat"));
        assert_eq!(archive_tag(&repo, "feat"), Some(c2));
        assert_eq!(s.config_left.len(), 1, "{s:#?}");
        assert!(
            s.config_left[0].starts_with("la configuración de feat no se pudo quitar: "),
            "{s:#?}"
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_named_branch_without_archive_goes_and_leaves_no_tag() {
        let (dir, repo, _c2) = feat_off_main("archive-off");
        let s = sweep_named(&dir, &["feat".to_owned()], false, NOW).expect("named");
        assert_eq!(s.deleted_branches, ["feat"], "{s:#?}");
        assert!(s.archived_tags.is_empty(), "{s:#?}");
        assert!(!exists(&repo, "feat"));
        assert_eq!(archive_tag(&repo, "feat"), None);
        let tags = repo.references_glob("refs/tags/*").expect("tags").count();
        assert_eq!(tags, 0, "no tag at all");
        let _ = fs::remove_dir_all(dir);
    }

    /// BUG-177 (a): a branch checked out after the caller looked is seen again under the locks and stays.
    #[test]
    fn a_branch_checked_out_after_the_first_look_stays() {
        let (dir, repo, c2) = feat_off_main("locked-checkout");
        repo.reference("refs/tags/archive/feat", c2, false, "t")
            .expect("tag");
        let wt = beside(&dir, "wt");
        add_worktree(&repo, "feat-wt", &wt, "feat");
        let why = delete_locked(&repo, "feat", c2)
            .expect("no git failure")
            .expect_err("a checked-out branch stays");
        assert!(why.contains("está en un checkout o worktree"), "{why}");
        assert!(why.contains("archive/feat"), "{why}");
        assert_eq!(
            tip_of(&repo, "feat"),
            Some(c2),
            "the branch stays at its tip"
        );
        let _ = fs::remove_dir_all(dir);
        let _ = fs::remove_dir_all(wt);
    }

    /// BUG-177 (e): without `archive`, a branch found on another commit than the one judged is not deleted.
    #[test]
    fn a_branch_that_moved_is_not_deleted_without_archive() {
        let (dir, repo, old) = feat_off_main("plain-moved");
        // the branch gets one more commit after its tip was read
        repo.set_head("refs/heads/feat").expect("head");
        let new = commit_at(&repo, &dir, "later", NOW - DAY);
        repo.set_head("refs/heads/main").expect("head");
        assert_ne!(old, new);
        let common = repo.commondir().to_path_buf();
        let err =
            delete_branch(&repo, &common, "feat", old).expect_err("a moved branch is not deleted");
        assert!(err.contains("feat") && err.contains("se movió"), "{err}");
        assert!(err.contains(&new.to_string()), "{err}");
        assert!(!err.contains("archive/"), "no tag is named: {err}");
        assert_eq!(
            tip_of(&repo, "feat"),
            Some(new),
            "the branch stays at its new commit"
        );
        // on the tip judged it goes
        delete_branch(&repo, &common, "feat", new).expect("on its tip the branch goes");
        assert!(!exists(&repo, "feat"));
        let _ = fs::remove_dir_all(dir);
    }

    /// BUG-177 (c): a deleted branch leaves no reflog file, with and without `archive`, and a nested name leaves no
    /// emptied folder either. The file is there before the deletion, so the test cannot pass on nothing.
    #[test]
    fn a_deleted_branch_leaves_no_reflog() {
        for archive in [true, false] {
            for name in ["feat", "feat/rl"] {
                let way = if archive { "archive" } else { "plain" };
                let (dir, repo, c1) =
                    with_main(&format!("reflog-{way}-{}", name.replace('/', "_")));
                let first = repo.find_commit(c1).expect("c");
                repo.branch(name, &first, false).expect("branch");
                drop(first);
                let refname = format!("refs/heads/{name}");
                let sig = git2::Signature::now("t", "t@example.invalid").expect("sig");
                let mut log = repo.reflog(&refname).expect("reflog");
                log.append(c1, &sig, Some("branch: Created from main"))
                    .expect("append");
                log.write().expect("write reflog");
                drop(log);
                let common = repo.commondir().to_path_buf();
                let heads = common.join("logs").join("refs").join("heads");
                let file = name.split('/').fold(heads.clone(), |p, s| p.join(s));
                assert!(
                    file.is_file(),
                    "{way} {name}: the reflog file is there before"
                );
                let got = archive_then_delete(&repo, &common, name, c1, archive);
                assert_eq!(
                    got,
                    Ok((archive.then(|| format!("archive/{name}")), None)),
                    "{way} {name}"
                );
                assert!(!exists(&repo, name), "{way} {name}: the branch is gone");
                assert!(
                    !file.exists(),
                    "{way} {name}: the reflog file is still there"
                );
                assert!(
                    !heads.join("feat").exists(),
                    "{way} {name}: logs/refs/heads/feat is still there"
                );
                assert!(heads.is_dir(), "{way} {name}: logs/refs/heads remains");
                let _ = fs::remove_dir_all(dir);
            }
        }
    }
}
