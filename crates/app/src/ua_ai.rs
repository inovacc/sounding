//! Understand Anything with AI (operator, 2026-10-28, B-11, *"Local, luego con IA"*): UA's own agents run on the
//! operator's platform over what Sounding extracted locally, for one repository at a time, only after the person allowed
//! that repository, and never for a client's repository (operator: AI phase never on client repositories).
//!
//! This slice is the domain view: UA's `domain-analyzer` agent, given the knowledge graph (its "Option B": declaration
//! names and kinds, file paths, relations between files; no source text), writes UA's domain graph (domains, flows,
//! steps), which the index keeps for that repository's HEAD.
//!
//! A repository is a client's when its folder or one of its remotes names a client: `bullla` by default, more in
//! `SOUNDING_CLIENT_NAMES` (comma-separated). The person's permission is kept beside the index, per repository id and
//! folder, and is revocable.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::knowledge::KnowledgeGraph;
use crate::lumi;

/// The permissions file, beside the index.
pub(crate) const PERMISSIONS_FILE: &str = "ua-ai-permissions.json";
/// The index document that keeps a repository's domain graph.
pub(crate) const DOMAIN_DOC: &str = "ua-domain-graph";
const CLIENT_NAMES: &[&str] = &["bullla"];
const CLIENT_NAMES_ENV: &str = "SOUNDING_CLIENT_NAMES";
/// UA's agent, as vendored.
const AGENT: &str = include_str!(
    "../../../ui/vendor/understand-anything/understand-anything-plugin/agents/domain-analyzer.md"
);
pub(crate) const MODEL: &str = crate::kb::MODEL;
const MAX_TOKENS: u32 = 16_000;
/// Most characters of graph sent; the files with the most declarations go first.
const MAX_CONTEXT: usize = 60_000;
const MAX_DECLARATIONS_PER_FILE: usize = 20;

/// One repository the person allowed.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct Permission {
    pub(crate) repo_id: i64,
    pub(crate) root: String,
    /// Seconds since the Unix epoch.
    pub(crate) granted_at: i64,
}

fn client_names() -> Vec<String> {
    let mut names: Vec<String> = CLIENT_NAMES.iter().map(|n| (*n).to_owned()).collect();
    if let Ok(more) = std::env::var(CLIENT_NAMES_ENV) {
        names.extend(
            more.split(',')
                .map(|n| n.trim().to_lowercase())
                .filter(|n| !n.is_empty()),
        );
    }
    names
}

/// The client a repository belongs to, when its folder or a remote names one.
pub(crate) fn client_of(root: &str, remotes: &[String]) -> Option<String> {
    let haystacks: Vec<String> = std::iter::once(root.to_lowercase())
        .chain(remotes.iter().map(|r| r.to_lowercase()))
        .collect();
    client_names()
        .into_iter()
        .find(|name| haystacks.iter().any(|h| h.contains(name.as_str())))
}

pub(crate) fn permissions(dir: &Path) -> Vec<Permission> {
    std::fs::read(dir.join(PERMISSIONS_FILE))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

/// Whether the person allowed this repository (the same id and folder).
pub(crate) fn allowed(dir: &Path, repo_id: i64, root: &str) -> bool {
    permissions(dir)
        .iter()
        .any(|p| p.repo_id == repo_id && p.root == root)
}

/// Records or removes the person's permission for a repository.
///
/// # Errors
/// The file cannot be written.
pub(crate) fn set(dir: &Path, repo_id: i64, root: &str, allow: bool) -> Result<(), String> {
    let mut all: Vec<Permission> = permissions(dir)
        .into_iter()
        .filter(|p| p.repo_id != repo_id)
        .collect();
    if allow {
        all.push(Permission {
            repo_id,
            root: root.to_owned(),
            granted_at: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs() as i64),
        });
    }
    let json = serde_json::to_vec_pretty(&all).map_err(|e| e.to_string())?;
    std::fs::write(dir.join(PERMISSIONS_FILE), json)
        .map_err(|_| "No se pudo guardar el permiso.".to_owned())
}

