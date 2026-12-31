//! Counting and locating literal patterns in the files of HEAD, read from the object database only.
//!
//! A report holds counts and `path:line` locations, never the text of a line: what leaves this module
//! about a repository's code is where something is and how often, so a person (or another application
//! on the same machine) can size a change from a measurement. Matching is a literal byte comparison
//! on each line, so an ISO-8859-1 source file is searched as well as a UTF-8 one; there is no regular
//! expression engine, so no pattern can run long.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::{Duration, Instant};

use git2::{ErrorCode, ObjectType, TreeWalkMode, TreeWalkResult};
use serde::Serialize;

use crate::{GitError, open};

/// Bounds on one search.
#[derive(Debug, Clone, Copy)]
pub struct SearchLimits {
    /// A file larger than this is skipped (and counted), not searched.
    pub max_file_bytes: usize,
    /// Locations kept per pattern; the counts stay exact beyond it.
    pub max_locations: usize,
    /// The search stops after this long and says so.
    pub deadline: Duration,
    /// The search stops after this many files and says so.
    pub max_files: u64,
}

impl Default for SearchLimits {
    fn default() -> Self {
        Self {
            max_file_bytes: 1_048_576,
            max_locations: 50,
            deadline: Duration::from_secs(60),
            max_files: 500_000,
        }
    }
}

/// What to look for.
#[derive(Debug, Clone, Copy)]
pub struct SearchRequest<'a> {
    /// Literal patterns; a line matches a pattern when it contains it.
    pub patterns: &'a [String],
    /// Folder names whose whole subtree is left out (`node_modules`, `target`, …).
    pub exclude_dirs: &'a [String],
    /// Whether upper and lower case differ (ASCII only).
    pub case_sensitive: bool,
}

/// One place a pattern was found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Location {
    pub path: String,
    /// 1-based.
    pub line: u32,
}

/// What one pattern found.
#[derive(Debug, Clone, Serialize)]
pub struct PatternReport {
    pub pattern: String,
    /// Lines that contain the pattern (what `git grep -c` adds up).
    pub lines: u64,
    /// Files with at least one such line.
    pub files: u64,
    /// The first locations, at most [`SearchLimits::max_locations`].
    pub locations: Vec<Location>,
    pub locations_truncated: bool,
    /// Matching lines by top-level folder (`.` for files at the root).
    pub by_folder: BTreeMap<String, u64>,
}

/// The whole result, dated by the commit it was read from.
#[derive(Debug, Clone, Serialize)]
pub struct SearchReport {
    /// The HEAD commit searched; `None` for a repository with no commit.
    pub head: Option<String>,
    pub files_searched: u64,
    pub bytes_searched: u64,
    pub skipped_binary: u64,
    pub skipped_large: u64,
    pub skipped_unreadable: u64,
    pub excluded_dirs: u64,
    /// The deadline or the file limit stopped the search early: the counts are a lower bound.
    pub truncated: bool,
    pub patterns: Vec<PatternReport>,
}

struct Acc {
    lines: u64,
    files: u64,
    locations: Vec<Location>,
    locations_truncated: bool,
    by_folder: BTreeMap<String, u64>,
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    let n = needle.len();
    if n == 0 || hay.len() < n {
        return false;
    }
    let first = needle[0];
    let last_start = hay.len() - n;
    let mut i = 0;
    while i <= last_start {
        match hay[i..=last_start].iter().position(|b| *b == first) {
            None => return false,
            Some(p) => {
                i += p;
                if &hay[i..i + n] == needle {
                    return true;
                }
                i += 1;
            }
        }
    }
    false
}

fn top_folder(path: &str) -> &str {
    path.split_once('/').map_or(".", |(first, _)| first)
}

