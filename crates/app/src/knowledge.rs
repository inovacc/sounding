//! Local source-structure graph used by Sounding's knowledge view.
//!
//! The parser reads blobs from the indexed Git HEAD and never walks or changes the working tree.
//! Only the separate, confirmed vector-indexing flow sends bounded symbol signatures and paths.
//!
//! Extraction is the `codegraph` crate of inovacc/crates, the Rust port of CodeGraph's kernel (20 languages).
//! Linking references across files is Sounding's own interim step: a name used in one file becomes an edge
//! when exactly one declaration in the repository carries that name. CodeGraph's real resolver is TypeScript
//! upstream and is ported in a later slice.

use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::path::Path;

use domain::FileEntry;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Manager};

const MAX_FILES: usize = 10_000;
/// Upstream CodeGraph's per-file limit (`src/file-limits.ts`, MAX_SOURCE_FILE_SIZE_BYTES).
const MAX_FILE_BYTES: usize = 1024 * 1024;
const MAX_TOTAL_BYTES: usize = 128 * 1024 * 1024;
const MAX_GRAPH_ITEMS: usize = 250_000;
const VECTOR_BATCH: usize = 100;
const MAX_EMBEDDING_SYMBOLS: usize = 2_000;
const MAX_SEARCH_RESULTS: usize = 10;
const API_URL: &str = "https://api.inovacc.dev/ai";
/// Which extractor built a cached graph; a cache from another one is rebuilt.
const PARSER: &str = "codegraph@31ec908 limits=10000/1MiB/250000";
/// Node kinds left out of the view: parameters, and the import/export statements that the edges already carry.
const HIDDEN_KINDS: [&str; 3] = ["parameter", "import", "export"];
/// Unresolved-reference kinds that become an edge when the name matches one declaration in the repository.
const LINKED_REFERENCES: [&str; 5] = [
    "calls",
    "extends",
    "implements",
    "instantiates",
    "function_ref",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct KnowledgeGraph {
    pub(crate) repo_id: i64,
    #[serde(default)]
    pub(crate) repository_name: String,
    pub(crate) head: String,
    pub(crate) truncated: bool,
    /// Files the extractor could not read (nested too deeply, or an extraction error), counted, never hidden.
    #[serde(default)]
    pub(crate) skipped_files: usize,
    #[serde(default)]
    pub(crate) parser: String,
    pub(crate) nodes: Vec<GraphNode>,
    pub(crate) edges: Vec<GraphEdge>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct GraphNode {
    pub(crate) id: String,
    pub(crate) label: String,
    pub(crate) kind: String,
    pub(crate) path: String,
    pub(crate) line: usize,
    pub(crate) content: Option<String>,
    /// The file's language (on file nodes), as the extractor names it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) language: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct GraphEdge {
    pub(crate) source: String,
    pub(crate) target: String,
    pub(crate) kind: String,
}

/// Parses source files committed at `head` and creates a bounded local graph.
///
/// # Errors
/// Returns a descriptive error when a Git blob cannot be read.
pub(crate) fn parse_repository(
    repo_id: i64,
    head: &str,
    root: &Path,
    files: &[FileEntry],
) -> Result<KnowledgeGraph, String> {
    let mut graph = KnowledgeGraph {
        repo_id,
        repository_name: root
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| "Repositorio local".to_owned()),
        head: head.to_owned(),
        truncated: false,
        skipped_files: 0,
        parser: PARSER.to_owned(),
        nodes: Vec::new(),
        edges: Vec::new(),
    };
    let eligible: Vec<(&FileEntry, &'static str)> = files
        .iter()
        .filter(|file| !ignored_path(&file.path))
        .filter_map(|file| {
            codegraph::language_for_path(&file.path).map(|language| (file, language))
        })
        .collect();
    graph.truncated = eligible.len() > MAX_FILES;

    let mut remaining = MAX_TOTAL_BYTES;
    let mut node_ids: HashSet<String> = HashSet::new();
    let mut references: Vec<codegraph::Reference> = Vec::new();
    for (file, language) in eligible.into_iter().take(MAX_FILES) {
        if remaining == 0 || graph.nodes.len() + graph.edges.len() >= MAX_GRAPH_ITEMS {
            graph.truncated = true;
            break;
        }
        // As upstream CodeGraph does (MAX_SOURCE_FILE_SIZE_BYTES), a file over the per-file limit is not parsed;
        // it is counted with the files the extractor could not read.
        if file.size > MAX_FILE_BYTES as u64 {
            graph.skipped_files += 1;
            continue;
        }
        let max_bytes = MAX_FILE_BYTES.min(remaining);
        if file.size > max_bytes as u64 {
            graph.truncated = true;
        }
        let Some(source) =
            git::blob_text(root, &file.blob_id, max_bytes).map_err(|error| error.to_string())?
        else {
            continue;
        };
        remaining = remaining.saturating_sub(source.len());
        let Ok(extraction) = codegraph::extract_file(&file.path, &source, language) else {
            graph.skipped_files += 1;
            continue;
        };
        add_extraction(&mut graph, &mut node_ids, extraction, &mut references);
    }
    link_references(&mut graph, &node_ids, &references);
    Ok(graph)
}

/// Adds one file's extraction: its visible nodes, and the edges inside the file whose two ends are visible.
fn add_extraction(
    graph: &mut KnowledgeGraph,
    node_ids: &mut HashSet<String>,
    extraction: codegraph::Extraction,
    references: &mut Vec<codegraph::Reference>,
) {
    let path = extraction.file_path;
    let mut kept: HashSet<String> = HashSet::new();
    for node in extraction.nodes {
        if HIDDEN_KINDS.contains(&node.kind) {
            continue;
        }
        let is_file = node.kind == "file";
        kept.insert(node.id.clone());
        graph.nodes.push(GraphNode {
            label: if is_file {
                path.rsplit('/').next().unwrap_or(&path).to_owned()
            } else {
                node.name
            },
            kind: node.kind.to_owned(),
            path: path.clone(),
            line: node.start_line as usize,
            content: if is_file {
                None
            } else {
                node.signature
                    .map(|signature| signature.chars().take(4_000).collect())
            },
            language: is_file.then(|| extraction.language.clone()),
            id: node.id,
        });
    }
    for edge in extraction.edges {
        if kept.contains(&edge.source) && kept.contains(&edge.target) {
            graph.edges.push(GraphEdge {
                source: edge.source,
                target: edge.target,
                kind: edge.kind.to_owned(),
            });
        }
    }
    references.extend(
        extraction
            .unresolved_references
            .into_iter()
            .filter(|reference| LINKED_REFERENCES.contains(&reference.reference_kind))
            .filter(|reference| kept.contains(&reference.from_node_id)),
    );
    node_ids.extend(kept);
}

/// Sounding's interim cross-file link: a reference becomes an edge when exactly one visible declaration in the
/// repository carries the referenced name (its last segment, for qualified names).
fn link_references(
    graph: &mut KnowledgeGraph,
    node_ids: &HashSet<String>,
    references: &[codegraph::Reference],
) {
    let mut by_name: HashMap<&str, Vec<&str>> = HashMap::new();
    for node in graph.nodes.iter().filter(|node| node.kind != "file") {
        by_name
            .entry(node.label.as_str())
            .or_default()
            .push(node.id.as_str());
    }
    let mut seen: HashSet<(String, String, &'static str)> = HashSet::new();
    let mut edges = Vec::new();
    for reference in references {
        if graph.edges.len() + edges.len() + graph.nodes.len() >= MAX_GRAPH_ITEMS {
            graph.truncated = true;
            break;
        }
        let name = reference
            .reference_name
            .rsplit(['.', ':', '\\', '/'])
            .find(|part| !part.is_empty())
            .unwrap_or(&reference.reference_name);
        let Some([target]) = by_name.get(name).map(Vec::as_slice) else {
            continue;
        };
        let kind = if reference.reference_kind == "function_ref" {
            "references"
        } else {
            reference.reference_kind
        };
        if *target == reference.from_node_id
            || !node_ids.contains(*target)
            || !seen.insert((reference.from_node_id.clone(), (*target).to_owned(), kind))
        {
            continue;
        }
        edges.push(GraphEdge {
            source: reference.from_node_id.clone(),
            target: (*target).to_owned(),
            kind: kind.to_owned(),
        });
    }
    graph.edges.extend(edges);
}

/// Loads a graph for the indexed HEAD, parsing and caching it locally when absent.
///
/// # Errors
/// Returns an index, Git, or parser error without exposing a repository write path.
pub(crate) fn ensure_graph(
    state: tauri::State<'_, crate::AppState>,
    repo_id: i64,
) -> Result<KnowledgeGraph, String> {
    let (root, head, files, cached) = {
        let index = state
            .index
            .lock()
            .map_err(|_| "index lock poisoned".to_owned())?;
        let root = index.repository_root(repo_id).map_err(|e| e.to_string())?;
        let row = index
            .repositories()
            .map_err(|e| e.to_string())?
            .into_iter()
            .find(|row| row.id == repo_id)
            .ok_or_else(|| format!("El repositorio {repo_id} ya no está en el índice."))?;
        let head = row
            .head
            .ok_or_else(|| "El repositorio no tiene un HEAD confirmado.".to_owned())?;
        let files = index.files(repo_id).map_err(|e| e.to_string())?;
        let cached = index
            .knowledge_graph(repo_id, &head)
            .map_err(|e| e.to_string())?;
        (root, head, files, cached)
    };
    if let Some(json) = cached {
        let graph: KnowledgeGraph = serde_json::from_str(&json)
            .map_err(|e| format!("No se pudo leer el mapa local: {e}"))?;
        // A map built by an earlier extractor is rebuilt, not shown as if it were current.
        if graph.parser == PARSER {
            return Ok(graph);
        }
    }
    let graph = parse_repository(repo_id, &head, Path::new(&root), &files)?;
    let json = serde_json::to_string(&graph)
        .map_err(|e| format!("No se pudo guardar el mapa local: {e}"))?;
    let generated_at = unix_time();
    state
        .index
        .lock()
        .map_err(|_| "index lock poisoned".to_owned())?
        .save_knowledge_graph(repo_id, &head, &json, generated_at)
        .map_err(|e| e.to_string())?;
    Ok(graph)
}

/// Whether Sounding may publish repository material to the platform's vector store. Never today: the applications
/// contract gives Sounding query and read only, and publishing derived evidence needs a separate Platform write grant
/// that does not exist (`docs/platform-knowledge/2026-12-04-audit.md`, F-2, plan step 2). The person's confirmation is
/// not that grant. Checked before anything is read or sent.
pub(crate) fn ingest_allowed() -> Result<(), String> {
    Err("La indexación semántica está detenida: Sounding solo puede consultar y leer la base de conocimiento de la \
         plataforma, y publicar rutas o firmas de código necesita un permiso de escritura de Platform que todavía no \
         existe. Lo ya indexado sigue disponible para buscar; los repositorios y commits nuevos no se indexan."
        .to_owned())
}

/// Indexes declaration signatures in the platform's managed vector database after explicit confirmation.
/// Source files and the knowledge graph remain local; the platform receives bounded symbol text and paths.
/// Refused while [`ingest_allowed`] refuses.
///
/// # Errors
/// Returns an error when publishing is not allowed, or confirmation, API credentials/configuration, or the platform
/// is unavailable.
pub(crate) fn index_embeddings(
    app: &AppHandle,
    repo_id: i64,
    scope_path: &str,
    source_upload_confirmed: bool,
) -> Result<Value, String> {
    ingest_allowed()?;
    if !source_upload_confirmed {
        return Err("Confirma primero el envío de rutas y firmas de código a api.inovacc.dev para crear los embeddings.".to_owned());
    }
    let scope = normalize_scope(scope_path)?;
    let graph = ensure_graph(app.state::<crate::AppState>(), repo_id)?;
    let symbols: Vec<(&GraphNode, String)> = graph
        .nodes
        .iter()
        .filter(|node| node.kind != "file")
        .filter(|node| {
            node.path == scope || node.path.starts_with(&format!("{scope}/")) || scope == "all"
        })
        .filter_map(|node| {
            node.content.as_ref().map(|signature| {
                (
                    node,
                    format!(
                        "Archivo: {}\nSímbolo: {}\n{}",
                        node.path, node.label, signature
                    ),
                )
            })
        })
        .collect();
    if symbols.is_empty() {
        return Err(format!(
            "No hay firmas de código compatibles en el alcance «{scope}» para este HEAD."
        ));
    }
    if symbols.len() > MAX_EMBEDDING_SYMBOLS {
        return Err(format!(
            "El alcance contiene {} símbolos; limita la indexación a una carpeta con hasta {MAX_EMBEDDING_SYMBOLS}.",
            symbols.len()
        ));
    }
    let (api_key, org_id) = api_credentials()?;
    let database = ensure_vector_database(&api_key, &org_id)?;
    let namespace = repository_namespace(app, repo_id)?;
    let sync_head = format!("{namespace}:{}", graph.head);
    let document_id = format!("sounding-{namespace}-{}", graph.head);
    let old_vector_ids = app
        .state::<crate::AppState>()
        .index
        .lock()
        .map_err(|_| "index lock poisoned".to_owned())?
        .obsolete_knowledge_vector_ids(repo_id, &sync_head)
        .map_err(|e| e.to_string())?;
    let documents: Vec<Value> = symbols
        .iter()
        .enumerate()
        .map(|(index, (node, text))| {
            serde_json::json!({
                "id": format!("{document_id}-{index}"),
                "text": bounded_vector_text(text),
                "metadata": {
                    "kind": "code_symbol",
                    "source": document_id.clone(),
                    "category": node.kind.clone(),
                    "language": "und",
                    "path": bounded_metadata(&node.path),
                    "symbol": bounded_metadata(&node.label),
                    "line": node.line,
                    "head": graph.head.clone(),
                }
            })
        })
        .collect();
    let vector_ids: Vec<String> = documents
        .iter()
        .filter_map(|item| item["id"].as_str().map(str::to_owned))
        .collect();
    let mut ingested = 0usize;
    for batch in documents.chunks(VECTOR_BATCH) {
        let request = platform_request(http::Method::POST, "/v1/vector/ingest", &api_key, &org_id)?;
        let response = platform_send(
            request,
            "/v1/vector/ingest",
            Some(&serde_json::json!({ "scope": "local", "documents": batch })),
            &["code_signatures", "file_paths"],
            "No se pudo cargar los símbolos en la base vectorial de la plataforma.",
        )?;
        if !response.ok() {
            return Err(format!(
                "La plataforma rechazó la indexación vectorial (HTTP {}).",
                response.status
            ));
        }
        let body: Value = response.json().ok_or_else(|| {
            "La plataforma devolvió un resultado de indexación ilegible.".to_owned()
        })?;
        let count = body["ingested"]
            .as_u64()
            .and_then(|value| usize::try_from(value).ok())
            .unwrap_or(0);
        let skipped = body["skipped"].as_array().map_or(0, Vec::len);
        if count != batch.len() || skipped != 0 {
            return Err(format!(
                "La plataforma indexó {count} de {} símbolos y omitió {skipped}; revisa los límites del contenido.",
                batch.len()
            ));
        }
        ingested += count;
    }
    {
        let state = app.state::<crate::AppState>();
        let mut index = state
            .index
            .lock()
            .map_err(|_| "index lock poisoned".to_owned())?;
        index
            .save_knowledge_vector_ids(repo_id, &sync_head, &vector_ids)
            .map_err(|e| e.to_string())?;
    }
    let cleanup_pending =
        delete_old_repository_vectors(&api_key, &org_id, &old_vector_ids).is_err();
    if !cleanup_pending {
        app.state::<crate::AppState>()
            .index
            .lock()
            .map_err(|_| "index lock poisoned".to_owned())?
            .clear_obsolete_knowledge_vector_ids(repo_id, &sync_head)
            .map_err(|e| e.to_string())?;
    }
    // Remove vectors written by older Sounding versions; the platform is now their sole store.
    app.state::<crate::AppState>()
        .index
        .lock()
        .map_err(|_| "index lock poisoned".to_owned())?
        .replace_knowledge_embeddings(repo_id, &graph.head, &[])
        .map_err(|e| e.to_string())?;
    Ok(serde_json::json!({
        "repository_id": repo_id,
        "head": graph.head,
        "scope": scope,
        "embedding_profile": database["profile"]["id"],
        "embedded_symbols": ingested,
        "vectors_stored": "api.inovacc.dev vector database (local scope)",
        "cleanup_pending": cleanup_pending,
        "source_sent": "file paths and declaration signatures",
    }))
}

/// Embeds the query and ranks matching symbols through the platform's managed vector database.
///
/// # Errors
/// Returns an error when the local graph or platform/API is unavailable.
pub(crate) fn semantic_search(
    app: &AppHandle,
    repo_id: i64,
    query: &str,
    limit: usize,
) -> Result<Value, String> {
    let query = query.trim();
    if query.is_empty() || query.chars().count() > 2_000 {
        return Err("La consulta semántica debe tener entre 1 y 2,000 caracteres.".to_owned());
    }
    let state = app.state::<crate::AppState>();
    let (graph, repository_head, namespace) = {
        let index = state
            .index
            .lock()
            .map_err(|_| "index lock poisoned".to_owned())?;
        let row = index
            .repositories()
            .map_err(|e| e.to_string())?
            .into_iter()
            .find(|row| row.id == repo_id)
            .ok_or_else(|| format!("El repositorio {repo_id} ya no está en el índice."))?;
        let head = row
            .head
            .ok_or_else(|| "El repositorio no tiene un HEAD confirmado.".to_owned())?;
        let graph_json = index
            .knowledge_graph(repo_id, &head)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "Pídele a Lumi que prepare el mapa local antes de buscar.".to_owned())?;
        let graph: KnowledgeGraph = serde_json::from_str(&graph_json)
            .map_err(|e| format!("No se pudo leer el mapa local: {e}"))?;
        let namespace = namespace_for_root(&row.root);
        (graph, head, namespace)
    };
    let (api_key, org_id) = api_credentials()?;
    let document_id = format!("sounding-{namespace}-{}", graph.head);
    let request = platform_request(http::Method::POST, "/v1/vector/query", &api_key, &org_id)?;
    let response = platform_send(
        request,
        "/v1/vector/query",
        Some(&serde_json::json!({
            "mode": "local",
            "query": query,
            "top_k": limit.clamp(1, MAX_SEARCH_RESULTS),
            "filter": { "source": document_id }
        })),
        &["query"],
        "No se pudo consultar la base vectorial de la plataforma.",
    )?;
    if !response.ok() {
        return Err(format!(
            "La búsqueda vectorial de la plataforma falló (HTTP {}).",
            response.status
        ));
    }
    let body: Value = response
        .json()
        .ok_or_else(|| "La plataforma devolvió resultados vectoriales ilegibles.".to_owned())?;
    let matches: Vec<Value> = body["matches"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|item| {
            let metadata = &item["metadata"];
            serde_json::json!({
                "symbol": metadata["symbol"],
                "kind": metadata["category"],
                "path": metadata["path"],
                "line": metadata["line"],
                "similarity": item["score"],
                "signature": item["text"],
            })
        })
        .collect();
    Ok(serde_json::json!({
        "repository_id": repo_id,
        "head": repository_head,
        "query": query,
        "ranking": "platform vector similarity",
        "matches": matches,
    }))
}

fn normalize_scope(scope_path: &str) -> Result<String, String> {
    let normalized = scope_path.trim().replace('\\', "/");
    if normalized.starts_with('/') || normalized.as_bytes().get(1) == Some(&b':') {
        return Err("El alcance debe ser una ruta relativa dentro del repositorio.".to_owned());
    }
    let normalized = normalized.trim_start_matches("./").trim_end_matches('/');
    if normalized.is_empty() || normalized.len() > 256 || normalized.chars().any(char::is_control) {
        return Err("Indica una carpeta válida del repositorio o `all`.".to_owned());
    }
    if normalized != "all"
        && (normalized.starts_with('/')
            || normalized
                .split('/')
                .any(|part| part.is_empty() || part == "." || part == ".."))
    {
        return Err("El alcance debe ser una ruta relativa dentro del repositorio.".to_owned());
    }
    Ok(normalized.to_owned())
}

pub(crate) fn api_credentials() -> Result<(String, String), String> {
    let api_key = crate::lumi::credential()?;
    let org_id = std::env::var("SOUNDING_ORGANIZATION_ID").map_err(|_| {
        "Falta configurar SOUNDING_ORGANIZATION_ID para usar embeddings de la plataforma."
            .to_owned()
    })?;
    let org_id = org_id.trim();
    if org_id.is_empty() || org_id.len() > 128 || org_id.chars().any(char::is_control) {
        return Err("SOUNDING_ORGANIZATION_ID no tiene un formato válido.".to_owned());
    }
    Ok((api_key, org_id.to_owned()))
}

fn repository_namespace(app: &AppHandle, repo_id: i64) -> Result<String, String> {
    let state = app.state::<crate::AppState>();
    let index = state
        .index
        .lock()
        .map_err(|_| "index lock poisoned".to_owned())?;
    let root = index
        .repositories()
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|repository| repository.id == repo_id)
        .map(|repository| repository.root)
        .ok_or_else(|| format!("El repositorio {repo_id} ya no está en el índice."))?;
    Ok(namespace_for_root(&root))
}

fn namespace_for_root(root: &str) -> String {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    root.to_lowercase().hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// `request` with `body` (carrying `kinds` of data) under an upload row ([`crate::audit`]); `failure` names a network
/// failure.
fn platform_send(
    request: http::Request<net::Body>,
    route: &str,
    body: Option<&Value>,
    kinds: &[&str],
    failure: &str,
) -> Result<crate::audit::Reply, String> {
    crate::audit::send(
        request,
        crate::net_config::total(crate::net_config::EMBEDDINGS_TOTAL),
        route,
        "",
        body,
        kinds,
    )
    .map_err(|e| e.or(failure))
}

/// A request of `method` to `path` on the platform with the credential, the organization and a fresh operation id.
fn platform_request(
    method: http::Method,
    path: &str,
    api_key: &str,
    org_id: &str,
) -> Result<http::Request<net::Body>, String> {
    let operation = crate::lumi::operation_id();
    crate::net_config::request(
        method,
        &format!("{API_URL}{path}"),
        api_key,
        &[
            ("X-Organization-Id", org_id),
            ("X-Operation-Id", &operation),
        ],
    )
    .map_err(|_| "No se pudo preparar la conexión con api.inovacc.dev.".to_owned())
}

fn ensure_vector_database(api_key: &str, org_id: &str) -> Result<Value, String> {
    let request = platform_request(http::Method::GET, "/v1/vector/databases", api_key, org_id)?;
    let response = platform_send(
        request,
        "/v1/vector/databases",
        None,
        &[],
        "No se pudo consultar la base vectorial de la organización.",
    )?;
    if !response.ok() {
        return Err(format!(
            "La plataforma rechazó la consulta de la base vectorial (HTTP {}).",
            response.status
        ));
    }
    let databases: Value = response.json().ok_or_else(|| {
        "La plataforma devolvió una lista de bases vectoriales ilegible.".to_owned()
    })?;
    if let Some(database) = databases["data"].as_array().and_then(|rows| rows.first()) {
        if database["infrastructure_status"].as_str() != Some("READY") {
            return Err(format!(
                "La base vectorial de la plataforma todavía no está lista (estado {}).",
                database["infrastructure_status"]
                    .as_str()
                    .unwrap_or("desconocido")
            ));
        }
        return Ok(database.clone());
    }

    let request = platform_request(http::Method::GET, "/v1/vector/profiles", api_key, org_id)?;
    let response = platform_send(
        request,
        "/v1/vector/profiles",
        None,
        &[],
        "No se pudieron consultar los perfiles de embeddings de la plataforma.",
    )?;
    if !response.ok() {
        return Err(format!(
            "La plataforma rechazó la consulta de perfiles de embeddings (HTTP {}).",
            response.status
        ));
    }
    let profiles: Value = response
        .json()
        .ok_or_else(|| "La plataforma devolvió perfiles de embeddings ilegibles.".to_owned())?;
    let profile = profiles["data"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|profile| supports_multilingual(&profile["language_capabilities"]))
        .and_then(|profile| profile["id"].as_str())
        .ok_or_else(|| {
            "La plataforma no ofrece un perfil multilingual activo para crear la base vectorial."
                .to_owned()
        })?;
    let request = platform_request(http::Method::POST, "/v1/vector/databases", api_key, org_id)?;
    let response = platform_send(
        request,
        "/v1/vector/databases",
        Some(&serde_json::json!({ "profile": profile })),
        &[],
        "No se pudo crear la base vectorial en la plataforma.",
    )?;
    if response.status == 409 {
        return ensure_vector_database(api_key, org_id);
    }
    if !response.ok() {
        return Err(format!(
            "La plataforma rechazó la creación de la base vectorial (HTTP {}).",
            response.status
        ));
    }
    let database: Value = response
        .json()
        .ok_or_else(|| "La plataforma devolvió una base vectorial ilegible.".to_owned())?;
    if database["infrastructure_status"].as_str() != Some("READY") {
        return Err(format!(
            "La base vectorial fue creada, pero todavía no está lista (estado {}). Vuelve a intentarlo cuando termine la preparación.",
            database["infrastructure_status"]
                .as_str()
                .unwrap_or("desconocido")
        ));
    }
    Ok(database)
}

fn bounded_vector_text(text: &str) -> String {
    const MAX_BYTES: usize = 6_000;
    let mut bounded = String::with_capacity(text.len().min(MAX_BYTES));
    for character in text.chars() {
        if bounded.len() + character.len_utf8() > MAX_BYTES {
            bounded.push_str("… [firma truncada]");
            break;
        }
        bounded.push(character);
    }
    bounded
}

fn bounded_metadata(value: &str) -> String {
    value.chars().take(256).collect()
}

fn supports_multilingual(capabilities: &Value) -> bool {
    capabilities.as_str() == Some("multilingual")
        || capabilities.as_array().is_some_and(|items| {
            items
                .iter()
                .any(|item| item.as_str() == Some("multilingual"))
        })
}

fn delete_old_repository_vectors(
    api_key: &str,
    org_id: &str,
    vector_ids: &[String],
) -> Result<(), String> {
    for batch in vector_ids.chunks(VECTOR_BATCH) {
        let request = platform_request(http::Method::POST, "/v1/vector/delete", api_key, org_id)?;
        let response = platform_send(
            request,
            "/v1/vector/delete",
            Some(&serde_json::json!({ "scope": "local", "ids": batch })),
            &["vector_ids"],
            "No se pudieron retirar documentos vectoriales antiguos.",
        )?;
        if !response.ok() {
            return Err(format!(
                "La plataforma rechazó la limpieza de vectores antiguos (HTTP {}).",
                response.status
            ));
        }
    }
    Ok(())
}

// Retained for old local databases until the next schema cleanup; new vectors use the platform store.
#[allow(dead_code)]
fn embedding_route(api_key: &str, org_id: &str) -> Result<String, String> {
    let client = crate::net_config::blocking()
        .map_err(|_| "No se pudo preparar la conexión con la plataforma de IA.".to_owned())?;
    let request = platform_request(http::Method::GET, "/v1/models", api_key, org_id)?;
    let response = client
        .send(
            request,
            crate::net_config::total(crate::net_config::MODELS_TOTAL),
        )
        .map_err(|_| "No se pudo consultar las rutas de embeddings de la plataforma.".to_owned())?;
    if !response.status().is_success() {
        return Err(format!(
            "La plataforma rechazó la consulta de modelos (HTTP {}).",
            response.status().as_u16()
        ));
    }
    let body: Value = response
        .bytes()
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .ok_or_else(|| "La plataforma devolvió una lista de modelos ilegible.".to_owned())?;
    let routes: Vec<&str> = body["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|model| model["endpoint"].as_str() == Some("/v1/embeddings"))
        .filter_map(|model| model["id"].as_str())
        .collect();
    if let Ok(wanted) = std::env::var("SOUNDING_EMBEDDING_ROUTE_ID") {
        let wanted = wanted.trim();
        return routes
            .into_iter()
            .find(|route| *route == wanted)
            .map(str::to_owned)
            .ok_or_else(|| {
                "SOUNDING_EMBEDDING_ROUTE_ID no corresponde a una ruta de embeddings permitida."
                    .to_owned()
            });
    }
    match routes.as_slice() {
        [only] => Ok((*only).to_owned()),
        [] => Err("La organización no tiene una ruta de embeddings habilitada en la plataforma.".to_owned()),
        _ => Err("Hay varias rutas de embeddings; define SOUNDING_EMBEDDING_ROUTE_ID con la ruta elegida.".to_owned()),
    }
}

#[allow(dead_code)]
fn request_embeddings(
    api_key: &str,
    org_id: &str,
    model: &str,
    inputs: &[String],
) -> Result<Vec<Vec<f32>>, String> {
    if inputs.is_empty() {
        return Ok(Vec::new());
    }
    let client = crate::net_config::blocking()
        .map_err(|_| "No se pudo preparar la conexión con la plataforma de IA.".to_owned())?;
    let request = crate::net_config::with_json(
        platform_request(http::Method::POST, "/v1/embeddings", api_key, org_id)?,
        serde_json::json!({ "model": model, "input": inputs })
            .to_string()
            .into_bytes(),
    );
    let response = client
        .send(
            request,
            crate::net_config::total(crate::net_config::EMBEDDINGS_TOTAL),
        )
        .map_err(|_| "No se pudo pedir embeddings a la plataforma.".to_owned())?;
    if !response.status().is_success() {
        return Err(format!(
            "La plataforma rechazó la petición de embeddings (HTTP {}).",
            response.status().as_u16()
        ));
    }
    let body: Value = response
        .bytes()
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .ok_or_else(|| "La plataforma devolvió embeddings ilegibles.".to_owned())?;
    let mut vectors: Vec<Option<Vec<f32>>> = vec![None; inputs.len()];
    for item in body["data"]
        .as_array()
        .ok_or_else(|| "La respuesta de embeddings no contiene vectores.".to_owned())?
    {
        let index = item["index"]
            .as_u64()
            .and_then(|n| usize::try_from(n).ok())
            .filter(|n| *n < vectors.len())
            .ok_or_else(|| {
                "La respuesta de embeddings contiene un índice fuera de rango.".to_owned()
            })?;
        if vectors[index].is_some() {
            return Err("La respuesta de embeddings repite un índice.".to_owned());
        }
        let vector: Vec<f32> = item["embedding"]
            .as_array()
            .ok_or_else(|| "La respuesta contiene un embedding sin forma de vector.".to_owned())?
            .iter()
            .map(|value| {
                value
                    .as_f64()
                    .map(|number| number as f32)
                    .filter(|number| number.is_finite())
                    .ok_or_else(|| {
                        "La respuesta contiene un valor de embedding inválido.".to_owned()
                    })
            })
            .collect::<Result<_, _>>()?;
        if vector.is_empty() {
            return Err("La plataforma devolvió un embedding vacío.".to_owned());
        }
        vectors[index] = Some(vector);
    }
    vectors
        .into_iter()
        .map(|item| item.ok_or_else(|| "La plataforma omitió un embedding.".to_owned()))
        .collect()
}

fn unix_time() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs() as i64)
}

pub(crate) fn ignored_path(path: &str) -> bool {
    path.split('/').any(|part| {
        matches!(
            part,
            ".git"
                | "node_modules"
                | "vendor"
                | "target"
                | "dist"
                | "build"
                | "coverage"
                | "generated"
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn publishing_to_the_platform_vector_store_is_refused_without_a_write_grant() {
        let refusal = ingest_allowed().expect_err("no Platform write grant exists");
        assert!(refusal.contains("permiso de escritura"), "{refusal}");
    }

    /// Builds the graph of a real repository at its HEAD and prints what the view would get, next to what the
    /// kernel extracts from the same files. Run by hand:
    /// `SOUNDING_PROOF_REPO=<path> cargo test --bin sounding proof_real_repository -- --ignored --nocapture`.
    #[test]
    #[ignore = "reads a local repository named by SOUNDING_PROOF_REPO"]
    fn proof_real_repository() {
        let Ok(path) = std::env::var("SOUNDING_PROOF_REPO") else {
            return;
        };
        let snapshot =
            git::snapshot(Path::new(&path), git::ScanLimits { max_commits: 1 }).expect("snapshot");
        let head = snapshot.head.clone().unwrap_or_default();
        let graph = parse_repository(0, &head, &snapshot.root, &snapshot.files).expect("graph");

        let mut graph_kinds: HashMap<&str, usize> = HashMap::new();
        for node in &graph.nodes {
            *graph_kinds.entry(node.kind.as_str()).or_default() += 1;
        }
        let mut edge_kinds: HashMap<&str, usize> = HashMap::new();
        for edge in &graph.edges {
            *edge_kinds.entry(edge.kind.as_str()).or_default() += 1;
        }

        // The kernel on the same files the graph read, in the same order and under the same limits.
        let mut kernel_kinds: HashMap<&str, usize> = HashMap::new();
        let file_paths: HashSet<&str> = graph
            .nodes
            .iter()
            .filter(|node| node.kind == "file")
            .map(|node| node.path.as_str())
            .collect();
        for file in snapshot
            .files
            .iter()
            .filter(|file| file_paths.contains(file.path.as_str()))
        {
            let language = codegraph::language_for_path(&file.path).expect("language");
            let source = git::blob_text(&snapshot.root, &file.blob_id, MAX_FILE_BYTES)
                .expect("blob")
                .expect("text");
            let extraction =
                codegraph::extract_file(&file.path, &source, language).expect("extract");
            for node in extraction.nodes {
                *kernel_kinds.entry(node.kind).or_default() += 1;
            }
        }

        let mut sorted: Vec<_> = graph_kinds.iter().collect();
        sorted.sort();
        println!(
            "repo={path} head={head} parser={} truncated={} skipped={}",
            graph.parser, graph.truncated, graph.skipped_files
        );
        println!(
            "graph nodes={} edges={}",
            graph.nodes.len(),
            graph.edges.len()
        );
        for (kind, count) in sorted {
            let kernel = kernel_kinds.get(*kind).copied().unwrap_or(0);
            println!("  node {kind:<14} graph={count:<7} kernel={kernel}");
        }
        let mut sorted: Vec<_> = edge_kinds.iter().collect();
        sorted.sort();
        for (kind, count) in sorted {
            println!("  edge {kind:<14} {count}");
        }
    }
}
