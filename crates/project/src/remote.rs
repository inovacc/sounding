//! What a repository holds on its remote besides its default branch: the open pull requests and the other branches,
//! each classed by what deleting or merging it would mean. Read only. The remote is reached through [`Source`], so
//! the classes are tested without a network; `cli` gives the `gh`-backed source.
//!
//! The classes follow the operator's rule of 2026-12-04 (only the default branch stays on the remote, and no work is
//! lost): a branch the default branch already holds can go; a branch with an open pull request is merged or listed
//! through that pull request; a branch with commits the default branch lacks and no pull request needs one first; a
//! branch with no history in common cannot get one and is kept as a tag. A fork never gets a pull request (one would
//! open against its upstream), so its own branches are tags too, and a branch the upstream already holds is not ours.

use serde::Serialize;

/// The facts of one repository as its remote gives them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoMeta {
    pub full_name: String,
    pub default_branch: String,
    pub fork: bool,
    /// The upstream of a fork (`owner/name`).
    pub parent: Option<String>,
    pub archived: bool,
}

/// An open pull request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OpenPr {
    pub number: u64,
    pub head: String,
    pub draft: bool,
    pub title: String,
    /// The branch it merges into.
    pub base: String,
}

/// What the remote can be asked. `ahead` answers how many commits `sha` has that `base` lacks; `None` when the two
/// share no history (GitHub's compare refuses them).
pub trait Source {
    fn meta(&self, repo: &str) -> Result<RepoMeta, String>;
    /// Every branch, `(name, tip)`.
    fn branches(&self, repo: &str) -> Result<Vec<(String, String)>, String>;
    fn open_prs(&self, repo: &str) -> Result<Vec<OpenPr>, String>;
    fn ahead(&self, repo: &str, base: &str, sha: &str) -> Result<Option<u64>, String>;
    /// Whether `repo` holds the commit `sha` (asked of a fork's upstream).
    fn has_commit(&self, repo: &str, sha: &str) -> Result<bool, String>;
}

/// The class of one branch that is not the default branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum BranchClass {
    /// The default branch holds every commit: deleting it loses nothing.
    InBase,
    /// An open pull request carries it.
    WithPr,
    /// Commits the default branch lacks and no pull request: one is opened before anything else.
    NeedsPr,
    /// No history in common with the default branch: kept as a tag `archive/<name>`.
    Unrelated,
    /// A fork's branch whose tip its upstream holds: not our work.
    Upstream,
    /// A fork's branch with commits of its own: kept as a tag, never a pull request.
    ForkOwn,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BranchRow {
    pub name: String,
    pub tip: String,
    pub class: BranchClass,
    /// Commits the default branch lacks, when the two share history.
    pub ahead: Option<u64>,
    pub pr: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RemoteInventory {
    pub repo: String,
    pub default_branch: String,
    pub fork: bool,
    pub archived: bool,
    pub prs: Vec<OpenPr>,
    pub branches: Vec<BranchRow>,
}

impl RemoteInventory {
    /// How many branches fall in `class`.
    #[must_use]
    pub fn count(&self, class: BranchClass) -> usize {
        self.branches.iter().filter(|b| b.class == class).count()
    }

    /// Only the default branch and no open pull request.
    #[must_use]
    pub fn clean(&self) -> bool {
        self.branches.is_empty() && self.prs.is_empty()
    }
}

/// Reads and classes one repository's remote.
///
/// # Errors
/// The first question the remote does not answer, with its message.
pub fn inventory(src: &dyn Source, repo: &str) -> Result<RemoteInventory, String> {
    let meta = src.meta(repo)?;
    let prs = if meta.fork {
        Vec::new()
    } else {
        src.open_prs(repo)?
    };
    let mut branches = Vec::new();
    for (name, tip) in src.branches(repo)? {
        if name == meta.default_branch {
            continue;
        }
        let pr = prs.iter().find(|p| p.head == name).map(|p| p.number);
        let (class, ahead) = if meta.fork {
            let upstream = match &meta.parent {
                Some(parent) => src.has_commit(parent, &tip)?,
                None => false,
            };
            if upstream {
                (BranchClass::Upstream, None)
            } else {
                (BranchClass::ForkOwn, None)
            }
        } else if pr.is_some() {
            (
                BranchClass::WithPr,
                src.ahead(repo, &meta.default_branch, &tip)?,
            )
        } else {
            match src.ahead(repo, &meta.default_branch, &tip)? {
                Some(0) => (BranchClass::InBase, Some(0)),
                Some(n) => (BranchClass::NeedsPr, Some(n)),
                None => (BranchClass::Unrelated, None),
            }
        };
        branches.push(BranchRow {
            name,
            tip,
            class,
            ahead,
            pr,
        });
    }
    Ok(RemoteInventory {
        repo: meta.full_name,
        default_branch: meta.default_branch,
        fork: meta.fork,
        archived: meta.archived,
        prs,
        branches,
    })
}

/// What the remote says about one pull request before it is merged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrCheck {
    /// GitHub's answer: `Some(false)` on a conflict, `None` while it has not computed it.
    pub mergeable: Option<bool>,
    pub ci: Ci,
    /// The leak scan over the pull request's diff found something.
    pub secret: bool,
}

