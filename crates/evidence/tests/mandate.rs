//! Directive §6 and §10 on the fictional Mastercard fixture: mandate-to-Jira traceability, Jira-to-repository
//! placement, contradiction detection, and justified subtasks, from records imported through the contract.

#![allow(clippy::unwrap_used, reason = "test code")]

use std::path::{Path, PathBuf};

use evidence::gaps::{GapKind, analyze};
use evidence::{Node, Origin, Store};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

fn fixture() -> Value {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/mastercard-mandate.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn node(text: &str) -> Node {
    let (k, v) = text.split_once(':').unwrap();
    Node::new(k, v)
}

/// The fixture's records imported through the contract, and its relations recorded.
fn loaded(name: &str) -> Store {
    let dir: PathBuf =
        std::env::temp_dir().join(format!("sounding-mandate-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut store = Store::open_with_key(&dir, [7u8; 32]).unwrap();
    let base: Value = serde_json::from_str(
        &std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("contract/acquisition/cases/evidence-record/valid-text-complete.json"),
        )
        .unwrap(),
    )
    .unwrap();
    let f = fixture();
    for r in f["records"].as_array().unwrap() {
        let text = r["text"].as_str().unwrap();
        let mut v = base.clone();
        v["evidence_id"] = r["id"].clone();
        v["source"] = r["source"].clone();
        v["source_locator"] = r["locator"].clone();
        v["event_at"] = r["event_at"].clone();
        v["project_context"] = json!("PAY");
        v["content"]["text"] = json!(text);
        v["content_sha256"] = json!(
            Sha256::digest(text.as_bytes())
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
        );
        v["related_entities"] = json!(
            r["related"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| json!({ "kind": p[0], "value": p[1] }))
                .collect::<Vec<_>>()
        );
        store
            .import(&v.to_string(), None)
            .unwrap_or_else(|e| panic!("{}: {e}", r["id"]));
    }
    for rel in f["relations"].as_array().unwrap() {
        let support: Vec<&str> = rel[3]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s.as_str().unwrap())
            .collect();
        let (origin, why) = match rel[4].as_str() {
            Some(w) if support.is_empty() => (Origin::Inferred, Some(w)),
            Some(w) => (Origin::Evidence, Some(w)),
            None => (Origin::Evidence, None),
        };
        store
            .relate(
                &node(rel[0].as_str().unwrap()),
                rel[1].as_str().unwrap(),
                &node(rel[2].as_str().unwrap()),
                origin,
                why,
                &support,
            )
            .unwrap();
    }
    store
}

fn keys(report: &evidence::gaps::Report, kind: GapKind) -> Vec<String> {
    report
        .gaps
        .iter()
        .filter(|g| g.kind == kind)
        .map(|g| g.subject.key.clone())
        .collect()
}

const MANDATE: &str = "a1000000-0000-4000-8000-000000000001";
const MEETING: &str = "a1000000-0000-4000-8000-000000000005";

#[test]
fn a_requirement_no_story_covers_is_found_with_its_records_and_a_parent_epic() {
    let r = analyze(&loaded("req")).unwrap();
    assert_eq!((r.requirements, r.issues), (3, 4));
    assert_eq!(keys(&r, GapKind::RequirementWithoutIssue), ["R3"]);
    let gap = r
        .gaps
        .iter()
        .find(|g| g.kind == GapKind::RequirementWithoutIssue)
        .unwrap();
    assert_eq!(
        gap.evidence,
        [MANDATE, MEETING],
        "the mandate and the meeting that left it without a story"
    );
    let p: Vec<_> = r
        .proposals
        .iter()
        .filter(|p| p.affected.contains(&Node::new("requirement", "R3")))
        .collect();
    assert_eq!(
        p.iter().map(|p| p.kind).collect::<Vec<_>>(),
        ["investigation", "testing"]
    );
    assert_eq!(
        p[0].parent,
        Some(Node::new("jira_issue", "PAY-100")),
        "the epic of the same mandate"
    );
    assert!(!p[0].questions.is_empty() && !p[0].rationale.is_empty());
}

#[test]
fn a_story_only_jira_describes_has_no_business_evidence() {
    let r = analyze(&loaded("biz")).unwrap();
    assert_eq!(
        keys(&r, GapKind::IssueWithoutEvidence),
        ["PAY-105"],
        "stories of the mandate's epic are backed through it"
    );
}

#[test]
fn stories_with_no_repository_are_found_and_the_epic_is_not() {
    let r = analyze(&loaded("repo")).unwrap();
    assert_eq!(
        keys(&r, GapKind::IssueWithoutRepository),
        ["PAY-102", "PAY-105"]
    );
    let p = r
        .proposals
        .iter()
        .find(|p| {
            p.kind == "implementation" && p.parent == Some(Node::new("jira_issue", "PAY-102"))
        })
        .unwrap();
    assert!(
        p.evidence
            .contains(&"a1000000-0000-4000-8000-000000000004".to_owned()),
        "{p:?}"
    );
}

#[test]
fn a_contradiction_becomes_a_blocker_on_the_epic_with_both_records() {
    let r = analyze(&loaded("contra")).unwrap();
    let gap = r
        .gaps
        .iter()
        .find(|g| g.kind == GapKind::Contradiction)
        .unwrap();
    assert!(gap.detail.contains("2027-06-01"), "{}", gap.detail);
    let b = r.proposals.iter().find(|p| p.kind == "blocker").unwrap();
    assert_eq!(b.parent, Some(Node::new("jira_issue", "PAY-100")));
    assert_eq!(b.evidence.len(), 2);
}

#[test]
fn covering_the_requirement_closes_its_gap() {
    let mut s = loaded("close");
    s.relate(
        &Node::new("jira_issue", "PAY-103"),
        "implements",
        &Node::new("requirement", "R3"),
        Origin::Inferred,
        Some("story opened after the analysis"),
        &[],
    )
    .unwrap();
    let r = analyze(&s).unwrap();
    assert!(keys(&r, GapKind::RequirementWithoutIssue).is_empty());
    assert!(
        keys(&r, GapKind::IssueWithoutEvidence).contains(&"PAY-103".to_owned()),
        "a story with only an inferred link"
    );
}
