//! Recovery of a folder whose `.git` holds objects and nothing else (`partial_recoverable`): the git work is the
//! `github` crate's (`git::partial`: open an objects-only dir, list every object, find the commit tips and the first
//! missing oid of each, copy every object); this module only turns it into what the plan and apply need. The source is
//! only read.

use std::path::Path;

use github::git::hash::ObjectId;
use github::git::object::ObjectType;
use github::git::odb::ObjectDatabase;
use github::git::partial::{
    CommitTip, CopyStats, commit_tips, copy_all_objects, list_all_objects, open_objects_only,
};

/// What a source's objects hold.
pub(crate) struct Recovery {
    pub objects: Vec<(ObjectId, ObjectType)>,
    /// Commit tips, newest first.
    pub tips: Vec<CommitTip>,
    pub commits: usize,
}

impl Recovery {
    /// The tips whose whole history is present.
    pub(crate) fn complete(&self) -> impl Iterator<Item = &CommitTip> {
        self.tips.iter().filter(|t| t.missing.is_none())
    }
}

/// The branch a recovered tip gets: `recuperado/<12 characters of the commit id>`.
pub(crate) fn branch_name(oid: &ObjectId) -> String {
    format!("recuperado/{}", &oid.to_hex()[..12])
}

pub(crate) fn open(source: &Path) -> Result<ObjectDatabase, String> {
    open_objects_only(&source.join(".git")).map_err(|e| e.to_string())
}

/// Reads the objects of `<source>\.git`. Writes nothing.
pub(crate) fn analyse(source: &Path) -> Result<Recovery, String> {
    let odb = open(source)?;
    let objects = list_all_objects(&odb).map_err(|e| e.to_string())?;
    let commits = objects
        .iter()
        .filter(|(_, t)| *t == ObjectType::Commit)
        .count();
    let tips = commit_tips(&odb, &objects).map_err(|e| e.to_string())?;
    Ok(Recovery {
        objects,
        tips,
        commits,
    })
}

/// Whether the repository at `repo` (a working tree with a `.git`) holds every commit of `tips`.
pub(crate) fn holds_all(repo: &Path, tips: &[CommitTip]) -> bool {
    open_objects_only(&repo.join(".git")).is_ok_and(|odb| {
        tips.iter()
            .all(|t| odb.read_object_info(&t.oid).ok().flatten().is_some())
    })
}

/// Copies every object of `source` into the repository at `target`.
pub(crate) fn copy(
    source: &Path,
    target: &Path,
    objects: &[(ObjectId, ObjectType)],
) -> Result<CopyStats, String> {
    let src = open(source)?;
    let dst = open_objects_only(&target.join(".git")).map_err(|e| e.to_string())?;
    copy_all_objects(&src, &dst, objects).map_err(|e| e.to_string())
}
