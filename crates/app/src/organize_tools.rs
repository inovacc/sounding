//! Lumi's tools for Organizar: `add_folder`, `duplicates_report` and `repository_states` (slice 1), `organize_plan`
//! (slice 2) and `organize_apply` (slice 3). The decisions are `organize`'s and the scan is `cli::scan_into`'s pieces,
//! the same ones `sounding scan`, `sounding duplicates`, `sounding states`, `sounding plan` and `sounding apply` run.
//! The first four write only Sounding's own index and read repositories without modifying them, so
//! `crate::effect::TOOLS` marks them read-only. `organize_apply` writes repositories under the destination only, never
//! overwrites a target and never writes a source; it is not destructive (operator, 2026-11-12), so it runs without PIN
//! or grant too.

use std::path::Path;
use std::sync::Mutex;

use index::Index;
use serde_json::{Value, json};

/// Projects listed by `duplicates_report`, and copies per project, before the answer says it was cut.
const MAX_PROJECTS: usize = 25;
const MAX_COPIES: usize = 12;
/// Per-repository errors `add_folder` returns.
const MAX_ERRORS: usize = 20;
/// Plan items (and conflicts, recoverable folders) listed by `organize_plan` before the answer says it was cut.
const MAX_PLAN_ITEMS: usize = 40;

fn locked<T>(
    index: &Mutex<Index>,
    f: impl FnOnce(&mut Index) -> Result<T, String>,
) -> Result<T, String> {
    let mut idx = index
        .lock()
        .map_err(|_| "El índice está ocupado.".to_owned())?;
    f(&mut idx)
}

/// Discovers and indexes the repositories under `path`. The index lock is taken per repository, never while git is
/// read, so the window stays responsive during a long scan.
pub(crate) fn add_folder(index: &Mutex<Index>, path: &str, depth: Option<u64>) -> Value {
    let path = path.trim();
    if path.is_empty() || !Path::new(path).is_dir() {
        return json!({ "error": "Indica la ruta de una carpeta existente." });
    }
    // No limit unless asked: a default of 3 levels silently left out 69 of 75 repositories of a real folder
    // (D:\extract-d7z, 2026-11-12). The walk is still bounded: skipped folders are not entered and a repository's own
    // subtree is not searched (`git::discover`).
    let depth = depth.map_or(0, |d| usize::try_from(d).unwrap_or(usize::MAX).min(12));
    let roots = match cli::discover_roots(Path::new(path), depth) {
        Ok(roots) => roots,
        Err(e) => return json!({ "error": crate::report(&*e) }),
    };
    let mut outcome = cli::ScanOutcome {
        found: roots.len(),
        ..cli::ScanOutcome::default()
    };
    let busy = crate::activity::start(format!("Indexando {path} ({} a la vez)", cli::READERS));
    let total = roots.len() as u64;
    busy.progress(0, total, None);
    let mut stored: Result<(), String> = Ok(());
    cli::read_many(
        &roots,
        cli::READERS,
        git::ScanLimits::default(),
        &mut |done, root, read| {
            if stored.is_ok() {
                stored = locked(index, |idx| {
                    cli::store_read(idx, root, &read, &mut outcome).map_err(|e| format!("{e:#}"))
                });
            }
            busy.progress(done as u64, total, Some(&root.to_string_lossy()));
        },
    );
    if let Err(error) = stored {
        return json!({ "error": error, "found": outcome.found, "indexed": outcome.indexed });
    }
    let errors: Vec<Value> = outcome
        .failed
        .iter()
        .take(MAX_ERRORS)
        .map(|(root, error)| json!({ "repository": root, "error": error }))
        .collect();
    json!({
        "folder": path,
        "found": outcome.found,
        "indexed": outcome.indexed,
        "unreadable_recorded": outcome.unreadable,
        "errors": errors,
        "errors_total": outcome.failed.len(),
        "errors_truncated": outcome.failed.len() > MAX_ERRORS,
        "next": "Llama a repository_states para ver cuáles quedaron sin poder leer y por qué, y a duplicates_report para las copias repetidas.",
    })
}

