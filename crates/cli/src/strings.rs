//! `sounding strings` and the indexed side of `sounding ask` (operator, 2026-12-09: *"algo que indexe basado en las
//! strings de los archivos y los almacene con la ruta del archivo"*).
//!
//! `strings` reads, for every project under the home, the file contents the text index does not hold yet, and stores
//! the words of each one (`index::words`). The index already keeps each file's path beside the id of its content, so
//! a word then leads to its files. A content is read once however many files, copies or submodules share it, and a
//! run that stops is continued by the next one.
//!
//! `ask` then answers from the index: for each term, the files whose content holds every word of the term, grouped by
//! project. A repository nested in a project (a submodule under `shared/`) counts for that project, its paths
//! prefixed with where it sits. The index knows files, not lines.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Result, bail};
use index::Index;
use serde::Serialize;

use crate::ask::{Ask, asked_terms};

/// A file larger than this is not text to index (the limit of the direct search).
const MAX_FILE_BYTES: usize = 1_048_576;
/// Contents read and stored per transaction.
const BATCH: usize = 1000;
/// Folders named beside a project, the ones with most matching files.
const TOP_FOLDERS: usize = 3;

/// A path compared the way Windows does: separators as `/`, no trailing one, lower case.
fn key(path: &str) -> String {
    path.replace('\\', "/").trim_end_matches('/').to_lowercase()
}

/// Which indexed repositories a run is about.
#[derive(Debug, Clone, Copy)]
pub enum Scope<'a> {
    /// The projects under the home folder, or one organization's.
    Home { org: Option<&'a str> },
    /// The repositories at or under a folder (what a scan of it brought).
    Under(&'a Path),
    /// Every repository the index holds.
    All,
}

/// An indexed repository: the project it belongs to and where it sits inside it.
struct Placed {
    id: i64,
    root: String,
    /// `<org>/<repo>` for a project under the home, as the folders are written; the repository's folder otherwise.
    project: String,
    /// Empty for the project's own repository; `shared/net/` for one nested there.
    prefix: String,
}

/// Where a repository sits under the home.
enum Place {
    /// `<home>\<org>\<repo>` or deeper: organization, `<org>/<repo>`, and the path inside the project.
    Project(String, String, String),
    /// Under the home, but not in an organization (`worktrees`, a name starting with `_` or `.`, a loose folder).
    Aside,
    Outside,
}

fn place(home_key: &str, root: &str) -> Place {
    let shown = root.replace('\\', "/");
    let root_key = key(root);
    let Some(rest_key) = root_key
        .strip_prefix(home_key)
        .and_then(|s| s.strip_prefix('/'))
    else {
        return Place::Outside;
    };
    // The same tail with the letters as written, taken by its parts: lower case never adds or removes a `/`, while
    // the byte length of the text can change.
    let depth = rest_key.split('/').count();
    let mut parts: Vec<&str> = shown
        .trim_end_matches('/')
        .rsplitn(depth + 1, '/')
        .take(depth)
        .collect();
    parts.reverse();
    let [o, name, inner @ ..] = parts.as_slice() else {
        return Place::Aside;
    };
    if o.starts_with('_') || o.starts_with('.') || o.eq_ignore_ascii_case("worktrees") {
        return Place::Aside;
    }
    Place::Project(
        (*o).to_owned(),
        format!("{o}/{name}"),
        inner.iter().map(|p| format!("{p}/")).collect(),
    )
}

/// The indexed repositories of a scope, by project. Under the home a repository is named by its project
/// (`<org>/<repo>`, a nested one with where it sits); the folders there that are not organizations are left out, as
/// `sounding projects` leaves them. Outside the home it is named by its folder.
fn placed(idx: &Index, home: Option<&Path>, scope: Scope<'_>) -> Result<Vec<Placed>> {
    let home_key = home.map(|h| key(&h.to_string_lossy()));
    let under_key = match scope {
        Scope::Under(folder) => Some(key(&folder.to_string_lossy())),
        _ => None,
    };
    let mut out = Vec::new();
    for r in idx.repositories()? {
        if let Some(under) = &under_key {
            let root_key = key(&r.root);
            let inside = root_key == *under
                || root_key
                    .strip_prefix(under.as_str())
                    .is_some_and(|rest| rest.starts_with('/'));
            if !inside {
                continue;
            }
        }
        let place = home_key
            .as_deref()
            .map_or(Place::Outside, |h| place(h, &r.root));
        let (project, prefix) = match (place, scope) {
            (Place::Project(org, project, prefix), Scope::Home { org: want }) => {
                if want.is_some_and(|w| !org.eq_ignore_ascii_case(w)) {
                    continue;
                }
                (project, prefix)
            }
            (Place::Project(_, project, prefix), _) => (project, prefix),
            (Place::Aside | Place::Outside, Scope::Home { .. }) | (Place::Aside, Scope::All) => {
                continue;
            }
            (Place::Aside | Place::Outside, _) => (r.root.replace('\\', "/"), String::new()),
        };
        out.push(Placed {
            id: r.id,
            root: r.root.clone(),
            project,
            prefix,
        });
    }
    out.sort_by(|a, b| (&a.project, &a.prefix).cmp(&(&b.project, &b.prefix)));
    Ok(out)
}

/// What one run of `sounding strings` did.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Indexed {
    /// Repositories looked at.
    pub repositories: usize,
    /// Contents whose words were stored in this run.
    pub read: u64,
    /// Contents left out in this run: binary or too large.
    pub skipped: u64,
    /// Contents the index names that their repository no longer holds: a rescan is due there.
    pub gone: u64,
    /// Repositories that could not be opened, with the reason.
    pub unreadable: Vec<String>,
    /// Distinct contents with their words in the index, after the run.
    pub total_read: u64,
    /// Distinct contents left out, after the run.
    pub total_skipped: u64,
    pub millis: u64,
}

