//! The catalogue of the person's `/project:` commands, one Markdown file each, so that an action can name the command
//! that does it. A command is advice: it grants nothing, and it is only named when its file is there.

use std::fmt::Write as _;
use std::io::Read as _;
use std::path::Path;

use anyhow::{Context as _, Result};

use super::facts::{Choice, Step};

/// The head of a file is enough: the frontmatter opens it.
const HEAD_BYTES: u64 = 4096;

/// How much of a description is kept.
const ABOUT_CHARS: usize = 160;

/// The commands that do each step, best first. A step that is not here has none: no command changes approach or
/// connects a session, and `waves:next` and `stage:next` pick their work from the repository's documents, not from the
/// wave of the accepted plan. Without a plan nothing may be written, so asking for one only names a command that reads.
const FOR: [(Step, &[&str]); 8] = [
    (
        Step::FixVulnerability,
        &["/project:security:next", "/project:dep:audit"],
    ),
    (
        Step::TestNow,
        &["/project:testing:regression", "/project:test:generate"],
    ),
    (Step::ShowDelivery, &["/project:testing:uat"]),
    (
        Step::IntegrateWork,
        &["/project:repo:pr-merge", "/project:pr:create"],
    ),
    (Step::UpdateDocs, &["/project:docs:update"]),
    (Step::HandInPlan, &["/project:stage:next"]),
    (Step::RevisePlan, &["/project:stage:next"]),
    (
        Step::CloseOrPlanNext,
        &["/project:waves:generate", "/project:stage:next"],
    ),
];

/// One command whose file is there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Known {
    /// As it is typed, with its slash.
    pub(super) name: String,
    pub(super) family: String,
    pub(super) about: String,
    /// The command to type instead, when this one is a deprecated alias.
    pub(super) replaced_by: Option<String>,
}

/// The commands of `root`, the `project` folder, sorted by name. Only a `root` that cannot be listed is an error: a
/// folder or a file below it that cannot be read does not hide the rest. Links are not followed.
pub(super) fn catalogue(root: &Path) -> Result<Vec<Known>> {
    let top = std::fs::read_dir(root).context("no se pudo leer la carpeta de comandos")?;
    let mut found = Vec::new();
    let mut pending = vec![(top, Vec::<String>::new())];
    while let Some((entries, folders)) = pending.pop() {
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let path = entry.path();
            if kind.is_dir() {
                if let Ok(below) = std::fs::read_dir(&path) {
                    let mut inner = folders.clone();
                    inner.push(entry.file_name().to_string_lossy().into_owned());
                    pending.push((below, inner));
                }
            } else if kind.is_file()
                && path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("md"))
                && let Some(stem) = path.file_stem()
            {
                found.push(known(&folders, &stem.to_string_lossy(), &head(&path)));
            }
        }
    }
    found.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(found)
}

/// The first bytes of a file; empty when it cannot be read, so the command is still listed.
fn head(path: &Path) -> String {
    let mut bytes = Vec::new();
    let read = std::fs::File::open(path).and_then(|f| f.take(HEAD_BYTES).read_to_end(&mut bytes));
    match read {
        Ok(_) => String::from_utf8_lossy(&bytes).into_owned(),
        Err(_) => String::new(),
    }
}

fn known(folders: &[String], stem: &str, head: &str) -> Known {
    let mut name = "/project".to_owned();
    for part in folders.iter().map(String::as_str).chain([stem]) {
        name.push(':');
        name.push_str(part);
    }
    let about = description(head);
    Known {
        family: folders.first().map_or(stem, String::as_str).to_owned(),
        replaced_by: replacement(about),
        about: about.chars().take(ABOUT_CHARS).collect(),
        name,
    }
}

/// The frontmatter's `description` without its quotes; empty when there is none.
fn description(head: &str) -> &str {
    let mut lines = head.trim_start_matches('\u{feff}').lines();
    if lines.next().map(str::trim_end) != Some("---") {
        return "";
    }
    let value = lines
        .take_while(|l| l.trim_end() != "---")
        .find_map(|l| l.strip_prefix("description:"))
        .map_or("", str::trim);
    ['"', '\'']
        .iter()
        .find_map(|&q| value.strip_prefix(q)?.strip_suffix(q))
        .unwrap_or(value)
}

/// The command a description names when it says this one is its deprecated alias.
fn replacement(about: &str) -> Option<String> {
    // ASCII lowering keeps every byte where it was, so the position holds in `about`
    let lower = about.to_ascii_lowercase();
    let marker = "deprecated alias of ";
    let start = lower.find(marker)?.checked_add(marker.len())?;
    let word = about.get(start..)?.split_whitespace().next()?;
    let command = word
        .trim_matches('`')
        .trim_end_matches(['.', ',', ';', ':', ')', '`']);
    command.starts_with('/').then(|| command.to_owned())
}

/// The first command of the step's list that is there and not replaced.
fn command_for(step: Step, known: &[Known]) -> Option<&str> {
    let (_, names) = FOR.iter().find(|(s, _)| *s == step)?;
    names.iter().copied().find(|name| {
        known
            .iter()
            .any(|k| k.name == *name && k.replaced_by.is_none())
    })
}

/// Gives each choice the command that does it, when there is one.
pub(super) fn fill(choices: &mut [Choice], known: &[Known]) {
    for choice in choices {
        choice.command = command_for(choice.step, known).map(str::to_owned);
    }
}