/// Searches the files of the repository's HEAD for the request's patterns.
///
/// # Errors
///
/// Fails when `path` is not a repository or its object database cannot be read.
pub fn search_literals(
    path: &Path,
    request: &SearchRequest<'_>,
    limits: SearchLimits,
) -> Result<SearchReport, GitError> {
    let repo = open(path)?;
    let needles: Vec<Vec<u8>> = request
        .patterns
        .iter()
        .map(|p| {
            if request.case_sensitive {
                p.as_bytes().to_vec()
            } else {
                p.as_bytes().to_ascii_lowercase()
            }
        })
        .collect();
    let mut accs: Vec<Acc> = needles
        .iter()
        .map(|_| Acc {
            lines: 0,
            files: 0,
            locations: Vec::new(),
            locations_truncated: false,
            by_folder: BTreeMap::new(),
        })
        .collect();
    let mut report = SearchReport {
        head: None,
        files_searched: 0,
        bytes_searched: 0,
        skipped_binary: 0,
        skipped_large: 0,
        skipped_unreadable: 0,
        excluded_dirs: 0,
        truncated: false,
        patterns: Vec::new(),
    };

    let tree = match repo.head() {
        Ok(reference) => {
            let commit = reference.peel_to_commit()?;
            report.head = Some(commit.id().to_string());
            Some(commit.tree()?)
        }
        Err(e) if matches!(e.code(), ErrorCode::UnbornBranch | ErrorCode::NotFound) => None,
        Err(e) => return Err(e.into()),
    };

    if let Some(tree) = tree {
        let started = Instant::now();
        let walked = tree.walk(TreeWalkMode::PreOrder, |root, entry| {
            let Some(name) = entry.name() else {
                return TreeWalkResult::Ok;
            };
            match entry.kind() {
                Some(ObjectType::Tree) => {
                    if request.exclude_dirs.iter().any(|d| d == name) {
                        report.excluded_dirs += 1;
                        return TreeWalkResult::Skip;
                    }
                    TreeWalkResult::Ok
                }
                Some(ObjectType::Blob) => {
                    if started.elapsed() > limits.deadline
                        || report.files_searched
                            + report.skipped_binary
                            + report.skipped_large
                            + report.skipped_unreadable
                            >= limits.max_files
                    {
                        report.truncated = true;
                        return TreeWalkResult::Abort;
                    }
                    let Ok(blob) = repo.find_blob(entry.id()) else {
                        report.skipped_unreadable += 1;
                        return TreeWalkResult::Ok;
                    };
                    if blob.size() > limits.max_file_bytes {
                        report.skipped_large += 1;
                        return TreeWalkResult::Ok;
                    }
                    if blob.is_binary() {
                        report.skipped_binary += 1;
                        return TreeWalkResult::Ok;
                    }
                    report.files_searched += 1;
                    let content = blob.content();
                    report.bytes_searched += content.len() as u64;
                    let lowered;
                    let bytes: &[u8] = if request.case_sensitive {
                        content
                    } else {
                        lowered = content.to_ascii_lowercase();
                        &lowered
                    };
                    let file_path = format!("{root}{name}");
                    let folder = top_folder(&file_path).to_owned();
                    let mut matched_in_file = vec![false; needles.len()];
                    for (index, line) in bytes.split(|b| *b == b'\n').enumerate() {
                        for (p, needle) in needles.iter().enumerate() {
                            if contains(line, needle) {
                                let acc = &mut accs[p];
                                acc.lines += 1;
                                *acc.by_folder.entry(folder.clone()).or_insert(0) += 1;
                                matched_in_file[p] = true;
                                if acc.locations.len() < limits.max_locations {
                                    acc.locations.push(Location {
                                        path: file_path.clone(),
                                        line: u32::try_from(index + 1).unwrap_or(u32::MAX),
                                    });
                                } else {
                                    acc.locations_truncated = true;
                                }
                            }
                        }
                    }
                    for (p, hit) in matched_in_file.iter().enumerate() {
                        if *hit {
                            accs[p].files += 1;
                        }
                    }
                    TreeWalkResult::Ok
                }
                _ => TreeWalkResult::Ok,
            }
        });
        if let Err(e) = walked
            && !report.truncated
        {
            return Err(e.into());
        }
    }

    report.patterns = request
        .patterns
        .iter()
        .zip(accs)
        .map(|(pattern, acc)| PatternReport {
            pattern: pattern.clone(),
            lines: acc.lines,
            files: acc.files,
            locations: acc.locations,
            locations_truncated: acc.locations_truncated,
            by_folder: acc.by_folder,
        })
        .collect();
    Ok(report)
}

/// What [`read_texts`] found for one content id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlobText<'a> {
    /// The bytes of a text file.
    Text(&'a [u8]),
    /// Binary, or larger than the limit: not text to read.
    Skipped,
    /// The repository does not hold it (the index is older than the repository), or the id is not one.
    Gone,
}

