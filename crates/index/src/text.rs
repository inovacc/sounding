//! The strings of the indexed files (operator, 2026-12-09): which words each file content holds, so a question
//! about the code ("which applications use base64") is answered from the index instead of reading every repository.
//!
//! `files` already keeps every file of every HEAD with its path and the id of its content (`blob`). This module adds
//! the other half: one row per distinct content in `text_blobs`, and its words in the full-text table `text_terms`
//! under the same row id. A content shared by many files or many copies of a repository is read and stored once, and a
//! word leads to its files, with their paths, through `files.blob`. A content never changes under its id, so a row is
//! never stale; what a rescan brings is new contents, which [`Index::text_missing`] names.

use std::collections::BTreeSet;

use rusqlite::params;

use crate::{Index, IndexError};

/// The table of contents and the full-text table of their words (see the module's description).
pub(crate) const MIGRATION: &str = r"
CREATE TABLE text_blobs (
    id   INTEGER PRIMARY KEY,
    blob TEXT NOT NULL UNIQUE,
    -- 1: its words are in text_terms; 0: it was left out (binary, too large, gone from the repository)
    read INTEGER NOT NULL
);
CREATE VIRTUAL TABLE text_terms USING fts5(body, content='', detail=none);
CREATE INDEX files_by_blob ON files(blob);
";

/// A word shorter than this is not kept.
const MIN_WORD: usize = 2;
/// A word longer than this is not kept (hashes, encoded data, minified names).
const MAX_WORD: usize = 40;

fn keep(words: &mut BTreeSet<String>, word: &str) {
    let n = word.chars().count();
    if (MIN_WORD..=MAX_WORD).contains(&n) && !word.chars().all(|c| c.is_ascii_digit()) {
        words.insert(word.to_lowercase());
    }
}

/// The parts of a camel-case word: `base64Encode` gives `base64` and `Encode`, `HTTPServer` gives `HTTP` and
/// `Server`. A word with no such boundary gives nothing (the word itself is kept by the caller).
fn camel_parts(word: &str) -> Vec<&str> {
    let chars: Vec<(usize, char)> = word.char_indices().collect();
    let mut cuts = Vec::new();
    for w in chars.windows(2) {
        let ((_, a), (at, b)) = (w[0], w[1]);
        if (a.is_lowercase() || a.is_ascii_digit()) && b.is_uppercase() {
            cuts.push(at);
        }
    }
    for w in chars.windows(3) {
        let ((_, a), (at, b), (_, c)) = (w[0], w[1], w[2]);
        if a.is_uppercase() && b.is_uppercase() && c.is_lowercase() {
            cuts.push(at);
        }
    }
    if cuts.is_empty() {
        return Vec::new();
    }
    cuts.sort_unstable();
    cuts.dedup();
    let mut parts = Vec::with_capacity(cuts.len() + 1);
    let mut from = 0;
    for cut in cuts {
        parts.push(&word[from..cut]);
        from = cut;
    }
    parts.push(&word[from..]);
    parts
}

/// The words of a file's text, lower case, each once, separated by spaces: every run of letters and digits (so `_`,
/// `.`, `-` and the rest separate words), and for a camel-case run also its parts. Empty when the text holds none.
#[must_use]
pub fn words(text: &str) -> String {
    let mut set = BTreeSet::new();
    for run in text.split(|c: char| !c.is_alphanumeric()) {
        if run.is_empty() {
            continue;
        }
        keep(&mut set, run);
        for part in camel_parts(run) {
            keep(&mut set, part);
        }
    }
    let mut out = String::new();
    for w in set {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(&w);
    }
    out
}

/// The words of one term of a question, lower case: its runs of letters and digits of at least two characters.
#[must_use]
pub fn query_words(term: &str) -> Vec<String> {
    term.split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() >= MIN_WORD)
        .map(str::to_lowercase)
        .collect()
}

/// The full-text query for one term of a question: every word of the term must be in the file. `base64` asks for
/// the word `base64`; `serde_json` for `serde` and `json`. A term that ends in `*` asks for the words that begin
/// with its last word: `encod*` finds `encode`, `encoder` and `encoding`. `None` when the term holds no word.
#[must_use]
pub fn match_query(term: &str) -> Option<String> {
    let mut parts: Vec<String> = query_words(term)
        .iter()
        .map(|w| format!("\"{w}\""))
        .collect();
    if term.trim_end().ends_with('*')
        && let Some(last) = parts.last_mut()
    {
        last.push('*');
    }
    (!parts.is_empty()).then(|| parts.join(" AND "))
}

