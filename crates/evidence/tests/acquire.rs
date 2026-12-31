//! The Motus client against a double that answers as Motus's MCP tools do (Motus PR #40/#41, 2026-12-04): the report
//! `{action, status, code, acquisition}`, refusal codes `requester_unnamed`, `request_id_reused`, `field_not_allowed`,
//! `operation_unknown`, and `motus_operation` paging with `records_from` / `records_limit`.

#![allow(clippy::unwrap_used, reason = "test code")]

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use evidence::Store;
use evidence::acquire::{AcquireError, Tools, Waiting, acquire, person_action};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

fn scratch(name: &str) -> PathBuf {
    static N: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "sounding-acquire-test-{}-{}-{name}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch");
    dir
}

fn case(kind: &str, name: &str) -> Value {
    let p = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("contract/acquisition/cases")
        .join(kind)
        .join(name);
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn request() -> Value {
    case("request", "valid-gmail-without-filters.json")
}

/// A record of the request with its own id, locator and text.
fn record(n: u32, text: &str) -> Value {
    let mut v = case("evidence-record", "valid-text-complete.json");
    v["evidence_id"] = json!(format!("{n:08}-1111-4111-8111-111111111111"));
    v["source_locator"] = json!(format!("message {n}"));
    v["content"]["text"] = json!(text);
    v["content_sha256"] = json!(
        Sha256::digest(text.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    );
    v
}

fn report(response: Value) -> Value {
    json!({ "action": "acquisition", "status": "completed", "code": "ok", "acquisition": response })
}

fn response(status: &str, total: u64) -> Value {
    json!({
        "protocol_version": "acquisition/1",
        "request_id": request()["request_id"],
        "execution_id": "op-1",
        "status": status,
        "records_total": total,
        "errors": [],
        "limitations": []
    })
}

/// Motus as a list of statuses the execution passes through, then its records.
struct Double {
    statuses: VecDeque<&'static str>,
    records: Vec<Value>,
    calls: Vec<(String, Value)>,
    refuse: Option<&'static str>,
}

impl Double {
    fn new(statuses: &[&'static str], records: Vec<Value>) -> Double {
        Double {
            statuses: statuses.iter().copied().collect(),
            records,
            calls: Vec::new(),
            refuse: None,
        }
    }

    fn tools(&self) -> Vec<&str> {
        self.calls.iter().map(|(t, _)| t.as_str()).collect()
    }
}

impl Tools for Double {
    fn call(&mut self, tool: &str, arguments: Value) -> Result<Value, AcquireError> {
        self.calls.push((tool.to_owned(), arguments.clone()));
        if let Some(code) = self.refuse {
            return Ok(json!({ "action": tool, "status": "failed", "code": code }));
        }
        let total = self.records.len() as u64;
        let status = if self.statuses.len() > 1 {
            self.statuses.pop_front().unwrap()
        } else {
            self.statuses[0]
        };
        match tool {
            "motus_submit" => Ok(report(response(status, total))),
            "motus_operation" => {
                if arguments["operation_id"] != "op-1" {
                    return Ok(
                        json!({ "action": tool, "status": "failed", "code": "operation_unknown" }),
                    );
                }
                let from = usize::try_from(arguments["records_from"].as_u64().unwrap()).unwrap();
                let limit = usize::try_from(arguments["records_limit"].as_u64().unwrap()).unwrap();
                let mut r = response(status, total);
                if limit > 0 {
                    let page: Vec<Value> = self
                        .records
                        .iter()
                        .skip(from)
                        .take(limit)
                        .cloned()
                        .collect();
                    r["records_from"] = json!(from);
                    r["evidence_records"] = json!(page);
                }
                Ok(report(r))
            }
            "motus_cancel" => {
                let mut r = response(status, total);
                r["limitations"] = json!(["delivered"]);
                Ok(report(r))
            }
            other => panic!("unexpected tool {other}"),
        }
    }
}

fn quick(page: u32) -> Waiting {
    Waiting {
        poll: Duration::from_millis(1),
        at_most: Duration::from_secs(5),
        page,
    }
}

#[test]
fn records_are_stored_page_by_page_and_motus_is_told_they_were_delivered() {
    let mut store = Store::open_with_key(&scratch("pages"), [7u8; 32]).unwrap();
    let records: Vec<Value> = (1..=5)
        .map(|n| record(n, &format!("message {n} body")))
        .collect();
    let mut motus = Double::new(&["accepted", "executing", "completed"], records);
    let out = acquire(&mut motus, &mut store, &request(), quick(2)).unwrap();
    assert_eq!(
        (
            out.status.as_str(),
            out.records_total,
            out.stored,
            out.duplicates
        ),
        ("completed", 5, 5, 0)
    );
    assert!(out.delivered, "{out:?}");
    assert_eq!(store.list().unwrap().len(), 5);
    assert_eq!(
        motus.calls[0].1["acquisition"],
        request(),
        "the request goes as given, under `acquisition`"
    );
    let pages: Vec<u64> = motus
        .calls
        .iter()
        .filter(|(t, a)| t == "motus_operation" && a["records_limit"].as_u64() != Some(0))
        .map(|(_, a)| a["records_from"].as_u64().unwrap())
        .collect();
    assert_eq!(pages, [0, 2, 4], "pages of two");
    assert_eq!(
        motus.calls.last().unwrap(),
        &(
            "motus_cancel".to_owned(),
            json!({ "operation_id": "op-1", "delivered": true })
        )
    );
}

#[test]
fn a_record_the_store_refuses_keeps_motuss_copy() {
    let mut store = Store::open_with_key(&scratch("refused"), [7u8; 32]).unwrap();
    let mut bad = record(2, "two");
    bad["content"]["text"] = json!("tampered");
    let mut motus = Double::new(&["completed"], vec![record(1, "one"), bad]);
    let out = acquire(&mut motus, &mut store, &request(), quick(10)).unwrap();
    assert_eq!((out.stored, out.refused.len()), (1, 1), "{out:?}");
    assert!(!out.delivered);
    assert!(
        !motus.tools().contains(&"motus_cancel"),
        "Motus keeps the records until Sounding holds them all"
    );
    assert_eq!(store.rejections().unwrap().len(), 1);
}

#[test]
fn a_request_that_breaks_the_contract_is_never_sent() {
    let mut store = Store::open_with_key(&scratch("bad-request"), [7u8; 32]).unwrap();
    let mut motus = Double::new(&["completed"], vec![]);
    let bad = case("request", "invalid-action-that-changes-the-source.json");
    assert!(matches!(
        acquire(&mut motus, &mut store, &bad, quick(10)),
        Err(AcquireError::Request(_))
    ));
    assert!(motus.calls.is_empty());
}

#[test]
fn motuss_refusals_are_reported_with_their_code() {
    for code in [
        "requester_unnamed",
        "request_id_reused",
        "field_not_allowed",
    ] {
        let mut store = Store::open_with_key(&scratch("refusal"), [7u8; 32]).unwrap();
        let mut motus = Double::new(&["completed"], vec![]);
        motus.refuse = Some(code);
        match acquire(&mut motus, &mut store, &request(), quick(10)) {
            Err(AcquireError::Refused { tool, code: c }) => {
                assert_eq!((tool.as_str(), c.as_str()), ("motus_submit", code))
            }
            other => panic!("{code}: {other:?}"),
        }
    }
}

#[test]
fn a_failed_execution_is_reported_with_its_errors_and_stores_nothing() {
    // what Motus answers today, before its acquirer exists (A4)
    struct Failing;
    impl Tools for Failing {
        fn call(&mut self, _tool: &str, _a: Value) -> Result<Value, AcquireError> {
            let mut r = response("failed", 0);
            r["errors"] = json!([{ "code": "acquirer_not_built" }]);
            Ok(report(r))
        }
    }
    let mut store = Store::open_with_key(&scratch("failed"), [7u8; 32]).unwrap();
    let out = acquire(&mut Failing, &mut store, &request(), quick(10)).unwrap();
    assert_eq!(
        (out.status.as_str(), out.errors.clone()),
        ("failed", vec!["acquirer_not_built".to_owned()])
    );
    assert!(!out.delivered && store.list().unwrap().is_empty());
}

#[test]
fn an_execution_that_does_not_end_in_time_is_left_running_and_said_so() {
    let mut store = Store::open_with_key(&scratch("slow"), [7u8; 32]).unwrap();
    let mut motus = Double::new(&["executing"], vec![record(1, "one")]);
    let w = Waiting {
        poll: Duration::from_millis(5),
        at_most: Duration::from_millis(30),
        page: 10,
    };
    let out = acquire(&mut motus, &mut store, &request(), w).unwrap();
    assert_eq!(out.status, "executing");
    assert!(
        out.limitations
            .iter()
            .any(|l| l.contains("dejó de esperar")),
        "{out:?}"
    );
    assert!(!motus.tools().contains(&"motus_cancel"));
    assert!(store.list().unwrap().is_empty());
}

#[test]
fn records_already_held_count_as_delivered() {
    let mut store = Store::open_with_key(&scratch("again"), [7u8; 32]).unwrap();
    store.import(&record(1, "one").to_string(), None).unwrap();
    let mut motus = Double::new(&["completed"], vec![record(1, "one"), record(2, "two")]);
    let out = acquire(&mut motus, &mut store, &request(), quick(10)).unwrap();
    assert_eq!((out.stored, out.duplicates, out.delivered), (1, 1, true));
}

#[test]
fn a_requester_motus_has_not_admitted_becomes_an_action_for_the_person() {
    struct Unadmitted(&'static str, &'static str);
    impl Tools for Unadmitted {
        fn call(&mut self, _tool: &str, _a: Value) -> Result<Value, AcquireError> {
            let mut r = response("rejected", 0);
            r["execution_id"] = Value::Null;
            r["errors"] = json!([{ "code": self.0, "field": "/source", "message": self.1 }]);
            Ok(report(r))
        }
    }
    let mut store = Store::open_with_key(&scratch("unadmitted"), [7u8; 32]).unwrap();
    let msg = "sounding is not admitted to read gmail; the person admits it with: motus approvals approve 7 (approval_id 7)";
    let out = acquire(
        &mut Unadmitted("requester_not_admitted", msg),
        &mut store,
        &request(),
        quick(10),
    )
    .unwrap();
    assert_eq!(out.status, "rejected");
    let action = person_action(&out).expect("an action for the person");
    assert!(
        action.starts_with("Aprueba a Sounding en Motus") && action.contains("approve 7"),
        "{action}"
    );

    let out = acquire(
        &mut Unadmitted("source_not_configured", "no origin for jira"),
        &mut store,
        &request(),
        quick(10),
    )
    .unwrap();
    assert!(
        person_action(&out)
            .unwrap()
            .contains("[acquisition.origins]")
    );

    let out = acquire(
        &mut Unadmitted("acquirer_failed", "x"),
        &mut store,
        &request(),
        quick(10),
    )
    .unwrap();
    assert_eq!(
        person_action(&out),
        None,
        "nothing is asked of the person for Motus's own failure"
    );
}
