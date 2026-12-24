//! Grouping and verdicts: which repositories are one project (R-1 to R-4), which copy is canonical (R-9) and
//! what each other copy still holds (R-5 to R-8). Pure: the caller supplies the index's rows and a way to load
//! a repository's history.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use domain::origin::{OriginKey, normalize_origin};
use domain::{RefInfo, RefKind};
use index::RepositoryRow;

use crate::report::{Branch, Copy, Nested, PossibleFork, Project, Report, Unclassified, Verdict};
use crate::slug::slug;

/// A top-level repository with the identity its origin gives it.
struct Entry<'a> {
    row: &'a RepositoryRow,
    origin: Option<OriginKey>,
}

/// One commit of an indexed history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub oid: String,
    pub parents: Vec<String>,
    pub committer_time: i64,
}

/// What the index knows of one repository's history: the commits reachable from HEAD (capped by the scan
/// limit) and its references.
#[derive(Debug, Clone, Default)]
pub struct History {
    pub nodes: Vec<Node>,
    pub refs: Vec<RefInfo>,
    /// The commit ids of the stash entries (R-7); two stashes are the same exactly when their ids are.
    pub stash_oids: Vec<String>,
}

/// Groups `rows` into projects with more than one copy. `load` is called only for the repositories of such
/// projects, so a disk of single repositories reads no history at all.
///
/// The history the index holds is what is reachable from each repository's HEAD, so a commit that only a
/// non-HEAD branch of the canonical copy reaches is not known to be there: a copy's own-commit count can be too
/// high (it says `aporta` of something already represented), never too low, and `redundante` is only said when
/// every tip of the copy is positively inside the canonical copy.
///
/// # Errors
/// Whatever `load` fails with.
pub fn group<E>(
    rows: &[RepositoryRow],
    generated_at: String,
    load: impl FnMut(&RepositoryRow) -> Result<History, E>,
) -> Result<Report, E> {
    group_min(rows, generated_at, 2, load)
}

/// [`group`] keeping projects of at least `min_copies` repositories: the destination plan passes 1, because a
/// project with one copy still has a place in the destination. History is loaded only for projects of two or more
/// copies; a lone repository is its own canonical copy and has nothing to compare.
///
/// # Errors
/// Whatever `load` fails with.
pub fn group_min<E>(
    rows: &[RepositoryRow],
    generated_at: String,
    min_copies: usize,
    load: impl FnMut(&RepositoryRow) -> Result<History, E>,
) -> Result<Report, E> {
    group_preferring(rows, generated_at, min_copies, &[], load)
}

/// [`group_min`] where a copy under one of `prefer` (the person's folders of repositories, the working one first)
/// is the canonical copy before any other: the operator, 2026-12-03, saw a copy in Downloads named canonical while
/// the folders where repositories live were set. Among copies under the same preferred folder, or under none, R-9.
///
/// # Errors
/// Whatever `load` fails with.
pub fn group_preferring<E>(
    rows: &[RepositoryRow],
    generated_at: String,
    min_copies: usize,
    prefer: &[PathBuf],
    load: impl FnMut(&RepositoryRow) -> Result<History, E>,
) -> Result<Report, E> {
    group_judged(
        rows,
        generated_at,
        min_copies,
        prefer,
        load,
        |_, _, _, _| None,
    )
}

/// What was found for a branch the index cannot judge: `None` when nobody was asked, the count of its own commits,
/// or the words of whoever failed to count them.
pub(crate) type Counted = Option<Result<u32, String>>;

/// [`group_preferring`] with someone to ask about a branch the indexed history cannot judge (the canonical history
/// was cut, or the branch's commits were not indexed): `judge` gets the canonical copy's row, the copy's row, the
/// branch's name and its tip, and answers how many commits under that tip the canonical copy does not hold
/// ([`Counted`]). This module stays pure: what `judge` reads is the caller's (BUG-95: `duplicates` asks git).
///
/// # Errors
/// Whatever `load` fails with.
pub(crate) fn group_judged<E>(
    rows: &[RepositoryRow],
    generated_at: String,
    min_copies: usize,
    prefer: &[PathBuf],
    mut load: impl FnMut(&RepositoryRow) -> Result<History, E>,
    mut judge: impl FnMut(&RepositoryRow, &RepositoryRow, &str, &str) -> Counted,
) -> Result<Report, E> {
    let roots_by_id: HashMap<i64, &str> = rows.iter().map(|r| (r.id, r.root.as_str())).collect();
    let mut nested = Vec::new();
    let mut top = Vec::new();
    for row in rows {
        // A repository inside another's working tree belongs to it only when the parent tracks it (a submodule, a
        // vendored copy); one the parent does not track is a project of its own: B:\platform is a repository and
        // holds 1552 <org>\<repo> clones (2026-11-14). When the parent cannot be read it stays nested, as before.
        let parent = row
            .nested_in
            .and_then(|id| roots_by_id.get(&id))
            .filter(|parent| git::tracks(Path::new(parent), Path::new(&row.root)) != Some(false));
        match parent {
            Some(parent) => nested.push(Nested {
                root: row.root.clone(),
                parent: (*parent).to_owned(),
            }),
            None => top.push(Entry {
                row,
                origin: row.origin.as_deref().and_then(normalize_origin),
            }),
        }
    }
    nested.sort_by(|a, b| a.root.cmp(&b.root));

    // R-1: repositories with a usable origin are a project by that key.
    let mut by_key: BTreeMap<String, Vec<&Entry>> = BTreeMap::new();
    let mut keys_of_root: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for entry in &top {
        if let Some(origin) = &entry.origin {
            by_key.entry(origin.key.clone()).or_default().push(entry);
            if let Some(root_commit) = entry.row.root_commit.as_deref() {
                keys_of_root
                    .entry(root_commit)
                    .or_default()
                    .insert(origin.key.as_str());
            }
        }
    }
    // R-4: two origins, one root commit.
    let possible_forks = keys_of_root
        .iter()
        .filter(|(_, keys)| keys.len() > 1)
        .map(|(root_commit, keys)| PossibleFork {
            root_commit: (*root_commit).to_owned(),
            projects: keys.iter().map(|k| (*k).to_owned()).collect(),
        })
        .collect();

    // R-2: without an origin, the root commit decides.
    let mut unclassified = Vec::new();
    let mut by_root_commit: BTreeMap<&str, Vec<&Entry>> = BTreeMap::new();
    for entry in top.iter().filter(|e| e.origin.is_none()) {
        let Some(root_commit) = entry.row.root_commit.as_deref() else {
            unclassified.push(Unclassified {
                root: entry.row.root.clone(),
                reason: why_no_root_commit(entry.row),
            });
            continue;
        };
        match keys_of_root.get(root_commit) {
            // It is a copy of the one project with an origin that shares its root commit.
            Some(keys) if keys.len() == 1 => {
                if let Some(key) = keys.iter().next() {
                    by_key.entry((*key).to_owned()).or_default().push(entry);
                }
            }
            Some(keys) => unclassified.push(Unclassified {
                root: entry.row.root.clone(),
                reason: format!(
                    "su commit raíz coincide con varios proyectos ({}): no se elige uno",
                    keys.iter().copied().collect::<Vec<_>>().join(", ")
                ),
            }),
            None => by_root_commit.entry(root_commit).or_default().push(entry),
        }
    }
    for (root_commit, entries) in by_root_commit {
        by_key.insert(format!("root:{root_commit}"), entries);
    }
    unclassified.sort_by(|a, b| a.root.cmp(&b.root));

    let mut projects = Vec::new();
    for (key, mut entries) in by_key {
        if entries.len() < min_copies.max(1) {
            continue;
        }
        entries.sort_by(|a, b| a.row.root.cmp(&b.row.root));
        let histories = if entries.len() == 1 {
            vec![History::default()]
        } else {
            entries
                .iter()
                .map(|e| load(e.row))
                .collect::<Result<Vec<_>, E>>()?
        };
        projects.push(project(key, &entries, &histories, prefer, &mut judge));
    }

    Ok(Report {
        generated_at,
        projects,
        nested,
        possible_forks,
        unclassified,
        gone_rows: 0,
    })
}