/// The graph as the agent's "Option B" context: per file, its declarations; then the file-to-file relations.
pub(crate) fn context(graph: &KnowledgeGraph) -> String {
    let mut by_file: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    let mut file_of = BTreeMap::new();
    for node in &graph.nodes {
        file_of.insert(node.id.as_str(), node.path.as_str());
        let entry = by_file.entry(node.path.as_str()).or_default();
        if node.kind != "file" {
            entry.push(format!("{} {}", node.kind, node.label));
        }
    }
    let mut relations: BTreeMap<(&str, &str), usize> = BTreeMap::new();
    for edge in graph.edges.iter().filter(|e| e.kind != "contains") {
        if let (Some(a), Some(b)) = (
            file_of.get(edge.source.as_str()),
            file_of.get(edge.target.as_str()),
        ) && a != b
        {
            *relations.entry((a, b)).or_default() += 1;
        }
    }
    let mut files: Vec<(&str, Vec<String>)> = by_file.into_iter().collect();
    files.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then(a.0.cmp(b.0)));
    let mut out = format!(
        "Project: {}\nCommit: {}\nFiles: {}\n\n## Files and their declarations\n",
        graph.repository_name,
        graph.head,
        files.len()
    );
    for (path, declarations) in &files {
        let mut line = format!("- {path}");
        if !declarations.is_empty() {
            let shown: Vec<&str> = declarations
                .iter()
                .take(MAX_DECLARATIONS_PER_FILE)
                .map(String::as_str)
                .collect();
            line.push_str(&format!(": {}", shown.join("; ")));
            if declarations.len() > shown.len() {
                line.push_str(&format!("; … {} more", declarations.len() - shown.len()));
            }
        }
        if out.len() + line.len() + 1 > MAX_CONTEXT / 2 {
            out.push_str("- … (more files not listed)\n");
            break;
        }
        out.push_str(&line);
        out.push('\n');
    }
    out.push_str("\n## Relations between files (calls, references, extends; count)\n");
    let mut rel: Vec<_> = relations.into_iter().collect();
    rel.sort_by_key(|r| std::cmp::Reverse(r.1));
    for ((a, b), n) in rel {
        let line = format!("- {a} -> {b} ({n})\n");
        if out.len() + line.len() > MAX_CONTEXT {
            out.push_str("- … (more relations not listed)\n");
            break;
        }
        out.push_str(&line);
    }
    out
}

/// The first JSON object in `text` (the model may wrap it in a fence or a sentence).
fn json_object(text: &str) -> Option<Value> {
    let start = text.find('{')?;
    let end = text.rfind('}')?;
    serde_json::from_str(text.get(start..=end)?)
        .ok()
        .filter(Value::is_object)
}

/// The compact answer Sounding asks for instead of the agent's Output Schema (deviation: the platform cuts an answer
/// of a few thousand tokens, and the full schema repeats every id in its edges); [`expand`] turns it into that schema.
const COMPACT: &str = r#"{"description": "<business purpose, one sentence>",
 "domains": [{"id": "<kebab>", "name": "<name>", "summary": "<one sentence>", "entities": ["<at most 3>"],
   "rules": ["<at most 3 business rules>"],
   "flows": [{"id": "<kebab>", "name": "<name>", "summary": "<one sentence>", "entry": "<trigger>",
     "entryType": "http|cli|event|cron|manual",
     "steps": [{"id": "<kebab>", "name": "<name>", "summary": "<one sentence>", "file": "<relative path or empty>"}]}]}],
 "links": [{"from": "<domain id>", "to": "<domain id>", "description": "<how they interact>"}]}"#;

fn str_of(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap_or("").trim().to_owned()
}

fn list_of(v: &Value, key: &str) -> Vec<Value> {
    v[key].as_array().cloned().unwrap_or_default()
}

fn complexity(children: usize) -> &'static str {
    match children {
        0..=2 => "simple",
        3..=5 => "moderate",
        _ => "complex",
    }
}

/// `secs` since the Unix epoch as RFC 3339 UTC.
fn rfc3339(secs: i64) -> String {
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Howard Hinnant's civil-from-days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3_600,
        rem % 3_600 / 60,
        rem % 60
    )
}

