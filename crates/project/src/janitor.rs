//! The branch janitor (operator, 2026-11-14: *"evitar el blast radius que yo tengo con tantas branches, workstreams"*):
//! per repository, which branches the base already holds, which lost their upstream, which went stale, the copies
//! Organizar brought, and the worktrees whose folder is gone. It reads; [`sweep`] removes only what loses nothing: a
//! branch the base holds that no worktree has checked out, and the record of a worktree whose folder no longer exists.

use std::path::{Path, PathBuf};

use git2::{BranchType, Repository};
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
}

/// What one repository holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Janitor {
    pub repo: PathBuf,
    pub base: String,
    pub branches: usize,
    /// Branches the base holds, checked out nowhere: deleting them loses nothing.
    pub merged: Vec<BranchNote>,
    /// Branches whose upstream branch no longer exists on the remote they track.
    pub gone: Vec<BranchNote>,
    /// Branches the base does not hold whose last commit is older than the stale age.
    pub stale: Vec<BranchNote>,
    /// `copia/*` branches Organizar brought from other copies.
    pub copies: usize,
    pub worktrees: usize,
    /// Worktrees git lists whose folder is gone.
    pub missing_worktrees: Vec<String>,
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
    let mut j = Janitor {
        repo: repo.workdir().unwrap_or_else(|| repo.path()).to_path_buf(),
        base: base.clone(),
        branches: 0,
        merged: Vec::new(),
        gone: Vec::new(),
        stale: Vec::new(),
        copies: 0,
        worktrees: 0,
        missing_worktrees: Vec::new(),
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
        };
        // an upstream configured whose remote-tracking branch is gone
        let cfg = repo.config()?;
        let remote = cfg.get_string(&format!("branch.{name}.remote")).ok();
        let merge = cfg.get_string(&format!("branch.{name}.merge")).ok();
        if let (Some(r), Some(m)) = (remote, merge)
            && r != "."
            && let Some(short) = m.strip_prefix("refs/heads/")
            && repo
                .find_reference(&format!("refs/remotes/{r}/{short}"))
                .is_err()
        {
            j.gone.push(note.clone());
        }
        if merged {
            if !busy.contains(&name) {
                j.merged.push(note);
            }
        } else if now - tip.time().seconds() > stale_days * 86_400 {
            j.stale.push(note);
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

/// What [`sweep`] removed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Swept {
    pub deleted_branches: Vec<String>,
    pub pruned_worktrees: Vec<String>,
}

/// Deletes the branches `inspect` found merged and prunes the worktrees whose folder is gone. Each branch is checked
/// again just before it goes: still held by the base, still checked out nowhere.
///
/// # Errors
/// Fails when the repository cannot be read or git fails.
pub fn sweep(path: &Path, found: &Janitor) -> Result<Swept, ProjectError> {
    let repo = crate::worktree::main_repository(path)?;
    let busy = checked_out(&repo);
    let base_tip = repo
        .find_branch(&found.base, BranchType::Local)?
        .get()
        .peel_to_commit()?
        .id();
    let mut out = Swept {
        deleted_branches: Vec::new(),
        pruned_worktrees: Vec::new(),
    };
    for note in &found.merged {
        if busy.contains(&note.name) {
            continue;
        }
        let Ok(mut b) = repo.find_branch(&note.name, BranchType::Local) else {
            continue;
        };
        let Ok(tip) = b.get().peel_to_commit() else {
            continue;
        };
        if tip.id() == base_tip
            || repo
                .graph_descendant_of(base_tip, tip.id())
                .unwrap_or(false)
        {
            b.delete()?;
            out.deleted_branches.push(note.name.clone());
        }
    }
    for name in &found.missing_worktrees {
        if let Ok(wt) = repo.find_worktree(name)
            && !wt.path().exists()
        {
            wt.prune(None)?;
            out.pruned_worktrees.push(name.clone());
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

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

    #[test]
    fn the_janitor_names_merged_gone_and_stale_branches_and_sweeps_only_the_merged() {
        let dir = scratch("sweep");
        let mut o = git2::RepositoryInitOptions::new();
        o.initial_head("main");
        let repo = Repository::init_opts(&dir, &o).expect("init");
        let day = 86_400;
        let now = 1_000 * day;
        let first = repo
            .find_commit(commit_at(&repo, &dir, "a", now - 400 * day))
            .expect("c");
        // merged: a branch at a commit main holds
        repo.branch("done-work", &first, false).expect("branch");
        // stale: an old unmerged commit
        repo.branch("old-idea", &first, false).expect("branch");
        repo.set_head("refs/heads/old-idea").expect("head");
        commit_at(&repo, &dir, "b", now - 200 * day);
        // fresh unmerged
        repo.set_head("refs/heads/main").expect("head");
        repo.checkout_head(Some(git2::build::CheckoutBuilder::new().force()))
            .expect("co");
        repo.branch("new-idea", &first, false).expect("branch");
        repo.set_head("refs/heads/new-idea").expect("head");
        commit_at(&repo, &dir, "c", now - day);
        repo.set_head("refs/heads/main").expect("head");
        repo.checkout_head(Some(git2::build::CheckoutBuilder::new().force()))
            .expect("co");
        // a copy Organizar brought, and a branch whose upstream is gone
        repo.branch("copia/other/main", &first, false)
            .expect("branch");
        repo.branch("tracked", &first, false).expect("branch");
        let mut cfg = repo.config().expect("cfg");
        cfg.set_str("branch.tracked.remote", "origin").expect("cfg");
        cfg.set_str("branch.tracked.merge", "refs/heads/tracked")
            .expect("cfg");

        let j = inspect(&dir, 90, now).expect("inspect");
        let names = |v: &[BranchNote]| v.iter().map(|n| n.name.clone()).collect::<Vec<_>>();
        assert_eq!(j.base, "main");
        assert_eq!(j.branches, 6);
        assert_eq!(j.copies, 1);
        assert_eq!(names(&j.merged), ["done-work", "tracked"], "{j:#?}");
        assert_eq!(names(&j.gone), ["tracked"]);
        assert_eq!(names(&j.stale), ["old-idea"]);
        assert_eq!(j.blast_radius(), 4);

        let s = sweep(&dir, &j).expect("sweep");
        assert_eq!(s.deleted_branches, ["done-work", "tracked"]);
        for kept in ["main", "old-idea", "new-idea", "copia/other/main"] {
            assert!(
                repo.find_branch(kept, BranchType::Local).is_ok(),
                "{kept} stays"
            );
        }
        let _ = fs::remove_dir_all(dir);
    }
}
