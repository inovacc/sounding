//! What the home folder holds: its organizations, their projects and what each one is (its stack from the build files,
//! its sentence from the README), and from that, where a new project belongs and which existing ones look like it.
//! Reads files only; never opens a repository for writing and never runs anything.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::{Brief, Stack};

/// Folders under the home that are not organizations.
fn skipped(name: &str) -> bool {
    name.starts_with('_') || name.starts_with('.') || name.eq_ignore_ascii_case("worktrees")
}

/// One project under an organization.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RepoInfo {
    pub name: String,
    pub path: PathBuf,
    /// The README's first sentence, when there is one.
    pub about: Option<String>,
    /// What its build files say it is built with.
    pub stacks: Vec<Stack>,
}

/// One organization: a folder of the home holding at least one repository.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OrgInfo {
    pub name: String,
    pub path: PathBuf,
    pub repos: Vec<RepoInfo>,
}

/// The organizations under `home`, each with its repositories (folders with a `.git`), by name.
#[must_use]
pub fn orgs(home: &Path) -> Vec<OrgInfo> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(home) else {
        return out;
    };
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if skipped(&name) || !e.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        let mut repos = Vec::new();
        if let Ok(children) = fs::read_dir(e.path()) {
            for c in children.flatten() {
                let path = c.path();
                if c.file_type().is_ok_and(|t| t.is_dir())
                    && !c.file_name().to_string_lossy().starts_with('.')
                    && path.join(".git").exists()
                {
                    repos.push(RepoInfo {
                        name: c.file_name().to_string_lossy().into_owned(),
                        about: readme_sentence(&path),
                        stacks: stacks_of(&path),
                        path,
                    });
                }
            }
        }
        if !repos.is_empty() {
            repos.sort_by(|a, b| a.name.cmp(&b.name));
            out.push(OrgInfo {
                name,
                path: e.path(),
                repos,
            });
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// The first sentence of prose in the README: not a heading, a badge, an image, a comment or a table.
fn readme_sentence(repo: &Path) -> Option<String> {
    let text = ["README.md", "readme.md", "README", "README.txt"]
        .iter()
        .find_map(|n| fs::read_to_string(repo.join(n)).ok())?;
    let line = text.lines().map(str::trim).find(|l| {
        !l.is_empty()
            && !l.starts_with('#')
            && !l.starts_with('!')
            && !l.starts_with('[')
            && !l.starts_with('<')
            && !l.starts_with('|')
            && !l.starts_with("```")
            && !l.starts_with('>')
            && !l.starts_with("---")
    })?;
    let mut s: String = line.chars().take(200).collect();
    if line.chars().count() > 200 {
        s.push('…');
    }
    Some(s)
}

/// What the build files at the top of `repo` (and one level down, for a workspace) say it is built with.
fn stacks_of(repo: &Path) -> Vec<Stack> {
    fn look(dir: &Path, out: &mut BTreeSet<Stack>) {
        let has = |n: &str| dir.join(n).exists();
        if has("src-tauri") || has("tauri.conf.json") {
            out.insert(Stack::Tauri);
        }
        if has("Cargo.toml") {
            out.insert(Stack::Rust);
        }
        if has("go.mod") {
            out.insert(Stack::Go);
        }
        if has("package.json") {
            out.insert(Stack::Node);
        }
        if has("pyproject.toml") || has("requirements.txt") || has("setup.py") {
            out.insert(Stack::Python);
        }
        if has("pom.xml") || has("build.gradle") || has("build.gradle.kts") {
            out.insert(Stack::Java);
        }
        if fs::read_dir(dir).is_ok_and(|es| {
            es.flatten().any(|e| {
                let n = e.file_name().to_string_lossy().to_lowercase();
                n.ends_with(".csproj") || n.ends_with(".sln")
            })
        }) {
            out.insert(Stack::Dotnet);
        }
    }
    let mut out = BTreeSet::new();
    look(repo, &mut out);
    if out.is_empty() {
        for sub in ["crates", "cmd", "apps", "app", "src"] {
            if let Ok(es) = fs::read_dir(repo.join(sub)) {
                for e in es.flatten().take(20) {
                    look(&e.path(), &mut out);
                }
            }
        }
    }
    out.into_iter().collect()
}

/// Words that say nothing about what a project is.
const STOP: &[&str] = &[
    "the", "and", "for", "with", "that", "this", "from", "into", "una", "uno", "los", "las", "del",
    "que", "con", "para", "por", "sus", "como", "una", "este", "esta", "eso", "todo", "app",
    "tool", "project", "proyecto", "repo", "rust", "go", "cli", "lib", "one", "its", "own", "each",
    "every",
];

/// The words of `text` that can tell two projects apart: lowercase, three letters or more, no stop words.
fn words(text: &str) -> BTreeSet<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() >= 3 && !STOP.contains(w))
        .map(str::to_owned)
        .collect()
}

