//! `sounding organize keep` on throwaway repositories: what stays, what waits, what goes, and that only what goes is deleted.

use std::fs;
use std::path::{Path, PathBuf};

use git2::{Repository, Signature, Time};
use index::Index;
use organize::{Fate, keep};

const NOW: i64 = 1_800_000_000;
const DAY: i64 = 86_400;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sounding-keep-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    if let Some(w) = organize::work_area(&dir) {
        let _ = fs::remove_dir_all(w);
    }
    fs::create_dir_all(&dir).expect("mkdir");
    dir
}

fn commit(repo: &Repository, dir: &Path, file: &str, secs: i64) {
    if !dir.join(file).exists() {
        fs::write(dir.join(file), file).expect("write");
    }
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
        .expect("commit");
}

/// A repository at `dir` with one commit `days` days before [`NOW`].
fn repo_at(dir: &Path, days: i64) -> Repository {
    fs::create_dir_all(dir).expect("mkdir");
    let r = Repository::init(dir).expect("init");
    let name = format!(
        "{}.txt",
        dir.file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
    );
    commit(&r, dir, &name, NOW - days * DAY);
    r
}

fn url(p: &Path) -> String {
    format!("file:///{}", p.to_string_lossy().replace('\\', "/"))
}

fn scan(idx: &mut Index, dir: &Path) {
    for root in git::discover(dir, 6).expect("discover") {
        let s = git::snapshot(&root, git::ScanLimits::default()).expect("snapshot");
        idx.save_snapshot(&s).expect("save");
    }
}

fn fate_of(k: &organize::Keep, root: &Path) -> Fate {
    let want = root.to_string_lossy().to_lowercase().replace('/', "\\");
    k.repos
        .iter()
        .find(|r| r.root.to_lowercase().replace('/', "\\") == want)
        .map(|r| r.verdict)
        .unwrap_or_else(|| panic!("{} not judged: {:?}", root.display(), k.repos))
}

#[test]
fn a_repository_stays_with_a_reason_waits_until_held_and_otherwise_goes_and_is_deleted() {
    let src = scratch("src");
    let dest = scratch("dest");

    // held whole, untouched for a year: goes
    let idle = src.join("idle");
    repo_at(&idle, 365);
    Repository::clone(&url(&idle), dest.join("o").join("idle")).expect("clone");

    // held whole, but a file not committed: stays
    let busy = src.join("busy");
    repo_at(&busy, 365);
    Repository::clone(&url(&busy), dest.join("o").join("busy")).expect("clone");
    fs::write(busy.join("draft.txt"), "wip").expect("write");

    // a commit of its own ten days ago: stays, though nothing holds it
    let recent = src.join("recent");
    repo_at(&recent, 10);

    // a commit of its own today, but held whole and clean: an identical copy, it goes (BUG-145)
    let twin = src.join("twin");
    repo_at(&twin, 0);
    Repository::clone(&url(&twin), dest.join("o").join("twin")).expect("clone");

    // a commit of its own today and a file not committed: stays with both reasons
    let both = src.join("both");
    repo_at(&both, 0);
    Repository::clone(&url(&both), dest.join("o").join("both")).expect("clone");
    fs::write(both.join("draft.txt"), "wip").expect("write");

    // a commit of its own today, held whole and clean, but an ignored .env no repository keeps: stays, and the
    // reason names the .env, not only the commit (BUG-148)
    let twin_env = src.join("twin_env");
    let r = repo_at(&twin_env, 0);
    fs::write(twin_env.join(".gitignore"), ".env\n").expect("write");
    commit(&r, &twin_env, ".gitignore", NOW);
    Repository::clone(&url(&twin_env), dest.join("o").join("twin_env")).expect("clone");
    fs::write(twin_env.join(".env"), "x").expect("write");

    // the destination lacks its last commit: waits
    let lacking = src.join("lacking");
    let r = repo_at(&lacking, 400);
    Repository::clone(&url(&lacking), dest.join("o").join("lacking")).expect("clone");
    commit(&r, &lacking, "later.txt", NOW - 300 * DAY);

    // held whole, but an ignored .env no repository keeps: waits
    let envy = src.join("envy");
    let r = repo_at(&envy, 365);
    fs::write(envy.join(".gitignore"), ".env\ntarget/\n").expect("write");
    commit(&r, &envy, ".gitignore", NOW - 365 * DAY);
    Repository::clone(&url(&envy), dest.join("o").join("envy")).expect("clone");
    fs::write(envy.join(".env"), "x").expect("write");
    fs::create_dir_all(envy.join("target")).expect("mkdir");
    fs::write(envy.join("target").join("a.bin"), "x").expect("write");

    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    scan(&mut idx, &dest);

    let k = keep(&idx, &src, &dest, NOW, false).expect("keep");
    assert_eq!(fate_of(&k, &idle), Fate::Goes, "{:?}", k.repos);
    assert_eq!(fate_of(&k, &busy), Fate::Stays);
    assert_eq!(fate_of(&k, &recent), Fate::Stays);
    assert_eq!(fate_of(&k, &twin), Fate::Goes, "{:?}", k.repos);
    let why = |root: &Path| {
        let want = root.to_string_lossy().to_lowercase();
        k.repos
            .iter()
            .find(|r| r.root.to_lowercase() == want)
            .map(|r| r.why.clone())
            .unwrap_or_default()
    };
    assert_eq!(
        why(&twin),
        vec!["sin cambios, sin stashes; su commit reciente ya está en el destino; 1 refs en el destino".to_owned()]
    );
    assert_eq!(
        organize::reason_kind(&why(&twin)[0]),
        "nada que no esté en el destino"
    );
    assert_eq!(fate_of(&k, &both), Fate::Stays);
    let both_why = why(&both);
    assert!(
        both_why
            .iter()
            .any(|w| w.starts_with("1 archivos sin commit"))
            && both_why.iter().any(|w| w == "commit propio hace 0 días"),
        "{both_why:?}"
    );
    let recent_why = why(&recent);
    assert_eq!(
        recent_why.last().map(String::as_str),
        Some("commit propio hace 10 días"),
        "{recent_why:?}"
    );
    assert!(
        recent_why
            .iter()
            .any(|w| w.starts_with("ningún repositorio de ")),
        "{recent_why:?}"
    );
    assert_eq!(fate_of(&k, &twin_env), Fate::Stays);
    let twin_env_why = why(&twin_env);
    assert!(
        twin_env_why
            .iter()
            .any(|w| w.starts_with("archivos que git ignora") && w.contains(".env"))
            && twin_env_why
                .iter()
                .any(|w| w == "commit propio hace 0 días"),
        "{twin_env_why:?}"
    );
    assert_eq!(fate_of(&k, &lacking), Fate::Waits);
    assert_eq!(fate_of(&k, &envy), Fate::Waits);
    assert!(idle.exists(), "without --delete nothing is deleted");

    let k = keep(&idx, &src, &dest, NOW, true).expect("keep --delete");
    assert_eq!(fate_of(&k, &idle), Fate::Deleted);
    assert_eq!(fate_of(&k, &twin), Fate::Deleted);
    assert!(!idle.exists() && !twin.exists(), "what goes is deleted");
    for kept in [&busy, &recent, &both, &twin_env, &lacking, &envy] {
        assert!(kept.exists(), "{} must stay on disk", kept.display());
    }
    assert!(
        dest.join("o").join("idle").exists(),
        "the destination is never touched"
    );
    assert!(
        !idx.repositories()
            .expect("rows")
            .iter()
            .any(|r| std::path::Path::new(&r.root) == idle.as_path()),
        "the deleted repository leaves the index"
    );
}

