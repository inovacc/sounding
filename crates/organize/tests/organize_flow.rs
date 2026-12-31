//! Slices 2 and 3 on throwaway repositories: the plan, and what apply writes and never writes.

use std::fs;
use std::path::{Path, PathBuf};

use git2::{Repository, Signature, Time};
use index::Index;
use organize::{Action, ControlFlow, Event, ProjectStatus, apply, plan};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sounding-org-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("mkdir");
    dir
}

fn commit(repo: &Repository, dir: &Path, file: &str, text: &str, secs: i64) -> git2::Oid {
    fs::write(dir.join(file), text).expect("write");
    let mut idx = repo.index().expect("index");
    idx.add_path(Path::new(file)).expect("add");
    idx.write().expect("write index");
    let tree = repo
        .find_tree(idx.write_tree().expect("tree"))
        .expect("find");
    let sig = Signature::new("t", "t@example.invalid", &Time::new(secs, 0)).expect("sig");
    let parent = repo.head().ok().and_then(|h| h.peel_to_commit().ok());
    let parents: Vec<&git2::Commit<'_>> = parent.iter().collect();
    repo.commit(Some("HEAD"), &sig, &sig, "step", &tree, &parents)
        .expect("commit")
}

/// Indexes every repository under `dir` the way `sounding scan` does.
fn scan(idx: &mut Index, dir: &Path) {
    for root in git::discover(dir, 6).expect("discover") {
        match git::snapshot(&root, git::ScanLimits::default()) {
            Ok(s) => {
                idx.save_snapshot(&s).expect("save");
            }
            Err(_) => idx
                .record_unreadable(&root.to_string_lossy(), &git::diagnose(&root))
                .expect("record"),
        }
    }
}

fn no_events(_: &Event<'_>) -> ControlFlow<()> {
    ControlFlow::Continue(())
}

fn branches(repo: &Repository) -> Vec<String> {
    let mut v: Vec<String> = repo
        .branches(Some(git2::BranchType::Local))
        .expect("branches")
        .flatten()
        .filter_map(|(b, _)| b.name().ok().flatten().map(str::to_owned))
        .collect();
    v.sort();
    v
}

/// Two copies of one origin: `a` is the longer history (canonical), `b-copy` has a commit of its own on a branch.
fn two_copies(src: &Path) -> (PathBuf, PathBuf) {
    let (a, b) = (src.join("a"), src.join("b-copy"));
    for d in [&a, &b] {
        fs::create_dir_all(d).expect("mkdir");
        let r = Repository::init(d).expect("init");
        r.remote("origin", "https://github.com/Acme/Widget.git")
            .expect("remote");
        commit(&r, d, "base.txt", "1\n", 1_000);
    }
    let ra = Repository::open(&a).expect("open");
    commit(&ra, &a, "a1.txt", "x\n", 2_000);
    commit(&ra, &a, "a2.txt", "x\n", 3_000);
    let rb = Repository::open(&b).expect("open");
    let head = rb.head().expect("head").peel_to_commit().expect("c");
    rb.branch("feature", &head, false).expect("branch");
    rb.set_head("refs/heads/feature").expect("set");
    commit(&rb, &b, "own.txt", "mine\n", 2_500);
    (a, b)
}

fn tree_bytes(dir: &Path, out: &mut Vec<(String, Vec<u8>)>) {
    for e in fs::read_dir(dir).expect("dir").flatten() {
        let p = e.path();
        if p.is_dir() {
            tree_bytes(&p, out);
        } else {
            out.push((
                p.to_string_lossy().into_owned(),
                fs::read(&p).expect("read"),
            ));
        }
    }
}

fn dot_git_snapshot(root: &Path) -> Vec<(String, Vec<u8>)> {
    let mut v = Vec::new();
    tree_bytes(&root.join(".git"), &mut v);
    v.sort();
    v
}

#[test]
fn a_split_plan_puts_each_item_in_one_part_and_each_part_records_its_run() {
    let src = scratch("runs-src");
    let dest = scratch("runs-dest");
    two_copies(&src);
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    let p = plan(&idx, &dest).expect("plan");
    let parts = organize::split(&p, 3);
    assert_eq!(parts.len(), 3);
    assert_eq!(
        parts.iter().map(|x| x.items.len()).sum::<usize>(),
        p.items.len()
    );
    let mut upper = p.items[0].clone();
    upper.target = upper.target.map(|t| t.to_uppercase().replace('\\', "/"));
    assert_eq!(
        organize::shard_of(&upper, 3),
        organize::shard_of(&p.items[0], 3)
    );

    for (i, part) in parts.iter().enumerate() {
        organize::apply_part(&idx, part, None, &format!("{}/3", i + 1), &mut no_events)
            .expect("apply");
    }
    let runs = idx.runs("", 10).expect("runs");
    assert_eq!(runs.len(), 3, "{runs:#?}");
    assert!(
        runs.iter()
            .all(|r| r.finished_at.is_some() && r.done == r.total && r.failed == 0),
        "{runs:#?}"
    );
    assert_eq!(runs.iter().map(|r| r.total).sum::<i64>(), 1, "{runs:#?}");
}

#[test]
fn a_normal_repository_with_a_differing_copy_gives_a_branch_and_leaves_the_sources_untouched() {
    let src = scratch("normal-src");
    let dest = scratch("normal-dest");
    let (a, b) = two_copies(&src);
    fs::write(b.join("dirty.txt"), "uncommitted\n").expect("write");
    let before = (dot_git_snapshot(&a), dot_git_snapshot(&b));
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);

    let p = plan(&idx, &dest).expect("plan");
    assert_eq!(p.items.len(), 1, "{p:#?}");
    let item = &p.items[0];
    assert_eq!(item.action, Action::Create);
    assert!(
        item.target
            .as_deref()
            .is_some_and(|t| t.to_lowercase().contains("acme")),
        "{item:?}"
    );
    let names: Vec<&str> = item.branches.iter().map(|x| x.name.as_str()).collect();
    assert!(
        names
            .iter()
            .any(|n| n.starts_with("copia/") && n.ends_with("/feature")),
        "{names:?}"
    );
    assert!(names.iter().any(|n| n.ends_with("/wip")), "{names:?}");

    let out = apply(&idx, &p, None, &mut no_events).expect("apply");
    assert_eq!(out.projects[0].status, ProjectStatus::Done, "{out:#?}");
    let target = PathBuf::from(item.target.as_deref().expect("target"));
    let repo = Repository::open(&target).expect("open target");
    let got = branches(&repo);
    assert!(got.iter().any(|n| n == "master" || n == "main"), "{got:?}");
    let feature = got
        .iter()
        .find(|n| n.ends_with("/feature"))
        .expect("feature branch");
    let wip = got
        .iter()
        .find(|n| n.ends_with("/wip"))
        .expect("wip branch");
    let fc = repo
        .find_branch(feature, git2::BranchType::Local)
        .expect("b")
        .get()
        .peel_to_commit()
        .expect("c");
    assert_eq!(fc.summary(), Some("step"));
    let wc = repo
        .find_branch(wip, git2::BranchType::Local)
        .expect("b")
        .get()
        .peel_to_commit()
        .expect("c");
    assert!(wc.tree().expect("t").get_name("dirty.txt").is_some());
    assert_eq!(wc.parent_id(0).expect("parent"), fc.id());
    assert_eq!(
        repo.find_remote("origin").expect("origin").url(),
        Some("https://github.com/Acme/Widget.git")
    );
    assert!(
        target.join("a2.txt").is_file(),
        "the canonical's HEAD is checked out"
    );
    // The sources are byte-identical afterwards.
    assert_eq!(before, (dot_git_snapshot(&a), dot_git_snapshot(&b)));
}

#[test]
fn a_clone_inside_a_repository_that_does_not_track_it_is_a_project_and_a_tracked_one_stays_nested()
{
    // B:\platform is a repository holding <org>\<repo> clones it does not track (2026-11-14: a scan of B:\ read none
    // of them, and once B:\platform was indexed every one was set aside as nested)
    let src = scratch("platform-src");
    let dest = scratch("platform-dest");
    let home = src.join("platform");
    fs::create_dir_all(&home).expect("mkdir");
    let parent = Repository::init(&home).expect("init");
    fs::write(home.join("README.md"), "home\n").expect("write");
    // a vendored copy the parent tracks: its files are in the parent's index
    let vendored = home.join("vendor").join("lib");
    fs::create_dir_all(&vendored).expect("mkdir");
    let v = Repository::init(&vendored).expect("init");
    commit(&v, &vendored, "v.txt", "v\n", 1_000);
    let mut index = parent.index().expect("index");
    index.add_path(Path::new("README.md")).expect("add readme");
    index
        .add_path(Path::new("vendor/lib/v.txt"))
        .expect("add vendored");
    index.write().expect("write index");
    drop(index);
    commit(&parent, &home, "README.md", "home\n", 2_000);
    // a clone the parent does not track
    let clone = home.join("acme").join("tool");
    fs::create_dir_all(&clone).expect("mkdir");
    let c = Repository::init(&clone).expect("init");
    commit(&c, &clone, "t.txt", "t\n", 3_000);
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    let p = plan(&idx, &dest).expect("plan");
    assert!(
        p.items.iter().any(|i| i.source.ends_with("tool")),
        "the untracked clone is a project: {:#?}",
        p.items
    );
    assert!(
        p.nested.iter().any(|n| n.root.ends_with("lib")),
        "the tracked copy stays nested: {:#?}",
        p.nested
    );
    assert!(!p.items.iter().any(|i| i.source.ends_with("lib")));
}

#[test]
fn a_submodule_left_without_objects_is_imported_as_code_and_its_git_file_stays_out() {
    // .scripts/80-D: docsy, kompute, swagger-ui… failed with "<source>\.git: Access is denied" (the `.git` file was
    // copied over the target's `.git` folder); a folder whose only file is `.git` counted as code
    let src = scratch("gitfile-src");
    let dest = scratch("gitfile-dest");
    let modules = src.join("parent").join(".git").join("modules");
    for name in ["theme", "bare"] {
        let gitdir = modules.join(name);
        fs::create_dir_all(gitdir.join("objects")).expect("mkdir");
        fs::create_dir_all(gitdir.join("refs").join("heads")).expect("mkdir");
        fs::write(gitdir.join("HEAD"), "ref: refs/heads/main\n").expect("HEAD");
        fs::write(gitdir.join("config"), "[core]\n\tbare = false\n").expect("config");
    }
    let theme = src.join("parent").join("theme");
    fs::create_dir_all(theme.join("layouts")).expect("mkdir");
    fs::write(theme.join(".git"), "gitdir: ../.git/modules/theme\n").expect("gitfile");
    fs::write(theme.join("layouts").join("a.html"), "<p>a</p>\n").expect("write");
    let only_link = src.join("parent").join("bare");
    fs::create_dir_all(&only_link).expect("mkdir");
    fs::write(only_link.join(".git"), "gitdir: ../.git/modules/bare\n").expect("gitfile");
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &theme);
    scan(&mut idx, &only_link);
    let p = plan(&idx, &dest).expect("plan");
    let theme_item = p
        .items
        .iter()
        .find(|i| i.source.ends_with("theme"))
        .expect("theme");
    assert_eq!(theme_item.action, Action::Create, "{theme_item:?}");
    let link_item = p
        .items
        .iter()
        .find(|i| i.source.ends_with("bare"))
        .expect("bare");
    assert_ne!(
        link_item.action,
        Action::Create,
        "a .git file alone is not code: {link_item:?}"
    );
    let out = apply(&idx, &p, None, &mut no_events).expect("apply");
    assert!(
        out.projects
            .iter()
            .all(|r| r.status != ProjectStatus::Failed),
        "{out:#?}"
    );
    let target = PathBuf::from(theme_item.target.as_deref().expect("target"));
    assert!(target.join("layouts").join("a.html").is_file());
    assert!(
        target.join(".git").is_dir(),
        "the target keeps its own .git folder"
    );
}

#[test]
fn code_without_history_becomes_a_repository_with_one_initial_commit() {
    let src = scratch("nohist-src");
    let dest = scratch("nohist-dest");
    let code = src.join("loose-code");
    fs::create_dir_all(code.join(".git")).expect("mkdir");
    fs::create_dir_all(code.join("sub")).expect("mkdir");
    fs::create_dir_all(code.join("node_modules").join("dep")).expect("mkdir");
    fs::write(code.join("main.c"), "int main(){}\n").expect("write");
    fs::write(code.join("sub").join("x.h"), "h\n").expect("write");
    fs::write(code.join("node_modules").join("dep").join("i.js"), "j\n").expect("write");
    let nothing = src.join("nothing");
    fs::create_dir_all(nothing.join(".git")).expect("mkdir");
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);

    let p = plan(&idx, &dest).expect("plan");
    let item = p
        .items
        .iter()
        .find(|i| i.source.ends_with("loose-code"))
        .expect("item");
    assert_eq!(item.action, Action::Create);
    assert_eq!(item.class, organize::Class::NoHistory);
    assert!(
        item.target
            .as_deref()
            .is_some_and(|t| t.contains("sin-origen")),
        "{item:?}"
    );
    // the person's own account, kept in their index, names that folder instead
    idx.set_setting(index::SETTING_OWNER_WITHOUT_ORIGIN, "someone")
        .expect("setting");
    let mine = plan(&idx, &dest).expect("plan");
    assert!(
        mine.items
            .iter()
            .find(|i| i.source.ends_with("loose-code"))
            .and_then(|i| i.target.as_deref())
            .is_some_and(|t| t.contains("someone") && !t.contains("sin-origen")),
        "{:?}",
        mine.items.iter().find(|i| i.source.ends_with("loose-code"))
    );
    idx.set_setting(index::SETTING_OWNER_WITHOUT_ORIGIN, "")
        .expect("setting");
    let empty = p
        .items
        .iter()
        .find(|i| i.source.ends_with("nothing"))
        .expect("nothing");
    assert_eq!(
        (empty.action, empty.class),
        (Action::Skip, organize::Class::Nothing)
    );

    let out = apply(&idx, &p, None, &mut no_events).expect("apply");
    assert!(
        out.projects.iter().any(|r| r.status == ProjectStatus::Done),
        "{out:#?}"
    );
    let target = item.target.as_deref().expect("t");
    let repo = Repository::open(target).expect("open");
    let head = repo.head().expect("head").peel_to_commit().expect("commit");
    assert_eq!(head.parent_count(), 0);
    let tree = head.tree().expect("tree");
    assert!(tree.get_path(Path::new("main.c")).is_ok());
    assert!(tree.get_path(Path::new("sub/x.h")).is_ok());
    assert!(
        tree.get_path(Path::new("node_modules")).is_err(),
        "the skip table applies"
    );
    assert!(Path::new(target).join("main.c").is_file());
}

#[test]
fn an_existing_destination_gets_only_the_missing_refs_and_nothing_is_overwritten() {
    let src = scratch("exist-src");
    let dest = scratch("exist-dest");
    two_copies(&src);
    // The destination was made earlier, one commit behind, with a file of its own.
    let target = dest.join("Acme").join("Widget");
    fs::create_dir_all(&target).expect("mkdir");
    let old = Repository::init(&target).expect("init");
    commit(&old, &target, "base.txt", "1\n", 1_000);
    commit(&old, &target, "keep.txt", "precious\n", 1_500);
    let old_head = old.head().expect("h").target().expect("t");
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);

    let p = plan(&idx, &dest).expect("plan");
    let item = &p.items[0];
    assert_eq!(item.action, Action::AddBranches, "{item:#?}");
    let out = apply(&idx, &p, None, &mut no_events).expect("apply");
    assert_eq!(out.projects[0].status, ProjectStatus::Done, "{out:#?}");
    let after = Repository::open(&target).expect("open");
    assert_eq!(
        after.head().expect("h").target().expect("t"),
        old_head,
        "HEAD untouched"
    );
    assert_eq!(
        fs::read_to_string(target.join("keep.txt")).expect("read"),
        "precious\n"
    );
    assert!(
        branches(&after).iter().any(|n| n.ends_with("/feature")),
        "{:?}",
        branches(&after)
    );
    // A second plan finds nothing left to add.
    let again = plan(&idx, &dest).expect("plan");
    assert_eq!(
        again.items[0].action,
        Action::Present,
        "{:#?}",
        again.items[0]
    );
}

#[test]
fn an_unreadable_existing_destination_is_a_conflict_and_nothing_is_written() {
    let src = scratch("bad-src");
    let dest = scratch("bad-dest");
    two_copies(&src);
    let target = dest.join("Acme").join("Widget");
    fs::create_dir_all(target.join(".git")).expect("mkdir");
    fs::write(target.join(".git").join("HEAD"), "garbage").expect("write");
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    let p = plan(&idx, &dest).expect("plan");
    assert_eq!(p.items[0].action, Action::Conflict, "{:#?}", p.items[0]);
    let out = apply(&idx, &p, None, &mut no_events).expect("apply");
    assert_eq!(out.projects[0].status, ProjectStatus::Skipped);
    assert_eq!(
        fs::read_to_string(target.join(".git").join("HEAD")).expect("read"),
        "garbage"
    );
}

