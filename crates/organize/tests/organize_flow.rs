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
            .is_some_and(|t| t.contains("dyammarcano")),
        "{item:?}"
    );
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
