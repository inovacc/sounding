//! What the Métricas and Hallazgos tabs show, computed from what the index already holds:
//! commit metadata and the HEAD tree's paths and sizes. No file content is read, so a finding
//! is a path or a size worth a look, never a claim about what a file contains.

use std::collections::HashMap;

use serde::Serialize;

use crate::{CommitInfo, FileEntry};

/// Activity and size figures of one repository.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Metrics {
    pub commits: usize,
    pub authors: usize,
    /// Author time of the oldest and newest indexed commit, seconds since the Unix epoch.
    pub first_commit: Option<i64>,
    pub last_commit: Option<i64>,
    /// The ten authors with most commits, most first (ties by name).
    pub top_authors: Vec<Count>,
    /// Commits per calendar month (`YYYY-MM`, in the given offset), the twelve most recent months
    /// that had any, oldest first.
    pub by_month: Vec<Count>,
    pub files: usize,
    pub total_bytes: u64,
    /// The ten extensions with most bytes, largest first (`(sin extensión)` for none).
    pub by_extension: Vec<ExtensionCount>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Count {
    pub label: String,
    pub count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ExtensionCount {
    pub extension: String,
    pub files: usize,
    pub bytes: u64,
}

/// Why a path deserves a look.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FindingKind {
    /// Its name is one secrets usually have (`.env`, a private key, a keystore).
    SensitiveName,
    /// At least [`LARGE_FILE_BYTES`].
    LargeFile,
    /// A compiled program, library or archive.
    Binary,
    /// Inside a dependency or build folder that is normally not versioned.
    GeneratedFolder,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Finding {
    pub kind: FindingKind,
    pub path: String,
    pub size: u64,
}

/// The size from which a tracked file is reported as large: 5 MiB.
pub const LARGE_FILE_BYTES: u64 = 5 * 1024 * 1024;
/// At most this many findings of each kind.
pub const FINDINGS_PER_KIND: usize = 100;

/// Figures of `commits` and `files`; months are counted in the calendar `utc_offset_minutes` east of UTC.
#[must_use]
pub fn metrics(commits: &[CommitInfo], files: &[FileEntry], utc_offset_minutes: i64) -> Metrics {
    let mut authors: HashMap<&str, usize> = HashMap::new();
    let mut months: HashMap<String, usize> = HashMap::new();
    for c in commits {
        *authors.entry(c.author_name.as_str()).or_default() += 1;
        *months
            .entry(month(c.author_time + utc_offset_minutes * 60))
            .or_default() += 1;
    }
    let mut top_authors: Vec<Count> = authors
        .iter()
        .map(|(name, n)| Count {
            label: (*name).to_owned(),
            count: *n,
        })
        .collect();
    top_authors.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.label.cmp(&b.label)));
    top_authors.truncate(10);
    let mut by_month: Vec<Count> = months
        .into_iter()
        .map(|(label, count)| Count { label, count })
        .collect();
    by_month.sort_by(|a, b| a.label.cmp(&b.label));
    let keep_from = by_month.len().saturating_sub(12);
    by_month.drain(..keep_from);

    let mut exts: HashMap<String, (usize, u64)> = HashMap::new();
    for f in files {
        let e = exts.entry(extension(&f.path)).or_default();
        e.0 += 1;
        e.1 += f.size;
    }
    let mut by_extension: Vec<ExtensionCount> = exts
        .into_iter()
        .map(|(extension, (files, bytes))| ExtensionCount {
            extension,
            files,
            bytes,
        })
        .collect();
    by_extension.sort_by(|a, b| {
        b.bytes
            .cmp(&a.bytes)
            .then_with(|| a.extension.cmp(&b.extension))
    });
    by_extension.truncate(10);

    Metrics {
        commits: commits.len(),
        authors: authors.len(),
        first_commit: commits.iter().map(|c| c.author_time).min(),
        last_commit: commits.iter().map(|c| c.author_time).max(),
        top_authors,
        by_month,
        files: files.len(),
        total_bytes: files.iter().map(|f| f.size).sum(),
        by_extension,
    }
}

/// Paths of `files` worth a look, by kind (in the order of [`FindingKind`]), largest first within a kind.
#[must_use]
pub fn findings(files: &[FileEntry]) -> Vec<Finding> {
    let mut out = Vec::new();
    for kind in [
        FindingKind::SensitiveName,
        FindingKind::LargeFile,
        FindingKind::Binary,
        FindingKind::GeneratedFolder,
    ] {
        let mut hits: Vec<Finding> = files
            .iter()
            .filter(|f| matches(kind, f))
            .map(|f| Finding {
                kind,
                path: f.path.clone(),
                size: f.size,
            })
            .collect();
        hits.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.path.cmp(&b.path)));
        hits.truncate(FINDINGS_PER_KIND);
        out.extend(hits);
    }
    out
}

