//! `sounding ask "<question>"` (operator, 2026-12-09): a question in plain words, answered from the code of every
//! project under the home folder. *"Qué aplicaciones usan base64 o en qué partes se hace encoding"* becomes the terms
//! `base64` and `encoding`; each is looked for, as a literal, in the files of every project's HEAD
//! ([`git::search_literals`]), and the answer names the projects that hold it, with lines, files and `path:line`.
//!
//! The terms are taken from the question by a fixed rule (no model): the words left once the question's own
//! vocabulary is removed, plus anything written between quotes, kept whole. The answer prints them first, so a wrong
//! reading is seen and corrected with `--term`. Matching is literal: `encoding` does not find `encode`.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::PoisonError;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Result, bail};
use serde::Serialize;

/// Folder names whose subtree is not searched (the same set Lumi's code search leaves out).
const EXCLUDED: [&str; 5] = ["node_modules", "target", "dist", "vendor", ".git"];

/// Terms taken from one question at most.
const MAX_TERMS: usize = 20;

/// The longest the direct answer reads repositories: one repository has 30 s, all of them together this.
const WHOLE_ANSWER: Duration = Duration::from_secs(600);

/// Folders named beside a project, the ones with most matching lines.
const TOP_FOLDERS: usize = 3;

/// The vocabulary of the question itself, in Spanish, Portuguese and English, without accents: words that ask, and
/// words that name what Sounding searches (applications, projects, code) rather than what is searched for.
const STOPWORDS: &[&str] = &[
    // Spanish
    "que",
    "cual",
    "cuales",
    "donde",
    "como",
    "cuando",
    "quien",
    "cuanto",
    "cuantos",
    "cuantas",
    "los",
    "las",
    "del",
    "por",
    "para",
    "con",
    "sin",
    "una",
    "uno",
    "unos",
    "unas",
    "esta",
    "este",
    "esto",
    "estan",
    "son",
    "hay",
    "hace",
    "hacen",
    "hacer",
    "hecho",
    "usa",
    "usan",
    "usar",
    "uso",
    "utiliza",
    "utilizan",
    "tiene",
    "tienen",
    "parte",
    "partes",
    "lugar",
    "lugares",
    "sitio",
    "sitios",
    "aplicacion",
    "aplicaciones",
    "app",
    "apps",
    "proyecto",
    "proyectos",
    "repositorio",
    "repositorios",
    "repo",
    "repos",
    "codigo",
    "archivo",
    "archivos",
    "sobre",
    "entre",
    "algun",
    "alguna",
    "algunas",
    "algunos",
    "todo",
    "todos",
    "todas",
    "mis",
    "sus",
    "nuestro",
    "nuestros",
    "busca",
    "buscar",
    "dime",
    "muestra",
    "lista",
    // Portuguese
    "quais",
    "qual",
    "onde",
    "quem",
    "quando",
    "uma",
    "uns",
    "umas",
    "dos",
    "das",
    "nos",
    "nas",
    "com",
    "sem",
    "sao",
    "faz",
    "fazem",
    "fazer",
    "feito",
    "tem",
    "usam",
    "aplicacao",
    "aplicacoes",
    "aplicativo",
    "aplicativos",
    "projeto",
    "projetos",
    "arquivo",
    "arquivos",
    "lugares",
    // English
    "the",
    "which",
    "what",
    "where",
    "who",
    "when",
    "how",
    "does",
    "did",
    "done",
    "are",
    "and",
    "for",
    "with",
    "without",
    "use",
    "uses",
    "used",
    "using",
    "has",
    "have",
    "any",
    "all",
    "our",
    "that",
    "this",
    "there",
    "part",
    "parts",
    "place",
    "places",
    "application",
    "applications",
    "project",
    "projects",
    "repository",
    "repositories",
    "code",
    "file",
    "files",
    "find",
    "show",
    "list",
];

/// The letter without its accent, for comparing a word against [`STOPWORDS`].
fn unaccented(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        other => other,
    }
}

fn keep(out: &mut Vec<String>, term: String) {
    if out.len() < MAX_TERMS && !out.contains(&term) {
        out.push(term);
    }
}

/// A word of the question: kept in lower case unless it is too short, a number, or part of the question's own
/// vocabulary.
fn keep_word(out: &mut Vec<String>, word: &str) {
    let lower = word.to_lowercase();
    let stem = lower.trim_end_matches('*');
    let plain: String = stem.chars().map(unaccented).collect();
    if stem.chars().count() < 3
        || stem.chars().all(|c| c.is_ascii_digit())
        || STOPWORDS.contains(&plain.as_str())
    {
        return;
    }
    keep(out, lower);
}

