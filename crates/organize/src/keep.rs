//! Whether each repository under a folder may stay there (operator, 2026-11-14: "la única manera que permanezcan ahí
//! es con una justificativa plausible. De lo contrario, no permanecen ahí").
//!
//! A repository **stays** when someone works in it: files not committed, stashes, or a commit of its own (not one
//! Organizar wrote) in the last [`ACTIVE_DAYS`] days; or when it lies inside one that stays. Every other repository
//! **goes**, and only when the destination holds all of it: every commit its branches, tags, remote branches, stashes
//! and HEAD reach is reached by a reference, a stash or the HEAD of a repository under the destination (an object
//! nothing reaches there does not count: git's next clean-up removes it, BUG-173), and nothing git ignores in its tree
//! is more than what a build or an editor makes again. Until then it **waits**, with what the destination lacks.
//!
//! The check reads the repositories as they are now, not the index, and is made again just before a folder is
//! deleted. Without `delete` it only answers. With it, it removes the folders that go and their rows from the index;
//! it never writes under the destination and never touches a repository that stays or waits.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use git2::{Oid, Repository, StatusOptions};
use index::{Index, RepositoryRow};
use serde::Serialize;

use crate::OrganizeError;
use crate::reach::Reached;
use crate::release::{cut_line, norm, same, under, unmarked_cut_line};

/// A commit of its own younger than this many days is someone working in the repository.
pub const ACTIVE_DAYS: i64 = 90;
/// The author of the commits Organizar writes (uncommitted work brought as a commit): not the person working.
const ORGANIZAR: &str = "Sounding Organizar";
const DAY: i64 = 86_400;
/// Names listed in one reason before it says how many more there are.
const SAMPLE: usize = 5;
/// Commits walked back from a branch tip, past Organizar's, to find the person's last one.
const WALK: usize = 200;

/// Ignored entries a build, an editor or a package manager makes again: losing them loses nothing.
const REGENERABLE: &[&str] = &[
    "target",
    "node_modules",
    "dist",
    "build",
    "out",
    "bin",
    "obj",
    ".next",
    ".nuxt",
    ".svelte-kit",
    ".turbo",
    ".parcel-cache",
    ".cache",
    ".venv",
    "venv",
    "__pycache__",
    ".pytest_cache",
    ".mypy_cache",
    ".ruff_cache",
    ".tox",
    ".gradle",
    ".idea",
    ".vs",
    ".vscode",
    "coverage",
    ".nyc_output",
    "tmp",
    ".tmp",
    ".ds_store",
    "thumbs.db",
    "desktop.ini",
];
/// Extensions of ignored files a build makes again.
const REGENERABLE_EXT: &[&str] = &[
    "log",
    "pyc",
    "pyo",
    "class",
    "o",
    "obj",
    "pdb",
    "exe",
    "dll",
    "so",
    "dylib",
    "tsbuildinfo",
];

/// What happens to one repository.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum Fate {
    /// It has a reason to be there.
    #[serde(rename = "se queda")]
    Stays,
    /// It has none, but the destination does not hold all of it yet.
    #[serde(rename = "espera")]
    Waits,
    /// It has none and the destination holds all of it: it may be deleted.
    #[serde(rename = "se va")]
    Goes,
    /// It went: its folder was deleted.
    #[serde(rename = "borrado")]
    Deleted,
}

impl Fate {
    /// Every verdict, in the order the answer prints them.
    pub const ALL: [Fate; 4] = [Fate::Stays, Fate::Waits, Fate::Goes, Fate::Deleted];

    /// The word the answer prints.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Fate::Stays => "se queda",
            Fate::Waits => "espera",
            Fate::Goes => "se va",
            Fate::Deleted => "borrado",
        }
    }
}

/// One repository under the folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Judged {
    pub root: String,
    pub verdict: Fate,
    /// Its reason to stay, what the destination lacks, or that it holds nothing; one phrase each.
    pub why: Vec<String>,
    /// The repositories under the destination that hold it, for one that goes.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub held_by: Vec<String>,
}

/// The answer for one folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Keep {
    pub folder: String,
    pub dest: String,
    pub active_days: i64,
    /// Count per verdict word, every verdict present.
    pub by_verdict: BTreeMap<String, usize>,
    /// Per verdict, how many repositories carry each kind of reason ([`reason_kind`]).
    pub by_reason: BTreeMap<String, BTreeMap<String, usize>>,
    /// Per folder directly under `folder`, the count per verdict.
    pub by_folder: BTreeMap<String, BTreeMap<String, usize>>,
    pub repos: Vec<Judged>,
}

/// The verdict for every repository the index holds under `folder`, against the repositories under `dest`; with
/// `delete`, the folders that go are deleted. `now` is the current time in seconds since the epoch.
///
/// The one folder under `dest` it judges is a submodule's checkout that its repository no longer tracks, in place and
/// never with `delete`; that repository never counts as holding it.
///
/// # Errors
/// Fails when the index cannot be read or written, when `folder` and `dest` overlap in any other way, or when the
/// index has no row for such a checkout.
pub fn keep(
    index: &Index,
    folder: &Path,
    dest: &Path,
    now: i64,
    delete: bool,
) -> Result<Keep, OrganizeError> {
    judge(index, folder, dest, now, delete, false)
}

/// The verdict of a move out of `folder` into `dest` (operator, 2026-11-15: «mover significa literalmente arrancar un
/// repositorio con su historial y llevarlo para un lugar donde yo pueda tener control»): no reason keeps a repository
/// where it is, neither work in progress nor a home of its own; it goes once `dest` holds every commit its refs,
/// stashes and HEAD reach and the content of every file it has not committed, and until then it waits with what is
/// missing. With `delete`, what goes is deleted, after being judged again, as [`keep`] does.
///
/// # Errors
/// As [`keep`].
pub fn moving_out(
    index: &Index,
    folder: &Path,
    dest: &Path,
    now: i64,
    delete: bool,
) -> Result<Keep, OrganizeError> {
    judge(index, folder, dest, now, delete, true)
}