/// The checks the repository ran on the pull request's head.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ci {
    /// No check ran: nothing proves the change builds.
    None,
    Pending,
    Failed,
    Passed,
}

/// What `--apply` does with one pull request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case", tag = "verdict", content = "reason")]
pub enum Verdict {
    Merge,
    /// Left open, for the operator, with the reason.
    List(String),
}

/// Whether a pull request's work came from a copy Organizar brought (`copia/*`), which may hold old versions or
/// files the base already replaced.
#[must_use]
pub fn is_copy(pr: &OpenPr) -> bool {
    pr.head.starts_with("copia/") || pr.title.to_lowercase().starts_with("copia")
}

/// The merge method a repository allows, as GitHub names it (`merge`, `squash`, `rebase`): a merge commit when the
/// repository allows one, then a squash, then a rebase; `None` when it allows none. A repository that allows only
/// squash answered «HTTP 405: Merge commits are not allowed» to a fixed `merge`, and its reviewed pull request
/// could not be merged through Sounding (inovacc-core/ai#81, BUG-154).
#[must_use]
pub fn merge_method(merge: bool, squash: bool, rebase: bool) -> Option<&'static str> {
    [(merge, "merge"), (squash, "squash"), (rebase, "rebase")]
        .into_iter()
        .find_map(|(allowed, name)| allowed.then_some(name))
}

