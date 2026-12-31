//! The repositories a plan writes in, read from their folders with libgit2. Strictly read only: no `git` program (a
//! `git status` may rewrite the index), no index update, no network.

use std::path::{Path, PathBuf};

use git2::{BranchType, Commit, Oid, Repository, Sort, StatusOptions};
use project::worktree::{base_branch, base_resolved, main_repository};

use super::facts::RepoNow;

/// The most commits one history walk reads: a longer history is counted as this many, so a huge repository or a base
/// that shares nothing with the branch cannot stall the answer.
const WALK: usize = 500;

/// One row for each working folder that holds a folder of `scope`. A folder that does not exist or is in no
/// repository (or in one that cannot be opened) gives none.
/// Of the files without a commit only the ones changed from `since` on are counted.
pub(super) fn repos(scope: &[PathBuf], since: i64) -> Vec<RepoNow> {
    let mut seen: Vec<PathBuf> = Vec::new();
    let mut rows = Vec::new();
    for folder in scope.iter().filter(|f| f.is_dir()) {
        let Ok(repo) = Repository::discover(folder) else {
            continue;
        };
        if seen.iter().any(|s| s == repo.path()) {
            continue;
        }
        seen.push(repo.path().to_path_buf());
        rows.extend(read(&repo, since));
    }
    rows
}

/// `None` for a bare repository: nothing is written in it.
fn read(repo: &Repository, since: i64) -> Option<RepoNow> {
    // collected again so the root has no trailing separator and the platform's own slashes
    let root: PathBuf = repo.workdir()?.components().collect();
    // a linked worktree has its own HEAD: when the base is only "what is checked out", it is the main checkout's
    let main = main_repository(&root).ok();
    let base = base_branch(main.as_ref().unwrap_or(repo));
    let head = repo.head().ok().and_then(|h| h.target());
    let lacking = head.map_or_else(Vec::new, |head| beyond_base(repo, head, &base));
    let alone = head.map_or_else(Vec::new, |head| unpushed(repo, head));
    let (uncommitted, changed) = uncommitted(repo, &root, since).unwrap_or_default();
    Some(RepoNow {
        name: github_name(repo),
        branch: branch(repo),
        ahead: lacking.len(),
        unpushed: alone.len(),
        uncommitted,
        last_commit: lacking.iter().map(|c| c.time().seconds()).max(),
        last_doc: last_doc(repo, &lacking),
        only_here_since: alone
            .iter()
            .map(|c| c.time().seconds())
            .chain(changed)
            .min(),
        root,
        base,
    })
}

/// `owner/name` of `origin`, when it is on github.com.
fn github_name(repo: &Repository) -> Option<String> {
    let origin = repo.find_remote("origin").ok()?;
    let key = domain::origin::normalize_origin(origin.url()?)?;
    (key.host == "github.com").then(|| format!("{}/{}", key.org, key.repo))
}

/// The branch `HEAD` is on, one with no commit yet included; `None` when detached.
fn branch(repo: &Repository) -> Option<String> {
    let head = repo.find_reference("HEAD").ok()?;
    let name = head.symbolic_target()?.strip_prefix("refs/heads/")?;
    Some(name.to_owned())
}

/// The commits of `head` the base lacks, at most [`WALK`]; none when the base cannot be read.
fn beyond_base<'r>(repo: &'r Repository, head: Oid, base: &str) -> Vec<Commit<'r>> {
    let mut name = base_resolved(repo, base);
    if !name.starts_with("refs/") {
        // in full, so a tag of the same name cannot stand in for the branch
        name = format!("refs/heads/{name}");
    }
    let Ok(base) = repo.refname_to_id(&name) else {
        return Vec::new();
    };
    walk(repo, head, &[base])
}

/// The commits reachable from `head` and from none of `hidden`, newest first, at most [`WALK`].
fn walk<'r>(repo: &'r Repository, head: Oid, hidden: &[Oid]) -> Vec<Commit<'r>> {
    let Ok(mut walk) = repo.revwalk() else {
        return Vec::new();
    };
    if walk.set_sorting(Sort::TIME).is_err() || walk.push(head).is_err() {
        return Vec::new();
    }
    for &oid in hidden {
        // one that cannot be hidden must not count everything as missing
        if walk.hide(oid).is_err() {
            return Vec::new();
        }
    }
    walk.map_while(Result::ok)
        .take(WALK)
        .filter_map(|oid| repo.find_commit(oid).ok())
        .collect()
}