#[test]
fn an_interrupted_apply_resumes_and_skips_what_is_done() {
    let src = scratch("resume-src");
    let dest = scratch("resume-dest");
    two_copies(&src);
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    let p = plan(&idx, &dest).expect("plan");

    let mut seen = 0;
    let first = apply(&idx, &p, None, &mut |_| {
        seen += 1;
        if seen > 2 {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    })
    .expect("apply");
    assert!(first.cancelled, "{first:#?}");
    assert_eq!(first.projects[0].status, ProjectStatus::Cancelled);
    let done_before = idx
        .journal(&p.dest, None)
        .expect("journal")
        .iter()
        .filter(|r| r.status == "done")
        .count();
    assert!(done_before >= 1);

    let mut skipped = Vec::new();
    let second = apply(&idx, &p, None, &mut |e| {
        if let Event::Step {
            step,
            skipped: true,
            ..
        } = e
        {
            skipped.push((*step).to_owned());
        }
        ControlFlow::Continue(())
    })
    .expect("apply");
    assert!(!second.cancelled);
    assert_eq!(
        second.projects[0].status,
        ProjectStatus::Done,
        "{second:#?}"
    );
    assert!(!skipped.is_empty(), "the steps done before are skipped");
    let repo = Repository::open(p.items[0].target.as_deref().expect("t")).expect("open");
    assert!(branches(&repo).iter().any(|n| n.ends_with("/feature")));
    assert!(
        idx.journal(&p.dest, None)
            .expect("journal")
            .iter()
            .all(|r| r.status == "done")
    );
}

#[test]
fn a_new_plan_after_an_interrupted_apply_resumes_the_half_made_target_instead_of_calling_it_existing()
 {
    let src = scratch("replan-src");
    let dest = scratch("replan-dest");
    two_copies(&src);
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    let p = plan(&idx, &dest).expect("plan");
    let mut seen = 0;
    let first = apply(&idx, &p, None, &mut |_| {
        seen += 1;
        if seen > 3 {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    })
    .expect("apply");
    assert!(first.cancelled);

    let again = plan(&idx, &dest).expect("plan");
    assert_eq!(
        again.items[0].action,
        Action::Create,
        "{:#?}",
        again.items[0]
    );
    let out = apply(&idx, &again, None, &mut no_events).expect("apply");
    assert_eq!(out.projects[0].status, ProjectStatus::Done, "{out:#?}");
    assert!(out.projects[0].steps_skipped >= 1, "{out:#?}");
    let repo = Repository::open(again.items[0].target.as_deref().expect("t")).expect("open");
    assert!(branches(&repo).iter().any(|n| n.ends_with("/feature")));
    // Finished: the next plan calls it what it is.
    let last = plan(&idx, &dest).expect("plan");
    assert_eq!(
        last.items[0].action,
        Action::Present,
        "{:#?}",
        last.items[0]
    );
}

// ---- recovery of `.git` folders that hold only objects ----

#[derive(Clone, Copy, PartialEq)]
enum Storage {
    Loose,
    Packed,
}

/// Keeps only `objects/` of `repo`'s `.git`; with `Storage::Packed` the objects are first written as one pack and
/// the loose copies removed. The working tree is removed too: nothing but objects is left, as in the real cases.
fn strip_to_objects(repo: &Repository, dir: &Path, storage: Storage) {
    let git = dir.join(".git");
    if storage == Storage::Packed {
        let pack_dir = git.join("objects").join("pack");
        fs::create_dir_all(&pack_dir).expect("pack dir");
        let mut pb = repo.packbuilder().expect("packbuilder");
        let mut walk = repo.revwalk().expect("walk");
        for r in repo.references().expect("refs").flatten() {
            if let Some(oid) = r.target() {
                walk.push(oid).expect("push");
            }
        }
        pb.insert_walk(&mut walk).expect("insert");
        pb.write(&pack_dir, 0).expect("write pack");
        for e in fs::read_dir(git.join("objects"))
            .expect("objects")
            .flatten()
        {
            let n = e.file_name().to_string_lossy().into_owned();
            if n.len() == 2 {
                make_writable_rm_dir(&e.path());
            }
        }
    }
    for e in fs::read_dir(&git).expect(".git").flatten() {
        if e.file_name() != "objects" {
            remove_any(&e.path());
        }
    }
    for e in fs::read_dir(dir).expect("dir").flatten() {
        if e.file_name() != ".git" {
            remove_any(&e.path());
        }
    }
}

fn remove_any(p: &Path) {
    if p.is_dir() {
        make_writable_rm_dir(p);
    } else {
        let mut perm = fs::metadata(p).expect("meta").permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        perm.set_readonly(false);
        fs::set_permissions(p, perm).expect("perm");
        fs::remove_file(p).expect("rm");
    }
}

fn make_writable_rm_dir(dir: &Path) {
    for e in fs::read_dir(dir).expect("dir").flatten() {
        remove_any(&e.path());
    }
    fs::remove_dir(dir).expect("rmdir");
}

fn remove_object(dir: &Path, oid: git2::Oid) {
    let hex = oid.to_string();
    remove_any(
        &dir.join(".git")
            .join("objects")
            .join(&hex[..2])
            .join(&hex[2..]),
    );
}

/// c1 <- c2 <- c3 on the default branch, and `side` (one commit) on c1. Returns [c1, c2, c3, side].
fn chain(dir: &Path) -> (Repository, Vec<git2::Oid>) {
    fs::create_dir_all(dir).expect("mkdir");
    let r = Repository::init(dir).expect("init");
    let c1 = commit(&r, dir, "a.txt", "1\n", 1_000);
    let c2 = commit(&r, dir, "b.txt", "2\n", 2_000);
    let c3 = commit(&r, dir, "c.txt", "3\n", 3_000);
    let sig = Signature::new("t", "t@example.invalid", &Time::new(2_500, 0)).expect("sig");
    let mut idx = git2::Index::new().expect("idx");
    let blob = r.blob(b"side\n").expect("blob");
    idx.add(&git2::IndexEntry {
        ctime: git2::IndexTime::new(0, 0),
        mtime: git2::IndexTime::new(0, 0),
        dev: 0,
        ino: 0,
        mode: 0o100_644,
        uid: 0,
        gid: 0,
        file_size: 5,
        id: blob,
        flags: 8,
        flags_extended: 0,
        path: b"side.txt".to_vec(),
    })
    .expect("add");
    let tree = idx.write_tree_to(&r).expect("tree");
    let side = r
        .commit(
            None,
            &sig,
            &sig,
            "side",
            &r.find_tree(tree).expect("t"),
            &[&r.find_commit(c1).expect("c1")],
        )
        .expect("side");
    r.reference("refs/heads/side", side, true, "t")
        .expect("ref");
    (r, vec![c1, c2, c3, side])
}

fn recovered_name(oid: git2::Oid) -> String {
    format!("recuperado/{}", &oid.to_string()[..12])
}

/// Every commit reachable from a branch of `repo`, with every tree entry readable: the connectivity `git fsck`
/// checks from a ref.
fn connected(repo: &Repository) -> usize {
    let mut walk = repo.revwalk().expect("walk");
    for b in repo
        .branches(Some(git2::BranchType::Local))
        .expect("b")
        .flatten()
    {
        walk.push(b.0.get().target().expect("t")).expect("push");
    }
    let mut n = 0;
    for oid in walk {
        let c = repo.find_commit(oid.expect("oid")).expect("commit");
        c.tree()
            .expect("tree")
            .walk(git2::TreeWalkMode::PreOrder, |_, e| {
                repo.find_object(e.id(), None).expect("entry object");
                0
            })
            .expect("walk tree");
        n += 1;
    }
    n
}

fn recover_case(name: &str, storage: Storage) {
    let src = scratch(&format!("{name}-src"));
    let dest = scratch(&format!("{name}-dest"));
    let dir = src.join(name);
    let (repo, c) = chain(&dir);
    // Both tips have complete history: main is c3, `side` is the commit on c1.
    strip_to_objects(&repo, &dir, storage);
    drop(repo);
    let before = dot_git_snapshot(&dir);
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);

    let p = plan(&idx, &dest).expect("plan");
    assert_eq!(p.items.len(), 1, "{p:#?}");
    let item = &p.items[0];
    assert_eq!(item.action, Action::Recoverable, "{item:#?}");
    assert_eq!(item.class, organize::Class::Recoverable);
    let target = item.target.clone().expect("target");
    assert!(
        target.ends_with(&format!("sin-origen\\{name}"))
            || target.ends_with(&format!("sin-origen/{name}")),
        "{target}"
    );
    let mut names: Vec<_> = item.branches.iter().map(|b| b.name.clone()).collect();
    names.sort();
    let mut want = vec![recovered_name(c[2]), recovered_name(c[3])];
    want.sort();
    assert_eq!(names, want, "{item:#?}");
    assert!(item.notes.is_empty(), "{:?}", item.notes);
    // HEAD follows the newest complete tip: c3 (3 000) over side (2 500).
    assert_eq!(
        item.head_ref.as_deref(),
        Some(format!("refs/heads/{}", recovered_name(c[2])).as_str())
    );

    let out = apply(&idx, &p, None, &mut no_events).expect("apply");
    assert_eq!(out.projects[0].status, ProjectStatus::Done, "{out:#?}");
    let t = Repository::open(&target).expect("open target");
    let mut got = branches(&t);
    got.sort();
    assert_eq!(got, want);
    assert_eq!(
        t.head().expect("head").shorthand(),
        Some(recovered_name(c[2]).as_str())
    );
    assert_eq!(connected(&t), 4, "c1, c2, c3 and side are all reachable");
    assert!(
        Path::new(&target).join("c.txt").is_file(),
        "HEAD is checked out"
    );
    for oid in &c {
        assert!(t.find_commit(*oid).is_ok(), "{oid}");
    }
    assert_eq!(before, dot_git_snapshot(&dir), "the source is untouched");

    // Finished: the next plan says so and apply does nothing.
    let again = plan(&idx, &dest).expect("plan");
    assert_eq!(
        again.items[0].action,
        Action::Present,
        "{:#?}",
        again.items[0]
    );
    let out = apply(&idx, &again, None, &mut no_events).expect("apply");
    assert_eq!(out.projects[0].status, ProjectStatus::Skipped, "{out:#?}");
}

#[test]
fn a_folder_with_only_loose_objects_is_recovered_as_branches_and_the_source_is_untouched() {
    recover_case("rec-loose", Storage::Loose);
}

#[test]
fn a_folder_with_only_a_pack_is_recovered_as_branches() {
    recover_case("rec-packed", Storage::Packed);
}

#[test]
fn a_tip_with_a_missing_parent_gets_no_branch_a_note_and_its_objects_are_kept() {
    let src = scratch("rec-gap-src");
    let dest = scratch("rec-gap-dest");
    let dir = src.join("rec-gap");
    let (repo, c) = chain(&dir);
    drop(repo);
    remove_object(&dir, c[1]); // c2 is gone: c3 loses its history, `side` keeps its own
    let repo = Repository::open(&dir).expect("open");
    strip_to_objects(&repo, &dir, Storage::Loose);
    drop(repo);
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);

    let p = plan(&idx, &dest).expect("plan");
    let item = &p.items[0];
    assert_eq!(item.action, Action::Recoverable, "{item:#?}");
    let names: Vec<_> = item.branches.iter().map(|b| b.name.clone()).collect();
    assert_eq!(names, vec![recovered_name(c[3])], "{item:#?}");
    assert!(
        item.notes
            .iter()
            .any(|n| n.contains("historia incompleta") && n.contains(&c[1].to_string())),
        "{:?}",
        item.notes
    );
    let out = apply(&idx, &p, None, &mut no_events).expect("apply");
    assert_eq!(out.projects[0].status, ProjectStatus::Done, "{out:#?}");
    let t = Repository::open(item.target.as_deref().expect("t")).expect("open");
    assert_eq!(branches(&t), vec![recovered_name(c[3])]);
    assert_eq!(connected(&t), 2, "c1 and side");
    assert!(
        t.find_commit(c[2]).is_ok(),
        "the commit of the incomplete tip is kept as an object"
    );
}

#[test]
fn objects_without_any_commit_stay_unapplyable_with_a_reason() {
    let src = scratch("rec-nocommit-src");
    let dest = scratch("rec-nocommit-dest");
    let dir = src.join("rec-nocommit");
    fs::create_dir_all(&dir).expect("mkdir");
    let repo = Repository::init(&dir).expect("init");
    repo.blob(b"only a blob\n").expect("blob");
    strip_to_objects(&repo, &dir, Storage::Loose);
    drop(repo);
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    let p = plan(&idx, &dest).expect("plan");
    let item = &p.items[0];
    assert_eq!(item.action, Action::Recoverable, "{item:#?}");
    assert!(
        item.target.is_none() && item.reason.contains("ningún commit"),
        "{item:#?}"
    );
    let out = apply(&idx, &p, None, &mut no_events).expect("apply");
    assert_eq!(out.projects[0].status, ProjectStatus::Skipped, "{out:#?}");
    assert!(!dest.join("sin-origen").exists());
}

#[test]
fn a_different_repository_at_the_target_is_never_overwritten() {
    let src = scratch("rec-clash-src");
    let dest = scratch("rec-clash-dest");
    let dir = src.join("rec-clash");
    let (repo, _) = chain(&dir);
    strip_to_objects(&repo, &dir, Storage::Loose);
    drop(repo);
    let other = dest.join("sin-origen").join("rec-clash");
    fs::create_dir_all(&other).expect("mkdir");
    let o = Repository::init(&other).expect("init");
    commit(&o, &other, "mine.txt", "mine\n", 9_000);
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    let p = plan(&idx, &dest).expect("plan");
    let target = p.items[0].target.clone().expect("t");
    assert!(target.ends_with("rec-clash-2"), "{target}");
    apply(&idx, &p, None, &mut no_events).expect("apply");
    assert_eq!(
        fs::read_to_string(other.join("mine.txt")).expect("read"),
        "mine\n"
    );
    assert!(Repository::open(&target).is_ok());
}

// ---- a destination whose refs are reftable (libgit2 cannot open it; the `github` crate does) ----

fn git_out(dir: &Path, args: &[&str]) -> (String, bool) {
    let o = std::process::Command::new("git")
        .arg("-c")
        .arg("safe.directory=*")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .expect("git");
    (
        String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr),
        o.status.success(),
    )
}

/// A destination one commit behind the canonical copy, converted to reftable by git itself. `None` when this git
/// cannot make a reftable repository.
fn reftable_target(dest: &Path) -> Option<PathBuf> {
    let target = dest.join("Acme").join("Widget");
    fs::create_dir_all(&target).expect("mkdir");
    let old = Repository::init(&target).expect("init");
    commit(&old, &target, "base.txt", "1\n", 1_000);
    commit(&old, &target, "keep.txt", "precious\n", 1_500);
    drop(old);
    let (_, ok) = git_out(&target, &["refs", "migrate", "--ref-format=reftable"]);
    ok.then_some(target)
}

fn tables(target: &Path) -> usize {
    fs::read_to_string(target.join(".git").join("reftable").join("tables.list"))
        .expect("tables.list")
        .lines()
        .count()
}

#[test]
fn a_reftable_destination_gets_the_missing_branch_and_git_agrees() {
    let src = scratch("rt-src");
    let dest = scratch("rt-dest");
    let (_, b) = two_copies(&src);
    let Some(target) = reftable_target(&dest) else {
        eprintln!("skipped: this git cannot make a reftable repository");
        return;
    };
    assert!(
        Repository::open(&target).is_err(),
        "premise: libgit2 cannot open a reftable repository"
    );
    let feature_tip = Repository::open(&b)
        .expect("open")
        .head()
        .expect("head")
        .target()
        .expect("tip")
        .to_string();
    let (head_before, _) = git_out(&target, &["rev-parse", "HEAD"]);
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);

    let p = plan(&idx, &dest).expect("plan");
    let item = &p.items[0];
    assert_eq!(item.action, Action::AddBranches, "{item:#?}");
    let added = item
        .branches
        .iter()
        .find(|a| a.name.ends_with("/feature"))
        .expect("the copy's branch is to be added");
    let before_tables = tables(&target);
    let out = apply(&idx, &p, None, &mut no_events).expect("apply");
    assert_eq!(out.projects[0].status, ProjectStatus::Done, "{out:#?}");
    assert!(out.projects[0].refs_written >= 1, "{out:#?}");
    assert_eq!(out.projects[0].refs_written, out.projects[0].refs_verified);
    assert!(tables(&target) > before_tables, "a table was added");

    // the real git reads what the crate wrote
    let name = format!("refs/heads/{}", added.name);
    let (tip, ok) = git_out(&target, &["rev-parse", "--verify", &name]);
    assert!(ok, "{tip}");
    assert_eq!(tip.trim(), feature_tip);
    let (list, _) = git_out(
        &target,
        &["for-each-ref", "--format=%(refname)", "refs/heads"],
    );
    assert!(list.lines().any(|l| l == name), "{list}");
    let (fsck, ok) = git_out(&target, &["fsck", "--strict"]);
    assert!(ok, "git fsck: {fsck}");
    let (verify, ok) = git_out(&target, &["refs", "verify", "--strict"]);
    assert!(ok, "git refs verify: {verify}");
    let (head_after, _) = git_out(&target, &["rev-parse", "HEAD"]);
    assert_eq!(head_before, head_after, "HEAD untouched");
    assert_eq!(
        fs::read_to_string(target.join("keep.txt")).expect("read"),
        "precious\n"
    );

    // a second plan has nothing to add and a second apply writes nothing
    let again = plan(&idx, &dest).expect("plan");
    assert_eq!(
        again.items[0].action,
        Action::Present,
        "{:#?}",
        again.items[0]
    );
    let tables_after = tables(&target);
    let out2 = apply(&idx, &again, None, &mut no_events).expect("apply");
    assert_eq!(out2.projects[0].status, ProjectStatus::Skipped, "{out2:#?}");
    assert_eq!(out2.projects[0].refs_written, 0);
    assert_eq!(tables(&target), tables_after, "no table was added");
}

#[test]
fn apply_only_that_matches_nothing_is_an_error_and_writes_nothing() {
    let src = scratch("only-none-src");
    let dest = scratch("only-none-dest");
    two_copies(&src);
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    let p = plan(&idx, &dest).expect("plan");
    let err = apply(&idx, &p, Some("nadie/nada"), &mut no_events).expect_err("no match");
    assert!(err.to_string().contains("nadie/nada"), "{err}");
    assert!(!dest.join("acme").exists(), "nothing was written");
    // A name that does match still works.
    let ok = apply(&idx, &p, Some("Acme/Widget"), &mut no_events).expect("apply");
    assert_eq!(ok.projects[0].status, ProjectStatus::Done, "{ok:#?}");
}

#[test]
fn a_recoverable_item_carries_owner_and_folder_so_only_matches_it() {
    let src = scratch("only-rec-src");
    let dest = scratch("only-rec-dest");
    let dir = src.join("whisperX");
    let (repo, _) = chain(&dir);
    strip_to_objects(&repo, &dir, Storage::Loose);
    drop(repo);
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    let p = plan(&idx, &dest).expect("plan");
    let item = &p.items[0];
    assert_eq!(item.action, Action::Recoverable, "{item:#?}");
    assert_eq!(item.org.as_deref(), Some("sin-origen"));
    assert_eq!(item.repo.as_deref(), Some("whisperX"));
    let out = apply(&idx, &p, Some("sin-origen/whisperX"), &mut no_events).expect("apply");
    assert_eq!(out.projects.len(), 1, "{out:#?}");
    assert_eq!(out.projects[0].status, ProjectStatus::Done, "{out:#?}");
}