/// The rule of 2026-12-04: merge only what merges clean and is proven; everything else is listed with its reason,
/// never closed. The order of the reasons is the order they are checked in.
#[must_use]
pub fn verdict(pr: &OpenPr, default_branch: &str, check: &PrCheck) -> Verdict {
    let list = |r: &str| Verdict::List(r.to_owned());
    if pr.head.is_empty() {
        return list("viene de otro repositorio");
    }
    // its author has not finished it, whatever its checks say (BUG-142)
    if pr.draft {
        return list("borrador");
    }
    if pr.base != default_branch {
        return list("apilado: su base no es la rama principal");
    }
    if check.secret {
        return list("el diff tiene algo que puede ser un secreto");
    }
    if is_copy(pr) {
        return list("copia: falta ver si la rama principal ya lo tiene o lo supera");
    }
    match check.mergeable {
        Some(false) => return list("conflicto con la rama principal"),
        None => return list("GitHub no calculó si se puede fusionar"),
        Some(true) => {}
    }
    match check.ci {
        Ci::Passed => Verdict::Merge,
        Ci::Failed => list("sus checks fallan"),
        Ci::Pending => list("sus checks no terminaron"),
        Ci::None => list("sin CI: nada prueba que compile"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn the_merge_method_is_one_the_repository_allows() {
        assert_eq!(merge_method(true, true, true), Some("merge"));
        assert_eq!(merge_method(false, true, false), Some("squash"));
        assert_eq!(merge_method(false, true, true), Some("squash"));
        assert_eq!(merge_method(false, false, true), Some("rebase"));
        assert_eq!(merge_method(false, false, false), None);
    }

    struct Fake {
        meta: HashMap<String, RepoMeta>,
        branches: Vec<(String, String)>,
        prs: Vec<OpenPr>,
        /// tip -> ahead (None: no common history)
        ahead: HashMap<String, Option<u64>>,
        upstream_has: Vec<String>,
    }

    impl Source for Fake {
        fn meta(&self, repo: &str) -> Result<RepoMeta, String> {
            self.meta
                .get(repo)
                .cloned()
                .ok_or_else(|| "no repo".to_owned())
        }
        fn branches(&self, _: &str) -> Result<Vec<(String, String)>, String> {
            Ok(self.branches.clone())
        }
        fn open_prs(&self, _: &str) -> Result<Vec<OpenPr>, String> {
            Ok(self.prs.clone())
        }
        fn ahead(&self, _: &str, _: &str, sha: &str) -> Result<Option<u64>, String> {
            Ok(*self.ahead.get(sha).expect("asked only for known tips"))
        }
        fn has_commit(&self, _: &str, sha: &str) -> Result<bool, String> {
            Ok(self.upstream_has.iter().any(|s| s == sha))
        }
    }

    fn meta(name: &str, fork: bool) -> RepoMeta {
        RepoMeta {
            full_name: name.to_owned(),
            default_branch: "main".to_owned(),
            fork,
            parent: fork.then(|| "up/stream".to_owned()),
            archived: false,
        }
    }

    fn b(name: &str, tip: &str) -> (String, String) {
        (name.to_owned(), tip.to_owned())
    }

    #[test]
    fn each_branch_of_a_repository_gets_the_class_its_commits_give_it() {
        let src = Fake {
            meta: HashMap::from([("o/r".to_owned(), meta("o/r", false))]),
            branches: vec![
                b("main", "m"),
                b("done", "d"),
                b("open", "p"),
                b("work", "w"),
                b("orphan", "x"),
            ],
            prs: vec![OpenPr {
                number: 7,
                head: "open".to_owned(),
                draft: true,
                title: "t".to_owned(),
                base: "main".to_owned(),
            }],
            ahead: HashMap::from([
                ("d".to_owned(), Some(0)),
                ("p".to_owned(), Some(3)),
                ("w".to_owned(), Some(1)),
                ("x".to_owned(), None),
            ]),
            upstream_has: vec![],
        };
        let inv = inventory(&src, "o/r").expect("inventory");
        let class = |n: &str| inv.branches.iter().find(|r| r.name == n).map(|r| r.class);
        assert_eq!(class("main"), None, "the default branch is not listed");
        assert_eq!(class("done"), Some(BranchClass::InBase));
        assert_eq!(class("open"), Some(BranchClass::WithPr));
        assert_eq!(class("work"), Some(BranchClass::NeedsPr));
        assert_eq!(class("orphan"), Some(BranchClass::Unrelated));
        assert_eq!(
            inv.branches
                .iter()
                .find(|r| r.name == "open")
                .and_then(|r| r.pr),
            Some(7)
        );
        assert_eq!(inv.prs.len(), 1);
        assert!(!inv.clean());
    }

    #[test]
    fn a_fork_gets_no_pull_request_and_its_upstreams_branches_are_not_ours() {
        let src = Fake {
            meta: HashMap::from([("o/f".to_owned(), meta("o/f", true))]),
            branches: vec![b("main", "m"), b("theirs", "u"), b("mine", "o")],
            prs: vec![OpenPr {
                number: 1,
                head: "mine".to_owned(),
                draft: false,
                title: "t".to_owned(),
                base: "main".to_owned(),
            }],
            ahead: HashMap::new(),
            upstream_has: vec!["u".to_owned()],
        };
        let inv = inventory(&src, "o/f").expect("inventory");
        assert!(inv.prs.is_empty(), "a fork's pull requests are not read");
        let class = |n: &str| inv.branches.iter().find(|r| r.name == n).map(|r| r.class);
        assert_eq!(class("theirs"), Some(BranchClass::Upstream));
        assert_eq!(class("mine"), Some(BranchClass::ForkOwn));
    }

    #[test]
    fn a_repository_with_only_its_default_branch_is_clean() {
        let src = Fake {
            meta: HashMap::from([("o/c".to_owned(), meta("o/c", false))]),
            branches: vec![b("main", "m")],
            prs: vec![],
            ahead: HashMap::new(),
            upstream_has: vec![],
        };
        assert!(inventory(&src, "o/c").expect("inventory").clean());
    }

    fn pr(head: &str, base: &str, title: &str) -> OpenPr {
        OpenPr {
            number: 1,
            head: head.to_owned(),
            draft: false,
            title: title.to_owned(),
            base: base.to_owned(),
        }
    }

    fn check(mergeable: Option<bool>, ci: Ci, secret: bool) -> PrCheck {
        PrCheck {
            mergeable,
            ci,
            secret,
        }
    }

    #[test]
    fn only_a_clean_proven_pull_request_is_merged_and_the_rest_is_listed_with_its_reason() {
        let ok = check(Some(true), Ci::Passed, false);
        assert_eq!(
            verdict(&pr("feat/x", "main", "feat: x"), "main", &ok),
            Verdict::Merge
        );
        let listed = |p: &OpenPr, c: &PrCheck| match verdict(p, "main", c) {
            Verdict::List(r) => r,
            Verdict::Merge => panic!("merged {p:?} with {c:?}"),
        };
        assert!(listed(&pr("", "main", "t"), &ok).contains("otro repositorio"));
        let mut draft = pr("feat/x", "main", "t");
        draft.draft = true;
        assert_eq!(listed(&draft, &ok), "borrador");
        assert!(listed(&pr("feat/x", "feat/base", "t"), &ok).contains("apilado"));
        assert!(
            listed(
                &pr("feat/x", "main", "t"),
                &check(Some(true), Ci::Passed, true)
            )
            .contains("secreto")
        );
        assert!(listed(&pr("copia/a/b", "main", "t"), &ok).contains("copia"));
        assert!(listed(&pr("feat/x", "main", "copia: d"), &ok).contains("copia"));
        assert!(
            listed(
                &pr("feat/x", "main", "t"),
                &check(Some(false), Ci::Passed, false)
            )
            .contains("conflicto")
        );
        assert!(
            listed(&pr("feat/x", "main", "t"), &check(None, Ci::Passed, false))
                .contains("no calculó")
        );
        assert!(
            listed(
                &pr("feat/x", "main", "t"),
                &check(Some(true), Ci::Failed, false)
            )
            .contains("fallan")
        );
        assert!(
            listed(
                &pr("feat/x", "main", "t"),
                &check(Some(true), Ci::Pending, false)
            )
            .contains("no terminaron")
        );
        assert!(
            listed(
                &pr("feat/x", "main", "t"),
                &check(Some(true), Ci::None, false)
            )
            .contains("sin CI")
        );
    }
}