#[test]
fn ignored_files_the_home_copy_holds_byte_for_byte_do_not_keep_a_copy() {
    // BUG-169: D:\repos\inovacc\notch stayed for «.superpowers/» and «commit propio hace 0 días» although
    // B:\platform\inovacc\notch held the same commits and the same six files under .superpowers/
    let src = scratch("ign-src");
    let dest = scratch("ign-dest");
    let ignored_dir = |root: &Path, text: &str| {
        let d = root.join(".superpowers").join("notes");
        fs::create_dir_all(&d).expect("mkdir");
        fs::write(d.join("plan.md"), text).expect("write");
        fs::write(root.join(".superpowers").join("top.txt"), "top").expect("write");
    };
    let with_ignore = |name: &str| {
        let dir = src.join(name);
        let r = repo_at(&dir, 0);
        fs::write(dir.join(".gitignore"), ".superpowers/\n.env\n").expect("write");
        commit(&r, &dir, ".gitignore", NOW);
        let home = dest.join("o").join(name);
        Repository::clone(&url(&dir), &home).expect("clone");
        (dir, home)
    };
    // the same files in the home copy: goes
    let (same, same_home) = with_ignore("same");
    ignored_dir(&same, "plan");
    ignored_dir(&same_home, "plan");
    // one file differs in the home copy: stays, the ignored folder named
    let (differs, differs_home) = with_ignore("differs");
    ignored_dir(&differs, "plan");
    ignored_dir(&differs_home, "another plan");
    // a secret-shaped ignored file is never compared: stays even when the home copy has the same bytes
    let (secret, secret_home) = with_ignore("secret");
    fs::write(secret.join(".env"), "x").expect("write");
    fs::write(secret_home.join(".env"), "x").expect("write");

    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    scan(&mut idx, &dest);
    let k = keep(&idx, &src, &dest, NOW, false).expect("keep");
    assert_eq!(fate_of(&k, &same), Fate::Goes, "{:?}", k.repos);
    assert_eq!(fate_of(&k, &differs), Fate::Stays, "{:?}", k.repos);
    assert_eq!(fate_of(&k, &secret), Fate::Stays, "{:?}", k.repos);
    let _ = fs::remove_dir_all(src);
    let _ = fs::remove_dir_all(dest);
}

#[test]
fn a_tracked_repository_inside_one_that_stays_stays_an_untracked_one_is_judged_alone() {
    let src = scratch("nest-src");
    let dest = scratch("nest-dest");

    // a parent with recent work tracks an idle, held child (a vendored copy): the child stays with it
    let parent = src.join("parent");
    let pr = repo_at(&parent, 5);
    let child = parent.join("vendor").join("child");
    fs::create_dir_all(&child).expect("mkdir");
    commit(&pr, &parent, "vendor/child/child.txt", NOW - 5 * DAY);
    repo_at(&child, 365);
    Repository::clone(&url(&child), dest.join("o").join("child")).expect("clone");

    // the same parent holds an idle, held repository it does not track: judged alone, it goes
    let loose = parent.join("loose");
    repo_at(&loose, 365);
    Repository::clone(&url(&loose), dest.join("o").join("loose")).expect("clone");

    // an idle, held parent holds a child the destination lacks: the parent waits
    let outer = src.join("outer");
    repo_at(&outer, 365);
    Repository::clone(&url(&outer), dest.join("o").join("outer")).expect("clone");
    let inner = outer.join("inner");
    repo_at(&inner, 365);

    let mut idx = Index::open_in_memory().expect("index");
    for root in [&parent, &child, &loose, &outer, &inner] {
        let s = git::snapshot(root, git::ScanLimits::default()).expect("snapshot");
        idx.save_snapshot(&s).expect("save");
    }
    scan(&mut idx, &dest);

    let k = keep(&idx, &src, &dest, NOW, true).expect("keep");
    assert_eq!(fate_of(&k, &parent), Fate::Stays);
    assert_eq!(fate_of(&k, &child), Fate::Stays, "{:?}", k.repos);
    assert_eq!(fate_of(&k, &loose), Fate::Deleted, "{:?}", k.repos);
    assert!(
        !loose.exists(),
        "an untracked repository inside one that stays is deleted alone"
    );
    assert!(parent.exists(), "its parent stays");
    assert_eq!(fate_of(&k, &inner), Fate::Waits);
    assert_eq!(fate_of(&k, &outer), Fate::Waits);
    assert!(child.exists() && outer.exists() && inner.exists());
}

/// A repository whose only commit missing from the destination sits on a remote branch of `org`.
fn with_remote_branch(dir: &Path, dest: &Path, org: &str) {
    let r = repo_at(dir, 365);
    r.remote("origin", &format!("https://github.com/{org}/thing.git"))
        .expect("remote");
    Repository::clone(
        &url(dir),
        dest.join(org).join(dir.file_name().expect("name")),
    )
    .expect("clone");
    let head = r.head().expect("head").peel_to_commit().expect("c");
    r.branch("side", &head, false).expect("branch");
    r.set_head("refs/heads/side").expect("set");
    commit(&r, dir, "side.txt", NOW - 360 * DAY);
    let tip = r.head().expect("head").target().expect("oid");
    r.reference("refs/remotes/origin/side", tip, false, "test")
        .expect("ref");
    r.set_head("refs/heads/master")
        .or_else(|_| r.set_head("refs/heads/main"))
        .expect("set");
    r.checkout_head(Some(git2::build::CheckoutBuilder::new().force()))
        .expect("checkout");
    r.find_branch("side", git2::BranchType::Local)
        .expect("find")
        .delete()
        .expect("delete");
}

#[test]
fn a_remote_branch_counts_only_when_its_remote_is_one_of_the_persons_organizations() {
    let src = scratch("remote-src");
    let dest = scratch("remote-dest");
    let theirs = src.join("theirs");
    with_remote_branch(&theirs, &dest, "someone");
    let mine = src.join("mine");
    with_remote_branch(&mine, &dest, "me");

    let mut idx = Index::open_in_memory().expect("index");
    idx.set_homes(&src.to_string_lossy(), &["me".to_owned()])
        .expect("homes");
    scan(&mut idx, &src);
    scan(&mut idx, &dest);

    let k = keep(&idx, &src, &dest, NOW, false).expect("keep");
    assert_eq!(fate_of(&k, &theirs), Fate::Goes, "{:?}", k.repos);
    assert_eq!(fate_of(&k, &mine), Fate::Waits, "{:?}", k.repos);
}

#[test]
fn a_repository_in_its_organizations_home_stays_there() {
    let src = scratch("home-src");
    let dest = scratch("home-dest");
    // idle and held whole: in the home of its organization it stays, anywhere else it goes
    let home = src.join("me").join("idle");
    repo_at(&home, 365);
    Repository::clone(&url(&home), dest.join("me").join("idle")).expect("clone");
    let loose = src.join("other").join("idle2");
    repo_at(&loose, 365);
    Repository::clone(&url(&loose), dest.join("other").join("idle2")).expect("clone");

    let mut idx = Index::open_in_memory().expect("index");
    idx.set_homes(&src.to_string_lossy(), &["me".to_owned()])
        .expect("homes");
    scan(&mut idx, &src);
    scan(&mut idx, &dest);

    let k = keep(&idx, &src, &dest, NOW, true).expect("keep --delete");
    assert_eq!(fate_of(&k, &home), Fate::Stays, "{:?}", k.repos);
    assert_eq!(fate_of(&k, &loose), Fate::Deleted, "{:?}", k.repos);
    assert!(home.exists(), "a repository in its home is never deleted");
}

