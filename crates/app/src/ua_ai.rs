//! Understand Anything with AI (operator, 2026-10-28, B-11, *"Local, luego con IA"*): UA's own agents run on the
//! operator's platform over what Sounding extracted locally, for one repository at a time, only after the person allowed
//! that repository, and never for a client's repository (operator: AI phase never on client repositories).
//!
//! Three agents run so far, each over the knowledge graph only (declaration names and kinds, file paths, relations
//! between files; no source text), each answer kept in the index for that repository's HEAD: `domain-analyzer` writes
//! UA's domain graph (domains, flows, steps; its "Option B"), `architecture-analyzer` writes UA's layers and
//! `tour-builder` its guided tour, both with their Phase 1 script computed here.
//!
//! A repository is a client's when its folder or one of its remotes names a client: the names the person keeps in
//! their index ([`index::SETTING_CLIENT_NAMES`]), and more in `SOUNDING_CLIENT_NAMES` (both comma-separated). No
//! client's name is written in the product (operator, 2026-11-14). The person's permission is kept beside the index, per repository id and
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
    /// The person also allowed the files' source text to leave, for the node summaries (`file-analyzer`).
    #[serde(default)]
    pub(crate) source: bool,
}

/// The client names: `kept` (the index's [`index::SETTING_CLIENT_NAMES`]) and `SOUNDING_CLIENT_NAMES`.
fn client_names(kept: Option<&str>) -> Vec<String> {
    let more = std::env::var(CLIENT_NAMES_ENV).unwrap_or_default();
    kept.unwrap_or_default()
        .split(',')
        .chain(more.split(','))
        .map(|n| n.trim().to_lowercase())
        .filter(|n| !n.is_empty())
        .collect()
}

/// The client a repository belongs to, when its folder or a remote names one of the names `kept` in the index (or
/// in `SOUNDING_CLIENT_NAMES`).
pub(crate) fn client_of(root: &str, remotes: &[String], kept: Option<&str>) -> Option<String> {
    let haystacks: Vec<String> = std::iter::once(root.to_lowercase())
        .chain(remotes.iter().map(|r| r.to_lowercase()))
        .collect();
    client_names(kept)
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

/// Whether the person also allowed this repository's source text to leave (the same id and folder).
pub(crate) fn source_allowed(dir: &Path, repo_id: i64, root: &str) -> bool {
    permissions(dir)
        .iter()
        .any(|p| p.repo_id == repo_id && p.root == root && p.source)
}

/// Records or removes the person's permission for a repository; removing it removes the source text's too.
///
/// # Errors
/// The file cannot be written.
pub(crate) fn set(dir: &Path, repo_id: i64, root: &str, allow: bool) -> Result<(), String> {
    let (mut kept, mut all): (Vec<Permission>, Vec<Permission>) = permissions(dir)
        .into_iter()
        .partition(|p| p.repo_id == repo_id && p.root == root);
    all.retain(|p| p.repo_id != repo_id);
    if allow {
        all.push(
            kept.pop().unwrap_or(Permission {
                repo_id,
                root: root.to_owned(),
                granted_at: std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_secs() as i64),
                source: false,
            }),
        );
    }
    write(dir, &all)
}

/// Records or removes the person's permission for the source text, on a repository already allowed.
///
/// # Errors
/// The repository is not allowed, or the file cannot be written.
pub(crate) fn set_source(dir: &Path, repo_id: i64, root: &str, allow: bool) -> Result<(), String> {
    let mut all = permissions(dir);
    let Some(p) = all
        .iter_mut()
        .find(|p| p.repo_id == repo_id && p.root == root)
    else {
        return Err("Primero permite Understand Anything con IA para este repositorio.".to_owned());
    };
    p.source = allow;
    write(dir, &all)
}

fn write(dir: &Path, all: &[Permission]) -> Result<(), String> {
    let json = serde_json::to_vec_pretty(all).map_err(|e| e.to_string())?;
    std::fs::write(dir.join(PERMISSIONS_FILE), json)
        .map_err(|_| "No se pudo guardar el permiso.".to_owned())
}

/// Per file path, its declarations as "kind name".
fn declarations(graph: &KnowledgeGraph) -> BTreeMap<&str, Vec<String>> {
    let mut by_file: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for node in &graph.nodes {
        let entry = by_file.entry(node.path.as_str()).or_default();
        if node.kind != "file" {
            entry.push(format!("{} {}", node.kind, node.label));
        }
    }
    by_file
}

/// How many calls, references and extensions go from a symbol of one file to a symbol of another, per pair of paths.
fn file_relations(graph: &KnowledgeGraph) -> BTreeMap<(&str, &str), usize> {
    let file_of: BTreeMap<&str, &str> = graph
        .nodes
        .iter()
        .map(|n| (n.id.as_str(), n.path.as_str()))
        .collect();
    let mut relations: BTreeMap<(&str, &str), usize> = BTreeMap::new();
    for edge in graph.edges.iter().filter(|e| e.kind != "contains") {
        if let (Some(a), Some(b)) = (
            file_of.get(edge.source.as_str()),
            file_of.get(edge.target.as_str()),
        ) && a != b
        {
            *relations.entry((*a, *b)).or_default() += 1;
        }
    }
    relations
}

