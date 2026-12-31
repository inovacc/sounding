//! Directive §2, encryption at rest: what a record says is not readable in the store's files, a store opened with
//! another key reads nothing, and a store from before sealing is sealed in place with nothing lost.

#![allow(clippy::unwrap_used, reason = "test code")]

use std::path::{Path, PathBuf};

use evidence::{EvidenceError, Imported, Store};
use rusqlite::{Connection, params};
use serde_json::Value;

const KEY: [u8; 32] = [7u8; 32];

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sounding-at-rest-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn case() -> String {
    std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("contract/acquisition/cases/evidence-record/valid-text-complete.json"),
    )
    .unwrap()
}

/// Whether `needle` is anywhere in the store's database files.
fn on_disk(dir: &Path, needle: &str) -> bool {
    ["evidence.sqlite", "evidence.sqlite-wal"].iter().any(|f| {
        std::fs::read(dir.join(f))
            .is_ok_and(|b| b.windows(needle.len()).any(|w| w == needle.as_bytes()))
    })
}

#[test]
fn a_records_locator_and_text_are_not_readable_in_the_files() {
    let dir = scratch("clear");
    let record = case();
    let v: Value = serde_json::from_str(&record).unwrap();
    let locator = v["source_locator"].as_str().unwrap().to_owned();
    let text = v["content"]["text"].as_str().unwrap().to_owned();
    {
        let mut s = Store::open_with_key(&dir, KEY).unwrap();
        s.import(&record, None).unwrap();
        assert_eq!(
            s.list().unwrap()[0].source_locator,
            locator,
            "read back in clear"
        );
        assert_eq!(
            s.original(v["evidence_id"].as_str().unwrap())
                .unwrap()
                .as_deref(),
            Some(record.as_str())
        );
        assert!(
            matches!(s.import(&record, None).unwrap(), Imported::Duplicate { .. }),
            "found again by its fingerprint"
        );
        assert!(s.import("{not json", None).is_err());
    }
    for needle in [locator.as_str(), text.as_str(), "not json"] {
        assert!(
            !on_disk(&dir, needle),
            "{needle:?} is readable in the store's files"
        );
    }
}

#[test]
fn another_key_reads_nothing() {
    let dir = scratch("key");
    Store::open_with_key(&dir, KEY)
        .unwrap()
        .import(&case(), None)
        .unwrap();
    let other = Store::open_with_key(&dir, [8u8; 32]).unwrap();
    assert!(matches!(other.list(), Err(EvidenceError::Seal(_))));
}

#[test]
fn a_store_from_before_sealing_is_sealed_in_place() {
    let dir = scratch("old");
    let record = case();
    let v: Value = serde_json::from_str(&record).unwrap();
    let locator = v["source_locator"].as_str().unwrap();
    let id = v["evidence_id"].as_str().unwrap();
    {
        // the shape PR #36 and #37 wrote, with one record and one artifact file in clear
        let c = Connection::open(dir.join("evidence.sqlite")).unwrap();
        c.execute_batch(
            "CREATE TABLE evidence (evidence_id TEXT PRIMARY KEY, source TEXT NOT NULL, source_locator TEXT NOT NULL,
                event_at TEXT, acquired_at TEXT NOT NULL, stored_at INTEGER NOT NULL, content_sha256 TEXT NOT NULL,
                artifact_object TEXT, sensitivity TEXT NOT NULL, completeness TEXT NOT NULL, request_id TEXT NOT NULL,
                execution_id TEXT NOT NULL, version INTEGER NOT NULL, supersedes TEXT REFERENCES evidence(evidence_id),
                original_json TEXT NOT NULL);
             CREATE UNIQUE INDEX evidence_same_item ON evidence(source, source_locator, content_sha256);",
        )
        .unwrap();
        let s = |k: &str| v[k].as_str().map(str::to_owned);
        c.execute(
            "INSERT INTO evidence VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6, NULL, ?7, ?8, ?9, ?10, 1, NULL, ?11)",
            params![
                id,
                s("source"),
                locator,
                s("event_at"),
                s("acquired_at"),
                s("content_sha256"),
                s("sensitivity"),
                s("completeness"),
                s("request_id"),
                s("execution_id"),
                record
            ],
        )
        .unwrap();
        std::fs::create_dir_all(dir.join("objects/ab")).unwrap();
        std::fs::write(dir.join("objects/ab/abcd"), b"PNG clear artifact").unwrap();
    }
    {
        let mut s = Store::open_with_key(&dir, KEY).unwrap();
        assert_eq!(s.original(id).unwrap().as_deref(), Some(record.as_str()));
        assert_eq!(s.list().unwrap()[0].source_locator, locator);
        assert_eq!(s.object_bytes("ab/abcd").unwrap(), b"PNG clear artifact");
        assert!(matches!(
            s.import(&record, None).unwrap(),
            Imported::Duplicate { .. }
        ));
    }
    assert!(!on_disk(&dir, locator));
    assert!(
        !std::fs::read(dir.join("objects/ab/abcd"))
            .unwrap()
            .starts_with(b"PNG")
    );
    // opening again changes nothing and loses nothing
    let s = Store::open_with_key(&dir, KEY).unwrap();
    assert_eq!(s.original(id).unwrap().as_deref(), Some(record.as_str()));
    assert_eq!(s.object_bytes("ab/abcd").unwrap(), b"PNG clear artifact");
}