fn judge(
    index: &Index,
    folder: &Path,
    dest: &Path,
    now: i64,
    delete: bool,
    moving: bool,
) -> Result<Keep, OrganizeError> {
    let folder_s = folder.to_string_lossy().into_owned();
    let dest_s = dest.to_string_lossy().into_owned();
    let checkout_of = match crate::release::source_allowed(folder, dest) {
        Ok(()) => None,
        Err(why) => Some(judged_in_place(folder, dest, why, delete, moving)?),
    };
    let owner = index
        .setting(index::SETTING_OWNER_WITHOUT_ORIGIN)?
        .unwrap_or_else(|| crate::plan::OWNER_WITHOUT_ORIGIN.to_owned());
    let homes_rows = index.homes()?;
    let own = own_orgs(&homes_rows, &owner);
    // `<root>\<org>` of each organization with a home of its own: a repository directly in one is in its place
    // (operator, 2026-11-14: «B:\platform, se quedan»).
    let homes: HashSet<String> = homes_rows
        .iter()
        .map(|(org, root)| norm(&Path::new(root).join(org).to_string_lossy()))
        .collect();
    let rows = index.repositories()?;
    // only a repository in its place holds a source: never the source itself, a leftover folder or the intake
    let held: Vec<&RepositoryRow> = rows
        .iter()
        .filter(|r| crate::release::canonical(&r.root, &dest_s))
        .collect();
    let mut mine: Vec<&RepositoryRow> = rows
        .iter()
        .filter(|r| under(&r.root, &folder_s) && Path::new(&r.root).exists())
        .collect();
    mine.sort_by_key(|r| norm(&r.root));
    // nothing to judge is not an answer for a checkout: a scan of the folder gives it its row
    if checkout_of.is_some()
        && !mine.iter().any(|r| same(&r.root, &folder_s))
        && !index.unreadable()?.iter().any(|u| same(&u.root, &folder_s))
    {
        return Err(OrganizeError::Refused(format!(
            "el índice no tiene {folder_s}: léelo antes con `sounding scan {folder_s}`"
        )));
    }
    let ctx = Ctx {
        dest,
        owner: &owner,
        own: &own,
        held: &held,
        known: mine.iter().map(|r| norm(&r.root)).collect(),
        homes,
        now,
        moving,
        rows: &rows,
        by_path: std::cell::OnceCell::new(),
        checkout_of: checkout_of.map(|p| p.to_string_lossy().into_owned()),
    };

    let bases: Vec<Base> = mine.iter().map(|r| ctx.base(r)).collect();
    let mut repos: Vec<Judged> = Vec::with_capacity(mine.len());
    for (i, row) in mine.iter().enumerate() {
        let b = &bases[i];
        // A repository inside another that stays stays with it only when that one tracks it (a submodule or a vendored
        // copy). One its parent does not track is a project of its own and is judged alone: B:\platform is a repository
        // and its 1733 `<org>\<repo>` clones are not its content. When the parent cannot be read, it counts as tracked.
        let ancestor = (0..mine.len()).find(|&j| {
            j != i
                && bases[j].verdict != Fate::Goes
                && inside(&row.root, &mine[j].root)
                && git::tracks(Path::new(&mine[j].root), Path::new(&row.root)) != Some(false)
        });
        let descendant = (0..mine.len()).find(|&j| {
            j != i && bases[j].verdict != Fate::Goes && inside(&mine[j].root, &row.root)
        });
        let judged = match (ancestor, descendant) {
            (Some(j), _) if b.verdict == Fate::Goes => Judged {
                root: row.root.clone(),
                verdict: bases[j].verdict,
                why: vec![format!(
                    "dentro de {}, que {}",
                    mine[j].root,
                    bases[j].verdict.as_str()
                )],
                held_by: Vec::new(),
            },
            (None, Some(j)) if b.verdict == Fate::Goes => Judged {
                root: row.root.clone(),
                verdict: Fate::Waits,
                why: vec![format!(
                    "contiene {}, que {}",
                    mine[j].root,
                    bases[j].verdict.as_str()
                )],
                held_by: Vec::new(),
            },
            _ => Judged {
                root: row.root.clone(),
                verdict: b.verdict,
                why: b.why.clone(),
                held_by: b.held_by.clone(),
            },
        };
        repos.push(judged);
    }
    for u in index.unreadable()? {
        if under(&u.root, &folder_s) && Path::new(&u.root).exists() {
            repos.push(Judged {
                root: u.root.clone(),
                verdict: Fate::Waits,
                why: vec![format!("no se pudo leer: {}", u.detail)],
                held_by: Vec::new(),
            });
        }
    }

    if delete {
        ctx.delete(index, folder, &mine, &mut repos)?;
    }

    let mut by_verdict: BTreeMap<String, usize> = Fate::ALL
        .into_iter()
        .map(|v| (v.as_str().to_owned(), 0))
        .collect();
    let mut by_reason: BTreeMap<String, BTreeMap<String, usize>> = BTreeMap::new();
    let mut by_folder: BTreeMap<String, BTreeMap<String, usize>> = BTreeMap::new();
    for r in &repos {
        *by_verdict.entry(r.verdict.as_str().to_owned()).or_default() += 1;
        let kinds: BTreeSet<&str> = r.why.iter().map(|w| reason_kind(w)).collect();
        for kind in kinds {
            *by_reason
                .entry(r.verdict.as_str().to_owned())
                .or_default()
                .entry(kind.to_owned())
                .or_default() += 1;
        }
        *by_folder
            .entry(first_folder(&r.root, &folder_s))
            .or_default()
            .entry(r.verdict.as_str().to_owned())
            .or_default() += 1;
    }
    Ok(Keep {
        folder: folder_s,
        dest: dest_s,
        active_days: ACTIVE_DAYS,
        by_verdict,
        by_reason,
        by_folder,
        repos,
    })
}

/// For a `folder` refused with `why` for lying under `dest`: the repository it is a leftover submodule checkout of,
/// when `keep` may judge it in place.
///
/// # Errors
/// It may not: `why` for any other folder and for a move, and its own reason for a tracked submodule or a delete.
fn judged_in_place(
    folder: &Path,
    dest: &Path,
    why: String,
    delete: bool,
    moving: bool,
) -> Result<PathBuf, OrganizeError> {
    let found = if moving {
        None
    } else {
        crate::release::leftover_checkout(folder, dest)
    };
    let refused = match found {
        None => why,
        Some(Err(tracked)) => tracked,
        Some(Ok(parent)) if delete => format!(
            "{} es un checkout de submódulo que quedó en {parent}: --delete no lo borra, porque su gitdir seguiría en {parent}\\.git\\modules y qué hacer con él no está decidido",
            folder.display(),
            parent = parent.display()
        ),
        Some(Ok(parent)) => return Ok(parent),
    };
    Err(OrganizeError::Refused(refused))
}

/// The kind of one reason keep writes, in a few fixed words, matched on the fixed part of each phrase this module
/// writes (the details, numbers and paths, vary); `otro` for none, which the tests refuse.
pub fn reason_kind(why: &str) -> &'static str {
    const KINDS: [(&str, &str); 26] = [
        // first: the phrase starts with another repository's folder, whose name could hold a later needle
        (" la usa por ruta (", "otro repositorio la usa por ruta"),
        (
            " tiene la historia recortada",
            "al destino le falta historia anterior",
        ),
        (
            " es un clon parcial",
            "al destino le faltan archivos de la historia",
        ),
        // next: a phrase that ends with another repository's folder, for the same reason
        ("no se pudo leer ", "ilegible"),
        (
            "su trabajo sin commit es el árbol de",
            "su trabajo sin commit ya es un commit del destino",
        ),
        ("sin cambios, sin stashes", "nada que no esté en el destino"),
        ("el destino tiene sus", "nada que no esté en el destino"),
        (
            "no tiene su trabajo sin commit",
            "al destino le falta trabajo sin commit",
        ),
        ("archivos sin commit", "archivos sin commit"),
        ("no se pudieron leer sus stashes", "stashes ilegibles"),
        (" stashes", "stashes"),
        ("commit propio hace", "commit propio reciente"),
        ("en su casa:", "en su casa"),
        ("dentro de ", "dentro de otro repositorio"),
        (
            "contiene repositorios sin indexar",
            "contiene repositorios sin indexar",
        ),
        ("contiene ", "contiene un repositorio que no se va"),
        (
            "archivos que git ignora",
            "archivos ignorados que nadie guarda",
        ),
        ("tiene worktrees fuera", "worktrees fuera de su carpeta"),
        ("no se pudieron leer sus refs", "refs ilegibles"),
        ("no se pudieron leer sus worktrees", "worktrees ilegibles"),
        ("tiene su historia", "su historia no está en el destino"),
        ("no tiene historia ni archivos", "vacío"),
        (" no tiene: ", "al destino le faltan refs"),
        ("no se pudo borrar", "no se pudo borrar"),
        ("cambió al volver a mirarlo", "cambió al volver a mirarlo"),
        ("no se pudo", "ilegible"),
    ];
    KINDS
        .iter()
        .find(|(needle, _)| why.contains(needle))
        .map_or("otro", |(_, kind)| kind)
}