/// The graph as the agent's "Option B" context: per file, its declarations; then the file-to-file relations.
pub(crate) fn context(graph: &KnowledgeGraph) -> String {
    let relations = file_relations(graph);
    let mut files: Vec<(&str, Vec<String>)> = declarations(graph).into_iter().collect();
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
pub(crate) fn rfc3339(secs: i64) -> String {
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

/// The index document that keeps a repository's layers (UA's `layers`, file node ids).
pub(crate) const LAYERS_DOC: &str = "ua-layers";
const ARCHITECTURE_AGENT: &str = include_str!(
    "../../../ui/vendor/understand-anything/understand-anything-plugin/agents/architecture-analyzer.md"
);
/// Up to this many files the agent also sees every file with its declarations; above it, the groups only.
const LIST_EVERY_FILE_UP_TO: usize = 200;
const ROOT_GROUP: &str = "(root)";
const TEST_GROUP: &str = "(tests)";

/// What the agent's Phase 1 script computes (its "Directory Grouping"): the first directory under the common prefix of
/// every file; a project with every file in one directory is grouped into tests and the rest.
fn directory_groups<'a>(paths: &[&'a str]) -> (String, BTreeMap<&'a str, String>) {
    let dirs: Vec<Vec<&str>> = paths
        .iter()
        .map(|p| {
            let mut s: Vec<&str> = p.split('/').collect();
            s.pop();
            s
        })
        .collect();
    let mut prefix = dirs.first().cloned().unwrap_or_default();
    for d in &dirs {
        let same = prefix.iter().zip(d).take_while(|(a, b)| a == b).count();
        prefix.truncate(same);
    }
    let flat = dirs.iter().all(|d| d.len() == prefix.len());
    let groups = paths
        .iter()
        .zip(&dirs)
        .map(|(path, d)| {
            let name = path.rsplit('/').next().unwrap_or(path).to_lowercase();
            let group = if flat {
                let test = name.contains("_test.")
                    || name.contains(".test.")
                    || name.contains(".spec.")
                    || name.starts_with("test_");
                if test { TEST_GROUP } else { ROOT_GROUP }.to_owned()
            } else {
                d.get(prefix.len())
                    .map_or(ROOT_GROUP.to_owned(), |s| (*s).to_owned())
            };
            (*path, group)
        })
        .collect();
    let prefix = if prefix.is_empty() {
        String::new()
    } else {
        format!("{}/", prefix.join("/"))
    };
    (prefix, groups)
}

/// The architecture analyzer's input as text: the directory groups with their references (between groups and inside
/// each), the most referenced files and, for a small project, every file with its declarations. No source text.
pub(crate) fn layers_context(graph: &KnowledgeGraph) -> String {
    let files: Vec<&str> = graph
        .nodes
        .iter()
        .filter(|n| n.kind == "file")
        .map(|n| n.path.as_str())
        .collect();
    let (prefix, group_of) = directory_groups(&files);
    let relations = file_relations(graph);
    let mut members: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (path, group) in &group_of {
        members.entry(group.as_str()).or_default().push(path);
    }
    let mut between: BTreeMap<(&str, &str), usize> = BTreeMap::new();
    let mut internal: BTreeMap<&str, usize> = BTreeMap::new();
    let mut touching: BTreeMap<&str, usize> = BTreeMap::new();
    let mut fan_in: BTreeMap<&str, usize> = BTreeMap::new();
    let mut fan_out: BTreeMap<&str, usize> = BTreeMap::new();
    for ((a, b), n) in &relations {
        let (Some(ga), Some(gb)) = (group_of.get(a), group_of.get(b)) else {
            continue;
        };
        *fan_out.entry(a).or_default() += n;
        *fan_in.entry(b).or_default() += n;
        *touching.entry(ga.as_str()).or_default() += n;
        if ga == gb {
            *internal.entry(ga.as_str()).or_default() += n;
        } else {
            *touching.entry(gb.as_str()).or_default() += n;
            *between.entry((ga.as_str(), gb.as_str())).or_default() += n;
        }
    }
    let mut out = format!(
        "Project: {}\nCommit: {}\nFile nodes: {}\nCommon path prefix: {}\n\n## Directory groups\n",
        graph.repository_name,
        graph.head,
        files.len(),
        if prefix.is_empty() { "(none)" } else { &prefix }
    );
    for (group, paths) in &members {
        let inside = internal.get(group).copied().unwrap_or(0);
        let total = touching.get(group).copied().unwrap_or(0);
        let density = if total == 0 {
            0.0
        } else {
            inside as f64 / total as f64
        };
        let sample: Vec<&str> = paths.iter().take(12).copied().collect();
        out.push_str(&format!(
            "- {group}: {} files; references inside {inside}, touching it {total} (density {density:.2}); e.g. {}{}\n",
            paths.len(),
            sample.join(", "),
            if paths.len() > sample.len() { ", …" } else { "" }
        ));
    }
    out.push_str(
        "\n## References between groups (from -> to: count; the first depends on the second)\n",
    );
    let mut between: Vec<_> = between.into_iter().collect();
    between.sort_by_key(|r| std::cmp::Reverse(r.1));
    for ((a, b), n) in between.iter().take(150) {
        out.push_str(&format!("- {a} -> {b}: {n}\n"));
    }
    for (title, counts) in [
        ("most referenced (fan-in)", &fan_in),
        ("referencing the most (fan-out)", &fan_out),
    ] {
        out.push_str(&format!("\n## Files {title}\n"));
        let mut top: Vec<_> = counts.iter().collect();
        top.sort_by_key(|r| std::cmp::Reverse(*r.1));
        for (path, n) in top.into_iter().take(10) {
            out.push_str(&format!("- {path}: {n}\n"));
        }
    }
    if files.len() <= LIST_EVERY_FILE_UP_TO {
        out.push_str("\n## Every file, its group and its declarations\n");
        let decls = declarations(graph);
        for path in &files {
            let d = decls.get(path).map(|d| {
                d.iter()
                    .take(MAX_DECLARATIONS_PER_FILE)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join("; ")
            });
            out.push_str(&format!(
                "- {path} [{}]: {}\n",
                group_of[path],
                d.unwrap_or_default()
            ));
        }
    }
    out
}