/// The terms a question asks about, in the order it names them, at most [`MAX_TERMS`].
///
/// Text between a pair of `"`, `'` or `` ` `` is one term, kept as written (2 to 200 characters). Every other word is
/// a term unless it is shorter than three letters, a number, or one of [`STOPWORDS`]. A word may hold `_`, and `-`,
/// `.` or `:` between two of its characters (`utf-8`, `serde_json`, `std::fmt`), and may end in `*` (`encod*`: the
/// words that begin so).
#[must_use]
pub fn terms(question: &str) -> Vec<String> {
    let chars: Vec<char> = question.chars().collect();
    let mut out = Vec::new();
    let mut word = String::new();
    let mut i = 0;
    while let Some(&c) = chars.get(i) {
        let rest = chars.get(i + 1..).unwrap_or_default();
        if word.is_empty()
            && matches!(c, '"' | '\'' | '`')
            && let Some(len) = rest.iter().position(|x| *x == c)
        {
            let phrase: String = rest[..len].iter().collect();
            let phrase = phrase.trim();
            if (2..=200).contains(&phrase.chars().count()) && !phrase.chars().any(char::is_control)
            {
                keep(&mut out, phrase.to_owned());
            }
            i += len + 2;
            continue;
        }
        let joins = !word.is_empty()
            && matches!(c, '-' | '.' | ':')
            && rest
                .first()
                .is_some_and(|n| n.is_alphanumeric() || (c == ':' && *n == ':'));
        if c.is_alphanumeric() || c == '_' || joins {
            word.push(c);
        } else if !word.is_empty() {
            if c == '*' {
                word.push(c);
            }
            keep_word(&mut out, &word);
            word.clear();
        }
        i += 1;
    }
    if !word.is_empty() {
        keep_word(&mut out, &word);
    }
    out
}

/// Paths listed under one file name before the block says how many more there are.
const NAMED_LISTED: usize = 20;

/// The terms that can be a file's name: the ones with a `.` or a `_` (`Taskfile.yml`, `build_slots.py`; BUG-140).
#[must_use]
pub fn name_terms(terms: &[String]) -> Vec<&str> {
    terms
        .iter()
        .map(String::as_str)
        .filter(|term| term.contains(['.', '_']))
        .collect()
}

/// Where a file's repository stands for the person who asks, nearest first: the files of `ask` by name are listed in
/// this order (BUG-140).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Nearness {
    /// The repository the question is asked from.
    Here,
    /// A project in its place, `<home>\<org>\<repo>` with that `origin`, of the same organization as `Here`.
    SameOrg,
    /// A project in its place, of another organization.
    InPlace,
    /// Everything else: a copy, a worktree, a submodule, a folder of another name.
    Elsewhere,
}

/// The [`Nearness`] of the repository at `root` with the identity `origin_key` (`github:<org>/<repo>`), for a question
/// asked from the repository whose roots are `here` (its folder and, in a linked worktree, its main checkout).
#[must_use]
pub fn nearness(root: &str, origin_key: Option<&str>, home: &str, here: &[String]) -> Nearness {
    let plain = |p: &str| p.replace('\\', "/").trim_end_matches('/').to_lowercase();
    let (root, home) = (plain(root), plain(home));
    let project = |path: &str| -> Option<(String, String)> {
        let (org, repo) = path
            .strip_prefix(&home)?
            .strip_prefix('/')?
            .split_once('/')?;
        (!repo.contains('/')).then(|| (org.to_owned(), repo.to_owned()))
    };
    if here.iter().any(|h| plain(h) == root) {
        return Nearness::Here;
    }
    let Some((org, repo)) = project(&root) else {
        return Nearness::Elsewhere;
    };
    let named = origin_key
        .and_then(|k| k.rsplit_once(':'))
        .map(|(_, name)| name);
    if named != Some(format!("{org}/{repo}").as_str()) {
        return Nearness::Elsewhere;
    }
    if here
        .iter()
        .any(|h| project(&plain(h)).is_some_and(|(o, _)| o == org))
    {
        Nearness::SameOrg
    } else {
        Nearness::InPlace
    }
}

