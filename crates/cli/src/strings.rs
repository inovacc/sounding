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

/// An indexed repository under the home: the project it belongs to and where it sits inside it.
struct Placed {
    id: i64,
    root: String,
    /// `<org>/<repo>`, as the folders are written.
    project: String,
    /// Empty for the project's own repository; `shared/net/` for one nested there.
    prefix: String,
}

/// The indexed repositories that lie in `<home>\<org>\<repo>` or deeper, by project. Folders that are not
/// organizations (`worktrees`, a name starting with `_` or `.`) are left out, as `sounding projects` leaves them.
fn placed(idx: &Index, home: &Path, org: Option<&str>) -> Result<Vec<Placed>> {
    let home_key = key(&home.to_string_lossy());
    let mut out = Vec::new();
    for r in idx.repositories()? {
        let shown = r.root.replace('\\', "/");
        let root_key = key(&r.root);
        let Some(rest_key) = root_key
            .strip_prefix(&home_key)
            .and_then(|s| s.strip_prefix('/'))
        else {
            continue;
        };
        // The same tail with the letters as written: the lower-cased key has the same length only for ASCII, so the
        // tail is taken by its parts, not by byte offset.
        let depth = rest_key.split('/').count();
        let parts: Vec<&str> = shown
            .trim_end_matches('/')
            .rsplitn(depth + 1, '/')
            .collect();
        let mut parts: Vec<&str> = parts.into_iter().take(depth).collect();
        parts.reverse();
        let [o, name, inner @ ..] = parts.as_slice() else {
            continue;
        };
        if o.starts_with('_') || o.starts_with('.') || o.eq_ignore_ascii_case("worktrees") {
            continue;
        }
        if org.is_some_and(|want| !o.eq_ignore_ascii_case(want)) {
            continue;
        }
        out.push(Placed {
            id: r.id,
            root: r.root.clone(),
            project: format!("{o}/{name}"),
            prefix: inner.iter().map(|p| format!("{p}/")).collect(),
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

/// Stores the words of every file content of the projects under `home` that the text index lacks. `each` is told
/// about every repository that brought new contents: its name and how many.
///
/// # Errors
/// Fails when the index cannot be read or written; a repository that cannot be opened is named in the result.
pub fn index(
    idx: &mut Index,
    home: &Path,
    org: Option<&str>,
    mut each: impl FnMut(&str, u64),
) -> Result<Indexed> {
    let started = Instant::now();
    let repos = placed(idx, home, org)?;
    if repos.is_empty() {
        bail!(
            "el índice no tiene repositorios bajo {}: `sounding scan {}` los trae",
            home.display(),
            home.display()
        );
    }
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
            "{} contenidos ya no están en su repositorio: `sounding rescan` pone el índice al día\n",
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
    /// The first paths.
    pub paths: Vec<String>,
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

/// Answers the question from the text index.
///
/// # Errors
/// Fails when the question leaves no term, the index holds no project under `home`, or it cannot be read.
pub fn answer(idx: &Index, home: &Path, ask: &Ask<'_>) -> Result<Answer> {
    let terms = asked_terms(ask)?;
    let started = Instant::now();
    let repos = placed(idx, home, ask.org)?;
    if repos.is_empty() {
        bail!("el índice no tiene proyectos bajo {}", home.display());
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
        let mut grouped: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        if let Some(q) = &query {
            for (repo_id, path) in idx.text_files(q)? {
                if let Some(r) = by_id.get(&repo_id) {
                    grouped
                        .entry(r.project.as_str())
                        .or_default()
                        .push(format!("{}{path}", r.prefix));
                }
            }
        }
        let mut files = 0_u64;
        let mut hits: Vec<Hit> = grouped
            .into_iter()
            .map(|(project, mut paths)| {
                paths.sort();
                paths.dedup();
                let mut folders: BTreeMap<&str, u64> = BTreeMap::new();
                for p in &paths {
                    *folders
                        .entry(p.split_once('/').map_or(".", |(first, _)| first))
                        .or_insert(0) += 1;
                }
                let mut folders: Vec<(String, u64)> = folders
                    .into_iter()
                    .map(|(f, n)| (f.to_owned(), n))
                    .collect();
                folders.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
                folders.truncate(TOP_FOLDERS);
                let count = paths.len() as u64;
                files = files.saturating_add(count);
                paths.truncate(ask.locations);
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
        "pregunta: {}\ntérminos: {}  (palabras enteras, del índice de strings; cámbialos con --term, o lee los repositorios con --scan)\n{} proyectos del índice bajo {} en {:.1} s\n",
        a.question,
        a.terms.join(", "),
        a.projects,
        a.home.display(),
        Duration::from_millis(a.millis).as_secs_f64()
    );
    if a.pending > 0 {
        out.push_str(&format!(
            "{} contenidos de estos proyectos aún no están en el índice de strings: `sounding strings` los trae\n",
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

    #[test]
    fn strings_stores_each_content_once_and_ask_answers_from_it_by_project() {
        let home = std::env::temp_dir().join(format!(
            "sounding-strings-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let mut idx = Index::open_in_memory().expect("index");
        let shared: &[u8] = b"pub fn base64Encode(x: &[u8]) {}\n";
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
        // Before `strings`: the answer is empty and says how much it cannot see.
        let before = answer(&idx, &home, &ask).expect("answer");
        // Counted repository by repository: the content two of them share is pending in both.
        assert_eq!((before.projects, before.pending), (3, 6));
        assert!(before.answers.iter().all(|t| t.hits.is_empty()));

        let mut told = Vec::new();
        let done = index(&mut idx, &home, None, |name, n| {
            told.push((name.to_owned(), n))
        })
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
        let again = index(&mut idx, &home, None, |_, _| panic!("nothing new")).expect("index");
        assert_eq!(
            (again.read, again.total_read, again.total_skipped),
            (0, 4, 1)
        );

        let a = answer(&idx, &home, &ask).expect("answer");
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
        assert_eq!(b64.hits[0].paths, ["shared/net/lib.rs"]);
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

        let only = answer(
            &idx,
            &home,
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
                &Ask {
                    org: Some("nobody"),
                    ..ask
                }
            )
            .is_err()
        );
        let _ = std::fs::remove_dir_all(home);
    }
}