/// The first folder of `root` below `folder` (`root` itself when it is `folder`).
fn first_folder(root: &str, folder: &str) -> String {
    let rest = root
        .get(folder.len()..)
        .unwrap_or_default()
        .trim_start_matches(['\\', '/']);
    let first = rest.split(['\\', '/']).next().unwrap_or_default();
    if first.is_empty() {
        root.to_owned()
    } else {
        Path::new(folder).join(first).to_string_lossy().into_owned()
    }
}

/// Whether `inner` lies strictly under `outer`.
fn inside(inner: &str, outer: &str) -> bool {
    !same(inner, outer) && under(inner, outer)
}

/// One repository judged alone.
#[derive(Debug, Clone)]
struct Base {
    verdict: Fate,
    why: Vec<String>,
    held_by: Vec<String>,
}

impl Base {
    fn new(verdict: Fate, why: Vec<String>) -> Self {
        Self {
            verdict,
            why,
            held_by: Vec::new(),
        }
    }
}

struct Ctx<'a> {
    dest: &'a Path,
    owner: &'a str,
    /// The person's own organizations, lowercase: their remote branches must be held too.
    own: &'a HashSet<String>,
    held: &'a [&'a RepositoryRow],
    /// Every indexed repository under the folder, normalized.
    known: HashSet<String>,
    /// `<root>\<org>` of each organization that lives under a root of its own, normalized.
    homes: HashSet<String>,
    now: i64,
    /// A move ([`moving_out`]): no reason to stay; work not committed must be held by content.
    moving: bool,
    /// Every repository the index holds: any of them can build from a copy by path.
    rows: &'a [RepositoryRow],
    /// What the root manifests of `rows` reach by path, read the first time a copy would go.
    by_path: std::cell::OnceCell<ByPath>,
    /// The repository whose leftover submodule checkout is judged in place: its `.git\modules` is that checkout's
    /// own store, so it never holds it.
    checkout_of: Option<String>,
}

/// What the root manifests of every indexed repository say.
struct ByPath {
    uses: Vec<PathUse>,
    /// The manifests that are there and cannot be read, as `(repository root, manifest)`.
    unread: Vec<(String, &'static str)>,
}

/// A folder the root manifest of an indexed repository reaches by a local path.
struct PathUse {
    /// The root of the repository whose manifest it is, as the index holds it.
    user: String,
    /// The manifest's file name.
    manifest: &'static str,
    /// The folder the path resolves to.
    target: String,
}

impl Ctx<'_> {
    /// The verdict for `row` alone, read from the repository as it is now. A commit of its own in the last
    /// [`ACTIVE_DAYS`] keeps it only when the destination does not hold its history: an identical copy goes
    /// however recent its last commit (BUG-145).
    fn base(&self, row: &RepositoryRow) -> Base {
        let recent = if self.moving {
            None
        } else {
            git::open_repository(Path::new(&row.root))
                .ok()
                .and_then(|r| last_own_commit(&r))
                .map(|t| (self.now - t) / DAY)
                .filter(|days| *days <= ACTIVE_DAYS)
                .map(|days| format!("commit propio hace {} días", days.max(0)))
        };
        let mut note = None;
        let mut base = self.judged(row, &mut note);
        // a copy another repository builds from by path is not let go: it waits until that one changes (BUG-17)
        if base.verdict == Fate::Goes {
            let users = self.used_by_path(row);
            if !users.is_empty() {
                base = Base::new(Fate::Waits, users);
            }
        }
        // the commit that already holds its uncommitted work is named whatever the verdict (BUG-99)
        base.why.extend(note);
        match recent {
            // what keeps it besides the commit is said too: a wait reason hidden here left an identical copy
            // kept for "commit propio" alone (BUG-148)
            Some(why) if base.verdict != Fate::Goes => {
                let mut stay = base.why;
                stay.push(why);
                Base::new(Fate::Stays, stay)
            }
            // an identical copy with a recent commit: the reason says the commit is held, not that there is none
            Some(_) => {
                let quiet =
                    format!("sin cambios, sin stashes y sin commit propio en {ACTIVE_DAYS} días");
                let why = base
                    .why
                    .into_iter()
                    .map(|w| {
                        w.replace(
                            &quiet,
                            "sin cambios, sin stashes; su commit reciente ya está en el destino",
                        )
                    })
                    .collect();
                Base { why, ..base }
            }
            None => base,
        }
    }

