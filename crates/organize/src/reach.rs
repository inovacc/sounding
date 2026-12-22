//! What a repository holds, read from git: the commits its references, its stashes and its HEAD reach (operator's
//! decision 13 of 2026-12-18: an object no reference reaches goes at git's next clean-up, so it is not held), and the
//! commits a branch has beyond them. `keep` asks it before it lets a copy go; `duplicates` asks it for a branch the
//! index cannot judge.
//!
//! What a repository reaches is read once, in one walk from all its tips together: the cost is the number of commits
//! it reaches, whatever the number of references. A question about one commit is then a lookup in a set.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use git2::{ObjectType, Oid, Repository};
use github::git::repository::Repository as Reftable;

use crate::reftable;

/// What the references, the stashes and the HEAD of one repository hold.
pub(crate) struct Reached {
    /// Every commit reachable from a tip.
    commits: HashSet<Oid>,
    /// What a reference names itself: its target (a tag's own object) and the object that target peels to (a tree or
    /// a blob a tag points at).
    named: HashSet<Oid>,
    /// The commits the references, the stashes and HEAD point at, each once.
    tips: Vec<Oid>,
}

impl Reached {
    /// Reads what `repo` reaches: one walk from every reference (branches, tags, remote-tracking and any other), every
    /// stash entry and HEAD. A reference whose object is missing reaches nothing and is left out.
    ///
    /// # Errors
    /// Fails when the references cannot be listed or a commit under a tip cannot be read.
    pub(crate) fn of(repo: &Repository) -> Result<Self, git2::Error> {
        let mut named = HashSet::new();
        let mut tips: Vec<Oid> = Vec::new();
        for reference in repo.references()? {
            let reference = reference?;
            if let Some(target) = reference.target() {
                named.insert(target);
            }
            if let Ok(object) = reference.peel(ObjectType::Any) {
                named.insert(object.id());
                if object.kind() == Some(ObjectType::Commit) {
                    tips.push(object.id());
                }
            }
        }
        if let Some(head) = repo.head().ok().and_then(|h| h.peel_to_commit().ok()) {
            tips.push(head.id());
        }
        tips.extend(stash_entries(repo));
        tips.retain(|tip| repo.find_commit(*tip).is_ok());
        tips.sort_unstable();
        tips.dedup();

        let mut walk = repo.revwalk()?;
        for tip in &tips {
            walk.push(*tip)?;
        }
        let mut commits = HashSet::new();
        for oid in walk {
            commits.insert(oid?);
        }
        Ok(Self {
            commits,
            named,
            tips,
        })
    }

    /// What a reftable repository reaches, read through the `github` crate ([`reftable::reached`]). Its HEAD and the
    /// stash entries under the newest one are not read: a detached HEAD or an older stash there reaches nothing here.
    fn of_reftable(repo: &Reftable) -> Result<Self, String> {
        let (commits, named) = reftable::reached(repo)?;
        Ok(Self {
            commits,
            named,
            tips: Vec::new(),
        })
    }

    /// Whether `oid` is held: a commit a tip reaches, or the object a reference names (a tag's own object, the tree or
    /// blob a tag points at).
    pub(crate) fn holds(&self, oid: Oid) -> bool {
        self.commits.contains(&oid) || self.named.contains(&oid)
    }

    /// Whether the commit some reference, stash or HEAD of `repo` points at has the file `rel` (a path with `/`) with
    /// the content `blob`: how uncommitted work brought as a commit is held. Only the tips are read, not every commit
    /// under them: a file held only by an older commit answers no, which keeps a copy waiting and loses nothing.
    pub(crate) fn holds_file(&self, repo: &Repository, rel: &str, blob: Oid) -> bool {
        let path = Path::new(rel);
        self.tips.iter().any(|tip| {
            repo.find_commit(*tip)
                .and_then(|c| c.tree())
                .is_ok_and(|tree| tree.get_path(path).is_ok_and(|e| e.id() == blob))
        })
    }

    /// How many commits `tip` reaches in `repo` that this does not hold. The walk stops at each held commit: all
    /// under it is held too.
    ///
    /// # Errors
    /// Fails when a commit on the way cannot be read (a missing object, a damaged one).
    pub(crate) fn beyond(&self, repo: &Repository, tip: Oid) -> Result<u32, git2::Error> {
        let mut seen: HashSet<Oid> = HashSet::new();
        let mut stack = vec![tip];
        let mut count = 0u32;
        while let Some(id) = stack.pop() {
            if self.commits.contains(&id) || !seen.insert(id) {
                continue;
            }
            let commit = repo.find_commit(id)?;
            count = count
                .checked_add(1)
                .ok_or_else(|| git2::Error::from_str("más commits de los que se pueden contar"))?;
            stack.extend(commit.parent_ids());
        }
        Ok(count)
    }
}