/// True when `folder` is not on disk while some folder above it is: the folder was removed or moved (BUG-175). A
/// folder none of whose ancestors exists (a drive that is not plugged in, a share that does not answer) is not
/// gone: nothing says what it holds.
#[must_use]
pub fn folder_is_gone(folder: &Path) -> bool {
    // only a folder the disk answers "not there" for: one that cannot be asked about (no permission) is not gone
    matches!(folder.try_exists(), Ok(false))
        && folder
            .ancestors()
            .skip(1)
            .any(|above| !above.as_os_str().is_empty() && above.exists())
}

fn why_no_root_commit(row: &RepositoryRow) -> String {
    if row.head.is_none() {
        "sin commits".to_owned()
    } else if row.commits_truncated {
        "historia truncada: no se pudo hallar el commit raíz".to_owned()
    } else {
        "commit raíz desconocido (clon superficial o escaneo anterior a esta versión)".to_owned()
    }
}

/// One repository's history made ready for comparison.
struct View<'a> {
    entry: &'a Entry<'a>,
    history: &'a History,
    /// oid → parents, for every indexed commit.
    parents: HashMap<&'a str, &'a [String]>,
    /// True when some commit's parents are not indexed: the walk was cut.
    incomplete: bool,
}

impl<'a> View<'a> {
    fn new(entry: &'a Entry<'a>, history: &'a History) -> Self {
        let parents: HashMap<&str, &[String]> = history
            .nodes
            .iter()
            .map(|n| (n.oid.as_str(), n.parents.as_slice()))
            .collect();
        let incomplete = entry.row.commits_truncated
            || history
                .nodes
                .iter()
                .any(|n| n.parents.iter().any(|p| !parents.contains_key(p.as_str())));
        Self {
            entry,
            history,
            parents,
            incomplete,
        }
    }

    /// Commits the copy reaches (R-9).
    fn reach(&self) -> usize {
        self.parents.len()
    }

    fn head_time(&self) -> i64 {
        let Some(head) = self.entry.row.head.as_deref() else {
            return 0;
        };
        self.history
            .nodes
            .iter()
            .find(|n| n.oid == head)
            .map_or(0, |n| n.committer_time)
    }

    /// The local branches as `(name, tip)`, plus HEAD when no branch is at it (a detached HEAD).
    fn tips(&self) -> Vec<(String, &str)> {
        let mut tips: Vec<(String, &str)> = self
            .history
            .refs
            .iter()
            .filter(|r| r.kind == RefKind::LocalBranch)
            .filter_map(|r| {
                let name = r.name.strip_prefix("refs/heads/").unwrap_or(&r.name);
                r.target.as_deref().map(|t| (name.to_owned(), t))
            })
            .collect();
        if let Some(head) = self.entry.row.head.as_deref()
            && !tips.iter().any(|(_, tip)| *tip == head)
        {
            let name = self
                .entry
                .row
                .head_ref
                .as_deref()
                .map_or("HEAD", |r| r.strip_prefix("refs/heads/").unwrap_or(r));
            tips.push((name.to_owned(), head));
        }
        tips
    }
}