/// The catalogue for a person: by family, one line per command.
pub(super) fn render(known: &[Known]) -> String {
    if known.is_empty() {
        return "no hay ningún comando /project:\n".to_owned();
    }
    let mut sorted: Vec<&Known> = known.iter().collect();
    sorted.sort_by(|a, b| (&a.family, &a.name).cmp(&(&b.family, &b.name)));
    let mut out = format!(
        "{} comandos. Con * los que Sounding puede recomendar.\n",
        known.len()
    );
    for family in sorted.chunk_by(|a, b| a.family == b.family) {
        let Some(first) = family.first() else {
            continue;
        };
        // writing to a String cannot fail
        let _ = writeln!(out, "\n{} ({})", first.family, family.len());
        for k in family {
            let recommended = k.replaced_by.is_none()
                && FOR
                    .iter()
                    .any(|(_, names)| names.contains(&k.name.as_str()));
            let mark = if recommended { '*' } else { ' ' };
            let _ = write!(out, " {mark} {}", k.name);
            if let Some(other) = &k.replaced_by {
                let _ = write!(out, " (sustituido por {other})");
            }
            if !k.about.is_empty() {
                let _ = write!(out, ": {}", k.about);
            }
            out.push('\n');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn folder(tag: &str, files: &[(&str, &str)]) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("notary-commands-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&root).expect("dir");
        for (rel, text) in files {
            let path = root.join(rel);
            std::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
            std::fs::write(path, text).expect("file");
        }
        root
    }

    fn doc(about: &str) -> String {
        format!("---\ndescription: \"{about}\"\nargument-hint: x\n---\n# body\n")
    }

    fn choice(step: Step) -> Choice {
        Choice {
            id: "a1".to_owned(),
            step,
            level: 1,
            reason: String::new(),
            instruction: String::new(),
            command: Some("/old".to_owned()),
        }
    }

    #[test]
    fn names_families_and_descriptions_come_from_the_files() {
        let root = folder(
            "read",
            &[
                ("stage/next.md", &doc("Ten next steps")),
                ("align.md", "# no frontmatter\ndescription: not this\n"),
                (
                    "docs/update.md",
                    "\u{feff}---\r\ndescription: Plain one\r\n---\r\n",
                ),
                ("docs/notes.txt", "x"),
                ("x/y/z.md", "---\nname: z\n---\ndescription: body\n"),
            ],
        );
        let got: Vec<(String, String, String)> = catalogue(&root)
            .expect("catalogue")
            .into_iter()
            .map(|k| (k.name, k.family, k.about))
            .collect();
        let want = [
            ("/project:align", "align", ""),
            ("/project:docs:update", "docs", "Plain one"),
            ("/project:stage:next", "stage", "Ten next steps"),
            ("/project:x:y:z", "x", ""),
        ]
        .map(|(n, f, a)| (n.to_owned(), f.to_owned(), a.to_owned()));
        assert_eq!(got, want);
        std::fs::remove_dir_all(&root).expect("clean");
    }

    #[test]
    fn an_empty_folder_is_empty_and_a_missing_one_is_said() {
        let root = folder("empty", &[]);
        assert!(catalogue(&root).expect("empty").is_empty());
        assert!(catalogue(&root.join("nothing")).is_err());
        assert!(render(&[]).contains("ningún comando"));
        std::fs::remove_dir_all(&root).expect("clean");
    }

    #[test]
    fn a_description_is_cut_at_160_characters_and_only_the_head_is_read() {
        let late = format!("---\nname: {}\ndescription: late\n---\n", "a".repeat(5000));
        let root = folder(
            "cut",
            &[
                ("at.md", &doc(&"ñ".repeat(160))),
                ("past.md", &doc(&"ñ".repeat(161))),
                ("late.md", &late),
            ],
        );
        let got: Vec<usize> = catalogue(&root)
            .expect("catalogue")
            .iter()
            .map(|k| k.about.chars().count())
            .collect();
        assert_eq!(got, [160, 0, 160]);
        std::fs::remove_dir_all(&root).expect("clean");
    }

    #[test]
    fn a_deprecated_alias_is_never_recommended() {
        let alias = doc("DEPRECATED alias of /project:taxonomy:apply (removal later).");
        let root = folder(
            "alias",
            &[
                ("security/next.md", &alias),
                ("dep/audit.md", &doc("Audit dependencies")),
                ("docs/update.md", &doc("Reconcile")),
            ],
        );
        let known = catalogue(&root).expect("catalogue");
        let mut choices = [
            choice(Step::FixVulnerability),
            choice(Step::UpdateDocs),
            choice(Step::TestNow),
            choice(Step::Connect),
        ];
        fill(&mut choices, &known);
        let got: Vec<Option<&str>> = choices.iter().map(|c| c.command.as_deref()).collect();
        assert_eq!(
            got,
            [
                Some("/project:dep:audit"),
                Some("/project:docs:update"),
                None,
                None
            ]
        );
        let text = render(&known);
        assert!(
            text.contains("\ndep (1)\n * /project:dep:audit: Audit dependencies\n"),
            "{text}"
        );
        assert!(
            text.contains("   /project:security:next (sustituido por /project:taxonomy:apply)"),
            "{text}"
        );
        std::fs::remove_dir_all(&root).expect("clean");
    }
}
