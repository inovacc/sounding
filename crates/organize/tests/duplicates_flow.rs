//! `sounding organize duplicates` on throwaway repositories: a branch the index cannot judge (its commits are not reachable
//! from the copy's HEAD, so the scan did not read them) is compared with git (BUG-95).

use std::fs;
use std::path::{Path, PathBuf};

use git2::{Oid, Repository, Signature, Time};
use index::Index;
use organize::{Branch, Verdict, duplicates};

const ORIGIN: &str = "https://github.com/acme/rpm.git";

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sounding-dup-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("mkdir");
    dir
}

fn sig(secs: i64) -> Signature<'static> {
    Signature::new("t", "t@example.invalid", &Time::new(secs, 0)).expect("sig")
}

/// A commit on HEAD that adds `file`.
fn commit(repo: &Repository, dir: &Path, file: &str, secs: i64) -> Oid {
    fs::write(dir.join(file), file).expect("write");
    let mut idx = repo.index().expect("index");
    idx.add_path(Path::new(file)).expect("add");
    idx.write().expect("write index");
    let tree = repo
        .find_tree(idx.write_tree().expect("tree"))
        .expect("find");
    let parent = repo.head().ok().and_then(|h| h.peel_to_commit().ok());
    let parents: Vec<&git2::Commit<'_>> = parent.iter().collect();
    repo.commit(
        Some("HEAD"),
        &sig(secs),
        &sig(secs),
        "step",
        &tree,
        &parents,
    )
    .expect("commit")
}

/// A commit on `branch` (made when missing) over `parent`, with its tree; neither HEAD nor the working tree moves.
fn commit_on(repo: &Repository, branch: &str, parent: Oid, message: &str, secs: i64) -> Oid {
    let p = repo.find_commit(parent).expect("parent");
    let tree = p.tree().expect("tree");
    repo.commit(
        Some(&format!("refs/heads/{branch}")),
        &sig(secs),
        &sig(secs),
        message,
        &tree,
        &[&p],
    )
    .expect("commit on branch")
}

fn url(p: &Path) -> String {
    format!("file:///{}", p.to_string_lossy().replace('\\', "/"))
}

/// The canonical copy to be: two commits on its default branch. Returns it and its second commit.
fn canonical(dir: &Path) -> (Repository, Oid) {
    fs::create_dir_all(dir).expect("mkdir");
    let r = Repository::init(dir).expect("init");
    r.remote("origin", ORIGIN).expect("remote");
    commit(&r, dir, "c1.txt", 1_000);
    let c2 = commit(&r, dir, "c2.txt", 2_000);
    (r, c2)
}

/// Another copy of the same project: a clone of `canon` as it is now, with the project's origin.
fn clone_copy(canon: &Path, dir: &Path) -> Repository {
    let r = Repository::clone(&url(canon), dir).expect("clone");
    r.remote_set_url("origin", ORIGIN).expect("origin");
    r
}

/// One more commit on the canonical copy's HEAD: it reaches more commits than any clone made before, so R-9 names it.
fn grow(repo: &Repository, dir: &Path) {
    commit(repo, dir, "c3.txt", 3_000);
}

fn scan(idx: &mut Index, dir: &Path) {
    for root in git::discover(dir, 6).expect("discover") {
        let s = git::snapshot(&root, git::ScanLimits::default()).expect("snapshot");
        idx.save_snapshot(&s).expect("save");
    }
}

fn same(root: &str, dir: &Path) -> bool {
    let fold = |s: &str| s.replace('/', "\\").to_lowercase();
    fold(root) == fold(&dir.to_string_lossy())
}

/// What the report says of `copy`, in the one project there is, whose canonical copy must be `canon`.
fn copy_in(report: &organize::Report, canon: &Path, copy: &Path) -> organize::Copy {
    assert_eq!(report.projects.len(), 1, "{:?}", report.projects);
    let project = &report.projects[0];
    assert!(
        same(&project.canonical, canon),
        "the fixture needs {} canonical: {project:?}",
        canon.display()
    );
    project
        .copies
        .iter()
        .find(|c| same(&c.root, copy))
        .cloned()
        .unwrap_or_else(|| panic!("{} is not a copy: {project:?}", copy.display()))
}

fn remove_loose_object(dir: &Path, oid: Oid) {
    let hex = oid.to_string();
    let file = dir
        .join(".git")
        .join("objects")
        .join(&hex[..2])
        .join(&hex[2..]);
    let mut perm = fs::metadata(&file).expect("loose object").permissions();
    #[allow(clippy::permissions_set_readonly_false)]
    perm.set_readonly(false);
    fs::set_permissions(&file, perm).expect("perm");
    fs::remove_file(&file).expect("rm");
}

#[test]
fn a_branch_the_index_did_not_read_with_two_commits_the_canonical_lacks_adds_two() {
    let base = scratch("adds");
    let (canon, copy) = (base.join("a").join("rpm"), base.join("b").join("rpm"));
    let (rc, c2) = canonical(&canon);
    let rb = clone_copy(&canon, &copy);
    grow(&rc, &canon);
    // a branch that is not the copy's HEAD: the scan indexes its name and tip, not its commits
    let x1 = commit_on(&rb, "extra", c2, "x1", 2_100);
    commit_on(&rb, "extra", x1, "x2", 2_200);

    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &base);
    let report = duplicates(&idx).expect("duplicates");
    let c = copy_in(&report, &canon, &copy);
    assert_eq!(c.verdict, Verdict::Adds, "{c:?}");
    assert_eq!(
        c.branches,
        vec![Branch {
            name: "extra".to_owned(),
            own_commits: Some(2),
        }],
        "{c:?}"
    );
    assert!(
        c.reasons
            .iter()
            .any(|r| r.contains("2 commits propios en extra")),
        "{c:?}"
    );
    let _ = fs::remove_dir_all(base);
}

