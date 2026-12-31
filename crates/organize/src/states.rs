//! What state the repositories under a folder are in, from the index alone: how many have an origin, how many have
//! commits but no origin, how many are unborn (no commit at all), linked worktrees, and the folders with a `.git`
//! that could not be read and were recorded with a state instead (`domain::UnreadableState`). Nothing reads a
//! repository.

use std::collections::BTreeMap;

use domain::UnreadableState;
use index::{Index, IndexError};
use serde::Serialize;

/// Roots listed per category before the list is cut.
pub const LIST_CAP: usize = 40;

/// A repository or folder in one category.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entry {
    pub root: String,
    /// Why, for an unreadable folder; absent for an indexed repository.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

/// The answer. Each indexed repository is in exactly one of `linked_worktree`, `unborn`, `with_origin`,
/// `no_origin_with_commits` (in that order of precedence); each unreadable folder is in one unreadable state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct States {
    /// The folder asked about; `None` for everything the index holds.
    pub path: Option<String>,
    pub indexed: usize,
    pub unreadable: usize,
    /// Count per category, every category present, zeros included.
    pub counts: BTreeMap<String, usize>,
    /// Up to [`LIST_CAP`] entries per non-empty category.
    pub lists: BTreeMap<String, Vec<Entry>>,
    /// A list was cut at [`LIST_CAP`]; `counts` is always whole.
    pub truncated: bool,
}

fn norm(s: &str) -> String {
    s.replace('\\', "/").trim_end_matches('/').to_lowercase()
}

fn inside(root: &str, prefix: &str) -> bool {
    let root = norm(root);
    root == prefix
        || root
            .strip_prefix(prefix)
            .is_some_and(|r| r.starts_with('/'))
}

/// `root` is `path` or lies under it, by the prefix test [`states`] and [`rows_under`] use (separators and case
/// ignored). An empty `path` holds every root.
#[must_use]
pub fn is_under(root: &str, path: &str) -> bool {
    let prefix = norm(path);
    prefix.is_empty() || inside(root, &prefix)
}

/// How many index rows (repositories and folders recorded as unreadable) lie under `path`, by the same prefix test
/// [`states`] filters with. For a folder that is not on disk, where no category is worth computing (BUG-22).
///
/// # Errors
/// Fails when the index cannot be read.
pub fn rows_under(index: &Index, path: &str) -> Result<usize, IndexError> {
    let prefix = norm(path);
    let keep = |root: &str| prefix.is_empty() || inside(root, &prefix);
    let repositories = index
        .repositories()?
        .iter()
        .filter(|r| keep(&r.root))
        .count();
    let unreadable = index.unreadable()?.iter().filter(|r| keep(&r.root)).count();
    Ok(repositories.saturating_add(unreadable))
}

/// The states of what the index holds under `path` (all of it when `None`).
///
/// # Errors
/// Fails when the index cannot be read.
pub fn states(index: &Index, path: Option<&str>) -> Result<States, IndexError> {
    let prefix = path.map(norm).filter(|p| !p.is_empty());
    let keep = |root: &str| prefix.as_deref().is_none_or(|p| inside(root, p));
    let mut counts: BTreeMap<String, usize> = [
        "linked_worktree",
        "unborn",
        "with_origin",
        "no_origin_with_commits",
    ]
    .into_iter()
    .chain(
        UnreadableState::ALL
            .into_iter()
            .map(UnreadableState::as_str),
    )
    .map(|k| (k.to_owned(), 0))
    .collect();
    let mut lists: BTreeMap<String, Vec<Entry>> = BTreeMap::new();
    let mut truncated = false;
    let mut put = |category: &str, root: &str, detail: Option<String>| {
        *counts.entry(category.to_owned()).or_default() += 1;
        let list = lists.entry(category.to_owned()).or_default();
        if list.len() < LIST_CAP {
            list.push(Entry {
                root: root.to_owned(),
                detail,
            });
        } else {
            truncated = true;
        }
    };
    let mut indexed = 0;
    for row in index.repositories()?.iter().filter(|r| keep(&r.root)) {
        indexed += 1;
        let category = if row.linked_worktree == Some(true) {
            "linked_worktree"
        } else if row.head.is_none() && row.commits == 0 {
            "unborn"
        } else if row.origin_key.is_some() || row.origin.is_some() {
            "with_origin"
        } else {
            "no_origin_with_commits"
        };
        put(category, &row.root, None);
    }
    let mut unreadable = 0;
    for row in index.unreadable()?.iter().filter(|r| keep(&r.root)) {
        unreadable += 1;
        let detail = match row.state {
            UnreadableState::PartialRecoverable => format!(
                "parcial: historia recuperable ({} objetos); {}",
                row.objects, row.detail
            ),
            _ => row.detail.clone(),
        };
        put(row.state.as_str(), &row.root, Some(detail));
    }
    Ok(States {
        path: path.map(str::to_owned),
        indexed,
        unreadable,
        counts,
        lists,
        truncated,
    })
}

#[cfg(test)]
mod tests {
    use domain::Unreadable;

    use super::*;

    fn unreadable(state: UnreadableState) -> Unreadable {
        Unreadable {
            state,
            detail: "d".to_owned(),
            objects: 7,
        }
    }

    #[test]
    fn unreadable_folders_are_counted_by_state_and_filtered_by_folder() {
        let idx = Index::open_in_memory().expect("index");
        idx.record_unreadable(
            r"F:\a\one",
            &unreadable(UnreadableState::PartialRecoverable),
        )
        .expect("record");
        idx.record_unreadable(r"F:\a\two", &unreadable(UnreadableState::BrokenGitfile))
            .expect("record");
        idx.record_unreadable(r"F:\ab\three", &unreadable(UnreadableState::Empty))
            .expect("record");
        let all = states(&idx, None).expect("states");
        assert_eq!((all.indexed, all.unreadable), (0, 3));
        let under = states(&idx, Some("f:/A/")).expect("states");
        assert_eq!(under.unreadable, 2, "F:\\ab is not under F:\\a");
        assert_eq!(under.counts["partial_recoverable"], 1);
        assert_eq!(under.counts["empty"], 0);
        let detail = under.lists["partial_recoverable"][0]
            .detail
            .as_deref()
            .unwrap_or("");
        assert!(
            detail.starts_with("parcial: historia recuperable"),
            "{detail}"
        );
    }

    #[test]
    fn a_long_category_is_cut_and_says_so_but_its_count_is_whole() {
        let idx = Index::open_in_memory().expect("index");
        for n in 0..(LIST_CAP + 5) {
            idx.record_unreadable(&format!("F:/x/{n}"), &unreadable(UnreadableState::Empty))
                .expect("record");
        }
        let s = states(&idx, None).expect("states");
        assert_eq!(s.counts["empty"], LIST_CAP + 5);
        assert_eq!(s.lists["empty"].len(), LIST_CAP);
        assert!(s.truncated);
    }
}
