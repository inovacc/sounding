//! Sounding's projects (operator, 2026-11-14: *"en vez de yo estar buscando dónde colocar un repo, él ya sabe, él ya lo
//! organizó"*). The home folder (`B:\platform`) holds `<org>\<repo>`; this crate reads which organizations and projects
//! are there and what each is, says where a new project belongs and which existing ones look like it, renders its
//! bootstrap (README, AGENTS.md, licence, `.gitignore`, CI, a first build for Rust and Go) and creates it as a
//! repository with one commit. It never touches an existing folder: a target that exists and is not empty is refused.

mod bootstrap;
mod catalog;
mod holders;
pub mod janitor;
pub mod remote;
pub mod worktree;

use std::path::{Path, PathBuf};

pub use bootstrap::{Context, files};
pub use catalog::{OrgInfo, RepoInfo, Similar, Suggestion, orgs, similar, suggest};
use serde::{Deserialize, Serialize};

/// The language and framework a project is built with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Stack {
    Rust,
    Go,
    /// A Tauri desktop application: Rust behind a web front end.
    Tauri,
    Node,
    Python,
    Java,
    Dotnet,
    Other,
}

impl Stack {
    pub const ALL: [Stack; 8] = [
        Stack::Rust,
        Stack::Go,
        Stack::Tauri,
        Stack::Node,
        Stack::Python,
        Stack::Java,
        Stack::Dotnet,
        Stack::Other,
    ];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Stack::Rust => "rust",
            Stack::Go => "go",
            Stack::Tauri => "tauri",
            Stack::Node => "node",
            Stack::Python => "python",
            Stack::Java => "java",
            Stack::Dotnet => "dotnet",
            Stack::Other => "other",
        }
    }

    /// Reads a stack from its name or a common alias (`ts`, `golang`, `c#`).
    #[must_use]
    pub fn parse(s: &str) -> Option<Stack> {
        Some(match s.trim().to_lowercase().as_str() {
            "rust" | "rs" => Stack::Rust,
            "go" | "golang" => Stack::Go,
            "tauri" => Stack::Tauri,
            "node" | "js" | "ts" | "typescript" | "javascript" | "bun" => Stack::Node,
            "python" | "py" => Stack::Python,
            "java" | "kotlin" | "jvm" => Stack::Java,
            "dotnet" | ".net" | "c#" | "csharp" => Stack::Dotnet,
            "other" | "otro" => Stack::Other,
            _ => return None,
        })
    }
}

/// What the build produces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// A program run from a terminal.
    Cli,
    /// A library other projects depend on.
    Library,
    /// A long-running service or daemon.
    Service,
    /// A desktop application with a window.
    Desktop,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Cli, Kind::Library, Kind::Service, Kind::Desktop];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Cli => "cli",
            Kind::Library => "library",
            Kind::Service => "service",
            Kind::Desktop => "desktop",
        }
    }

    #[must_use]
    pub fn parse(s: &str) -> Option<Kind> {
        Some(match s.trim().to_lowercase().as_str() {
            "cli" | "bin" | "binary" | "binario" | "tool" => Kind::Cli,
            "lib" | "library" | "librería" | "libreria" | "crate" | "package" => Kind::Library,
            "service" | "servicio" | "daemon" | "server" | "api" => Kind::Service,
            "desktop" | "app" | "gui" | "window" | "escritorio" => Kind::Desktop,
            _ => return None,
        })
    }

    /// Whether the build produces a program (as opposed to a library).
    #[must_use]
    pub fn is_program(self) -> bool {
        !matches!(self, Kind::Library)
    }
}

/// Everything the questionnaire gathered about a new project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Brief {
    /// The repository name: lowercase letters, digits and `-`.
    pub name: String,
    pub org: String,
    /// One sentence: what it does.
    pub about: String,
    /// Why it is wanted: the problem it removes.
    pub why: String,
    /// Who uses it.
    pub users: String,
    pub stack: Stack,
    pub kind: Kind,
    /// Anything else said: features, integrations, constraints. One line each.
    pub notes: Vec<String>,
    pub private: bool,
}

/// Why a project could not be created.
#[derive(Debug, thiserror::Error)]
pub enum ProjectError {
    #[error(
        "el nombre «{0}» no vale: solo minúsculas, dígitos y «-», sin empezar ni terminar en «-»"
    )]
    BadName(String),
    #[error("{0} ya existe y no está vacía; no se toca")]
    Exists(PathBuf),
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error(transparent)]
    Git(#[from] git2::Error),
    /// The repository's folder belongs to another Windows account, so git refuses it (libgit2 code `Owner`). Holds
    /// the text naming the folder and the two ways to use it.
    #[error("{0}")]
    OtherOwner(String),
    /// A folder a worktree record names is not provably that worktree: it is not removed. Holds the reason.
    #[error("{0}")]
    NotThisWorktree(String),
    /// The folder of a worktree holds something to keep (an uncommitted file, an ignored file no build makes again)
    /// when it is about to be removed, although the caller's own check found nothing: it is not removed. Holds the
    /// reason.
    #[error("{0}")]
    WorktreeKept(String),
    /// A process holds the folder of a worktree (the rename that proves it can go failed): nothing in it was deleted.
    #[error("{path} la tiene en uso {holders}: no se borró nada ({why})")]
    Held {
        path: PathBuf,
        /// The holding processes by image name and id, or the generic wording when none is known.
        holders: String,
        why: String,
    },
    /// The empty folder left by a removal that failed half way could not be removed (a process holds it): it is
    /// empty and harmless, and it is not counted as an open worktree.
    #[error(
        "{path} está vacía y es inofensiva, pero la tiene {holders} y no se pudo quitar ({why}); no cuenta como worktree abierto"
    )]
    LeftoverHeld {
        path: PathBuf,
        /// The holding processes by image name and id, or the generic wording when none is known.
        holders: String,
        why: String,
    },
    /// The worktree rule refuses a new worktree: the repository has finished ones to remove first, or too many open.
    /// Holds the reason.
    #[error("{0}")]
    WorktreeRule(String),
}

