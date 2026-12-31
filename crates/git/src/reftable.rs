//! Repositories whose refs are stored as `extensions.refstorage = reftable`. libgit2 cannot open one, so the `github`
//! crate (a port of git's reftable backend) reads its refs and objects. [`open`] finds out that a folder is one, [`refs`]
//! lists what it names, [`snapshot`] here is what [`crate::snapshot`] gives for it, and [`read_text`] reads one content
//! for [`crate::read_texts`]. Reads only.
//!
//! What it does not read: the working tree and the stash, both kept as unknown; a repository whose `.git` is a file; one
//! whose objects are named by SHA-256.

use std::collections::{BinaryHeap, HashMap, HashSet};
use std::fmt::Display;
use std::path::{Path, PathBuf};

use domain::origin::without_credentials;
use domain::{CommitInfo, FileEntry, RefInfo, RefKind, RepoSnapshot};
use git2::{ErrorCode, Oid};
use github::git::commit::parse_commit;
use github::git::hash::ObjectId;
use github::git::object::ObjectType;
use github::git::repository::Repository;
use github::git::tag::parse_tag;
use github::git::tree_walk::TreeIter;

use crate::{BlobText, GitError, ScanLimits, root_commit};

/// The crate's view of the repository at `path` when it stores its refs as reftable; `None` for anything else (a
/// repository libgit2 can open, a folder that is not a repository, a damaged one).
#[must_use]
pub fn open(path: &Path) -> Option<Repository> {
    let dotgit = path.join(".git");
    let git_dir = if dotgit.is_dir() {
        dotgit
    } else {
        path.to_path_buf()
    };
    Repository::open(&git_dir)
        .ok()
        .filter(|r| r.refs.is_reftable())
}

/// `refs/heads/*` tips as `(name after refs/heads/, commit)`, and every ref name (`refs/...`).
pub type Refs = (Vec<(String, Oid)>, Vec<String>);

/// The refs of a reftable repository: see [`Refs`].
///
/// # Errors
/// The crate's words when the references cannot be read.
pub fn refs(repo: &Repository) -> Result<Refs, String> {
    let mut heads = Vec::new();
    let mut names = Vec::new();
    for (name, id) in repo.refs.for_each_ref().map_err(|e| e.to_string())? {
        if let Some(short) = name.strip_prefix("refs/heads/") {
            let oid = Oid::from_str(&id.to_hex()).map_err(|e| e.to_string())?;
            heads.push((short.to_owned(), oid));
        }
        names.push(name);
    }
    Ok((heads, names))
}

