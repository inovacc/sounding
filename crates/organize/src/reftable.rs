//! Destinations whose refs are stored as `extensions.refstorage = reftable`. libgit2 cannot open such a repository, so
//! the `github` crate (a port of git's reftable backend) reads its refs and objects and writes the refs Organizar adds.
//!
//! What it does: [`open`] finds out that a target is one (libgit2 failed and the crate opens it as reftable; any other
//! failure stays libgit2's), [`import`] copies into the target's object store the objects a branch needs that the target
//! lacks (reachable from the branch tip, stopping at what the target already has) and creates each ref create-only.
//! What it does not do: write a reflog (the crate has no log blocks: git shows no history for a ref added here), move or
//! delete a ref, and bring uncommitted work (`wip`) or tags.

use std::collections::HashSet;
use std::path::Path;

use git2::{Oid, Repository as Git2};
use github::git::hash::{HashAlgo, ObjectId};
use github::git::object::ObjectType;
use github::git::odb::ObjectDatabase;
use github::git::partial::{copy_all_objects, missing_reachable};
use github::git::refs::RefCreateError;
use github::git::repository::Repository;
use github::git::revision::Pool;

/// The crate's view of the repository at `path` when it stores its refs as reftable; `None` for anything else (a
/// repository libgit2 can open, a folder that is not a repository, a damaged one).
pub(crate) fn open(path: &Path) -> Option<Repository> {
    let dotgit = path.join(".git");
    let git_dir = if dotgit.is_dir() {
        dotgit
    } else {
        path.to_path_buf()
    };
    Repository::open(&git_dir)
        .ok()
        .filter(|r| r.refs.is_reftable())
}

/// The crate's object id for libgit2's.
pub(crate) fn object_id(oid: Oid, algo: HashAlgo) -> Result<ObjectId, String> {
    ObjectId::from_hex(&oid.to_string(), algo).map_err(|e| e.to_string())
}

/// `refs/heads/*` tips as `(name after refs/heads/, commit)`, and every ref name (`refs/...`).
pub(crate) type Refs = (Vec<(String, Oid)>, Vec<String>);

/// The refs of a reftable repository: see [`Refs`].
pub(crate) fn refs(repo: &Repository) -> Result<Refs, String> {
    let mut heads = Vec::new();
    let mut names = Vec::new();
    for (name, id) in repo.refs.for_each_ref().map_err(|e| e.to_string())? {
        if let Some(short) = name.strip_prefix("refs/heads/") {
            let oid = Oid::from_str(&id.to_hex()).map_err(|e| e.to_string())?;
            heads.push((short.to_owned(), oid));
        }
        names.push(name);
    }
    Ok((heads, names))
}

/// The target holds the commit.
pub(crate) fn has_commit(repo: &Repository, oid: Oid) -> bool {
    object_id(oid, repo.odb.algo).is_ok_and(|id| {
        matches!(
            repo.odb.read_object_info(&id),
            Ok(Some((ObjectType::Commit, _)))
        )
    })
}

/// `oid` is `tip` or reachable from it (`repo_in_merge_bases`).
pub(crate) fn reaches(repo: &Repository, tip: Oid, oid: Oid) -> bool {
    if tip == oid {
        return true;
    }
    let (Ok(t), Ok(o)) = (object_id(tip, repo.odb.algo), object_id(oid, repo.odb.algo)) else {
        return false;
    };
    let mut pool = Pool::new(repo);
    let (it, io) = (pool.lookup(&t), pool.lookup(&o));
    github::git::commit_reach::in_merge_bases(&mut pool, io, it).unwrap_or(false)
}

/// Every commit the references of `repo` reach, and the object each reference names. One walk from all the tips; a
/// reference that does not lead to a commit (a missing object, a tag of a tree) reaches nothing.
///
/// # Errors
/// The crate's words when the references or a commit under them cannot be read.
pub(crate) fn reached(repo: &Repository) -> Result<(HashSet<Oid>, HashSet<Oid>), String> {
    let mut pool = Pool::new(repo);
    let mut named = HashSet::new();
    let mut tips: Vec<usize> = Vec::new();
    for (_, id) in repo.refs.for_each_ref().map_err(|e| e.to_string())? {
        named.insert(Oid::from_str(&id.to_hex()).map_err(|e| e.to_string())?);
        if let Some(node) = pool
            .lookup_commit_reference(&id)
            .map_err(|e| e.to_string())?
        {
            tips.push(node);
        }
    }
    let commits = walk(&mut pool, tips, &HashSet::new())?;
    Ok((commits, named))
}