/// The last component of `path`, whichever slash it is written with.
fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// What `ask` says before any content match, for each of [`name_terms`]: the files among `paths` whose name is the
/// term, compared in lower case, as «archivos con ese nombre (N): <término>» and at most [`NAMED_LISTED`] of them,
/// then how many more; or «ningún archivo con ese nombre: <término>». No line when no term can be a file's name.
#[must_use]
pub fn files_named(terms: &[String], paths: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for term in name_terms(terms) {
        let want = term.to_lowercase();
        let named: Vec<&String> = paths
            .iter()
            .filter(|path| file_name(path).to_lowercase() == want)
            .collect();
        if named.is_empty() {
            out.push(format!("ningún archivo con ese nombre: {term}"));
            continue;
        }
        out.push(format!("archivos con ese nombre ({}): {term}", named.len()));
        out.extend(
            named
                .iter()
                .take(NAMED_LISTED)
                .map(|path| format!("  {path}")),
        );
        let more = named.len().saturating_sub(NAMED_LISTED);
        if more > 0 {
            out.push(format!("  … y {more} más"));
        }
    }
    out
}

/// One project that holds a term.
#[derive(Debug, Clone, Serialize)]
pub struct Hit {
    /// `<org>/<repo>`.
    pub project: String,
    pub lines: u64,
    pub files: u64,
    /// The top-level folders with most matching lines, most first.
    pub folders: Vec<(String, u64)>,
    /// The first places, as `path:line`.
    pub locations: Vec<String>,
    pub more_locations: bool,
}

/// What one term found across the projects.
#[derive(Debug, Clone, Serialize)]
pub struct TermAnswer {
    pub term: String,
    pub lines: u64,
    pub files: u64,
    /// The projects that hold it, most matching lines first.
    pub hits: Vec<Hit>,
}

/// The whole answer.
#[derive(Debug, Clone, Serialize)]
pub struct Answer {
    pub question: String,
    pub terms: Vec<String>,
    pub home: PathBuf,
    /// Projects whose HEAD was read.
    pub searched: usize,
    /// Projects that could not be read, with the reason.
    pub unreadable: Vec<String>,
    /// Projects whose search stopped at a limit: their counts are a lower bound.
    pub incomplete: Vec<String>,
    pub millis: u64,
    pub answers: Vec<TermAnswer>,
}

/// What to search and how much of it to show.
#[derive(Debug, Clone)]
pub struct Ask<'a> {
    pub question: &'a str,
    /// Terms given by the person; when empty they are taken from the question.
    pub terms: &'a [String],
    /// Only this organization.
    pub org: Option<&'a str>,
    /// Places listed per project and term.
    pub locations: usize,
    pub case_sensitive: bool,
}

/// The terms to look for: the person's own, else the question's ([`terms`]).
///
/// # Errors
/// Fails when there is none, more than [`MAX_TERMS`], or one is not 2 to 200 characters on one line.
pub fn asked_terms(ask: &Ask<'_>) -> Result<Vec<String>> {
    let terms: Vec<String> = if ask.terms.is_empty() {
        terms(ask.question)
    } else {
        ask.terms.to_vec()
    };
    if terms.is_empty() {
        bail!(
            "la pregunta no deja ningún término que buscar: escribe entre comillas lo que quieres encontrar, o pásalo con --term"
        );
    }
    if terms.len() > MAX_TERMS
        || terms
            .iter()
            .any(|t| !(2..=200).contains(&t.chars().count()) || t.chars().any(char::is_control))
    {
        bail!(
            "pasa entre 1 y {MAX_TERMS} términos, cada uno de 2 a 200 caracteres en una sola línea"
        );
    }
    Ok(terms)
}