    /// The verdict for `row` without the recent-commit reason, which [`Self::base`] weighs after it.
    ///
    /// `note` takes the line naming the commit of a home repository whose tree is the copy's working tree (BUG-99).
    fn judged(&self, row: &RepositoryRow, note: &mut Option<String>) -> Base {
        let root = Path::new(&row.root);
        let repo = match git::open_repository(root) {
            Ok(r) => r,
            Err(e) => return Base::new(Fate::Waits, vec![format!("no se pudo abrir: {e}")]),
        };
        let tree = match tree_state(&repo) {
            // a repository nested in this one shows as an untracked folder: it is judged on its own
            Ok(mut t) => {
                t.dirty.retain(|p| {
                    let path = root.join(p.trim_end_matches(['/', '\\']));
                    !self.known.contains(&norm(&path.to_string_lossy()))
                });
                t
            }
            Err(e) => {
                return Base::new(Fate::Waits, vec![format!("no se pudo leer su estado: {e}")]);
            }
        };
        // stashes that cannot be read are not "no stashes": the copy waits, it never goes with them
        let stashes = match stash_oids(&repo) {
            Ok(s) => s,
            Err(e) => {
                return Base::new(
                    Fate::Waits,
                    vec![format!("no se pudieron leer sus stashes: {e}")],
                );
            }
        };

        // Work not committed that a home repository already holds as a commit (the `copia/<slug>/wip` branch `join`
        // makes) is not a reason to stay. Not in a move, which checks each file's content on its own below.
        let mut opened: Option<Vec<(PathBuf, Repository)>> = None;
        let mut held_work = false;
        let mut held_ignored: Vec<String> = Vec::new();
        if !tree.dirty.is_empty() && !self.moving {
            let homes = self.open_holders(row);
            if let Some((line, ignored)) = work_held_as_commit(&repo, root, &homes) {
                *note = Some(line);
                held_ignored = ignored;
                held_work = true;
            }
            opened = Some(homes);
        }

        let mut stay = Vec::new();
        if !tree.dirty.is_empty() && !held_work {
            stay.push(format!(
                "{} archivos sin commit ({})",
                tree.dirty.len(),
                sample(&tree.dirty)
            ));
        }
        if !stashes.is_empty() {
            stay.push(format!("{} stashes", stashes.len()));
        }
        if let Some(home) = root
            .parent()
            .map(|p| norm(&p.to_string_lossy()))
            .filter(|p| self.homes.contains(p))
        {
            stay.push(format!("en su casa: {home}"));
        }
        if !stay.is_empty() && !self.moving {
            return Base::new(Fate::Stays, stay);
        }
        // in a move, the content of every file not committed must be in the destination (apply brings it as a commit)
        let work = if self.moving && !repo.is_bare() {
            match uncommitted_files(&repo, root, &self.known) {
                Ok(w) => w,
                Err(e) => {
                    return Base::new(Fate::Waits, vec![format!("no se pudo leer su estado: {e}")]);
                }
            }
        } else {
            Vec::new()
        };

        let mut wait = Vec::new();
        // ignored files no build makes again; whether a home copy holds them is read once the holders are known
        let lost: Vec<String> = tree
            .ignored
            .iter()
            .filter(|p| !regenerable_in(root, p))
            // an ignored file the home's commit of the copy's work holds with the same bytes (BUG-99)
            .filter(|p| !held_ignored.iter().any(|h| h == p.trim_end_matches('/')))
            .cloned()
            .collect();
        let lost_line = |names: &[String]| {
            format!(
                "archivos que git ignora y ningún repositorio guarda: {}",
                sample(names)
            )
        };
        if !repo.is_worktree() {
            match worktrees_outside(&repo, &row.root) {
                Ok(outside) if outside.is_empty() => {}
                Ok(outside) => wait.push(format!(
                    "tiene worktrees fuera de su carpeta: {}",
                    sample(&outside)
                )),
                Err(e) => wait.push(format!("no se pudieron leer sus worktrees: {e}")),
            }
        }
        let unindexed = self.unindexed_inside(root);
        if !unindexed.is_empty() {
            wait.push(format!(
                "contiene repositorios sin indexar: {}",
                sample(&unindexed)
            ));
        }

        let wanted = match reachable_tips(&repo, &stashes, self.own) {
            Ok(w) => w,
            Err(e) => {
                if !lost.is_empty() {
                    wait.push(lost_line(&lost));
                }
                wait.push(format!("no se pudieron leer sus refs: {e}"));
                return Base::new(Fate::Waits, wait);
            }
        };
        if wanted.is_empty() && work.is_empty() {
            if !lost.is_empty() {
                wait.push(lost_line(&lost));
            }
            return if wait.is_empty() {
                Base::new(Fate::Goes, vec!["no tiene historia ni archivos".to_owned()])
            } else {
                Base::new(Fate::Waits, wait)
            };
        }
        // BUG-189: a holder whose history was cut (`git clone --depth`) has the tip and not what comes before it
        let mut cut: Vec<String> = Vec::new();
        let mut holders: Vec<(PathBuf, Repository)> = Vec::new();
        for (at, holder) in opened.unwrap_or_else(|| self.open_holders(row)) {
            match cut_line(&repo, &holder, &at) {
                Some(line) => cut.push(line),
                None => holders.push((at, holder)),
            }
        }
        if holders.is_empty() {
            if !lost.is_empty() {
                wait.push(lost_line(&lost));
            }
            if cut.is_empty() {
                wait.push(format!(
                    "ningún repositorio de {} tiene su historia",
                    self.dest.display()
                ));
            }
            wait.extend(cut);
            return Base::new(Fate::Waits, wait);
        }
        // an ignored file a holder has at the same path with the same bytes is kept there (BUG-169); a name that may
        // hold a secret is never read, and keeps the copy
        let not_held: Vec<String> = lost
            .into_iter()
            .filter(|p| {
                secret_shaped(p)
                    || !holders
                        .iter()
                        .any(|(h, _)| same_bytes(&root.join(p), &h.join(p)))
            })
            .collect();
        if !not_held.is_empty() {
            wait.push(lost_line(&not_held));
        }
        // what each holder's references, stashes and HEAD reach, read once per holder and only when asked (BUG-173)
        let mut reached: Vec<Walked> = holders.iter().map(|_| Walked::NotYet).collect();
        let mut used: Vec<String> = Vec::new();
        let mut missing: Vec<String> = Vec::new();
        for (name, oid) in &wanted {
            let by = holder_of(&holders, &mut reached, *oid, None);
            match by.and_then(|i| holders.get(i)) {
                Some((p, _)) => {
                    let p = p.to_string_lossy().into_owned();
                    if !used.iter().any(|u| same(u, &p)) {
                        used.push(p);
                    }
                }
                None => missing.push(name.clone()),
            }
        }
        if !missing.is_empty() {
            // a holder that could not be walked may be cut without git's mark: that is why it holds nothing
            let unwalked = holders
                .iter()
                .zip(&reached)
                .filter(|(_, slot)| matches!(slot, Walked::Unreadable));
            cut.extend(
                unwalked.filter_map(|((at, holder), _)| unmarked_cut_line(&repo, holder, at)),
            );
            wait.push(format!(
                "{} no tiene: {}",
                self.dest.display(),
                sample(&missing)
            ));
            wait.extend(cut);
        }
        let mut lacking: Vec<String> = Vec::new();
        for (path, oid) in &work {
            if holder_of(&holders, &mut reached, *oid, Some(path)).is_none() {
                lacking.push(path.clone());
            }
        }
        if !lacking.is_empty() {
            wait.push(format!(
                "{} no tiene su trabajo sin commit: {}",
                self.dest.display(),
                sample(&lacking)
            ));
        }
        if wait.is_empty() && self.moving {
            Base {
                verdict: Fate::Goes,
                why: vec![format!(
                    "el destino tiene sus {} refs y sus {} archivos sin commit",
                    wanted.len(),
                    work.len()
                )],
                held_by: used,
            }
        } else if wait.is_empty() {
            Base {
                verdict: Fate::Goes,
                why: vec![format!(
                    "sin cambios, sin stashes y sin commit propio en {ACTIVE_DAYS} días; {} refs en el destino",
                    wanted.len()
                )],
                held_by: used,
            }
        } else {
            Base::new(Fate::Waits, wait)
        }
    }
}

/// Whether `rel` (a path git reports as ignored, a folder ending in `/`) names a file that may hold a secret: its
/// content is never read, so such a file always keeps its copy (the operator's rule of 2026-11-28).
fn secret_shaped(rel: &str) -> bool {
    rel.trim_end_matches(['/', '\\'])
        .split(['/', '\\'])
        .any(|part| {
            let p = part.to_ascii_lowercase();
            p.starts_with(".env")
                || p.starts_with("id_")
                || p.ends_with(".pem")
                || p.ends_with(".key")
                || p.ends_with(".p12")
                || p.ends_with(".pfx")
                || p.contains("credential")
                || p.contains("secret")
                || p == "keys.txt"
        })
}

/// Whether `there` holds what `here` holds: the same bytes for a file, and for a folder every file below it (a
/// link is not followed). Any error reading either side answers no.
fn same_bytes(here: &Path, there: &Path) -> bool {
    let (Ok(a), Ok(b)) = (fs::symlink_metadata(here), fs::symlink_metadata(there)) else {
        return false;
    };
    if a.is_dir() {
        if !b.is_dir() {
            return false;
        }
        let Ok(entries) = fs::read_dir(here) else {
            return false;
        };
        return entries.into_iter().all(|e| {
            e.is_ok_and(|e| {
                !secret_shaped(&e.file_name().to_string_lossy())
                    && same_bytes(&e.path(), &there.join(e.file_name()))
            })
        });
    }
    a.is_file()
        && b.is_file()
        && a.len() == b.len()
        && matches!((fs::read(here), fs::read(there)), (Ok(x), Ok(y)) if x == y)
}