/// A move: brought with its history and its uncommitted work, then deleted from where it was; work in progress and a
/// home of its own keep nothing in place; what the destination cannot hold (an ignored `.env`) keeps it waiting.
#[test]
fn a_move_brings_each_repository_with_its_work_and_deletes_it_from_where_it_was() {
    let src = scratch("move-src");
    let dest = scratch("move-dest");
    // worked on ten days ago, a changed file and an untracked folder: it moves all the same
    let busy = src.join("busy");
    let r = repo_at(&busy, 10);
    fs::write(busy.join("busy.txt"), "changed").expect("write");
    fs::create_dir_all(busy.join("notes").join("deep")).expect("mkdir");
    fs::write(busy.join("notes").join("deep").join("a.md"), "draft").expect("write");
    drop(r);
    // in the home of one's own organization: it moves to the destination too
    let home = src.join("me").join("mine");
    let r = repo_at(&home, 365);
    r.remote("origin", "https://github.com/me/mine.git")
        .expect("remote");
    drop(r);
    // an ignored .env no repository can keep: it waits
    let envy = src.join("envy");
    let r = repo_at(&envy, 365);
    fs::write(envy.join(".gitignore"), ".env\n").expect("write");
    commit(&r, &envy, ".gitignore", NOW - 365 * DAY);
    fs::write(envy.join(".env"), "x").expect("write");
    drop(r);

    let mut idx = Index::open_in_memory().expect("index");
    idx.set_homes(&src.to_string_lossy(), &["me".to_owned()])
        .expect("homes");
    scan(&mut idx, &src);
    let plan = organize::plan_into(&idx, &dest, &src).expect("plan");
    for item in &plan.items {
        let t = item.target.as_deref().unwrap_or_default();
        assert!(
            t.to_lowercase()
                .starts_with(&dest.to_string_lossy().to_lowercase()),
            "{t} is not under the destination"
        );
    }
    organize::apply(&idx, &plan, None, &mut |_| {
        organize::ControlFlow::Continue(())
    })
    .expect("apply");
    scan(&mut idx, &dest);

    let k = organize::moving_out(&idx, &src, &dest, NOW, true).expect("move");
    assert_eq!(fate_of(&k, &busy), Fate::Deleted, "{:?}", k.repos);
    assert_eq!(fate_of(&k, &home), Fate::Deleted, "{:?}", k.repos);
    assert_eq!(fate_of(&k, &envy), Fate::Waits, "{:?}", k.repos);
    assert!(!busy.exists() && !home.exists(), "what moved is gone");
    assert!(envy.exists(), "what waits stays on disk");
    assert!(
        dest.join("me").join("mine").exists(),
        "its home is the destination"
    );
    // the work not committed is in the destination, as a commit whose tree holds the file
    let held = Repository::open(
        idx.repositories()
            .expect("rows")
            .iter()
            .find(|r| r.root.to_lowercase().ends_with("busy"))
            .map(|r| r.root.clone())
            .expect("busy in the destination"),
    )
    .expect("open");
    let draft = git2::Oid::hash_object(git2::ObjectType::Blob, b"draft").expect("oid");
    assert!(
        held.odb().expect("odb").exists(draft),
        "the untracked file came"
    );
}

/// A copy `src\<name>` whose branch `feat/solo` holds one commit of its own, 200 days old, and the repository
/// `dest\o\<name>` that got that commit the way a real one does: the branch was fetched, then its reference and its
/// reflog were removed, and nothing pruned the object. With `other`, a branch of that name in the destination still
/// points at the commit. Returns the copy's folder and the commit.
fn copy_with_a_branch_the_destination_fetched_and_dropped(
    src: &Path,
    dest: &Path,
    name: &str,
    other: Option<&str>,
) -> (PathBuf, git2::Oid) {
    let copy = src.join(name);
    let r = repo_at(&copy, 300);
    let home = dest.join("o").join(name);
    let holder = Repository::clone(&url(&copy), &home).expect("clone");
    let head = r.head().expect("head").peel_to_commit().expect("c");
    r.branch("feat/solo", &head, false).expect("branch");
    r.set_head("refs/heads/feat/solo").expect("set");
    commit(&r, &copy, "solo.txt", NOW - 200 * DAY);
    let tip = r.head().expect("head").target().expect("oid");

    holder
        .remote_anonymous(&url(&copy))
        .expect("remote")
        .fetch(&["refs/heads/feat/solo:refs/heads/feat/solo"], None, None)
        .expect("fetch");
    if let Some(branch) = other {
        let c = holder.find_commit(tip).expect("fetched commit");
        holder.branch(branch, &c, false).expect("other branch");
    }
    holder
        .find_reference("refs/heads/feat/solo")
        .expect("fetched ref")
        .delete()
        .expect("delete ref");
    // the reflog entries go too (`git reflog expire --expire=now`), and no prune runs: the object stays
    let _ = holder.reflog_delete("refs/heads/feat/solo");
    assert!(
        holder.odb().expect("odb").exists(tip),
        "the fixture needs the object still in the destination"
    );
    let pointing = holder
        .references()
        .expect("refs")
        .flatten()
        .filter(|held| held.target() == Some(tip))
        .count();
    assert_eq!(
        pointing,
        usize::from(other.is_some()),
        "the fixture needs the commit held by the other branch only"
    );
    (copy, tip)
}

#[test]
fn a_commit_the_destination_has_as_an_object_no_reference_reaches_keeps_the_copy_waiting() {
    // BUG-173: the object goes at git's next clean-up, after the copy is gone
    let src = scratch("unreach-src");
    let dest = scratch("unreach-dest");
    let (copy, _) = copy_with_a_branch_the_destination_fetched_and_dropped(&src, &dest, "r", None);

    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    scan(&mut idx, &dest);

    let k = keep(&idx, &src, &dest, NOW, false).expect("keep");
    assert_eq!(fate_of(&k, &copy), Fate::Waits, "{:?}", k.repos);
    let missing = format!("{} no tiene: feat/solo", dest.display());
    assert!(
        k.repos.iter().any(|r| r.why.contains(&missing)),
        "the branch is named: {:?}",
        k.repos
    );

    let k = keep(&idx, &src, &dest, NOW, true).expect("keep --delete");
    assert_eq!(fate_of(&k, &copy), Fate::Waits, "{:?}", k.repos);
    assert!(
        copy.join("solo.txt").exists(),
        "a copy whose commit nothing holds is not deleted"
    );
    let _ = fs::remove_dir_all(src);
    let _ = fs::remove_dir_all(dest);
}

#[test]
fn a_commit_another_branch_of_the_destination_reaches_lets_the_copy_go() {
    // the guard of BUG-173: held under another name is held
    let src = scratch("reach-src");
    let dest = scratch("reach-dest");
    let (copy, _) =
        copy_with_a_branch_the_destination_fetched_and_dropped(&src, &dest, "r", Some("otra"));

    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    scan(&mut idx, &dest);

    let k = keep(&idx, &src, &dest, NOW, false).expect("keep");
    assert_eq!(fate_of(&k, &copy), Fate::Goes, "{:?}", k.repos);
    let _ = fs::remove_dir_all(src);
    let _ = fs::remove_dir_all(dest);
}

/// A copy `src\<name>`, idle for 300 days and held whole in `dest\o\<name>` but for one stash made after the clone.
/// With `drop_reflog`, the file `.git\logs\refs\stash` is then removed: `refs/stash` still names the stash, and its
/// reflog reads empty.
fn copy_with_a_stash(src: &Path, dest: &Path, name: &str, drop_reflog: bool) -> PathBuf {
    let copy = src.join(name);
    let mut r = repo_at(&copy, 300);
    Repository::clone(&url(&copy), dest.join("o").join(name)).expect("clone");
    fs::write(copy.join(format!("{name}.txt")), "changed").expect("write");
    let when = Time::new(NOW - 200 * DAY, 0);
    let sig = Signature::new("t", "t@example.invalid", &when).expect("sig");
    r.stash_save(&sig, "wip", None).expect("stash");
    if drop_reflog {
        fs::remove_file(copy.join(".git").join("logs").join("refs").join("stash"))
            .expect("remove the stash reflog");
    }
    assert!(
        r.find_reference("refs/stash").is_ok(),
        "the fixture needs refs/stash"
    );
    copy
}

/// What `keep` and a move say of the one copy with a stash: it stays for its stash and is not deleted; in a move,
/// where nothing stays, it waits for the destination to hold the stash, named.
fn assert_the_stash_keeps_the_copy(src: &Path, dest: &Path, copy: &Path) {
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, src);
    scan(&mut idx, dest);

    let k = keep(&idx, src, dest, NOW, false).expect("keep");
    assert_eq!(fate_of(&k, copy), Fate::Stays, "{:?}", k.repos);
    assert!(
        k.repos
            .iter()
            .any(|r| r.why.iter().any(|w| w == "1 stashes")),
        "{:?}",
        k.repos
    );

    let m = organize::moving_out(&idx, src, dest, NOW, false).expect("move");
    assert_eq!(fate_of(&m, copy), Fate::Waits, "{:?}", m.repos);
    let missing = format!("{} no tiene: stash@{{0}}", dest.display());
    assert!(
        m.repos.iter().any(|r| r.why.contains(&missing)),
        "the stash is named: {:?}",
        m.repos
    );

    let k = keep(&idx, src, dest, NOW, true).expect("keep --delete");
    assert_eq!(fate_of(&k, copy), Fate::Stays, "{:?}", k.repos);
    assert!(
        copy.join(".git").exists(),
        "a copy with the only copy of a stash is not deleted"
    );
}

#[test]
fn a_stash_whose_reflog_is_gone_still_keeps_the_copy() {
    // the reflog was the only place the stashes were read from: without it the copy read «se va»
    let src = scratch("stash-nolog-src");
    let dest = scratch("stash-nolog-dest");
    let copy = copy_with_a_stash(&src, &dest, "r", true);
    assert_the_stash_keeps_the_copy(&src, &dest, &copy);
    let _ = fs::remove_dir_all(src);
    let _ = fs::remove_dir_all(dest);
}