/// Operator, 2026-11-13: in the person's own organizations a branch the target already has moves forward when the
/// source only adds commits on top of it, and is never moved when the two diverged (the source's commit then becomes
/// a copia/ branch).
fn own_target(home: &Path, extra: bool) -> (PathBuf, git2::Oid) {
    let target = home.join("Acme").join("Widget");
    fs::create_dir_all(&target).expect("mkdir");
    let r = Repository::init(&target).expect("init");
    commit(&r, &target, "base.txt", "1\n", 1_000);
    let mut at = commit(&r, &target, "a1.txt", "x\n", 2_000);
    if extra {
        at = commit(&r, &target, "mine.txt", "only here\n", 2_700);
    }
    (target, at)
}

fn own_case(name: &str, extra: bool) -> (Repository, git2::Oid, git2::Oid, String) {
    let src = scratch(&format!("{name}-src"));
    let dest = scratch(&format!("{name}-dest"));
    let home = scratch(&format!("{name}-home"));
    let (a, _) = two_copies(&src);
    let a_tip = Repository::open(&a)
        .expect("a")
        .head()
        .expect("h")
        .target()
        .expect("t");
    let (target, before) = own_target(&home, extra);
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    idx.set_homes(&home.to_string_lossy(), &["Acme".to_owned()])
        .expect("homes");
    let p = plan(&idx, &dest).expect("plan");
    let item = p.items.iter().find(|i| i.target.is_some()).expect("item");
    // the plan writes the organization as its key spells it (lower case); Windows paths compare without case
    assert_eq!(
        item.target.as_deref().map(str::to_lowercase),
        Some(target.to_string_lossy().to_lowercase()),
        "{item:#?}"
    );
    let out = apply(&idx, &p, None, &mut no_events).expect("apply");
    assert_eq!(out.projects[0].status, ProjectStatus::Done, "{out:#?}");
    let head = Repository::open(&target)
        .expect("open")
        .head()
        .expect("h")
        .shorthand()
        .unwrap_or("")
        .to_owned();
    (
        Repository::open(&target).expect("open"),
        before,
        a_tip,
        head,
    )
}

#[test]
fn an_own_branch_moves_forward_when_the_source_only_adds_commits() {
    let (repo, _, a_tip, head) = own_case("own-ff", false);
    let at = repo
        .find_reference(&format!("refs/heads/{head}"))
        .expect("b")
        .target();
    assert_eq!(
        at,
        Some(a_tip),
        "the checked-out branch moved to the source's tip"
    );
    assert!(
        repo.workdir().expect("wd").join("a2.txt").exists(),
        "its files moved with it"
    );
    assert!(
        !branches(&repo)
            .iter()
            .any(|b| b.starts_with("copia/") && b.ends_with(&format!("/{head}"))),
        "{:?}",
        branches(&repo)
    );
}

#[test]
fn an_own_branch_that_diverged_is_not_touched_and_the_source_commit_becomes_a_copy_branch() {
    let (repo, before, a_tip, head) = own_case("own-div", true);
    let at = repo
        .find_reference(&format!("refs/heads/{head}"))
        .expect("b")
        .target();
    assert_eq!(at, Some(before), "the person's branch stays where it was");
    assert!(repo.workdir().expect("wd").join("mine.txt").exists());
    let copy = branches(&repo)
        .into_iter()
        .find(|b| b.starts_with("copia/") && b.ends_with(&format!("/{head}")))
        .expect("a copia/ branch for the source's commit");
    assert_eq!(
        repo.find_reference(&format!("refs/heads/{copy}"))
            .expect("c")
            .target(),
        Some(a_tip)
    );
}

/// Journal 2026-11-13 (auditor, api-fixes): a copy with a branch `wip/...` and uncommitted work cannot get the branch
/// `copia/<slug>/wip` (git keeps refs as paths), so the uncommitted work goes to the first free `wip-N`.
#[test]
fn uncommitted_work_beside_a_wip_branch_gets_a_free_name_and_applies() {
    let src = scratch("wip-name-src");
    let dest = scratch("wip-name-dest");
    let (_, b) = two_copies(&src);
    let rb = Repository::open(&b).expect("open");
    let head = rb.head().expect("h").peel_to_commit().expect("c");
    rb.branch("wip/old", &head, false).expect("branch");
    fs::write(b.join("own.txt"), "changed, not committed\n").expect("write");
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    let p = plan(&idx, &dest).expect("plan");
    let wip: Vec<&str> = p.items[0]
        .branches
        .iter()
        .filter(|a| a.kind == organize::AddKind::Wip)
        .map(|a| a.name.as_str())
        .collect();
    assert_eq!(wip.len(), 1, "{:#?}", p.items[0]);
    assert!(wip[0].ends_with("/wip-1"), "{wip:?}");
    let out = apply(&idx, &p, None, &mut no_events).expect("apply");
    assert_eq!(out.projects[0].status, ProjectStatus::Done, "{out:#?}");
}

/// Journal 2026-11-13 (issrc, etcher): code without history that holds a `.git` file (a submodule's or worktree's)
/// becomes a repository; the `.git` file is not content.
#[test]
fn code_without_history_holding_a_git_file_becomes_a_repository() {
    let src = scratch("gitfile-src");
    let dest = scratch("gitfile-dest");
    let code = src.join("tool");
    fs::create_dir_all(code.join(".git")).expect("empty .git");
    fs::create_dir_all(code.join("vendor").join("sub")).expect("mkdir");
    fs::write(code.join("main.txt"), "x\n").expect("write");
    fs::write(
        code.join("vendor").join("sub").join(".git"),
        "gitdir: ../../.git/modules/sub\n",
    )
    .expect("gitfile");
    fs::write(code.join("vendor").join("sub").join("lib.txt"), "y\n").expect("write");
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    let p = plan(&idx, &dest).expect("plan");
    let out = apply(&idx, &p, None, &mut no_events).expect("apply");
    // vendor\sub, whose gitdir is gone, is now found inside tool and recorded as a broken gitfile, left out
    assert!(
        out.projects
            .iter()
            .all(|r| r.status != ProjectStatus::Failed)
            && out
                .projects
                .iter()
                .any(|r| r.key.ends_with("tool") && r.status == ProjectStatus::Done),
        "{out:#?}"
    );
}

#[test]
fn a_source_with_a_missing_object_brings_its_complete_branches_and_names_the_broken_one() {
    let src = scratch("missing-src");
    let dest = scratch("missing-dest");
    let dir = src.join("broken");
    let (r, c) = chain(&dir);
    r.remote("origin", "https://github.com/Acme/Broken.git")
        .expect("remote");
    let head = r.head().expect("h").shorthand().unwrap_or("").to_owned();
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    // c2 disappears after the scan: the default branch (c3 <- c2 <- c1) loses part of its history, `side` (on c1)
    // keeps all of it.
    remove_object(&dir, c[1]);
    let p = plan(&idx, &dest).expect("plan");
    let item = p.items.iter().find(|i| i.target.is_some()).expect("item");
    let target = PathBuf::from(item.target.as_deref().expect("target"));

    let out = apply(&idx, &p, None, &mut no_events).expect("apply");
    assert_eq!(out.projects[0].status, ProjectStatus::Done, "{out:#?}");
    let repo = Repository::open(&target).expect("open target");
    let got = branches(&repo);
    assert!(
        got.contains(&"side".to_owned()),
        "the complete branch arrived: {got:?}"
    );
    assert!(
        !got.contains(&head),
        "the broken branch was not written: {got:?}"
    );
    assert_eq!(
        repo.find_reference("refs/heads/side")
            .expect("side")
            .target(),
        Some(c[3])
    );
    assert!(
        out.projects[0]
            .conflicts
            .iter()
            .any(|n| n.contains(&format!("refs/heads/{head}"))),
        "the broken branch is named: {:#?}",
        out.projects[0].conflicts
    );
    assert!(
        repo.workdir().expect("wd").join("side.txt").exists(),
        "a brought branch is checked out"
    );
}

#[test]
fn a_copy_branch_that_points_at_nothing_is_named_and_its_uncommitted_work_is_kept_without_a_parent()
{
    let src = scratch("unpeel-src");
    let dest = scratch("unpeel-dest");
    let (_a, b) = two_copies(&src);
    fs::write(b.join("dirty.txt"), "uncommitted\n").expect("write");
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    // after the scan, the copy's checked-out branch points at a commit that does not exist
    fs::write(
        b.join(".git").join("refs").join("heads").join("feature"),
        "1111111111111111111111111111111111111111\n",
    )
    .expect("break ref");
    let p = plan(&idx, &dest).expect("plan");
    let item = &p.items[0];
    let target = PathBuf::from(item.target.as_deref().expect("target"));

    let out = apply(&idx, &p, None, &mut no_events).expect("apply");
    assert_eq!(out.projects[0].status, ProjectStatus::Done, "{out:#?}");
    assert!(
        out.projects[0]
            .conflicts
            .iter()
            .any(|n| n.contains("refs/heads/feature")),
        "the unreadable branch is named: {:#?}",
        out.projects[0].conflicts
    );
    let repo = Repository::open(&target).expect("open target");
    let got = branches(&repo);
    assert!(!got.iter().any(|n| n.ends_with("/feature")), "{got:?}");
    let wip = got
        .iter()
        .find(|n| n.ends_with("/wip"))
        .expect("wip branch");
    let c = repo
        .find_reference(&format!("refs/heads/{wip}"))
        .expect("wip ref")
        .peel_to_commit()
        .expect("commit");
    assert_eq!(c.parent_count(), 0, "kept without the unreadable history");
    let tree = c.tree().expect("tree");
    for f in ["dirty.txt", "own.txt", "base.txt"] {
        assert!(tree.get_name(f).is_some(), "{f} is in the kept work");
    }
}

#[test]
fn a_file_name_windows_refuses_stays_in_the_repository_and_the_rest_is_checked_out() {
    let src = scratch("badname-src");
    let dest = scratch("badname-dest");
    let dir = src.join("badname");
    fs::create_dir_all(&dir).expect("mkdir");
    let r = Repository::init(&dir).expect("init");
    r.remote("origin", "https://github.com/Acme/Badname.git")
        .expect("remote");
    commit(&r, &dir, "good.txt", "fine\n", 1_000);
    // a second commit whose tree also holds `bad.yml ` (trailing space): written as objects only, since Windows
    // cannot hold that name on disk
    let parent = r.head().expect("h").peel_to_commit().expect("c");
    let mut tb = r.treebuilder(Some(&parent.tree().expect("t"))).expect("tb");
    let blob = r.blob(b"refused\n").expect("blob");
    tb.insert("bad.yml ", blob, 0o100_644).expect("insert");
    let tree = r.find_tree(tb.write().expect("write")).expect("tree");
    let sig = Signature::new("t", "t@example.invalid", &Time::new(2_000, 0)).expect("sig");
    r.commit(Some("HEAD"), &sig, &sig, "bad name", &tree, &[&parent])
        .expect("commit");
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    let p = plan(&idx, &dest).expect("plan");
    let item = p.items.iter().find(|i| i.target.is_some()).expect("item");
    let target = PathBuf::from(item.target.as_deref().expect("target"));

    let out = apply(&idx, &p, None, &mut no_events).expect("apply");
    assert_eq!(out.projects[0].status, ProjectStatus::Done, "{out:#?}");
    assert!(
        out.projects[0]
            .conflicts
            .iter()
            .any(|n| n.contains("bad.yml ")),
        "the refused name is named: {:#?}",
        out.projects[0].conflicts
    );
    assert!(target.join("good.txt").exists(), "the rest is checked out");
    let repo = Repository::open(&target).expect("open");
    let head_tree = repo.head().expect("h").peel_to_tree().expect("t");
    assert!(
        head_tree.get_name("bad.yml ").is_some(),
        "the repository keeps the file"
    );
}

#[test]
fn a_source_whose_head_names_a_missing_commit_checks_out_a_brought_branch() {
    let src = scratch("missing-tip-src");
    let dest = scratch("missing-tip-dest");
    let dir = src.join("broken");
    let (r, c) = chain(&dir);
    r.remote("origin", "https://github.com/Acme/BrokenTip.git")
        .expect("remote");
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    // the default branch's own tip disappears: the source's HEAD cannot be peeled at all
    remove_object(&dir, c[2]);
    let p = plan(&idx, &dest).expect("plan");
    let item = p.items.iter().find(|i| i.target.is_some()).expect("item");
    let target = PathBuf::from(item.target.as_deref().expect("target"));

    let out = apply(&idx, &p, None, &mut no_events).expect("apply");
    assert_eq!(out.projects[0].status, ProjectStatus::Done, "{out:#?}");
    let repo = Repository::open(&target).expect("open target");
    assert_eq!(
        repo.head().expect("head").name(),
        Some("refs/heads/side"),
        "HEAD is a brought branch"
    );
    assert!(repo.workdir().expect("wd").join("side.txt").exists());
}

#[test]
fn a_copy_branch_with_a_missing_object_is_named_and_its_uncommitted_work_is_kept_without_a_parent()
{
    let src = scratch("copyhole-src");
    let dest = scratch("copyhole-dest");
    let (_a, b) = two_copies(&src);
    fs::write(b.join("dirty.txt"), "uncommitted\n").expect("write");
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    // after the scan, the blob of the copy's own commit disappears: its branch can be read, its history cannot
    let rb = Repository::open(&b).expect("open");
    let own = rb
        .head()
        .expect("h")
        .peel_to_tree()
        .expect("t")
        .get_name("own.txt")
        .expect("own")
        .id();
    drop(rb);
    remove_object(&b, own);
    let p = plan(&idx, &dest).expect("plan");
    let item = &p.items[0];
    let target = PathBuf::from(item.target.as_deref().expect("target"));

    let out = apply(&idx, &p, None, &mut no_events).expect("apply");
    assert_eq!(out.projects[0].status, ProjectStatus::Done, "{out:#?}");
    assert!(
        out.projects[0]
            .conflicts
            .iter()
            .any(|n| n.contains("/feature")),
        "the incomplete branch is named: {:#?}",
        out.projects[0].conflicts
    );
    let repo = Repository::open(&target).expect("open target");
    let got = branches(&repo);
    assert!(!got.iter().any(|n| n.ends_with("/feature")), "{got:?}");
    let wip = got
        .iter()
        .find(|n| n.ends_with("/wip"))
        .expect("wip branch");
    let c = repo
        .find_reference(&format!("refs/heads/{wip}"))
        .expect("wip ref")
        .peel_to_commit()
        .expect("commit");
    assert_eq!(c.parent_count(), 0, "kept without the incomplete history");
    assert!(c.tree().expect("tree").get_name("dirty.txt").is_some());

    // the next plan does not ask for the incomplete branch again (it would write nothing on every apply), and
    // `liberar` keeps the copy unknown: deleting it would lose that branch
    let p = plan(&idx, &dest).expect("plan");
    let item = &p.items[0];
    assert!(
        !item.branches.iter().any(|a| a
            .source_ref
            .as_deref()
            .is_some_and(|r| r.ends_with("/feature"))),
        "{item:#?}"
    );
    assert!(
        item.unbringable.iter().any(|a| a
            .source_ref
            .as_deref()
            .is_some_and(|r| r.ends_with("/feature"))),
        "{item:#?}"
    );
    let rel = organize::release(&idx, &p, &b).expect("release");
    assert_eq!(rel.repos[0].state, organize::RepoState::Unknown, "{rel:#?}");
}

#[test]
fn a_wip_an_apply_found_without_real_changes_is_not_planned_again_until_the_copy_is_scanned() {
    // .scripts/87-D: ten projects ran a `wip` step on every apply that ended «sin cambios reales sobre HEAD»
    let src = scratch("wipnochange-src");
    let dest = scratch("wipnochange-dest");
    let (_a, b) = two_copies(&src);
    fs::write(b.join("dirty.txt"), "uncommitted\n").expect("write");
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    let p = plan(&idx, &dest).expect("plan");
    let wip = |p: &organize::Plan| {
        p.items[0]
            .branches
            .iter()
            .any(|a| a.kind == organize::AddKind::Wip)
    };
    assert!(wip(&p), "{:#?}", p.items[0]);
    let root = git::canonical_root(&b)
        .expect("root")
        .to_string_lossy()
        .into_owned();
    let (dest_s, key, step) = (
        dest.to_string_lossy().into_owned(),
        p.items[0].key.clone(),
        format!("wip:{root}"),
    );
    idx.journal_start(&dest_s, &key, &step, "2999-01-01T00:00:00Z")
        .expect("start");
    idx.journal_finish(
        &dest_s,
        &key,
        &step,
        Ok("sin cambios reales sobre HEAD: no hay commit"),
        "2999-01-01T00:00:00Z",
    )
    .expect("finish");
    let p = plan(&idx, &dest).expect("plan");
    assert!(!wip(&p), "{:#?}", p.items[0]);
    assert!(
        p.items[0]
            .notes
            .iter()
            .any(|n| n.contains("no encontró cambios reales")),
        "{:#?}",
        p.items[0].notes
    );
}

/// The names of the `wip` adds of the only project of a plan.
fn wip_adds(p: &organize::Plan) -> Vec<String> {
    p.items[0]
        .branches
        .iter()
        .filter(|a| a.kind == organize::AddKind::Wip)
        .map(|a| a.name.clone())
        .collect()
}

fn file_in(repo: &Repository, branch: &str, file: &str) -> String {
    let tree = repo
        .find_branch(branch, git2::BranchType::Local)
        .expect("branch")
        .get()
        .peel_to_tree()
        .expect("tree");
    let blob = repo
        .find_blob(tree.get_name(file).expect("file").id())
        .expect("blob");
    String::from_utf8_lossy(blob.content()).into_owned()
}

/// Two copies where `b-copy` has an untracked `dirty.txt`, applied once: the index, the sources' folder, the copy, the
/// destination, the target and the name of its `wip` branch.
fn applied_dirty_copy(name: &str) -> (Index, PathBuf, PathBuf, PathBuf, PathBuf, String) {
    let src = scratch(&format!("{name}-src"));
    let dest = scratch(&format!("{name}-dest"));
    let (_a, b) = two_copies(&src);
    fs::write(b.join("dirty.txt"), "first\n").expect("write");
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    let p = plan(&idx, &dest).expect("plan");
    let wips = wip_adds(&p);
    assert_eq!(wips.len(), 1, "{:#?}", p.items[0]);
    let target = PathBuf::from(p.items[0].target.as_deref().expect("target"));
    let out = apply(&idx, &p, None, &mut no_events).expect("apply");
    assert_eq!(out.projects[0].status, ProjectStatus::Done, "{out:#?}");
    (idx, src, b, dest, target, wips[0].clone())
}