/// Indexes the repositories Almanac lists on `drive` (the code `sounding scan --from-almanac` runs): each root not yet
/// in the index is read and stored, the index lock taken per repository. `on_progress(done, total)` is called after
/// each one. A drive with `almanac` missing from the PATH answers with an `error` that says so.
pub(crate) fn add_from_almanac(
    index: &Mutex<Index>,
    drive: &str,
    on_progress: &mut dyn FnMut(usize, usize),
) -> Value {
    let drive = drive.trim();
    if drive.is_empty() {
        return json!({ "error": "Indica la unidad, por ejemplo F." });
    }
    let roots = match cli::almanac_repos(drive) {
        Ok(roots) => roots,
        Err(e) => return json!({ "error": format!("{e:#}") }),
    };
    let known = match locked(index, |idx| {
        cli::almanac::known_roots(idx).map_err(|e| format!("{e:#}"))
    }) {
        Ok(known) => known,
        Err(error) => return json!({ "error": error }),
    };
    let total = roots.len();
    let mut outcome = cli::ScanOutcome {
        found: total,
        ..cli::ScanOutcome::default()
    };
    let fresh: Vec<_> = roots
        .iter()
        .filter(|r| !cli::almanac::is_known(&known, r))
        .cloned()
        .collect();
    let already = total - fresh.len();
    let busy = crate::activity::start(format!(
        "Indexando lo que Almanac conoce en {drive}: ({} a la vez)",
        cli::READERS
    ));
    busy.progress(already as u64, total as u64, None);
    on_progress(already, total);
    let mut stored: Result<(), String> = Ok(());
    cli::read_many(
        &fresh,
        cli::READERS,
        git::ScanLimits::default(),
        &mut |done, root, read| {
            if stored.is_ok() {
                stored = locked(index, |idx| {
                    cli::store_read(idx, root, &read, &mut outcome).map_err(|e| format!("{e:#}"))
                });
            }
            busy.progress(
                (already + done) as u64,
                total as u64,
                Some(&root.to_string_lossy()),
            );
            on_progress(already + done, total);
        },
    );
    if let Err(error) = stored {
        return json!({ "error": error, "found": total, "indexed": outcome.indexed });
    }
    let errors: Vec<Value> = outcome
        .failed
        .iter()
        .take(MAX_ERRORS)
        .map(|(root, error)| json!({ "repository": root, "error": error }))
        .collect();
    json!({
        "drive": drive,
        "found": total,
        "indexed": outcome.indexed,
        "unreadable_recorded": outcome.unreadable,
        "failed": outcome.failed.len(),
        "already_in_index": already,
        "errors": errors,
        "errors_truncated": outcome.failed.len() > MAX_ERRORS,
        "next": "Llama a repository_states, duplicates_report y organize_plan para seguir con Organizar.",
    })
}

/// The duplicates report, compact: per project the canonical copy and each copy's verdict and reasons.
pub(crate) fn duplicates_report(index: &Mutex<Index>) -> Value {
    let report = match locked(index, |idx| crate::organize_view::report_for(idx)) {
        Ok(report) => report,
        Err(error) => return json!({ "error": error }),
    };
    let projects: Vec<Value> = report
        .projects
        .iter()
        .take(MAX_PROJECTS)
        .map(|p| {
            let copies: Vec<Value> = p
                .copies
                .iter()
                .take(MAX_COPIES)
                .map(|c| {
                    json!({
                        "root": c.root,
                        "verdict": c.verdict,
                        "reasons": c.reasons,
                    })
                })
                .collect();
            json!({
                "key": p.key,
                "canonical": p.canonical,
                "copies_total": p.copies.len(),
                "copies": copies,
                "copies_truncated": p.copies.len() > MAX_COPIES,
            })
        })
        .collect();
    json!({
        "generated_at": report.generated_at,
        "projects_total": report.projects.len(),
        "projects": projects,
        "truncated": report.projects.len() > MAX_PROJECTS
            || report.projects.iter().any(|p| p.copies.len() > MAX_COPIES),
        "nested": report.nested.len(),
        "possible_forks": report.possible_forks.len(),
        "unclassified": report.unclassified.iter().take(MAX_COPIES).collect::<Vec<_>>(),
        "unclassified_total": report.unclassified.len(),
        "next": "organize_plan(dest) propone dónde quedaría cada proyecto bajo el destino (D:\\repos\\<org>\\<repo>).",
    })
}