#[test]
fn a_stash_whose_reflog_cannot_be_read_makes_the_copy_wait() {
    // BUG-176: stashes that cannot be read are not "no stashes". The copy is indexed first, as it was when its
    // reflog was whole; then the file `.git\logs\refs\stash` becomes a folder, which libgit2 answers with an error
    // («requested file is a directory»), not with an empty log. Its last commit is 300 days old, so the stash
    // reason is the only one judged.
    let src = scratch("stash-badlog-src");
    let dest = scratch("stash-badlog-dest");
    let copy = copy_with_a_stash(&src, &dest, "r", false);

    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    scan(&mut idx, &dest);

    let log = copy.join(".git").join("logs").join("refs").join("stash");
    assert!(log.is_file(), "the fixture needs the stash reflog file");
    fs::remove_file(&log).expect("remove the stash reflog");
    fs::create_dir(&log).expect("a folder where the stash reflog was");

    let unread = "no se pudieron leer sus stashes";
    let want = copy.to_string_lossy().to_lowercase().replace('/', "\\");
    for delete in [false, true] {
        let k = keep(&idx, &src, &dest, NOW, delete).expect("keep");
        assert_eq!(fate_of(&k, &copy), Fate::Waits, "{:?}", k.repos);
        assert!(
            k.repos
                .iter()
                .filter(|r| r.root.to_lowercase().replace('/', "\\") == want)
                .any(|r| r.why.iter().any(|w| w.contains(unread))),
            "{:?}",
            k.repos
        );
    }
    assert!(
        copy.join(".git").exists() && log.is_dir(),
        "a copy whose stashes cannot be read is not deleted"
    );
    let _ = fs::remove_dir_all(src);
    let _ = fs::remove_dir_all(dest);
}

#[test]
fn a_stash_with_its_reflog_keeps_the_copy() {
    // the guard: the same copy with its reflog as git left it
    let src = scratch("stash-log-src");
    let dest = scratch("stash-log-dest");
    let copy = copy_with_a_stash(&src, &dest, "r", false);
    assert_the_stash_keeps_the_copy(&src, &dest, &copy);
    let _ = fs::remove_dir_all(src);
    let _ = fs::remove_dir_all(dest);
}

#[test]
fn every_reason_keep_writes_has_a_kind() {
    for why in [
        "3 archivos sin commit (a, b)",
        "2 stashes",
        "no se pudieron leer sus stashes: x",
        "commit propio hace 4 días",
        r"en su casa: b:\platform\me",
        r"dentro de B:\x, que se queda",
        r"contiene repositorios sin indexar: B:\x\y",
        r"contiene B:\x\y, que espera",
        "archivos que git ignora y ningún repositorio guarda: .env",
        r"tiene worktrees fuera de su carpeta: C:\w",
        "no se pudieron leer sus refs: x",
        "no se pudieron leer sus worktrees: x",
        r"ningún repositorio de D:\repos tiene su historia",
        "no tiene historia ni archivos",
        r"D:\repos no tiene: main",
        "sin cambios, sin stashes y sin commit propio en 90 días; 3 refs en el destino",
        "no se pudo borrar: acceso denegado",
        "cambió al volver a mirarlo",
        r"D:\repos no tiene su trabajo sin commit: a.md",
        "el destino tiene sus 3 refs y sus 2 archivos sin commit",
        "no se pudo abrir: x",
        r"su trabajo sin commit es el árbol de 1a2b3c4 (copia/x/wip) en B:\x",
        r"D:\repos\dentro de \A la usa por ruta (Cargo.toml)",
        r"no se pudo leer Cargo.toml de D:\repos\dentro de \A",
        r"D:\repos\dentro de \A tiene la historia recortada y le falta la anterior",
        r"D:\repos\dentro de \A es un clon parcial: le faltan archivos de su historia",
    ] {
        assert_ne!(organize::reason_kind(why), "otro", "{why}");
    }
    assert_eq!(
        organize::reason_kind(r"no se pudo leer Cargo.toml de D:\repos\dentro de \A"),
        "ilegible"
    );
    assert_eq!(
        organize::reason_kind(
            "sin cambios, sin stashes y sin commit propio en 90 días; 1 refs en el destino"
        ),
        "nada que no esté en el destino"
    );
    assert_eq!(
        organize::reason_kind(r"D:\repos\dentro de \A la usa por ruta (Cargo.toml)"),
        "otro repositorio la usa por ruta"
    );
}

/// A copy `src/<name>` whose one commit is a year old and that `dest/o/<name>` holds whole: alone, it goes.
fn idle_held_copy(src: &Path, dest: &Path, name: &str) -> PathBuf {
    let copy = src.join(name);
    drop(repo_at(&copy, 365));
    drop(Repository::clone(&url(&copy), dest.join("o").join(name)).expect("clone"));
    copy
}

/// Another repository `src/<name>` whose root holds `manifest` with `text`.
fn user_with(src: &Path, name: &str, manifest: &str, text: &str) -> PathBuf {
    let user = src.join(name);
    drop(repo_at(&user, 365));
    fs::write(user.join(manifest), text).expect("manifest");
    user
}

fn why_of(k: &organize::Keep, root: &Path) -> Vec<String> {
    let want = root.to_string_lossy().to_lowercase().replace('/', "\\");
    k.repos
        .iter()
        .find(|r| r.root.to_lowercase().replace('/', "\\") == want)
        .map(|r| r.why.clone())
        .unwrap_or_default()
}

#[test]
fn a_copy_another_repository_builds_from_by_path_waits() {
    // BUG-17: each copy is held whole by the destination and idle for a year, so alone it reads «se va»; another
    // indexed repository reaches it by path from its root manifest
    let src = scratch("bypath-src");
    let dest = scratch("bypath-dest");
    let by_cargo = idle_held_copy(&src, &dest, "b1");
    let by_go = idle_held_copy(&src, &dest, "b2");
    let by_npm = idle_held_copy(&src, &dest, "b3");
    // a folder inside the copy, relative to the manifest's folder
    user_with(
        &src,
        "a1",
        "Cargo.toml",
        "[package]\nname = \"a1\"\n\n[dependencies]\nb = { path = \"../b1/crates/b\" }\n",
    );
    // the copy's folder itself, absolute
    user_with(
        &src,
        "a2",
        "go.mod",
        &format!(
            "module example.com/a2\n\nreplace example.com/b => {}\n",
            by_go.to_string_lossy().replace('\\', "/")
        ),
    );
    user_with(
        &src,
        "a3",
        "package.json",
        "{ \"name\": \"a3\", \"dependencies\": { \"b\": \"file:../b3/pkg\" } }\n",
    );

    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    scan(&mut idx, &dest);
    // «<otro>» is the other repository's root as the index holds it
    let src_prefix = src.to_string_lossy().to_lowercase().replace('/', "\\");
    let indexed = |name: &str| {
        idx.repositories()
            .expect("rows")
            .into_iter()
            .map(|r| r.root)
            .find(|root| {
                let root = root.to_lowercase().replace('/', "\\");
                root.starts_with(&src_prefix) && root.ends_with(name)
            })
            .unwrap_or_else(|| panic!("{name} is not indexed"))
    };

    for delete in [false, true] {
        let k = keep(&idx, &src, &dest, NOW, delete).expect("keep");
        for (copy, user, manifest) in [
            (&by_cargo, "a1", "Cargo.toml"),
            (&by_go, "a2", "go.mod"),
            (&by_npm, "a3", "package.json"),
        ] {
            assert_eq!(fate_of(&k, copy), Fate::Waits, "{manifest}: {:?}", k.repos);
            let why = why_of(&k, copy);
            assert_eq!(
                why,
                vec![format!("{} la usa por ruta ({manifest})", indexed(user))],
                "{manifest}"
            );
            assert_eq!(
                organize::reason_kind(&why[0]),
                "otro repositorio la usa por ruta"
            );
            assert!(copy.exists(), "a copy that waits is not deleted");
        }
    }
    let _ = fs::remove_dir_all(src);
    let _ = fs::remove_dir_all(dest);
}

