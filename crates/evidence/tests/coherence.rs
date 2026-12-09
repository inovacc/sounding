//! What a person said in Google Chat checked against Jira and the code: keys read from text, Jira's own records,
//! a real git repository's commits and branches, and the per-issue verdict.

#![allow(clippy::unwrap_used, reason = "test code")]

use std::path::{Path, PathBuf};
use std::process::Command;

use evidence::coherence::{check, jira_keys, link_code, link_mentions, request};
use evidence::{Store, acquire::check_request};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

fn scratch(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("sounding-coherence-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn jira_keys_are_read_at_their_edges() {
    assert_eq!(
        jira_keys("ver PAY-101 y (OPS2-7). PAY-101 otra vez"),
        ["PAY-101", "OPS2-7"]
    );
    assert_eq!(
        jira_keys("AB-1 ABCDEFGHIJ-1234567"),
        ["AB-1", "ABCDEFGHIJ-1234567"],
        "2 letters, 10 letters, 7 digits"
    );
    for none in [
        "",
        "-",
        "A-1",
        "ABCDEFGHIJK-1",
        "PAY-12345678",
        "pay-1",
        "XPAY-12a",
        "_PAY-1",
        "PAY-",
        "PAY1",
        "2PAY-1",
    ] {
        assert!(
            jira_keys(none).is_empty(),
            "{none:?} → {:?}",
            jira_keys(none)
        );
    }
}

#[test]
fn a_request_for_a_person_in_google_chat_meets_the_contract() {
    let r = request(
        "google_chat",
        "Lo que comentó Ana sobre tokenización",
        "Abre Google Chat y lee los mensajes de Ana de los últimos 7 días",
        &["Ana".to_owned()],
        &["token".to_owned()],
        &[],
        7,
        1_764_806_400,
    )
    .unwrap();
    check_request(&r).unwrap();
    assert_eq!(
        r["filters"],
        json!({ "participants": ["Ana"], "keywords": ["token"] })
    );
    assert_eq!(r["time_range"]["to"], "2025-12-04T00:00:00Z");
    assert_eq!(r["time_range"]["from"], "2025-11-27T00:00:00Z");
}

fn record(id: &str, source: &str, locator: &str, text: &str) -> String {
    let base: Value = serde_json::from_str(
        &std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("contract/acquisition/cases/evidence-record/valid-text-complete.json"),
        )
        .unwrap(),
    )
    .unwrap();
    let mut v = base;
    v["evidence_id"] = json!(id);
    v["source"] = json!(source);
    v["source_locator"] = json!(locator);
    v["content"]["text"] = json!(text);
    v["content_sha256"] = json!(
        Sha256::digest(text.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    );
    v["related_entities"] = json!([]);
    v.to_string()
}

fn git(dir: &Path, args: &[&str]) {
    let ok = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.invalid",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .status()
        .unwrap()
        .success();
    assert!(ok, "git {args:?}");
}

#[test]
fn what_ana_said_is_checked_against_jira_and_the_code() {
    let mut s = Store::open_with_key(&scratch("store"), [7u8; 32]).unwrap();
    let chat = "c1000000-0000-4000-8000-000000000001";
    let jira = "c1000000-0000-4000-8000-000000000002";
    s.import(
        &record(
            chat,
            "google_chat",
            "Space Pagos, Ana, 2026-12-01 10:02",
            "Ana: PAY-101 ya está y falta abrir PAY-200 para los avisos",
        ),
        None,
    )
    .unwrap();
    s.import(
        &record(
            jira,
            "jira",
            "PAY-101 (story) Tokens on file",
            "PAY-101: provisionar tokens. Relacionada: PAY-300",
        ),
        None,
    )
    .unwrap();

    let m = link_mentions(&mut s).unwrap();
    assert_eq!(
        (m.records_read, m.relations),
        (2, 3),
        "chat names 101 and 200; Jira documents 101 and its link to 300 is not evidence"
    );

    let repo = scratch("repo");
    git(&repo, &["init", "-q", "-b", "main"]);
    git(
        &repo,
        &[
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "feat: PAY-101 tokens on file",
        ],
    );
    let (hits, unreadable) = link_code(
        &mut s,
        &[
            ("pagos".to_owned(), repo),
            ("perdido".to_owned(), scratch("not-a-repo").join("x")),
        ],
    )
    .unwrap();
    assert_eq!(hits.len(), 1, "{hits:?}");
    assert!(
        hits[0].reason.starts_with("commit ") && hits[0].reason.contains("PAY-101"),
        "{}",
        hits[0].reason
    );
    assert_eq!(unreadable.len(), 1);

    let checks = check(&s).unwrap();
    let get = |k: &str| {
        checks
            .iter()
            .find(|c| c.key == k)
            .unwrap_or_else(|| panic!("{k} in {checks:?}"))
    };
    assert_eq!(get("PAY-101").verdict(), "coherente");
    assert_eq!(
        get("PAY-101").said_in,
        [(chat.to_owned(), "google_chat".to_owned())]
    );
    assert_eq!(
        get("PAY-200").verdict(),
        "falta en Jira; falta en el código"
    );
    assert!(
        checks.iter().all(|c| c.key != "PAY-300"),
        "a key only Jira names is not reported"
    );

    // a branch counts too, and linking again adds nothing
    let repo2 = scratch("repo2");
    git(&repo2, &["init", "-q", "-b", "main"]);
    git(&repo2, &["commit", "-q", "--allow-empty", "-m", "init"]);
    git(&repo2, &["branch", "feat/PAY-200-avisos"]);
    let (hits, _) = link_code(&mut s, &[("avisos".to_owned(), repo2)]).unwrap();
    assert_eq!(
        hits.iter().map(|h| h.reason.as_str()).collect::<Vec<_>>(),
        ["rama feat/PAY-200-avisos"]
    );
    assert_eq!(link_mentions(&mut s).unwrap().relations, 3);
    assert_eq!(
        check(&s)
            .unwrap()
            .iter()
            .find(|c| c.key == "PAY-200")
            .unwrap()
            .verdict(),
        "falta en Jira"
    );
}