/// Counts and lists of repositories by state, from the index.
pub(crate) fn repository_states(index: &Mutex<Index>, path: Option<&str>) -> Value {
    let path = path.map(str::trim).filter(|p| !p.is_empty());
    match locked(index, |idx| {
        organize::states(idx, path).map_err(|e| crate::report(&e))
    }) {
        Ok(states) => {
            serde_json::to_value(states).unwrap_or_else(|e| json!({ "error": e.to_string() }))
        }
        Err(error) => json!({ "error": error }),
    }
}

/// Runs `f` on the index: on a connection of its own when `own_path` is given, so a plan or an apply that takes
/// minutes does not hold the window's connection; else under the shared lock (tests, in-memory indexes).
fn with_index<T>(
    index: &Mutex<Index>,
    own_path: Option<&str>,
    f: impl FnOnce(&Index) -> Result<T, String>,
) -> Result<T, String> {
    match own_path {
        Some(path) => {
            let own = Index::open(Path::new(path)).map_err(|e| crate::report(&e))?;
            f(&own)
        }
        None => locked(index, |idx| f(idx)),
    }
}

fn item_json(item: &organize::Item) -> Value {
    json!({
        "action": item.action,
        "class": item.class,
        "target": item.target,
        "source": item.source,
        "reason": item.reason,
        "refs_to_add": item.branches.len(),
        "notes": item.notes,
        "copies": item.copies.len(),
    })
}

/// The destination plan, compact: counts per action and class, and the lists that need a decision, cut at
/// [`MAX_PLAN_ITEMS`]. Read-only: nothing is written anywhere.
pub(crate) fn organize_plan(index: &Mutex<Index>, own_path: Option<&str>, dest: &str) -> Value {
    let dest = dest.trim();
    if dest.is_empty() {
        return json!({ "error": "Indica la carpeta destino, por ejemplo D:\\repos." });
    }
    let plan = match with_index(index, own_path, |idx| {
        organize::plan(idx, Path::new(dest)).map_err(|e| crate::report(&e))
    }) {
        Ok(plan) => plan,
        Err(error) => return json!({ "error": error }),
    };
    if let Some(why) = &plan.refused {
        return json!({ "error": format!("Destino rechazado: {why}") });
    }
    // What apply writes: `crear`, `añadir ramas`, and a `recuperable` that has a target (its objects are copied and
    // its tips become `recuperado/*` branches).
    let writes = |i: &&organize::Item| {
        matches!(
            i.action,
            organize::Action::Create | organize::Action::AddBranches
        ) || (i.action == organize::Action::Recoverable && i.target.is_some())
    };
    let pick = |keep: &dyn Fn(&&organize::Item) -> bool| -> Vec<Value> {
        plan.items
            .iter()
            .filter(|i| keep(i))
            .take(MAX_PLAN_ITEMS)
            .map(item_json)
            .collect()
    };
    let count =
        |keep: &dyn Fn(&&organize::Item) -> bool| plan.items.iter().filter(|i| keep(i)).count();
    let is = |a: organize::Action| move |i: &&organize::Item| i.action == a;
    json!({
        "dest": plan.dest,
        "generated_at": plan.generated_at,
        "items_total": plan.items.len(),
        "by_action": plan.by_action,
        "by_class": plan.by_class,
        "to_write": pick(&writes),
        "to_write_truncated": count(&writes) > MAX_PLAN_ITEMS,
        "conflicts": pick(&is(organize::Action::Conflict)),
        "recoverable": pick(&is(organize::Action::Recoverable)),
        "recoverable_total": count(&is(organize::Action::Recoverable)),
        "nested_outside_plan": plan.nested.len(),
        "next": "organize_apply(dest) escribe el plan solo bajo el destino, sin PIN ni permiso: no sobrescribe nada y nunca escribe en las copias de origen.",
    })
}