/// Stores the words of every file content of the scope's repositories that the text index lacks. `each` is told
/// about every repository that brought new contents: its name and how many. `home` names the projects; without it
/// a repository is named by its folder.
///
/// # Errors
/// Fails when the index cannot be read or written; a repository that cannot be opened is named in the result.
pub fn index(
    idx: &mut Index,
    home: Option<&Path>,
    scope: Scope<'_>,
    mut each: impl FnMut(&str, u64),
) -> Result<Indexed> {
    let started = Instant::now();
    let repos = placed(idx, home, scope)?;
    let mut out = Indexed {
        repositories: repos.len(),
        ..Indexed::default()
    };
    for repo in &repos {
        let missing = idx.text_missing(repo.id)?;
        if missing.is_empty() {
            continue;
        }
        let mut stored = 0_u64;
        let mut batch: Vec<(String, Option<String>)> = Vec::with_capacity(BATCH);
        let mut to_read: Vec<String> = Vec::with_capacity(BATCH);
        for chunk in missing.chunks(BATCH) {
            batch.clear();
            to_read.clear();
            for (blob, size) in chunk {
                if usize::try_from(*size).is_ok_and(|s| s <= MAX_FILE_BYTES) {
                    to_read.push(blob.clone());
                } else {
                    out.skipped += 1;
                    batch.push((blob.clone(), None));
                }
            }
            let read = git::read_texts(
                Path::new(&repo.root),
                &to_read,
                MAX_FILE_BYTES,
                |blob, text| match text {
                    git::BlobText::Text(bytes) => {
                        out.read += 1;
                        stored += 1;
                        let words = index::words(&String::from_utf8_lossy(bytes));
                        batch.push((blob.to_owned(), Some(words)));
                    }
                    git::BlobText::Skipped => {
                        out.skipped += 1;
                        batch.push((blob.to_owned(), None));
                    }
                    // Not recorded: another repository, or this one after a rescan, may hold it.
                    git::BlobText::Gone => out.gone += 1,
                },
            );
            if let Err(e) = read {
                out.unreadable
                    .push(format!("{}{}: {e}", repo.project, repo.prefix_note()));
                break;
            }
            idx.save_text(&batch)?;
        }
        if stored > 0 {
            each(&format!("{}{}", repo.project, repo.prefix_note()), stored);
        }
    }
    (out.total_read, out.total_skipped) = idx.text_counts()?;
    out.millis = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    Ok(out)
}