#[test]
fn a_path_that_leaves_the_copy_alone_does_not_hold_it() {
    // the same copy, and another repository whose manifests reach by path only folders that are not the copy's: a
    // folder beside it whose name starts with the copy's, a folder of its own, a module that is not a folder
    let src = scratch("bypath-other-src");
    let dest = scratch("bypath-other-dest");
    let copy = idle_held_copy(&src, &dest, "b");
    let user = user_with(
        &src,
        "a",
        "Cargo.toml",
        "[workspace]\nmembers = [\"crates/*\", \"../bb\"]\n\n[dependencies]\nx = { path = \"../b-other/crates/x\" }\ny = { path = \"crates/y\" }\n",
    );
    fs::write(
        user.join("go.mod"),
        "module example.com/a\n\nreplace example.com/x => ../elsewhere\nreplace example.com/y => example.com/b v1.0.0\n",
    )
    .expect("go.mod");
    fs::write(
        user.join("package.json"),
        "{ \"dependencies\": { \"x\": \"file:../b-other\", \"y\": \"^1.0.0\" } }\n",
    )
    .expect("package.json");

    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    scan(&mut idx, &dest);
    let k = keep(&idx, &src, &dest, NOW, false).expect("keep");
    assert_eq!(fate_of(&k, &copy), Fate::Goes, "{:?}", k.repos);
    let why = why_of(&k, &copy);
    assert!(!why.iter().any(|w| w.contains("por ruta")), "{why:?}");
    let _ = fs::remove_dir_all(src);
    let _ = fs::remove_dir_all(dest);
}

#[test]
fn a_manifest_that_cannot_be_read_keeps_the_copy_waiting() {
    // a folder named `Cargo.toml`: no one can tell which folders it would reach, so a copy it could not have named
    // waits too, until it can be read
    let src = scratch("unread-src");
    let dest = scratch("unread-dest");
    let copy = idle_held_copy(&src, &dest, "b");
    let user = src.join("a");
    drop(repo_at(&user, 365));
    fs::create_dir(user.join("Cargo.toml")).expect("folder");

    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    scan(&mut idx, &dest);
    let other = idx
        .repositories()
        .expect("rows")
        .into_iter()
        .map(|r| r.root)
        .find(|root| {
            let root = root.to_lowercase().replace('/', "\\");
            root.contains("unread-src") && root.ends_with("\\a")
        })
        .expect("a is indexed");
    let k = keep(&idx, &src, &dest, NOW, true).expect("keep");
    assert_eq!(fate_of(&k, &copy), Fate::Waits, "{:?}", k.repos);
    assert_eq!(
        why_of(&k, &copy),
        vec![format!("no se pudo leer Cargo.toml de {other}")]
    );
    assert!(copy.exists(), "a copy that waits is not deleted");
    let _ = fs::remove_dir_all(src);
    let _ = fs::remove_dir_all(dest);
}

#[test]
fn a_manifest_over_one_mebibyte_is_read() {
    let src = scratch("big-manifest-src");
    let dest = scratch("big-manifest-dest");
    let copy = idle_held_copy(&src, &dest, "b");
    let filler = "# a line of a long manifest\n".repeat(50_000);
    assert!(filler.len() > 1024 * 1024);
    user_with(
        &src,
        "a",
        "Cargo.toml",
        &format!("{filler}[dependencies]\nb = {{ path = \"../b\" }}\n"),
    );

    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    scan(&mut idx, &dest);
    let k = keep(&idx, &src, &dest, NOW, false).expect("keep");
    assert_eq!(fate_of(&k, &copy), Fate::Waits, "{:?}", k.repos);
    let why = why_of(&k, &copy);
    assert!(
        why.len() == 1 && why[0].ends_with(" la usa por ruta (Cargo.toml)"),
        "{why:?}"
    );
    let _ = fs::remove_dir_all(src);
    let _ = fs::remove_dir_all(dest);
}

#[test]
fn a_repository_without_manifests_holds_nothing() {
    let src = scratch("no-manifest-src");
    let dest = scratch("no-manifest-dest");
    let copy = idle_held_copy(&src, &dest, "b");
    drop(repo_at(&src.join("a"), 365));

    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    scan(&mut idx, &dest);
    // and one the index still holds whose folder is gone
    let elsewhere = scratch("no-manifest-gone");
    fs::rename(src.join("a"), elsewhere.join("a")).expect("move away");
    let k = keep(&idx, &src, &dest, NOW, false).expect("keep");
    assert_eq!(fate_of(&k, &copy), Fate::Goes, "{:?}", k.repos);
    let _ = fs::remove_dir_all(src);
    let _ = fs::remove_dir_all(dest);
    let _ = fs::remove_dir_all(elsewhere);
}

/// Two identical copies of `acme/tool`: one in a leftover folder under `dest`, one in the intake beside it.
fn twins(dest: &Path) -> (PathBuf, PathBuf) {
    let first = dest.join("_y").join("tool");
    let r = repo_at(&first, 365);
    r.remote("origin", "https://github.com/acme/tool.git")
        .expect("remote");
    drop(r);
    let second = organize::intake_area(dest)
        .join("D")
        .join("_x")
        .join("tool");
    fs::create_dir_all(second.parent().expect("parent")).expect("mkdir");
    let r = Repository::clone(&url(&first), &second).expect("clone");
    r.remote_set_url("origin", "https://github.com/acme/tool.git")
        .expect("origin");
    drop(r);
    (first, second)
}

#[test]
fn a_copy_elsewhere_under_the_destination_never_holds_a_source() {
    let dest = scratch("twins-dest");
    let (leftover, intake) = twins(&dest);
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &dest);
    scan(&mut idx, &organize::intake_area(&dest));

    let folder = intake.parent().expect("folder").to_path_buf();
    let k = organize::moving_out(&idx, &folder, &dest, NOW, true).expect("move");
    assert_eq!(fate_of(&k, &intake), Fate::Waits, "{:?}", k.repos);
    assert!(intake.exists(), "nothing in its place holds it: it stays");
    assert!(leftover.exists(), "the leftover copy is not judged");

    for refused in [dest.clone(), dest.join("_y"), dest.join("acme")] {
        assert!(
            organize::moving_out(&idx, &refused, &dest, NOW, true).is_err(),
            "{} is refused",
            refused.display()
        );
        let plan = organize::plan_into(&idx, &dest, &refused).expect("plan");
        assert!(
            plan.refused.is_some() && plan.items.is_empty(),
            "{} is refused before anything is planned",
            refused.display()
        );
    }
    assert!(leftover.exists() && intake.exists());
}

#[test]
fn from_the_intake_a_move_brings_it_to_its_place_and_then_deletes_the_intake_copy() {
    let dest = scratch("intake-move-dest");
    let (leftover, intake) = twins(&dest);
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &dest);
    scan(&mut idx, &organize::intake_area(&dest));

    // judged from above the copy, with the note intake leaves beside it: both the note and the emptied folder go
    let folder = intake
        .parent()
        .and_then(Path::parent)
        .expect("folder")
        .to_path_buf();
    let note = intake.with_file_name("tool.sounding-intake");
    fs::write(&note, r"D:\old\tool").expect("note");
    let plan = organize::plan_into(&idx, &dest, &folder).expect("plan");
    assert!(plan.refused.is_none(), "{:?}", plan.refused);
    organize::apply(&idx, &plan, None, &mut |_| {
        organize::ControlFlow::Continue(())
    })
    .expect("apply");
    let place = dest.join("acme").join("tool");
    assert!(place.exists(), "brought to its place");
    scan(&mut idx, &place);

    let k = organize::moving_out(&idx, &folder, &dest, NOW, true).expect("move");
    assert_eq!(fate_of(&k, &intake), Fate::Deleted, "{:?}", k.repos);
    assert!(!intake.exists(), "held in its place: the intake copy goes");
    assert!(!note.exists(), "the note of a deleted intake copy goes");
    assert!(
        !intake.parent().expect("parent").exists(),
        "the folder it left empty goes"
    );
    assert!(folder.exists(), "the judged folder stays");
    assert!(
        leftover.exists(),
        "the leftover copy is judged only from the intake"
    );
}

/// A projects home that is itself a repository (the documents repository), and a source repository with an origin
/// elsewhere; both indexed. Returns (index, home, source folder).
fn home_with_a_root_repository(name: &str) -> (Index, PathBuf, PathBuf) {
    let home = scratch(&format!("{name}-home"));
    repo_at(&home, 5);
    let src = scratch(&format!("{name}-src"));
    let tool = src.join("tool");
    let r = repo_at(&tool, 5);
    r.remote("origin", "https://github.com/acme/tool.git")
        .expect("remote");
    drop(r);
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &home);
    scan(&mut idx, &src);
    (idx, home, src)
}