/// Looks for the question's terms in the HEAD of every project under `home`, reading each repository.
///
/// # Errors
/// Fails when the question leaves no term to look for, or `home` holds no project.
pub fn answer(home: &Path, ask: &Ask<'_>) -> Result<Answer> {
    let terms = asked_terms(ask)?;
    let repos: Vec<(String, PathBuf)> = project::orgs(home)
        .into_iter()
        .filter(|o| ask.org.is_none_or(|want| o.name.eq_ignore_ascii_case(want)))
        .flat_map(|o| {
            let org = o.name;
            o.repos
                .into_iter()
                .map(move |r| (format!("{org}/{}", r.name), r.path))
        })
        .collect();
    if repos.is_empty() {
        bail!("no hay proyectos que leer bajo {}", home.display());
    }

    let exclude: Vec<String> = EXCLUDED.iter().map(|d| (*d).to_owned()).collect();
    // A literal already finds what begins with it: the `*` of a prefix term is not part of what is looked for.
    let literals: Vec<String> = terms
        .iter()
        .map(|t| match t.strip_suffix('*') {
            Some(stem) if stem.chars().count() >= 2 => stem.to_owned(),
            _ => t.clone(),
        })
        .collect();
    let request = git::SearchRequest {
        patterns: &literals,
        exclude_dirs: &exclude,
        case_sensitive: ask.case_sensitive,
    };
    let limits = git::SearchLimits {
        max_locations: ask.locations,
        deadline: Duration::from_secs(30),
        ..git::SearchLimits::default()
    };
    let started = Instant::now();
    let next = AtomicUsize::new(0);
    let done = Mutex::new(Vec::with_capacity(repos.len()));
    let workers = std::thread::available_parallelism()
        .map_or(4, std::num::NonZero::get)
        .min(8)
        .min(repos.len());
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                while let Some((name, path)) = repos.get(next.fetch_add(1, Ordering::Relaxed)) {
                    // Past the limit of the whole answer, the projects left are named as not read.
                    let report = (started.elapsed() < WHOLE_ANSWER)
                        .then(|| git::search_literals(path, &request, limits));
                    done.lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .push((name.clone(), report));
                }
            });
        }
    });
    let mut done = done.into_inner().unwrap_or_else(PoisonError::into_inner);
    done.sort_by(|a, b| a.0.cmp(&b.0));

    let mut out = Answer {
        question: ask.question.to_owned(),
        answers: terms
            .iter()
            .map(|t| TermAnswer {
                term: t.clone(),
                lines: 0,
                files: 0,
                hits: Vec::new(),
            })
            .collect(),
        terms,
        home: home.to_path_buf(),
        searched: 0,
        unreadable: Vec::new(),
        incomplete: Vec::new(),
        millis: 0,
    };
    for (name, report) in done {
        let report = match report {
            Some(Ok(r)) => r,
            None => {
                out.incomplete.push(format!("{name} (sin leer)"));
                continue;
            }
            Some(Err(e)) => {
                out.unreadable.push(format!("{name}: {e}"));
                continue;
            }
        };
        out.searched += 1;
        if report.truncated {
            out.incomplete.push(name.clone());
        }
        for (slot, found) in out.answers.iter_mut().zip(report.patterns) {
            if found.lines == 0 {
                continue;
            }
            slot.lines = slot.lines.saturating_add(found.lines);
            slot.files = slot.files.saturating_add(found.files);
            let mut folders: Vec<(String, u64)> = found.by_folder.into_iter().collect();
            folders.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            folders.truncate(TOP_FOLDERS);
            slot.hits.push(Hit {
                project: name.clone(),
                lines: found.lines,
                files: found.files,
                folders,
                locations: found
                    .locations
                    .iter()
                    .map(|l| format!("{}:{}", l.path, l.line))
                    .collect(),
                more_locations: found.locations_truncated,
            });
        }
    }
    for slot in &mut out.answers {
        slot.hits.sort_by(|a, b| {
            b.lines
                .cmp(&a.lines)
                .then_with(|| a.project.cmp(&b.project))
        });
    }
    out.millis = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    Ok(out)
}