/// The commit of every stash entry of a holder: what `refs/stash` itself points at (the newest, reached by the
/// reference even with no reflog), and the older ones, which live in its reflog. A reflog that cannot be read gives
/// the newest only: a holder then holds less, which only keeps a copy waiting.
fn stash_entries(repo: &Repository) -> Vec<Oid> {
    // reading the reflog of a reference that does not exist makes its empty log file: reading writes nothing
    let Ok(reference) = repo.find_reference("refs/stash") else {
        return Vec::new();
    };
    let mut out: Vec<Oid> = reference.target().into_iter().collect();
    if let Ok(log) = repo.reflog("refs/stash") {
        out.extend(log.iter().map(|e| e.id_new()));
    }
    out
}

/// A repository opened for reading its history: with libgit2, or, when its references are stored as reftable (which
/// libgit2 cannot open), with the `github` crate, the same door [`crate::reftable::open`] gives the plan and apply.
pub(crate) enum Door {
    Git(Repository),
    Reftable(Box<Reftable>),
}

impl Door {
    /// Opens the repository at `path`.
    ///
    /// # Errors
    /// Git's own words when neither door opens it.
    pub(crate) fn open(path: &Path) -> Result<Self, String> {
        match git::open_repository(path) {
            Ok(repo) => Ok(Self::Git(repo)),
            Err(e) => match reftable::open(path) {
                Some(repo) => Ok(Self::Reftable(Box::new(repo))),
                None => Err(match e {
                    git::GitError::Git(inner) => inner.message().to_owned(),
                    other => other.to_string(),
                }),
            },
        }
    }

    /// What this repository reaches ([`Reached`]).
    ///
    /// # Errors
    /// Git's own words when its references or a commit under them cannot be read.
    pub(crate) fn reached(&self) -> Result<Reached, String> {
        match self {
            Self::Git(repo) => Reached::of(repo).map_err(|e| e.message().to_owned()),
            Self::Reftable(repo) => Reached::of_reftable(repo),
        }
    }

    /// How many commits `tip` reaches here that `held` does not hold.
    ///
    /// # Errors
    /// Git's own words when a commit on the way cannot be read.
    pub(crate) fn beyond(&self, tip: Oid, held: &Reached) -> Result<u32, String> {
        match self {
            Self::Git(repo) => held.beyond(repo, tip).map_err(|e| e.message().to_owned()),
            Self::Reftable(repo) => reftable::beyond(repo, tip, &held.commits),
        }
    }
}

/// Counts, with git, the commits a copy's branch has that its canonical copy does not hold. Each repository is opened
/// once and what a canonical copy reaches is read once, however many branches and copies ask.
#[derive(Default)]
pub(crate) struct Judge {
    /// By the canonical copy's folder: what it reaches, or why it could not be read.
    reached: HashMap<String, Result<Reached, String>>,
    /// By folder: the repository opened, or why it could not be.
    doors: HashMap<String, Result<Door, String>>,
}

impl Judge {
    /// The commits reachable from `tip` in the repository at `copy` that no reference, stash or HEAD of the one at
    /// `canonical` reaches.
    ///
    /// # Errors
    /// Git's own words when either repository, or a commit on the way, cannot be read; the canonical copy is named
    /// when the failure is its own.
    pub(crate) fn own_commits(
        &mut self,
        canonical: &str,
        copy: &str,
        tip: &str,
    ) -> Result<u32, String> {
        let tip = Oid::from_str(tip).map_err(|e| e.message().to_owned())?;
        let held = self
            .reached
            .entry(canonical.to_owned())
            .or_insert_with(|| Door::open(Path::new(canonical)).and_then(|door| door.reached()));
        let door = self
            .doors
            .entry(copy.to_owned())
            .or_insert_with(|| Door::open(Path::new(copy)));
        match (held, door) {
            (Ok(held), Ok(door)) => door.beyond(tip, held),
            (Err(e), _) => Err(format!("la canónica: {e}")),
            (_, Err(e)) => Err(e.clone()),
        }
    }
}