/// The compact answer asked of the architecture analyzer instead of its Output Format (deviation, as for the domain
/// view: a layer names the groups it takes whole and the files it takes one by one; [`expand_layers`] lists the files).
const LAYERS_COMPACT: &str = r#"[{"id": "layer:<kebab>", "name": "<name>", "description": "<one sentence>",
  "groups": ["<directory group taken whole>"], "files": ["<relative path of a file taken alone>"]}]"#;

/// UA's layers (`id`, `name`, `description`, `nodeIds` of file nodes) from the compact answer: a file named in a layer's
/// `files` belongs there, any other file goes with its group, and what no layer took goes to one more layer saying so.
fn expand_layers(compact: &Value, graph: &KnowledgeGraph) -> Value {
    let files: Vec<(&str, &str)> = graph
        .nodes
        .iter()
        .filter(|n| n.kind == "file")
        .map(|n| (n.id.as_str(), n.path.as_str()))
        .collect();
    let paths: Vec<&str> = files.iter().map(|f| f.1).collect();
    let (_, group_of) = directory_groups(&paths);
    let answer = compact.as_array().cloned().unwrap_or_default();
    let mut by_file: BTreeMap<&str, usize> = BTreeMap::new();
    let mut by_group: BTreeMap<String, usize> = BTreeMap::new();
    for (i, layer) in answer.iter().enumerate() {
        for g in list_of(layer, "groups") {
            if let Some(g) = g.as_str() {
                by_group.entry(g.to_owned()).or_insert(i);
            }
        }
        for f in list_of(layer, "files") {
            if let Some(f) = f
                .as_str()
                .and_then(|f| paths.iter().find(|p| **p == f.trim_start_matches("./")))
            {
                by_file.entry(f).or_insert(i);
            }
        }
    }
    let mut members: Vec<Vec<&str>> = vec![Vec::new(); answer.len() + 1];
    for (id, path) in &files {
        let at = by_file
            .get(path)
            .or_else(|| group_of.get(path).and_then(|g| by_group.get(g)))
            .copied()
            .unwrap_or(answer.len());
        members[at].push(id);
    }
    let mut seen = std::collections::HashSet::new();
    let mut layers = Vec::new();
    for (i, ids) in members.into_iter().enumerate() {
        if ids.is_empty() {
            continue;
        }
        let (id, name, description) = match answer.get(i) {
            Some(l) => (str_of(l, "id"), str_of(l, "name"), str_of(l, "description")),
            None => (
                "layer:unassigned".to_owned(),
                "Sin capa".to_owned(),
                "Archivos que el análisis no asignó a ninguna capa.".to_owned(),
            ),
        };
        let id = if id.starts_with("layer:") && seen.insert(id.clone()) {
            id
        } else {
            format!("layer:{i}")
        };
        layers.push(serde_json::json!({ "id": id, "name": name, "description": description, "nodeIds": ids }));
    }
    Value::Array(layers)
}

/// The first JSON array in `text`.
fn json_array(text: &str) -> Option<Value> {
    let start = text.find('[')?;
    let end = text.rfind(']')?;
    serde_json::from_str(text.get(start..=end)?)
        .ok()
        .filter(Value::is_array)
}

/// Asks UA's `architecture-analyzer` for the repository's layers; UA's `layers` as JSON text.
///
/// # Errors
/// The platform refused or did not answer, or answered something that is not a list of layers.
pub(crate) fn layers(graph: &KnowledgeGraph) -> Result<String, String> {
    let system = format!(
        "{ARCHITECTURE_AGENT}\n\n## How you run here\n\nYou run inside Sounding, not as a file-writing agent: Sounding \
         already ran Phase 1 and its results arrive as the user's message (directory groups, references between and \
         inside them, the most referenced files and, for a small project, every file with its declarations; no source \
         text). Skip Phase 1, do Phase 2, and ignore the Output Format: answer with ONLY this compact JSON array, \
         nothing before or after it, no code fence; Sounding expands it into the Output Format, so every file still \
         ends in exactly one layer:\n\n{LAYERS_COMPACT}\n\nWrite names and descriptions in Spanish; ids in kebab-case \
         English. Take a group whole whenever its files share a purpose; name single files only to split a group."
    );
    let material = layers_context(graph);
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
            "La respuesta de la plataforma llegó cortada; las capas no están completas.".to_owned(),
        );
    }
    let compact =
        json_array(&answer.text).ok_or("La plataforma no devolvió una lista de capas legible.")?;
    let layers = expand_layers(&compact, graph);
    if layers
        .as_array()
        .is_none_or(|l| l.iter().all(|l| l["id"] == "layer:unassigned"))
    {
        return Err("La plataforma no asignó ningún archivo a una capa.".to_owned());
    }
    Ok(layers.to_string())
}