fn matches(kind: FindingKind, f: &FileEntry) -> bool {
    let lower = f.path.to_ascii_lowercase();
    let name = lower.rsplit('/').next().unwrap_or(&lower);
    match kind {
        FindingKind::SensitiveName => sensitive_name(name),
        FindingKind::LargeFile => f.size >= LARGE_FILE_BYTES,
        FindingKind::Binary => {
            const EXT: &[&str] = &[
                "exe", "dll", "so", "dylib", "lib", "a", "o", "obj", "pdb", "class", "jar", "war",
                "msi", "zip", "7z", "rar", "gz", "tgz", "bz2", "xz", "iso", "dmg", "apk", "nupkg",
                "whl",
            ];
            name.rsplit_once('.').is_some_and(|(_, e)| EXT.contains(&e))
        }
        FindingKind::GeneratedFolder => {
            const DIRS: &[&str] = &[
                "node_modules",
                "bower_components",
                "__pycache__",
                ".venv",
                "venv",
                ".gradle",
                ".idea",
                ".vs",
            ];
            let dirs: Vec<&str> = lower.split('/').collect();
            let dirs = &dirs[..dirs.len().saturating_sub(1)];
            dirs.iter().any(|d| DIRS.contains(d))
                || dirs
                    .windows(2)
                    .any(|w| w[0] == "target" && (w[1] == "debug" || w[1] == "release"))
                || dirs.windows(2).any(|w| {
                    (w[0] == "bin" || w[0] == "obj") && (w[1] == "debug" || w[1] == "release")
                })
        }
    }
}

fn sensitive_name(name: &str) -> bool {
    const EXACT: &[&str] = &[
        ".env",
        ".npmrc",
        ".pypirc",
        ".netrc",
        ".git-credentials",
        "id_rsa",
        "id_dsa",
        "id_ecdsa",
        "id_ed25519",
        "credentials",
        "credentials.json",
        "secrets.json",
        "secrets.yaml",
        "secrets.yml",
        "service-account.json",
    ];
    const EXT: &[&str] = &[
        "pem", "key", "p12", "pfx", "jks", "keystore", "kdbx", "ppk", "asc", "gpg",
    ];
    if EXACT.contains(&name) {
        return true;
    }
    // `.env.local`, `.env.production`, but not the templates people commit on purpose.
    if let Some(rest) = name.strip_prefix(".env.") {
        return !matches!(
            rest,
            "example" | "sample" | "template" | "dist" | "defaults"
        );
    }
    name.rsplit_once('.')
        .is_some_and(|(stem, e)| !stem.is_empty() && EXT.contains(&e))
}

/// The lower-cased extension of the file name in `path`, or `(sin extensión)`.
fn extension(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    match name.rsplit_once('.') {
        Some((stem, e)) if !stem.is_empty() && !e.is_empty() => {
            format!(".{}", e.to_ascii_lowercase())
        }
        _ => "(sin extensión)".to_owned(),
    }
}

/// `YYYY-MM` of a Unix time (civil-from-days, Howard Hinnant's algorithm).
fn month(secs: i64) -> String {
    let z = secs.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str, size: u64) -> FileEntry {
        FileEntry {
            path: path.to_owned(),
            size,
            blob_id: String::new(),
        }
    }

    fn commit(author: &str, time: i64) -> CommitInfo {
        CommitInfo {
            id: String::new(),
            parents: Vec::new(),
            author_name: author.to_owned(),
            author_email: String::new(),
            author_time: time,
            committer_time: time,
            summary: String::new(),
        }
    }

    #[test]
    fn findings_flag_names_sizes_binaries_and_build_folders_only() {
        let files = [
            file(".env", 10),
            file("config/.env.example", 10),
            file("certs/server.pem", 10),
            file("docs/keys.md", 10),
            file("assets/video.mp4", LARGE_FILE_BYTES),
            file("tools/setup.exe", 1),
            file("web/node_modules/x/index.js", 1),
            file("crates/target/debug/build.log", 1),
            file("src/target.rs", 1),
        ];
        let found = findings(&files);
        let got: Vec<(FindingKind, &str)> =
            found.iter().map(|f| (f.kind, f.path.as_str())).collect();
        assert_eq!(
            got,
            [
                (FindingKind::SensitiveName, ".env"),
                (FindingKind::SensitiveName, "certs/server.pem"),
                (FindingKind::LargeFile, "assets/video.mp4"),
                (FindingKind::Binary, "tools/setup.exe"),
                (
                    FindingKind::GeneratedFolder,
                    "crates/target/debug/build.log"
                ),
                (FindingKind::GeneratedFolder, "web/node_modules/x/index.js"),
            ]
        );
    }

    #[test]
    fn metrics_count_authors_months_and_extensions() {
        // 2026-01-31 23:30 UTC is already February one hour east.
        let jan_31_late = 1_769_902_200;
        let commits = [
            commit("ana", jan_31_late),
            commit("ana", jan_31_late + 86_400 * 40),
            commit("bo", 0),
        ];
        let files = [file("a.rs", 10), file("b.RS", 5), file("Makefile", 1)];
        let m = metrics(&commits, &files, 60);
        assert_eq!(
            (m.commits, m.authors, m.files, m.total_bytes),
            (3, 2, 3, 16)
        );
        assert_eq!(
            m.top_authors[0],
            Count {
                label: "ana".into(),
                count: 2
            }
        );
        let months: Vec<&str> = m.by_month.iter().map(|c| c.label.as_str()).collect();
        assert_eq!(months, ["1970-01", "2026-02", "2026-03"]);
        assert_eq!(
            m.by_extension[0],
            ExtensionCount {
                extension: ".rs".into(),
                files: 2,
                bytes: 15
            }
        );
        assert_eq!(m.by_extension[1].extension, "(sin extensión)");
        assert_eq!(
            (m.first_commit, m.last_commit),
            (Some(0), Some(jan_31_late + 86_400 * 40))
        );
    }
}