fn brief_words(brief: &Brief) -> BTreeSet<String> {
    let mut text = format!(
        "{} {} {} {}",
        brief.name.replace('-', " "),
        brief.about,
        brief.why,
        brief.users
    );
    for n in &brief.notes {
        text.push(' ');
        text.push_str(n);
    }
    words(&text)
}

fn repo_words(r: &RepoInfo) -> BTreeSet<String> {
    words(&format!(
        "{} {}",
        r.name.replace(['-', '_'], " "),
        r.about.as_deref().unwrap_or("")
    ))
}

/// An organization a new project could go to, and why.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Suggestion {
    pub org: String,
    pub score: f64,
    /// One phrase each: the projects there that share its words, how many share its stack.
    pub reasons: Vec<String>,
}

/// Below this many projects, the words an organization's projects share say nothing about the organization.
const MIN_PROJECTS_WITH_OWN_WORDS: usize = 4;

/// How much more the projects of organization `at` use the brief's words than the projects of the others do. A
/// word's advantage is the share of its projects that use it less the share among all the others', never below zero.
/// The answer is the second-best word's, so one word in common gives nothing, with the phrase that says it.
fn own_words(
    repos: &[Vec<BTreeSet<String>>],
    at: usize,
    mine: &BTreeSet<String>,
) -> Option<(f64, String)> {
    let here = &repos[at];
    if here.len() < MIN_PROJECTS_WITH_OWN_WORDS {
        return None;
    }
    let others = || {
        repos
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != at)
            .flat_map(|(_, r)| r)
    };
    let elsewhere = others().count().max(1);
    let mut best: Vec<(f64, usize, &str)> = mine
        .iter()
        .filter_map(|w| {
            let said = here.iter().filter(|r| r.contains(w)).count();
            let said_elsewhere = others().filter(|r| r.contains(w)).count();
            #[allow(clippy::cast_precision_loss)]
            let advantage =
                said as f64 / here.len() as f64 - said_elsewhere as f64 / elsewhere as f64;
            (advantage > 0.0).then_some((advantage, said, w.as_str()))
        })
        .collect();
    best.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.2.cmp(b.2)));
    let [first, second, ..] = best.as_slice() else {
        return None;
    };
    Some((
        second.0,
        format!(
            "{} de {} proyectos dicen «{}» y {} «{}»",
            first.1,
            here.len(),
            first.2,
            second.1,
            second.2
        ),
    ))
}