/// The answer as the terminal shows it.
#[must_use]
pub fn text(a: &Answer) -> String {
    let mut out = format!(
        "pregunta: {}\ntérminos: {}  (literales; cámbialos con --term)\n{} proyectos leídos bajo {} en {:.1} s\n",
        a.question,
        a.terms.join(", "),
        a.searched,
        a.home.display(),
        Duration::from_millis(a.millis).as_secs_f64()
    );
    for t in &a.answers {
        if t.hits.is_empty() {
            out.push_str(&format!("\n{}: en ningún proyecto\n", t.term));
            continue;
        }
        out.push_str(&format!(
            "\n{}: {} proyectos, {} líneas en {} archivos\n",
            t.term,
            t.hits.len(),
            t.lines,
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
                "  {:<width$}  {:>6} líneas  {:>5} archivos  {}\n",
                h.project,
                h.lines,
                h.files,
                folders.join(", ")
            ));
            for l in &h.locations {
                out.push_str(&format!("      {l}\n"));
            }
            if h.more_locations && !h.locations.is_empty() {
                out.push_str("      …\n");
            }
        }
    }
    if !a.incomplete.is_empty() {
        out.push_str(&format!(
            "\nbúsqueda cortada por límite (sus cuentas son un mínimo): {}\n",
            a.incomplete.join(", ")
        ));
    }
    if !a.unreadable.is_empty() {
        out.push_str(&format!("\nno se pudieron leer {}:\n", a.unreadable.len()));
        for u in &a.unreadable {
            out.push_str(&format!("  {u}\n"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicU32;

    use super::*;

    #[test]
    fn the_operators_question_leaves_base64_and_encoding() {
        assert_eq!(
            terms("que aplicaciones usan base64 o en que partes se hace encoding"),
            ["base64", "encoding"]
        );
        assert_eq!(
            terms("¿Qué aplicaciones usan Base64, o en qué partes del código se hace encoding?"),
            ["base64", "encoding"]
        );
        assert_eq!(terms("which projects use base64?"), ["base64"]);
        // A word may end in `*`; a `*` alone, or after a stop word, is nothing.
        assert_eq!(terms("donde se hace encod* o *"), ["encod*"]);
        assert!(terms("que* usan* *").is_empty());
    }

    #[test]
    fn quotes_keep_a_phrase_whole_and_words_keep_their_joiners() {
        assert_eq!(
            terms("donde se usa \"STANDARD.encode(\" y utf-8 o serde_json o std::fmt."),
            ["STANDARD.encode(", "utf-8", "serde_json", "std::fmt"]
        );
        // An apostrophe inside a word is not a quote; an unclosed quote is ignored.
        assert_eq!(
            terms("what doesn't panic \"here"),
            ["doesn", "panic", "here"]
        );
    }

    fn owned(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_owned()).collect()
    }

    /// BUG-140: a term that is a file's name is answered with the files of that name, by name and not by content.
    #[test]
    fn a_term_that_is_a_file_name_lists_the_files_of_that_name_first() {
        let paths = owned(&[
            r"B:\platform\inovacc\sounding\Taskfile.yml",
            r"B:\platform\inovacc\sounding\docs\Taskfile.yml.md",
            r"B:\platform\inovacc\sounding\docs\about-taskfile.yml",
            "D:/repos/acme/tool/ci/TASKFILE.YML",
            r"D:\repos\acme\tool\src\main.rs",
        ]);
        assert_eq!(
            files_named(&owned(&["Taskfile.yml", "encoding"]), &paths),
            [
                "archivos con ese nombre (2): Taskfile.yml",
                r"  B:\platform\inovacc\sounding\Taskfile.yml",
                "  D:/repos/acme/tool/ci/TASKFILE.YML",
            ]
        );
        assert_eq!(
            files_named(&owned(&["build_slots.py"]), &paths),
            ["ningún archivo con ese nombre: build_slots.py"]
        );

        // more than the block lists: the first twenty, then how many more
        let many: Vec<String> = (0..23).map(|i| format!("r{i:02}/go.mod")).collect();
        let lines = files_named(&owned(&["go.mod"]), &many);
        assert_eq!(lines.len(), 22, "{lines:?}");
        assert_eq!(lines[0], "archivos con ese nombre (23): go.mod");
        assert_eq!(lines[1], "  r00/go.mod");
        assert_eq!(lines[20], "  r19/go.mod");
        assert_eq!(lines[21], "  … y 3 más");
    }

    /// BUG-140: the repository one stands in comes first, then the projects in their place, and copies last.
    #[test]
    fn the_nearest_repository_comes_first() {
        let here = owned(&[
            r"B:\platform\worktrees\acme_tool_x",
            r"B:\platform\acme\tool",
        ]);
        let of = |root: &str, key: Option<&str>| nearness(root, key, r"b:\Platform\", &here);
        assert_eq!(of("B:/platform/acme/tool", None), Nearness::Here);
        assert_eq!(
            of(r"B:\platform\acme\Other", Some("github:acme/other")),
            Nearness::SameOrg
        );
        assert_eq!(
            of(r"B:\platform\else\lib", Some("github:else/lib")),
            Nearness::InPlace
        );
        for (root, key) in [
            (r"B:\platform\acme\other (8)", Some("github:acme/other")),
            (r"B:\platform\acme\other", None),
            (r"B:\platform\acme\tool\shared\lib", Some("github:else/lib")),
            (r"D:\old\acme\other", Some("github:acme/other")),
        ] {
            assert_eq!(of(root, key), Nearness::Elsewhere, "{root}");
        }
        assert!(Nearness::Here < Nearness::SameOrg && Nearness::InPlace < Nearness::Elsewhere);
    }

    #[test]
    fn a_term_without_a_dot_or_underscore_asks_for_no_name() {
        let paths = owned(&["a/base64", "a/encoding", "a/utf-8"]);
        let terms = owned(&["base64", "encoding", "utf-8", "std::fmt"]);
        assert!(name_terms(&terms).is_empty());
        assert!(files_named(&terms, &paths).is_empty());
        assert_eq!(
            name_terms(&owned(&["base64", "serde_json", "a.b"])),
            ["serde_json", "a.b"]
        );
    }

    #[test]
    fn nothing_to_look_for_gives_no_terms() {
        for q in [
            "",
            "   ",
            "?",
            "que usan",
            "en 42 de 7",
            "\"\"",
            "\"a\"",
            "-",
            "a-",
        ] {
            assert!(terms(q).is_empty(), "{q:?}");
        }
    }

    #[test]
    fn a_term_is_kept_once_and_the_list_is_bounded() {
        assert_eq!(terms("base64 BASE64 base64"), ["base64"]);
        let many: Vec<String> = (0..MAX_TERMS + 1).map(|i| format!("term{i}x")).collect();
        let got = terms(&many.join(" "));
        assert_eq!(got.len(), MAX_TERMS);
        assert_eq!(got.last(), many.get(MAX_TERMS - 1));
    }

    static COUNTER: AtomicU32 = AtomicU32::new(0);

    fn repo(home: &Path, org: &str, name: &str, files: &[(&str, &str)]) {
        let dir = home.join(org).join(name);
        std::fs::create_dir_all(&dir).expect("folder");
        let repo = git2::Repository::init(&dir).expect("init");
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
    }

    #[test]
    fn the_answer_names_the_projects_that_hold_each_term_most_lines_first() {
        let home = std::env::temp_dir().join(format!(
            "sounding-ask-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        repo(
            &home,
            "acme",
            "one",
            &[
                (
                    "src/a.rs",
                    "use base64::Engine;\nlet x = BASE64.encode(y);\n",
                ),
                ("docs/n.md", "encoding of text\n"),
            ],
        );
        repo(
            &home,
            "acme",
            "two",
            &[("main.go", "import \"encoding/base64\"\n")],
        );
        repo(&home, "other", "three", &[("x.txt", "nothing here\n")]);

        let ask = Ask {
            question: "que aplicaciones usan base64 o en que partes se hace encoding",
            terms: &[],
            org: None,
            locations: 1,
            case_sensitive: false,
        };
        let a = answer(&home, &ask).expect("answer");
        assert_eq!(a.terms, ["base64", "encoding"]);
        assert_eq!((a.searched, a.unreadable.len()), (3, 0));
        let b64 = &a.answers[0];
        assert_eq!((b64.lines, b64.files), (3, 2));
        let names: Vec<&str> = b64.hits.iter().map(|h| h.project.as_str()).collect();
        assert_eq!(names, ["acme/one", "acme/two"]);
        assert_eq!(b64.hits[0].locations, ["src/a.rs:1"]);
        assert!(b64.hits[0].more_locations, "two lines, one place shown");
        assert!(!b64.hits[1].more_locations);
        let enc = &a.answers[1];
        let names: Vec<&str> = enc.hits.iter().map(|h| h.project.as_str()).collect();
        assert_eq!(names, ["acme/one", "acme/two"]);
        assert_eq!(enc.hits[0].folders, [("docs".to_owned(), 1)]);

        // Case-sensitive, the upper-case line is not `base64`; one organization only; the person's own term.
        let given = ["Engine".to_owned()];
        let a = answer(
            &home,
            &Ask {
                terms: &given,
                org: Some("ACME"),
                case_sensitive: true,
                ..ask.clone()
            },
        )
        .expect("answer");
        assert_eq!((a.searched, a.answers[0].lines), (2, 1));
        let shown = text(&a);
        assert!(
            shown.contains("Engine: 1 proyectos, 1 líneas en 1 archivos"),
            "{shown}"
        );
        assert!(shown.contains("src/a.rs:1"), "{shown}");

        assert!(
            answer(
                &home,
                &Ask {
                    question: "que usan",
                    ..ask.clone()
                }
            )
            .is_err()
        );
        assert!(
            answer(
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