/// The index document that keeps a repository's tour (UA's `tour`, file node ids).
pub(crate) const TOUR_DOC: &str = "ua-tour";
const TOUR_AGENT: &str = include_str!(
    "../../../ui/vendor/understand-anything/understand-anything-plugin/agents/tour-builder.md"
);
const ENTRY_NAMES: &[&str] = &[
    "index.ts",
    "index.js",
    "main.ts",
    "main.js",
    "app.ts",
    "app.js",
    "server.ts",
    "server.js",
    "mod.rs",
    "main.go",
    "main.py",
    "main.rs",
    "manage.py",
    "app.py",
    "wsgi.py",
    "asgi.py",
    "run.py",
    "__main__.py",
    "application.java",
    "main.java",
    "program.cs",
    "config.ru",
    "index.php",
    "app.swift",
    "application.kt",
    "main.cpp",
    "main.c",
    "lib.rs",
];
const MAX_TOUR_STEPS: usize = 15;

/// The tour builder's Phase 1 over files, as text: fan-in and fan-out, scored entry points, the reading order (BFS over
/// the file relations from the best entry point), mutually dependent clusters, and the layers (`layers`, UA's JSON, when
/// they were written; else the directory groups). No source text.
pub(crate) fn tour_context(graph: &KnowledgeGraph, layers: Option<&str>) -> String {
    let files: Vec<&str> = graph
        .nodes
        .iter()
        .filter(|n| n.kind == "file")
        .map(|n| n.path.as_str())
        .collect();
    let relations = file_relations(graph);
    let decls = declarations(graph);
    let mut fan_in: BTreeMap<&str, usize> = BTreeMap::new();
    let mut fan_out: BTreeMap<&str, usize> = BTreeMap::new();
    let mut next: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for ((a, b), n) in &relations {
        *fan_out.entry(a).or_default() += n;
        *fan_in.entry(b).or_default() += n;
        next.entry(a).or_default().push(b);
    }
    fn ranked<'a>(counts: &BTreeMap<&'a str, usize>) -> Vec<(&'a str, usize)> {
        let mut v: Vec<(&str, usize)> = counts.iter().map(|(k, v)| (*k, *v)).collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        v
    }
    let (ins, outs) = (ranked(&fan_in), ranked(&fan_out));
    let top_out: std::collections::HashSet<&str> = outs
        .iter()
        .take(files.len().div_ceil(10))
        .map(|r| r.0)
        .collect();
    let mut by_in: Vec<usize> = files
        .iter()
        .map(|f| fan_in.get(f).copied().unwrap_or(0))
        .collect();
    by_in.sort_unstable();
    let low_in = by_in.get(by_in.len() / 4).copied().unwrap_or(0);
    let mut entries: Vec<(&str, u32)> = files
        .iter()
        .map(|f| {
            let name = f.rsplit('/').next().unwrap_or(f).to_lowercase();
            let mut score = 0;
            if ENTRY_NAMES.contains(&name.as_str()) {
                score += 3;
            }
            if f.matches('/').count() <= 1 {
                score += 1;
            }
            if top_out.contains(f) {
                score += 1;
            }
            if fan_in.get(f).copied().unwrap_or(0) <= low_in {
                score += 1;
            }
            (*f, score)
        })
        .collect();
    entries.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    entries.truncate(5);
    let mut out = format!(
        "Project: {}\nCommit: {}\nFile nodes: {}\n\n## Entry point candidates (score)\n",
        graph.repository_name,
        graph.head,
        files.len()
    );
    for (f, s) in &entries {
        out.push_str(&format!("- {f}: {s}\n"));
    }
    out.push_str("\n## Reading order: BFS over the file relations from the best entry point (depth: files)\n");
    if let Some((start, _)) = entries.first() {
        let mut depth_of: BTreeMap<&str, usize> = BTreeMap::from([(*start, 0)]);
        let mut queue = std::collections::VecDeque::from([*start]);
        let mut levels: Vec<Vec<&str>> = vec![vec![start]];
        while let Some(f) = queue.pop_front() {
            let d = depth_of[f];
            if d >= 5 {
                continue;
            }
            for g in next.get(f).into_iter().flatten() {
                if !depth_of.contains_key(g) {
                    depth_of.insert(g, d + 1);
                    queue.push_back(g);
                    if levels.len() <= d + 1 {
                        levels.push(Vec::new());
                    }
                    levels[d + 1].push(g);
                }
            }
        }
        for (d, level) in levels.iter().enumerate() {
            let shown: Vec<&str> = level.iter().take(30).copied().collect();
            out.push_str(&format!(
                "- {d}: {}{}\n",
                shown.join(", "),
                if level.len() > 30 { ", …" } else { "" }
            ));
        }
    }
    for (title, list) in [
        ("Fan-in (most depended upon)", &ins),
        ("Fan-out (broadest scope)", &outs),
    ] {
        out.push_str(&format!("\n## {title}\n"));
        for (f, n) in list.iter().take(20) {
            out.push_str(&format!("- {f}: {n}\n"));
        }
    }
    out.push_str("\n## Clusters (files that depend on each other)\n");
    let mut clusters: Vec<Vec<&str>> = Vec::new();
    for (a, b) in relations.keys() {
        if a < b && relations.contains_key(&(*b, *a)) {
            match clusters
                .iter_mut()
                .find(|c| (c.contains(a) || c.contains(b)) && c.len() < 5)
            {
                Some(c) => {
                    for f in [*a, *b] {
                        if !c.contains(&f) {
                            c.push(f);
                        }
                    }
                }
                None => clusters.push(vec![a, b]),
            }
        }
    }
    for c in clusters.iter().take(10) {
        out.push_str(&format!("- {}\n", c.join(", ")));
    }
    out.push_str("\n## Layers\n");
    let written: Vec<Value> = layers
        .and_then(|l| serde_json::from_str::<Value>(l).ok())
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default();
    if written.is_empty() {
        let (_, groups) = directory_groups(&files);
        let mut count: BTreeMap<&str, usize> = BTreeMap::new();
        for g in groups.values() {
            *count.entry(g.as_str()).or_default() += 1;
        }
        for (g, n) in count {
            out.push_str(&format!("- directory group {g}: {n} files\n"));
        }
    } else {
        for l in &written {
            out.push_str(&format!(
                "- {}: {} ({} files)\n",
                str_of(l, "name"),
                str_of(l, "description"),
                list_of(l, "nodeIds").len()
            ));
        }
    }
    out.push_str("\n## Declarations of the files above (the node summaries here)\n");
    let mut listed: Vec<&str> = entries
        .iter()
        .map(|e| e.0)
        .chain(ins.iter().take(20).map(|r| r.0))
        .chain(outs.iter().take(20).map(|r| r.0))
        .collect();
    listed.sort_unstable();
    listed.dedup();
    for f in listed {
        let d = decls.get(f).map(|d| {
            d.iter()
                .take(MAX_DECLARATIONS_PER_FILE)
                .cloned()
                .collect::<Vec<_>>()
                .join("; ")
        });
        out.push_str(&format!("- {f}: {}\n", d.unwrap_or_default()));
    }
    out
}