/// Hands the content `id` names to `each`, as [`crate::read_texts`] does for a repository libgit2 opens: what is not
/// there, cannot be read or is not a file's content is [`BlobText::Gone`].
pub fn read_text(
    repo: &Repository,
    id: &str,
    max_bytes: usize,
    each: &mut impl FnMut(&str, BlobText<'_>),
) {
    let Ok(oid) = ObjectId::from_hex(id, repo.odb.algo) else {
        each(id, BlobText::Gone);
        return;
    };
    // the size first, so that a content over the limit is never loaded
    match repo.odb.read_object_info(&oid) {
        Ok(Some((ObjectType::Blob, size))) if size > max_bytes => each(id, BlobText::Skipped),
        Ok(Some((ObjectType::Blob, _))) => match repo.odb.read_object(&oid) {
            Ok(Some((_, raw))) if is_binary(&raw) => each(id, BlobText::Skipped),
            Ok(Some((_, raw))) => each(id, BlobText::Text(&raw)),
            _ => each(id, BlobText::Gone),
        },
        _ => each(id, BlobText::Gone),
    }
}

/// libgit2's rule for binary content (`git_blob_is_binary`), so that a content is kept or left out whichever way it
/// is read: within the first 8000 bytes, a NUL, a UTF-16 or UTF-32 mark, or more than one control byte for every 128
/// printable ones.
fn is_binary(content: &[u8]) -> bool {
    let head = content.get(..8000).unwrap_or(content);
    let marks: [&[u8]; 3] = [&[0xFE, 0xFF], &[0xFF, 0xFE], &[0, 0, 0xFE, 0xFF]];
    if marks.iter().any(|mark| head.starts_with(mark)) {
        return true;
    }
    let text = head.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(head);
    let (mut printable, mut control) = (0_usize, 0_usize);
    for &byte in text {
        match byte {
            0 => return true,
            b'\t' | b'\n' | 0x0B | b'\r' => {}
            0x01..=0x07 | 0x0E..=0x1A | 0x1C..=0x1F | 0x7F => control = control.saturating_add(1),
            _ => printable = printable.saturating_add(1),
        }
    }
    (printable >> 7) < control
}

/// A failure of the `github` crate, or of an object it did not find, as this crate's error.
fn failed(what: impl Display) -> GitError {
    GitError::Git(git2::Error::from_str(&what.to_string()))
}

/// What [`crate::snapshot`] gives for the reftable repository `repo` at the canonical folder `root`. The changes of the
/// working tree and the stash are not read: they are unknown, never "none".
pub(crate) fn snapshot(
    repo: &Repository,
    root: PathBuf,
    limits: ScanLimits,
) -> Result<RepoSnapshot, GitError> {
    // the `.git/HEAD` file of a reftable repository holds a placeholder: HEAD is read from the reference store
    let resolved = repo.refs.resolve_ref("HEAD").map_err(failed)?;
    let head_ref = resolved
        .as_ref()
        .map(|(name, _)| name)
        .filter(|name| name.starts_with("refs/heads/"))
        .cloned();
    let head = resolved.map(|(_, id)| id);
    let (files, commits, commits_truncated, cut_points) = match &head {
        Some(id) => {
            let history = read_history(repo, id, limits.max_commits)?;
            (
                read_files(repo, history.tree)?,
                history.commits,
                history.truncated,
                history.cut_points,
            )
        }
        None => (Vec::new(), Vec::new(), false, 0),
    };
    Ok(RepoSnapshot {
        root,
        head: head.map(|id| id.to_hex()),
        head_ref,
        refs: read_refs(repo)?,
        files,
        root_commit: root_commit(&commits, commits_truncated, repo.grafts.is_shallow()),
        origin: read_origin(repo)?,
        dirty_count: None,
        dirty_hash: None,
        stashes: None,
        linked_worktree: false,
        commits,
        commits_truncated,
        cut_points,
    })
}

fn read_refs(repo: &Repository) -> Result<Vec<RefInfo>, GitError> {
    let mut out = Vec::new();
    for (name, id) in repo.refs.for_each_ref().map_err(failed)? {
        let kind = if name.starts_with("refs/heads/") {
            RefKind::LocalBranch
        } else if name.starts_with("refs/remotes/") {
            RefKind::RemoteBranch
        } else if name.starts_with("refs/tags/") {
            RefKind::Tag
        } else {
            RefKind::Other
        };
        let target = peel_to_commit(repo, id).map(|c| c.to_hex());
        out.push(RefInfo { name, kind, target });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

/// The commit `id` names, through any annotated tags; `None` for anything else or what cannot be read.
fn peel_to_commit(repo: &Repository, mut id: ObjectId) -> Option<ObjectId> {
    loop {
        match repo.odb.read_object_info(&id).ok()?? {
            (ObjectType::Commit, _) => return Some(id),
            (ObjectType::Tag, _) => {
                let (_, raw) = repo.odb.read_object(&id).ok()??;
                id = parse_tag(&raw, repo.odb.algo)?.object;
            }
            _ => return None,
        }
    }
}

/// What the header and the message of a commit object say, as [`CommitInfo`] keeps them.
#[derive(Debug, PartialEq, Eq)]
struct Header {
    author_name: String,
    author_email: String,
    author_time: i64,
    committer_time: i64,
    summary: String,
}

/// Reads the author, the committer's time and the summary of a raw commit object. A time that is not a number, or does
/// not fit, is 0. The bytes are read as UTF-8 whatever an `encoding` header says, as for every other repository. The
/// summary is the first paragraph of the message on one line.
fn parse_header(raw: &[u8]) -> Header {
    // the header ends at the first empty line; the lines of a signature start with a space, so none of them is empty
    let (head, message) = match raw.windows(2).position(|w| w == b"\n\n") {
        Some(at) => {
            let (head, rest) = raw.split_at(at);
            (head, rest.get(2..).unwrap_or_default())
        }
        None => (raw, &[][..]),
    };
    let line = |key: &[u8]| {
        head.split(|&b| b == b'\n')
            .find_map(|l| l.strip_prefix(key))
            .unwrap_or_default()
    };
    let (author_name, author_email, author_time) = identity(line(b"author "));
    let (_, _, committer_time) = identity(line(b"committer "));
    let summary = String::from_utf8_lossy(message)
        .lines()
        .map(str::trim)
        .skip_while(|l| l.is_empty())
        .take_while(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    Header {
        author_name,
        author_email,
        author_time,
        committer_time,
        summary,
    }
}

/// `Name <email> <seconds> <zone>`. Without the angle brackets the whole line is the name and the time is 0.
fn identity(line: &[u8]) -> (String, String, i64) {
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim().to_owned();
    let mut close = line.rsplitn(2, |&b| b == b'>');
    let after = close.next().unwrap_or_default();
    let Some(before) = close.next() else {
        return (text(line), String::new(), 0);
    };
    let mut open = before.rsplitn(2, |&b| b == b'<');
    let email = open.next().unwrap_or_default();
    let Some(name) = open.next() else {
        return (text(line), String::new(), 0);
    };
    let time = std::str::from_utf8(after)
        .ok()
        .and_then(|s| s.split_ascii_whitespace().next())
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    (text(name), text(email), time)
}

/// One commit read from the store, its parents as the grafts and the shallow mark leave them.
struct Stored {
    tree: ObjectId,
    parents: Vec<ObjectId>,
    header: Header,
}

/// The commit `id`, or `None` when it is not in the repository.
fn read_commit(repo: &Repository, id: &ObjectId) -> Result<Option<Stored>, GitError> {
    let Some((kind, raw)) = repo.odb.read_object(id).map_err(failed)? else {
        return Ok(None);
    };
    let parsed = (kind == ObjectType::Commit)
        .then(|| parse_commit(&raw, repo.odb.algo))
        .flatten();
    let Some(mut commit) = parsed else {
        return Err(failed(format!("el objeto {id} no es un commit legible")));
    };
    repo.grafts.apply(id, &mut commit);
    Ok(Some(Stored {
        tree: commit.tree,
        parents: commit.parents,
        header: parse_header(&raw),
    }))
}

struct History {
    /// The tree of HEAD's commit.
    tree: ObjectId,
    commits: Vec<CommitInfo>,
    truncated: bool,
    cut_points: usize,
}

/// The commits reachable from `head` through the parents that are there, newest first by committer time (ties by id),
/// each once, at most `max` of them listed; all are walked, so that every parent that is not there is counted.
fn read_history(repo: &Repository, head: &ObjectId, max: usize) -> Result<History, GitError> {
    let Some(first) = read_commit(repo, head)? else {
        return Err(failed(format!("el commit {head} de HEAD no está")));
    };
    let tree = first.tree.clone();
    let mut seen = HashSet::from([head.clone()]);
    let mut missing = HashSet::new();
    let mut queue = BinaryHeap::from([(first.header.committer_time, head.clone())]);
    let mut waiting = HashMap::from([(head.clone(), first)]);
    let mut commits = Vec::new();
    let mut beyond = false;
    let mut cut_points = 0_usize;
    while let Some((_, id)) = queue.pop() {
        let Some(commit) = waiting.remove(&id) else {
            continue;
        };
        let mut lacks = false;
        for parent in &commit.parents {
            if seen.insert(parent.clone()) {
                match read_commit(repo, parent)? {
                    Some(found) => {
                        queue.push((found.header.committer_time, parent.clone()));
                        waiting.insert(parent.clone(), found);
                    }
                    None => {
                        missing.insert(parent.clone());
                    }
                }
            }
            lacks |= missing.contains(parent);
        }
        if lacks {
            cut_points = cut_points.saturating_add(1);
        }
        if commits.len() < max {
            commits.push(CommitInfo {
                id: id.to_hex(),
                parents: commit.parents.iter().map(ObjectId::to_hex).collect(),
                author_name: commit.header.author_name,
                author_email: commit.header.author_email,
                author_time: commit.header.author_time,
                committer_time: commit.header.committer_time,
                summary: commit.header.summary,
            });
        } else {
            beyond = true;
        }
    }
    Ok(History {
        tree,
        commits,
        truncated: beyond || cut_points > 0,
        cut_points,
    })
}

/// The files under `tree` with their sizes, sorted by path; submodule entries are left out.
fn read_files(repo: &Repository, tree: ObjectId) -> Result<Vec<FileEntry>, GitError> {
    let mut out = Vec::new();
    let mut folders = vec![(String::new(), tree)];
    while let Some((folder, id)) = folders.pop() {
        let Some((ObjectType::Tree, raw)) = repo.odb.read_object(&id).map_err(failed)? else {
            return Err(failed(format!("no se pudo leer el árbol {id}")));
        };
        for entry in TreeIter::new(&raw, repo.odb.algo.rawsz()) {
            let entry = entry.map_err(failed)?;
            let path = format!("{folder}{}", String::from_utf8_lossy(entry.name));
            match entry.mode {
                0o040_000 => folders.push((format!("{path}/"), entry.oid)),
                0o160_000 => {}
                _ => {
                    let Some((_, size)) = repo.odb.read_object_info(&entry.oid).map_err(failed)?
                    else {
                        return Err(failed(format!("no está el contenido de {path}")));
                    };
                    out.push(FileEntry {
                        path,
                        size: u64::try_from(size).unwrap_or(u64::MAX),
                        blob_id: entry.oid.to_hex(),
                    });
                }
            }
        }
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(out)
}

/// The URL of `origin` in the repository's own configuration, without credentials.
fn read_origin(repo: &Repository) -> Result<Option<String>, GitError> {
    let config = git2::Config::open(&repo.common_dir.join("config"))?;
    match config.get_string("remote.origin.url") {
        Ok(url) => Ok(Some(without_credentials(&url))),
        Err(e) if e.code() == ErrorCode::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::process::Command;

    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "sounding-git-reftable-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create folder");
        dir
    }

    fn git(dir: &Path, args: &[&str]) -> (String, bool) {
        let out = Command::new("git")
            .args([
                "-c",
                "safe.directory=*",
                "-c",
                "user.name=Ana María",
                "-c",
                "user.email=ana@example.invalid",
                "-c",
                "commit.gpgsign=false",
                "-c",
                "tag.gpgsign=false",
                "-c",
                "core.autocrlf=false",
                "-C",
            ])
            .arg(dir)
            .args(args)
            .output()
            .expect("git");
        (
            String::from_utf8_lossy(&out.stdout).trim().to_owned(),
            out.status.success(),
        )
    }

    /// An empty reftable repository at `dir`; `false` when this git cannot make one.
    fn init_reftable(dir: &Path) -> bool {
        git(dir, &["init", "--ref-format=reftable", "-b", "main"]).1
    }

    #[test]
    fn a_reftable_repository_is_read_with_unknown_changes_and_stashes() {
        let dir = scratch("read");
        if !init_reftable(&dir) {
            eprintln!("skipped: this git cannot make a reftable repository");
            return;
        }
        assert!(
            git2::Repository::open(&dir).is_err(),
            "premise: libgit2 cannot open a reftable repository"
        );
        let password = "pass-word-123";
        let url = format!("https://someone:{password}@github.com/inovacc/omni.git");
        assert!(git(&dir, &["remote", "add", "origin", &url]).1);
        fs::write(dir.join("a.txt"), "one\n").expect("write");
        assert!(git(&dir, &["add", "a.txt"]).1);
        assert!(git(&dir, &["commit", "-m", "root"]).1);
        assert!(git(&dir, &["tag", "-a", "v1", "-m", "first"]).1);
        fs::create_dir_all(dir.join("sub")).expect("mkdir");
        fs::write(dir.join("sub").join("b.txt"), "three\n").expect("write");
        assert!(git(&dir, &["add", "sub"]).1);
        assert!(git(&dir, &["commit", "-m", "second\nline", "-m", "body"]).1);
        let (head, _) = git(&dir, &["rev-parse", "HEAD"]);
        let (first, _) = git(&dir, &["rev-parse", "v1^{commit}"]);

        let snap = crate::snapshot(&dir, ScanLimits::default()).expect("snapshot");
        assert_eq!(snap.root, crate::canonical_root(&dir).expect("root"));
        assert_eq!(snap.head.as_deref(), Some(head.as_str()));
        assert_eq!(snap.head_ref.as_deref(), Some("refs/heads/main"));
        let files: Vec<(&str, u64)> = snap
            .files
            .iter()
            .map(|f| (f.path.as_str(), f.size))
            .collect();
        assert_eq!(files, [("a.txt", 4), ("sub/b.txt", 6)]);
        let refs: Vec<(&str, RefKind, Option<&str>)> = snap
            .refs
            .iter()
            .map(|r| (r.name.as_str(), r.kind, r.target.as_deref()))
            .collect();
        assert_eq!(
            refs,
            [
                ("refs/heads/main", RefKind::LocalBranch, Some(head.as_str())),
                ("refs/tags/v1", RefKind::Tag, Some(first.as_str())),
            ]
        );
        assert_eq!(
            snap.origin.as_deref(),
            Some("https://github.com/inovacc/omni.git")
        );
        let commits: Vec<(&str, &str)> = snap
            .commits
            .iter()
            .map(|c| (c.id.as_str(), c.summary.as_str()))
            .collect();
        assert_eq!(
            commits,
            [(head.as_str(), "second line"), (first.as_str(), "root")]
        );
        assert_eq!(snap.commits[0].author_name, "Ana María");
        assert_eq!(snap.commits[0].author_email, "ana@example.invalid");
        assert_eq!(snap.commits[0].parents, std::slice::from_ref(&first));
        assert!(snap.commits[0].author_time > 0);
        assert_eq!(snap.root_commit.as_deref(), Some(first.as_str()));
        assert!(!snap.commits_truncated);
        assert_eq!(snap.dirty_count, None);
        assert_eq!(snap.dirty_hash, None);
        assert_eq!(snap.stash_count(), None);

        let limited = crate::snapshot(&dir, ScanLimits { max_commits: 1 }).expect("snapshot");
        assert_eq!(limited.commits.len(), 1);
        assert!(limited.commits_truncated);
        assert_eq!(limited.root_commit, None);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn an_unborn_reftable_repository_has_no_head_and_is_not_an_error() {
        let dir = scratch("unborn");
        if !init_reftable(&dir) {
            eprintln!("skipped: this git cannot make a reftable repository");
            return;
        }
        let snap = crate::snapshot(&dir, ScanLimits::default()).expect("snapshot");
        assert_eq!(snap.head, None);
        assert_eq!(snap.head_ref, None);
        assert!(snap.commits.is_empty());
        assert!(snap.files.is_empty());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_damaged_repository_that_is_not_reftable_keeps_libgit2s_error() {
        let dir = scratch("damaged");
        git2::Repository::init(&dir).expect("init");
        fs::remove_file(dir.join(".git").join("HEAD")).expect("remove HEAD");
        assert!(open(&dir).is_none());
        assert!(matches!(
            crate::snapshot(&dir, ScanLimits::default()),
            Err(GitError::NotARepository { .. } | GitError::Git(_))
        ));
        let _ = fs::remove_dir_all(dir);
    }

    /// What [`crate::read_texts`] says of each id: the text, or why there is none.
    fn texts(dir: &Path, ids: &[String], max_bytes: usize) -> Vec<String> {
        let mut out = Vec::new();
        crate::read_texts(dir, ids, max_bytes, |_, text| {
            out.push(match text {
                BlobText::Text(bytes) => String::from_utf8_lossy(bytes).into_owned(),
                BlobText::Skipped => "<skipped>".to_owned(),
                BlobText::Gone => "<gone>".to_owned(),
            });
        })
        .expect("read");
        out
    }

    #[test]
    fn contents_of_a_reftable_repository_are_read_by_id_with_the_same_limits() {
        let dir = scratch("texts");
        if !init_reftable(&dir) {
            eprintln!("skipped: this git cannot make a reftable repository");
            return;
        }
        fs::write(dir.join("a.txt"), "one\n").expect("write");
        fs::write(dir.join("big.txt"), "larger than the limit\n").expect("write");
        fs::write(dir.join("bin"), b"a\0b").expect("write");
        assert!(git(&dir, &["add", "."]).1);
        assert!(git(&dir, &["commit", "-m", "root"]).1);
        let id = |name: &str| git(&dir, &["rev-parse", &format!("HEAD:{name}")]).0;
        let ids = [
            id("a.txt"),
            id("big.txt"),
            id("bin"),
            "1".repeat(40),
            "not an id".to_owned(),
            git(&dir, &["rev-parse", "HEAD"]).0,
        ];
        assert_eq!(
            texts(&dir, &ids, 8),
            [
                "one\n",
                "<skipped>",
                "<skipped>",
                "<gone>",
                "<gone>",
                "<gone>"
            ]
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_folder_that_is_not_a_repository_still_fails_to_be_read() {
        let dir = scratch("no-repository");
        assert!(matches!(
            crate::read_texts(&dir, &[], 8, |_, _| {}),
            Err(GitError::NotARepository { .. } | GitError::Git(_))
        ));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn binary_content_is_told_as_libgit2_tells_it() {
        let dir = scratch("binary");
        let repo = git2::Repository::init(&dir).expect("init");
        let mut late_nul = vec![b'a'; 8000];
        late_nul.push(0);
        let mut few_controls = vec![b'a'; 128];
        few_controls.push(1);
        let samples: [&[u8]; 11] = [
            b"",
            b"plain text\r\n\twith\x0b space\x0c\x08\x1b",
            b"a\0b",
            b"\x01",
            b"\x7f",
            &few_controls,
            &late_nul,
            b"\xef\xbb\xbftext",
            b"\xfe\xffab",
            b"\xff\xfeab",
            "acentos: ñandú".as_bytes(),
        ];
        for sample in samples {
            let blob = repo
                .find_blob(repo.blob(sample).expect("blob"))
                .expect("find");
            assert_eq!(is_binary(sample), blob.is_binary(), "{sample:?}");
        }
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_commit_header_is_read_whatever_it_holds() {
        let raw = b"tree 0\nparent 1\nauthor Ana de la Cruz <a@x> 100 +0100\ncommitter C <c@x> 200 -0300\n\
encoding ISO-8859-1\ngpgsig -----BEGIN PGP SIGNATURE-----\n \n abc\n -----END PGP SIGNATURE-----\n\n\
\n  A subject\n over two lines  \n\nbody\n";
        assert_eq!(
            parse_header(raw),
            Header {
                author_name: "Ana de la Cruz".to_owned(),
                author_email: "a@x".to_owned(),
                author_time: 100,
                committer_time: 200,
                summary: "A subject over two lines".to_owned(),
            }
        );
        // an empty name, a negative time, a time that does not fit, and no message
        let raw = b"tree 0\nauthor  <a@x> -5 +0000\ncommitter C <c@x> 99999999999999999999 +0000\n";
        let header = parse_header(raw);
        assert_eq!(header.author_name, "");
        assert_eq!(header.author_time, -5);
        assert_eq!(header.committer_time, 0);
        assert_eq!(header.summary, "");
        // no brackets at all
        assert_eq!(
            identity(b"nobody 12"),
            ("nobody 12".to_owned(), String::new(), 0)
        );
    }
}