/// Commits of `head` that no remote-tracking branch holds, at most [`WALK`].
fn unpushed(repo: &Repository, head: Oid) -> Vec<Commit<'_>> {
    let Ok(branches) = repo.branches(Some(BranchType::Remote)) else {
        return Vec::new();
    };
    // `origin/HEAD` is symbolic and has no target of its own: left out, as it may name a branch that is gone
    let tips: Vec<Oid> = branches
        .filter_map(Result::ok)
        .filter_map(|(b, _)| b.get().target())
        .collect();
    walk(repo, head, &tips)
}

/// How many files are changed or untracked since `since`, ignored ones left out, and when the oldest of them changed; `None`
/// when the state cannot be read. A deleted file has no time of its own and is left out.
fn uncommitted(repo: &Repository, root: &Path, since: i64) -> Option<(usize, Option<i64>)> {
    let mut options = StatusOptions::new();
    options
        .include_untracked(true)
        .recurse_untracked_dirs(true)
        .include_ignored(false)
        .exclude_submodules(true)
        // the index on disk stays as it is
        .update_index(false)
        .no_refresh(true);
    let found = repo.statuses(Some(&mut options)).ok()?;
    let times: Vec<i64> = found
        .iter()
        .filter_map(|s| {
            let at = std::fs::metadata(root.join(s.path()?))
                .ok()?
                .modified()
                .ok()?;
            let age = at.duration_since(std::time::UNIX_EPOCH).ok()?;
            i64::try_from(age.as_secs()).ok()
        })
        .filter(|&at| at >= since)
        .collect();
    Some((times.len(), times.iter().copied().min()))
}

/// When the newest of `commits` that touched a Markdown file was made. A merge is passed over: against its first
/// parent it shows the other side's documents, which this branch did not write.
fn last_doc(repo: &Repository, commits: &[Commit<'_>]) -> Option<i64> {
    commits
        .iter()
        .filter(|c| c.parent_count() < 2 && touches_markdown(repo, c))
        .map(|c| c.time().seconds())
        .max()
}

/// The working folders a plan writes in: the repository of each folder of `scope` and, for a folder that only holds
/// repositories (the one of the worktrees), those directly in it that belong to a repository of the plan; all of them
/// when the plan names none.
fn written_in(scope: &[PathBuf]) -> Vec<Repository> {
    let mut named: Vec<Repository> = Vec::new();
    let mut held: Vec<Repository> = Vec::new();
    for folder in scope.iter().filter(|f| f.is_dir()) {
        // a folder its repository ignores is not that repository's work
        let own = Repository::discover(folder)
            .ok()
            .filter(|r| !r.is_path_ignored(folder).unwrap_or(false));
        if let Some(repo) = own {
            named.push(repo);
        } else if let Ok(entries) = std::fs::read_dir(folder) {
            held.extend(
                entries
                    .filter_map(Result::ok)
                    .filter_map(|e| Repository::open(e.path()).ok()),
            );
        }
    }
    if !named.is_empty() {
        held.retain(|h| named.iter().any(|n| n.commondir() == h.commondir()));
    }
    named.extend(held);
    let mut seen: Vec<PathBuf> = Vec::new();
    named.retain(|r| {
        let new = !seen.iter().any(|s| s == r.path());
        seen.push(r.path().to_path_buf());
        new
    });
    named
}

/// Whether the work committed in the folders of `scope` since `since` is documents only, and all of it is on a remote:
/// at least one commit, none that touches a file that is not Markdown, none only here, and no file changed since then
/// without a commit. What cannot be read is not documents.
pub(super) fn only_documents(scope: &[PathBuf], since: i64) -> bool {
    let mut found = false;
    for repo in written_in(scope) {
        let (Some(root), Some(head)) = (repo.workdir(), repo.head().ok().and_then(|h| h.target()))
        else {
            continue;
        };
        if uncommitted(&repo, root, since).is_none_or(|(files, _)| files > 0) {
            return false;
        }
        let recent = |c: &Commit<'_>| c.time().seconds() >= since;
        if unpushed(&repo, head).iter().any(recent) {
            return false;
        }
        let commits = walk(&repo, head, &[]);
        if commits.len() == WALK && commits.iter().all(recent) {
            return false;
        }
        for c in commits.iter().filter(|c| recent(c)) {
            let Some(files) = written(&repo, c) else {
                return false;
            };
            if !files.iter().all(|f| is_markdown(f)) {
                return false;
            }
            // an empty commit opens a branch and writes nothing
            found |= !files.is_empty();
        }
    }
    found
}

fn touches_markdown(repo: &Repository, commit: &Commit<'_>) -> bool {
    changed(repo, commit, 0).is_some_and(|files| files.iter().any(|f| is_markdown(f)))
}

fn is_markdown(file: &Path) -> bool {
    file.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("md"))
}