impl Index {
    /// The contents of a repository's files that are not in the text index yet, as `(blob, size)`, each once.
    ///
    /// # Errors
    /// Fails on any SQLite error.
    pub fn text_missing(&self, repo_id: i64) -> Result<Vec<(String, u64)>, IndexError> {
        let mut stmt = self.conn.prepare(
            "SELECT f.blob, MAX(f.size) FROM files f
             WHERE f.repo_id = ?1 AND NOT EXISTS (SELECT 1 FROM text_blobs b WHERE b.blob = f.blob)
             GROUP BY f.blob",
        )?;
        let rows = stmt.query_map([repo_id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?.cast_unsigned()))
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Records contents as indexed, in one transaction: `(blob, Some(words))` with its words ([`words`]), or
    /// `(blob, None)` for one left out, so it is not read again. A content already recorded is left as it is.
    ///
    /// # Errors
    /// Fails on any SQLite error; nothing of the batch is kept then.
    pub fn save_text(&mut self, batch: &[(String, Option<String>)]) -> Result<(), IndexError> {
        let tx = self.conn.transaction()?;
        {
            let mut blob =
                tx.prepare("INSERT OR IGNORE INTO text_blobs (blob, read) VALUES (?1, ?2)")?;
            let mut body = tx.prepare("INSERT INTO text_terms (rowid, body) VALUES (?1, ?2)")?;
            for (id, text) in batch {
                let text = text.as_deref().filter(|t| !t.is_empty());
                if blob.execute(params![id, i64::from(text.is_some())])? == 1
                    && let Some(text) = text
                {
                    body.execute(params![tx.last_insert_rowid(), text])?;
                }
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Every indexed file whose content matches `query` ([`match_query`]), as `(repo_id, path, blob)`, repository by
    /// repository.
    ///
    /// # Errors
    /// Fails on any SQLite error.
    pub fn text_files(&self, query: &str) -> Result<Vec<(i64, String, String)>, IndexError> {
        let mut stmt = self.conn.prepare(
            "SELECT f.repo_id, f.path, f.blob FROM text_terms t
             JOIN text_blobs b ON b.id = t.rowid
             JOIN files f ON f.blob = b.blob
             WHERE text_terms MATCH ?1
             ORDER BY f.repo_id, f.path",
        )?;
        let rows = stmt.query_map([query], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// How many distinct contents the text index holds: `(with their words, left out)`.
    ///
    /// # Errors
    /// Fails on any SQLite error.
    pub fn text_counts(&self) -> Result<(u64, u64), IndexError> {
        Ok(self.conn.query_row(
            "SELECT COALESCE(SUM(read), 0), COALESCE(SUM(1 - read), 0) FROM text_blobs",
            [],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?.cast_unsigned(),
                    r.get::<_, i64>(1)?.cast_unsigned(),
                ))
            },
        )?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_lower_case_once_each_with_the_parts_of_camel_case() {
        assert_eq!(
            words("use base64::Engine;\nlet x = base64Encode(HTTPServer, snake_case_9);"),
            "base64 base64encode case encode engine http httpserver let server snake use"
        );
        // Empty text, separators alone, one letter, a number, and a word at the length limit and one past it.
        for nothing in ["", " \n\t", "_-.:", "a b c", "42 7"] {
            assert_eq!(words(nothing), "", "{nothing:?}");
        }
        let at = "a".repeat(MAX_WORD);
        assert_eq!(words(&at), at);
        assert_eq!(words(&"a".repeat(MAX_WORD + 1)), "");
        assert_eq!(words("café Ação"), "ação café");
    }

    #[test]
    fn a_term_asks_for_each_of_its_words() {
        assert_eq!(match_query("Base64").as_deref(), Some("\"base64\""));
        assert_eq!(
            match_query("serde_json").as_deref(),
            Some("\"serde\" AND \"json\"")
        );
        assert_eq!(match_query("a \"b\" OR *").as_deref(), Some("\"or\"*"));
        assert_eq!(match_query("encod*").as_deref(), Some("\"encod\"*"));
        assert_eq!(
            match_query("std::fmt* ").as_deref(),
            Some("\"std\" AND \"fmt\"*")
        );
        assert_eq!(query_words("Base64-URL x"), ["base64", "url"]);
        for nothing in ["", "-", "\"", "a", "* ( )", "*", "a*"] {
            assert_eq!(match_query(nothing), None, "{nothing:?}");
        }
    }

    #[test]
    fn a_word_leads_to_every_file_with_that_content_and_a_content_is_stored_once()
    -> Result<(), IndexError> {
        let mut idx = Index::open_in_memory()?;
        idx.conn.execute_batch(
            "INSERT INTO repositories (id, root, commits_truncated, scanned_at) VALUES (1, 'C:/one', 0, 0), (2, 'C:/two', 0, 0);
             INSERT INTO files (repo_id, path, size, blob) VALUES
               (1, 'src/a.rs', 10, 'aa'), (1, 'img.png', 99, 'bb'), (2, 'copy/a.rs', 10, 'aa'), (2, 'b.go', 5, 'cc');",
        )?;
        assert_eq!(idx.text_missing(1)?.len(), 2);
        idx.save_text(&[
            ("aa".to_owned(), Some(words("let x = base64Encode(y)"))),
            ("bb".to_owned(), None),
        ])?;
        // Saved again with other words: the first record stays.
        idx.save_text(&[("aa".to_owned(), Some("other".to_owned()))])?;
        assert_eq!(idx.text_counts()?, (1, 1));
        assert!(idx.text_missing(1)?.is_empty());
        assert_eq!(idx.text_missing(2)?, [("cc".to_owned(), 5)]);

        let q = |t: &str| match_query(t).expect("a query");
        assert_eq!(
            idx.text_files(&q("base64"))?,
            [
                (1, "src/a.rs".to_owned(), "aa".to_owned()),
                (2, "copy/a.rs".to_owned(), "aa".to_owned())
            ]
        );
        assert_eq!(idx.text_files(&q("BASE64ENCODE"))?.len(), 2);
        assert!(idx.text_files(&q("other"))?.is_empty());
        assert!(
            idx.text_files(&q("base"))?.is_empty(),
            "a whole word, not a prefix"
        );
        assert_eq!(idx.text_files(&q("base*"))?.len(), 2, "a prefix when asked");
        assert_eq!(idx.text_files(&q("enco*"))?.len(), 2);
        assert!(idx.text_files(&q("ncod*"))?.is_empty());
        Ok(())
    }
}