#[test]
fn uncommitted_work_that_changed_after_its_wip_branch_is_brought_again() {
    let (mut idx, src, b, dest, target, wip) = applied_dirty_copy("wipchanged");
    fs::write(b.join("dirty.txt"), "second\n").expect("write");
    scan(&mut idx, &src);
    let p = plan(&idx, &dest).expect("plan");
    assert_eq!(p.items[0].action, Action::AddBranches, "{:#?}", p.items[0]);
    let newer = format!("{wip}-1");
    assert_eq!(
        wip_adds(&p),
        std::slice::from_ref(&newer),
        "{:#?}",
        p.items[0]
    );
    let out = apply(&idx, &p, None, &mut no_events).expect("apply");
    assert_eq!(out.projects[0].status, ProjectStatus::Done, "{out:#?}");
    let t = Repository::open(&target).expect("open");
    assert_eq!(file_in(&t, &newer, "dirty.txt"), "second\n");
    assert_eq!(file_in(&t, &wip, "dirty.txt"), "first\n");

    scan(&mut idx, &src);
    let p = plan(&idx, &dest).expect("plan");
    assert_eq!(p.items[0].action, Action::Present, "{:#?}", p.items[0]);
    assert!(wip_adds(&p).is_empty(), "{:#?}", p.items[0]);
}

#[test]
fn uncommitted_work_that_did_not_change_is_not_planned_again() {
    let (mut idx, src, _b, dest, _target, _wip) = applied_dirty_copy("wipsame");
    scan(&mut idx, &src);
    let p = plan(&idx, &dest).expect("plan");
    assert_eq!(p.items[0].action, Action::Present, "{:#?}", p.items[0]);
    assert!(wip_adds(&p).is_empty(), "{:#?}", p.items[0]);
}

#[test]
fn work_equal_to_the_second_of_two_wip_branches_is_not_planned_again() {
    let (mut idx, src, b, dest, _target, _wip) = applied_dirty_copy("wipsecond");
    fs::write(b.join("dirty.txt"), "second\n").expect("write");
    scan(&mut idx, &src);
    let p = plan(&idx, &dest).expect("plan");
    assert_eq!(wip_adds(&p).len(), 1, "{:#?}", p.items[0]);
    let out = apply(&idx, &p, None, &mut no_events).expect("apply");
    assert_eq!(out.projects[0].status, ProjectStatus::Done, "{out:#?}");

    // the same work as the newer branch holds, which is not the one named `wip`
    scan(&mut idx, &src);
    let p = plan(&idx, &dest).expect("plan");
    assert!(wip_adds(&p).is_empty(), "{:#?}", p.items[0]);
}

/// The work changes between the scan and the apply, and then goes back to what the scan read: the branch written holds
/// the other content, so its commit must not say it holds this one.
#[test]
fn work_that_changed_between_the_scan_and_the_apply_is_not_taken_as_brought() {
    let (mut idx, src, b, dest, target, wip) = applied_dirty_copy("wipraced");
    fs::write(b.join("dirty.txt"), "scanned\n").expect("write");
    scan(&mut idx, &src);
    let p = plan(&idx, &dest).expect("plan");
    fs::write(b.join("dirty.txt"), "applied\n").expect("write");
    let out = apply(&idx, &p, None, &mut no_events).expect("apply");
    assert_eq!(out.projects[0].status, ProjectStatus::Done, "{out:#?}");
    let t = Repository::open(&target).expect("open");
    assert_eq!(file_in(&t, &format!("{wip}-1"), "dirty.txt"), "applied\n");

    fs::write(b.join("dirty.txt"), "scanned\n").expect("write");
    scan(&mut idx, &src);
    let p = plan(&idx, &dest).expect("plan");
    assert_eq!(wip_adds(&p), [format!("{wip}-2")], "{:#?}", p.items[0]);
}

#[test]
fn a_source_with_incomplete_history_is_not_brought_on_every_apply() {
    let src = scratch("wipnoparent-src");
    let dest = scratch("wipnoparent-dest");
    let (_a, b) = two_copies(&src);
    fs::write(b.join("dirty.txt"), "uncommitted\n").expect("write");
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    // after the scan, the blob of the copy's own commit disappears: its work is written without a parent
    let rb = Repository::open(&b).expect("open");
    let own = rb
        .head()
        .expect("h")
        .peel_to_tree()
        .expect("t")
        .get_name("own.txt")
        .expect("own")
        .id();
    drop(rb);
    remove_object(&b, own);
    let p = plan(&idx, &dest).expect("plan");
    let wips = wip_adds(&p);
    assert_eq!(wips.len(), 1, "{:#?}", p.items[0]);
    let target = PathBuf::from(p.items[0].target.as_deref().expect("target"));
    let out = apply(&idx, &p, None, &mut no_events).expect("apply");
    assert_eq!(out.projects[0].status, ProjectStatus::Done, "{out:#?}");
    let t = Repository::open(&target).expect("open");
    let c = t
        .find_branch(&wips[0], git2::BranchType::Local)
        .expect("wip")
        .get()
        .peel_to_commit()
        .expect("commit");
    assert_eq!(c.parent_count(), 0);

    let p = plan(&idx, &dest).expect("plan");
    assert!(wip_adds(&p).is_empty(), "{:#?}", p.items[0]);
}

#[test]
fn a_wip_branch_without_a_fingerprint_is_brought_once_more() {
    let (mut idx, src, _b, dest, target, wip) = applied_dirty_copy("wipold");
    // the branch as an earlier version wrote it: the same commit, its message without the trailer
    let t = Repository::open(&target).expect("open");
    let c = t
        .find_branch(&wip, git2::BranchType::Local)
        .expect("wip")
        .get()
        .peel_to_commit()
        .expect("commit");
    let parents: Vec<git2::Commit<'_>> = c.parents().collect();
    let parents: Vec<&git2::Commit<'_>> = parents.iter().collect();
    let sig = Signature::new("t", "t@example.invalid", &Time::new(5_000, 0)).expect("sig");
    let old = t
        .commit(
            None,
            &sig,
            &sig,
            "wip: cambios sin confirmar en x",
            &c.tree().expect("tree"),
            &parents,
        )
        .expect("commit");
    t.reference(&format!("refs/heads/{wip}"), old, true, "test")
        .expect("rewrite");

    scan(&mut idx, &src);
    let p = plan(&idx, &dest).expect("plan");
    assert_eq!(wip_adds(&p), [format!("{wip}-1")], "{:#?}", p.items[0]);
    let out = apply(&idx, &p, None, &mut no_events).expect("apply");
    assert_eq!(out.projects[0].status, ProjectStatus::Done, "{out:#?}");

    scan(&mut idx, &src);
    let p = plan(&idx, &dest).expect("plan");
    assert!(wip_adds(&p).is_empty(), "{:#?}", p.items[0]);
}

#[test]
fn a_copy_whose_head_the_target_already_has_but_misses_its_tree_keeps_its_work_without_a_parent() {
    let src = scratch("headhole-src");
    let dest = scratch("headhole-dest");
    let (_a, b) = two_copies(&src);
    // the copy's HEAD goes back to the base commit, which the canonical copy also has
    let rb = Repository::open(&b).expect("open");
    let base = rb
        .find_reference("refs/heads/feature")
        .expect("feature")
        .peel_to_commit()
        .expect("c")
        .parent(0)
        .expect("base");
    rb.set_head_detached(base.id()).expect("detach");
    rb.checkout_head(Some(git2::build::CheckoutBuilder::new().force()))
        .expect("checkout");
    // its tree object disappears: the HEAD commit can be read, what it points at cannot
    let blob = base.tree_id();
    drop(base);
    drop(rb);
    fs::write(b.join("dirty.txt"), "uncommitted\n").expect("write");
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    remove_object(&b, blob);
    let p = plan(&idx, &dest).expect("plan");
    let item = &p.items[0];
    let target = PathBuf::from(item.target.as_deref().expect("target"));

    let out = apply(&idx, &p, None, &mut no_events).expect("apply");
    assert_eq!(out.projects[0].status, ProjectStatus::Done, "{out:#?}");
    let repo = Repository::open(&target).expect("open target");
    let got = branches(&repo);
    let wip = got
        .iter()
        .find(|n| n.ends_with("/wip"))
        .expect("wip branch");
    let c = repo
        .find_reference(&format!("refs/heads/{wip}"))
        .expect("wip ref")
        .peel_to_commit()
        .expect("commit");
    assert_eq!(c.parent_count(), 0);
    assert!(c.tree().expect("tree").get_name("dirty.txt").is_some());
}

#[test]
fn a_source_with_no_complete_branch_leaves_no_empty_repository_and_a_second_apply_makes_no_other() {
    let src = scratch("allbroken-src");
    let dest = scratch("allbroken-dest");
    let dir = src.join("allbroken");
    fs::create_dir_all(&dir).expect("mkdir");
    let r = Repository::init(&dir).expect("init");
    let c1 = commit(&r, &dir, "a.txt", "1\n", 1_000);
    commit(&r, &dir, "b.txt", "2\n", 2_000);
    drop(r);
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    // the only branch loses its first commit: no ref of the source has a complete history
    remove_object(&dir, c1);
    let p = plan(&idx, &dest).expect("plan");
    let item = p.items.iter().find(|i| i.target.is_some()).expect("item");
    let target = PathBuf::from(item.target.as_deref().expect("target"));
    let out = apply(&idx, &p, None, &mut no_events).expect("apply");
    assert_eq!(out.projects[0].status, ProjectStatus::Failed, "{out:#?}");
    assert!(
        !target.exists(),
        "no empty repository is left at {}",
        target.display()
    );
    // the next plan names it in its own class and leaves it out, so a second apply neither fails nor makes another
    let p = plan(&idx, &dest).expect("plan");
    let item = p
        .items
        .iter()
        .find(|i| i.source.ends_with("allbroken"))
        .expect("item");
    assert_eq!(
        (item.action, item.class, item.target.as_deref()),
        (Action::Skip, organize::Class::IncompleteHistory, None),
        "{item:?}"
    );
    let out = apply(&idx, &p, None, &mut no_events).expect("apply");
    assert!(
        out.projects
            .iter()
            .all(|r| r.status != ProjectStatus::Failed),
        "{out:#?}"
    );
    let rel = organize::release(&idx, &p, &src).expect("release");
    assert_eq!(rel.repos[0].state, organize::RepoState::Unknown, "{rel:#?}");
    let left: Vec<_> = walk_dirs(&dest);
    assert!(
        left.is_empty(),
        "nothing is left under the destination: {left:?}"
    );
}

fn walk_dirs(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(rd) = fs::read_dir(root) else {
        return out;
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            if p.join(".git").exists() {
                out.push(p);
            } else {
                out.extend(walk_dirs(&p));
            }
        }
    }
    out
}

// ---- BUG-180: a source already broken when it is scanned ----

/// The default branch with two commits, `side` on the first, and `HEAD` detached on a third commit whose object is
/// removed, so a scan cannot read the folder. Returns the default branch's name and the three commits.
fn detached_on_nothing(dir: &Path) -> (String, [git2::Oid; 3]) {
    fs::create_dir_all(dir).expect("mkdir");
    let r = Repository::init(dir).expect("init");
    let c1 = commit(&r, dir, "a.txt", "1\n", 1_000);
    let c2 = commit(&r, dir, "b.txt", "2\n", 2_000);
    let main = r.head().expect("h").shorthand().expect("name").to_owned();
    r.branch("side", &r.find_commit(c1).expect("c1"), false)
        .expect("side");
    r.set_head_detached(c2).expect("detach");
    let c3 = commit(&r, dir, "c.txt", "3\n", 3_000);
    drop(r);
    remove_object(dir, c3);
    (main, [c1, c2, c3])
}

#[test]
fn a_source_found_broken_brings_its_complete_branches_and_names_its_head() {
    let src = scratch("broken180-src");
    let dest = scratch("broken180-dest");
    let dir = src.join("broken");
    let (main, c) = detached_on_nothing(&dir);
    let before = dot_git_snapshot(&dir);
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);

    let p = plan(&idx, &dest).expect("plan");
    assert_eq!(p.items.len(), 1, "{p:#?}");
    let item = &p.items[0];
    assert_eq!(
        (item.action, item.class),
        (Action::Create, organize::Class::Recoverable),
        "{item:#?}"
    );
    let target = PathBuf::from(item.target.as_deref().expect("target"));

    let out = apply(&idx, &p, None, &mut no_events).expect("apply");
    assert_eq!(out.projects[0].status, ProjectStatus::Done, "{out:#?}");
    let repo = Repository::open(&target).expect("open target");
    let mut wanted = vec![main.clone(), "side".to_owned()];
    wanted.sort();
    assert_eq!(branches(&repo), wanted);
    assert_eq!(
        repo.find_reference(&format!("refs/heads/{main}"))
            .expect("main")
            .target(),
        Some(c[1])
    );
    assert!(
        out.projects[0]
            .conflicts
            .iter()
            .any(|n| n.contains("HEAD de ")),
        "{out:#?}"
    );
    assert!(
        out.projects[0]
            .notes
            .iter()
            .any(|n| n.contains("no se trae")),
        "{out:#?}"
    );
    assert_eq!(dot_git_snapshot(&dir), before, "the source was not written");

    let again = plan(&idx, &dest).expect("plan");
    assert_eq!(
        (again.items[0].action, again.items[0].target.clone()),
        (Action::Present, item.target.clone()),
        "{again:#?}"
    );
}

#[test]
fn a_source_found_broken_with_a_broken_branch_names_it_too() {
    let src = scratch("broken180-branch-src");
    let dest = scratch("broken180-branch-dest");
    let dir = src.join("broken");
    let (_, c) = detached_on_nothing(&dir);
    // `broken`: two commits on the first one; the lower of the two is removed
    let r = Repository::open(&dir).expect("open");
    let sig = Signature::new("t", "t@example.invalid", &Time::new(4_000, 0)).expect("sig");
    let base = r.find_commit(c[0]).expect("c1");
    let tree = base.tree().expect("tree");
    let gap = r
        .commit(None, &sig, &sig, "gap", &tree, &[&base])
        .expect("gap");
    let tip = r
        .commit(
            None,
            &sig,
            &sig,
            "tip",
            &tree,
            &[&r.find_commit(gap).expect("gap")],
        )
        .expect("tip");
    r.reference("refs/heads/broken", tip, false, "t")
        .expect("ref");
    drop(tree);
    drop(base);
    drop(r);
    remove_object(&dir, gap);
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);

    let p = plan(&idx, &dest).expect("plan");
    let item = &p.items[0];
    let target = PathBuf::from(item.target.as_deref().expect("target"));
    let out = apply(&idx, &p, None, &mut no_events).expect("apply");
    assert_eq!(out.projects[0].status, ProjectStatus::Done, "{out:#?}");
    let got = branches(&Repository::open(&target).expect("open target"));
    assert!(
        got.contains(&"side".to_owned()) && !got.contains(&"broken".to_owned()),
        "{got:?}"
    );
    assert!(
        out.projects[0]
            .conflicts
            .iter()
            .any(|n| n.contains("refs/heads/broken")),
        "{out:#?}"
    );

    let again = plan(&idx, &dest).expect("plan");
    let second = &again.items[0];
    assert_eq!(
        (second.action, second.target.clone()),
        (Action::Present, item.target.clone()),
        "{again:#?}"
    );
    assert!(
        second.notes.iter().any(|n| n.contains("refs/heads/broken"))
            && second.reason.contains("faltan 1"),
        "{second:#?}"
    );
}

#[test]
fn a_source_found_broken_with_no_reference_is_not_planned_as_new() {
    let src = scratch("broken180-noref-src");
    let dest = scratch("broken180-noref-dest");
    let dir = src.join("broken");
    fs::create_dir_all(&dir).expect("mkdir");
    let r = Repository::init(&dir).expect("init");
    let c1 = commit(&r, &dir, "a.txt", "1\n", 1_000);
    let main = r.head().expect("h").shorthand().expect("name").to_owned();
    r.set_head_detached(c1).expect("detach");
    let c2 = commit(&r, &dir, "b.txt", "2\n", 2_000);
    r.find_reference(&format!("refs/heads/{main}"))
        .expect("main")
        .delete()
        .expect("delete");
    drop(r);
    remove_object(&dir, c2);
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);

    let p = plan(&idx, &dest).expect("plan");
    let item = &p.items[0];
    assert_eq!(
        (item.action, item.target.as_deref()),
        (Action::Recoverable, None),
        "{item:#?}"
    );
    assert!(item.reason.contains("aún no se recupera"), "{item:#?}");
    let out = apply(&idx, &p, None, &mut no_events).expect("apply");
    assert_eq!(out.projects[0].status, ProjectStatus::Skipped, "{out:#?}");
    let left = walk_dirs(&dest);
    assert!(left.is_empty(), "{left:?}");
}

#[test]
fn a_source_that_stops_opening_between_plan_and_apply_leaves_no_target() {
    let src = scratch("broken180-gone-src");
    let dest = scratch("broken180-gone-dest");
    let dir = src.join("broken");
    detached_on_nothing(&dir);
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    let p = plan(&idx, &dest).expect("plan");
    let target = PathBuf::from(p.items[0].target.as_deref().expect("target"));
    remove_any(&dir.join(".git").join("HEAD"));

    let out = apply(&idx, &p, None, &mut no_events).expect("apply");
    assert_eq!(out.projects[0].status, ProjectStatus::Failed, "{out:#?}");
    assert!(!target.exists(), "{}", target.display());
    let left = walk_dirs(&dest);
    assert!(left.is_empty(), "{left:?}");
}

#[test]
fn a_source_found_broken_with_no_whole_branch_is_not_tried_again_until_it_is_scanned() {
    let src = scratch("broken180-nowhole-src");
    let dest = scratch("broken180-nowhole-dest");
    let dir = src.join("broken");
    fs::create_dir_all(&dir).expect("mkdir");
    let r = Repository::init(&dir).expect("init");
    let c1 = commit(&r, &dir, "a.txt", "1\n", 1_000);
    let c2 = commit(&r, &dir, "b.txt", "2\n", 2_000);
    r.set_head_detached(c2).expect("detach");
    let c3 = commit(&r, &dir, "c.txt", "3\n", 3_000);
    drop(r);
    remove_object(&dir, c3);
    remove_object(&dir, c1);
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);

    let p = plan(&idx, &dest).expect("plan");
    let target = PathBuf::from(p.items[0].target.as_deref().expect("target"));
    let out = apply(&idx, &p, None, &mut no_events).expect("apply");
    assert_eq!(out.projects[0].status, ProjectStatus::Failed, "{out:#?}");
    assert!(!target.exists(), "{}", target.display());
    let p = plan(&idx, &dest).expect("plan");
    assert_eq!(
        (
            p.items[0].action,
            p.items[0].class,
            p.items[0].target.as_deref()
        ),
        (Action::Skip, organize::Class::IncompleteHistory, None),
        "{p:#?}"
    );

    // the journal and the index count whole seconds
    std::thread::sleep(std::time::Duration::from_millis(1_100));
    scan(&mut idx, &src);
    let p = plan(&idx, &dest).expect("plan");
    assert_eq!(p.items[0].action, Action::Create, "{p:#?}");
}