impl Ctx<'_> {
    /// One phrase per indexed repository, other than `row` and those inside it, whose root manifest reaches `row`'s
    /// folder or a folder below it by path ([`crate::bypath`]): «<otro> la usa por ruta (<manifiesto>)», `<otro>`
    /// being that repository's root as the index holds it. Any indexed repository counts, also one that would itself
    /// go. The manifests are read once per run, and only when some copy would go.
    ///
    /// A manifest that is there and cannot be read could name any folder, so it gives «no se pudo leer <manifiesto>
    /// de <otro>» for every copy that does not hold its repository (BUG-179).
    fn used_by_path(&self, row: &RepositoryRow) -> Vec<String> {
        let read = self.by_path.get_or_init(|| {
            let mut all = ByPath {
                uses: Vec::new(),
                unread: Vec::new(),
            };
            for other in self.rows {
                let found = crate::bypath::uses(Path::new(&other.root));
                all.uses
                    .extend(found.paths.into_iter().map(|(manifest, target)| PathUse {
                        user: other.root.clone(),
                        manifest,
                        target: target.to_string_lossy().into_owned(),
                    }));
                all.unread.extend(
                    found
                        .unread
                        .into_iter()
                        .map(|manifest| (other.root.clone(), manifest)),
                );
            }
            all
        });
        let mut out: Vec<String> = read
            .uses
            .iter()
            .filter(|u| !under(&u.user, &row.root))
            .filter(|u| under(&u.target, &row.root))
            .map(|u| format!("{} la usa por ruta ({})", u.user, u.manifest))
            .chain(
                read.unread
                    .iter()
                    .filter(|(user, _)| !under(user, &row.root))
                    .map(|(user, manifest)| format!("no se pudo leer {manifest} de {user}")),
            )
            .collect();
        out.sort();
        out.dedup();
        out
    }

    /// The repositories under the destination that may hold `row`: the place its origin names, the place a
    /// repository without origin gets, and every indexed one with its origin or its root commit.
    fn candidates(&self, row: &RepositoryRow) -> Vec<PathBuf> {
        let mut out: Vec<PathBuf> = Vec::new();
        if let Some(k) = row
            .origin
            .as_deref()
            .and_then(domain::origin::normalize_origin)
        {
            out.push(self.dest.join(&k.org).join(&k.repo));
        }
        if let Some(name) = Path::new(&row.root).file_name() {
            out.push(self.dest.join(self.owner).join(name));
        }
        for h in self.held {
            let same_origin = row.origin_key.is_some() && h.origin_key == row.origin_key;
            let same_root = row.root_commit.is_some() && h.root_commit == row.root_commit;
            if same_origin || same_root {
                out.push(PathBuf::from(&h.root));
            }
        }
        let mut seen = HashSet::new();
        out.retain(|p| {
            let p_s = p.to_string_lossy();
            let own_store = self
                .checkout_of
                .as_deref()
                .is_some_and(|parent| same(&p_s, parent));
            !own_store && p.exists() && seen.insert(norm(&p_s))
        });
        out
    }

    /// [`Self::candidates`] opened; the ones that cannot be opened are left out.
    fn open_holders(&self, row: &RepositoryRow) -> Vec<(PathBuf, Repository)> {
        self.candidates(row)
            .into_iter()
            .filter_map(|p| git::open_repository(&p).ok().map(|r| (p, r)))
            .collect()
    }

    /// Folders with a `.git` inside `root` that the index does not hold: deleting `root` would lose them unseen.
    fn unindexed_inside(&self, root: &Path) -> Vec<String> {
        let mut out = Vec::new();
        let mut stack: Vec<PathBuf> = vec![root.to_path_buf()];
        while let Some(dir) = stack.pop() {
            let Ok(entries) = fs::read_dir(&dir) else {
                continue;
            };
            for e in entries.flatten() {
                let Ok(ft) = e.file_type() else { continue };
                let name = e.file_name();
                if !ft.is_dir() || git::is_git_entry(&name) || git::is_skipped(&name) {
                    continue;
                }
                let path = e.path();
                let key = norm(&path.to_string_lossy());
                if (path.join(".git").exists() || git::is_bare_repository(&path))
                    && !self.known.contains(&key)
                {
                    out.push(path.to_string_lossy().into_owned());
                }
                stack.push(path);
            }
        }
        out.sort();
        out
    }

    /// Deletes every folder that goes, after judging it and everything inside it again; marks them deleted and
    /// removes their rows from the index.
    fn delete(
        &self,
        index: &Index,
        folder: &Path,
        mine: &[&RepositoryRow],
        repos: &mut [Judged],
    ) -> Result<(), OrganizeError> {
        let goes: Vec<usize> = (0..repos.len())
            .filter(|&i| repos[i].verdict == Fate::Goes)
            .collect();
        for &i in &goes {
            let root = repos[i].root.clone();
            // its folder goes with an outer one that goes
            if goes
                .iter()
                .any(|&j| j != i && inside(&root, &repos[j].root))
            {
                continue;
            }
            let inner: Vec<usize> = (0..repos.len())
                .filter(|&j| under(&repos[j].root, &root))
                .collect();
            let again: Vec<(usize, Base)> = inner
                .iter()
                .filter_map(|&j| {
                    mine.iter()
                        .find(|r| same(&r.root, &repos[j].root))
                        .map(|r| (j, self.base(r)))
                })
                .collect();
            if let Some((_, b)) = again.iter().find(|(_, b)| b.verdict != Fate::Goes) {
                repos[i].verdict = Fate::Waits;
                repos[i].why = b.why.clone();
                repos[i]
                    .why
                    .insert(0, "cambió al volver a mirarlo".to_owned());
                continue;
            }
            if let Err(e) = remove_tree(Path::new(&root)) {
                repos[i].why.push(format!("no se pudo borrar: {e}"));
                continue;
            }
            // nothing of it stays behind: an intake copy's note of its source, and the folders it leaves empty
            crate::intake::tidy_after(Path::new(&root), folder);
            for &j in &inner {
                repos[j].verdict = Fate::Deleted;
                if let Some(r) = mine.iter().find(|r| same(&r.root, &repos[j].root)) {
                    index.remove_repository(r.id)?;
                }
            }
        }
        Ok(())
    }
}