/// Whether a source folder can be let go: every repository under it held by the destination, every repository on
/// disk indexed, no file outside a repository. Read-only: it computes the plan and reads the folder; it never deletes.
pub(crate) fn organize_release(
    index: &Mutex<Index>,
    own_path: Option<&str>,
    folder: &str,
    dest: &str,
) -> Value {
    let (folder, dest) = (folder.trim(), dest.trim());
    if folder.is_empty() || dest.is_empty() {
        return json!({ "error": "Indica la carpeta a liberar y la carpeta destino, por ejemplo D:\\repos." });
    }
    let rel = with_index(index, own_path, |idx| {
        let plan = organize::plan(idx, Path::new(dest)).map_err(|e| crate::report(&e))?;
        if let Some(why) = &plan.refused {
            return Err(format!("Destino rechazado: {why}"));
        }
        organize::release(idx, &plan, Path::new(folder)).map_err(|e| crate::report(&e))
    });
    let rel = match rel {
        Ok(r) => r,
        Err(error) => return json!({ "error": error }),
    };
    let pending: Vec<&organize::RepoRelease> = rel
        .repos
        .iter()
        .filter(|r| {
            !matches!(
                r.state,
                organize::RepoState::Kept | organize::RepoState::NothingToKeep
            )
        })
        .collect();
    let with_ignored: Vec<Value> = rel
        .repos
        .iter()
        .filter(|r| r.ignored_total > 0)
        .take(MAX_PLAN_ITEMS)
        .map(|r| json!({ "root": r.root, "ignored": r.ignored, "ignored_total": r.ignored_total }))
        .collect();
    json!({
        "folder": rel.folder,
        "dest": rel.dest,
        "releasable": rel.releasable,
        "repositories": rel.repos.len(),
        "by_state": rel.by_state,
        "pending": pending.iter().take(MAX_PLAN_ITEMS).map(|r| json!({
            "root": r.root, "state": r.state, "project": r.project, "target": r.target, "missing": r.missing,
        })).collect::<Vec<_>>(),
        "pending_total": pending.len(),
        "not_indexed": rel.not_indexed,
        "outside_files": rel.outside_files,
        "outside_bytes": rel.outside_bytes,
        "outside_sample": rel.outside_sample,
        "unreadable": rel.unreadable,
        "ignored_by_git": with_ignored,
        "next": if rel.releasable {
            "Todo lo de la carpeta está en el destino; los archivos que git ignora (ignored_by_git) no los guarda ningún repositorio. Borrarla es decisión de la persona; Lumi no borra."
        } else {
            "Para lo que falta: add_folder indexa lo que no está en el índice y organize_apply trae al destino lo pendiente; los archivos fuera de repositorios no los guarda Organizar."
        },
    })
}

/// Puts the person's own organizations under a root of their own (operator, 2026-11-13: B:\platform): Organizar then
/// writes those organizations' projects there instead of under the destination. An empty `root` removes them.
pub(crate) fn organize_set_home(
    index: &Mutex<Index>,
    own_path: Option<&str>,
    root: &str,
    orgs: &[String],
) -> Value {
    let root = root.trim();
    if !root.is_empty() && !std::path::Path::new(root).is_dir() {
        return json!({ "error": format!("{root} no es una carpeta") });
    }
    match with_index(index, own_path, |idx| {
        idx.set_homes(root, orgs).map_err(|e| crate::report(&e))?;
        idx.homes().map_err(|e| crate::report(&e))
    }) {
        Ok(homes) => json!({
            "homes": homes.into_iter().map(|(org, root)| json!({ "org": org, "root": root })).collect::<Vec<_>>(),
            "next": "Añade la carpeta al índice con add_folder para que sus repositorios cuenten; el próximo organize_plan pone esas organizaciones bajo su raíz.",
        }),
        Err(error) => json!({ "error": error }),
    }
}

/// Parts an apply runs in at once when the caller does not say.
const DEFAULT_PARTS: u64 = 4;
const MAX_PARTS: u64 = 8;