/// UA's domain graph (its Output Schema) from the compact answer: ids prefixed, `contains_flow`, `flow_step` (weights
/// rising with the step's order) and `cross_domain` edges, a step's file kept only when the graph has it.
fn expand(compact: &Value, graph: &KnowledgeGraph) -> Value {
    let files: std::collections::HashSet<&str> = graph
        .nodes
        .iter()
        .filter(|n| n.kind == "file")
        .map(|n| n.path.as_str())
        .collect();
    let mut languages: Vec<String> = graph
        .nodes
        .iter()
        .filter_map(|n| n.language.clone())
        .collect();
    languages.sort();
    languages.dedup();
    let links = list_of(compact, "links");
    let mut nodes = Vec::new();
    let mut edges = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for domain in list_of(compact, "domains") {
        let id = format!("domain:{}", str_of(&domain, "id"));
        if !seen.insert(id.clone()) {
            continue;
        }
        let flows = list_of(&domain, "flows");
        let interactions: Vec<String> = links
            .iter()
            .filter(|l| str_of(l, "from") == str_of(&domain, "id"))
            .map(|l| str_of(l, "description"))
            .collect();
        nodes.push(serde_json::json!({
            "id": id, "type": "domain", "name": str_of(&domain, "name"), "summary": str_of(&domain, "summary"),
            "tags": ["dominio"], "complexity": complexity(flows.len()),
            "domainMeta": {
                "entities": list_of(&domain, "entities"), "businessRules": list_of(&domain, "rules"),
                "crossDomainInteractions": interactions,
            },
        }));
        for flow in flows {
            let flow_key = str_of(&flow, "id");
            let flow_id = format!("flow:{flow_key}");
            if !seen.insert(flow_id.clone()) {
                continue;
            }
            let steps = list_of(&flow, "steps");
            let entry_type = match str_of(&flow, "entryType").as_str() {
                t @ ("http" | "cli" | "event" | "cron" | "manual") => t.to_owned(),
                _ => "manual".to_owned(),
            };
            nodes.push(serde_json::json!({
                "id": flow_id, "type": "flow", "name": str_of(&flow, "name"), "summary": str_of(&flow, "summary"),
                "tags": ["flujo"], "complexity": complexity(steps.len()),
                "domainMeta": { "entryPoint": str_of(&flow, "entry"), "entryType": entry_type },
            }));
            edges.push(serde_json::json!({
                "source": id, "target": flow_id, "type": "contains_flow", "direction": "forward", "weight": 1.0,
            }));
            let n = steps.len().max(1) as f64;
            for (i, step) in steps.iter().enumerate() {
                let step_id = format!("step:{flow_key}:{}", str_of(step, "id"));
                if !seen.insert(step_id.clone()) {
                    continue;
                }
                let mut node = serde_json::json!({
                    "id": step_id, "type": "step", "name": str_of(step, "name"), "summary": str_of(step, "summary"),
                    "tags": ["paso"], "complexity": "simple",
                });
                let file = str_of(step, "file");
                if files.contains(file.as_str()) {
                    node["filePath"] = Value::from(file);
                }
                nodes.push(node);
                let weight = (((i + 1) as f64 / n) * 10.0).round().clamp(1.0, 10.0) / 10.0;
                edges.push(serde_json::json!({
                    "source": flow_id, "target": step_id, "type": "flow_step", "direction": "forward", "weight": weight,
                }));
            }
        }
    }
    for link in &links {
        let (from, to) = (
            format!("domain:{}", str_of(link, "from")),
            format!("domain:{}", str_of(link, "to")),
        );
        if from != to && seen.contains(&from) && seen.contains(&to) {
            edges.push(serde_json::json!({
                "source": from, "target": to, "type": "cross_domain", "direction": "forward",
                "description": str_of(link, "description"), "weight": 0.6,
            }));
        }
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    serde_json::json!({
        "version": "1.0.0",
        "project": {
            "name": graph.repository_name, "languages": languages, "frameworks": [],
            "description": str_of(compact, "description"), "analyzedAt": rfc3339(now),
            "gitCommitHash": graph.head,
        },
        "nodes": nodes, "edges": edges, "layers": [], "tour": [],
    })
}

/// Asks UA's `domain-analyzer` for the domain graph of `graph`; the graph as UA reads it, as JSON text.
///
/// # Errors
/// The platform refused or did not answer, or answered something that is not a domain graph.
pub(crate) fn domain_graph(graph: &KnowledgeGraph) -> Result<String, String> {
    let system = format!(
        "{AGENT}\n\n## How you run here\n\nYou run inside Sounding, not as a file-writing agent: the dispatching \
         skill chose Option B, and the knowledge graph arrives as the user's message (declaration names and kinds, \
         file paths, relations between files; no source text). Ignore \"Output Schema\" and \"Writing Results\": \
         answer with ONLY this compact JSON object, nothing before or after it, no code fence; Sounding expands it \
         into the Output Schema, so the Rules and Critical Constraints still apply to what you choose:\n\n{COMPACT}\n\n\
         Write names, summaries and descriptions in Spanish; ids in kebab-case English. One sentence per summary; the \
         smaller end of the scale for a small project."
    );
    let material = context(graph);
    let messages = [
        lumi::Message {
            role: "system",
            content: &system,
        },
        lumi::Message {
            role: "user",
            content: &material,
        },
    ];
    let answer = lumi::complete(
        &messages,
        MODEL,
        MAX_TOKENS,
        &["file_paths", "code_symbols", "code_relations"],
    )?;
    if answer.cut_short {
        return Err(
            "La respuesta de la plataforma llegó cortada; el grafo de dominio no está completo."
                .to_owned(),
        );
    }
    let compact = json_object(&answer.text)
        .ok_or("La plataforma no devolvió un grafo de dominio legible.")?;
    let domain = expand(&compact, graph);
    if domain["nodes"].as_array().is_none_or(Vec::is_empty) {
        return Err("La plataforma devolvió un grafo de dominio sin dominios.".to_owned());
    }
    Ok(domain.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_client_is_named_by_its_folder_or_a_remote() {
        assert_eq!(
            client_of(r"E:\Work\Bullla\api", &[]).as_deref(),
            Some("bullla")
        );
        assert_eq!(
            client_of(
                r"E:\Github\api",
                &["git@github.com:bullla-org/api.git".to_owned()]
            )
            .as_deref(),
            Some("bullla")
        );
        assert_eq!(
            client_of(
                r"E:\Github\cron",
                &["https://github.com/robfig/cron".to_owned()]
            ),
            None
        );
    }

    #[test]
    fn a_permission_is_per_repository_and_folder_and_revocable() {
        let dir = std::env::temp_dir().join(format!("sounding-ua-ai-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        let _ = std::fs::remove_file(dir.join(PERMISSIONS_FILE));
        assert!(!allowed(&dir, 7, "E:/a"));
        set(&dir, 7, "E:/a", true).expect("allow");
        assert!(allowed(&dir, 7, "E:/a"));
        assert!(
            !allowed(&dir, 7, "E:/b"),
            "another folder under a reused id"
        );
        set(&dir, 7, "E:/a", false).expect("revoke");
        assert!(!allowed(&dir, 7, "E:/a"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_compact_answer_expands_into_ua_domain_schema() {
        let graph = KnowledgeGraph {
            repo_id: 1,
            repository_name: "cron".to_owned(),
            head: "abc".to_owned(),
            truncated: false,
            skipped_files: 0,
            parser: String::new(),
            nodes: vec![crate::knowledge::GraphNode {
                id: "f1".to_owned(),
                label: "cron.go".to_owned(),
                kind: "file".to_owned(),
                path: "cron.go".to_owned(),
                line: 0,
                content: None,
                language: Some("go".to_owned()),
            }],
            edges: Vec::new(),
        };
        let compact = serde_json::json!({
            "description": "Programa tareas.",
            "domains": [
                { "id": "scheduling", "name": "Programación", "summary": "s", "entities": ["Entry"], "rules": [],
                  "flows": [{ "id": "run", "name": "Ejecutar", "summary": "s", "entry": "Start()", "entryType": "api",
                    "steps": [
                      { "id": "parse", "name": "Analizar", "summary": "s", "file": "cron.go" },
                      { "id": "wait", "name": "Esperar", "summary": "s", "file": "missing.go" }
                    ] }] },
                { "id": "parsing", "name": "Expresiones", "summary": "s", "flows": [] }
            ],
            "links": [{ "from": "scheduling", "to": "parsing", "description": "usa" },
                      { "from": "scheduling", "to": "scheduling", "description": "self" }]
        });
        let d = expand(&compact, &graph);
        let ids: Vec<&str> = d["nodes"]
            .as_array()
            .expect("array")
            .iter()
            .map(|n| n["id"].as_str().expect("id"))
            .collect();
        assert_eq!(
            ids,
            [
                "domain:scheduling",
                "flow:run",
                "step:run:parse",
                "step:run:wait",
                "domain:parsing"
            ]
        );
        assert_eq!(
            d["nodes"][1]["domainMeta"]["entryType"], "manual",
            "an unknown entry type"
        );
        assert_eq!(d["nodes"][2]["filePath"], "cron.go");
        assert!(
            d["nodes"][3].get("filePath").is_none(),
            "a file the graph does not have"
        );
        let weights: Vec<f64> = d["edges"]
            .as_array()
            .expect("array")
            .iter()
            .filter(|e| e["type"] == "flow_step")
            .map(|e| e["weight"].as_f64().expect("weight"))
            .collect();
        assert_eq!(weights, [0.5, 1.0]);
        let cross: Vec<&Value> = d["edges"]
            .as_array()
            .expect("array")
            .iter()
            .filter(|e| e["type"] == "cross_domain")
            .collect();
        assert_eq!(cross.len(), 1, "no self-referencing edge");
        assert_eq!(d["project"]["languages"][0], "go");
        assert_eq!(rfc3339(1_793_232_168), "2026-10-29T00:02:48Z");
    }

    #[test]
    fn the_json_object_is_found_inside_a_fence() {
        let v = json_object("Aquí está:\n```json\n{\"nodes\": [1], \"edges\": []}\n```")
            .expect("object");
        assert_eq!(v["nodes"][0], 1);
        assert!(json_object("sin objeto").is_none());
    }
}
