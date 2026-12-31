//! How many lines a named set of repositories has in common (BUG-74): [`crate::analyze`] compares whole files, so two
//! files that share most of their lines share nothing there. This compares their lines.
//!
//! What counts is a line with at least one letter or digit, its trailing blanks removed. The lines of a repository are
//! a multiset: a line three times in one and twice in another is two in common. Only 64-bit hashes are held, not text.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hasher as _};

use serde::Serialize;

/// Lock files: written by a tool, long, and alike in every project that uses the same libraries.
const LOCK_FILES: &[&str] = &[
    "cargo.lock",
    "package-lock.json",
    "pnpm-lock.yaml",
    "yarn.lock",
    "go.sum",
];

/// What a file is to a comparison of lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    Code,
    /// Counted apart.
    Lock,
    /// The same across unrelated projects (licences, editor and ignore files): left out.
    Boilerplate,
}

/// What the file at `path` (slashes as git writes them) is to the comparison.
#[must_use]
pub fn file_kind(path: &str) -> FileKind {
    let name = path.rsplit('/').next().unwrap_or(path);
    if LOCK_FILES.iter().any(|l| l.eq_ignore_ascii_case(name)) {
        FileKind::Lock
    } else if crate::boilerplate(path) {
        FileKind::Boilerplate
    } else {
        FileKind::Code
    }
}

/// The lines of one repository, each with how many times it is there.
#[derive(Debug, Clone, Default)]
pub struct Lines {
    counts: HashMap<u64, u64>,
    total: u64,
}

impl Lines {
    /// Adds the lines of one text file.
    pub fn add(&mut self, text: &[u8]) {
        for line in text.split(|b| *b == b'\n') {
            let line = line.trim_ascii_end();
            if !says_something(line) {
                continue;
            }
            let mut h = DefaultHasher::new();
            h.write(line);
            *self.counts.entry(h.finish()).or_default() += 1;
            self.total += 1;
        }
    }

    /// How many lines were added.
    #[must_use]
    pub fn total(&self) -> u64 {
        self.total
    }

    fn of(&self, line: u64) -> u64 {
        self.counts.get(&line).copied().unwrap_or(0)
    }
}

/// Whether `line` has a letter or a digit, of any alphabet.
fn says_something(line: &[u8]) -> bool {
    line.iter().any(u8::is_ascii_alphanumeric)
        || (!line.is_ascii()
            && String::from_utf8_lossy(line)
                .chars()
                .any(char::is_alphanumeric))
}

/// One repository of the comparison. `alone + shared == lines`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Counted {
    pub root: String,
    pub lines: u64,
    /// Lines no other repository of the set holds.
    pub alone: u64,
    /// Lines at least one other holds.
    pub shared: u64,
}

/// The lines two repositories have in common.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InCommon {
    pub a: String,
    pub b: String,
    pub lines: u64,
}

/// What [`between`] counts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Between {
    pub repos: Vec<Counted>,
    /// Every pair, in the order the repositories were given.
    pub pairs: Vec<InCommon>,
    /// The lines every repository of the set holds.
    pub all: u64,
}

/// The lines each repository of `sets` holds alone, and those each pair and all of them have in common.
#[must_use]
pub fn between(sets: &[(String, Lines)]) -> Between {
    let repos = sets
        .iter()
        .enumerate()
        .map(|(i, (root, mine))| {
            let shared = mine
                .counts
                .iter()
                .map(|(line, n)| {
                    let elsewhere = sets
                        .iter()
                        .enumerate()
                        .filter(|(j, _)| *j != i)
                        .map(|(_, (_, other))| other.of(*line))
                        .max()
                        .unwrap_or(0);
                    elsewhere.min(*n)
                })
                .sum();
            Counted {
                root: root.clone(),
                lines: mine.total,
                alone: mine.total - shared,
                shared,
            }
        })
        .collect();
    let mut pairs = Vec::new();
    for (i, (a, mine)) in sets.iter().enumerate() {
        for (b, other) in &sets[i + 1..] {
            pairs.push(InCommon {
                a: a.clone(),
                b: b.clone(),
                lines: mine
                    .counts
                    .iter()
                    .map(|(line, n)| other.of(*line).min(*n))
                    .sum(),
            });
        }
    }
    let all = sets.first().map_or(0, |(_, first)| {
        first
            .counts
            .iter()
            .map(|(line, n)| {
                sets[1..]
                    .iter()
                    .map(|(_, other)| other.of(*line))
                    .fold(*n, u64::min)
            })
            .sum()
    });
    Between { repos, pairs, all }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(name: &str, text: &str) -> (String, Lines) {
        let mut l = Lines::default();
        l.add(text.as_bytes());
        (name.to_owned(), l)
    }

    #[test]
    fn three_sets_are_counted_alone_by_pair_and_together() {
        // `x` three times in a, twice in b, once in c; `y` in a and b; one line of its own in each
        let r = between(&[
            set("a", "x\nx\nx\ny\nonly a\n"),
            set("b", "x\nx\ny\nonly b\n"),
            set("c", "x\nonly c\n"),
        ]);
        let n: Vec<_> = r
            .repos
            .iter()
            .map(|c| (c.lines, c.alone, c.shared))
            .collect();
        assert_eq!(n, [(5, 2, 3), (4, 1, 3), (2, 1, 1)]);
        let p: Vec<_> = r.pairs.iter().map(|p| p.lines).collect();
        assert_eq!(p, [3, 1, 1], "a-b, a-c, b-c");
        assert_eq!(r.all, 1);
    }

    #[test]
    fn a_set_compared_with_itself_has_nothing_of_its_own() {
        let text = "fn a() {}\nfn a() {}\nlet x = 1;\n";
        let r = between(&[set("a", text), set("b", text)]);
        assert!(r.repos.iter().all(|c| c.alone == 0 && c.shared == 3));
        assert_eq!((r.pairs[0].lines, r.all), (3, 3));
    }

    #[test]
    fn a_line_with_no_letter_or_digit_does_not_count_and_trailing_blanks_do_not_matter() {
        let (_, l) = set("a", "}\n\n  \n// ----\n─────\nx \t\r\nñ\n7");
        assert_eq!(l.total(), 3, "x, ñ and 7");
        assert_eq!(between(&[("a".into(), l), set("b", "x\n")]).all, 1);
        assert_eq!(set("empty", "").1.total(), 0);
    }

    #[test]
    fn lock_files_and_boilerplate_are_told_from_code() {
        assert_eq!(file_kind("ui/package-lock.json"), FileKind::Lock);
        assert_eq!(file_kind("Cargo.lock"), FileKind::Lock);
        assert_eq!(file_kind("docs/LICENSE.md"), FileKind::Boilerplate);
        assert_eq!(file_kind("src/cargo.lock.rs"), FileKind::Code);
    }
}