/// The organizations ranked for `brief`, best first. An organization scores by its project most like the brief (the
/// share of words in common), a quarter of the next two (so a large organization of loosely related projects does not
/// win by size), half the share of its projects built with the same stack, and what `own_words` says of the brief's
/// words. Every organization is listed, with score 0 when nothing matches.
#[must_use]
pub fn suggest(orgs: &[OrgInfo], brief: &Brief) -> Vec<Suggestion> {
    let mine = brief_words(brief);
    let said: Vec<Vec<BTreeSet<String>>> = orgs
        .iter()
        .map(|o| o.repos.iter().map(repo_words).collect())
        .collect();
    let mut out: Vec<Suggestion> = orgs
        .iter()
        .enumerate()
        .map(|(at, o)| {
            let mut alike: Vec<(f64, &str)> = o
                .repos
                .iter()
                .filter_map(|r| {
                    let theirs = repo_words(r);
                    let shared = theirs.intersection(&mine).count();
                    let union = theirs.union(&mine).count();
                    #[allow(clippy::cast_precision_loss)]
                    (shared > 0 && union > 0)
                        .then(|| (shared as f64 / union as f64, r.name.as_str()))
                })
                .collect();
            alike.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(b.1)));
            alike.truncate(3);
            let same_stack = o
                .repos
                .iter()
                .filter(|r| r.stacks.contains(&brief.stack))
                .count();
            let total = o.repos.len().max(1);
            let best = alike.first().map_or(0.0, |(j, _)| *j);
            let rest: f64 = alike.iter().skip(1).map(|(j, _)| j).sum();
            let own = own_words(&said, at, &mine);
            #[allow(clippy::cast_precision_loss)]
            let score = best
                + 0.25 * rest
                + 0.5 * same_stack as f64 / total as f64
                + own.as_ref().map_or(0.0, |(advantage, _)| *advantage);
            let mut reasons = Vec::new();
            if !alike.is_empty() {
                let names: Vec<&str> = alike.iter().map(|(_, n)| *n).collect();
                reasons.push(format!("se parece a {}", names.join(", ")));
            }
            reasons.extend(own.map(|(_, phrase)| phrase));
            reasons.push(format!(
                "{same_stack} de {} proyectos en {}",
                o.repos.len(),
                brief.stack.as_str()
            ));
            Suggestion {
                org: o.name.clone(),
                score,
                reasons,
            }
        })
        .collect();
    out.sort_by(|a, b| b.score.total_cmp(&a.score).then(a.org.cmp(&b.org)));
    out
}

/// An existing project that looks like a new one.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Similar {
    pub org: String,
    pub name: String,
    pub path: PathBuf,
    pub about: Option<String>,
    /// The share of words in common (Jaccard), 0 to 1.
    pub score: f64,
    pub shared: Vec<String>,
}