/// The compact answer asked of the tour builder (deviation, as for the layers: steps name file paths, which
/// [`expand_tour`] turns into node ids).
const TOUR_COMPACT: &str = r#"[{"title": "<2-5 words>", "description": "<2-4 sentences>", "files": ["<relative path>"],
  "languageLesson": "<optional>"}]"#;

/// UA's tour from the compact answer: paths become file node ids, steps naming no known file are dropped, the rest are
/// numbered from 1, at most 15.
fn expand_tour(compact: &Value, graph: &KnowledgeGraph) -> Value {
    let id_of: BTreeMap<&str, &str> = graph
        .nodes
        .iter()
        .filter(|n| n.kind == "file")
        .map(|n| (n.path.as_str(), n.id.as_str()))
        .collect();
    let mut steps = Vec::new();
    for step in compact.as_array().into_iter().flatten() {
        let mut ids: Vec<&str> = list_of(step, "files")
            .iter()
            .filter_map(|f| {
                f.as_str()
                    .and_then(|f| id_of.get(f.trim_start_matches("./")).copied())
            })
            .collect();
        ids.dedup();
        ids.truncate(5);
        if ids.is_empty() || steps.len() == MAX_TOUR_STEPS {
            continue;
        }
        let mut s = serde_json::json!({
            "order": steps.len() + 1, "title": str_of(step, "title"), "description": str_of(step, "description"), "nodeIds": ids,
        });
        let lesson = str_of(step, "languageLesson");
        if !lesson.is_empty() {
            s["languageLesson"] = Value::from(lesson);
        }
        steps.push(s);
    }
    Value::Array(steps)
}

/// Asks UA's `tour-builder` for the repository's guided tour over the layers (`layers`, when written); UA's `tour` as
/// JSON text.
///
/// # Errors
/// The platform refused or did not answer, or answered no step over a file of the graph.
pub(crate) fn tour(graph: &KnowledgeGraph, layers: Option<&str>) -> Result<String, String> {
    let system = format!(
        "{TOUR_AGENT}\n\n## How you run here\n\nYou run inside Sounding, not as a file-writing agent: Sounding already \
         ran Phase 1 over the files and its results arrive as the user's message (entry points, reading order, fan-in \
         and fan-out, clusters, layers and the declarations of the files named; no source text, and this graph has \
         code files only). Skip Phase 1, do Phase 2, and ignore the Output Format: answer with ONLY this compact JSON \
         array, nothing before or after it, no code fence; Sounding numbers the steps and turns the paths into node \
         ids:\n\n{TOUR_COMPACT}\n\nWrite titles, descriptions and lessons in Spanish. Name only files listed in the \
         message; 5 to 15 steps, fewer only for a very small project."
    );
    let material = tour_context(graph, layers);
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
            "La respuesta de la plataforma llegó cortada; el recorrido no está completo."
                .to_owned(),
        );
    }
    let compact =
        json_array(&answer.text).ok_or("La plataforma no devolvió un recorrido legible.")?;
    let tour = expand_tour(&compact, graph);
    if tour.as_array().is_none_or(Vec::is_empty) {
        return Err(
            "La plataforma devolvió un recorrido sin pasos sobre archivos del repositorio."
                .to_owned(),
        );
    }
    Ok(tour.to_string())
}