#[test]
fn the_projects_home_is_a_destination_even_with_an_indexed_repository_at_its_root() {
    let (idx, home, src) = home_with_a_root_repository("r12-home");
    let plan = organize::plan_into_home(&idx, &home, &src, Some(&home)).expect("plan");
    assert!(plan.refused.is_none(), "{:?}", plan.refused);
    assert_eq!(plan.items.len(), 1, "{:?}", plan.items);
    // the second gate, apply's own, takes the plan too, and the repository lands at <home>\<org>\<repo>
    organize::apply(&idx, &plan, None, &mut |_| {
        organize::ControlFlow::Continue(())
    })
    .expect("apply");
    assert!(home.join("acme").join("tool").exists());
}

#[test]
fn a_destination_inside_an_indexed_repository_that_is_not_the_home_stays_refused() {
    let (idx, home, src) = home_with_a_root_repository("r12-inside");
    let inside = home.join("acme");
    let plan = organize::plan_into_home(&idx, &inside, &src, Some(&home)).expect("plan");
    assert!(plan.refused.is_some(), "{:?}", plan.refused);
    assert!(plan.items.is_empty());
}

#[test]
fn with_no_home_set_the_destination_at_a_repository_root_stays_refused() {
    let (idx, home, src) = home_with_a_root_repository("r12-nohome");
    for plan in [
        organize::plan_into_home(&idx, &home, &src, None).expect("plan"),
        organize::plan_into(&idx, &home, &src).expect("plan"),
    ] {
        assert!(plan.refused.is_some(), "{:?}", plan.refused);
        assert!(plan.items.is_empty());
    }
}

/// Every file below `dir`, by path: what judging must leave as it found it (BUG-99).
fn files_below(dir: &Path) -> Vec<String> {
    let mut out: Vec<String> = fs::read_dir(dir).map_or_else(
        |_| Vec::new(),
        |entries| {
            entries
                .flatten()
                .flat_map(|e| {
                    if e.file_type().is_ok_and(|t| t.is_dir()) {
                        files_below(&e.path())
                    } else {
                        vec![e.path().to_string_lossy().into_owned()]
                    }
                })
                .collect()
        },
    );
    out.sort();
    out
}

/// A home repository under `dest` and a copy of it under `src` whose working tree has `draft.txt` not committed with
/// `copy_text`. The home holds `copia/x/wip`, the commit `join` makes: its parent's tree plus `draft.txt` with "wip".
/// The home has a remote (`remote`), and `copia/x/wip` is on it (`pushed`) or only local.
fn copy_with_wip_in_home(
    name: &str,
    remote: bool,
    pushed: bool,
    copy_text: &str,
) -> (PathBuf, PathBuf, PathBuf, PathBuf) {
    copy_with_wip(
        name,
        remote,
        pushed,
        &[("draft.txt", b"wip")],
        &[("draft.txt", copy_text.as_bytes())],
        None,
        false,
    )
}

/// The general form: the wip commit adds `wip` files over the home's head; the copy gets `copy` files not committed,
/// git ignores `exclude` in the copy (its `.git/info/exclude`), and `autocrlf` sets the copy's `core.autocrlf`.
fn copy_with_wip(
    name: &str,
    remote: bool,
    pushed: bool,
    wip: &[(&str, &[u8])],
    copy: &[(&str, &[u8])],
    exclude: Option<&str>,
    autocrlf: bool,
) -> (PathBuf, PathBuf, PathBuf, PathBuf) {
    let src = scratch(&format!("{name}-src"));
    let dest = scratch(&format!("{name}-dest"));
    let home_dir = dest.join("o").join(name);
    let home = repo_at(&home_dir, 400);
    if remote {
        home.remote("origin", "https://github.com/o/thing.git")
            .expect("remote");
    }
    let copy_dir = src.join(name);
    let copied = Repository::clone(&url(&home_dir), &copy_dir).expect("clone");
    if autocrlf {
        copied
            .config()
            .expect("config")
            .set_bool("core.autocrlf", true)
            .expect("autocrlf");
    }
    if let Some(pattern) = exclude {
        fs::write(copy_dir.join(".git/info/exclude"), format!("{pattern}\n")).expect("exclude");
    }

    let parent = home.head().expect("head").peel_to_commit().expect("commit");
    let mut builder = home
        .treebuilder(Some(&parent.tree().expect("tree")))
        .expect("builder");
    for (path, bytes) in wip {
        let blob = home.blob(bytes).expect("blob");
        builder.insert(*path, blob, 0o100_644).expect("insert");
    }
    let tree = home
        .find_tree(builder.write().expect("write"))
        .expect("tree");
    let sig =
        Signature::new("t", "t@example.invalid", &Time::new(NOW - 399 * DAY, 0)).expect("sig");
    let wip_id = home
        .commit(
            Some("refs/heads/copia/x/wip"),
            &sig,
            &sig,
            "wip",
            &tree,
            &[&parent],
        )
        .expect("commit");
    if remote && pushed {
        home.reference("refs/remotes/origin/copia/x/wip", wip_id, false, "test")
            .expect("ref");
    }

    for (path, bytes) in copy {
        fs::write(copy_dir.join(path), bytes).expect("write");
    }
    (src, dest, copy_dir, home_dir)
}

fn judge_copy(src: &Path, dest: &Path, copy: &Path, home: &Path) -> (Fate, Vec<String>) {
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, src);
    scan(&mut idx, dest);
    let (copy_before, home_before) = (
        files_below(&copy.join(".git")),
        files_below(&home.join(".git")),
    );
    let k = keep(&idx, src, dest, NOW, false).expect("keep");
    assert_eq!(
        files_below(&copy.join(".git")),
        copy_before,
        "judging wrote into the copy"
    );
    assert_eq!(
        files_below(&home.join(".git")),
        home_before,
        "judging wrote into the home"
    );
    let why = k
        .repos
        .iter()
        .find(|r| {
            r.root.to_lowercase().replace('/', "\\")
                == copy.to_string_lossy().to_lowercase().replace('/', "\\")
        })
        .map(|r| r.why.clone())
        .expect("judged");
    (fate_of(&k, copy), why)
}

#[test]
fn work_not_committed_that_a_home_holds_as_a_pushed_commit_does_not_keep_the_copy() {
    // BUG-99: the copy stayed for «archivos sin commit» though `join` had already made them a wip branch in the home
    let (src, dest, copy, home) = copy_with_wip_in_home("wip-held", true, true, "wip");
    let (fate, why) = judge_copy(&src, &dest, &copy, &home);
    assert_eq!(fate, Fate::Goes, "{why:?}");
    assert!(why.iter().any(|w| w.contains("copia/x/wip")), "{why:?}");
    assert!(
        !why.iter().any(|w| w.contains("archivos sin commit")),
        "{why:?}"
    );
    let _ = fs::remove_dir_all(src);
    let _ = fs::remove_dir_all(dest);
}

#[test]
fn one_byte_of_difference_in_the_work_keeps_the_copy() {
    let (src, dest, copy, home) = copy_with_wip_in_home("wip-differs", true, true, "wiP");
    let (fate, why) = judge_copy(&src, &dest, &copy, &home);
    assert_eq!(fate, Fate::Stays, "{why:?}");
    assert!(
        why.iter().any(|w| w.contains("archivos sin commit")),
        "{why:?}"
    );
    assert!(!why.iter().any(|w| w.contains("copia/x/wip")), "{why:?}");
    let _ = fs::remove_dir_all(src);
    let _ = fs::remove_dir_all(dest);
}

#[test]
fn a_wip_commit_only_local_in_a_home_with_a_remote_keeps_the_copy() {
    let (src, dest, copy, home) = copy_with_wip_in_home("wip-local", true, false, "wip");
    let (fate, why) = judge_copy(&src, &dest, &copy, &home);
    assert_eq!(fate, Fate::Stays, "{why:?}");
    assert!(
        why.iter().any(|w| w.contains("archivos sin commit")),
        "{why:?}"
    );
    let _ = fs::remove_dir_all(src);
    let _ = fs::remove_dir_all(dest);
}