/// The existing projects whose name and README sentence share at least `min` of their words with `brief` (Jaccard),
/// most alike first: what to look at before making another one that does the same.
#[must_use]
pub fn similar(orgs: &[OrgInfo], brief: &Brief, min: f64) -> Vec<Similar> {
    let mine = brief_words(brief);
    let mut out = Vec::new();
    for o in orgs {
        for r in &o.repos {
            let theirs = repo_words(r);
            let shared: Vec<String> = theirs.intersection(&mine).cloned().collect();
            let union = theirs.union(&mine).count();
            if shared.is_empty() || union == 0 {
                continue;
            }
            #[allow(clippy::cast_precision_loss)]
            let score = shared.len() as f64 / union as f64;
            if score >= min {
                out.push(Similar {
                    org: o.name.clone(),
                    name: r.name.clone(),
                    path: r.path.clone(),
                    about: r.about.clone(),
                    score,
                    shared,
                });
            }
        }
    }
    out.sort_by(|a, b| b.score.total_cmp(&a.score).then(a.name.cmp(&b.name)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Kind;

    fn home(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("sounding-project-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn repo(home: &Path, org: &str, name: &str, files: &[(&str, &str)]) {
        let dir = home.join(org).join(name);
        fs::create_dir_all(dir.join(".git")).expect("mkdir");
        for (f, c) in files {
            let p = dir.join(f);
            fs::create_dir_all(p.parent().expect("parent")).expect("mkdir");
            fs::write(p, c).expect("write");
        }
    }

    fn brief(about: &str, stack: Stack) -> Brief {
        Brief {
            name: "nuevo".into(),
            org: String::new(),
            about: about.into(),
            why: String::new(),
            users: String::new(),
            stack,
            kind: Kind::Cli,
            notes: Vec::new(),
            private: true,
        }
    }

    #[test]
    fn organizations_hold_their_repositories_with_stack_and_sentence() {
        let h = home("orgs");
        repo(
            &h,
            "acme",
            "vpn-client",
            &[
                ("Cargo.toml", ""),
                (
                    "README.md",
                    "# vpn\n\n[![ci](x)](y)\nA VPN client for OpenVPN.\n",
                ),
            ],
        );
        repo(&h, "acme", "site", &[("package.json", "{}")]);
        repo(&h, "_old", "x", &[]);
        fs::create_dir_all(h.join("empty-org").join("not-a-repo")).expect("mkdir");
        let got = orgs(&h);
        assert_eq!(got.len(), 1, "{got:#?}");
        assert_eq!(got[0].name, "acme");
        assert_eq!(got[0].repos[0].name, "site");
        assert_eq!(got[0].repos[0].stacks, vec![Stack::Node]);
        assert_eq!(
            got[0].repos[1].about.as_deref(),
            Some("A VPN client for OpenVPN.")
        );
        assert_eq!(got[0].repos[1].stacks, vec![Stack::Rust]);
        let _ = fs::remove_dir_all(h);
    }

    #[test]
    fn a_large_organization_does_not_win_by_size() {
        let h = home("size");
        for i in 0..30 {
            repo(
                &h,
                "big",
                &format!("thing-{i}"),
                &[(
                    "README.md",
                    "A terminal tool.
",
                )],
            );
        }
        repo(
            &h,
            "small",
            "vpn-tunnel",
            &[(
                "README.md",
                "Tunnel traffic through a VPN.
",
            )],
        );
        let s = suggest(
            &orgs(&h),
            &brief("A VPN tunnel manager for the terminal", Stack::Go),
        );
        assert_eq!(s[0].org, "small", "{s:#?}");
        let _ = fs::remove_dir_all(h);
    }

    #[test]
    fn the_organization_whose_projects_look_like_the_new_one_comes_first() {
        let h = home("suggest");
        repo(
            &h,
            "infra",
            "vpn-tunnel",
            &[
                ("go.mod", ""),
                ("README.md", "Tunnel traffic through a VPN.\n"),
            ],
        );
        repo(&h, "infra", "dns-proxy", &[("go.mod", "")]);
        repo(
            &h,
            "web",
            "shop",
            &[("package.json", ""), ("README.md", "An online shop.\n")],
        );
        let o = orgs(&h);
        let s = suggest(
            &o,
            &brief("A VPN tunnel manager for the terminal", Stack::Go),
        );
        assert_eq!(s[0].org, "infra", "{s:#?}");
        assert!(s[0].reasons[0].contains("vpn-tunnel"), "{s:#?}");
        assert_eq!(s.len(), 2, "every organization is listed");
        let sim = similar(
            &o,
            &brief("A VPN tunnel manager for the terminal", Stack::Go),
            0.1,
        );
        assert_eq!(sim[0].name, "vpn-tunnel", "{sim:#?}");
        assert!(sim.iter().all(|x| x.name != "shop"));
        let _ = fs::remove_dir_all(h);
    }

    /// `n` projects of `org` that describe themselves as `about`, the first `rust` of them in Rust.
    fn many(h: &Path, org: &str, n: usize, rust: usize, about: &str) {
        for i in 0..n {
            let mut files = vec![("README.md", about)];
            if i < rust {
                files.push(("Cargo.toml", ""));
            }
            repo(h, org, &format!("p{i}"), &files);
        }
    }

    #[test]
    fn the_words_an_organization_says_of_itself_beat_a_stack_and_one_name() {
        let h = home("own-words");
        many(&h, "core", 10, 2, "The domain of the platform.\n");
        many(&h, "shared", 9, 9, "A library.\n");
        repo(&h, "shared", "platform", &[("Cargo.toml", "")]);
        let s = suggest(
            &orgs(&h),
            &brief(
                "platform domain that connects external services",
                Stack::Rust,
            ),
        );
        assert_eq!(s[0].org, "core", "{s:#?}");
        assert!(
            s[0].reasons
                .iter()
                .any(|r| r == "10 de 10 proyectos dicen «domain» y 10 «platform»"),
            "{s:#?}"
        );
        assert!(
            !s[1].reasons.iter().any(|r| r.contains("dicen")),
            "one word in common says nothing: {s:#?}"
        );
        let _ = fs::remove_dir_all(h);
    }

    #[test]
    fn an_organization_of_fewer_than_four_projects_has_no_words_of_its_own() {
        for (n, says) in [(3, false), (4, true)] {
            let h = home(&format!("few-{n}"));
            many(&h, "few", n, 0, "The domain of the platform.\n");
            many(&h, "other", 5, 0, "A library.\n");
            let s = suggest(
                &orgs(&h),
                &brief(
                    "platform domain that connects external services",
                    Stack::Rust,
                ),
            );
            assert_eq!(s[0].org, "few", "{s:#?}");
            assert_eq!(
                s[0].reasons.iter().any(|r| r.contains("dicen")),
                says,
                "{n}: {s:#?}"
            );
            let _ = fs::remove_dir_all(h);
        }
    }
}