/// The index document that keeps a repository's node summaries: node id → `{summary, tags, complexity}`.
pub(crate) const SUMMARIES_DOC: &str = "ua-summaries";
const FILE_AGENT: &str = include_str!(
    "../../../ui/vendor/understand-anything/understand-anything-plugin/agents/file-analyzer.md"
);
/// Most characters of one file's source text sent; the rest is cut and said so.
const MAX_SOURCE_PER_FILE: usize = 12_000;
/// Most characters of source text in one request.
const MAX_SOURCE_PER_BATCH: usize = 40_000;
/// Most requests for one repository; the files with the most declarations go first.
pub(crate) const MAX_SUMMARY_BATCHES: usize = 20;

/// The text of `s` up to `max` bytes, on a character boundary.
fn cut(s: &str, max: usize) -> &str {
    if s.len() <= max {
        return s;
    }
    let mut end = max;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

/// The files to summarize grouped into requests: the files with the most declarations first, each request up to
/// [`MAX_SOURCE_PER_BATCH`] characters of source, at most [`MAX_SUMMARY_BATCHES`] requests.
pub(crate) fn summary_batches<'a>(
    graph: &KnowledgeGraph,
    sources: &'a [(String, String)],
) -> Vec<Vec<(&'a str, &'a str)>> {
    let decls = declarations(graph);
    let mut files: Vec<(&str, &str)> = sources
        .iter()
        .map(|(p, t)| (p.as_str(), cut(t, MAX_SOURCE_PER_FILE)))
        .collect();
    files.sort_by_key(|(p, _)| (std::cmp::Reverse(decls.get(p).map_or(0, Vec::len)), *p));
    let mut batches: Vec<Vec<(&str, &str)>> = Vec::new();
    let mut size = 0;
    for file in files {
        if batches.is_empty() || size + file.1.len() > MAX_SOURCE_PER_BATCH {
            if batches.len() == MAX_SUMMARY_BATCHES {
                break;
            }
            batches.push(Vec::new());
            size = 0;
        }
        size += file.1.len();
        if let Some(batch) = batches.last_mut() {
            batch.push(file);
        }
    }
    batches
}

/// The compact answer asked of the file analyzer (deviation: summaries only; Sounding already has the nodes and edges).
const SUMMARIES_COMPACT: &str = r#"[{"file": "<relative path>", "summary": "<1-2 sentences>", "tags": ["<3-5 tags>"],
  "complexity": "simple|moderate|complex",
  "symbols": [{"name": "<declaration name as listed>", "summary": "<1 sentence>", "tags": ["<1-3 tags>"]}]}]"#;

/// One request's material: per file, its path, its declarations as listed in the graph, and its source text.
fn summaries_context(
    graph: &KnowledgeGraph,
    batch: &[(&str, &str)],
    full: &BTreeMap<&str, usize>,
) -> String {
    let decls = declarations(graph);
    let mut out = format!(
        "Project: {}\nCommit: {}\n",
        graph.repository_name, graph.head
    );
    for (path, text) in batch {
        out.push_str(&format!(
            "\n## File: {path}\nDeclarations: {}\n",
            decls.get(path).map(|d| d.join("; ")).unwrap_or_default()
        ));
        if full.get(path).is_some_and(|n| *n > text.len()) {
            out.push_str(&format!(
                "(source cut at {} of {} characters)\n",
                text.len(),
                full[path]
            ));
        }
        out.push_str(&format!("```\n{text}\n```\n"));
    }
    out
}

/// The summaries of one answer, by node id: a file by its path, a declaration by its file and name (the first one of that
/// name); entries naming nothing in the graph are dropped, an unknown complexity becomes "moderate".
fn expand_summaries(
    compact: &Value,
    graph: &KnowledgeGraph,
    into: &mut serde_json::Map<String, Value>,
) {
    let file_id: BTreeMap<&str, &str> = graph
        .nodes
        .iter()
        .filter(|n| n.kind == "file")
        .map(|n| (n.path.as_str(), n.id.as_str()))
        .collect();
    let mut symbol_id: BTreeMap<(&str, &str), &str> = BTreeMap::new();
    for n in graph.nodes.iter().filter(|n| n.kind != "file") {
        symbol_id
            .entry((n.path.as_str(), n.label.as_str()))
            .or_insert(n.id.as_str());
    }
    let tags = |v: &Value| -> Vec<Value> {
        list_of(v, "tags")
            .iter()
            .filter_map(|t| t.as_str())
            .map(|t| Value::from(t.to_lowercase()))
            .take(5)
            .collect()
    };
    for entry in compact.as_array().into_iter().flatten() {
        let path = str_of(entry, "file");
        let path = path.trim_start_matches("./");
        let Some(id) = file_id.get(path) else {
            continue;
        };
        let complexity = match str_of(entry, "complexity").as_str() {
            c @ ("simple" | "moderate" | "complex") => c.to_owned(),
            _ => "moderate".to_owned(),
        };
        into.insert((*id).to_owned(), serde_json::json!({ "summary": str_of(entry, "summary"), "tags": tags(entry), "complexity": complexity }));
        for symbol in &list_of(entry, "symbols") {
            let name = str_of(symbol, "name");
            if let Some(sid) = symbol_id.get(&(path, name.as_str())) {
                into.insert((*sid).to_owned(), serde_json::json!({ "summary": str_of(symbol, "summary"), "tags": tags(symbol) }));
            }
        }
    }
}

