//! `sounding organize intake`: a repository carried whole into the intake, then deleted where it was; nothing that differs is
//! ever deleted.

use std::fs;
use std::path::{Path, PathBuf};

use git2::{Repository, Signature};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sounding-intake-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    if let Some(w) = organize::work_area(&dir) {
        let _ = fs::remove_dir_all(w);
    }
    fs::create_dir_all(&dir).expect("mkdir");
    dir
}

fn repo_with_commit(dir: &Path) {
    fs::create_dir_all(dir).expect("mkdir");
    let r = Repository::init(dir).expect("init");
    fs::write(dir.join("a.txt"), "a").expect("write");
    let mut idx = r.index().expect("index");
    idx.add_path(Path::new("a.txt")).expect("add");
    let tree = r.find_tree(idx.write_tree().expect("tree")).expect("find");
    let sig = Signature::now("t", "t@example.invalid").expect("sig");
    r.commit(Some("HEAD"), &sig, &sig, "one", &tree, &[])
        .expect("commit");
}

#[test]
fn a_folder_whose_git_is_a_file_stays_where_it_is() {
    let src = scratch("gitfile");
    let dest = scratch("gitfile-dest");
    let p = src.join("shared").join("lib");
    fs::create_dir_all(&p).expect("mkdir");
    fs::write(p.join(".git"), "gitdir: ../../.git/modules/shared/lib\n").expect("gitfile");
    fs::write(p.join("a.txt"), "a").expect("write");

    let t = organize::intake(&src, &dest, std::slice::from_ref(&p), true).expect("intake");

    assert_eq!(t.repos[0].outcome, organize::Carried::Kept, "{:?}", t.repos);
    assert!(
        t.repos[0]
            .why
            .iter()
            .any(|w| w.contains("su .git es un archivo")),
        "{:?}",
        t.repos[0].why
    );
    assert!(p.join("a.txt").exists(), "nothing is deleted");
    assert!(
        !organize::staged_path(&dest, &p).exists(),
        "nothing is copied"
    );
    let _ = fs::remove_dir_all(src);
    let _ = fs::remove_dir_all(dest);
}

#[test]
fn a_repository_travels_whole_into_the_intake_and_leaves_where_it_was() {
    let src = scratch("src");
    let dest = scratch("dest");
    let p = src.join("proj");
    repo_with_commit(&p);
    fs::write(p.join(".gitignore"), ".env\ntarget/\n").expect("write");
    fs::write(p.join(".env"), "secret-free placeholder").expect("write");
    fs::write(p.join("draft.md"), "not committed").expect("write");
    fs::create_dir_all(p.join("target").join("debug")).expect("mkdir");
    fs::write(p.join("target").join("debug").join("x.bin"), "built").expect("write");
    repo_with_commit(&p.join("sub"));

    let roots = vec![p.clone(), p.join("sub")];
    // a copy (no delete) leaves out what a build makes again
    let t = organize::intake(&src, &dest, &roots, false).expect("copy");
    assert_eq!(t.repos.len(), 1, "the nested one travels inside its parent");
    assert_eq!(
        t.repos[0].outcome,
        organize::Carried::Copied,
        "{:?}",
        t.repos
    );
    let staged = organize::staged_path(&dest, &p);
    assert!(
        staged.starts_with(organize::intake_area(&dest)) && !staged.starts_with(&dest),
        "{}",
        staged.display()
    );
    assert!(
        !staged.join("target").exists(),
        "what a build makes again stays out"
    );
    assert!(p.exists(), "a copy deletes nothing");

    let t = organize::intake(&src, &dest, &roots, true).expect("move");
    assert_eq!(
        t.repos[0].outcome,
        organize::Carried::Moved,
        "{:?}",
        t.repos
    );
    assert!(!p.exists(), "the source is gone");
    for kept in [
        ".env",
        "draft.md",
        "a.txt",
        ".git/HEAD",
        "sub/.git/HEAD",
        "sub/a.txt",
    ] {
        assert!(staged.join(kept).exists(), "{kept} travelled");
    }
    Repository::open(&staged).expect("the copy is a repository");
}

/// On the same drive a move is a rename: the folder goes whole, what a build made included, and nothing is copied.
#[test]
fn on_the_same_drive_a_move_renames_the_folder_into_the_intake() {
    let dest = scratch("rename-dest");
    // a leftover of an older layout under the destination itself
    let old = dest.join("_sin-origin");
    let p = old.join("proj");
    repo_with_commit(&p);
    fs::create_dir_all(p.join("target")).expect("mkdir");
    fs::write(p.join("target").join("x.bin"), "built").expect("write");

    let t = organize::intake(&old, &dest, std::slice::from_ref(&p), true).expect("move");
    assert_eq!(
        t.repos[0].outcome,
        organize::Carried::Moved,
        "{:?}",
        t.repos
    );
    let staged = organize::staged_path(&dest, &p);
    assert!(!p.exists());
    assert!(
        !old.exists(),
        "a leftover folder the intake empties goes too"
    );
    assert!(
        staged.join("target").join("x.bin").exists(),
        "a rename takes the folder whole"
    );
    assert!(t.repos[0].files >= 2, "{:?}", t.repos);

    let inside = organize::intake_area(&dest);
    assert!(
        organize::intake(&inside, &dest, &[], true).is_err(),
        "Sounding's own area is never carried"
    );
    assert!(
        organize::intake(&dest, &dest, &[], true).is_err(),
        "nor the destination itself"
    );
}

#[test]
fn a_file_already_in_the_intake_with_another_content_keeps_the_source() {
    let src = scratch("clash-src");
    let dest = scratch("clash-dest");
    let p = src.join("proj");
    repo_with_commit(&p);
    let staged = organize::staged_path(&dest, &p);
    fs::create_dir_all(&staged).expect("mkdir");
    fs::write(staged.join("a.txt"), "another").expect("write");

    let t = organize::intake(&src, &dest, std::slice::from_ref(&p), true).expect("intake");
    assert_eq!(t.repos[0].outcome, organize::Carried::Kept, "{:?}", t.repos);
    assert!(p.exists(), "nothing that differs is deleted");
    assert_eq!(
        fs::read_to_string(staged.join("a.txt")).expect("read"),
        "another",
        "nothing in the intake is overwritten"
    );
}

#[test]
fn a_source_that_changed_after_its_copy_brings_the_copy_up_to_date_and_then_goes() {
    let src = scratch("changed-src");
    let dest = scratch("changed-dest");
    let p = src.join("proj");
    repo_with_commit(&p);
    let t = organize::intake(&src, &dest, std::slice::from_ref(&p), false).expect("copy");
    assert_eq!(
        t.repos[0].outcome,
        organize::Carried::Copied,
        "{:?}",
        t.repos
    );
    fs::write(p.join("a.txt"), "edited after the copy").expect("write");

    let t = organize::intake(&src, &dest, std::slice::from_ref(&p), true).expect("move");
    assert_eq!(
        t.repos[0].outcome,
        organize::Carried::Moved,
        "{:?}",
        t.repos
    );
    assert!(!p.exists());
    assert_eq!(
        fs::read_to_string(organize::staged_path(&dest, &p).join("a.txt")).expect("read"),
        "edited after the copy"
    );
}