/// R-9: the copy that reaches the most commits, then the newest HEAD, then the shortest path.
fn canonical_index(views: &[View<'_>], prefer: &[PathBuf]) -> usize {
    (0..views.len())
        .min_by_key(|&i| {
            let v = &views[i];
            (
                preferred_rank(&v.entry.row.root, prefer),
                Reverse(v.reach()),
                Reverse(v.head_time()),
                v.entry.row.root.len(),
                v.entry.row.root.as_str(),
            )
        })
        .unwrap_or(0)
}

/// The position of the first folder of `prefer` that holds `root`, or `prefer.len()` for none; Windows paths compare
/// without case, with either slash and with repeated separators collapsed.
fn preferred_rank(root: &str, prefer: &[PathBuf]) -> usize {
    let norm = |s: &str| {
        s.split(['\\', '/'])
            .filter(|step| !step.is_empty())
            .collect::<Vec<_>>()
            .join("\\")
            .to_lowercase()
    };
    let root = norm(root);
    prefer
        .iter()
        .position(|folder| {
            let folder = norm(&folder.to_string_lossy());
            !folder.is_empty() && (root == folder || root.starts_with(&format!("{folder}\\")))
        })
        .unwrap_or(prefer.len())
}

fn project(
    key: String,
    entries: &[&Entry],
    histories: &[History],
    prefer: &[PathBuf],
    judge: &mut dyn FnMut(&RepositoryRow, &RepositoryRow, &str, &str) -> Counted,
) -> Project {
    let views: Vec<View<'_>> = entries
        .iter()
        .zip(histories)
        .map(|(entry, history)| View::new(entry, history))
        .collect();
    let canonical = canonical_index(&views, prefer);
    let canon = &views[canonical];

    // What the canonical copy is known to hold: its indexed commits and every branch tip and HEAD it has.
    let mut known: HashSet<&str> = canon.parents.keys().copied().collect();
    known.extend(canon.tips().into_iter().map(|(_, tip)| tip));

    // What is already accounted for: the canonical copy's own uncommitted changes and stashes, then each copy's
    // that counted, so identical ones are a contribution once (R-8).
    let mut held = Held {
        canonical_dirty: canon.entry.row.dirty_count.is_some_and(|n| n > 0),
        ..Held::default()
    };
    held.record_dirty(canon.entry.row, "la canónica");
    held.record_stashes(canon.history, "la canónica");
    let copies = views
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != canonical)
        .map(|(_, view)| {
            copy(
                view,
                &known,
                canon.incomplete,
                &mut held,
                &mut |name: &str, tip: &str| judge(canon.entry.row, view.entry.row, name, tip),
            )
        })
        .collect();

    let spelling = canon
        .entry
        .origin
        .as_ref()
        .or_else(|| entries.iter().find_map(|e| e.origin.as_ref()));
    let (org, repo) = match spelling {
        Some(origin) => (Some(origin.org.clone()), origin.repo.clone()),
        None => (None, folder_name(&canon.entry.row.root).to_owned()),
    };
    Project {
        key,
        org,
        repo,
        canonical: canon.entry.row.root.clone(),
        canonical_head: canon.entry.row.head.clone(),
        canonical_dirty: canon.entry.row.dirty_count,
        canonical_stashes: canon.entry.row.stash_count,
        copies,
    }
}

/// The repository name a folder gives: its last component, without the `.git` a bare repository's folder carries
/// (`contratos.git` is the repository `contratos`).
pub(crate) fn folder_name(root: &str) -> &str {
    let name = root
        .trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(root);
    match name.len().checked_sub(4) {
        Some(cut)
            if cut > 0
                && name.is_char_boundary(cut)
                && name[cut..].eq_ignore_ascii_case(".git") =>
        {
            &name[..cut]
        }
        _ => name,
    }
}

/// The uncommitted changes and stashes already accounted for in a project, each with who holds them.
#[derive(Default)]
struct Held {
    /// `(HEAD, dirty_hash)`: the same changes over another HEAD are not the same contribution.
    dirty: HashMap<(Option<String>, String), &'static str>,
    /// Stash commit ids.
    stashes: HashMap<String, &'static str>,
    /// The canonical copy has uncommitted changes (whether or not it has a fingerprint for them).
    canonical_dirty: bool,
}

impl Held {
    fn record_dirty(&mut self, row: &RepositoryRow, who: &'static str) {
        if row.dirty_count.is_some_and(|n| n > 0)
            && let Some(hash) = &row.dirty_hash
        {
            self.dirty
                .entry((row.head.clone(), hash.clone()))
                .or_insert(who);
        }
    }

    fn record_stashes(&mut self, history: &History, who: &'static str) {
        for oid in &history.stash_oids {
            self.stashes.entry(oid.clone()).or_insert(who);
        }
    }

    /// Who already holds exactly these uncommitted changes.
    fn dirty_holder(&self, row: &RepositoryRow) -> Option<&'static str> {
        let hash = row.dirty_hash.as_ref()?;
        self.dirty.get(&(row.head.clone(), hash.clone())).copied()
    }

    /// Who already holds every one of a copy's `count` stashes; `None` when any is not held or the ids were not
    /// indexed (a stash that cannot be identified is not assumed to be a duplicate).
    fn stash_holder(&self, history: &History, count: u32) -> Option<&'static str> {
        if usize::try_from(count).ok() != Some(history.stash_oids.len()) {
            return None;
        }
        let mut holder = None;
        for oid in &history.stash_oids {
            let who = self.stashes.get(oid).copied()?;
            if holder.is_some_and(|h| h != who) {
                return Some("otra copia");
            }
            holder = Some(who);
        }
        holder
    }
}

/// R-5 to R-8 for one copy against the canonical copy and what earlier copies already hold. `ask` is asked, with the
/// branch's name and tip, about each branch the indexed history cannot judge ([`Counted`]).
fn copy(
    view: &View<'_>,
    known: &HashSet<&str>,
    canonical_incomplete: bool,
    held: &mut Held,
    ask: &mut dyn FnMut(&str, &str) -> Counted,
) -> Copy {
    let row = view.entry.row;
    let mut branches = Vec::new();
    let mut reasons = Vec::new();
    let mut unknown = false;
    let mut adds = false;
    let mut seen_names = HashSet::new();
    for (name, tip) in view.tips() {
        if !seen_names.insert(name.clone()) {
            continue;
        }
        let (indexed, lower_bound) = own_commits(view, known, canonical_incomplete, tip);
        // what the index cannot count is asked of whoever can read the repositories; a count that comes from there is
        // exact, and a failure there is the reason given
        let asked = if indexed.is_none() {
            ask(&name, tip)
        } else {
            None
        };
        let (own, exact, failure) = match asked {
            Some(Ok(n)) => (Some(n), true, None),
            Some(Err(e)) => (None, false, Some(e)),
            None => (indexed, false, None),
        };
        match own {
            Some(0) => continue,
            Some(n) => {
                adds = true;
                reasons.push(commits_reason(
                    n,
                    &name,
                    !exact && (lower_bound || view.incomplete),
                ));
            }
            None => {
                unknown = true;
                reasons.push(match failure {
                    Some(e) => format!("la rama {name} no se pudo comparar: {e}"),
                    None => format!(
                        "la rama {name} no se pudo comparar (historia truncada o sin indexar)"
                    ),
                });
            }
        }
        branches.push(Branch {
            name,
            own_commits: own,
        });
    }
    match row.stash_count {
        Some(0) => {}
        Some(n) => match held.stash_holder(view.history, n) {
            Some(who) => reasons.push(if n == 1 {
                format!("mismo stash que {who}")
            } else {
                format!("mismos {n} stashes que {who}")
            }),
            None => {
                adds = true;
                held.record_stashes(view.history, "otra copia");
                reasons.push(if n == 1 {
                    "1 stash".to_owned()
                } else {
                    format!("{n} stashes")
                });
            }
        },
        None => {
            unknown = true;
            reasons.push("stashes sin leer: vuelve a escanear".to_owned());
        }
    }
    match row.dirty_count {
        Some(0) => {}
        Some(n) => {
            if let Some(who) = held.dirty_holder(row) {
                reasons.push(if n == 1 {
                    format!("mismo archivo sin confirmar que {who}")
                } else {
                    format!("mismos {n} archivos sin confirmar que {who}")
                });
            } else if row.dirty_hash.is_none() && held.canonical_dirty {
                // The canonical copy has changes too and this copy's cannot be compared with them.
                unknown = true;
                reasons.push(format!(
                    "{n} archivos sin confirmar sin huella: vuelve a escanear para compararlos"
                ));
            } else {
                adds = true;
                held.record_dirty(row, "otra copia");
                reasons.push(if n == 1 {
                    "1 archivo sin confirmar".to_owned()
                } else {
                    format!("{n} archivos sin confirmar")
                });
            }
        }
        None => {
            unknown = true;
            reasons.push("árbol de trabajo sin leer: vuelve a escanear".to_owned());
        }
    }
    let verdict = if adds {
        Verdict::Adds
    } else if unknown {
        Verdict::Unknown
    } else {
        reasons.push(
            "su historia ya está en la canónica y no aporta ni stash ni cambios sin confirmar"
                .to_owned(),
        );
        Verdict::Redundant
    };
    Copy {
        root: row.root.clone(),
        slug: slug(&row.root, None),
        head: row.head.clone(),
        branches,
        stashes: row.stash_count,
        dirty: row.dirty_count,
        verdict,
        reasons,
    }
}