#[test]
fn a_linked_worktree_found_broken_is_not_planned_as_new() {
    let main_dir = scratch("broken180-wt-main");
    let src = scratch("broken180-wt-src");
    let dest = scratch("broken180-wt-dest");
    let main = Repository::init(&main_dir).expect("init");
    let c1 = commit(&main, &main_dir, "a.txt", "1\n", 1_000);
    let wt = src.join("wt");
    main.worktree("wt", &wt, None).expect("worktree");
    let linked = Repository::open(&wt).expect("open worktree");
    linked.set_head_detached(c1).expect("detach");
    let c2 = commit(&linked, &wt, "x.txt", "x\n", 2_000);
    drop(linked);
    drop(main);
    remove_object(&main_dir, c2);
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);

    let p = plan(&idx, &dest).expect("plan");
    assert_eq!(p.items.len(), 1, "{p:#?}");
    let item = &p.items[0];
    assert_eq!(
        (item.action, item.target.as_deref()),
        (Action::Recoverable, None),
        "{item:#?}"
    );
    assert!(item.reason.contains("aún no se recupera"), "{item:#?}");
}

#[test]
fn a_source_found_broken_with_files_is_not_releasable_after_its_branches_are_brought() {
    let src = scratch("broken180-release-src");
    let dest = scratch("broken180-release-dest");
    detached_on_nothing(&src.join("broken"));
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    let p = plan(&idx, &dest).expect("plan");
    let out = apply(&idx, &p, None, &mut no_events).expect("apply");
    assert_eq!(out.projects[0].status, ProjectStatus::Done, "{out:#?}");

    let p = plan(&idx, &dest).expect("plan");
    let rel = organize::release(&idx, &p, &src).expect("release");
    assert!(!rel.releasable, "{rel:#?}");
    assert_eq!(rel.repos[0].state, organize::RepoState::Missing, "{rel:#?}");
    assert!(
        rel.repos[0]
            .missing
            .iter()
            .any(|m| m.contains("árbol de trabajo")),
        "{rel:#?}"
    );
}

#[test]
fn a_folder_is_releasable_only_when_the_destination_holds_all_of_it_and_nothing_lies_outside_a_repository()
 {
    let src = scratch("release-src");
    let dest = scratch("release-dest");
    let dir = src.join("proj");
    fs::create_dir_all(&dir).expect("mkdir");
    let r = Repository::init(&dir).expect("init");
    commit(&r, &dir, "a.txt", "1\n", 1_000);
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);

    // before apply: the destination does not hold it
    let p = plan(&idx, &dest).expect("plan");
    let rel = organize::release(&idx, &p, &src).expect("release");
    assert!(!rel.releasable, "{rel:#?}");
    assert_eq!(rel.repos[0].state, organize::RepoState::Missing, "{rel:#?}");

    // after apply: everything is held
    apply(&idx, &p, None, &mut no_events).expect("apply");
    let p = plan(&idx, &dest).expect("plan");
    let rel = organize::release(&idx, &p, &src).expect("release");
    assert!(rel.releasable, "{rel:#?}");
    assert_eq!(rel.repos[0].state, organize::RepoState::Kept);

    // a file outside every repository blocks it and is named
    fs::write(src.join("notes.txt"), "x").expect("write");
    let rel = organize::release(&idx, &p, &src).expect("release");
    assert!(!rel.releasable);
    assert_eq!(rel.outside_files, 1);
    assert!(rel.outside_sample[0].ends_with("notes.txt"), "{rel:#?}");
    fs::remove_file(src.join("notes.txt")).expect("rm");

    // a repository on disk the index does not hold blocks it and is named
    let other = src.join("other");
    fs::create_dir_all(&other).expect("mkdir");
    let o = Repository::init(&other).expect("init");
    commit(&o, &other, "b.txt", "2\n", 2_000);
    let rel = organize::release(&idx, &p, &src).expect("release");
    assert!(!rel.releasable);
    assert_eq!(rel.not_indexed.len(), 1, "{rel:#?}");
    assert!(rel.not_indexed[0].ends_with("other"));
}

#[test]
fn a_copy_with_a_commit_the_destination_lacks_is_missing_and_names_the_branch() {
    let src = scratch("release-copy-src");
    let dest = scratch("release-copy-dest");
    let (a, b) = two_copies(&src);
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    let p = plan(&idx, &dest).expect("plan");
    apply(&idx, &p, None, &mut no_events).expect("apply");
    // the second copy moves on after the apply
    let rb = Repository::open(&b).expect("open");
    commit(&rb, &b, "late.txt", "late\n", 9_000);
    drop(rb);
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    let p = plan(&idx, &dest).expect("plan");
    let rel = organize::release(&idx, &p, &src).expect("release");
    assert!(!rel.releasable, "{rel:#?}");
    let missing: Vec<_> = rel
        .repos
        .iter()
        .filter(|r| r.state == organize::RepoState::Missing)
        .collect();
    assert_eq!(missing.len(), 1, "{rel:#?}");
    // the copy that moved on is the one named, with the branch it still has to bring
    let late = b.to_string_lossy().to_lowercase();
    let named = missing[0].root.to_lowercase();
    assert!(
        named == late || named == a.to_string_lossy().to_lowercase(),
        "{rel:#?}"
    );
    assert!(!missing[0].missing.is_empty());
}

#[test]
fn join_brings_unrelated_sources_into_an_existing_target_as_copy_branches_and_touches_nothing_else()
{
    let src = scratch("join-src");
    let home = scratch("join-home");
    // the live repository, with history of its own
    let target = home.join("acme").join("live");
    fs::create_dir_all(&target).expect("mkdir");
    let t = Repository::init(&target).expect("init");
    let live = commit(&t, &target, "live.txt", "live\n", 1_000);
    drop(t);
    // two older copies with unrelated histories; one has uncommitted work
    let old = src.join("old");
    let other = src.join("other");
    for (d, f, s) in [(&old, "o.txt", 2_000), (&other, "x.txt", 3_000)] {
        fs::create_dir_all(d).expect("mkdir");
        let r = Repository::init(d).expect("init");
        commit(&r, d, f, "1\n", s);
    }
    fs::write(old.join("o.txt"), "changed\n").expect("dirty");
    let before = dot_git_snapshot(&old);
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    scan(&mut idx, &home);

    let p = organize::join(&idx, &target, &[old.clone(), other.clone()]).expect("join");
    assert!(p.refused.is_none(), "{p:#?}");
    assert_eq!(p.items.len(), 1);
    assert_eq!(p.items[0].action, Action::AddBranches, "{p:#?}");
    let out = apply(&idx, &p, None, &mut no_events).expect("apply");
    assert_eq!(out.projects[0].status, ProjectStatus::Done, "{out:#?}");

    let t = Repository::open(&target).expect("open");
    let names = branches(&t);
    assert!(
        names
            .iter()
            .any(|n| n.starts_with("copia/") && n.ends_with("/wip")),
        "{names:?}"
    );
    assert_eq!(
        names
            .iter()
            .filter(|n| n.starts_with("copia/") && !n.ends_with("/wip"))
            .count(),
        2,
        "{names:?}"
    );
    let head = t.head().expect("head").peel_to_commit().expect("c").id();
    assert_eq!(head, live, "the target's own branch is not moved");
    assert_eq!(
        dot_git_snapshot(&old),
        before,
        "the source is never written"
    );

    // a second join finds everything in place
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    let p = organize::join(&idx, &target, &[old.clone(), other.clone()]).expect("join");
    assert_eq!(p.items[0].action, Action::Present, "{p:#?}");
}

/// BUG-94 (waves decision 7): a copy's branch that is already one of Sounding's own (`copia/…`) keeps its name in the
/// target; no round adds a `copia/<slug>/` level, and a second round writes nothing.
#[test]
fn a_copy_branch_that_is_already_a_copia_branch_keeps_its_name_and_never_nests() {
    let src = scratch("nest-src");
    let home = scratch("nest-home");
    let target = home.join("acme").join("live");
    fs::create_dir_all(&target).expect("mkdir");
    let t = Repository::init(&target).expect("init");
    commit(&t, &target, "base.txt", "1\n", 1_000);
    drop(t);
    // the copy holds the same first commit and a branch of Sounding's own with a commit the target lacks
    let a = src.join("a");
    fs::create_dir_all(&a).expect("mkdir");
    let ra = Repository::init(&a).expect("init");
    let base = commit(&ra, &a, "base.txt", "1\n", 1_000);
    ra.branch(
        "copia/x/wip",
        &ra.find_commit(base).expect("base commit"),
        false,
    )
    .expect("branch");
    ra.set_head("refs/heads/copia/x/wip").expect("set head");
    let tip = commit(&ra, &a, "own.txt", "mine\n", 2_000);
    drop(ra);

    let mut seen = Vec::new();
    for round in 0..2 {
        let mut idx = Index::open_in_memory().expect("index");
        scan(&mut idx, &src);
        scan(&mut idx, &home);
        let p = organize::join(&idx, &target, std::slice::from_ref(&a)).expect("join");
        assert!(p.refused.is_none(), "{p:#?}");
        let out = apply(&idx, &p, None, &mut no_events).expect("apply");
        let t = Repository::open(&target).expect("open");
        let names = branches(&t);
        assert!(
            !names
                .iter()
                .any(|n| n.starts_with("copia/") && n[6..].contains("/copia/")),
            "round {round}: {names:?}"
        );
        assert_eq!(
            t.find_reference("refs/heads/copia/x/wip")
                .expect("kept under its own name")
                .target(),
            Some(tip),
            "round {round}: {names:?}"
        );
        if round == 1 {
            assert_eq!(names, seen, "a second round writes no new branch");
            assert!(out.projects.iter().all(|p| p.refs_written == 0), "{out:#?}");
        }
        seen = names;
    }
}

/// A copy with uncommitted work, joined into a fresh target: the target and the names of the branches it got.
fn wip_case(
    name: &str,
    prepare: impl FnOnce(&Repository, &Path),
) -> (Repository, String, Vec<String>) {
    let src = scratch(&format!("{name}-src"));
    let home = scratch(&format!("{name}-home"));
    let target = home.join("acme").join("live");
    fs::create_dir_all(&target).expect("mkdir");
    let t = Repository::init(&target).expect("init");
    commit(&t, &target, "live.txt", "live\n", 1_000);
    drop(t);
    let c = src.join("c");
    fs::create_dir_all(&c).expect("mkdir");
    let rc = Repository::init(&c).expect("init");
    prepare(&rc, &c);
    drop(rc);
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    scan(&mut idx, &home);
    let p = organize::join(&idx, &target, std::slice::from_ref(&c)).expect("join");
    assert!(p.refused.is_none(), "{p:#?}");
    let out = apply(&idx, &p, None, &mut no_events).expect("apply");
    assert_eq!(out.projects[0].status, ProjectStatus::Done, "{out:#?}");
    let t = Repository::open(&target).expect("open");
    let wip = branches(&t)
        .into_iter()
        .find(|n| n.starts_with("copia/") && n.ends_with("/wip"))
        .expect("a wip branch");
    (t, wip, out.projects[0].notes.clone())
}

fn wip_files(t: &Repository, wip: &str) -> Vec<String> {
    let tree = t
        .find_branch(wip, git2::BranchType::Local)
        .expect("branch")
        .get()
        .peel_to_commit()
        .expect("commit")
        .tree()
        .expect("tree");
    let mut v = Vec::new();
    tree.walk(git2::TreeWalkMode::PreOrder, |dir, e| {
        if e.kind() == Some(git2::ObjectType::Blob) {
            v.push(format!("{dir}{}", e.name().unwrap_or("")));
        }
        0
    })
    .expect("walk");
    v
}

/// BUG-100: untracked build output stays out of a copy's wip commit, a tracked file that changed does not.
#[test]
fn a_copys_wip_leaves_out_untracked_build_output_and_what_the_heads_gitignore_ignores_but_keeps_tracked_changes()
 {
    let (t, wip, notes) = wip_case("wip-out", |r, c| {
        commit(r, c, "base.txt", "1\n", 1_000);
        commit(r, c, "tool.exe", "v1\n", 1_500);
        // the head's `.gitignore`, which the copy then lost from its folder
        commit(r, c, ".gitignore", "*.exe\n*.tmpdata\n", 2_000);
        fs::remove_file(c.join(".gitignore")).expect("lose .gitignore");
        fs::write(c.join("tool.exe"), "v2\n").expect("modify tracked");
        fs::write(c.join("a.exe"), "MZ\n").expect("write");
        fs::write(c.join("x.tmpdata"), "t\n").expect("write");
        fs::create_dir_all(c.join("dist")).expect("mkdir");
        fs::write(c.join("dist").join("x.js"), "js\n").expect("write");
        fs::write(c.join("notes.md"), "notes\n").expect("write");
    });
    let files = wip_files(&t, &wip);
    assert!(files.contains(&"notes.md".to_owned()), "{files:?}");
    assert!(
        files.contains(&"tool.exe".to_owned()),
        "tracked change kept: {files:?}"
    );
    for out in ["a.exe", "dist/x.js", "x.tmpdata"] {
        assert!(!files.contains(&out.to_owned()), "{out} in {files:?}");
    }
    let joined = notes.join("\n");
    assert!(joined.contains("a.exe"), "{notes:?}");
    assert!(joined.contains("dist/"), "{notes:?}");
    assert!(joined.contains("x.tmpdata"), "{notes:?}");
    assert!(
        !joined.contains("dist/x.js"),
        "a folder is named once: {notes:?}"
    );
}

/// BUG-100: a file over 100 MB stays out of the wip commit.
#[test]
fn a_copys_wip_leaves_out_an_untracked_file_over_100_megabytes() {
    let (t, wip, notes) = wip_case("wip-big", |r, c| {
        commit(r, c, "base.txt", "1\n", 1_000);
        let big = fs::File::create(c.join("huge.bin")).expect("create");
        big.set_len(100 * 1024 * 1024 + 1).expect("set_len");
        fs::write(c.join("notes.md"), "notes\n").expect("write");
    });
    let files = wip_files(&t, &wip);
    assert!(files.contains(&"notes.md".to_owned()), "{files:?}");
    assert!(!files.contains(&"huge.bin".to_owned()), "{files:?}");
    assert!(notes.join("\n").contains("huge.bin"), "{notes:?}");
}

#[test]
fn join_refuses_a_source_the_index_does_not_hold() {
    let home = scratch("join-refuse");
    let target = home.join("acme").join("live");
    fs::create_dir_all(&target).expect("mkdir");
    let t = Repository::init(&target).expect("init");
    commit(&t, &target, "a.txt", "1\n", 1_000);
    let idx = Index::open_in_memory().expect("index");
    let p = organize::join(&idx, &target, &[home.join("nowhere")]).expect("join");
    assert!(p.refused.is_some(), "{p:#?}");
}

#[test]
fn a_copy_whose_submodule_moved_keeps_the_new_commit_in_its_wip_and_a_dirty_submodule_alone_asks_for_none()
 {
    let src = scratch("wip-sub-src");
    let home = scratch("wip-sub-home");
    let target = home.join("acme").join("live");
    fs::create_dir_all(&target).expect("mkdir");
    let t = Repository::init(&target).expect("init");
    commit(&t, &target, "live.txt", "live\n", 1_000);
    drop(t);
    // a copy whose `mod` folder is a submodule, recorded at its first commit
    let parent = src.join("parent");
    let sub = parent.join("mod");
    fs::create_dir_all(&sub).expect("mkdir");
    let s = Repository::init(&sub).expect("init sub");
    let first = commit(&s, &sub, "s.txt", "one\n", 2_000);
    let p = Repository::init(&parent).expect("init parent");
    fs::write(
        parent.join(".gitmodules"),
        "[submodule \"mod\"]\n\tpath = mod\n\turl = ./mod\n",
    )
    .expect("write");
    fs::write(parent.join("p.txt"), "p\n").expect("write");
    let mut idx = p.index().expect("index");
    idx.add_path(Path::new(".gitmodules")).expect("add");
    idx.add_path(Path::new("p.txt")).expect("add");
    idx.add(&git2::IndexEntry {
        ctime: git2::IndexTime::new(0, 0),
        mtime: git2::IndexTime::new(0, 0),
        dev: 0,
        ino: 0,
        mode: 0o160_000,
        uid: 0,
        gid: 0,
        file_size: 0,
        id: first,
        flags: 3,
        flags_extended: 0,
        path: b"mod".to_vec(),
    })
    .expect("gitlink");
    idx.write().expect("write index");
    let tree = p.find_tree(idx.write_tree().expect("tree")).expect("tree");
    let sig = Signature::new("t", "t@example.invalid", &Time::new(3_000, 0)).expect("sig");
    p.commit(Some("HEAD"), &sig, &sig, "parent", &tree, &[])
        .expect("commit");
    drop(tree);
    drop(idx);
    drop(p);

    // only changes inside the submodule: the parent has no work of its own to bring
    fs::write(sub.join("s.txt"), "changed\n").expect("write");
    let mut index = Index::open_in_memory().expect("index");
    scan(&mut index, &src);
    let plan = organize::join(&index, &target, std::slice::from_ref(&parent)).expect("join");
    assert!(
        !plan.items[0]
            .branches
            .iter()
            .any(|b| b.name.ends_with("/wip") && b.source.ends_with("parent")),
        "{plan:#?}"
    );

    // the submodule moves to another commit: the parent's wip carries the new commit as its gitlink
    let moved = commit(&s, &sub, "s.txt", "two\n", 4_000);
    drop(s);
    let mut index = Index::open_in_memory().expect("index");
    scan(&mut index, &src);
    let plan = organize::join(&index, &target, std::slice::from_ref(&parent)).expect("join");
    let out = apply(&index, &plan, None, &mut no_events).expect("apply");
    assert_eq!(out.projects[0].status, ProjectStatus::Done, "{out:#?}");
    let t = Repository::open(&target).expect("open");
    let wip = branches(&t)
        .into_iter()
        .find(|n| n.ends_with("/wip") && n.contains("parent"))
        .expect("a wip branch for the parent");
    let tree = t
        .find_branch(&wip, git2::BranchType::Local)
        .expect("branch")
        .get()
        .peel_to_commit()
        .expect("commit")
        .tree()
        .expect("tree");
    let entry = tree.get_name("mod").expect("gitlink");
    assert_eq!(entry.filemode(), 0o160_000);
    assert_eq!(
        entry.id(),
        moved,
        "the gitlink is at the commit the submodule moved to"
    );
}