impl Placed {
    /// ` (shared/net)` for a nested repository, nothing for the project's own.
    fn prefix_note(&self) -> String {
        if self.prefix.is_empty() {
            String::new()
        } else {
            format!(" ({})", self.prefix.trim_end_matches('/'))
        }
    }
}

/// The closing line of `sounding strings`.
#[must_use]
pub fn indexed_text(i: &Indexed) -> String {
    let mut out = format!(
        "{} repositorios, {} contenidos nuevos con sus palabras, {} dejados fuera (binarios o de más de 1 MiB) en {:.1} s\níndice de strings: {} contenidos con palabras, {} dejados fuera\n",
        i.repositories,
        i.read,
        i.skipped,
        Duration::from_millis(i.millis).as_secs_f64(),
        i.total_read,
        i.total_skipped
    );
    if i.gone > 0 {
        out.push_str(&format!(
            "{} contenidos ya no están en su repositorio: `sounding repo rescan` pone el índice al día\n",
            i.gone
        ));
    }
    for u in &i.unreadable {
        out.push_str(&format!("no se pudo leer {u}\n"));
    }
    out
}

/// One project that holds a term.
#[derive(Debug, Clone, Serialize)]
pub struct Hit {
    /// `<org>/<repo>`.
    pub project: String,
    pub files: u64,
    /// The top-level folders with most matching files, most first.
    pub folders: Vec<(String, u64)>,
    /// The first files, as `path:line` (the first line that holds the term's first word), or the path alone when
    /// the file could not be read again or the word is written there another way (an accent, for one).
    pub paths: Vec<String>,
}

/// The 1-based number of the first line of `text` that holds `word` (lower case), whatever the case of the text's
/// ASCII letters.
fn first_line(text: &[u8], word: &str) -> Option<usize> {
    let needle = word.as_bytes();
    if needle.is_empty() {
        return None;
    }
    text.split(|b| *b == b'\n')
        .position(|line| {
            line.len() >= needle.len()
                && line
                    .windows(needle.len())
                    .any(|w| w.eq_ignore_ascii_case(needle))
        })
        .map(|at| at + 1)
}

/// One matching file before it is shown: its path in the project, the repository that holds it, its content.
struct Found<'a> {
    path: String,
    repo: &'a Placed,
    blob: String,
}