/// When `holders` (home repositories) hold the copy's uncommitted work as a commit, the line that names it: the work
/// is built as a tree the way `join` builds a `wip` (so the tree is the same when the work is), and a holder's ref
/// tip must have exactly that tree. A holder with a remote counts only a commit its remote-tracking refs reach, since
/// a commit only on this machine is not kept elsewhere. Nothing is written to disk: the blobs and trees live in a
/// memory backend of a second handle on the copy. `None` when nothing matches or anything cannot be read (the copy
/// then keeps its reason to stay).
fn work_held_as_commit(
    repo: &Repository,
    root: &Path,
    holders: &[(PathBuf, Repository)],
) -> Option<(String, Vec<String>)> {
    if repo.is_bare() || holders.is_empty() {
        return None;
    }
    let head_tree = repo.head().ok()?.peel_to_commit().ok()?.tree().ok()?;
    let workdir = repo.workdir()?;
    // a second handle: the memory backend is added to its object database only, and takes every write
    let scratch = git::open_repository(root).ok()?;
    scratch.odb().ok()?.add_new_mempack_backend(1000).ok()?;
    // the file's bytes as they are, as `join` stores them (it writes into the home, outside the copy, so no filter
    // such as autocrlf applies); a buffer write goes to the memory backend
    let raw = |p: &Path| -> Result<Oid, git2::Error> {
        let too_big = fs::metadata(p).map_or(true, |m| m.len() > RAW_MAX);
        if too_big {
            return Err(git2::Error::from_str("archivo demasiado grande o ilegible"));
        }
        let bytes = fs::read(p).map_err(|e| git2::Error::from_str(&e.to_string()))?;
        scratch.blob(&bytes)
    };
    let (tree_id, _) = crate::apply::wip_tree(repo, workdir, &scratch, &head_tree, &raw).ok()?;
    let head_id = repo.head().ok()?.target()?;
    let copy_tree = scratch.find_tree(tree_id).ok()?;
    let copy_entries = tree_entries(&copy_tree);
    for (path, holder) in holders {
        if same(&path.to_string_lossy(), &root.to_string_lossy()) {
            continue;
        }
        let holds = |c: &git2::Commit<'_>| {
            c.tree_id() == tree_id
                || (c.parent_id(0).is_ok_and(|p| p == head_id)
                    && c.tree().is_ok_and(|t| {
                        differs_only_by_ignored(repo, workdir, &copy_entries, &tree_entries(&t))
                    }))
        };
        if let Some((name, at)) = ref_holding(holder, holds) {
            // the ignored files the commit holds with the copy's bytes are held too
            let ignored: Vec<String> = holder
                .find_commit(at)
                .and_then(|c| c.tree())
                .map(|t| {
                    tree_entries(&t)
                        .into_keys()
                        .filter(|p| !copy_entries.contains_key(p))
                        .collect()
                })
                .unwrap_or_default();
            return Some((
                format!(
                    "su trabajo sin commit es el árbol de {name} en {}",
                    path.display()
                ),
                ignored,
            ));
        }
    }
    None
}

/// Largest file read whole to judge whether a home holds a copy's work; a larger one keeps the copy's reason to stay.
const RAW_MAX: u64 = 256 * 1024 * 1024;

/// Every blob and submodule entry of `tree`, by path with `/`.
fn tree_entries(tree: &git2::Tree<'_>) -> BTreeMap<String, Oid> {
    let mut out = BTreeMap::new();
    let _ = tree.walk(git2::TreeWalkMode::PreOrder, |dir, e| {
        if e.kind() != Some(git2::ObjectType::Tree)
            && let Some(name) = e.name()
        {
            out.insert(format!("{dir}{name}"), e.id());
        }
        git2::TreeWalkResult::Ok
    });
    out
}

/// Whether a home's commit holds the copy's work although its tree is not the copy's: every path where the two differ
/// is one the commit has and the copy's tree lacks only because git ignores it in the copy now (a global excludes file
/// added after `join`), with the copy's file holding the same bytes. Anything else, a path the copy has that the
/// commit lacks or holds otherwise, is a difference.
fn differs_only_by_ignored(
    repo: &Repository,
    workdir: &Path,
    copy: &BTreeMap<String, Oid>,
    commit: &BTreeMap<String, Oid>,
) -> bool {
    if copy.iter().any(|(p, id)| commit.get(p) != Some(id)) {
        return false;
    }
    commit
        .iter()
        .filter(|(p, _)| !copy.contains_key(*p))
        .all(|(p, id)| {
            repo.is_path_ignored(p).unwrap_or(false)
                && git2::Oid::hash_file(git2::ObjectType::Blob, workdir.join(p))
                    .is_ok_and(|h| h == *id)
        })
}

