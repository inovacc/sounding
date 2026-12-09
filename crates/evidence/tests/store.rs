//! The evidence store against the shared contract `acquisition/1` and the directive's §2 rules: originals kept,
//! duplicates not stored twice, a changed item versioned with the old one kept, hashes checked, artifacts kept by
//! hash and never read from outside the hand-off folder, refusals recorded.

#![allow(clippy::unwrap_used, reason = "test code")]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use evidence::{EvidenceError, Imported, Store};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

fn contract() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("contract")
        .join("acquisition")
}

/// A fresh, empty folder for one test.
fn scratch(name: &str) -> PathBuf {
    static N: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "sounding-evidence-test-{}-{}-{name}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch folder");
    dir
}

fn case(name: &str) -> String {
    std::fs::read_to_string(contract().join("cases").join("evidence-record").join(name))
        .expect("case file")
}

fn hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The valid text record with its text replaced (and its hash recomputed) and its id set.
fn text_record(id: &str, text: &str) -> String {
    let mut v: Value = serde_json::from_str(&case("valid-text-complete.json")).expect("case json");
    v["evidence_id"] = json!(id);
    v["content"]["text"] = json!(text);
    v["content_sha256"] = json!(hex(text.as_bytes()));
    v.to_string()
}

#[test]
fn the_vendored_contract_matches_its_checksums() {
    let sums = std::fs::read_to_string(contract().join("SHA256SUMS")).unwrap();
    let mut checked = 0;
    for line in sums.lines().filter(|l| !l.trim().is_empty()) {
        let (want, file) = line.split_once("  ").expect("`<hash>  <file>`");
        let bytes = std::fs::read(contract().join(file)).unwrap_or_else(|e| panic!("{file}: {e}"));
        assert_eq!(
            hex(&bytes),
            want,
            "{file} differs from the specification it was copied from"
        );
        checked += 1;
    }
    assert!(checked >= 3, "SHA256SUMS lists the schemas and cases");
}

#[test]
fn every_valid_text_case_is_stored_and_every_invalid_case_is_refused_and_recorded() {
    let mut store = Store::open_with_key(&scratch("cases"), [7u8; 32]).unwrap();
    let dir = contract().join("cases").join("evidence-record");
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    let mut invalid = 0;
    for name in &names {
        let json = case(name);
        let result = store.import(&json, None);
        if name.starts_with("invalid-") {
            invalid += 1;
            assert!(
                matches!(result, Err(EvidenceError::Rejected(_))),
                "{name} must be refused, got {result:?}"
            );
        } else if name == "valid-artifact-partial.json" {
            // Valid by the schema; its artifact is a fixture path with no hand-off folder here, so it is refused
            // for that reason and no other.
            match result {
                Err(EvidenceError::Rejected(reason)) => {
                    assert!(reason.contains("carpeta de entrega"), "{reason}")
                }
                other => panic!("{name}: {other:?}"),
            }
        } else {
            // Two valid cases are the same item (same source, locator and text): the second is a duplicate.
            assert!(
                matches!(
                    result,
                    Ok(Imported::Stored { .. } | Imported::Duplicate { .. })
                ),
                "{name} must be accepted, got {result:?}"
            );
        }
    }
    assert!(invalid >= 5, "the contract has invalid cases");
    assert_eq!(
        store.rejections().unwrap().len(),
        invalid + 1,
        "every refusal is recorded"
    );
}

#[test]
fn the_record_is_kept_exactly_as_it_arrived() {
    let mut store = Store::open_with_key(&scratch("original"), [7u8; 32]).unwrap();
    let json = case("valid-text-complete.json");
    let Ok(Imported::Stored { evidence_id, .. }) = store.import(&json, None) else {
        panic!("stored")
    };
    assert_eq!(
        store.original(&evidence_id).unwrap().as_deref(),
        Some(json.as_str())
    );
}

#[test]
fn the_same_item_seen_again_is_not_stored_twice() {
    let mut store = Store::open_with_key(&scratch("dup"), [7u8; 32]).unwrap();
    let first = text_record("11111111-1111-4111-8111-111111111111", "Decision A.");
    let again = text_record("22222222-2222-4222-8222-222222222222", "Decision A.");
    let Ok(Imported::Stored { evidence_id, .. }) = store.import(&first, None) else {
        panic!("stored")
    };
    assert_eq!(
        store.import(&again, None).unwrap(),
        Imported::Duplicate {
            existing: evidence_id
        }
    );
    assert_eq!(store.list().unwrap().len(), 1);
}

#[test]
fn a_changed_item_is_a_new_version_and_the_old_one_stays() {
    let mut store = Store::open_with_key(&scratch("version"), [7u8; 32]).unwrap();
    let v1 = text_record(
        "11111111-1111-4111-8111-111111111111",
        "The window starts on 2027-04-01.",
    );
    let v2 = text_record(
        "22222222-2222-4222-8222-222222222222",
        "The window starts on 2027-06-01.",
    );
    store.import(&v1, None).unwrap();
    assert_eq!(
        store.import(&v2, None).unwrap(),
        Imported::Stored {
            evidence_id: "22222222-2222-4222-8222-222222222222".into(),
            version: 2,
            supersedes: Some("11111111-1111-4111-8111-111111111111".into()),
        }
    );
    let versions: Vec<i64> = store.list().unwrap().iter().map(|s| s.version).collect();
    assert_eq!(versions.len(), 2, "both versions are kept: {versions:?}");
    assert!(
        store
            .original("11111111-1111-4111-8111-111111111111")
            .unwrap()
            .is_some()
    );
}