/// Asks UA's `file-analyzer` for the summaries of the repository's files and their declarations, from their source text
/// (`sources`: path and HEAD text of each file of the graph), one request per batch; UA's summaries as a JSON object by
/// node id.
///
/// # Errors
/// The platform refused or did not answer a request, an answer came back cut short, or no summary named a file of the
/// graph.
pub(crate) fn summaries(
    graph: &KnowledgeGraph,
    sources: &[(String, String)],
) -> Result<String, String> {
    let system = format!(
        "{FILE_AGENT}\n\n## How you run here\n\nYou run inside Sounding, not as a file-writing agent: Sounding already \
         extracted the structure (files, declarations, relations) and only needs your Phase 2 judgment. Each file arrives \
         in the user's message with its path, its declarations as Sounding lists them and its source text. Ignore the \
         Output Format and the edges: answer with ONLY this compact JSON array, one entry per file of the message, \
         nothing before or after it, no code fence:\n\n{SUMMARIES_COMPACT}\n\nName declarations exactly as listed, only \
         the significant ones (by the significance filter). Write summaries in Spanish; tags stay in English, \
         lowercase, hyphenated."
    );
    let full: BTreeMap<&str, usize> = sources.iter().map(|(p, t)| (p.as_str(), t.len())).collect();
    let mut all = serde_json::Map::new();
    for batch in summary_batches(graph, sources) {
        let material = summaries_context(graph, &batch, &full);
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
            &["file_paths", "code_symbols", "source_text"],
        )?;
        if answer.cut_short {
            return Err(
                "La respuesta de la plataforma llegó cortada; los resúmenes no están completos."
                    .to_owned(),
            );
        }
        let compact =
            json_array(&answer.text).ok_or("La plataforma no devolvió resúmenes legibles.")?;
        expand_summaries(&compact, graph, &mut all);
    }
    if all.is_empty() {
        return Err("La plataforma no devolvió resúmenes de archivos del repositorio.".to_owned());
    }
    Ok(Value::Object(all).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_client_is_named_by_its_folder_or_a_remote() {
        let kept = Some("Acme, globex");
        assert_eq!(
            client_of(r"E:\Work\Acme\api", &[], kept).as_deref(),
            Some("acme")
        );
        assert_eq!(
            client_of(
                r"E:\Github\api",
                &["git@github.com:globex-org/api.git".to_owned()],
                kept
            )
            .as_deref(),
            Some("globex")
        );
        assert_eq!(
            client_of(
                r"E:\Github\cron",
                &["https://github.com/robfig/cron".to_owned()],
                kept
            ),
            None
        );
        // nothing kept and nothing in the environment: no repository is a client's by a name the product carries
        if std::env::var(CLIENT_NAMES_ENV).is_err() {
            assert_eq!(client_of(r"E:\Work\Acme\api", &[], None), None);
        }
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

    fn file(id: &str, path: &str) -> crate::knowledge::GraphNode {
        crate::knowledge::GraphNode {
            id: id.to_owned(),
            label: path.to_owned(),
            kind: "file".to_owned(),
            path: path.to_owned(),
            line: 0,
            content: None,
            language: None,
        }
    }

    #[test]
    fn groups_are_the_first_directory_under_the_common_prefix_or_tests_when_flat() {
        let (prefix, g) =
            directory_groups(&["src/api/a.ts", "src/api/b.ts", "src/db/c.ts", "src/main.ts"]);
        assert_eq!(prefix, "src/");
        assert_eq!(g["src/api/a.ts"], "api");
        assert_eq!(g["src/db/c.ts"], "db");
        assert_eq!(g["src/main.ts"], ROOT_GROUP);
        let (prefix, g) = directory_groups(&["cron.go", "cron_test.go"]);
        assert_eq!(prefix, "");
        assert_eq!(g["cron.go"], ROOT_GROUP);
        assert_eq!(g["cron_test.go"], TEST_GROUP);
    }

    #[test]
    fn every_file_ends_in_exactly_one_layer() {
        let graph = KnowledgeGraph {
            repo_id: 1,
            repository_name: "x".to_owned(),
            head: "h".to_owned(),
            truncated: false,
            skipped_files: 0,
            parser: String::new(),
            nodes: vec![
                file("f1", "src/api/a.ts"),
                file("f2", "src/api/b.ts"),
                file("f3", "src/db/c.ts"),
                file("f4", "src/util/d.ts"),
            ],
            edges: Vec::new(),
        };
        let compact = serde_json::json!([
            { "id": "layer:api", "name": "API", "description": "d", "groups": ["api"], "files": [] },
            { "id": "layer:data", "name": "Datos", "description": "d", "groups": ["db"], "files": ["./src/api/b.ts"] },
            { "id": "layer:api", "name": "Repetida", "description": "d", "groups": ["api"] }
        ]);
        let layers = expand_layers(&compact, &graph);
        let got: Vec<(String, Vec<String>)> = layers
            .as_array()
            .expect("layers")
            .iter()
            .map(|l| {
                let ids = l["nodeIds"]
                    .as_array()
                    .expect("ids")
                    .iter()
                    .map(|i| i.as_str().expect("id").to_owned())
                    .collect();
                (l["id"].as_str().expect("id").to_owned(), ids)
            })
            .collect();
        assert_eq!(
            got,
            [
                ("layer:api".to_owned(), vec!["f1".to_owned()]),
                (
                    "layer:data".to_owned(),
                    vec!["f2".to_owned(), "f3".to_owned()]
                ),
                ("layer:unassigned".to_owned(), vec!["f4".to_owned()]),
            ]
        );
    }

    #[test]
    fn summaries_land_on_files_and_their_declarations() {
        let mut parse = file("s1", "cron.go");
        parse.id = "s1".to_owned();
        parse.kind = "function".to_owned();
        parse.label = "Parse".to_owned();
        let graph = KnowledgeGraph {
            repo_id: 1,
            repository_name: "x".to_owned(),
            head: "h".to_owned(),
            truncated: false,
            skipped_files: 0,
            parser: String::new(),
            nodes: vec![file("f1", "cron.go"), parse],
            edges: Vec::new(),
        };
        let compact = serde_json::json!([
            { "file": "./cron.go", "summary": "Fachada.", "tags": ["Entry-Point"], "complexity": "huge",
              "symbols": [{ "name": "Parse", "summary": "Analiza.", "tags": ["parser"] }, { "name": "Gone", "summary": "x" }] },
            { "file": "missing.go", "summary": "x" }
        ]);
        let mut out = serde_json::Map::new();
        expand_summaries(&compact, &graph, &mut out);
        assert_eq!(out.len(), 2);
        assert_eq!(out["f1"]["complexity"], "moderate", "an unknown complexity");
        assert_eq!(out["f1"]["tags"], serde_json::json!(["entry-point"]));
        assert_eq!(out["s1"]["summary"], "Analiza.");
    }

    #[test]
    fn batches_put_the_busiest_files_first_and_cut_long_ones() {
        let graph = KnowledgeGraph {
            repo_id: 1,
            repository_name: "x".to_owned(),
            head: "h".to_owned(),
            truncated: false,
            skipped_files: 0,
            parser: String::new(),
            nodes: vec![file("f1", "a.go"), file("f2", "b.go")],
            edges: Vec::new(),
        };
        let long = "ñ".repeat(MAX_SOURCE_PER_FILE);
        let sources = vec![
            ("a.go".to_owned(), "x".repeat(30_000)),
            ("b.go".to_owned(), long),
        ];
        let batches = summary_batches(&graph, &sources);
        assert_eq!(batches.len(), 1);
        assert!(
            batches[0]
                .iter()
                .all(|(_, t)| t.len() <= MAX_SOURCE_PER_FILE)
        );
        let many: Vec<(String, String)> = (0..100)
            .map(|i| (format!("f{i}.go"), "y".repeat(MAX_SOURCE_PER_FILE)))
            .collect();
        assert_eq!(summary_batches(&graph, &many).len(), MAX_SUMMARY_BATCHES);
    }

    #[test]
    fn the_source_permission_needs_the_repository_and_goes_with_it() {
        let dir = std::env::temp_dir().join(format!("sounding-ua-source-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        assert!(set_source(&dir, 7, "E:/r", true).is_err());
        set(&dir, 7, "E:/r", true).expect("allow");
        assert!(
            !source_allowed(&dir, 7, "E:/r"),
            "the repository alone does not allow its source"
        );
        set_source(&dir, 7, "E:/r", true).expect("source");
        assert!(source_allowed(&dir, 7, "E:/r"));
        set(&dir, 7, "E:/r", true).expect("allow again keeps it");
        assert!(source_allowed(&dir, 7, "E:/r"));
        set(&dir, 7, "E:/r", false).expect("revoke");
        assert!(!source_allowed(&dir, 7, "E:/r") && !allowed(&dir, 7, "E:/r"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tour_steps_name_known_files_numbered_from_one() {
        let graph = KnowledgeGraph {
            repo_id: 1,
            repository_name: "x".to_owned(),
            head: "h".to_owned(),
            truncated: false,
            skipped_files: 0,
            parser: String::new(),
            nodes: vec![file("f1", "cron.go"), file("f2", "parser.go")],
            edges: Vec::new(),
        };
        let compact = serde_json::json!([
            { "title": "Inicio", "description": "d", "files": ["./cron.go", "cron.go"], "languageLesson": "Go: interfaces" },
            { "title": "Nada", "description": "d", "files": ["missing.go"] },
            { "title": "Parser", "description": "d", "files": ["parser.go"] }
        ]);
        let tour = expand_tour(&compact, &graph);
        assert_eq!(tour[0]["order"], 1);
        assert_eq!(tour[0]["nodeIds"], serde_json::json!(["f1"]));
        assert_eq!(tour[0]["languageLesson"], "Go: interfaces");
        assert_eq!(
            tour[1]["order"], 2,
            "the step over no known file is dropped"
        );
        assert_eq!(tour[1]["title"], "Parser");
        assert!(tour[1].get("languageLesson").is_none());
        assert_eq!(tour.as_array().map(Vec::len), Some(2));
        let text = tour_context(&graph, None);
        assert!(text.contains("## Entry point candidates") && text.contains("cron.go"));
    }

    #[test]
    fn the_json_object_is_found_inside_a_fence() {
        let v = json_object("Aquí está:\n```json\n{\"nodes\": [1], \"edges\": []}\n```")
            .expect("object");
        assert_eq!(v["nodes"][0], 1);
        assert!(json_object("sin objeto").is_none());
    }
}