/// `<short oid> (<branch>)` for a commit under `refs/heads` or `refs/remotes` of `holder` that `holds` the copy's work,
/// and that is on its remote when it has one.
fn ref_holding(
    holder: &Repository,
    holds: impl Fn(&git2::Commit<'_>) -> bool,
) -> Option<(String, Oid)> {
    let has_remote = holder.remotes().is_ok_and(|r| !r.is_empty());
    let mut tips: Vec<(String, Oid, bool)> = Vec::new();
    for r in holder.references().ok()?.flatten() {
        let Some(name) = r.name() else { continue };
        let (short, remote) = if let Some(s) = name.strip_prefix("refs/heads/") {
            (s, false)
        } else if let Some(s) = name.strip_prefix("refs/remotes/") {
            (s, true)
        } else {
            continue;
        };
        if let Ok(c) = r.peel_to_commit() {
            tips.push((short.to_owned(), c.id(), remote));
        }
    }
    let on_remote = |oid: Oid| {
        tips.iter().any(|(_, tip, remote)| {
            *remote && (*tip == oid || holder.graph_descendant_of(*tip, oid).unwrap_or(false))
        })
    };
    // a local branch is named before a remote one
    tips.iter()
        .filter(|(_, oid, _)| holder.find_commit(*oid).is_ok_and(|c| holds(&c)))
        .filter(|(_, oid, _)| !has_remote || on_remote(*oid))
        .min_by_key(|(_, _, remote)| *remote)
        .map(|(name, oid, _)| (format!("{} ({name})", &oid.to_string()[..7]), *oid))
}

/// The working tree: paths not committed, and paths git ignores (without descending into an ignored folder).
struct TreeState {
    dirty: Vec<String>,
    ignored: Vec<String>,
}

fn tree_state(repo: &Repository) -> Result<TreeState, git2::Error> {
    let mut t = TreeState {
        dirty: Vec::new(),
        ignored: Vec::new(),
    };
    if repo.is_bare() {
        return Ok(t);
    }
    let mut opts = StatusOptions::new();
    opts.include_untracked(true)
        .recurse_untracked_dirs(false)
        .include_ignored(true)
        .recurse_ignored_dirs(false)
        .exclude_submodules(true);
    for e in repo.statuses(Some(&mut opts))?.iter() {
        let Some(path) = e.path().map(str::to_owned) else {
            continue;
        };
        if e.status().is_ignored() {
            t.ignored.push(path);
        } else {
            t.dirty.push(path);
        }
    }
    Ok(t)
}

/// Every file of the working tree not committed as it is (changed or untracked, untracked folders walked), with the id
/// its content has as a blob; a deleted file holds nothing and is left out, and so is what lies in a repository nested
/// in this one (`known`, normalized roots), which is judged on its own.
pub(crate) fn uncommitted_files(
    repo: &Repository,
    root: &Path,
    known: &HashSet<String>,
) -> Result<Vec<(String, Oid)>, git2::Error> {
    let mut opts = StatusOptions::new();
    opts.include_untracked(true)
        .recurse_untracked_dirs(true)
        .include_ignored(false)
        .exclude_submodules(true);
    let mut out = Vec::new();
    for e in repo.statuses(Some(&mut opts))?.iter() {
        let Some(rel) = e.path() else { continue };
        let full = root.join(rel.trim_end_matches(['/', '\\']));
        if !fs::symlink_metadata(&full).is_ok_and(|m| m.is_file()) {
            continue;
        }
        let nested = full
            .ancestors()
            .skip(1)
            .take_while(|a| *a != root)
            .any(|a| known.contains(&norm(&a.to_string_lossy())));
        if nested {
            continue;
        }
        out.push((
            rel.to_owned(),
            Oid::hash_file(git2::ObjectType::Blob, &full)?,
        ));
    }
    Ok(out)
}

/// The commit of every stash, newest first: none without `refs/stash`; with it, always what `refs/stash` itself
/// points at (the newest stash, there even when its reflog is gone or empty), then every entry of its reflog, each
/// once.
///
/// # Errors
/// `refs/stash` is there and it, or its reflog, cannot be read: the stashes are not known, and a copy judged without
/// them could go with the only copy of them.
pub(crate) fn stash_oids(repo: &Repository) -> Result<Vec<Oid>, git2::Error> {
    // reading the reflog of a ref that does not exist makes its empty log file: judging writes nothing
    let newest = match repo.find_reference("refs/stash") {
        Ok(reference) => reference.peel(git2::ObjectType::Any)?.id(),
        Err(e) if e.code() == git2::ErrorCode::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut out = vec![newest];
    for entry in repo.reflog("refs/stash")?.iter() {
        let oid = entry.id_new();
        if !out.contains(&oid) {
            out.push(oid);
        }
    }
    Ok(out)
}

/// The person's own organizations, lowercase: those with a home of their own, and the owner of the repositories with
/// no `origin`.
pub(crate) fn own_orgs(homes: &[(String, String)], owner: &str) -> HashSet<String> {
    homes
        .iter()
        .map(|(org, _)| org.to_lowercase())
        .chain(std::iter::once(owner.to_lowercase()))
        .collect()
}

/// Every ref's commit (or object), the detached HEAD, each stash and, for a repository that is not itself a linked
/// worktree, the detached HEAD of every worktree record ([`worktree_heads`]), named for the answer. A remote branch
/// counts only when its remote is one of the person's own organizations (`own`, lowercase): another's remote holds its
/// own branches, and those are not the person's to lose.
///
/// # Errors
/// The references or a worktree record cannot be read: what the repository holds is not known.
pub(crate) fn reachable_tips(
    repo: &Repository,
    stashes: &[Oid],
    own: &HashSet<String>,
) -> Result<Vec<(String, Oid)>, git2::Error> {
    let mut out: Vec<(String, Oid)> = Vec::new();
    for r in repo.references()? {
        let r = r?;
        let name = r.shorthand().unwrap_or("?").to_owned();
        let full = r.name().unwrap_or("");
        if full == "refs/stash" {
            continue;
        }
        if let Some(rest) = full.strip_prefix("refs/remotes/") {
            let remote = rest.split('/').next().unwrap_or("");
            let org = repo
                .find_remote(remote)
                .ok()
                .and_then(|rm| rm.url().and_then(domain::origin::normalize_origin))
                .map(|k| k.org);
            if !org.is_some_and(|o| own.contains(&o)) {
                continue;
            }
        }
        let oid = match r.peel(git2::ObjectType::Any) {
            Ok(o) => o.id(),
            Err(_) => match r.target() {
                Some(o) => o,
                None => continue,
            },
        };
        out.push((name, oid));
    }
    if repo.head_detached().unwrap_or(false)
        && let Some(oid) = repo.head().ok().and_then(|h| h.target())
    {
        out.push(("HEAD".to_owned(), oid));
    }
    if !repo.is_worktree() {
        out.extend(worktree_heads(repo)?);
    }
    for (i, oid) in stashes.iter().enumerate() {
        out.push((format!("stash@{{{i}}}"), *oid));
    }
    Ok(out)
}

/// The commit of the detached `HEAD` of every linked worktree record of `repo`, read from `<common>/worktrees` and not
/// from [`Repository::worktrees`], which leaves out a record git finds incomplete. A worktree whose folder was moved,
/// deleted or is on a drive that is not there takes nothing of its commit with it: only `repo` holds it, and it goes
/// with `repo` (BUG-198). A `HEAD` on a branch adds nothing, and neither does a commit the repository no longer has.
///
/// # Errors
/// The records, or the `HEAD` of one, cannot be read: what they hold is not known.
fn worktree_heads(repo: &Repository) -> Result<Vec<(String, Oid)>, git2::Error> {
    let records = repo.commondir().join("worktrees");
    let unread = |e: std::io::Error| {
        git2::Error::from_str(&format!(
            "los registros de worktrees en {} son ilegibles: {e}",
            records.display()
        ))
    };
    let entries = match fs::read_dir(&records) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(unread(e)),
    };
    let odb = repo.odb()?;
    let mut out = Vec::new();
    for entry in entries {
        let entry = entry.map_err(unread)?;
        if !entry.file_type().map_err(unread)?.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let head = fs::read_to_string(entry.path().join("HEAD")).map_err(|e| {
            git2::Error::from_str(&format!("el HEAD del worktree {name} es ilegible: {e}"))
        })?;
        let head = head.trim_end();
        if head.starts_with("ref: ") {
            continue;
        }
        // the whole id: `Oid::from_str` also takes a prefix of one and fills the rest with zeros
        let oid = Some(head)
            .filter(|h| h.len() == 40 && h.bytes().all(|b| b.is_ascii_hexdigit()))
            .and_then(|h| Oid::from_str(h).ok())
            .ok_or_else(|| {
                git2::Error::from_str(&format!(
                    "el HEAD del worktree {name} no es una rama ni un commit"
                ))
            })?;
        if odb.exists(oid) {
            out.push((format!("HEAD del worktree {name}"), oid));
        }
    }
    out.sort();
    Ok(out)
}

/// Whether `repo` has the object at all, reachable or not: the cheap question asked before the walk.
fn has_object(repo: &Repository, oid: Oid) -> bool {
    repo.odb().is_ok_and(|odb| odb.exists(oid))
}

/// What one holder reaches, as far as it was asked.
enum Walked {
    /// Not asked yet.
    NotYet,
    /// What its references, stashes and HEAD reach.
    Read(Reached),
    /// Its references could not be read: it holds nothing.
    Unreadable,
}

/// The position of the first of `holders` that holds `oid`: one of its references, its stashes or its HEAD reaches
/// the commit or names the object (a tag's own object, what a tag points at), not merely that the object is in its
/// store, where git's next clean-up would remove it once nothing reaches it (BUG-173). With `file`, `oid` is the
/// content of that uncommitted file, held when a commit a reference points at has it at that path.
///
/// `reached` has one slot per holder and keeps what each one reaches from one question to the next, so a holder is
/// walked once, and only if it has the object; a holder whose references cannot be read holds nothing.
fn holder_of(
    holders: &[(PathBuf, Repository)],
    reached: &mut [Walked],
    oid: Oid,
    file: Option<&str>,
) -> Option<usize> {
    for (i, ((_, repo), slot)) in holders.iter().zip(reached.iter_mut()).enumerate() {
        if !has_object(repo, oid) {
            continue;
        }
        if matches!(slot, Walked::NotYet) {
            *slot = match Reached::of(repo) {
                Ok(held) => Walked::Read(held),
                Err(_) => Walked::Unreadable,
            };
        }
        let Walked::Read(held) = slot else {
            continue;
        };
        let holds = match file {
            Some(rel) => held.holds_file(repo, rel, oid),
            None => held.holds(oid),
        };
        if holds {
            return Some(i);
        }
    }
    None
}

/// The folders of the linked worktrees of `repo` that are on disk and not under `folder`: their index, their detached
/// `HEAD` and every commit they made live in `repo`, and go with it.
///
/// # Errors
/// The worktrees cannot be listed or one cannot be opened: an empty list would let `repo` go with them.
pub(crate) fn worktrees_outside(
    repo: &Repository,
    folder: &str,
) -> Result<Vec<String>, git2::Error> {
    let names = repo.worktrees()?;
    let mut out = Vec::new();
    for name in names.iter() {
        let Some(name) = name else {
            return Err(git2::Error::from_str(
                "un worktree tiene un nombre ilegible",
            ));
        };
        let path = repo
            .find_worktree(name)?
            .path()
            .to_string_lossy()
            .into_owned();
        if Path::new(&path).exists() && !under(&path, folder) {
            out.push(path);
        }
    }
    Ok(out)
}

/// The author time of the newest commit, on any local branch or the HEAD, not written by Organizar.
fn last_own_commit(repo: &Repository) -> Option<i64> {
    let mut tips: Vec<Oid> = Vec::new();
    if let Ok(branches) = repo.branches(Some(git2::BranchType::Local)) {
        tips.extend(branches.flatten().filter_map(|(b, _)| b.get().target()));
    }
    if let Some(oid) = repo.head().ok().and_then(|h| h.target()) {
        tips.push(oid);
    }
    let mut best: Option<i64> = None;
    for tip in tips {
        let mut at = repo.find_commit(tip).ok();
        for _ in 0..WALK {
            let Some(c) = at else { break };
            if c.author().name() != Some(ORGANIZAR) {
                let t = c.author().when().seconds();
                best = Some(best.map_or(t, |b| b.max(t)));
                break;
            }
            at = c.parent(0).ok();
        }
    }
    best
}

/// Whether an ignored `path` is something a build or an editor makes again.
pub(crate) fn regenerable(path: &str) -> bool {
    let p = path.trim_end_matches(['/', '\\']).to_lowercase();
    let parts: Vec<&str> = p.split(['/', '\\']).collect();
    if parts.iter().any(|c| REGENERABLE.contains(c)) {
        return true;
    }
    parts
        .last()
        .and_then(|n| n.rsplit_once('.'))
        .is_some_and(|(_, ext)| REGENERABLE_EXT.contains(&ext))
}

/// [`regenerable`], or an ignored folder under `root` that a build makes beside its marker (BUG-97): a folder whose
/// files are all compiled classes; `target-*` beside a `Cargo.toml`; `.astro` beside an `astro.config.*`; an empty
/// folder. A jar is not judged here: an ignored jar may be one put there by hand (BUG-171).
fn regenerable_in(root: &Path, path: &str) -> bool {
    if regenerable(path) {
        return true;
    }
    let rel = path.trim_end_matches(['/', '\\']);
    let full = root.join(rel);
    if !fs::symlink_metadata(&full).is_ok_and(|m| m.is_dir()) {
        return false;
    }
    let name = full
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let beside = |marker: &dyn Fn(&str) -> bool| {
        full.parent()
            .and_then(|p| fs::read_dir(p).ok())
            .is_some_and(|entries| {
                entries
                    .flatten()
                    .any(|e| marker(&e.file_name().to_string_lossy().to_lowercase()))
            })
    };
    if name.starts_with("target-") && beside(&|n| n == "cargo.toml") {
        return true;
    }
    if name == ".astro" && beside(&|n| n.starts_with("astro.config.")) {
        return true;
    }
    // every file below, by extension: none (an empty folder) or only compiled classes
    let mut files = Vec::new();
    if !files_under(&full, &mut files) {
        return false;
    }
    files.iter().all(|f| {
        f.extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("class"))
    })
}

