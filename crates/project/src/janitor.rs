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
use crate::worktree::{base_branch, list};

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
    /// Every other branch that is not the base or a copy: recent, neither in the base nor fully on a remote.
    pub recent: Vec<BranchNote>,
    /// `copia/*` branches Organizar brought from other copies.
    pub copies: usize,
    pub worktrees: usize,
    /// Worktrees git lists whose folder is gone.
    pub missing_worktrees: Vec<String>,
    /// Folders of `.git/worktrees` with no `gitdir` file: git does not list them, and they still block branches.
    pub broken_worktrees: Vec<String>,
}

impl Janitor {
    /// The branches and worktrees beyond the base that the person has to keep in mind: every branch but the base and
    /// the copies, plus every worktree.
    #[must_use]
    pub fn blast_radius(&self) -> usize {
        self.branches.saturating_sub(1 + self.copies) + self.worktrees
    }
}

/// The branches checked out in the main checkout or a worktree.
fn checked_out(repo: &Repository) -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(h) = repo.head()
        && let Some(n) = h.shorthand()
    {
        out.push(n.to_owned());
    }
    for f in list(repo).unwrap_or_default() {
        if let Some(b) = f.branch {
            out.push(b);
        }
    }
    out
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
    let base = base_branch(&repo);
    let base_tip = repo
        .find_branch(&base, BranchType::Local)
        .ok()
        .and_then(|b| b.get().peel_to_commit().ok().map(|c| c.id()));
    let busy = checked_out(&repo);
    let cfg = repo.config()?;
    let mut j = Janitor {
        repo: repo.workdir().unwrap_or_else(|| repo.path()).to_path_buf(),
        base: base.clone(),
        branches: 0,
        merged: Vec::new(),
        pushed: Vec::new(),
        gone: Vec::new(),
        stale: Vec::new(),
        recent: Vec::new(),
        copies: 0,
        worktrees: 0,
        missing_worktrees: Vec::new(),
        broken_worktrees: broken_worktree_records(repo.commondir()),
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
            if !is_busy {
                j.merged.push(note.clone());
                listed = true;
            }
        } else {
            if !is_busy
                && remote_ref
                    .as_deref()
                    .is_some_and(|r| remote_holds(&repo, r, tip.id()))
            {
                j.pushed.push(note.clone());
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
}

/// One branch [`sweep`] deleted, with the commit it pointed at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Deleted {
    pub name: String,
    pub tip: String,
    /// `merged`, `pushed`, `gone` or `stale`.
    pub class: String,
}

/// Something [`sweep`] could not do; the sweep went on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Failure {
    pub what: String,
    pub error: String,
}

/// What [`sweep`] removed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Swept {
    pub deleted_branches: Vec<String>,
    pub deleted: Vec<Deleted>,
    pub pruned_worktrees: Vec<String>,
    pub failed: Vec<Failure>,
}

/// Clears the read-only attribute on `dir` and every directory under it (a read-only folder makes git's own
/// `rmdir` fail on Windows).
fn clear_readonly(dir: &Path) {
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    set_writable(dir);
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            clear_readonly(&p);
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

fn delete_branch(repo: &Repository, common: &Path, name: &str) -> Result<(), git2::Error> {
    if repo
        .find_branch(name, BranchType::Local)
        .and_then(|mut b| b.delete())
        .is_ok()
    {
        return Ok(());
    }
    for sub in [
        &["refs", "heads"][..],
        &["logs", "refs", "heads"][..],
        &["worktrees"][..],
    ] {
        clear_readonly(&sub.iter().fold(common.to_path_buf(), |p, s| p.join(s)));
    }
    match repo.find_branch(name, BranchType::Local) {
        Ok(mut b) => b.delete(),
        Err(_) => Ok(()),
    }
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
/// `{now}\t{tip}\t{class}\t{name}`; a branch whose line cannot be written stays. A failure on one branch or record is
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
    let base_tip = repo
        .find_branch(&found.base, BranchType::Local)?
        .get()
        .peel_to_commit()?
        .id();
    let mut out = Swept {
        deleted_branches: Vec::new(),
        deleted: Vec::new(),
        pruned_worktrees: Vec::new(),
        failed: Vec::new(),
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
    // 2. what is checked out now
    let busy = checked_out(&repo);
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
    let log_path = common.join("sounding-janitor.log");
    for (name, class) in candidates {
        if name == found.base
            || name == "main"
            || name.starts_with("copia/")
            || busy.iter().any(|b| b == name)
        {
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
        let line = format!("{now}\t{tip}\t{class}\t{name}\n");
        let logged = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)
            .and_then(|mut f| f.write_all(line.as_bytes()));
        if let Err(e) = logged {
            fail(
                &mut out,
                format!("anotar la rama {name} en el registro"),
                e.to_string(),
            );
            continue;
        }
        // 7. delete
        drop(b);
        match delete_branch(&repo, &common, name) {
            Ok(()) => {
                out.deleted_branches.push(name.to_owned());
                out.deleted.push(Deleted {
                    name: name.to_owned(),
                    tip: tip.to_string(),
                    class: class.to_owned(),
                });
            }
            Err(e) => fail(
                &mut out,
                format!("borrar la rama {name}"),
                e.message().to_owned(),
            ),
        }
    }
    Ok(out)
}

/// Renames `master` to `main` in the main repository of `path` when no local `main` exists and no linked worktree has
/// `master` checked out. The main checkout follows when it was on `master`. Returns whether it renamed.
///
/// # Errors
/// Fails when `path` is not a repository or git refuses the rename.
pub fn rename_master(path: &Path) -> Result<bool, ProjectError> {
    let repo = crate::worktree::main_repository(path)?;
    let has = |n: &str| repo.find_branch(n, BranchType::Local).is_ok();
    if has("main") || !has("master") {
        return Ok(false);
    }
    if list(&repo)?
        .iter()
        .any(|f| f.branch.as_deref() == Some("master"))
    {
        return Ok(false);
    }
    let on_master = repo
        .head()
        .ok()
        .and_then(|h| h.shorthand().map(str::to_owned))
        .as_deref()
        == Some("master");
    repo.find_branch("master", BranchType::Local)?
        .rename("main", false)?;
    if on_master
        && repo
            .head()
            .ok()
            .and_then(|h| h.shorthand().map(str::to_owned))
            .as_deref()
            != Some("main")
    {
        repo.set_head("refs/heads/main")?;
    }
    Ok(true)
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
        assert!(rename_master(&dir).expect("rename"));
        assert!(exists(&repo, "main") && !exists(&repo, "master"));
        assert_eq!(repo.head().expect("head").shorthand(), Some("main"));

        repo.branch("master", &first, false).expect("branch");
        assert!(!rename_master(&dir).expect("rename"), "main exists");
        assert!(exists(&repo, "main") && exists(&repo, "master"));
        assert_eq!(repo.head().expect("head").shorthand(), Some("main"));
        let _ = fs::remove_dir_all(dir);
    }
}
