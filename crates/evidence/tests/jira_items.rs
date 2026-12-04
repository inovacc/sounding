//! BUG-124: `evidence gaps` on Jira records alone. A record is the issue its locator names (key and type), a key an
//! acquirer copies from a description counts only with a key's shape and a known project, and a story whose record
//! names a repository is placed.

#![allow(clippy::unwrap_used, reason = "test code")]

use std::path::Path;

use evidence::gaps::{GapKind, analyze};
use evidence::{Store, is_issue_key};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

#[test]
fn an_issue_key_has_a_project_a_dash_and_a_number() {
    for good in ["INV-80", "A-1", "PAY_2-10", "INV-100"] {
        assert!(is_issue_key(good), "{good}");
    }
    for bad in [
        "", "-", "INV-", "-80", "INV", "CA-01", "INV-0", "inv-80", "1NV-80", "INV-8a", "INV--80",
        "INV-80-1",
    ] {
        assert!(!is_issue_key(bad), "{bad}");
    }
}

fn record(id: &str, locator: &str, related: &[(&str, &str)]) -> String {
    let mut v: Value = serde_json::from_str(
        &std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("contract/acquisition/cases/evidence-record/valid-text-complete.json"),
        )
        .unwrap(),
    )
    .unwrap();
    let text = format!("{locator}\n");
    v["evidence_id"] = json!(id);
    v["source"] = json!("jira");
    v["source_locator"] = json!(locator);
    v["project_context"] = json!("INV");
    v["content"]["text"] = json!(text);
    v["content_sha256"] = json!(
        Sha256::digest(text.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    );
    v["related_entities"] = json!(
        related
            .iter()
            .map(|(k, val)| json!({ "kind": k, "value": val }))
            .collect::<Vec<_>>()
    );
    v.to_string()
}

fn keys(report: &evidence::gaps::Report, kind: GapKind) -> Vec<String> {
    report
        .gaps
        .iter()
        .filter(|g| g.kind == kind)
        .map(|g| g.subject.key.clone())
        .collect()
}

#[test]
fn jira_records_are_their_own_issues_and_text_that_only_looks_like_a_key_is_not() {
    let dir = std::env::temp_dir().join(format!("sounding-jira-items-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut store = Store::open_with_key(&dir, [7u8; 32]).unwrap();
    store
        .import(
            &record(
                "b1000000-0000-4000-8000-000000000001",
                "INV-79 (Epic) SDK parity — https://example.test/browse/INV-79",
                &[("repository", "org/sdk-php")],
            ),
            None,
        )
        .unwrap();
    store
        .import(
            &record(
                "b1000000-0000-4000-8000-000000000002",
                "INV-80 (História) Update the pinned contracts — https://example.test/browse/INV-80",
                &[
                    ("jira_issue", "INV-79"),
                    ("jira_issue", "INV-81"),
                    ("jira_issue", "PSR-18"),
                    ("jira_issue", "CA-01"),
                    ("jira_issue", "CT-01"),
                    ("repository", "org/sdk-php"),
                ],
            ),
            None,
        )
        .unwrap();

    let r = analyze(&store).unwrap();
    let mut all: Vec<String> = r.gaps.iter().map(|g| g.subject.key.clone()).collect();
    all.sort();
    all.dedup();
    assert_eq!(all, ["INV-79", "INV-80", "INV-81"], "{r:#?}");
    assert_eq!(r.issues, 3, "{r:#?}");
    // INV-80's record names the repository, INV-79 is an epic: only the subtask with no record is unplaced
    assert_eq!(
        keys(&r, GapKind::IssueWithoutRepository),
        ["INV-81"],
        "{r:#?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