/// Pushes every file below `dir` into `out`; false when a folder cannot be read or a link is met (it is not judged).
fn files_under(dir: &Path, out: &mut Vec<PathBuf>) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    for e in entries.flatten() {
        let Ok(t) = e.file_type() else { return false };
        if t.is_symlink() {
            return false;
        }
        if t.is_dir() {
            if !files_under(&e.path(), out) {
                return false;
            }
        } else {
            out.push(e.path());
        }
    }
    true
}

pub(crate) fn sample(names: &[String]) -> String {
    let mut s = names
        .iter()
        .take(SAMPLE)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    if names.len() > SAMPLE {
        s.push_str(&format!(" y {} más", names.len() - SAMPLE));
    }
    s
}

/// Removes the folder at `root`, read-only files included (git writes its objects read-only). Symbolic links and
/// junctions are removed, never followed.
pub(crate) fn remove_tree(root: &Path) -> std::io::Result<()> {
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for e in fs::read_dir(&dir)? {
            let path = e?.path();
            let md = fs::symlink_metadata(&path)?;
            if md.file_type().is_symlink() {
                continue;
            }
            if md.is_dir() {
                stack.push(path);
            } else if md.permissions().readonly() {
                let mut perm = md.permissions();
                #[allow(
                    clippy::permissions_set_readonly_false,
                    reason = "on Windows this clears the read-only attribute git sets on its objects"
                )]
                perm.set_readonly(false);
                fs::set_permissions(&path, perm)?;
            }
        }
    }
    fs::remove_dir_all(root)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_output_is_regenerable_and_an_env_file_is_not() {
        assert!(regenerable("target/"));
        assert!(regenerable("ui/node_modules/"));
        assert!(regenerable("logs/run.log"));
        assert!(!regenerable(".env"));
        assert!(!regenerable("data/clients.db"));
    }

    #[test]
    fn build_output_beside_its_marker_is_regenerable_and_lookalikes_are_not() {
        let root = std::env::temp_dir().join(format!("sounding-regen-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let mk = |rel: &str, text: &str| {
            let p = root.join(rel);
            fs::create_dir_all(p.parent().expect("parent")).expect("dir");
            fs::write(p, text).expect("write");
        };
        // compiled classes, wherever they sit
        mk("hacks/m/java6-classes/a/B.class", "x");
        mk("hacks/m/java6-classes/a/C.class", "x");
        // a folder named like output that holds a source file
        mk("lib/classes/Main.java", "x");
        mk("lib/classes/Main.class", "x");
        // target-* beside its Cargo.toml, and one with no Cargo.toml
        mk("rs/Cargo.toml", "x");
        mk("rs/target-x/debug/a.rlib", "x");
        mk("other/target-x/debug/a.rlib", "x");
        // .astro beside astro.config.mjs
        mk("site/astro.config.mjs", "x");
        mk("site/.astro/types.d.ts", "x");
        // an empty folder
        fs::create_dir_all(root.join(".worktrees")).expect("empty");
        // a jar is not judged here (BUG-171)
        mk("modernlink.jar", "x");

        assert!(regenerable_in(&root, "hacks/m/java6-classes/"));
        assert!(!regenerable_in(&root, "lib/classes/"));
        assert!(regenerable_in(&root, "rs/target-x/"));
        assert!(!regenerable_in(&root, "other/target-x/"));
        assert!(regenerable_in(&root, "site/.astro/"));
        assert!(regenerable_in(&root, ".worktrees/"));
        assert!(!regenerable_in(&root, "modernlink.jar"));
        assert!(
            regenerable_in(&root, "target/"),
            "the name rule still holds"
        );
        let _ = fs::remove_dir_all(&root);
    }
}