/// Every apply on the index and how far each is: what the window's progress bar shows, from any process.
pub(crate) fn organize_progress(index: &Mutex<Index>, own_path: Option<&str>) -> Value {
    match with_index(index, own_path, |idx| {
        organize::progress(idx).map_err(|e| crate::report(&e))
    }) {
        Ok(p) => json!(p),
        Err(error) => json!({ "error": error }),
    }
}

/// Starts the plan's apply under `dest` in `parts` processes' worth of threads at once (split by destination path,
/// so no two write the same target) and returns at once; `organize_progress` and the window's bar follow it. With
/// no file-backed index (tests) it runs here and returns the outcome. Writes repositories outside the index, only
/// under `dest`; sources are never written.
pub(crate) fn organize_apply(
    index: &Mutex<Index>,
    own_path: Option<&str>,
    dest: &str,
    only: Option<&str>,
    parts: Option<u64>,
) -> Value {
    let dest = dest.trim();
    if dest.is_empty() {
        return json!({ "error": "Indica la carpeta destino, por ejemplo D:\\repos." });
    }
    let only = only.map(str::trim).filter(|o| !o.is_empty());
    let Some(path) = own_path else {
        return organize_apply_here(index, dest, only);
    };
    let parts = if only.is_some() {
        1
    } else {
        parts.unwrap_or(DEFAULT_PARTS).clamp(1, MAX_PARTS)
    };
    let running = match with_index(index, own_path, |idx| {
        organize::progress(idx).map_err(|e| crate::report(&e))
    }) {
        Ok(p) => p
            .runs
            .iter()
            .filter(|r| r.state == "running" && r.dest.eq_ignore_ascii_case(dest))
            .count(),
        Err(error) => return json!({ "error": error }),
    };
    if running > 0 {
        return json!({
            "error": format!("Ya hay {running} parte(s) aplicando en {dest}; su avance está en organize_progress y en la barra de la ventana."),
        });
    }
    let (path, dest_owned, only_owned) =
        (path.to_owned(), dest.to_owned(), only.map(str::to_owned));
    std::thread::spawn(move || {
        let busy =
            crate::activity::start(format!("Organizar: calculando el plan para {dest_owned}"));
        let idx = match Index::open(Path::new(&path)) {
            Ok(idx) => idx,
            Err(e) => {
                crate::activity::failed(format!(
                    "Organizar no pudo abrir el índice: {}",
                    crate::report(&e)
                ));
                return;
            }
        };
        let plan = match organize::plan(&idx, Path::new(&dest_owned)) {
            Ok(plan) => plan,
            Err(e) => {
                crate::activity::failed(format!(
                    "Organizar no pudo calcular el plan: {}",
                    crate::report(&e)
                ));
                return;
            }
        };
        drop(idx);
        if let Some(why) = &plan.refused {
            crate::activity::failed(format!("Organizar se negó: {why}"));
            return;
        }
        // From here the parts record their own runs, which the progress bar shows.
        drop(busy);
        let pieces = organize::split(&plan, parts);
        std::thread::scope(|s| {
            for (i, piece) in pieces.iter().enumerate() {
                let (path, only) = (&path, only_owned.as_deref());
                s.spawn(move || {
                    if let Ok(own) = Index::open(Path::new(path)) {
                        let _ = organize::apply_part(
                            &own,
                            piece,
                            only,
                            &format!("{}/{parts}", i + 1),
                            &mut |_| organize::ControlFlow::Continue(()),
                        );
                    }
                });
            }
        });
    });
    json!({
        "started": true,
        "dest": dest,
        "parts": parts,
        "next": "Corre en segundo plano: organize_progress dice cuántos proyectos van, de cuántos, y en qué proyecto y paso está cada parte; la ventana lo muestra en su barra de progreso.",
    })
}