#[test]
fn a_branch_the_index_did_not_read_whose_commits_another_branch_of_the_canonical_holds_is_redundant()
 {
    let base = scratch("redundant");
    let (canon, copy) = (base.join("a").join("rpm"), base.join("b").join("rpm"));
    let (rc, c2) = canonical(&canon);
    // the canonical copy holds y1 under `otra`, which is not its HEAD and whose tip is y2
    let y1 = commit_on(&rc, "otra", c2, "y1", 2_100);
    commit_on(&rc, "otra", y1, "y2", 2_200);
    let rb = clone_copy(&canon, &copy);
    grow(&rc, &canon);
    // the copy names y1 `lado`; it is not the copy's HEAD either
    let at = rb.find_commit(y1).expect("y1 came with the clone");
    rb.branch("lado", &at, false).expect("branch");

    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &base);
    let report = duplicates(&idx).expect("duplicates");
    let c = copy_in(&report, &canon, &copy);
    assert_eq!(c.verdict, Verdict::Redundant, "{c:?}");
    assert!(
        !c.reasons.iter().any(|r| r.contains("no se pudo comparar")),
        "{c:?}"
    );
    let _ = fs::remove_dir_all(base);
}

/// Three copies of one project under `base`, scanned into a new index: `a/rpm`, which reaches one commit more than
/// the two clones and so is the canonical copy (R-9), `b/rpm` and `c/rpm`.
fn three_copies(base: &Path) -> (Index, [PathBuf; 3]) {
    let roots = ["a", "b", "c"].map(|folder| base.join(folder).join("rpm"));
    let (rc, _) = canonical(&roots[0]);
    drop(clone_copy(&roots[0], &roots[1]));
    drop(clone_copy(&roots[0], &roots[2]));
    grow(&rc, &roots[0]);
    drop(rc);
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, base);
    (idx, roots)
}

#[test]
fn a_copy_whose_folder_is_gone_is_never_the_canonical_one() {
    let base = scratch("gone-canonical");
    let (idx, [a, b, c]) = three_copies(&base);
    let before = duplicates(&idx).expect("duplicates");
    assert_eq!(before.projects.len(), 1, "{:?}", before.projects);
    assert!(
        same(&before.projects[0].canonical, &a),
        "the fixture needs a/rpm canonical while it exists: {:?}",
        before.projects[0]
    );

    // the folder leaves; its rows stay in the index, and `base` above it is still there
    fs::rename(base.join("a"), base.join("moved-away")).expect("rename");

    let report = duplicates(&idx).expect("duplicates");
    assert_eq!(report.projects.len(), 1, "{:?}", report.projects);
    let project = &report.projects[0];
    assert!(
        same(&project.canonical, &b) || same(&project.canonical, &c),
        "the canonical copy is one that exists: {project:?}"
    );
    assert!(
        !project.copies.iter().any(|copy| same(&copy.root, &a)),
        "the gone folder is not a copy either: {project:?}"
    );
    assert_eq!(project.copies.len(), 1, "{project:?}");
    let _ = fs::remove_dir_all(base);
}

#[test]
fn the_report_counts_the_rows_of_gone_folders() {
    let base = scratch("gone-count");
    let (idx, _) = three_copies(&base);
    assert_eq!(duplicates(&idx).expect("duplicates").gone_rows, 0);

    fs::rename(base.join("a"), base.join("moved-away")).expect("rename");
    assert_eq!(duplicates(&idx).expect("duplicates").gone_rows, 1);

    // a folder none of whose ancestors exists (a drive that is not there) is not gone, so it is not counted
    assert!(!organize::folder_is_gone(Path::new(
        "sounding-no-such-root-7f3a/x/rpm"
    )));
    assert!(organize::folder_is_gone(&base.join("a").join("rpm")));
    assert!(!organize::folder_is_gone(&base.join("b").join("rpm")));
    let _ = fs::remove_dir_all(base);
}

#[test]
fn a_branch_git_cannot_read_is_unknown_and_the_reason_carries_gits_error() {
    let base = scratch("unreadable");
    let (canon, copy) = (base.join("a").join("rpm"), base.join("b").join("rpm"));
    let (rc, c2) = canonical(&canon);
    let rb = clone_copy(&canon, &copy);
    grow(&rc, &canon);
    let r1 = commit_on(&rb, "rota", c2, "r1", 2_100);
    drop(rb);

    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &base);
    // after the scan, the commit of `rota` is lost from the copy: git cannot walk the branch
    remove_loose_object(&copy, r1);

    let report = duplicates(&idx).expect("duplicates");
    let c = copy_in(&report, &canon, &copy);
    assert_eq!(c.verdict, Verdict::Unknown, "{c:?}");
    assert!(
        !c.reasons
            .iter()
            .any(|r| r.contains("historia truncada o sin indexar")),
        "the reason is git's, not the index's: {c:?}"
    );
    // ASSUMED: git's error for a missing object names it (libgit2: «object not found - no match for id (<oid>)»;
    // git: «bad object <oid>»), and the reason names the branch
    assert!(
        c.reasons
            .iter()
            .any(|r| r.contains("rota") && r.contains(&r1.to_string())),
        "the branch and git's error: {c:?}"
    );
    let _ = fs::remove_dir_all(base);
}
