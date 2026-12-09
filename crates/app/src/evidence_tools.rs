//! Lumi's two evidence tools: `request_evidence` (ask Motus to read Gmail, Google Chat or Jira and keep what it
//! returns) and `check_coherence` (what was said, checked against Jira and the indexed repositories). The store is
//! the one the command line uses, beside the index (`<index folder>\evidence`). Nothing is written to Gmail, Chat
//! or Jira: Motus is allowed only to navigate, search, open, read and scroll.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};

use crate::lumi::RepositoryChoice;

const SOURCES: [&str; 3] = ["gmail", "google_chat", "jira"];
/// The most issues one answer carries, so a large store does not fill Lumi's context.
const MAX_ISSUES: usize = 100;

fn store(index_path: &str) -> Result<evidence::Store, String> {
    let dir = Path::new(index_path)
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("evidence");
    evidence::Store::open(&dir).map_err(|e| format!("almacén de evidencias {}: {e}", dir.display()))
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .take(20)
        .collect()
}

/// `request_evidence`: builds the `acquisition/1` request, runs it through Motus (`SOUNDING_MOTUS`, else `motus` on
/// the PATH; `MOTUS_HOME` is inherited) and links the Jira keys the new records name.
pub(crate) fn request_evidence(index_path: &str, args: &Value) -> Value {
    let source = args["source"].as_str().unwrap_or_default();
    if !SOURCES.contains(&source) {
        return json!({ "error": format!("fuente «{source}» no admitida; las que hay: {}", SOURCES.join(", ")) });
    }
    let objective = args["objective"]
        .as_str()
        .unwrap_or("Evidencia pedida por Lumi");
    let instruction = args["instruction"].as_str().unwrap_or(objective);
    let days = args["days"]
        .as_u64()
        .and_then(|d| u32::try_from(d).ok())
        .unwrap_or(7);
    let request = match evidence::coherence::request(
        source,
        objective,
        instruction,
        &strings(&args["participants"]),
        &strings(&args["keywords"]),
        &strings(&args["projects"]),
        days,
        evidence::now(),
    ) {
        Ok(r) => r,
        Err(e) => return json!({ "error": e.to_string() }),
    };
    let mut store = match store(index_path) {
        Ok(s) => s,
        Err(e) => return json!({ "error": e }),
    };
    let program =
        std::env::var_os("SOUNDING_MOTUS").map_or_else(|| PathBuf::from("motus"), PathBuf::from);
    let mut motus =
        match evidence::acquire::StdioMotus::start(&program, None, Duration::from_secs(30)) {
            Ok(m) => m,
            Err(e) => return json!({ "error": format!("Motus no arrancó: {e}") }),
        };
    let waiting = evidence::acquire::Waiting {
        at_most: Duration::from_secs(16 * 60),
        ..evidence::acquire::Waiting::default()
    };
    let outcome = match evidence::acquire::acquire(&mut motus, &mut store, &request, waiting) {
        Ok(o) => o,
        Err(e) => return json!({ "error": e.to_string(), "request_id": request["request_id"] }),
    };
    let linked = evidence::coherence::link_mentions(&mut store);
    json!({
        "request_id": request["request_id"],
        "source": source,
        "status": outcome.status,
        "records_total": outcome.records_total,
        "stored": outcome.stored,
        "duplicates": outcome.duplicates,
        "refused": outcome.refused,
        "motus_errors": outcome.errors,
        "limitations": outcome.limitations,
        "motus_messages": outcome.messages,
        "person_action": evidence::acquire::person_action(&outcome),
        "jira_links": linked.map(|m| m.relations).unwrap_or(0),
    })
}

/// `check_coherence`: links the Jira keys of every record, looks for each key in the indexed repositories, and says
/// per issue whether what was said is in Jira and in the code.
pub(crate) fn check_coherence(index_path: &str, repositories: &[RepositoryChoice]) -> Value {
    let mut store = match store(index_path) {
        Ok(s) => s,
        Err(e) => return json!({ "error": e }),
    };
    let result = (|| -> Result<Value, evidence::EvidenceError> {
        let mentions = evidence::coherence::link_mentions(&mut store)?;
        let repos: Vec<(String, PathBuf)> = repositories
            .iter()
            .map(|r| (r.name.clone(), PathBuf::from(&r.root)))
            .collect();
        let (hits, unreadable) = evidence::coherence::link_code(&mut store, &repos)?;
        let checks = evidence::coherence::check(&store)?;
        let gaps = evidence::gaps::analyze(&store)?;
        let total = checks.len();
        let issues: Vec<Value> = checks
            .into_iter()
            .take(MAX_ISSUES)
            .map(|c| {
                json!({
                    "issue": c.key,
                    "verdict": c.verdict(),
                    "said_in": c.said_in.iter().map(|(id, s)| json!({ "evidence_id": id, "source": s })).collect::<Vec<_>>(),
                    "jira_records": c.jira,
                    "code": c.code,
                    "contradicted_by": c.contradicted_by,
                })
            })
            .collect();
        Ok(json!({
            "records_read": mentions.records_read,
            "repositories_searched": repos.len(),
            "code_hits": hits.len(),
            "repositories_unreadable": unreadable,
            "issues_total": total,
            "issues": issues,
            "truncated": total > MAX_ISSUES,
            "proposed_subtasks": gaps.proposals.iter().take(30).map(|p| json!({
                "kind": p.kind,
                "parent": p.parent.as_ref().map(|n| n.key.clone()),
                "objective": p.objective,
                "rationale": p.rationale,
                "evidence": p.evidence,
                "questions": p.questions,
            })).collect::<Vec<_>>(),
            "note": "Las subtareas son propuestas: no se crea ni se cambia nada en Jira.",
        }))
    })();
    result.unwrap_or_else(|e| json!({ "error": e.to_string() }))
}