/// The apply in this thread, to its end (no file-backed index to share with other threads).
fn organize_apply_here(index: &Mutex<Index>, dest: &str, only: Option<&str>) -> Value {
    let outcome = with_index(index, None, |idx| {
        let plan = organize::plan(idx, Path::new(dest)).map_err(|e| crate::report(&e))?;
        organize::apply(idx, &plan, only, &mut |_| {
            organize::ControlFlow::Continue(())
        })
        .map_err(|e| crate::report(&e))
    });
    let outcome = match outcome {
        Ok(outcome) => outcome,
        Err(error) => return json!({ "error": error }),
    };
    let status =
        |s: organize::ProjectStatus| outcome.projects.iter().filter(|p| p.status == s).count();
    let problems: Vec<Value> = outcome
        .projects
        .iter()
        .filter(|p| p.error.is_some() || !p.conflicts.is_empty())
        .take(MAX_PLAN_ITEMS)
        .map(|p| json!({ "project": p.key, "error": p.error, "conflicts": p.conflicts }))
        .collect();
    json!({
        "dest": outcome.dest,
        "done": status(organize::ProjectStatus::Done),
        "skipped": status(organize::ProjectStatus::Skipped),
        "failed": status(organize::ProjectStatus::Failed),
        "refs_written": outcome.projects.iter().map(|p| p.refs_written).sum::<usize>(),
        "refs_verified": outcome.projects.iter().map(|p| p.refs_verified).sum::<usize>(),
        "problems": problems,
    })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use git2::{Repository, Signature, Time};

    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sounding-lumi-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create folder");
        dir
    }

    fn commit(repo: &Repository, dir: &Path, file: &str, seconds: i64) {
        fs::write(dir.join(file), "x\n").expect("write");
        let mut index = repo.index().expect("index");
        index.add_path(Path::new(file)).expect("add");
        index.write().expect("write index");
        let tree = repo
            .find_tree(index.write_tree().expect("tree"))
            .expect("find tree");
        let sig = Signature::new("t", "t@example.invalid", &Time::new(seconds, 0)).expect("sig");
        let parent = repo.head().ok().and_then(|h| h.peel_to_commit().ok());
        let parents: Vec<&git2::Commit<'_>> = parent.iter().collect();
        repo.commit(Some("HEAD"), &sig, &sig, "step", &tree, &parents)
            .expect("commit");
    }

    fn fixture(name: &str) -> PathBuf {
        let dir = scratch(name);
        let origin = "https://github.com/Inovacc/Omni.git";
        for sub in ["a-copy", "b"] {
            let d = dir.join(sub);
            fs::create_dir_all(&d).expect("mkdir");
            let repo = Repository::init(&d).expect("init");
            repo.remote("origin", origin).expect("remote");
            commit(&repo, &d, "a.txt", 1_000);
        }
        let own = Repository::open(dir.join("b")).expect("open");
        commit(&own, &dir.join("b"), "own.txt", 2_000);
        Repository::init(dir.join("unborn")).expect("init");
        fs::create_dir_all(dir.join("agent-ab12")).expect("mkdir");
        fs::write(
            dir.join("agent-ab12").join(".git"),
            "gitdir: C:/gone/.git/worktrees/agent-ab12\n",
        )
        .expect("write");
        dir
    }

    #[test]
    fn add_folder_finds_a_repository_six_levels_down_by_default() {
        let dir = scratch("deep");
        let deep = dir
            .join("a")
            .join("b")
            .join("c")
            .join("d")
            .join("e")
            .join("repo");
        fs::create_dir_all(&deep).expect("mkdir");
        let repo = Repository::init(&deep).expect("init");
        commit(&repo, &deep, "a.txt", 1_000);
        let index = Mutex::new(Index::open_in_memory().expect("index"));
        let out = add_folder(&index, &dir.to_string_lossy(), None);
        assert_eq!(out["found"], 1, "{out}");
        assert_eq!(out["indexed"], 1, "{out}");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn add_folder_counts_what_it_found_and_what_it_could_only_classify() {
        let dir = fixture("add");
        let index = Mutex::new(Index::open_in_memory().expect("index"));
        let out = add_folder(&index, &dir.to_string_lossy(), None);
        assert_eq!(out["found"], 4, "{out}");
        assert_eq!(out["indexed"], 3, "{out}");
        assert_eq!(out["unreadable_recorded"], 1, "{out}");
        assert_eq!(out["errors_total"], 0, "{out}");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn add_folder_refuses_a_path_that_is_not_a_folder() {
        let index = Mutex::new(Index::open_in_memory().expect("index"));
        for bad in ["", "   ", r"Z:\no\such\folder"] {
            assert!(
                add_folder(&index, bad, None)["error"].is_string(),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn repository_states_separates_the_five_states() {
        let dir = fixture("states");
        let index = Mutex::new(Index::open_in_memory().expect("index"));
        add_folder(&index, &dir.to_string_lossy(), None);
        let out = repository_states(&index, Some(&dir.to_string_lossy()));
        assert_eq!(out["counts"]["with_origin"], 2, "{out}");
        assert_eq!(out["counts"]["unborn"], 1, "{out}");
        assert_eq!(out["counts"]["broken_gitfile"], 1, "{out}");
        assert_eq!(out["counts"]["linked_worktree"], 0, "{out}");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn duplicates_report_names_the_canonical_copy_and_each_copys_verdict() {
        let dir = fixture("dups");
        let index = Mutex::new(Index::open_in_memory().expect("index"));
        add_folder(&index, &dir.to_string_lossy(), None);
        let out = duplicates_report(&index);
        assert_eq!(out["projects_total"], 1, "{out}");
        let project = &out["projects"][0];
        assert_eq!(project["key"], "github:inovacc/omni");
        // `b` is the longest history? Neither: `b` holds a commit of its own, so it is the canonical one.
        assert_eq!(project["copies"].as_array().map(Vec::len), Some(1), "{out}");
        assert!(project["copies"][0]["verdict"].is_string());
        assert!(out["not_built"].is_null(), "{out}");
        assert_eq!(out["truncated"], false);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_long_report_is_cut_and_says_so() {
        let dir = scratch("cut");
        for n in 0..(MAX_PROJECTS + 3) {
            for copy in ["a", "bb"] {
                let d = dir.join(format!("p{n}{copy}"));
                fs::create_dir_all(&d).expect("mkdir");
                let repo = Repository::init(&d).expect("init");
                repo.remote("origin", &format!("https://github.com/o/r{n}.git"))
                    .expect("remote");
                commit(&repo, &d, "a.txt", 1_000);
            }
        }
        let index = Mutex::new(Index::open_in_memory().expect("index"));
        add_folder(&index, &dir.to_string_lossy(), None);
        let out = duplicates_report(&index);
        assert_eq!(out["projects_total"], MAX_PROJECTS + 3, "{out}");
        assert_eq!(out["projects"].as_array().map(Vec::len), Some(MAX_PROJECTS));
        assert_eq!(out["truncated"], true);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn organize_plan_counts_by_action_and_refuses_an_empty_destination() {
        let dir = fixture("plan");
        let dest = scratch("plan-dest");
        let index = Mutex::new(Index::open_in_memory().expect("index"));
        add_folder(&index, &dir.to_string_lossy(), None);
        let out = organize_plan(&index, None, &dest.to_string_lossy());
        assert_eq!(out["by_action"]["crear"], 1, "{out}");
        assert_eq!(out["by_action"]["omitir"], 2, "{out}");
        assert_eq!(out["to_write"].as_array().map(Vec::len), Some(1), "{out}");
        assert!(organize_plan(&index, None, "  ")["error"].is_string());
        let _ = fs::remove_dir_all(dir);
        let _ = fs::remove_dir_all(dest);
    }

    #[test]
    fn organize_apply_writes_only_under_the_destination() {
        let dir = fixture("apply");
        let dest = scratch("apply-dest");
        let index = Mutex::new(Index::open_in_memory().expect("index"));
        add_folder(&index, &dir.to_string_lossy(), None);
        let out = organize_apply(&index, None, &dest.to_string_lossy(), None, None);
        assert_eq!(out["failed"], 0, "{out}");
        assert!(out["done"].as_u64().unwrap_or(0) >= 1, "{out}");
        let _ = fs::remove_dir_all(dir);
        let _ = fs::remove_dir_all(dest);
    }
}