/// A clone of `from` at `to` whose `origin` names the project on GitHub, as a copy on another disk would.
fn clone_as_copy(from: &Path, to: &Path) -> Repository {
    let r = Repository::clone(&from.to_string_lossy(), to).expect("clone");
    r.remote_set_url("origin", "https://github.com/Acme/Widget.git")
        .expect("url");
    r
}

#[test]
fn the_map_says_which_repository_is_in_its_place_which_is_held_there_and_which_is_still_to_bring() {
    let root = scratch("map");
    let home = root.join("platform");
    let dest = root.join("dest");
    fs::create_dir_all(&dest).expect("mkdir");
    let target = home.join("Acme").join("Widget");
    fs::create_dir_all(&target).expect("mkdir");
    let t = Repository::init(&target).expect("init");
    t.remote("origin", "https://github.com/Acme/Widget.git")
        .expect("remote");
    commit(&t, &target, "base.txt", "1\n", 1_000);
    commit(&t, &target, "a1.txt", "x\n", 2_000);
    let same_copy = root.join("old").join("same");
    clone_as_copy(&target, &same_copy);
    let ahead = root.join("old").join("ahead");
    let a = clone_as_copy(&target, &ahead);
    commit(&a, &ahead, "late.txt", "late\n", 3_000);
    drop(a);

    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &root);
    idx.set_homes(&home.to_string_lossy(), &["Acme".to_owned()])
        .expect("homes");
    let p = plan(&idx, &dest).expect("plan");
    let m = organize::map(&idx, &p, &root).expect("map");
    let place = |dir: &Path| {
        m.repos
            .iter()
            .find(|r| r.root.eq_ignore_ascii_case(&dir.to_string_lossy()))
            .map(|r| r.place)
    };
    assert_eq!(place(&target), Some(organize::Place::InPlace), "{m:#?}");
    assert_eq!(place(&same_copy), Some(organize::Place::Held), "{m:#?}");
    assert_eq!(place(&ahead), Some(organize::Place::ToBring), "{m:#?}");
    assert_eq!(m.total, 3);
    let old = m.areas.iter().find(|a| a.name == "old").expect("area");
    assert_eq!(old.total, 2, "{m:#?}");
    assert_eq!(old.by_place["fuera, por traer"], 1);

    // once apply brings the late commit, the copy that had it is held too
    let out = apply(&idx, &p, None, &mut no_events).expect("apply");
    assert!(
        out.projects.iter().all(|r| r.status == ProjectStatus::Done),
        "{out:#?}"
    );
    let p = plan(&idx, &dest).expect("plan");
    let m = organize::map(&idx, &p, &root).expect("map");
    assert_eq!(m.by_place["fuera, por traer"], 0, "{m:#?}");
    assert_eq!(m.by_place["fuera, ya está en su sitio"], 2, "{m:#?}");
}

#[test]
fn a_plan_scoped_to_a_folder_keeps_the_projects_with_a_copy_there_and_all_their_copies() {
    let root = scratch("scoped");
    let (src, elsewhere) = (root.join("b"), root.join("f"));
    // one project with a copy in each folder, another only elsewhere
    let (a, _) = two_copies(&src);
    let far = elsewhere.join("far-copy");
    clone_as_copy(&a, &far);
    let other = elsewhere.join("other");
    fs::create_dir_all(&other).expect("mkdir");
    let o = Repository::init(&other).expect("init");
    o.remote("origin", "https://github.com/Acme/Other.git")
        .expect("remote");
    commit(&o, &other, "o.txt", "o\n", 1_000);
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &root);
    let dest = root.join("dest");
    let p = plan(&idx, &dest).expect("plan");
    assert_eq!(p.items.len(), 2, "{p:#?}");
    let s = organize::scoped(&p, &src);
    assert_eq!(s.items.len(), 1, "{s:#?}");
    let item = &s.items[0];
    assert!(item.key.ends_with("acme/widget"), "{item:#?}");
    // the copy outside the folder still comes with its project
    let roots: Vec<String> = std::iter::once(item.source.to_lowercase())
        .chain(item.copies.iter().map(|c| c.root.to_lowercase()))
        .collect();
    assert!(
        roots.contains(&far.to_string_lossy().to_lowercase()),
        "{roots:?}"
    );
    assert_eq!(s.by_action.values().sum::<usize>(), 1);

    // the plan of the folder alone, which reads only its projects, says the same as the full plan scoped to it
    let u = organize::plan_under(&idx, &dest, &src).expect("plan under");
    assert_eq!(format!("{:?}", u.items), format!("{:?}", s.items));
    assert_eq!(u.by_action, s.by_action);
    assert_eq!(u.by_class, s.by_class);
}

#[test]
fn a_shallow_copy_is_brought_as_a_shallow_repository_and_a_later_plan_finds_it_held() {
    let root = scratch("shallow");
    let full = root.join("full");
    fs::create_dir_all(&full).expect("mkdir");
    let f = Repository::init(&full).expect("init");
    commit(&f, &full, "a.txt", "1\n", 1_000);
    commit(&f, &full, "b.txt", "2\n", 2_000);
    commit(&f, &full, "c.txt", "3\n", 3_000);
    drop(f);
    let url = format!("file:///{}", full.to_string_lossy().replace('\\', "/"));
    let (out, ok) = git_out(&root, &["clone", "-q", "--depth", "1", &url, "copy"]);
    assert!(ok, "{out}");
    let copy = root.join("copy");
    let c = Repository::open(&copy).expect("open");
    assert!(c.is_shallow());
    c.remote_set_url("origin", "https://github.com/Acme/Widget.git")
        .expect("url");
    drop(c);
    fs::remove_dir_all(&full).expect("rm full");

    let dest = root.join("dest");
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &root);
    let p = plan(&idx, &dest).expect("plan");
    let out = apply(&idx, &p, None, &mut no_events).expect("apply");
    assert!(
        out.projects.iter().all(|r| r.status == ProjectStatus::Done),
        "{out:#?}"
    );
    let target = PathBuf::from(p.items[0].target.clone().expect("target"));
    let t = Repository::open(&target).expect("open target");
    // the boundary travels with the history: without it the target's tip names a parent it does not have
    assert!(t.is_shallow(), "the target is not marked shallow");
    let mut walk = t.revwalk().expect("walk");
    walk.push_head().expect("head");
    let commits: Vec<git2::Oid> = walk
        .collect::<Result<_, _>>()
        .expect("every commit readable");
    assert_eq!(commits.len(), 1);
    drop(t);

    let p = plan(&idx, &dest).expect("plan");
    let m = organize::map(&idx, &p, &root).expect("map");
    let place = m
        .repos
        .iter()
        .find(|r| r.root.eq_ignore_ascii_case(&copy.to_string_lossy()))
        .map(|r| r.place);
    assert_eq!(place, Some(organize::Place::Held), "{m:#?}");
}

/// One indexed repository with an origin, so its target is `<dest>/<org>/<repo>`.
fn one_source(src: &Path) {
    let d = src.join("solo");
    fs::create_dir_all(&d).expect("mkdir");
    let r = Repository::init(&d).expect("init");
    r.remote("origin", "https://github.com/Acme/Widget.git")
        .expect("remote");
    commit(&r, &d, "base.txt", "1\n", 1_000);
}

#[cfg(windows)]
#[test]
fn a_target_below_a_junction_out_of_the_destination_is_a_conflict_and_apply_writes_nothing_outside()
{
    let src = scratch("junction-src");
    let dest = scratch("junction-dest");
    let outside = scratch("junction-outside");
    one_source(&src);
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    // the plan made before the link exists says `crear`
    let before = plan(&idx, &dest).expect("plan");
    let item = before
        .items
        .iter()
        .find(|i| i.target.is_some())
        .expect("item");
    assert_eq!(item.action, Action::Create, "{item:?}");
    let target = PathBuf::from(item.target.as_deref().expect("target"));
    let org_dir = target.parent().expect("org folder").to_path_buf();
    assert_ne!(org_dir, dest, "the target is below an org folder");
    let status = std::process::Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(&org_dir)
        .arg(&outside)
        .output()
        .expect("mklink");
    assert!(status.status.success(), "{status:?}");

    let after = plan(&idx, &dest).expect("plan");
    let item = after
        .items
        .iter()
        .find(|i| i.source.ends_with("solo"))
        .expect("item");
    assert_eq!(item.action, Action::Conflict, "{item:?}");
    assert!(
        item.reason.contains("enlace o una unión"),
        "{}",
        item.reason
    );

    // apply given the stale `crear` item: its own check refuses
    let out = apply(&idx, &before, None, &mut no_events).expect("apply");
    let r = out
        .projects
        .iter()
        .find(|r| r.target.is_some())
        .expect("result");
    assert_eq!(r.status, ProjectStatus::Failed, "{out:#?}");
    assert!(
        r.error
            .as_deref()
            .is_some_and(|e| e.contains("enlace o una unión")),
        "{r:?}"
    );
    assert_eq!(
        fs::read_dir(&outside).expect("outside").count(),
        0,
        "nothing may be written outside the destination"
    );
}

#[test]
fn a_target_inside_a_checkout_is_a_conflict_and_apply_writes_nothing_inside_it() {
    let src = scratch("inside-src");
    let dest = scratch("inside-dest");
    one_source(&src);
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    let before = plan(&idx, &dest).expect("plan");
    let item = before
        .items
        .iter()
        .find(|i| i.target.is_some())
        .expect("item");
    assert_eq!(item.action, Action::Create, "{item:?}");
    let target = PathBuf::from(item.target.as_deref().expect("target"));
    let org_dir = target.parent().expect("org folder").to_path_buf();
    assert_ne!(org_dir, dest, "the target is below an org folder");
    fs::create_dir_all(&org_dir).expect("mkdir");
    Repository::init(&org_dir).expect("init checkout");

    let after = plan(&idx, &dest).expect("plan");
    let item = after
        .items
        .iter()
        .find(|i| i.source.ends_with("solo"))
        .expect("item");
    assert_eq!(item.action, Action::Conflict, "{item:?}");
    assert!(item.reason.contains("es un repositorio"), "{}", item.reason);

    let out = apply(&idx, &before, None, &mut no_events).expect("apply");
    let r = out
        .projects
        .iter()
        .find(|r| r.target.is_some())
        .expect("result");
    assert_eq!(r.status, ProjectStatus::Failed, "{out:#?}");
    assert!(
        !target.exists(),
        "no repository may be created inside a checkout"
    );
}

#[test]
fn a_source_whose_folder_lost_its_git_tree_is_not_planned() {
    let src = scratch("moved-src");
    let dest = scratch("moved-dest");
    let moved = scratch("moved-away");
    one_source(&src);
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    let folder = src.join("solo");
    for e in fs::read_dir(&folder).expect("dir").flatten() {
        fs::rename(e.path(), moved.join(e.file_name())).expect("move out");
    }
    assert!(folder.exists(), "the folder stays, empty");
    let p = plan(&idx, &dest).expect("plan");
    assert!(
        p.items.iter().all(|i| !i.source.ends_with("solo")),
        "{:#?}",
        p.items
    );
    apply(&idx, &p, None, &mut no_events).expect("apply returns Ok");
}

#[test]
fn a_source_indexed_before_it_broke_is_planned_once() {
    let src = scratch("broken180-row-src");
    let dest = scratch("broken180-row-dest");
    let dir = src.join("broken");
    let (r, c) = chain(&dir);
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    // it breaks after that scan, and a second scan records it as unreadable beside the row it already has
    r.set_head_detached(c[2]).expect("detach");
    let lost = commit(&r, &dir, "lost.txt", "x\n", 9_000);
    drop(r);
    remove_object(&dir, lost);
    scan(&mut idx, &src);
    assert_eq!(idx.unreadable().expect("unreadable").len(), 1);

    let p = plan(&idx, &dest).expect("plan");
    let placed: Vec<_> = p.items.iter().filter(|i| i.target.is_some()).collect();
    assert_eq!(placed.len(), 1, "{p:#?}");
}

#[test]
fn a_repository_found_broken_in_the_destination_is_not_copied_to_a_second_place() {
    let dest = scratch("broken180-home-dest");
    let dir = dest.join("acme").join("broken");
    detached_on_nothing(&dir);
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &dest);
    assert_eq!(idx.unreadable().expect("unreadable").len(), 1);

    let p = plan(&idx, &dest).expect("plan");
    let item = &p.items[0];
    assert_eq!(
        (item.action, item.target.as_deref()),
        (Action::Recoverable, None),
        "{item:#?}"
    );
}

#[test]
fn a_source_whose_head_resolves_but_lost_older_history_is_not_said_to_have_a_broken_head() {
    let src = scratch("broken180-history-src");
    let dest = scratch("broken180-history-dest");
    let dir = src.join("broken");
    // HEAD on the third commit, the first one gone; `whole` is a branch of its own with all its history
    let (r, c) = chain(&dir);
    let sig = Signature::new("t", "t@example.invalid", &Time::new(5_000, 0)).expect("sig");
    let tree = r.find_commit(c[1]).expect("c2").tree().expect("tree");
    let own = r.commit(None, &sig, &sig, "own", &tree, &[]).expect("own");
    r.reference("refs/heads/whole", own, false, "t")
        .expect("ref");
    drop(tree);
    drop(r);
    remove_object(&dir, c[0]);
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    // it is indexed since BUG-188: the plan still says that part of its history is missing
    assert!(idx.unreadable().expect("unreadable").is_empty());

    let p = plan(&idx, &dest).expect("plan");
    let item = &p.items[0];
    assert_eq!(item.action, Action::Create, "{item:#?}");
    assert!(
        item.reason.contains("le falta parte de su historia"),
        "{item:#?}"
    );
    let out = apply(&idx, &p, None, &mut no_events).expect("apply");
    assert_eq!(out.projects[0].status, ProjectStatus::Done, "{out:#?}");
    let target = PathBuf::from(item.target.as_deref().expect("target"));
    assert_eq!(
        branches(&Repository::open(&target).expect("open target")),
        vec!["whole".to_owned()]
    );
    assert!(
        !out.projects[0]
            .conflicts
            .iter()
            .any(|n| n.contains("HEAD de ")),
        "{out:#?}"
    );
}

/// BUG-189: the target has the tip of the source and not what comes before it.
#[test]
fn a_source_is_not_releasable_while_its_target_has_the_history_cut() {
    let src = scratch("cut189-src");
    let dest = scratch("cut189-dest");
    let dir = src.join("whole");
    let (_, c) = chain(&dir);
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    let p = plan(&idx, &dest).expect("plan");
    let target = PathBuf::from(p.items[0].target.as_deref().expect("target"));
    let out = apply(&idx, &p, None, &mut no_events).expect("apply");
    assert_eq!(out.projects[0].status, ProjectStatus::Done, "{out:#?}");
    let p = plan(&idx, &dest).expect("plan");
    let rel = organize::release(&idx, &p, &src).expect("release");
    assert!(rel.releasable, "a whole target: {rel:#?}");

    fs::write(target.join(".git").join("shallow"), format!("{}\n", c[2])).expect("shallow");
    let rel = organize::release(&idx, &p, &src).expect("release");
    assert!(!rel.releasable, "{rel:#?}");
    assert_eq!(rel.repos[0].state, organize::RepoState::Missing, "{rel:#?}");
    assert!(
        rel.repos[0].missing[0].contains("tiene la historia recortada"),
        "{rel:#?}"
    );
}

/// Copies a folder with everything in it, `.git` included.
fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("mkdir");
    for e in fs::read_dir(from).expect("dir").flatten() {
        let target = to.join(e.file_name());
        if e.path().is_dir() {
            copy_tree(&e.path(), &target);
        } else {
            fs::copy(e.path(), target).expect("copy");
        }
    }
}

/// BUG-189 without the mark: the target is cut two below its tip and nothing says so.
#[test]
fn a_source_is_not_releasable_while_its_target_is_cut_without_a_mark() {
    let src = scratch("unmarked189-src");
    let dest = scratch("unmarked189-dest");
    let dir = src.join("whole");
    fs::create_dir_all(&dir).expect("mkdir");
    let r = Repository::init(&dir).expect("init");
    commit(&r, &dir, "a.txt", "1\n", 1_000);
    let c2 = commit(&r, &dir, "b.txt", "2\n", 2_000);
    commit(&r, &dir, "c.txt", "3\n", 3_000);
    commit(&r, &dir, "d.txt", "4\n", 4_000);
    drop(r);
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    let p = plan(&idx, &dest).expect("plan");
    let target = PathBuf::from(p.items[0].target.as_deref().expect("target"));
    // loose objects, so that one of them can be taken away
    copy_tree(&dir, &target);
    let p = plan(&idx, &dest).expect("plan");
    let rel = organize::release(&idx, &p, &src).expect("release");
    assert!(rel.releasable, "a whole target: {rel:#?}");

    remove_object(&target, c2);
    let rel = organize::release(&idx, &p, &src).expect("release");
    assert!(!rel.releasable, "{rel:#?}");
    assert_eq!(rel.repos[0].state, organize::RepoState::Missing, "{rel:#?}");
    assert!(
        rel.repos[0].missing[0].contains("tiene la historia recortada")
            && rel.repos[0].missing[0].contains("git fetch --refetch origin"),
        "{rel:#?}"
    );
}