/// Commits reachable from `tip` in the copy that the canonical copy does not hold, and whether that count is
/// only a lower bound (the copy's own history was cut below them). `None` when it cannot be counted: the tip
/// is not in the canonical copy and either the canonical history was cut (a commit may be under the cut) or
/// the copy's commits under the tip are not indexed.
fn own_commits(
    view: &View<'_>,
    known: &HashSet<&str>,
    canonical_incomplete: bool,
    tip: &str,
) -> (Option<u32>, bool) {
    if known.contains(tip) {
        return (Some(0), false);
    }
    if canonical_incomplete || !view.parents.contains_key(tip) {
        return (None, false);
    }
    let mut seen = HashSet::new();
    let mut stack = vec![tip];
    let mut count = 0u32;
    let mut lower_bound = false;
    while let Some(commit) = stack.pop() {
        if known.contains(commit) || !seen.insert(commit) {
            continue;
        }
        match view.parents.get(commit) {
            Some(parents) => {
                count = count.saturating_add(1);
                stack.extend(parents.iter().map(String::as_str));
            }
            None => lower_bound = true,
        }
    }
    (Some(count), lower_bound)
}

fn commits_reason(n: u32, branch: &str, lower_bound: bool) -> String {
    let lead = if lower_bound { "al menos " } else { "" };
    if n == 1 {
        format!("{lead}1 commit propio en {branch}")
    } else {
        format!("{lead}{n} commits propios en {branch}")
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use domain::{RefKind, origin::normalize_origin};
    use serde_json::json;

    use super::*;
    use crate::report::Verdict;

    /// `ids` oldest first, each the child of the one before; the first has no parent. Commit times count up
    /// from `t0`.
    fn chain(ids: &[&str], t0: i64) -> Vec<Node> {
        ids.iter()
            .enumerate()
            .map(|(i, id)| Node {
                oid: (*id).to_owned(),
                parents: if i == 0 {
                    Vec::new()
                } else {
                    vec![ids[i - 1].to_owned()]
                },
                committer_time: t0 + i as i64,
            })
            .collect()
    }

    /// Like `chain`, but the oldest commit's parent is not in the index: a truncated walk.
    fn cut(ids: &[&str], t0: i64) -> Vec<Node> {
        let mut nodes = chain(ids, t0);
        nodes[0].parents = vec!["missing-parent".to_owned()];
        nodes
    }

    fn hist(nodes: Vec<Node>, branches: &[(&str, &str)]) -> History {
        History {
            nodes,
            refs: branches
                .iter()
                .map(|(name, target)| RefInfo {
                    name: format!("refs/heads/{name}"),
                    kind: RefKind::LocalBranch,
                    target: Some((*target).to_owned()),
                })
                .collect(),
            stash_oids: Vec::new(),
        }
    }

    fn row(
        id: i64,
        root: &str,
        origin: Option<&str>,
        head: Option<&str>,
        root_commit: Option<&str>,
    ) -> RepositoryRow {
        RepositoryRow {
            id,
            root: root.to_owned(),
            head: head.map(str::to_owned),
            head_ref: head.map(|_| "refs/heads/main".to_owned()),
            origin: origin.map(str::to_owned),
            origin_key: origin.and_then(normalize_origin).map(|k| k.key),
            root_commit: root_commit.map(str::to_owned),
            dirty_count: Some(0),
            stash_count: Some(0),
            ..RepositoryRow::default()
        }
    }

    const ORIGIN: &str = "https://github.com/inovacc/omni.git";

    fn run(rows: &[RepositoryRow], histories: Vec<(i64, History)>) -> Report {
        let map: HashMap<i64, History> = histories.into_iter().collect();
        group(rows, "2026-11-12T00:00:00Z".to_owned(), |r| {
            map.get(&r.id)
                .cloned()
                .ok_or(format!("no history for {}", r.root))
        })
        .expect("group")
    }

    fn the_project(report: &Report) -> &crate::report::Project {
        report.projects.first().expect("one project")
    }

    #[test]
    fn a_redundant_copy_a_copy_that_adds_and_the_canonical_one() {
        let rows = [
            row(1, "C:/a/omni", Some(ORIGIN), Some("c5"), Some("c1")),
            row(2, "C:/b/omni", Some(ORIGIN), Some("c2"), Some("c1")),
            row(3, "C:/c/omni", Some(ORIGIN), Some("z2"), Some("c1")),
        ];
        let report = run(
            &rows,
            vec![
                (
                    1,
                    hist(
                        chain(&["c1", "c2", "c3", "c4", "c5"], 10),
                        &[("main", "c5")],
                    ),
                ),
                (2, hist(chain(&["c1", "c2"], 10), &[("main", "c2")])),
                (
                    3,
                    hist(
                        {
                            let mut n = chain(&["c1", "c2", "z1", "z2"], 10);
                            n[2].committer_time = 50;
                            n[3].committer_time = 51;
                            n
                        },
                        &[("main", "z2")],
                    ),
                ),
            ],
        );
        let p = the_project(&report);
        assert_eq!(report.projects.len(), 1);
        assert_eq!(p.key, "github:inovacc/omni");
        assert_eq!(
            (p.org.as_deref(), p.repo.as_str()),
            (Some("inovacc"), "omni")
        );
        assert_eq!(
            p.canonical, "C:/a/omni",
            "the copy that reaches the most commits"
        );
        let by_root: HashMap<&str, &crate::report::Copy> =
            p.copies.iter().map(|c| (c.root.as_str(), c)).collect();
        assert_eq!(
            by_root.len(),
            2,
            "the canonical copy is not listed as a copy"
        );
        let redundant = by_root["C:/b/omni"];
        assert_eq!(
            redundant.verdict,
            Verdict::Redundant,
            "{:?}",
            redundant.reasons
        );
        assert!(redundant.branches.is_empty());
        let adds = by_root["C:/c/omni"];
        assert_eq!(adds.verdict, Verdict::Adds);
        assert_eq!(adds.branches.len(), 1);
        assert_eq!(adds.branches[0].name, "main");
        assert_eq!(adds.branches[0].own_commits, Some(2), "z1 and z2");
        assert_eq!(adds.reasons, ["2 commits propios en main"]);
        assert_eq!(adds.slug, "c-omni");
    }

    #[test]
    fn a_copy_with_the_same_history_but_a_stash_and_uncommitted_files_still_adds() {
        let history = || hist(chain(&["c1", "c2", "c3"], 10), &[("main", "c3")]);
        let mut dirty = row(2, "C:/long/path/omni", Some(ORIGIN), Some("c3"), Some("c1"));
        dirty.dirty_count = Some(1367);
        dirty.stash_count = Some(1);
        let rows = [
            row(1, "C:/a/omni", Some(ORIGIN), Some("c3"), Some("c1")),
            dirty,
        ];
        let report = run(&rows, vec![(1, history()), (2, history())]);
        let p = the_project(&report);
        assert_eq!(
            p.canonical, "C:/a/omni",
            "equal reach and head: the shorter path"
        );
        let c = &p.copies[0];
        assert_eq!(c.verdict, Verdict::Adds);
        assert!(c.branches.is_empty());
        assert_eq!(c.reasons, ["1 stash", "1367 archivos sin confirmar"]);
        assert_eq!((c.stashes, c.dirty), (Some(1), Some(1367)));
    }

    #[test]
    fn the_shape_of_the_omni_example() {
        let base: Vec<String> = (0..150).map(|i| format!("b{i:03}")).collect();
        let upstream: Vec<String> = (0..120).map(|i| format!("u{i:03}")).collect();
        let own: Vec<String> = (0..99).map(|i| format!("a{i:03}")).collect();
        let ids = |parts: &[&Vec<String>]| -> Vec<String> {
            parts.iter().flat_map(|p| p.iter().cloned()).collect()
        };
        let nodes = |v: Vec<String>| chain(&v.iter().map(String::as_str).collect::<Vec<_>>(), 1000);
        let projects = ids(&[&base, &upstream]);
        let laptop = ids(&[&base, &own]);
        let mut acer_row = row(
            2,
            r"B:\projects\laptop\projects\omni",
            Some(ORIGIN),
            Some("a098"),
            Some("b000"),
        );
        acer_row.dirty_count = Some(1367);
        acer_row.stash_count = Some(1);
        let rows = [
            row(
                1,
                r"B:\projects\projects\omni",
                Some(ORIGIN),
                Some("u119"),
                Some("b000"),
            ),
            acer_row,
        ];
        let report = run(
            &rows,
            vec![
                (1, hist(nodes(projects), &[("main", "u119")])),
                (2, hist(nodes(laptop), &[("main", "a098")])),
            ],
        );
        let p = the_project(&report);
        assert_eq!(
            p.canonical, r"B:\projects\projects\omni",
            "270 commits reach more than 249"
        );
        let c = &p.copies[0];
        assert_eq!(c.root, r"B:\projects\laptop\projects\omni");
        assert_eq!(c.slug, "projects-laptop-projects-omni");
        assert_eq!(c.verdict, Verdict::Adds);
        assert_eq!(
            c.reasons,
            [
                "99 commits propios en main",
                "1 stash",
                "1367 archivos sin confirmar"
            ]
        );
    }

    #[test]
    fn the_canonical_tie_goes_to_the_newest_head_then_the_shortest_path() {
        let same = |t0| hist(chain(&["c1", "c2", "c3"], t0), &[("main", "c3")]);
        let rows = [
            row(1, "C:/a/old", Some(ORIGIN), Some("c3"), Some("c1")),
            row(
                2,
                "C:/b/new-but-longer",
                Some(ORIGIN),
                Some("c3"),
                Some("c1"),
            ),
        ];
        let report = run(&rows, vec![(1, same(10)), (2, same(20))]);
        assert_eq!(
            the_project(&report).canonical,
            "C:/b/new-but-longer",
            "newest HEAD first"
        );
        let rows = [
            row(1, "C:/a/xx", Some(ORIGIN), Some("c3"), Some("c1")),
            row(2, "C:/b/x", Some(ORIGIN), Some("c3"), Some("c1")),
        ];
        let report = run(&rows, vec![(1, same(10)), (2, same(10))]);
        assert_eq!(
            the_project(&report).canonical,
            "C:/b/x",
            "then the shortest path"
        );
    }

    #[test]
    fn a_copy_under_a_folder_of_repositories_is_canonical_before_a_fuller_one_elsewhere() {
        let rows = [
            row(
                1,
                "C:/Users/u/Downloads/omni",
                Some(ORIGIN),
                Some("c5"),
                Some("c1"),
            ),
            row(
                2,
                r"D:\repos\org\omni",
                Some(ORIGIN),
                Some("c2"),
                Some("c1"),
            ),
        ];
        let histories = || {
            vec![
                (
                    1,
                    hist(
                        chain(&["c1", "c2", "c3", "c4", "c5"], 10),
                        &[("main", "c5")],
                    ),
                ),
                (2, hist(chain(&["c1", "c2"], 10), &[("main", "c2")])),
            ]
        };
        assert_eq!(
            the_project(&run(&rows, histories())).canonical,
            "C:/Users/u/Downloads/omni",
            "without folders, R-9: the copy that reaches most"
        );
        let prefer = [PathBuf::from(r"B:\platform"), PathBuf::from("d:/repos/")];
        let map: HashMap<i64, History> = histories().into_iter().collect();
        let report = group_preferring(&rows, "2026-12-03T00:00:00Z".to_owned(), 2, &prefer, |r| {
            map.get(&r.id)
                .cloned()
                .ok_or(format!("no history for {}", r.root))
        })
        .expect("group");
        assert_eq!(the_project(&report).canonical, r"D:\repos\org\omni");
        assert_eq!(
            preferred_rank(r"b:\Platform\a\b", &prefer),
            0,
            "the working folder first, any case"
        );
        assert_eq!(
            preferred_rank(r"D:\repos2\x", &prefer),
            2,
            "a sibling with the same prefix is not inside"
        );
        assert_eq!(preferred_rank(r"D:\repos", &prefer), 1, "the folder itself");
        let doubled = [PathBuf::from(r"D:\work\\repos")];
        assert_eq!(
            preferred_rank(r"D:\work\repos\org\repo", &doubled),
            0,
            "a repeated separator"
        );
    }

    #[test]
    fn a_truncated_canonical_history_makes_the_comparison_unknown() {
        let mut canonical = row(1, "C:/a/omni", Some(ORIGIN), Some("c5"), None);
        canonical.commits_truncated = true;
        let rows = [
            canonical,
            row(2, "C:/b/omni", Some(ORIGIN), Some("c2"), Some("c1")),
        ];
        let report = run(
            &rows,
            vec![
                (1, hist(cut(&["c3", "c4", "c5"], 10), &[("main", "c5")])),
                (2, hist(chain(&["c1", "c2"], 10), &[("main", "c2")])),
            ],
        );
        let p = the_project(&report);
        assert_eq!(p.canonical, "C:/a/omni");
        let c = &p.copies[0];
        assert_eq!(
            c.verdict,
            Verdict::Unknown,
            "c2 may or may not be under the cut: {:?}",
            c.reasons
        );
        assert_eq!(c.branches[0].own_commits, None);
    }

    #[test]
    fn a_branch_whose_commits_are_not_indexed_is_unknown_unless_the_canonical_has_its_tip() {
        let rows = [
            row(1, "C:/a/omni", Some(ORIGIN), Some("c5"), Some("c1")),
            row(2, "C:/b/omni", Some(ORIGIN), Some("c2"), Some("c1")),
        ];
        let canonical = hist(
            chain(&["c1", "c2", "c3", "c4", "c5"], 10),
            &[("main", "c5")],
        );
        let copy = hist(
            chain(&["c1", "c2"], 10),
            &[("main", "c2"), ("inside", "c4"), ("feature", "feature-tip")],
        );
        let report = run(&rows, vec![(1, canonical), (2, copy)]);
        let c = &the_project(&report).copies[0];
        assert_eq!(c.verdict, Verdict::Unknown);
        assert_eq!(
            c.branches.len(),
            1,
            "only the branch that could not be counted is listed: {:?}",
            c.branches
        );
        assert_eq!(c.branches[0].name, "feature");
        assert_eq!(c.branches[0].own_commits, None);
    }

    /// The canonical `C:/a/omni` and one copy per entry of `copies`, all at HEAD `c3` of the same history; each
    /// entry is `(dirty_count, dirty_hash, stash oids)`. The canonical copy is `canon`.
    type Held<'a> = (Option<u32>, Option<&'a str>, &'a [&'a str]);

    fn dirty_report(canon: Held<'_>, copies: &[Held<'_>]) -> Report {
        let history = |stashes: &[&str]| {
            let mut h = hist(chain(&["c1", "c2", "c3"], 10), &[("main", "c3")]);
            h.stash_oids = stashes.iter().map(|s| (*s).to_owned()).collect();
            h
        };
        let paddings = [
            "C:/long/path/one/omni",
            "C:/long/path/two/omni",
            "C:/long/path/three/omni",
        ];
        let mut rows = Vec::new();
        let mut histories = Vec::new();
        let all: Vec<(&str, Held<'_>)> = std::iter::once(("C:/a/omni", canon))
            .chain(paddings.iter().copied().zip(copies.iter().copied()))
            .collect();
        for (i, (root, (dirty, hash, stashes))) in all.into_iter().enumerate() {
            let mut r = row(i as i64 + 1, root, Some(ORIGIN), Some("c3"), Some("c1"));
            r.dirty_count = dirty;
            r.dirty_hash = hash.map(str::to_owned);
            r.stash_count = Some(stashes.len() as u32);
            rows.push(r);
            histories.push((i as i64 + 1, history(stashes)));
        }
        run(&rows, histories)
    }

    #[test]
    fn identical_uncommitted_changes_at_the_same_head_are_redundant() {
        let report = dirty_report(
            (Some(96), Some("h96"), &[]),
            &[(Some(96), Some("h96"), &[])],
        );
        let c = &the_project(&report).copies[0];
        assert_eq!(c.verdict, Verdict::Redundant, "{:?}", c.reasons);
        assert!(
            c.reasons
                .iter()
                .any(|r| r == "mismos 96 archivos sin confirmar que la canónica"),
            "{:?}",
            c.reasons
        );
    }

    #[test]
    fn other_uncommitted_changes_still_add() {
        let report = dirty_report(
            (Some(96), Some("h96"), &[]),
            &[(Some(96), Some("other"), &[])],
        );
        let c = &the_project(&report).copies[0];
        assert_eq!(c.verdict, Verdict::Adds, "{:?}", c.reasons);
        assert!(c.reasons.iter().any(|r| r == "96 archivos sin confirmar"));
    }

    #[test]
    fn uncommitted_changes_against_a_clean_canonical_add_even_with_a_hash() {
        let report = dirty_report((Some(0), None, &[]), &[(Some(4), Some("h4"), &[])]);
        assert_eq!(the_project(&report).copies[0].verdict, Verdict::Adds);
    }

    #[test]
    fn an_unknown_hash_is_unknown_never_redundant() {
        let report = dirty_report((Some(96), Some("h96"), &[]), &[(Some(96), None, &[])]);
        let c = &the_project(&report).copies[0];
        assert_eq!(c.verdict, Verdict::Unknown, "{:?}", c.reasons);
    }

    #[test]
    fn a_hash_the_canonical_does_not_have_is_never_assumed_equal() {
        let report = dirty_report((Some(96), None, &[]), &[(Some(96), Some("h96"), &[])]);
        assert_eq!(the_project(&report).copies[0].verdict, Verdict::Adds);
    }

    #[test]
    fn a_second_copy_with_the_changes_of_a_counted_copy_is_redundant() {
        let report = dirty_report(
            (Some(0), None, &[]),
            &[(Some(5), Some("h5"), &[]), (Some(5), Some("h5"), &[])],
        );
        let copies = &the_project(&report).copies;
        assert_eq!(copies[0].verdict, Verdict::Adds);
        assert_eq!(
            copies[1].verdict,
            Verdict::Redundant,
            "{:?}",
            copies[1].reasons
        );
        assert!(
            copies[1]
                .reasons
                .iter()
                .any(|r| r == "mismos 5 archivos sin confirmar que otra copia"),
            "{:?}",
            copies[1].reasons
        );
    }

    #[test]
    fn the_same_changes_over_another_head_are_not_the_same_contribution() {
        let history = |tip: &str| hist(chain(&["c1", "c2", "c3"], 10), &[("main", tip)]);
        let mut canon = row(1, "C:/a/omni", Some(ORIGIN), Some("c3"), Some("c1"));
        let mut copy = row(2, "C:/long/path/omni", Some(ORIGIN), Some("c2"), Some("c1"));
        for r in [&mut canon, &mut copy] {
            r.dirty_count = Some(3);
            r.dirty_hash = Some("h3".to_owned());
        }
        let report = run(&[canon, copy], vec![(1, history("c3")), (2, history("c2"))]);
        assert_eq!(the_project(&report).copies[0].verdict, Verdict::Adds);
    }

    #[test]
    fn the_stash_the_canonical_already_holds_is_not_a_contribution() {
        let same = dirty_report((Some(0), None, &["s1"]), &[(Some(0), None, &["s1"])]);
        let c = &the_project(&same).copies[0];
        assert_eq!(c.verdict, Verdict::Redundant, "{:?}", c.reasons);
        assert!(
            c.reasons.iter().any(|r| r == "mismo stash que la canónica"),
            "{:?}",
            c.reasons
        );
        let other = dirty_report((Some(0), None, &["s1"]), &[(Some(0), None, &["s2"])]);
        assert_eq!(the_project(&other).copies[0].verdict, Verdict::Adds);
        let more = dirty_report((Some(0), None, &["s1"]), &[(Some(0), None, &["s1", "s2"])]);
        assert_eq!(the_project(&more).copies[0].verdict, Verdict::Adds);
    }

    #[test]
    fn a_working_tree_that_was_never_read_is_not_redundant() {
        let history = || hist(chain(&["c1", "c2", "c3"], 10), &[("main", "c3")]);
        let mut unread = row(2, "C:/long/path/omni", Some(ORIGIN), Some("c3"), Some("c1"));
        unread.dirty_count = None;
        unread.stash_count = None;
        let rows = [
            row(1, "C:/a/omni", Some(ORIGIN), Some("c3"), Some("c1")),
            unread,
        ];
        let report = run(&rows, vec![(1, history()), (2, history())]);
        assert_eq!(the_project(&report).copies[0].verdict, Verdict::Unknown);
    }

    #[test]
    fn a_copy_without_origin_joins_the_project_that_has_its_root_commit() {
        let history = || hist(chain(&["c1", "c2", "c3"], 10), &[("main", "c3")]);
        let rows = [
            row(1, "C:/a/omni", Some(ORIGIN), Some("c3"), Some("c1")),
            row(2, "C:/b/omni-local", None, Some("c3"), Some("c1")),
            row(3, "C:/c/unrelated", None, Some("x2"), Some("x1")),
        ];
        let report = run(
            &rows,
            vec![
                (1, history()),
                (2, history()),
                (3, hist(chain(&["x1", "x2"], 1), &[("main", "x2")])),
            ],
        );
        assert_eq!(
            report.projects.len(),
            1,
            "the unrelated repository is a single copy"
        );
        let p = the_project(&report);
        assert_eq!(p.key, "github:inovacc/omni");
        let all: Vec<&str> = std::iter::once(p.canonical.as_str())
            .chain(p.copies.iter().map(|c| c.root.as_str()))
            .collect();
        assert!(all.contains(&"C:/b/omni-local"), "{all:?}");
        assert!(report.possible_forks.is_empty());
        assert!(report.unclassified.is_empty());
    }

    #[test]
    fn a_bare_folder_names_the_repository_without_its_git_suffix() {
        assert_eq!(folder_name(r"F:\gitea\someone\contratos.git"), "contratos");
        assert_eq!(folder_name(r"F:\gitea\someone\Module.GIT\"), "Module");
        assert_eq!(folder_name(r"D:\repos\a\.git"), ".git");
        assert_eq!(folder_name(r"D:\repos\a\plain"), "plain");
    }

    #[test]
    fn copies_without_any_origin_group_by_root_commit_under_the_folder_name() {
        let history = || hist(chain(&["c1", "c2"], 10), &[("main", "c2")]);
        let rows = [
            row(1, r"C:\a\Tool", None, Some("c2"), Some("c1")),
            row(2, r"C:\b\tool-copy", None, Some("c2"), Some("c1")),
        ];
        let report = run(&rows, vec![(1, history()), (2, history())]);
        let p = the_project(&report);
        assert_eq!(p.key, "root:c1");
        assert_eq!(
            p.org, None,
            "no origin: the person's account is a plan option, not decided here"
        );
        assert_eq!(p.repo, "Tool", "the folder name of the canonical copy");
        assert_eq!(p.canonical, r"C:\a\Tool");
    }

    #[test]
    fn different_origins_with_one_root_commit_are_a_possible_fork_and_never_grouped() {
        let rows = [
            row(
                1,
                "C:/a/x",
                Some("https://github.com/a/x"),
                Some("c2"),
                Some("c1"),
            ),
            row(
                2,
                "C:/b/x",
                Some("https://github.com/b/x"),
                Some("c2"),
                Some("c1"),
            ),
            row(3, "C:/c/x", None, Some("c2"), Some("c1")),
        ];
        let report = run(&rows, vec![]);
        assert!(report.projects.is_empty(), "{:?}", report.projects);
        assert_eq!(report.possible_forks.len(), 1);
        assert_eq!(report.possible_forks[0].root_commit, "c1");
        assert_eq!(
            report.possible_forks[0].projects,
            ["github:a/x", "github:b/x"]
        );
        assert_eq!(
            report.unclassified.len(),
            1,
            "no origin and two candidate projects: not guessed"
        );
        assert_eq!(report.unclassified[0].root, "C:/c/x");
        assert!(
            report.unclassified[0].reason.contains("github:a/x"),
            "{}",
            report.unclassified[0].reason
        );
    }

    #[test]
    fn two_hosts_never_merge() {
        let rows = [
            row(
                1,
                "C:/a/x",
                Some("https://github.com/a/x"),
                Some("c2"),
                Some("c1"),
            ),
            row(
                2,
                "C:/b/x",
                Some("https://codeberg.org/a/x"),
                Some("d2"),
                Some("d1"),
            ),
        ];
        let report = run(&rows, vec![]);
        assert!(report.projects.is_empty());
        assert!(report.possible_forks.is_empty());
    }

    #[test]
    fn another_host_is_a_project_like_any_other() {
        let history = || hist(chain(&["c1", "c2"], 10), &[("main", "c2")]);
        let rows = [
            row(
                1,
                "C:/a/tool",
                Some("git@codeberg.org:Someone/tool.git"),
                Some("c2"),
                Some("c1"),
            ),
            row(
                2,
                "C:/bb/tool",
                Some("https://codeberg.org/someone/tool"),
                Some("c2"),
                Some("c1"),
            ),
        ];
        let report = run(&rows, vec![(1, history()), (2, history())]);
        let p = the_project(&report);
        assert_eq!(p.key, "codeberg.org:someone/tool");
        assert_eq!(
            (p.org.as_deref(), p.repo.as_str()),
            (Some("someone"), "tool")
        );
    }

    #[test]
    fn a_nested_repository_is_listed_apart_and_never_grouped() {
        let history = || hist(chain(&["c1", "c2"], 10), &[("main", "c2")]);
        let mut inner = row(
            2,
            "C:/w/warden/crates",
            Some(ORIGIN),
            Some("c2"),
            Some("c1"),
        );
        inner.nested_in = Some(1);
        let rows = [
            row(
                1,
                "C:/w/warden",
                Some("https://github.com/inovacc/warden"),
                Some("w2"),
                Some("w1"),
            ),
            inner,
            row(3, "C:/a/omni", Some(ORIGIN), Some("c2"), Some("c1")),
        ];
        let report = run(&rows, vec![(3, history())]);
        assert!(
            report.projects.is_empty(),
            "the other copy is alone once the nested one is set aside"
        );
        assert_eq!(report.nested.len(), 1);
        assert_eq!(report.nested[0].root, "C:/w/warden/crates");
        assert_eq!(report.nested[0].parent, "C:/w/warden");
    }

    #[test]
    fn a_repository_without_origin_and_without_a_known_root_is_unclassified() {
        let mut cut_history = row(1, "C:/a/cut", None, Some("c9"), None);
        cut_history.commits_truncated = true;
        let empty = row(2, "C:/a/empty", None, None, None);
        let old_scan = row(3, "C:/a/old", None, Some("c1"), None);
        let report = run(&[cut_history, empty, old_scan], vec![]);
        let reasons: HashMap<&str, &str> = report
            .unclassified
            .iter()
            .map(|u| (u.root.as_str(), u.reason.as_str()))
            .collect();
        assert_eq!(reasons.len(), 3);
        assert!(reasons["C:/a/cut"].contains("truncada"), "{reasons:?}");
        assert!(reasons["C:/a/empty"].contains("sin commits"), "{reasons:?}");
        assert!(reasons["C:/a/old"].contains("commit raíz"), "{reasons:?}");
    }

    #[test]
    fn history_is_loaded_only_for_projects_with_several_copies() {
        let rows = [
            row(
                1,
                "C:/a/one",
                Some("https://github.com/a/one"),
                Some("c2"),
                Some("c1"),
            ),
            row(
                2,
                "C:/a/two",
                Some("https://github.com/a/two"),
                Some("d2"),
                Some("d1"),
            ),
        ];
        let mut loads = 0;
        let report = group(&rows, String::new(), |_| {
            loads += 1;
            Ok::<_, ()>(History::default())
        })
        .expect("group");
        assert_eq!(loads, 0);
        assert!(report.projects.is_empty());
    }

    #[test]
    fn the_report_serializes_as_the_json_of_the_spec() {
        let history = || hist(chain(&["c1", "c2", "c3"], 10), &[("main", "c3")]);
        let mut extra = row(2, "C:/long/path/omni", Some(ORIGIN), Some("c3"), Some("c1"));
        extra.dirty_count = Some(3);
        let rows = [
            row(1, "C:/a/omni", Some(ORIGIN), Some("c3"), Some("c1")),
            extra,
        ];
        let report = run(&rows, vec![(1, history()), (2, history())]);
        let v = serde_json::to_value(&report).expect("serialize");
        assert_eq!(v["generated_at"], "2026-11-12T00:00:00Z");
        assert_eq!(v["projects"][0]["key"], "github:inovacc/omni");
        assert_eq!(v["projects"][0]["org"], "inovacc");
        assert_eq!(v["projects"][0]["repo"], "omni");
        assert_eq!(v["projects"][0]["canonical"], "C:/a/omni");
        assert_eq!(v["projects"][0]["copies"][0]["root"], "C:/long/path/omni");
        assert_eq!(v["projects"][0]["copies"][0]["verdict"], "aporta");
        assert_eq!(v["projects"][0]["copies"][0]["dirty"], 3);
        assert_eq!(
            v["projects"][0]["copies"][0]["reasons"],
            json!(["3 archivos sin confirmar"])
        );
        for key in ["nested", "possible_forks", "unclassified"] {
            assert!(v[key].is_array(), "{key}");
        }
    }
}