/// Whether `name` is a repository name this crate accepts.
#[must_use]
pub fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 100
        && !name.starts_with('-')
        && !name.ends_with('-')
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// A name from free text: `"Mi Proyecto 2"` → `mi-proyecto-2`.
#[must_use]
pub fn slug(text: &str) -> String {
    let mut out = String::new();
    for c in text.trim().to_lowercase().chars() {
        let c = match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            c => c,
        };
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    out.trim_end_matches('-').to_owned()
}

/// What [`create`] made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Created {
    pub path: PathBuf,
    pub commit: String,
    pub branch: String,
    pub files: Vec<String>,
}

/// Creates `dir` (which must not exist, or be empty) with `files`, as a repository on `main` with one commit of them.
/// The commit carries `sig`: the person's git identity (`user.name`, `user.email`, see [`identity`]).
///
/// # Errors
/// Fails when `dir` exists and is not empty, a file cannot be written, or git fails.
pub fn create(
    dir: &Path,
    files: &[(String, String)],
    sig: &git2::Signature<'_>,
) -> Result<Created, ProjectError> {
    if dir.exists() {
        let mut entries = std::fs::read_dir(dir).map_err(|source| ProjectError::Io {
            path: dir.to_path_buf(),
            source,
        })?;
        if entries.next().is_some() {
            return Err(ProjectError::Exists(dir.to_path_buf()));
        }
    }
    for (rel, content) in files {
        let path = dir.join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|source| ProjectError::Io {
                path: parent.to_path_buf(),
                source,
            })?;
        }
        std::fs::write(&path, content).map_err(|source| ProjectError::Io { path, source })?;
    }
    let mut opts = git2::RepositoryInitOptions::new();
    opts.initial_head("main");
    let repo = git2::Repository::init_opts(dir, &opts)?;
    let mut index = repo.index()?;
    for (rel, _) in files {
        index.add_path(Path::new(rel))?;
    }
    index.write()?;
    let tree = repo.find_tree(index.write_tree()?)?;
    let commit = repo.commit(
        Some("HEAD"),
        sig,
        sig,
        "chore: bootstrap (sounding new)",
        &tree,
        &[],
    )?;
    Ok(Created {
        path: dir.to_path_buf(),
        commit: commit.to_string(),
        branch: "main".to_owned(),
        files: files.iter().map(|(p, _)| p.clone()).collect(),
    })
}

/// The person's git identity from their global configuration: `user.name` and `user.email`.
///
/// # Errors
/// Fails when git has no global configuration or either value is missing.
pub fn identity() -> Result<(String, String), ProjectError> {
    let cfg = git2::Config::open_default()?;
    Ok((cfg.get_string("user.name")?, cfg.get_string("user.email")?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_slugs_and_bad_ones_are_refused() {
        assert_eq!(slug("Mi Proyecto  Ñandú 2"), "mi-proyecto-nandu-2");
        assert_eq!(slug("  --x__y--  "), "x-y");
        assert!(valid_name("lensr"));
        assert!(valid_name("a-b-2"));
        assert!(!valid_name("A"));
        assert!(!valid_name("-a"));
        assert!(!valid_name("a_b"));
        assert!(!valid_name(""));
    }

    #[test]
    fn stacks_and_kinds_read_their_aliases() {
        assert_eq!(Stack::parse("golang"), Some(Stack::Go));
        assert_eq!(Stack::parse("C#"), Some(Stack::Dotnet));
        assert_eq!(Kind::parse("binario"), Some(Kind::Cli));
        assert_eq!(Kind::parse("librería"), Some(Kind::Library));
        assert_eq!(Stack::parse("cobol"), None);
    }

    #[test]
    fn create_makes_one_commit_on_main_and_refuses_a_folder_with_anything_in_it() {
        let dir = std::env::temp_dir().join(format!("sounding-create-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let files = vec![
            (
                "README.md".to_owned(),
                "# x
"
                .to_owned(),
            ),
            (
                "src/main.rs".to_owned(),
                "fn main() {}
"
                .to_owned(),
            ),
        ];
        let sig = git2::Signature::now("t", "t@example.invalid").expect("sig");
        let made = create(&dir, &files, &sig).expect("create");
        assert_eq!(made.branch, "main");
        let repo = git2::Repository::open(&dir).expect("open");
        let head = repo.head().expect("head");
        assert_eq!(head.shorthand(), Some("main"));
        let c = head.peel_to_commit().expect("commit");
        assert_eq!(c.parent_count(), 0);
        assert_eq!(c.id().to_string(), made.commit);
        assert!(
            c.tree()
                .expect("tree")
                .get_path(Path::new("src/main.rs"))
                .is_ok()
        );
        assert!(
            repo.statuses(None).expect("status").is_empty(),
            "everything is committed"
        );
        assert!(matches!(
            create(&dir, &files, &sig),
            Err(ProjectError::Exists(_))
        ));
        let _ = std::fs::remove_dir_all(dir);
    }
}