/// BUG-188: a source cut without a mark is indexed now, so apply meets it: the branch without its history is named
/// and not brought, and the source is not released.
#[test]
fn a_source_cut_without_a_mark_brings_its_whole_branches_and_names_the_other() {
    let src = scratch("cutsrc188-src");
    let dest = scratch("cutsrc188-dest");
    let dir = src.join("whole");
    let (r, c) = chain(&dir);
    let cut = r.head().expect("head").name().expect("name").to_owned();
    drop(r);
    remove_object(&dir, c[1]);
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    assert!(idx.unreadable().expect("unreadable").is_empty());

    let p = plan(&idx, &dest).expect("plan");
    assert_eq!(p.items[0].action, Action::Create, "{p:#?}");
    let out = apply(&idx, &p, None, &mut no_events).expect("apply");
    assert!(
        out.projects[0]
            .conflicts
            .iter()
            .any(|n| n.starts_with(&cut) && n.contains("no tiene toda su historia")),
        "{out:#?}"
    );
    let target = PathBuf::from(p.items[0].target.as_deref().expect("target"));
    assert_eq!(
        branches(&Repository::open(&target).expect("open target")),
        vec!["side".to_owned()]
    );
    let p = plan(&idx, &dest).expect("plan");
    let rel = organize::release(&idx, &p, &src).expect("release");
    assert!(!rel.releasable, "{rel:#?}");
}

/// BUG-190: a repository in its place is source and target at once; its uncommitted work is already there.
#[test]
fn a_repository_in_its_place_gets_no_branch_of_its_own_uncommitted_work() {
    let dest = scratch("own190-dest");
    let home = dest.join("me").join("tool");
    fs::create_dir_all(&home).expect("mkdir");
    let r = Repository::init(&home).expect("init");
    commit(&r, &home, "a.txt", "1\n", 1_000);
    r.remote("origin", "https://github.com/me/tool")
        .expect("remote");
    fs::write(home.join("new.txt"), "mine\n").expect("write");
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &dest);
    let p = plan(&idx, &dest).expect("plan");
    assert_eq!(p.items.len(), 1, "{p:#?}");
    assert_eq!(p.items[0].action, Action::Present, "{:#?}", p.items[0]);
    assert!(wip_adds(&p).is_empty(), "{:#?}", p.items[0]);

    // the work of another copy of it still comes
    let src = scratch("own190-src");
    let copy = src.join("tool");
    drop(Repository::clone(&home.to_string_lossy(), &copy).expect("clone"));
    let c = Repository::open(&copy).expect("open");
    c.remote_set_url("origin", "https://github.com/me/tool")
        .expect("remote");
    fs::write(copy.join("other.txt"), "theirs\n").expect("write");
    scan(&mut idx, &src);
    let p = plan(&idx, &dest).expect("plan");
    assert_eq!(p.items[0].action, Action::AddBranches, "{:#?}", p.items[0]);
    assert_eq!(p.items[0].branches.len(), 1, "{:#?}", p.items[0]);
    assert!(
        organize_same(&p.items[0].branches[0].source, &copy),
        "{:#?}",
        p.items[0]
    );
}

fn organize_same(a: &str, b: &Path) -> bool {
    a.replace('/', "\\").to_lowercase() == b.to_string_lossy().replace('/', "\\").to_lowercase()
}

// ---- BUG-192: a commit only a detached HEAD holds (R-15a) ----

/// Detaches `HEAD` where it is and adds a commit no branch reaches.
fn detach_and_commit(repo: &Repository, dir: &Path, file: &str, secs: i64) -> git2::Oid {
    let tip = repo.head().expect("head").peel_to_commit().expect("c").id();
    repo.set_head_detached(tip).expect("detach");
    commit(repo, dir, file, "only HEAD\n", secs)
}

/// A repository at `dir` with `origin` Acme/Widget and one commit, the same id wherever it is made.
fn widget(dir: &Path) -> Repository {
    fs::create_dir_all(dir).expect("mkdir");
    let r = Repository::init(dir).expect("init");
    r.remote("origin", "https://github.com/Acme/Widget.git")
        .expect("remote");
    commit(&r, dir, "base.txt", "1\n", 1_000);
    r
}

fn all_adds(p: &organize::Plan) -> Vec<String> {
    p.items
        .iter()
        .flat_map(|i| &i.branches)
        .map(|a| a.name.clone())
        .collect()
}

fn head_adds(p: &organize::Plan) -> Vec<String> {
    p.items
        .iter()
        .flat_map(|i| &i.branches)
        .filter(|a| a.kind == organize::AddKind::Head)
        .map(|a| a.name.clone())
        .collect()
}

/// Applies the plan of `src` into `dest` and asserts that `lost` arrives under the one planned ref, that a
/// second plan adds nothing and that `src` can then be let go.
fn brings(idx: &Index, src: &Path, dest: &Path, suffix: &str, lost: git2::Oid) {
    let p = plan(idx, dest).expect("plan");
    let names = all_adds(&p);
    assert_eq!(names.len(), 1, "{p:#?}");
    assert!(
        names[0].starts_with("copia/") && names[0].ends_with(suffix),
        "{names:?}"
    );
    let rel = organize::release(idx, &p, src).expect("release");
    assert!(!rel.releasable, "{rel:#?}");
    let out = apply(idx, &p, None, &mut no_events).expect("apply");
    assert!(
        out.projects.iter().all(|x| x.status == ProjectStatus::Done),
        "{out:#?}"
    );
    let target = Repository::open(dest.join("Acme").join("Widget")).expect("open");
    assert_eq!(
        target
            .find_reference(&format!("refs/heads/{}", names[0]))
            .expect("the head ref")
            .target(),
        Some(lost),
        "{:?}",
        branches(&target)
    );
    let again = plan(idx, dest).expect("plan");
    assert!(
        again.items.iter().all(|i| i.branches.is_empty()),
        "{again:#?}"
    );
    let rel = organize::release(idx, &again, src).expect("release");
    assert!(rel.releasable, "{rel:#?}");
}

#[test]
fn a_commit_only_a_detached_head_holds_reaches_an_existing_target_that_lacks_it() {
    let src = scratch("head192-exist-src");
    let dest = scratch("head192-exist-dest");
    let tool = src.join("tool");
    let lost = detach_and_commit(&widget(&tool), &tool, "lost.txt", 2_000);
    drop(widget(&dest.join("Acme").join("Widget")));
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);

    let p = plan(&idx, &dest).expect("plan");
    assert_eq!(p.items[0].action, Action::AddBranches, "{p:#?}");
    let rel = organize::release(&idx, &p, &src).expect("release");
    assert!(
        rel.repos[0]
            .missing
            .iter()
            .any(|m| m.ends_with("/head (HEAD suelta)")),
        "{rel:#?}"
    );
    brings(&idx, &src, &dest, "/head", lost);
}

#[test]
fn a_commit_only_a_detached_head_holds_reaches_a_new_target() {
    let src = scratch("head192-new-src");
    let dest = scratch("head192-new-dest");
    let tool = src.join("tool");
    let lost = detach_and_commit(&widget(&tool), &tool, "lost.txt", 2_000);
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    brings(&idx, &src, &dest, "/head", lost);
}

#[test]
fn a_commit_only_the_detached_head_of_another_copy_holds_is_brought() {
    let src = scratch("head192-copy-src");
    let dest = scratch("head192-copy-dest");
    let (a, b) = (src.join("a"), src.join("b-copy"));
    let ra = widget(&a);
    commit(&ra, &a, "a1.txt", "x\n", 2_000);
    commit(&ra, &a, "a2.txt", "x\n", 3_000);
    let lost = detach_and_commit(&widget(&b), &b, "lost.txt", 2_500);
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);

    let p = plan(&idx, &dest).expect("plan");
    assert!(organize_same(&p.items[0].source, &a), "{p:#?}");
    assert!(
        !p.items[0]
            .branches
            .iter()
            .any(|x| x.source_ref.as_deref() == Some("refs/heads/HEAD")),
        "{p:#?}"
    );
    brings(&idx, &src, &dest, "/head", lost);
}

#[test]
fn a_detached_head_a_branch_or_a_tag_reaches_adds_nothing() {
    let src = scratch("head192-reached-src");
    let dest = scratch("head192-reached-dest");
    let by_branch = src.join("by-branch");
    let r = widget(&by_branch);
    let tip = r.head().expect("head").target().expect("tip");
    r.set_head_detached(tip).expect("detach");
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    let p = plan(&idx, &dest).expect("plan");
    assert_eq!(p.items[0].action, Action::Create, "{p:#?}");
    assert!(head_adds(&p).is_empty(), "{p:#?}");

    // a commit only a tag and HEAD reach: the new target mirrors the tag
    let tagged = detach_and_commit(&r, &by_branch, "tagged.txt", 2_000);
    r.reference("refs/tags/v1", tagged, false, "t")
        .expect("tag");
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    let p = plan(&idx, &dest).expect("plan");
    assert!(head_adds(&p).is_empty(), "{p:#?}");

    // over an existing target only its branches count
    drop(widget(&dest.join("Acme").join("Widget")));
    let p = plan(&idx, &dest).expect("plan");
    assert_eq!(head_adds(&p).len(), 1, "{p:#?}");
}

#[test]
fn a_head_name_held_by_another_commit_takes_the_next_free_one() {
    let src = scratch("head192-name-src");
    let dest = scratch("head192-name-dest");
    let tool = src.join("tool");
    let lost = detach_and_commit(&widget(&tool), &tool, "lost.txt", 2_000);
    let target = dest.join("Acme").join("Widget");
    let t = widget(&target);
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    let first = head_adds(&plan(&idx, &dest).expect("plan"))
        .pop()
        .expect("a head add");
    let base = t.head().expect("head").peel_to_commit().expect("c");
    // another commit than the source's holds the name
    let other = {
        let sig = Signature::new("t", "t@example.invalid", &Time::new(3_000, 0)).expect("sig");
        let tree = base.tree().expect("tree");
        t.commit(None, &sig, &sig, "other", &tree, &[&base])
            .expect("commit")
    };
    t.reference(&format!("refs/heads/{first}"), other, false, "t")
        .expect("ref");

    let p = plan(&idx, &dest).expect("plan");
    assert_eq!(head_adds(&p), vec![format!("{first}-1")], "{p:#?}");
    apply(&idx, &p, None, &mut no_events).expect("apply");
    let at = |n: &str| {
        t.find_reference(&format!("refs/heads/{n}"))
            .expect("ref")
            .target()
    };
    assert_eq!(at(&first), Some(other), "left alone");
    assert_eq!(at(&format!("{first}-1")), Some(lost));
    let again = plan(&idx, &dest).expect("plan");
    assert!(head_adds(&again).is_empty(), "{again:#?}");
}

#[test]
fn a_source_branch_called_head_keeps_its_name_and_the_detached_commit_takes_the_next() {
    let src = scratch("head192-branch-src");
    let dest = scratch("head192-branch-dest");
    let (a, b) = (src.join("a"), src.join("b-copy"));
    let ra = widget(&a);
    commit(&ra, &a, "a1.txt", "x\n", 2_000);
    commit(&ra, &a, "a2.txt", "x\n", 3_000);
    commit(&ra, &a, "a3.txt", "x\n", 4_000);
    let rb = widget(&b);
    let base = rb.head().expect("head").peel_to_commit().expect("c");
    rb.branch("head", &base, false).expect("branch");
    rb.set_head("refs/heads/head").expect("set head");
    let on_branch = commit(&rb, &b, "branch.txt", "x\n", 2_100);
    rb.set_head_detached(base.id()).expect("detach");
    let lost = commit(&rb, &b, "lost.txt", "x\n", 2_200);
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);

    let p = plan(&idx, &dest).expect("plan");
    let names = head_adds(&p);
    assert!(names.len() == 1 && names[0].ends_with("/head-1"), "{p:#?}");
    apply(&idx, &p, None, &mut no_events).expect("apply");
    let t = Repository::open(dest.join("Acme").join("Widget")).expect("open");
    let at = |n: &str| {
        t.find_reference(&format!("refs/heads/{n}"))
            .expect("ref")
            .target()
    };
    assert_eq!(at(&names[0]), Some(lost));
    assert_eq!(at(names[0].trim_end_matches("-1")), Some(on_branch));
}

#[test]
fn a_repository_in_its_place_gets_no_branch_for_its_detached_head() {
    let dest = scratch("head192-own-dest");
    let home = dest.join("Acme").join("Widget");
    detach_and_commit(&widget(&home), &home, "mine.txt", 2_000);
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &dest);
    let p = plan(&idx, &dest).expect("plan");
    assert_eq!(p.items.len(), 1, "{p:#?}");
    assert_eq!(p.items[0].action, Action::Present, "{p:#?}");
    assert!(p.items[0].branches.is_empty(), "{p:#?}");
}

#[test]
fn a_linked_worktree_with_a_detached_head_is_not_a_source_of_its_own() {
    let src = scratch("head192-wt-src");
    let dest = scratch("head192-wt-dest");
    let main = src.join("main");
    let r = widget(&main);
    let wt = src.join("wt");
    r.worktree("wt", &wt, None).expect("worktree");
    detach_and_commit(
        &Repository::open(&wt).expect("open"),
        &wt,
        "linked.txt",
        2_000,
    );
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    let p = plan(&idx, &dest).expect("plan");
    assert!(head_adds(&p).is_empty(), "{p:#?}");
    assert!(
        p.items
            .iter()
            .any(|i| i.class == organize::Class::LinkedWorktree && i.action == Action::Skip),
        "{p:#?}"
    );
}

#[test]
fn a_reftable_copy_is_left_out_and_the_other_copies_still_go() {
    let src = scratch("rtsrc-src");
    let dest = scratch("rtsrc-dest");
    let (a, b) = two_copies(&src);
    let (_, ok) = git_out(&b, &["refs", "migrate", "--ref-format=reftable"]);
    if !ok {
        eprintln!("skipped: this git cannot make a reftable repository");
        return;
    }
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);

    let p = plan(&idx, &dest).expect("plan");
    let taken = p
        .items
        .iter()
        .find(|i| i.target.is_some())
        .expect("the normal copy is planned");
    assert!(organize_same(&taken.source, &a), "{p:#?}");
    assert!(
        taken.copies.is_empty() && taken.branches.is_empty(),
        "{p:#?}"
    );
    let left = p
        .items
        .iter()
        .find(|i| organize_same(&i.source, &b))
        .expect("the reftable copy is named");
    assert_eq!(left.action, Action::Skip, "{p:#?}");
    assert!(left.reason.contains("reftable"), "{p:#?}");
    let out = apply(&idx, &p, None, &mut no_events).expect("apply");
    assert!(
        out.projects
            .iter()
            .all(|x| x.status != ProjectStatus::Failed),
        "{out:#?}"
    );
    let again = plan(&idx, &dest).expect("plan");
    let rel = organize::release(&idx, &again, &b).expect("release");
    assert!(!rel.releasable, "{rel:#?}");
    assert_eq!(rel.repos[0].state, organize::RepoState::Unknown, "{rel:#?}");
    assert!(
        rel.repos[0].missing.iter().any(|m| m.contains("reftable")),
        "{rel:#?}"
    );
}

// ---- BUG-193: the canonical copy's stashes (R-15) and a linked worktree's detached HEAD ----

/// Changes `base.txt` and stashes it.
fn stash(repo: &mut Repository, dir: &Path, text: &str) -> git2::Oid {
    fs::write(dir.join("base.txt"), text).expect("write");
    let sig = Signature::new("t", "t@example.invalid", &Time::new(5_000, 0)).expect("sig");
    repo.stash_save(&sig, "wip", None).expect("stash")
}

#[test]
fn the_stash_of_a_canonical_copy_reaches_a_new_target() {
    let src = scratch("stash193-new-src");
    let dest = scratch("stash193-new-dest");
    let tool = src.join("tool");
    let lost = stash(&mut widget(&tool), &tool, "stashed\n");
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    brings(&idx, &src, &dest, "/stash-0", lost);
}

#[test]
fn the_stash_of_a_canonical_copy_reaches_an_existing_target_that_lacks_it() {
    let src = scratch("stash193-exist-src");
    let dest = scratch("stash193-exist-dest");
    let tool = src.join("tool");
    let lost = stash(&mut widget(&tool), &tool, "stashed\n");
    drop(widget(&dest.join("Acme").join("Widget")));
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    let p = plan(&idx, &dest).expect("plan");
    assert_eq!(p.items[0].action, Action::AddBranches, "{p:#?}");
    let rel = organize::release(&idx, &p, &src).expect("release");
    assert!(
        rel.repos[0]
            .missing
            .iter()
            .any(|m| m.ends_with("/stash-0 (stash)")),
        "{rel:#?}"
    );
    brings(&idx, &src, &dest, "/stash-0", lost);
}

#[test]
fn a_stash_name_held_by_another_commit_takes_the_next_free_one() {
    let src = scratch("stash193-name-src");
    let dest = scratch("stash193-name-dest");
    let tool = src.join("tool");
    let mut r = widget(&tool);
    let first = stash(&mut r, &tool, "first\n");
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    let name = all_adds(&plan(&idx, &dest).expect("plan"))
        .pop()
        .expect("a stash add");
    let p = plan(&idx, &dest).expect("plan");
    apply(&idx, &p, None, &mut no_events).expect("apply");

    // the list shifts: the new stash is now stash-0, the one already brought stash-1
    let second = stash(&mut r, &tool, "second\n");
    scan(&mut idx, &src);
    let p = plan(&idx, &dest).expect("plan");
    assert_eq!(all_adds(&p), vec![format!("{name}-1")], "{p:#?}");
    let rel = organize::release(&idx, &p, &src).expect("release");
    assert!(!rel.releasable, "{rel:#?}");
    apply(&idx, &p, None, &mut no_events).expect("apply");
    let t = Repository::open(dest.join("Acme").join("Widget")).expect("open");
    let at = |n: &str| {
        t.find_reference(&format!("refs/heads/{n}"))
            .expect("ref")
            .target()
    };
    assert_eq!(at(&name), Some(first), "left alone");
    assert_eq!(at(&format!("{name}-1")), Some(second));
    let again = plan(&idx, &dest).expect("plan");
    assert!(all_adds(&again).is_empty(), "{again:#?}");
    let rel = organize::release(&idx, &again, &src).expect("release");
    assert!(rel.releasable, "{rel:#?}");
}

#[test]
fn a_repository_in_its_place_gets_no_branch_for_its_stash() {
    let dest = scratch("stash193-own-dest");
    let home = dest.join("Acme").join("Widget");
    stash(&mut widget(&home), &home, "stashed\n");
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &dest);
    let p = plan(&idx, &dest).expect("plan");
    assert_eq!(p.items.len(), 1, "{p:#?}");
    assert_eq!(p.items[0].action, Action::Present, "{p:#?}");
    assert!(p.items[0].branches.is_empty(), "{p:#?}");
}