#[test]
fn a_local_wip_commit_is_enough_in_a_home_with_no_remote() {
    let (src, dest, copy, home) = copy_with_wip_in_home("wip-noremote", false, false, "wip");
    let (fate, why) = judge_copy(&src, &dest, &copy, &home);
    assert_eq!(fate, Fate::Goes, "{why:?}");
    assert!(why.iter().any(|w| w.contains("copia/x/wip")), "{why:?}");
    let _ = fs::remove_dir_all(src);
    let _ = fs::remove_dir_all(dest);
}

#[test]
fn a_wip_stored_with_crlf_bytes_matches_a_copy_with_autocrlf() {
    // `join` stores the file's bytes as they are; the copy's autocrlf must not make keep build another tree
    let text: &[u8] = b"one\r\ntwo\r\n";
    let (src, dest, copy, home) = copy_with_wip(
        "wip-crlf",
        true,
        true,
        &[("draft.txt", text)],
        &[("draft.txt", text)],
        None,
        true,
    );
    let (fate, why) = judge_copy(&src, &dest, &copy, &home);
    assert_eq!(fate, Fate::Goes, "{why:?}");
    assert!(why.iter().any(|w| w.contains("copia/x/wip")), "{why:?}");
    let _ = fs::remove_dir_all(src);
    let _ = fs::remove_dir_all(dest);
}

#[test]
fn a_file_the_copy_ignores_now_counts_only_with_the_same_bytes() {
    // the wip holds `local.json`, which the copy ignores since (a global excludes file added after `join`)
    let same = copy_with_wip(
        "wip-ignored",
        true,
        true,
        &[("draft.txt", b"wip"), ("local.json", b"{}")],
        &[("draft.txt", b"wip"), ("local.json", b"{}")],
        Some("local.json"),
        false,
    );
    let (fate, why) = judge_copy(&same.0, &same.1, &same.2, &same.3);
    assert_eq!(fate, Fate::Goes, "{why:?}");
    assert!(why.iter().any(|w| w.contains("copia/x/wip")), "{why:?}");

    let other = copy_with_wip(
        "wip-ignored-other",
        true,
        true,
        &[("draft.txt", b"wip"), ("local.json", b"{}")],
        &[("draft.txt", b"wip"), ("local.json", b"{\"a\":1}")],
        Some("local.json"),
        false,
    );
    let (fate, why) = judge_copy(&other.0, &other.1, &other.2, &other.3);
    assert!(
        why.iter().any(|w| w.contains("archivos sin commit")),
        "{fate:?} {why:?}"
    );
    for p in [same.0, same.1, other.0, other.1] {
        let _ = fs::remove_dir_all(p);
    }
}

/// BUG-189: a home with only the last commit holds the tip of a copy that has them all.
#[test]
fn a_full_copy_waits_while_its_home_has_the_history_cut() {
    let src = scratch("keep-cut-src");
    let dest = scratch("keep-cut-dest");
    let copy = src.join("cut");
    let r = repo_at(&copy, 400);
    commit(&r, &copy, "second.txt", NOW - 380 * DAY);
    let tip = r.head().expect("head").target().expect("tip");
    drop(r);
    let home = dest.join("o").join("cut");
    let h = Repository::clone(&url(&copy), &home).expect("clone");
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    scan(&mut idx, &dest);
    let k = keep(&idx, &src, &dest, NOW, false).expect("keep");
    assert_eq!(fate_of(&k, &copy), Fate::Goes, "a whole home: {k:#?}");

    // the boundary git writes for `--depth 1`
    fs::write(home.join(".git").join("shallow"), format!("{tip}\n")).expect("shallow");
    drop(h);
    let k = keep(&idx, &src, &dest, NOW, true).expect("keep");
    assert_eq!(fate_of(&k, &copy), Fate::Waits, "{k:#?}");
    let why = why_of(&k, &copy);
    assert!(
        why.iter()
            .any(|w| w.contains("tiene la historia recortada")),
        "{why:?}"
    );
    assert!(copy.join(".git").exists(), "nothing was deleted");

    // a copy cut at the same commit has nothing the home lacks
    fs::write(copy.join(".git").join("shallow"), format!("{tip}\n")).expect("shallow");
    let k = keep(&idx, &src, &dest, NOW, false).expect("keep");
    assert_eq!(fate_of(&k, &copy), Fate::Goes, "{k:#?}");
}

/// Copies a folder with everything in it, `.git` included: the objects stay loose.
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

/// BUG-189 without the mark: the walk of the home fails, so it holds nothing for the copy.
#[test]
fn a_full_copy_waits_while_its_home_is_cut_without_a_mark() {
    let src = scratch("keep-unmarked-src");
    let dest = scratch("keep-unmarked-dest");
    let copy = src.join("cut");
    let r = repo_at(&copy, 400);
    commit(&r, &copy, "second.txt", NOW - 390 * DAY);
    let second = r.head().expect("head").target().expect("second");
    commit(&r, &copy, "third.txt", NOW - 385 * DAY);
    commit(&r, &copy, "fourth.txt", NOW - 380 * DAY);
    drop(r);
    let home = dest.join("o").join("cut");
    copy_tree(&copy, &home);
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    scan(&mut idx, &dest);
    let k = keep(&idx, &src, &dest, NOW, false).expect("keep");
    assert_eq!(fate_of(&k, &copy), Fate::Goes, "a whole home: {k:#?}");

    let hex = second.to_string();
    let object = home
        .join(".git")
        .join("objects")
        .join(&hex[..2])
        .join(&hex[2..]);
    let mut perm = fs::metadata(&object).expect("meta").permissions();
    #[allow(clippy::permissions_set_readonly_false)]
    perm.set_readonly(false);
    fs::set_permissions(&object, perm).expect("perm");
    fs::remove_file(object).expect("remove object");
    let k = keep(&idx, &src, &dest, NOW, true).expect("keep");
    assert_eq!(fate_of(&k, &copy), Fate::Waits, "{k:#?}");
    let says = |needle: &str| {
        k.repos
            .iter()
            .any(|r| r.why.iter().any(|w| w.contains(needle)))
    };
    assert!(says("tiene la historia recortada"), "{k:#?}");
    assert!(copy.join(".git").exists(), "nothing was deleted");
}

/// BUG-189: a home cloned with `--filter` has the commits and not every file of them.
#[test]
fn a_copy_waits_while_its_home_is_a_partial_clone() {
    let src = scratch("keep-partial-src");
    let dest = scratch("keep-partial-dest");
    let copy = idle_held_copy(&src, &dest, "partial");
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    scan(&mut idx, &dest);
    let k = keep(&idx, &src, &dest, NOW, false).expect("keep");
    assert_eq!(fate_of(&k, &copy), Fate::Goes, "a whole home: {k:#?}");

    // what `git clone --filter=blob:none` leaves in the configuration
    let home = Repository::open(dest.join("o").join("partial")).expect("open");
    home.config()
        .and_then(|mut c| c.set_bool("remote.origin.promisor", true))
        .expect("config");
    drop(home);
    let k = keep(&idx, &src, &dest, NOW, true).expect("keep");
    assert_eq!(fate_of(&k, &copy), Fate::Waits, "{k:#?}");
    let why = why_of(&k, &copy);
    assert!(
        why.iter().any(|w| w.contains("es un clon parcial")),
        "{why:?}"
    );
    assert!(copy.join(".git").exists(), "nothing was deleted");
}

/// Runs git in `dir`, with the dates of the commit it makes at `secs`; whether it succeeded.
fn git_at(dir: &Path, secs: i64, args: &[&str]) -> bool {
    let date = format!("{secs} +0000");
    std::process::Command::new("git")
        .args(["-c", "safe.directory=*", "-c", "user.name=t"])
        .args(["-c", "user.email=t@example.invalid"])
        .args(["-c", "commit.gpgsign=false", "-C"])
        .arg(dir)
        .args(args)
        .env("GIT_AUTHOR_DATE", &date)
        .env("GIT_COMMITTER_DATE", &date)
        .output()
        .expect("git")
        .status
        .success()
}