/// The files `commit` itself wrote: those that differ from every parent, so what a merge only brings is left out.
/// `None` when it cannot be read.
fn written(repo: &Repository, commit: &Commit<'_>) -> Option<Vec<PathBuf>> {
    let mut files = changed(repo, commit, 0)?;
    for parent in 1..commit.parent_count() {
        let other = changed(repo, commit, parent)?;
        files.retain(|f| other.contains(f));
    }
    Some(files)
}

/// The files `commit` changes against its parent number `parent`, both names of a renamed one; `None` when it cannot
/// be read.
fn changed(repo: &Repository, commit: &Commit<'_>, parent: usize) -> Option<Vec<PathBuf>> {
    let tree = commit.tree().ok()?;
    let before = match commit.parent_count() {
        0 => None,
        _ => Some(commit.parent(parent).and_then(|p| p.tree()).ok()?),
    };
    let diff = repo
        .diff_tree_to_tree(before.as_ref(), Some(&tree), None)
        .ok()?;
    Some(
        diff.deltas()
            .flat_map(|d| [d.new_file().path(), d.old_file().path()])
            .flatten()
            .map(Path::to_path_buf)
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use git2::{RepositoryInitOptions, Signature, Time};

    use super::*;

    fn scratch() -> PathBuf {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let d =
            std::env::temp_dir().join(format!("sounding-notary-scm-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("mkdir");
        d
    }

    fn init(dir: &Path) -> Repository {
        let mut options = RepositoryInitOptions::new();
        options.initial_head("main");
        let repo = Repository::init_opts(dir, &options).expect("init");
        repo.config()
            .expect("config")
            .set_bool("core.autocrlf", false)
            .expect("autocrlf");
        repo
    }

    /// Commits `file` (when given) on HEAD at second `at`, with `more` as further parents.
    fn commit(repo: &Repository, file: Option<&str>, at: i64, more: &[Oid]) -> Oid {
        let mut index = repo.index().expect("index");
        if let Some(file) = file {
            let path = repo.workdir().expect("workdir").join(file);
            std::fs::write(path, format!("{at}\n")).expect("write");
            index.add_path(Path::new(file)).expect("add");
            index.write().expect("index write");
        }
        let tree = repo
            .find_tree(index.write_tree().expect("tree"))
            .expect("find tree");
        let sig = Signature::new("t", "t@example.invalid", &Time::new(at, 0)).expect("sig");
        let head = repo.head().ok().and_then(|h| h.target());
        let parents: Vec<Commit<'_>> = head
            .iter()
            .chain(more)
            .map(|&id| repo.find_commit(id).expect("parent"))
            .collect();
        let parents: Vec<&Commit<'_>> = parents.iter().collect();
        repo.commit(Some("HEAD"), &sig, &sig, "c", &tree, &parents)
            .expect("commit")
    }

    fn switch_new(repo: &Repository, name: &str, at: Oid) {
        let target = repo.find_commit(at).expect("target");
        repo.branch(name, &target, false).expect("branch");
        repo.set_head(&format!("refs/heads/{name}")).expect("head");
    }

    fn track(repo: &Repository, branch: &str, at: Oid) {
        repo.reference(&format!("refs/remotes/origin/{branch}"), at, true, "t")
            .expect("remote ref");
    }

    fn one(dir: &Path) -> RepoNow {
        let mut rows = repos(&[dir.to_path_buf()], 0);
        assert_eq!(rows.len(), 1, "{rows:?}");
        rows.remove(0)
    }

    /// `main` pushed at second 100, then `feat/x` with a document at 200 and code at 300.
    fn feature(dir: &Path) -> (Repository, Oid) {
        let repo = init(dir);
        let base = commit(&repo, Some("a.rs"), 100, &[]);
        track(&repo, "main", base);
        switch_new(&repo, "feat/x", base);
        commit(&repo, Some("notes.MD"), 200, &[]);
        let tip = commit(&repo, Some("b.rs"), 300, &[]);
        (repo, tip)
    }

    #[test]
    fn a_feature_branch_is_read_whole() {
        let dir = scratch();
        let (repo, _) = feature(&dir);
        repo.remote("origin", "git@github.com:Acme/Tool.git")
            .expect("origin");
        std::fs::write(dir.join(".gitignore"), "skip.txt\n.gitignore\n").expect("ignore");
        std::fs::write(dir.join("skip.txt"), "x").expect("ignored");
        std::fs::write(dir.join("a.rs"), "changed\n").expect("changed");
        std::fs::create_dir(dir.join("new")).expect("dir");
        std::fs::write(dir.join("new").join("one.rs"), "x").expect("untracked");
        std::fs::write(dir.join("new").join("two.rs"), "x").expect("untracked");

        let row = one(&dir);

        assert_eq!(row.name.as_deref(), Some("acme/Tool"));
        assert_eq!(row.branch.as_deref(), Some("feat/x"));
        assert_eq!(row.base, "main");
        assert_eq!((row.ahead, row.unpushed, row.uncommitted), (2, 2, 3));
        assert_eq!((row.last_commit, row.last_doc), (Some(300), Some(200)));
        assert_eq!(row.only_here_since, Some(200), "the oldest commit");
        assert_eq!(row.root.file_name(), dir.file_name());
    }

    #[test]
    fn a_pushed_branch_is_ahead_of_the_base_and_not_unpushed() {
        let dir = scratch();
        let (repo, tip) = feature(&dir);
        track(&repo, "feat/x", tip);

        let row = one(&dir);

        assert_eq!((row.ahead, row.unpushed), (2, 0));
        assert_eq!(row.only_here_since, None);

        std::fs::write(dir.join("new.rs"), "x").expect("untracked");
        let since = one(&dir).only_here_since.expect("the file's own time");
        assert!(since > 300, "{since}");
        let after = repos(std::slice::from_ref(&dir), since + 1);
        assert_eq!((after[0].uncommitted, after[0].only_here_since), (0, None));
        let from = repos(std::slice::from_ref(&dir), since);
        assert_eq!(from[0].uncommitted, 1);
    }

    #[test]
    fn without_a_remote_the_local_base_is_read_and_everything_is_unpushed() {
        let dir = scratch();
        let repo = init(&dir);
        let base = commit(&repo, Some("a.rs"), 100, &[]);
        switch_new(&repo, "feat/x", base);
        commit(&repo, Some("b.rs"), 200, &[]);

        let row = one(&dir);

        assert_eq!(row.name, None);
        assert_eq!((row.ahead, row.unpushed), (1, 2));
        assert_eq!((row.last_commit, row.last_doc), (Some(200), None));
    }

    #[test]
    fn a_base_with_nothing_beyond_it_has_no_last_commit() {
        let dir = scratch();
        let repo = init(&dir);
        let base = commit(&repo, Some("readme.md"), 100, &[]);
        track(&repo, "main", base);
        repo.remote("origin", "https://codeberg.org/acme/tool")
            .expect("origin");

        let row = one(&dir);

        assert_eq!(row.name, None, "not on GitHub");
        assert_eq!((row.ahead, row.unpushed, row.uncommitted), (0, 0, 0));
        assert_eq!((row.last_commit, row.last_doc), (None, None));
    }

    #[test]
    fn documents_brought_by_a_merge_of_the_base_do_not_count() {
        let dir = scratch();
        let repo = init(&dir);
        let base = commit(&repo, Some("a.rs"), 100, &[]);
        switch_new(&repo, "other", base);
        let theirs = commit(&repo, Some("theirs.md"), 200, &[]);
        track(&repo, "main", theirs);
        switch_new(&repo, "feat/x", base);
        commit(&repo, None, 300, &[theirs]);

        let row = one(&dir);

        assert_eq!(
            (row.ahead, row.last_commit, row.last_doc),
            (1, Some(300), None)
        );
    }

    #[test]
    fn only_documents_is_pushed_markdown_and_nothing_else() {
        let dir = scratch();
        let repo = init(&dir);
        let base = commit(&repo, Some("a.rs"), 100, &[]);
        track(&repo, "main", base);
        let docs = |since| only_documents(std::slice::from_ref(&dir), since);
        assert!(!docs(200), "no commit since");
        let doc = commit(&repo, Some("README.md"), 200, &[]);
        assert!(!docs(200), "only here");
        track(&repo, "main", doc);
        assert!(docs(200) && docs(101));
        assert!(!docs(100), "the code of second 100 counts");
        assert!(!docs(201));
        // files are changed now, long after any `since` here
        std::fs::write(dir.join("b.rs"), "x\n").expect("write");
        assert!(!docs(200), "a file without a commit");
        let code = commit(&repo, Some("b.rs"), 300, &[]);
        track(&repo, "main", code);
        assert!(!docs(200), "code");
        // a merge that brings documents and writes code of its own
        let side = {
            let head = repo.find_commit(code).expect("head");
            let sig = Signature::new("t", "t@example.invalid", &Time::new(50, 0)).expect("sig");
            let tree = head.tree().expect("tree");
            repo.commit(None, &sig, &sig, "s", &tree, &[])
                .expect("side")
        };
        let brings = commit(&repo, None, 400, &[side]);
        track(&repo, "main", brings);
        assert!(!docs(400), "nothing written");
        let doc = commit(&repo, Some("README.md"), 401, &[]);
        track(&repo, "main", doc);
        assert!(docs(400), "a merge that writes nothing");
        let evil = commit(&repo, Some("a.rs"), 402, &[side]);
        track(&repo, "main", evil);
        assert!(!docs(400), "a merge that writes code");
        assert!(!only_documents(&[dir.join("absent")], 0));
        drop(repo);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The plan names a repository and the folder of the worktrees, which lies in another repository that ignores it.
    #[test]
    fn code_in_a_worktree_of_the_plan_is_not_documents_only() {
        let dir = scratch();
        let outer = init(&dir);
        std::fs::write(dir.join(".gitignore"), "/app/\n/worktrees/\n").expect("ignore");
        std::fs::create_dir_all(dir.join("worktrees")).expect("mkdir");
        let app = init(&dir.join("app"));
        let base = commit(&app, Some("README.md"), 200, &[]);
        track(&app, "main", base);
        let scope = [dir.join("app"), dir.join("worktrees")];
        assert!(only_documents(&scope, 200));
        // another repository's folder there is another session's
        let other = init(&dir.join("worktrees").join("other"));
        commit(&other, Some("x.rs"), 300, &[]);
        assert!(only_documents(&scope, 200));
        let tree = app
            .worktree("w", &dir.join("worktrees").join("w"), None)
            .expect("worktree");
        let tree = Repository::open_from_worktree(&tree).expect("open");
        assert!(only_documents(&scope, 200));
        commit(&tree, Some("b.rs"), 300, &[]);
        assert!(!only_documents(&scope, 200));
        drop((tree, other, app, outer));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_repository_with_no_commit_still_counts_its_files() {
        let dir = scratch();
        init(&dir);
        std::fs::write(dir.join("a.rs"), "x").expect("write");

        let row = one(&dir);

        assert_eq!(row.branch.as_deref(), Some("main"));
        assert_eq!((row.ahead, row.unpushed, row.uncommitted), (0, 0, 1));
    }

    #[test]
    fn a_walk_counts_up_to_500_commits_and_no_more() {
        let dir = scratch();
        let repo = init(&dir);
        let base = commit(&repo, None, 1, &[]);
        track(&repo, "main", base);
        switch_new(&repo, "feat/x", base);
        for at in 2..=501 {
            commit(&repo, None, at, &[]);
        }
        let row = one(&dir);
        assert_eq!((row.ahead, row.unpushed), (500, 500));

        commit(&repo, None, 502, &[]);
        let row = one(&dir);
        assert_eq!((row.ahead, row.unpushed), (500, 500));
        assert_eq!(row.last_commit, Some(502), "the newest are the ones read");
    }

    #[test]
    fn reading_leaves_the_index_on_disk_as_it_was() {
        let dir = scratch();
        let repo = init(&dir);
        commit(&repo, Some("a.rs"), 100, &[]);
        // same text, new file time: a refreshing status would rewrite the index
        std::thread::sleep(std::time::Duration::from_millis(1100));
        std::fs::write(dir.join("a.rs"), "100\n").expect("touch");
        let before = std::fs::read(repo.path().join("index")).expect("index");

        assert_eq!(one(&dir).uncommitted, 0);

        let after = std::fs::read(repo.path().join("index")).expect("index");
        assert_eq!(before, after);
    }

    #[test]
    fn each_working_folder_gives_one_row_and_the_rest_give_none() {
        let dir = scratch();
        let main = dir.join("main");
        let repo = init(&main);
        commit(&repo, Some("a.rs"), 100, &[]);
        std::fs::create_dir(main.join("sub")).expect("sub");
        let tree = dir.join("tree");
        repo.worktree("tree", &tree, None).expect("worktree");
        let plain = dir.join("plain");
        std::fs::create_dir(&plain).expect("plain");
        let broken = dir.join("broken");
        std::fs::create_dir(&broken).expect("broken");
        std::fs::write(broken.join(".git"), "not a repository\n").expect("broken git");

        let rows = repos(
            &[
                broken,
                main.clone(),
                main.join("sub"),
                plain,
                dir.join("not-yet"),
                tree,
            ],
            0,
        );

        let branches: Vec<_> = rows.iter().map(|r| r.branch.as_deref()).collect();
        assert_eq!(branches, [Some("main"), Some("tree")]);
        assert_eq!(rows.get(1).map(|r| r.base.as_str()), Some("main"));
        assert!(repos(&[], 0).is_empty());
    }
}
