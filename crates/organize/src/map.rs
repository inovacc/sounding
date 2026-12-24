//! The map of a folder, a whole disk included (operator, 2026-11-14: "Mapea el disco B"): every repository under it,
//! the place the plan gives it (`<home>\<org>\<repo>` for the person's own organizations, `<dest>\<org>\<repo>` for
//! the rest), and whether it is there, held there from elsewhere, still to bring, nested in another, or without a
//! place. Grouped by the first folder below the one asked about, so a disk reads as its top-level folders. Read-only:
//! the plan, the index and the repositories' status; nothing is moved or deleted.

use std::collections::BTreeMap;

use index::Index;
use serde::Serialize;

use crate::OrganizeError;
use crate::plan::Plan;
use crate::release::{RepoState, judge, norm, roots_of, same, under};

/// Where one repository stands against its place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum Place {
    /// It is the repository at its place.
    #[serde(rename = "en su sitio")]
    InPlace,
    /// It lies elsewhere, and its place already holds all of it: a leftover copy the person may delete.
    #[serde(rename = "fuera, ya está en su sitio")]
    Held,
    /// It lies elsewhere, and its place lacks something of it: the plan still has to bring it.
    #[serde(rename = "fuera, por traer")]
    ToBring,
    /// Inside another repository that tracks it (a submodule, a vendored copy): it travels with its parent.
    #[serde(rename = "anidado")]
    Nested,
    /// The plan gives it no place, or it could not be compared: unreadable, nothing to keep, skipped with a reason.
    #[serde(rename = "sin sitio")]
    NoPlace,
}

impl Place {
    /// Every place, in the order the answer prints them.
    pub const ALL: [Place; 5] = [
        Place::InPlace,
        Place::Held,
        Place::ToBring,
        Place::Nested,
        Place::NoPlace,
    ];

    /// The word the answer prints.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Place::InPlace => "en su sitio",
            Place::Held => "fuera, ya está en su sitio",
            Place::ToBring => "fuera, por traer",
            Place::Nested => "anidado",
            Place::NoPlace => "sin sitio",
        }
    }
}

/// One repository on the map.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Placed {
    pub root: String,
    /// The first folder below the mapped one that holds it.
    pub area: String,
    pub place: Place,
    /// Its place, as the plan gives it; for a nested repository, its parent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    /// What its place still lacks, or why it has none; one phrase each.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub why: Vec<String>,
}

/// The counts of one top-level folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Area {
    pub name: String,
    pub total: usize,
    /// Count per place word, every place present, zeros included.
    pub by_place: BTreeMap<String, usize>,
}

/// The map of one folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DriveMap {
    pub folder: String,
    pub dest: String,
    pub total: usize,
    pub by_place: BTreeMap<String, usize>,
    /// Most repositories first.
    pub areas: Vec<Area>,
    pub repos: Vec<Placed>,
}

fn zeroed() -> BTreeMap<String, usize> {
    Place::ALL
        .into_iter()
        .map(|p| (p.as_str().to_owned(), 0))
        .collect()
}

/// The first component of `root` below `folder`; `.` for the folder itself.
fn area_of(root: &str, folder: &str) -> String {
    let (r, f) = (root.replace('/', "\\"), norm(folder));
    let rest = r.get(f.len()..).unwrap_or("").trim_start_matches('\\');
    rest.split('\\')
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or(".")
        .to_owned()
}

/// The map of `folder` against `plan` (made with the same index).
///
/// # Errors
/// Fails when the index cannot be read.
pub fn map(
    index: &Index,
    plan: &Plan,
    folder: &std::path::Path,
) -> Result<DriveMap, OrganizeError> {
    let folder_s = folder.to_string_lossy().into_owned();
    let mut repos: BTreeMap<String, Placed> = BTreeMap::new();
    let mut put = |root: &str, place: Place, target: Option<String>, why: Vec<String>| {
        repos.entry(norm(root)).or_insert_with(|| Placed {
            root: root.to_owned(),
            area: area_of(root, &folder_s),
            place,
            target,
            why,
        });
    };
    for item in &plan.items {
        for root in roots_of(item).iter().filter(|r| under(r, &folder_s)) {
            let judged = judge(index, item, root, &folder_s)?;
            let at_target = item.target.as_deref().is_some_and(|t| same(t, root));
            let place = match judged.state {
                _ if at_target => Place::InPlace,
                RepoState::Kept if item.target.is_some() => Place::Held,
                RepoState::Missing if item.target.is_some() => Place::ToBring,
                _ => Place::NoPlace,
            };
            let why = if place == Place::NoPlace && judged.missing.is_empty() {
                vec![judged.state.as_str().to_owned()]
            } else {
                judged.missing
            };
            put(root, place, item.target.clone(), why);
        }
    }
    for n in plan.nested.iter().filter(|n| under(&n.root, &folder_s)) {
        put(&n.root, Place::Nested, Some(n.parent.clone()), Vec::new());
    }
    for row in index
        .repositories()?
        .iter()
        .filter(|r| under(&r.root, &folder_s))
    {
        put(
            &row.root,
            Place::NoPlace,
            None,
            vec![
                "está en el índice pero el plan no lo nombra (¿ya no está en el disco?)".to_owned(),
            ],
        );
    }
    for u in index
        .unreadable()?
        .iter()
        .filter(|u| under(&u.root, &folder_s))
    {
        put(
            &u.root,
            Place::NoPlace,
            None,
            vec![format!("no se pudo leer: {}", u.detail)],
        );
    }

    let repos: Vec<Placed> = repos.into_values().collect();
    let mut by_place = zeroed();
    let mut areas: BTreeMap<String, Area> = BTreeMap::new();
    for r in &repos {
        let word = r.place.as_str().to_owned();
        *by_place.entry(word.clone()).or_default() += 1;
        let area = areas.entry(r.area.to_lowercase()).or_insert_with(|| Area {
            name: r.area.clone(),
            total: 0,
            by_place: zeroed(),
        });
        area.total += 1;
        *area.by_place.entry(word).or_default() += 1;
    }
    let mut areas: Vec<Area> = areas.into_values().collect();
    areas.sort_by(|a, b| b.total.cmp(&a.total).then_with(|| a.name.cmp(&b.name)));
    Ok(DriveMap {
        folder: folder_s,
        dest: plan.dest.clone(),
        total: repos.len(),
        by_place,
        areas,
        repos,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_area_is_the_first_folder_below_the_one_mapped() {
        assert_eq!(area_of(r"B:\platform\inovacc\x", r"B:\"), "platform");
        assert_eq!(area_of(r"B:/corporate/acme/y", r"b:\"), "corporate");
        assert_eq!(area_of(r"B:\platform\inovacc\x", r"B:\platform"), "inovacc");
        assert_eq!(area_of(r"B:\platform", r"B:\platform\"), ".");
    }
}