/// BUG-188: a reftable repository is indexed with unknown changes and stashes; holding its commits is not enough to let
/// it go.
#[test]
fn a_reftable_copy_whose_home_holds_its_commits_is_not_let_go() {
    let src = scratch("reftable-src");
    let dest = scratch("reftable-dest");
    let copy = src.join("widget");
    fs::create_dir_all(&copy).expect("mkdir");
    let then = NOW - 365 * DAY;
    if !git_at(
        &copy,
        then,
        &["init", "--ref-format=reftable", "-b", "main"],
    ) {
        eprintln!("skipped: this git cannot make a reftable repository");
        return;
    }
    let origin = "https://github.com/acme/widget.git";
    fs::write(copy.join("a.txt"), "one\n").expect("write");
    assert!(git_at(&copy, then, &["add", "a.txt"]));
    assert!(git_at(&copy, then, &["commit", "-m", "root"]));
    assert!(git_at(&copy, then, &["remote", "add", "origin", origin]));
    let home = dest.join("acme").join("widget");
    fs::create_dir_all(&home).expect("mkdir");
    assert!(git_at(
        &dest,
        then,
        &[
            "clone",
            "--ref-format=files",
            &url(&copy),
            &home.to_string_lossy()
        ]
    ));
    assert!(git_at(
        &home,
        then,
        &["remote", "set-url", "origin", origin]
    ));

    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, &src);
    let rows = idx.repositories().expect("rows");
    assert_eq!(rows.len(), 1);
    assert_eq!((rows[0].stash_count, rows[0].dirty_count), (None, None));

    let k = keep(&idx, &src, &dest, NOW, true).expect("keep");
    assert_eq!(fate_of(&k, &copy), Fate::Waits, "{k:#?}");
    let why = why_of(&k, &copy);
    assert!(
        why.iter().any(|w| w.starts_with("no se pudo abrir: ")),
        "{why:?}"
    );
    assert!(copy.join(".git").exists(), "nothing was deleted");

    // the plan finds the home holding every branch; `release` still does not call the folder held
    let p = organize::plan(&idx, &dest).expect("plan");
    let rel = organize::release(&idx, &p, &src).expect("release");
    assert!(!rel.releasable, "{rel:#?}");
    assert_eq!(rel.repos[0].state, organize::RepoState::Unknown, "{rel:#?}");
    assert!(
        rel.repos[0]
            .missing
            .iter()
            .any(|m| m.contains("son un reftable")),
        "{rel:#?}"
    );
}

/// The layout BUG-153 found: `<dest>\o\app` with a submodule's checkout at `shared\lib`, whose `.git` is a file
/// naming `app\.git\modules\shared\lib`, and which `app` does not track. `app` is a clone of the same project, so it
/// has the checkout's commit too. With `held`, `<dest>\o\lib` has it as well. Returns (dest, app, checkout).
fn leftover_checkout(name: &str, held: bool) -> (PathBuf, PathBuf, PathBuf) {
    let src = scratch(&format!("{name}-src"));
    let dest = scratch(&format!("{name}-dest"));
    let lib = src.join("lib");
    repo_at(&lib, 365);
    let app = dest.join("o").join("app");
    Repository::clone(&url(&lib), &app).expect("clone app");
    if held {
        Repository::clone(&url(&lib), dest.join("o").join("lib")).expect("clone lib");
    }
    let checkout = app.join("shared").join("lib");
    drop(Repository::clone(&url(&lib), &checkout).expect("clone checkout"));
    let gitdir = app.join(".git").join("modules").join("shared").join("lib");
    fs::create_dir_all(gitdir.parent().expect("parent")).expect("mkdir");
    fs::rename(checkout.join(".git"), &gitdir).expect("absorb");
    fs::write(
        checkout.join(".git"),
        "gitdir: ../../.git/modules/shared/lib\n",
    )
    .expect("gitfile");
    Repository::open(&gitdir)
        .expect("open gitdir")
        .config()
        .expect("config")
        .set_str("core.worktree", "../../../../shared/lib")
        .expect("worktree");
    (dest, app, checkout)
}

fn scanned(dest: &Path) -> Index {
    let mut idx = Index::open_in_memory().expect("index");
    scan(&mut idx, dest);
    idx
}

fn refusal_of(idx: &Index, folder: &Path, dest: &Path, delete: bool) -> String {
    keep(idx, folder, dest, NOW, delete)
        .expect_err("refused")
        .to_string()
}

#[test]
fn a_leftover_submodule_checkout_another_repository_holds_may_go_and_its_parent_is_not_the_holder()
{
    let (dest, _, checkout) = leftover_checkout("leftover-held", true);
    let idx = scanned(&dest);
    let k = keep(&idx, &checkout, &dest, NOW, false).expect("keep");
    assert_eq!(fate_of(&k, &checkout), Fate::Goes, "{:?}", k.repos);
    let held_by: Vec<String> = k.repos[0]
        .held_by
        .iter()
        .map(|h| h.to_lowercase().replace('/', "\\"))
        .collect();
    let lib = dest.join("o").join("lib");
    assert_eq!(held_by, vec![lib.to_string_lossy().to_lowercase()]);
    assert!(checkout.exists());
}

#[test]
fn a_leftover_submodule_checkout_only_its_parent_has_waits() {
    let (dest, _, checkout) = leftover_checkout("leftover-parent-only", false);
    let idx = scanned(&dest);
    let k = keep(&idx, &checkout, &dest, NOW, false).expect("keep");
    assert_eq!(fate_of(&k, &checkout), Fate::Waits, "{:?}", k.repos);
}

#[test]
fn a_leftover_submodule_checkout_with_a_commit_of_its_own_waits_and_names_it() {
    let (dest, _, checkout) = leftover_checkout("leftover-own", true);
    let r = Repository::open(&checkout).expect("open");
    commit(&r, &checkout, "only-here.txt", NOW - 300 * DAY);
    let branch = r
        .head()
        .expect("head")
        .shorthand()
        .expect("name")
        .to_owned();
    let idx = scanned(&dest);
    let k = keep(&idx, &checkout, &dest, NOW, false).expect("keep");
    assert_eq!(fate_of(&k, &checkout), Fate::Waits, "{:?}", k.repos);
    let why = why_of(&k, &checkout);
    assert!(
        why.iter()
            .any(|w| w.contains(" no tiene: ") && w.contains(&branch)),
        "{why:?}"
    );
}

#[test]
fn a_submodule_its_parent_tracks_is_not_judged_alone() {
    let (dest, app, checkout) = leftover_checkout("leftover-tracked", true);
    let head = Repository::open(&checkout)
        .expect("open")
        .head()
        .expect("head")
        .target()
        .expect("oid");
    let parent = Repository::open(&app).expect("open app");
    let mut index = parent.index().expect("index");
    index
        .add(&git2::IndexEntry {
            ctime: git2::IndexTime::new(0, 0),
            mtime: git2::IndexTime::new(0, 0),
            dev: 0,
            ino: 0,
            mode: 0o160_000,
            uid: 0,
            gid: 0,
            file_size: 0,
            id: head,
            flags: 0,
            flags_extended: 0,
            path: b"shared/lib".to_vec(),
        })
        .expect("gitlink");
    index.write().expect("write index");
    let why = refusal_of(&scanned(&dest), &checkout, &dest, false);
    assert!(why.contains("es un submódulo de "), "{why}");
}

#[test]
fn a_leftover_submodule_checkout_is_never_deleted_nor_moved() {
    let (dest, _, checkout) = leftover_checkout("leftover-delete", true);
    let idx = scanned(&dest);
    let why = refusal_of(&idx, &checkout, &dest, true);
    assert!(why.contains("--delete no lo borra"), "{why}");
    assert!(checkout.join(".git").is_file());
    let why = organize::moving_out(&idx, &checkout, &dest, NOW, false)
        .expect_err("refused")
        .to_string();
    assert!(why.contains("sounding organize intake"), "{why}");
}

#[test]
fn a_leftover_submodule_checkout_the_index_does_not_have_is_to_be_scanned_first() {
    let (dest, _, checkout) = leftover_checkout("leftover-unscanned", true);
    let idx = Index::open_in_memory().expect("index");
    let why = refusal_of(&idx, &checkout, &dest, false);
    assert!(why.contains("sounding scan "), "{why}");
}

#[test]
fn a_plain_folder_inside_the_destination_is_refused_as_before() {
    let (dest, app, _) = leftover_checkout("leftover-plain", true);
    let plain = app.join("plain");
    fs::create_dir_all(&plain).expect("mkdir");
    let why = refusal_of(&scanned(&dest), &plain, &dest, false);
    assert!(
        why.contains("está dentro del destino") && why.contains("sounding organize intake"),
        "{why}"
    );
}