/// A repository `main` with a linked worktree `wt`, both under `src`; `work` acts on the worktree before the scan.
fn linked_release(name: &str, work: impl FnOnce(&Repository, &Path)) -> organize::Release {
    let src = scratch(&format!("{name}-src"));
    let dest = scratch(&format!("{name}-dest"));
    let r = widget(&src.join("main"));
    let wt = src.join("wt");
    r.worktree("wt", &wt, None).expect("worktree");
    work(&Repository::open(&wt).expect("open"), &wt);
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    let p = plan(&idx, &dest).expect("plan");
    organize::release(&idx, &p, &wt).expect("release")
}

#[test]
fn a_linked_worktree_whose_detached_head_has_its_own_commit_is_not_releasable() {
    let mut lost = None;
    let rel = linked_release("wt193-own", |w, dir| {
        lost = Some(detach_and_commit(w, dir, "linked.txt", 2_000));
    });
    assert!(!rel.releasable, "{rel:#?}");
    assert_eq!(rel.repos[0].state, organize::RepoState::Missing, "{rel:#?}");
    let short: String = lost.expect("commit").to_string().chars().take(10).collect();
    assert!(
        rel.repos[0].missing.iter().any(|m| m.contains(&short)),
        "{rel:#?}"
    );
}

#[test]
fn a_linked_worktree_detached_at_a_commit_of_a_branch_stays_releasable() {
    let rel = linked_release("wt193-branch", |w, _| {
        let tip = w.head().expect("head").target().expect("tip");
        w.set_head_detached(tip).expect("detach");
    });
    assert!(rel.releasable, "{rel:#?}");
}

/// BUG-197: the commits of a linked worktree live in its main repository.
#[test]
fn a_repository_whose_linked_worktree_is_elsewhere_is_not_releasable_without_it() {
    let src = scratch("wt197-src");
    let dest = scratch("wt197-dest");
    let main = src.join("main");
    let r = widget(&main);
    let wt = src.join("wt");
    r.worktree("wt", &wt, None).expect("worktree");
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    let p = plan(&idx, &dest).expect("plan");
    apply(&idx, &p, None, &mut no_events).expect("apply");
    let p = plan(&idx, &dest).expect("plan");

    let alone = organize::release(&idx, &p, &main).expect("release");
    assert!(!alone.releasable, "{alone:#?}");
    assert!(
        alone.repos[0]
            .missing
            .iter()
            .any(|m| m.contains("tiene worktrees fuera de su carpeta")),
        "{alone:#?}"
    );
    // both go at once: the worktree is judged on its own, and has nothing of its own
    let both = organize::release(&idx, &p, &src).expect("release");
    assert!(both.releasable, "{both:#?}");
}

// ---- BUG-194 (a): `release` asks git what the target holds, as `keep` does ----

/// A commit on top of `HEAD` that no branch reaches; `HEAD` stays where it is.
fn loose_commit(repo: &Repository) -> git2::Oid {
    let base = repo.head().expect("head").peel_to_commit().expect("c");
    let sig = Signature::new("t", "t@example.invalid", &Time::new(3_000, 0)).expect("sig");
    let tree = base.tree().expect("tree");
    repo.commit(None, &sig, &sig, "tagged", &tree, &[&base])
        .expect("commit")
}

/// `src/tool` and, at `dest/Acme/Widget`, a target made before any tag, both with the same one commit.
fn tool_and_target(name: &str) -> (PathBuf, PathBuf, Repository, Index) {
    let src = scratch(&format!("{name}-src"));
    let dest = scratch(&format!("{name}-dest"));
    let r = widget(&src.join("tool"));
    drop(widget(&dest.join("Acme").join("Widget")));
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    (src, dest, r, idx)
}

fn release_of(idx: &Index, src: &Path, dest: &Path) -> organize::Release {
    let p = plan(idx, dest).expect("plan");
    assert_eq!(p.items[0].action, Action::Present, "{p:#?}");
    organize::release(idx, &p, src).expect("release")
}

#[test]
fn a_commit_only_a_tag_reaches_is_missing_and_the_tag_is_named() {
    let (src, dest, r, idx) = tool_and_target("tag194");
    let tagged = loose_commit(&r);
    r.reference("refs/tags/v1", tagged, false, "t")
        .expect("tag");

    let rel = release_of(&idx, &src, &dest);
    assert!(!rel.releasable, "{rel:#?}");
    assert_eq!(rel.repos[0].state, organize::RepoState::Missing, "{rel:#?}");
    assert!(
        rel.repos[0]
            .missing
            .iter()
            .any(|m| m.ends_with("no tiene: v1")),
        "{rel:#?}"
    );

    r.find_reference("refs/tags/v1")
        .expect("v1")
        .delete()
        .expect("delete");
    let rel = release_of(&idx, &src, &dest);
    assert!(rel.releasable, "{rel:#?}");
}

#[test]
fn an_annotated_tag_is_held_when_the_target_reaches_its_commit_as_keep_says() {
    let (src, dest, r, idx) = tool_and_target("annotated194");
    let sig = Signature::new("t", "t@example.invalid", &Time::new(3_000, 0)).expect("sig");
    let base = r.head().expect("head").target().expect("tip");
    let tag = |name: &str, at: git2::Oid| {
        let object = r.find_object(at, None).expect("object");
        r.tag(name, &object, &sig, "a release", false).expect("tag");
    };
    // the target has the commit and not the tag's own object: held, the reference is peeled to the commit
    tag("v2", base);
    let rel = release_of(&idx, &src, &dest);
    assert!(rel.releasable, "{rel:#?}");

    tag("v3", loose_commit(&r));
    let rel = release_of(&idx, &src, &dest);
    assert!(!rel.releasable, "{rel:#?}");
    assert!(
        rel.repos[0]
            .missing
            .iter()
            .any(|m| m.ends_with("no tiene: v3")),
        "{rel:#?}"
    );
}

// ---- BUG-195: a repository with no commit is held only when the target has its files ----

#[test]
fn a_repository_with_no_commit_is_releasable_only_while_the_target_has_its_files() {
    let src = scratch("unborn195-src");
    let dest = scratch("unborn195-dest");
    let loose = src.join("loose");
    fs::create_dir_all(&loose).expect("mkdir");
    Repository::init(&loose).expect("init");
    fs::write(loose.join("a.txt"), "1\n").expect("write");
    fs::write(loose.join(".gitignore"), "*.log\n").expect("write");
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    let p = plan(&idx, &dest).expect("plan");
    apply(&idx, &p, None, &mut no_events).expect("apply");
    let p = plan(&idx, &dest).expect("plan");
    assert_eq!(p.items[0].action, Action::Present, "{p:#?}");
    // an ignored file is named apart and does not block
    fs::write(loose.join("build.log"), "x\n").expect("write");
    let rel = organize::release(&idx, &p, &src).expect("release");
    assert!(rel.releasable, "{rel:#?}");

    fs::write(loose.join("a.txt"), "2\n").expect("write");
    fs::write(loose.join("new.txt"), "new\n").expect("write");
    let rel = organize::release(&idx, &p, &src).expect("release");
    assert!(!rel.releasable, "{rel:#?}");
    assert_eq!(rel.repos[0].state, organize::RepoState::Missing, "{rel:#?}");
    assert!(
        rel.repos[0]
            .missing
            .iter()
            .any(|m| m.ends_with("no tiene su trabajo sin commit: a.txt, new.txt")),
        "{rel:#?}"
    );
}

// ---- BUG-198: the HEAD of every worktree record is a tip the target must hold ----

/// `src/tool`, applied to `dest/Acme/Widget`, with a linked worktree `wt` whose folder is then moved out of `src`.
/// With `lose`, the worktree first gets a commit that only its detached `HEAD` holds, which is returned.
fn moved_worktree(
    name: &str,
    lose: bool,
) -> (PathBuf, PathBuf, Index, organize::Plan, Option<git2::Oid>) {
    let src = scratch(&format!("{name}-src"));
    let dest = scratch(&format!("{name}-dest"));
    let away = scratch(&format!("{name}-away"));
    let r = widget(&src.join("tool"));
    drop(widget(&dest.join("Acme").join("Widget")));
    let wt = src.join("wt");
    r.worktree("wt", &wt, None).expect("worktree");
    let lost = lose.then(|| {
        let w = Repository::open(&wt).expect("open");
        detach_and_commit(&w, &wt, "loose.txt", 2_000)
    });
    fs::rename(&wt, away.join("wt")).expect("move");
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    let p = plan(&idx, &dest).expect("plan");
    apply(&idx, &p, None, &mut no_events).expect("apply");
    let p = plan(&idx, &dest).expect("plan");
    (src, dest, idx, p, lost)
}

/// Asserts that neither `keep` nor `release` lets `src` go, and that both say `words`.
fn assert_both_hold(idx: &Index, p: &organize::Plan, src: &Path, dest: &Path, words: &str) {
    let k = organize::keep(idx, src, dest, 1_800_000_000, false).expect("keep");
    assert_eq!(k.repos[0].verdict, organize::Fate::Waits, "{:#?}", k.repos);
    assert!(
        k.repos[0].why.iter().any(|w| w.contains(words)),
        "{:#?}",
        k.repos
    );
    let rel = organize::release(idx, p, src).expect("release");
    assert!(!rel.releasable, "{rel:#?}");
    assert!(
        rel.repos[0].missing.iter().any(|m| m.contains(words)),
        "{rel:#?}"
    );
}

/// Asserts that both `keep` and `release` let `src` go.
fn assert_both_let_go(idx: &Index, p: &organize::Plan, src: &Path, dest: &Path) {
    let k = organize::keep(idx, src, dest, 1_800_000_000, false).expect("keep");
    assert_eq!(k.repos[0].verdict, organize::Fate::Goes, "{:#?}", k.repos);
    let rel = organize::release(idx, p, src).expect("release");
    assert!(rel.releasable, "{rel:#?}");
}

#[test]
fn a_moved_worktrees_own_commit_holds_its_repository_until_a_branch_of_the_target_has_it() {
    let (src, dest, idx, p, lost) = moved_worktree("wt198-lost", true);
    assert_both_hold(&idx, &p, &src, &dest, "no tiene: HEAD del worktree wt");

    let tool = src.join("tool");
    let r = Repository::open(&tool).expect("open");
    let mut saved = r
        .reference("refs/heads/saved", lost.expect("commit"), false, "t")
        .expect("branch");
    Repository::open(dest.join("Acme").join("Widget"))
        .expect("target")
        .remote_anonymous(tool.to_str().expect("path"))
        .expect("remote")
        .fetch(&["refs/heads/saved:refs/heads/saved"], None, None)
        .expect("fetch");
    saved.delete().expect("delete");
    assert_both_let_go(&idx, &p, &src, &dest);
}

#[test]
fn a_moved_worktree_on_a_branch_does_not_hold_its_repository() {
    let (src, dest, idx, p, _) = moved_worktree("wt198-branch", false);
    assert_both_let_go(&idx, &p, &src, &dest);
}

#[test]
fn a_worktree_record_git_does_not_list_still_holds_its_commit() {
    let (src, dest, idx, p, _) = moved_worktree("wt198-unlisted", true);
    fs::remove_file(src.join("tool/.git/worktrees/wt/commondir")).expect("remove");
    assert_both_hold(&idx, &p, &src, &dest, "no tiene: HEAD del worktree wt");
}

#[test]
fn a_worktree_record_whose_head_cannot_be_read_holds_its_repository() {
    let (src, dest, idx, p, _) = moved_worktree("wt198-unread", false);
    assert_both_let_go(&idx, &p, &src, &dest);
    let head = src.join("tool/.git/worktrees/wt/HEAD");
    fs::remove_file(&head).expect("remove");
    fs::create_dir(&head).expect("a folder where the file was");
    assert_both_hold(&idx, &p, &src, &dest, "el HEAD del worktree wt es ilegible");

    // a short id is not a commit: nothing is guessed from it
    fs::remove_dir(&head).expect("remove");
    fs::write(&head, "abc123\n").expect("write");
    assert_both_hold(
        &idx,
        &p,
        &src,
        &dest,
        "el HEAD del worktree wt no es una rama ni un commit",
    );
}

// ---- BUG-194 (b): a commit only a tag of the source reaches comes to an existing target ----

/// Every tag reference of `repo` with what it points at, by name.
fn tag_refs(repo: &Repository) -> Vec<(String, git2::Oid)> {
    let mut v: Vec<(String, git2::Oid)> = repo
        .references_glob("refs/tags/*")
        .expect("tags")
        .flatten()
        .filter_map(|r| Some((r.name()?.to_owned(), r.target()?)))
        .collect();
    v.sort();
    v
}

/// A commit over `HEAD` that no reference names, told apart by `message`.
fn unnamed_commit(repo: &Repository, message: &str) -> git2::Oid {
    let base = repo.head().expect("head").peel_to_commit().expect("c");
    let sig = Signature::new("t", "t@example.invalid", &Time::new(3_000, 0)).expect("sig");
    let tree = base.tree().expect("tree");
    repo.commit(None, &sig, &sig, message, &tree, &[&base])
        .expect("commit")
}

#[test]
fn a_commit_only_a_tag_reaches_comes_to_an_existing_target_as_a_branch() {
    let (src, dest, r, mut idx) = tool_and_target("tag194b");
    let target = dest.join("Acme").join("Widget");
    let t = Repository::open(&target).expect("open target");
    let base = t.head().expect("head").target().expect("tip");
    t.reference("refs/tags/own", base, false, "t").expect("tag");
    let tags_before = tag_refs(&t);
    let light = unnamed_commit(&r, "light");
    r.reference("refs/tags/v1", light, false, "t").expect("tag");
    let annotated = unnamed_commit(&r, "annotated");
    let sig = Signature::new("t", "t@example.invalid", &Time::new(3_000, 0)).expect("sig");
    let object = r.find_object(annotated, None).expect("object");
    r.tag("v2", &object, &sig, "a release", false).expect("tag");
    scan(&mut idx, &src);

    let p = plan(&idx, &dest).expect("plan");
    assert_eq!(p.items[0].action, Action::AddBranches, "{p:#?}");
    let mut names = all_adds(&p);
    names.sort();
    assert_eq!(names.len(), 2, "{p:#?}");
    assert!(names[0].starts_with("copia/") && names[0].ends_with("/tag/v1"));
    assert!(names[1].starts_with("copia/") && names[1].ends_with("/tag/v2"));
    // the tag moves between the plan and the apply: the planned commit comes, no other name leads to it now
    let meanwhile = unnamed_commit(&r, "meanwhile");
    r.reference("refs/tags/v1", meanwhile, true, "t")
        .expect("tag");
    let out = apply(&idx, &p, None, &mut no_events).expect("apply");
    assert_eq!(out.projects[0].status, ProjectStatus::Done, "{out:#?}");
    for (name, commit) in names.iter().zip([light, annotated]) {
        let got = t
            .find_reference(&format!("refs/heads/{name}"))
            .expect("branch")
            .target();
        assert_eq!(got, Some(commit), "{name}");
    }
    assert_eq!(tag_refs(&t), tags_before, "no tag is written");

    r.reference("refs/tags/v1", light, true, "t").expect("tag");

    let again = plan(&idx, &dest).expect("plan");
    assert_eq!(again.items[0].action, Action::Present, "{again:#?}");
    assert!(all_adds(&again).is_empty(), "{again:#?}");
    let rel = organize::release(&idx, &again, &src).expect("release");
    assert!(rel.releasable, "{rel:#?}");

    // the tag moves to another commit: the name already taken is left, the next free one is used
    let moved = unnamed_commit(&r, "moved");
    r.reference("refs/tags/v1", moved, true, "t").expect("tag");
    scan(&mut idx, &src);
    let p = plan(&idx, &dest).expect("plan");
    let third = all_adds(&p);
    assert_eq!(third, [format!("{}-1", names[0])], "{p:#?}");
}

#[test]
fn a_tag_on_a_commit_a_branch_brings_or_the_target_has_adds_nothing() {
    let (src, dest, r, mut idx) = tool_and_target("tag194b-reached");
    let base = r.head().expect("head").target().expect("tip");
    let tip = commit(&r, &src.join("tool"), "more.txt", "more\n", 2_000);
    r.reference("refs/tags/old", base, false, "t").expect("tag");
    r.reference("refs/tags/new", tip, false, "t").expect("tag");
    scan(&mut idx, &src);

    let p = plan(&idx, &dest).expect("plan");
    let names = all_adds(&p);
    assert_eq!(names.len(), 1, "{p:#?}");
    assert!(!names[0].contains("/tag/"), "{names:?}");
}

// ---- BUG-195 (b): later work of a repository with no commit comes as a wip branch ----

#[test]
fn work_added_to_a_repository_with_no_commit_comes_as_one_wip_branch() {
    let src = scratch("unborn195b-src");
    let dest = scratch("unborn195b-dest");
    let loose = src.join("loose");
    fs::create_dir_all(&loose).expect("mkdir");
    Repository::init(&loose).expect("init");
    fs::write(loose.join("a.txt"), "1\n").expect("write");
    fs::write(loose.join("crlf.txt"), "x\r\n").expect("write");
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    let p = plan(&idx, &dest).expect("plan");
    let target = PathBuf::from(p.items[0].target.as_deref().expect("target"));
    apply(&idx, &p, None, &mut no_events).expect("apply");

    scan(&mut idx, &src);
    let p = plan(&idx, &dest).expect("plan");
    assert_eq!(p.items[0].action, Action::Present, "{p:#?}");
    assert!(all_adds(&p).is_empty(), "{p:#?}");

    fs::write(loose.join("a.txt"), "2\n").expect("write");
    fs::write(loose.join("new.txt"), "new\n").expect("write");
    scan(&mut idx, &src);
    let p = plan(&idx, &dest).expect("plan");
    assert_eq!(p.items[0].action, Action::AddBranches, "{p:#?}");
    let wips = wip_adds(&p);
    assert_eq!(wips.len(), 1, "{p:#?}");
    assert!(wips[0].ends_with("/wip"), "{wips:?}");
    let out = apply(&idx, &p, None, &mut no_events).expect("apply");
    assert_eq!(out.projects[0].status, ProjectStatus::Done, "{out:#?}");
    let t = Repository::open(&target).expect("open");
    assert_eq!(file_in(&t, &wips[0], "a.txt"), "2\n");
    assert_eq!(file_in(&t, &wips[0], "new.txt"), "new\n");
    assert_eq!(file_in(&t, "main", "a.txt"), "1\n", "main is not touched");

    scan(&mut idx, &src);
    let p = plan(&idx, &dest).expect("plan");
    assert_eq!(p.items[0].action, Action::Present, "{p:#?}");
    assert!(all_adds(&p).is_empty(), "{p:#?}");
}
