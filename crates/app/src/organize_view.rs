//! The window's read of "Organizar": the duplicates report of the index, exactly as `organize::duplicates`
//! decides it. This file adds no logic of its own; the Tauri command and `sounding organize duplicates` share the
//! same function. Nothing here reads or writes a repository.

use index::Index;
use organize::Report;

/// The report for everything the index holds.
pub(crate) fn report_for(index: &Index) -> Result<Report, String> {
    organize::duplicates(index).map_err(|e| crate::report(&e))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use git2::{Repository, Signature, Time};

    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sounding-app-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create folder");
        dir
    }

    fn sig(seconds: i64) -> Signature<'static> {
        Signature::new("t", "t@example.invalid", &Time::new(seconds, 0)).expect("signature")
    }

    fn commit(repo: &Repository, dir: &Path, file: &str, text: &str, seconds: i64) {
        fs::write(dir.join(file), text).expect("write");
        let mut index = repo.index().expect("index");
        index.add_path(Path::new(file)).expect("add");
        index.write().expect("write index");
        let tree = repo
            .find_tree(index.write_tree().expect("tree"))
            .expect("find tree");
        let parent = repo.head().ok().and_then(|h| h.peel_to_commit().ok());
        let parents: Vec<&git2::Commit<'_>> = parent.iter().collect();
        repo.commit(
            Some("HEAD"),
            &sig(seconds),
            &sig(seconds),
            "step",
            &tree,
            &parents,
        )
        .expect("commit");
    }

    #[test]
    fn an_empty_index_gives_the_four_empty_lists() {
        let idx = Index::open_in_memory().expect("index");
        let json = serde_json::to_value(report_for(&idx).expect("report")).expect("json");
        assert!(
            json["generated_at"]
                .as_str()
                .is_some_and(|s| s.ends_with('Z'))
        );
        for key in ["projects", "nested", "possible_forks", "unclassified"] {
            assert_eq!(json[key], serde_json::json!([]), "{key}");
        }
    }

    /// The window reads the same JSON shape as `sounding organize duplicates --json`: a project with its canonical copy
    /// and one copy that holds a commit of its own.
    #[test]
    fn two_copies_of_one_project_come_back_in_the_spec_shape() {
        let origin = "https://github.com/Inovacc/Omni.git";
        let a = scratch("view-a-longer-name");
        let b = scratch("view-b");
        let repo_a = Repository::init(&a).expect("init");
        let repo_b = Repository::init(&b).expect("init");
        for (repo, dir) in [(&repo_a, &a), (&repo_b, &b)] {
            repo.remote("origin", origin).expect("remote");
            commit(repo, dir, "a.txt", "1\n", 1_000);
        }
        commit(&repo_a, &a, "c.txt", "3\n", 3_000);
        commit(&repo_a, &a, "d.txt", "4\n", 4_000);
        commit(&repo_b, &b, "own.txt", "mine\n", 3_500);
        let mut idx = Index::open_in_memory().expect("index");
        for dir in [&a, &b] {
            let snap = git::snapshot(dir, git::ScanLimits::default()).expect("snapshot");
            idx.save_snapshot(&snap).expect("save");
        }
        let json = serde_json::to_value(report_for(&idx).expect("report")).expect("json");
        let project = &json["projects"][0];
        assert_eq!(project["key"], "github:inovacc/omni");
        assert_eq!(
            project["canonical"],
            git::canonical_root(&a).expect("root").display().to_string()
        );
        assert_eq!(project["copies"].as_array().map(Vec::len), Some(1));
        assert_eq!(project["copies"][0]["verdict"], "aporta");
        assert!(
            project["copies"][0]["reasons"]
                .as_array()
                .is_some_and(|r| !r.is_empty())
        );
        for dir in [a, b] {
            let _ = fs::remove_dir_all(dir);
        }
    }
}