/// How many commits `tip` reaches in `repo` that are not in `held`; the walk stops at each held commit.
///
/// # Errors
/// The crate's words when a commit on the way cannot be read.
pub(crate) fn beyond(repo: &Repository, tip: Oid, held: &HashSet<Oid>) -> Result<u32, String> {
    let id = object_id(tip, repo.odb.algo)?;
    let mut pool = Pool::new(repo);
    let start = pool.lookup(&id);
    let own = walk(&mut pool, vec![start], held)?;
    u32::try_from(own.len()).map_err(|_| "más commits de los que se pueden contar".to_owned())
}

/// The commits reachable from the nodes of `stack`, without those in `stop` and what lies under them.
fn walk(
    pool: &mut Pool<'_>,
    mut stack: Vec<usize>,
    stop: &HashSet<Oid>,
) -> Result<HashSet<Oid>, String> {
    let mut out = HashSet::new();
    let mut seen: HashSet<usize> = HashSet::new();
    while let Some(node) = stack.pop() {
        if !seen.insert(node) {
            continue;
        }
        let oid = Oid::from_str(&pool.oid(node).to_hex()).map_err(|e| e.to_string())?;
        if stop.contains(&oid) {
            continue;
        }
        if !pool.parse_commit(node) {
            let said = pool.stderr.trim();
            return Err(if said.is_empty() {
                format!("no se pudo leer el commit {oid}")
            } else {
                said.to_owned()
            });
        }
        out.insert(oid);
        stack.extend_from_slice(pool.parents(node));
    }
    Ok(out)
}

/// Whether every branch of `names` (after `refs/heads/`) exists in the target.
pub(crate) fn refs_exist(repo: &Repository, names: &[String]) -> bool {
    names.iter().all(|n| {
        matches!(
            repo.refs.resolve_ref(&format!("refs/heads/{n}")),
            Ok(Some(_))
        )
    })
}

/// What [`import`] did.
#[derive(Default)]
pub(crate) struct Imported {
    pub copied: usize,
    pub already: usize,
    pub written: usize,
    pub present: usize,
    pub verified: usize,
    pub conflicts: Vec<String>,
}

/// Brings `wanted` (`refs/heads/...` and the commit each is to point at, all present in `src`) into the target: the
/// objects they need, then the refs, then a read-back of each. A ref that exists at the wanted commit counts as present;
/// one at another commit, or whose name collides as file and directory with another ref, is left alone and reported.
pub(crate) fn import(
    src: &Git2,
    dst: &Repository,
    wanted: &[(String, Oid)],
) -> Result<Imported, String> {
    let algo = dst.odb.algo;
    let src_odb = ObjectDatabase::open(src.path()).map_err(|e| format!("la fuente: {e}"))?;
    let tips: Vec<ObjectId> = wanted
        .iter()
        .map(|(_, o)| object_id(*o, algo))
        .collect::<Result<_, _>>()?;
    let missing = missing_reachable(&src_odb, &dst.odb, &tips).map_err(|e| e.to_string())?;
    let stats = copy_all_objects(&src_odb, &dst.odb, &missing).map_err(|e| e.to_string())?;
    let mut out = Imported {
        copied: stats.copied,
        already: stats.already_present,
        ..Imported::default()
    };
    let mut ok = Vec::new();
    for ((name, oid), id) in wanted.iter().zip(&tips) {
        match dst.create_ref(name, id) {
            Ok(()) => {
                out.written += 1;
                ok.push((name, id));
            }
            Err(RefCreateError::Exists(_)) => {
                let now = dst
                    .refs
                    .resolve_ref(name)
                    .map_err(|e| e.to_string())?
                    .map(|(_, o)| o);
                if now.as_ref() == Some(id) {
                    out.present += 1;
                    ok.push((name, id));
                } else {
                    out.conflicts
                        .push(format!("{name}: ya existe con otro destino, no se toca"));
                }
            }
            Err(RefCreateError::Conflict(m)) => {
                out.conflicts.push(format!("{name}: {m}, no se toca"));
            }
            Err(e) => return Err(format!("{name} ({oid}): {e}")),
        }
    }
    for (name, id) in ok {
        let got = dst
            .refs
            .resolve_ref(name)
            .map_err(|e| e.to_string())?
            .map(|(_, o)| o);
        if got.as_ref() != Some(id) {
            return Err(format!(
                "verificación: {name} apunta a {got:?} y la fuente a {id}"
            ));
        }
        out.verified += 1;
    }
    Ok(out)
}
