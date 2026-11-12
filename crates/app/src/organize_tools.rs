//! Lumi's tools for Organizar slice 1: `add_folder`, `duplicates_report` and `repository_states`. The decisions are
//! `organize`'s and the scan is `cli::scan_into`'s pieces, the same ones `sounding scan`, `sounding duplicates` and
//! `sounding states` run. They write only Sounding's own index and read repositories without modifying them, so
//! `crate::effect::TOOLS` marks them read-only. The destination plan and the apply step (slices 2 and 3) do not
//! exist yet; nothing here moves, copies or deletes a repository.

use std::path::Path;
use std::sync::Mutex;

use index::Index;
use serde_json::{Value, json};

/// Projects listed by `duplicates_report`, and copies per project, before the answer says it was cut.
const MAX_PROJECTS: usize = 25;
const MAX_COPIES: usize = 12;
/// Per-repository errors `add_folder` returns.
const MAX_ERRORS: usize = 20;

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
    let depth = depth.map_or(3, |d| usize::try_from(d).unwrap_or(usize::MAX).min(12));
    let roots = match cli::discover_roots(Path::new(path), depth) {
        Ok(roots) => roots,
        Err(e) => return json!({ "error": crate::report(&*e) }),
    };
    let mut outcome = cli::ScanOutcome {
        found: roots.len(),
        ..cli::ScanOutcome::default()
    };
    for root in &roots {
        let read = cli::read_repo(root, git::ScanLimits::default());
        let stored = locked(index, |idx| {
            cli::store_read(idx, root, &read, &mut outcome).map_err(|e| format!("{e:#}"))
        });
        if let Err(error) = stored {
            return json!({ "error": error, "found": outcome.found, "indexed": outcome.indexed });
        }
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
        "not_built": "El plan de destino (D:\\repos\\<org>\\<repo>) y su aplicación (Organizar, cortes 2 y 3) aún no existen.",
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
        assert!(
            out["not_built"]
                .as_str()
                .is_some_and(|s| s.contains("cortes 2 y 3"))
        );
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
}