#[test]
fn a_text_whose_hash_does_not_match_is_refused() {
    let mut store = Store::open_with_key(&scratch("hash"), [7u8; 32]).unwrap();
    let mut v: Value =
        serde_json::from_str(&text_record("11111111-1111-4111-8111-111111111111", "x")).unwrap();
    v["content"]["text"] = json!("y");
    let err = store.import(&v.to_string(), None).unwrap_err();
    assert!(
        matches!(err, EvidenceError::Rejected(ref r) if r.contains("SHA-256 del texto")),
        "{err}"
    );
    assert!(store.list().unwrap().is_empty());
}

#[test]
fn the_same_id_with_other_content_is_refused() {
    let mut store = Store::open_with_key(&scratch("id"), [7u8; 32]).unwrap();
    store
        .import(
            &text_record("11111111-1111-4111-8111-111111111111", "one"),
            None,
        )
        .unwrap();
    let mut other: Value =
        serde_json::from_str(&text_record("11111111-1111-4111-8111-111111111111", "two")).unwrap();
    other["source_locator"] = json!("another thread");
    let err = store.import(&other.to_string(), None).unwrap_err();
    assert!(
        matches!(err, EvidenceError::Rejected(ref r) if r.contains("ya existe")),
        "{err}"
    );
}

/// A record carrying `bytes` as an artifact at `relative` under the hand-off folder.
fn artifact_record(relative: &str, bytes: &[u8], size: usize) -> String {
    let mut v: Value =
        serde_json::from_str(&case("valid-artifact-partial.json")).expect("case json");
    v["content"]["artifact"] = json!(relative);
    v["content"]["size_bytes"] = json!(size);
    v["content_sha256"] = json!(hex(bytes));
    v.to_string()
}

#[test]
fn an_artifact_is_copied_once_under_its_hash() {
    let handoff = scratch("handoff");
    let bytes = b"\x89PNG fixture bytes".to_vec();
    std::fs::create_dir_all(handoff.join("out")).unwrap();
    std::fs::write(handoff.join("out").join("0001.png"), &bytes).unwrap();
    let mut store = Store::open_with_key(&scratch("artifact"), [7u8; 32]).unwrap();
    let result = store
        .import(
            &artifact_record("out/0001.png", &bytes, bytes.len()),
            Some(&handoff),
        )
        .unwrap();
    assert!(matches!(result, Imported::Stored { .. }), "{result:?}");
    let h = hex(&bytes);
    assert_eq!(
        store.object_bytes(&format!("{}/{h}", &h[..2])).unwrap(),
        bytes,
        "the stored object opens to the artifact's bytes"
    );
    let on_disk = std::fs::read(store.object_path(&h)).unwrap();
    assert!(
        !on_disk.windows(4).any(|w| w == b"PNG "),
        "the file on disk is sealed"
    );
}

#[test]
fn an_artifact_outside_the_handoff_folder_is_never_read() {
    let handoff = scratch("escape");
    let outside = handoff.parent().unwrap().join(format!(
        "{}-outside.png",
        handoff.file_name().unwrap().to_string_lossy()
    ));
    std::fs::write(&outside, b"secret").unwrap();
    let mut store = Store::open_with_key(&scratch("escape-store"), [7u8; 32]).unwrap();
    let relative = format!("../{}", outside.file_name().unwrap().to_string_lossy());
    let err = store
        .import(&artifact_record(&relative, b"secret", 6), Some(&handoff))
        .unwrap_err();
    assert!(
        matches!(err, EvidenceError::Rejected(ref r) if r.contains("sale de la carpeta")),
        "{err}"
    );
    let _ = std::fs::remove_file(outside);
}

#[test]
fn an_artifact_of_another_size_is_refused() {
    let handoff = scratch("size");
    std::fs::write(handoff.join("a.png"), b"12345").unwrap();
    let mut store = Store::open_with_key(&scratch("size-store"), [7u8; 32]).unwrap();
    let err = store
        .import(&artifact_record("a.png", b"12345", 6), Some(&handoff))
        .unwrap_err();
    assert!(
        matches!(err, EvidenceError::Rejected(ref r) if r.contains("mide 5 bytes")),
        "{err}"
    );
}

#[test]
fn the_store_survives_a_reopen() {
    let dir = scratch("reopen");
    {
        let mut store = Store::open_with_key(&dir, [7u8; 32]).unwrap();
        store
            .import(&case("valid-text-complete.json"), None)
            .unwrap();
    }
    let store = Store::open_with_key(&dir, [7u8; 32]).unwrap();
    assert_eq!(store.list().unwrap().len(), 1);
}
