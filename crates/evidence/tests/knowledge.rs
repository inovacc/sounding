//! Directive §3 (relations, evidence vs inferred) and §4 (time windows over event or acquisition time).

#![allow(clippy::unwrap_used, reason = "test code")]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use evidence::{Basis, EvidenceError, Node, Origin, Store, Window};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

fn scratch(name: &str) -> PathBuf {
    static N: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "sounding-knowledge-test-{}-{}-{name}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch folder");
    dir
}

fn base() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("contract/acquisition/cases/evidence-record/valid-text-complete.json");
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// A text record: its id, where it lives, its text, when it happened (or none) and when it was captured.
fn record(
    id: &str,
    locator: &str,
    text: &str,
    event_at: Option<&str>,
    acquired_at: &str,
) -> String {
    let mut v = base();
    v["evidence_id"] = json!(id);
    v["source_locator"] = json!(locator);
    v["content"]["text"] = json!(text);
    v["content_sha256"] = json!(
        Sha256::digest(text.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    );
    v["acquired_at"] = json!(acquired_at);
    // The contract requires the field; an item with no known time carries null.
    v["event_at"] = json!(event_at);
    v.to_string()
}

const A: &str = "11111111-1111-4111-8111-111111111111";
const B: &str = "22222222-2222-4222-8222-222222222222";
const C: &str = "33333333-3333-4333-8333-333333333333";
const D: &str = "44444444-4444-4444-8444-444444444444";

/// Four records: A in September, B in November, C in November with a later version D, and one with no event time.
fn seeded() -> Store {
    let mut s = Store::open_with_key(&scratch("seed"), [7u8; 32]).unwrap();
    s.import(
        &record(
            A,
            "mail 1",
            "Kickoff of the mandate.",
            Some("2026-09-10T10:00:00Z"),
            "2026-12-01T00:00:00Z",
        ),
        None,
    )
    .unwrap();
    s.import(
        &record(
            B,
            "mail 2",
            "Scope agreed.",
            Some("2026-11-20T09:00:00Z"),
            "2026-12-01T00:00:00Z",
        ),
        None,
    )
    .unwrap();
    s.import(
        &record(
            C,
            "mail 3",
            "Deadline June.",
            Some("2026-11-25T09:00:00Z"),
            "2026-12-02T00:00:00Z",
        ),
        None,
    )
    .unwrap();
    s.import(
        &record(
            D,
            "mail 3",
            "Deadline April.",
            Some("2026-11-26T09:00:00Z"),
            "2026-12-03T00:00:00Z",
        ),
        None,
    )
    .unwrap();
    s.import(
        &record(
            "55555555-5555-4555-8555-555555555555",
            "note",
            "Undated.",
            None,
            "2026-12-03T00:00:00Z",
        ),
        None,
    )
    .unwrap();
    s
}

fn ids(t: &evidence::Timeline) -> Vec<&str> {
    t.items
        .iter()
        .map(|i| i.summary.evidence_id.as_str())
        .collect()
}

#[test]
fn a_window_on_event_time_keeps_order_skips_old_versions_and_counts_undated() {
    let s = seeded();
    let w = Window::parse("2026-11-01..2026-11-30", 0, Basis::Event).unwrap();
    let t = s.timeline(w, None).unwrap();
    assert_eq!(ids(&t), [B, D], "C is superseded by D; A is in September");
    assert_eq!(t.undated, 1);
}

#[test]
fn a_window_on_acquisition_time_is_another_question() {
    let s = seeded();
    let w = Window::parse("2026-12-01..2026-12-01", 0, Basis::Acquired).unwrap();
    assert_eq!(
        ids(&s.timeline(w, None).unwrap()),
        [A, B],
        "both captured on 1 December, whatever their event time"
    );
}

#[test]
fn relative_windows_count_back_from_now() {
    let s = seeded();
    let now = "2026-11-30T00:00:00Z"
        .parse::<jiff::Timestamp>()
        .unwrap()
        .as_second();
    let t = s
        .timeline(Window::parse("7d", now, Basis::Event).unwrap(), None)
        .unwrap();
    assert_eq!(ids(&t), [D]);
    let t = s
        .timeline(Window::parse("90d", now, Basis::Event).unwrap(), None)
        .unwrap();
    assert_eq!(ids(&t), [A, B, D]);
    assert_eq!(
        s.timeline(Window::parse("24h", now, Basis::Event).unwrap(), None)
            .unwrap()
            .items
            .len(),
        0
    );
}

#[test]
fn window_edges_are_inclusive_and_bad_windows_are_refused() {
    let s = seeded();
    let at = "2026-11-20T09:00:00Z"
        .parse::<jiff::Timestamp>()
        .unwrap()
        .as_second();
    assert_eq!(
        ids(&s
            .timeline(Window::between(at, at, Basis::Event).unwrap(), None)
            .unwrap()),
        [B]
    );
    assert!(
        s.timeline(Window::between(at + 1, at + 1, Basis::Event).unwrap(), None)
            .unwrap()
            .items
            .is_empty()
    );
    for bad in [
        "",
        "d",
        "0d",
        "-3d",
        "7w",
        "2026-12-04..2026-12-01",
        "x..y",
        "99999999999999999d",
    ] {
        assert!(
            Window::parse(bad, 0, Basis::Event).is_err(),
            "«{bad}» must be refused"
        );
    }
}

#[test]
fn a_relation_from_evidence_needs_a_stored_record_and_an_inferred_one_its_reason() {
    let mut s = seeded();
    let epic = Node::new("jira_issue", "PAY-100");
    let repo = Node::new("repository", "inovacc/payments");
    let refuse = |r: Result<i64, EvidenceError>| matches!(r, Err(EvidenceError::Rejected(_)));
    assert!(refuse(s.relate(
        &repo,
        "implements",
        &epic,
        Origin::Evidence,
        None,
        &[]
    )));
    assert!(refuse(s.relate(
        &repo,
        "implements",
        &epic,
        Origin::Evidence,
        None,
        &["66666666-6666-4666-8666-666666666666"]
    )));
    assert!(refuse(s.relate(
        &repo,
        "implements",
        &epic,
        Origin::Inferred,
        Some("  "),
        &[]
    )));
    assert!(refuse(s.relate(
        &repo,
        "owns",
        &epic,
        Origin::Inferred,
        Some("why"),
        &[]
    )));
    assert!(refuse(s.relate(
        &Node::new("", "x"),
        "implements",
        &epic,
        Origin::Inferred,
        Some("why"),
        &[]
    )));
    assert!(
        s.relations_of(&epic).unwrap().is_empty(),
        "nothing was recorded"
    );
}

#[test]
fn evidence_and_inferred_relations_stay_apart_and_support_accumulates() {
    let mut s = seeded();
    let epic = Node::new("jira_issue", "PAY-100");
    let mail = Node::new("evidence", A);
    let repo = Node::new("repository", "inovacc/payments");
    let r1 = s
        .relate(
            &epic,
            "originates_from",
            &mail,
            Origin::Evidence,
            None,
            &[A],
        )
        .unwrap();
    let r2 = s
        .relate(
            &epic,
            "originates_from",
            &mail,
            Origin::Evidence,
            None,
            &[B],
        )
        .unwrap();
    assert_eq!(r1, r2, "the same relation again is the same relation");
    s.relate(
        &repo,
        "implements",
        &epic,
        Origin::Inferred,
        Some("branch name carries PAY-100"),
        &[],
    )
    .unwrap();
    let rels = s.relations_of(&epic).unwrap();
    assert_eq!(rels.len(), 2);
    assert_eq!(rels[0].origin, Origin::Evidence);
    assert_eq!(rels[0].support, [A, B]);
    assert_eq!(rels[1].origin, Origin::Inferred);
    assert_eq!(
        rels[1].rationale.as_deref(),
        Some("branch name carries PAY-100")
    );
    assert!(rels[1].support.is_empty());
    assert_eq!(
        s.relations_of(&repo).unwrap().len(),
        1,
        "found from either end"
    );
}