/// The shown form of the first files of a project: `path:line` where the line can be found.
fn shown(found: &[Found<'_>], word: Option<&str>) -> Vec<String> {
    found
        .iter()
        .map(|f| {
            let mut line = None;
            if let Some(word) = word {
                // A file that cannot be read now is shown by its path alone.
                let _ = git::read_texts(
                    Path::new(&f.repo.root),
                    std::slice::from_ref(&f.blob),
                    MAX_FILE_BYTES,
                    |_, text| {
                        if let git::BlobText::Text(bytes) = text {
                            line = first_line(bytes, word);
                        }
                    },
                );
            }
            line.map_or_else(|| f.path.clone(), |n| format!("{}:{n}", f.path))
        })
        .collect()
}

/// What one term found in the index.
#[derive(Debug, Clone, Serialize)]
pub struct TermAnswer {
    pub term: String,
    /// The words asked of the index (`index::match_query`); `None` when the term holds none.
    pub query: Option<String>,
    pub files: u64,
    /// The projects that hold it, most matching files first.
    pub hits: Vec<Hit>,
}

/// The whole answer, read from the index.
#[derive(Debug, Clone, Serialize)]
pub struct Answer {
    pub question: String,
    pub terms: Vec<String>,
    pub home: PathBuf,
    /// Projects the index holds under the home.
    pub projects: usize,
    /// Contents of those projects that are not in the text index yet, added up repository by repository: what the
    /// answer cannot see.
    pub pending: u64,
    pub millis: u64,
    pub answers: Vec<TermAnswer>,
}

/// Answers the question from the text index: the projects under `home` (one organization's with `ask.org`), or with
/// `all` every repository the index holds, those outside the home named by their folder.
///
/// # Errors
/// Fails when the question leaves no term, the index holds no project there, or it cannot be read.
pub fn answer(idx: &Index, home: &Path, all: bool, ask: &Ask<'_>) -> Result<Answer> {
    let terms = asked_terms(ask)?;
    let started = Instant::now();
    let scope = if all {
        Scope::All
    } else {
        Scope::Home { org: ask.org }
    };
    let repos = placed(idx, Some(home), scope)?;
    if repos.is_empty() {
        bail!(
            "el índice no tiene proyectos bajo {}: `sounding scan {} --depth 2` los trae",
            home.display(),
            home.display()
        );
    }
    let by_id: BTreeMap<i64, &Placed> = repos.iter().map(|r| (r.id, r)).collect();
    let mut projects: Vec<&str> = repos.iter().map(|r| r.project.as_str()).collect();
    projects.dedup();
    let mut pending = 0_u64;
    for r in &repos {
        pending = pending.saturating_add(idx.text_missing(r.id)?.len() as u64);
    }

    let mut answers = Vec::with_capacity(terms.len());
    for term in &terms {
        let query = index::match_query(term);
        let word = index::query_words(term).into_iter().next();
        let mut grouped: BTreeMap<&str, Vec<Found<'_>>> = BTreeMap::new();
        if let Some(q) = &query {
            for (repo_id, path, blob) in idx.text_files(q)? {
                if let Some(r) = by_id.get(&repo_id) {
                    grouped.entry(r.project.as_str()).or_default().push(Found {
                        path: format!("{}{path}", r.prefix),
                        repo: r,
                        blob,
                    });
                }
            }
        }
        let mut files = 0_u64;
        let mut hits: Vec<Hit> = grouped
            .into_iter()
            .map(|(project, mut found)| {
                found.sort_by(|a, b| a.path.cmp(&b.path));
                found.dedup_by(|a, b| a.path == b.path);
                let mut folders: BTreeMap<&str, u64> = BTreeMap::new();
                for f in &found {
                    *folders
                        .entry(f.path.split_once('/').map_or(".", |(first, _)| first))
                        .or_insert(0) += 1;
                }
                let mut folders: Vec<(String, u64)> = folders
                    .into_iter()
                    .map(|(f, n)| (f.to_owned(), n))
                    .collect();
                folders.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
                folders.truncate(TOP_FOLDERS);
                let count = found.len() as u64;
                files = files.saturating_add(count);
                found.truncate(ask.locations);
                let paths = shown(&found, word.as_deref());
                Hit {
                    project: project.to_owned(),
                    files: count,
                    folders,
                    paths,
                }
            })
            .collect();
        hits.sort_by(|a, b| {
            b.files
                .cmp(&a.files)
                .then_with(|| a.project.cmp(&b.project))
        });
        answers.push(TermAnswer {
            term: term.clone(),
            query,
            files,
            hits,
        });
    }
    Ok(Answer {
        question: ask.question.to_owned(),
        terms,
        home: home.to_path_buf(),
        projects: projects.len(),
        pending,
        millis: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        answers,
    })
}

/// The indexed answer as the terminal shows it.
#[must_use]
pub fn text(a: &Answer) -> String {
    let mut out = format!(
        "pregunta: {}\ntérminos: {}  (palabras enteras, del índice de strings; `encod*` busca las que empiezan así; cámbialos con --term, o lee los repositorios con --scan)\n{} proyectos del índice (home: {}) en {:.1} s\n",
        a.question,
        a.terms.join(", "),
        a.projects,
        a.home.display(),
        Duration::from_millis(a.millis).as_secs_f64()
    );
    if a.pending > 0 {
        out.push_str(&format!(
            "{} contenidos de estos proyectos aún no están en el índice de strings: `sounding strings` los trae (`--all` para todo el índice)\n",
            a.pending
        ));
    }
    for t in &a.answers {
        if t.hits.is_empty() {
            out.push_str(&format!("\n{}: en ningún proyecto\n", t.term));
            continue;
        }
        out.push_str(&format!(
            "\n{}: {} proyectos, {} archivos\n",
            t.term,
            t.hits.len(),
            t.files
        ));
        let width = t
            .hits
            .iter()
            .map(|h| h.project.chars().count())
            .max()
            .unwrap_or(0);
        for h in &t.hits {
            let folders: Vec<String> = h.folders.iter().map(|(f, n)| format!("{f} {n}")).collect();
            out.push_str(&format!(
                "  {:<width$}  {:>5} archivos  {}\n",
                h.project,
                h.files,
                folders.join(", ")
            ));
            for p in &h.paths {
                out.push_str(&format!("      {p}\n"));
            }
            if (h.paths.len() as u64) < h.files && !h.paths.is_empty() {
                out.push_str("      …\n");
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;

    static COUNTER: AtomicU32 = AtomicU32::new(0);

    /// A repository with one commit holding `files`, scanned into `idx`.
    fn repo(idx: &mut Index, dir: &Path, files: &[(&str, &[u8])]) {
        std::fs::create_dir_all(dir).expect("folder");
        let repo = git2::Repository::init(dir).expect("init");
        let mut index = repo.index().expect("index");
        for (rel, data) in files {
            let target = dir.join(rel);
            std::fs::create_dir_all(target.parent().expect("parent")).expect("parent folder");
            std::fs::write(&target, data).expect("write");
            index.add_path(Path::new(rel)).expect("add");
        }
        index.write().expect("write index");
        let tree = repo
            .find_tree(index.write_tree().expect("tree"))
            .expect("find tree");
        let sig = git2::Signature::now("test", "test@example.invalid").expect("signature");
        repo.commit(Some("HEAD"), &sig, &sig, "test", &tree, &[])
            .expect("commit");
        let snap = git::snapshot(dir, git::ScanLimits::default()).expect("snapshot");
        idx.save_snapshot(&snap).expect("save");
    }

    /// Runs git in `dir`; `false` when it fails.
    fn git_in(dir: &Path, args: &[&str]) -> bool {
        std::process::Command::new("git")
            .args([
                "-c",
                "safe.directory=*",
                "-c",
                "user.name=test",
                "-c",
                "user.email=test@example.invalid",
                "-c",
                "commit.gpgsign=false",
                "-c",
                "core.autocrlf=false",
                "-C",
            ])
            .arg(dir)
            .args(args)
            .output()
            .expect("git")
            .status
            .success()
    }

    /// BUG-196: libgit2 cannot open a reftable repository; its words are indexed and found all the same.
    #[test]
    fn strings_and_ask_read_a_reftable_repository() {
        let home = std::env::temp_dir().join(format!(
            "sounding-strings-reftable-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let dir = home.join("acme").join("tables");
        std::fs::create_dir_all(&dir).expect("folder");
        if !git_in(&dir, &["init", "--ref-format=reftable", "-b", "main"]) {
            eprintln!("skipped: this git cannot make a reftable repository");
            let _ = std::fs::remove_dir_all(home);
            return;
        }
        std::fs::write(dir.join("a.txt"), "first\nquetzalcoatl\n").expect("write");
        std::fs::write(dir.join("img.bin"), b"quetzalcoatl\0").expect("write");
        assert!(git_in(&dir, &["add", "."]));
        assert!(git_in(&dir, &["commit", "-m", "root"]));
        let mut idx = Index::open_in_memory().expect("index");
        let snap = git::snapshot(&dir, git::ScanLimits::default()).expect("snapshot");
        idx.save_snapshot(&snap).expect("save");

        let done =
            index(&mut idx, Some(&home), Scope::Home { org: None }, |_, _| {}).expect("index");
        assert!(done.unreadable.is_empty(), "{:?}", done.unreadable);
        assert_eq!((done.read, done.skipped, done.gone), (1, 1, 0));

        let terms = ["quetzalcoatl".to_owned()];
        let ask = Ask {
            question: "quetzalcoatl",
            terms: &terms,
            org: None,
            locations: 1,
            case_sensitive: false,
        };
        let a = answer(&idx, &home, false, &ask).expect("answer");
        assert_eq!(a.pending, 0);
        assert_eq!(a.answers[0].hits.len(), 1);
        assert_eq!(a.answers[0].hits[0].paths, ["a.txt:2"]);
        let _ = std::fs::remove_dir_all(home);
    }

    #[test]
    fn strings_stores_each_content_once_and_ask_answers_from_it_by_project() {
        let home = std::env::temp_dir().join(format!(
            "sounding-strings-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let mut idx = Index::open_in_memory().expect("index");
        let shared: &[u8] = b"// helpers\npub fn base64Encode(x: &[u8]) {}\n";
        let mut binary = b"base64".to_vec();
        binary.push(0);
        repo(
            &mut idx,
            &home.join("acme").join("one"),
            &[
                ("src/a.rs", shared),
                ("docs/n.md", b"encoding of text\n"),
                ("img.bin", &binary),
            ],
        );
        // A repository nested in a project: its files count for the project, under where it sits.
        repo(
            &mut idx,
            &home.join("acme").join("one").join("shared").join("net"),
            &[("lib.rs", shared)],
        );
        repo(
            &mut idx,
            &home.join("acme").join("two"),
            &[("main.go", b"import \"encoding/base64\"\n")],
        );
        repo(
            &mut idx,
            &home.join("worktrees").join("acme_one_x"),
            &[("src/a.rs", shared)],
        );
        repo(
            &mut idx,
            &home.join("other").join("three"),
            &[("x.txt", b"nothing here\n")],
        );

        let ask = Ask {
            question: "que aplicaciones usan base64 o en que partes se hace encoding",
            terms: &[],
            org: None,
            locations: 1,
            case_sensitive: false,
        };
        // A repository outside the home: seen only by a run over a folder that holds it, or over the whole index.
        let outside = home.with_file_name(format!(
            "{}-outside",
            home.file_name().expect("name").to_string_lossy()
        ));
        repo(
            &mut idx,
            &outside.join("lib"),
            &[("enc.py", b"import base64\n")],
        );

        // Before `strings`: the answer is empty and says how much it cannot see.
        let before = answer(&idx, &home, false, &ask).expect("answer");
        // Counted repository by repository: the content two of them share is pending in both.
        assert_eq!((before.projects, before.pending), (3, 6));
        assert!(before.answers.iter().all(|t| t.hits.is_empty()));

        let mut told = Vec::new();
        let done = index(
            &mut idx,
            Some(&home),
            Scope::Home { org: None },
            |name, n| told.push((name.to_owned(), n)),
        )
        .expect("index");
        // Four distinct text contents (the shared one once), one binary; the worktrees folder is not a project.
        assert_eq!(
            (done.repositories, done.read, done.skipped, done.gone),
            (4, 4, 1, 0)
        );
        assert_eq!(
            told,
            [
                ("acme/one".to_owned(), 2),
                ("acme/two".to_owned(), 1),
                ("other/three".to_owned(), 1)
            ]
        );
        let again = index(&mut idx, Some(&home), Scope::Home { org: None }, |_, _| {
            panic!("nothing new")
        })
        .expect("index");
        assert_eq!(
            (again.read, again.total_read, again.total_skipped),
            (0, 4, 1)
        );

        let a = answer(&idx, &home, false, &ask).expect("answer");
        assert_eq!(a.pending, 0);
        let b64 = &a.answers[0];
        assert_eq!(b64.query.as_deref(), Some("\"base64\""));
        let found: Vec<(&str, u64)> = b64
            .hits
            .iter()
            .map(|h| (h.project.as_str(), h.files))
            .collect();
        assert_eq!(
            found,
            [("acme/one", 2), ("acme/two", 1)],
            "the camel-case part and the nested repository"
        );
        assert_eq!(
            b64.hits[0].paths,
            ["shared/net/lib.rs:2"],
            "the line of the word"
        );
        assert_eq!(
            b64.hits[0].folders,
            [("shared".to_owned(), 1), ("src".to_owned(), 1)]
        );
        let enc: Vec<&str> = a.answers[1]
            .hits
            .iter()
            .map(|h| h.project.as_str())
            .collect();
        assert_eq!(enc, ["acme/one", "acme/two"]);
        let shown = text(&a);
        assert!(shown.contains("base64: 2 proyectos, 3 archivos"), "{shown}");

        // A prefix finds what begins so; the whole word does not.
        let prefix = ["encod*".to_owned(), "encod".to_owned()];
        let p = answer(
            &idx,
            &home,
            false,
            &Ask {
                terms: &prefix,
                ..ask.clone()
            },
        )
        .expect("answer");
        assert_eq!(
            (p.answers[0].hits.len(), p.answers[1].hits.len()),
            (2, 0),
            "encode in base64Encode, encoding; never the bare stem"
        );

        let only = answer(
            &idx,
            &home,
            false,
            &Ask {
                org: Some("OTHER"),
                ..ask.clone()
            },
        )
        .expect("answer");
        assert_eq!(only.projects, 1);
        assert!(only.answers[0].hits.is_empty());
        assert!(
            answer(
                &idx,
                &home,
                false,
                &Ask {
                    org: Some("nobody"),
                    ..ask.clone()
                }
            )
            .is_err()
        );

        // What a scan of a folder brought: only the repositories at or under it, named by folder outside the home.
        let mut told = Vec::new();
        let under = index(&mut idx, Some(&home), Scope::Under(&outside), |name, n| {
            told.push((name.to_owned(), n))
        })
        .expect("index");
        assert_eq!((under.repositories, under.read), (1, 1));
        assert!(told[0].0.ends_with("-outside/lib"), "{told:?}");
        // The whole index: the home's projects and the one outside; the worktrees folder still left out.
        let all = answer(&idx, &home, true, &ask).expect("answer");
        assert_eq!(all.projects, 4);
        let out_hit = all.answers[0]
            .hits
            .iter()
            .find(|h| h.project.ends_with("-outside/lib"))
            .expect("the repository outside the home");
        assert_eq!(out_hit.paths, ["enc.py:1"]);
        let nothing = index(
            &mut idx,
            None,
            Scope::Under(&home.join("nowhere")),
            |_, _| {},
        )
        .expect("index");
        assert_eq!(nothing.repositories, 0);

        assert_eq!(first_line(b"a\nB64 x\n", "b64"), Some(2));
        assert_eq!(first_line(b"", "b64"), None);
        assert_eq!(first_line(b"b6", "b64"), None);
        assert_eq!(first_line(b"x", ""), None);
        let _ = std::fs::remove_dir_all(outside);
        let _ = std::fs::remove_dir_all(home);
    }
}