/// Reads file contents by id from the object database of the repository at `path`, handing each to `each` in the
/// order given.
///
/// # Errors
///
/// Fails when `path` is not a repository; a content that cannot be read is reported to `each` as [`BlobText::Gone`].
pub(crate) fn read_texts(
    path: &Path,
    blobs: &[String],
    max_bytes: usize,
    mut each: impl FnMut(&str, BlobText<'_>),
) -> Result<(), GitError> {
    let repo = open(path)?;
    for id in blobs {
        let blob = git2::Oid::from_str(id)
            .ok()
            .and_then(|oid| repo.find_blob(oid).ok());
        match &blob {
            None => each(id, BlobText::Gone),
            Some(b) if b.size() > max_bytes || b.is_binary() => each(id, BlobText::Skipped),
            Some(b) => each(id, BlobText::Text(b.content())),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;

    static COUNTER: AtomicU32 = AtomicU32::new(0);

    /// A repository with one commit holding `files`, in a fresh temporary folder.
    fn repo_with(files: &[(&str, &[u8])]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "sounding-git-search-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).expect("create folder");
        let repo = git2::Repository::init(&dir).expect("init");
        let mut index = repo.index().expect("index");
        for (rel, data) in files {
            let target = dir.join(rel);
            std::fs::create_dir_all(target.parent().expect("parent")).expect("create parent");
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
        dir
    }

    fn patterns(p: &[&str]) -> Vec<String> {
        p.iter().map(|s| (*s).to_owned()).collect()
    }

    fn fixture() -> PathBuf {
        let mut binary = b"T_BIN\n".to_vec();
        binary.push(0);
        repo_with(&[
            (
                "src/a/Bin.java",
                b"class Bin {\n  String t = \"T_BIN\";\n  int x = T_BIN_SIZE;\n}\n",
            ),
            ("docs/n.txt", b"t_bin only lower\n"),
            ("node_modules/m.js", b"T_BIN\n"),
            ("img.bin", &binary),
            ("root.txt", b"no match\nT_BIN\n"),
            ("latin1.txt", b"caf\xe9 T_BIN\n"),
        ])
    }

    #[test]
    fn counts_lines_and_files_like_git_grep_and_never_returns_text() {
        let dir = fixture();
        let pats = patterns(&["T_BIN"]);
        let exclude = patterns(&["node_modules"]);
        let r = search_literals(
            &dir,
            &SearchRequest {
                patterns: &pats,
                exclude_dirs: &exclude,
                case_sensitive: true,
            },
            SearchLimits::default(),
        )
        .expect("search");
        let p = &r.patterns[0];
        assert_eq!(
            (p.lines, p.files),
            (4, 3),
            "Bin.java 2 + root.txt 1 + latin1.txt 1"
        );
        assert_eq!(p.by_folder.get("src"), Some(&2));
        assert_eq!(p.by_folder.get("."), Some(&2));
        let mut found: Vec<(String, u32)> = p
            .locations
            .iter()
            .map(|l| (l.path.clone(), l.line))
            .collect();
        found.sort();
        assert_eq!(
            found,
            vec![
                ("latin1.txt".to_owned(), 1),
                ("root.txt".to_owned(), 2),
                ("src/a/Bin.java".to_owned(), 2),
                ("src/a/Bin.java".to_owned(), 3),
            ]
        );
        assert_eq!(
            (r.excluded_dirs, r.skipped_binary, r.truncated),
            (1, 1, false)
        );
        assert!(r.head.is_some());
        let json = serde_json::to_string(&r).expect("serialize");
        assert!(
            !json.contains("class Bin") && !json.contains("only lower"),
            "no line text in a report"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn case_insensitive_adds_the_lower_case_line_and_large_files_are_skipped_and_counted() {
        let dir = fixture();
        let pats = patterns(&["T_BIN"]);
        let exclude = patterns(&["node_modules"]);
        let r = search_literals(
            &dir,
            &SearchRequest {
                patterns: &pats,
                exclude_dirs: &exclude,
                case_sensitive: false,
            },
            SearchLimits::default(),
        )
        .expect("search");
        assert_eq!(r.patterns[0].lines, 5);
        let small = SearchLimits {
            max_file_bytes: 10,
            ..SearchLimits::default()
        };
        let r = search_literals(
            &dir,
            &SearchRequest {
                patterns: &pats,
                exclude_dirs: &exclude,
                case_sensitive: true,
            },
            small,
        )
        .expect("search");
        assert!(
            r.skipped_large >= 2,
            "Bin.java and latin1.txt are over 10 bytes"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn locations_are_capped_but_the_counts_stay_exact() {
        let many = "T_BIN\n".repeat(7);
        let dir = repo_with(&[("a.txt", many.as_bytes())]);
        let pats = patterns(&["T_BIN", "absent"]);
        let r = search_literals(
            &dir,
            &SearchRequest {
                patterns: &pats,
                exclude_dirs: &[],
                case_sensitive: true,
            },
            SearchLimits {
                max_locations: 2,
                ..SearchLimits::default()
            },
        )
        .expect("search");
        assert_eq!(
            (
                r.patterns[0].lines,
                r.patterns[0].locations.len(),
                r.patterns[0].locations_truncated
            ),
            (7, 2, true)
        );
        assert_eq!((r.patterns[1].lines, r.patterns[1].files), (0, 0));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_repository_with_no_commit_gives_an_empty_report() {
        let dir =
            std::env::temp_dir().join(format!("sounding-git-search-empty-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("create");
        git2::Repository::init(&dir).expect("init");
        let pats = patterns(&["x"]);
        let r = search_literals(
            &dir,
            &SearchRequest {
                patterns: &pats,
                exclude_dirs: &[],
                case_sensitive: true,
            },
            SearchLimits::default(),
        )
        .expect("search");
        assert!(r.head.is_none() && r.files_searched == 0 && !r.truncated);
        let _ = std::fs::remove_dir_all(dir);
    }
}
