//! Local source-structure graph used by Sounding's knowledge view.
//!
//! The parser reads blobs from the indexed Git HEAD and never walks or changes the working tree.
//! Only the separate, confirmed vector-indexing flow sends bounded symbol signatures and paths.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::Path;

use domain::FileEntry;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Manager};
use tree_sitter::{Language, Node, Parser};

const MAX_FILES: usize = 2_000;
const MAX_FILE_BYTES: usize = 256 * 1024;
const MAX_TOTAL_BYTES: usize = 32 * 1024 * 1024;
const MAX_GRAPH_ITEMS: usize = 30_000;
const VECTOR_BATCH: usize = 100;
const MAX_EMBEDDING_SYMBOLS: usize = 2_000;
const MAX_SEARCH_RESULTS: usize = 10;
const API_URL: &str = "https://api.inovacc.dev/ai";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct KnowledgeGraph {
    pub(crate) repo_id: i64,
    #[serde(default)]
    pub(crate) repository_name: String,
    pub(crate) head: String,
    pub(crate) truncated: bool,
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
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct GraphEdge {
    pub(crate) source: String,
    pub(crate) target: String,
    pub(crate) kind: String,
}

#[derive(Debug, Clone, Copy)]
enum Grammar {
    Rust,
    JavaScript,
    TypeScript,
    Tsx,
}

impl Grammar {
    fn for_path(path: &str) -> Option<Self> {
        match Path::new(path).extension()?.to_str()? {
            "rs" => Some(Self::Rust),
            "js" | "mjs" | "cjs" | "jsx" => Some(Self::JavaScript),
            "ts" | "mts" | "cts" => Some(Self::TypeScript),
            "tsx" => Some(Self::Tsx),
            _ => None,
        }
    }

    fn language(self) -> Language {
        match self {
            Self::Rust => tree_sitter_rust::LANGUAGE.into(),
            Self::JavaScript => tree_sitter_javascript::LANGUAGE.into(),
            Self::TypeScript => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
            Self::Tsx => tree_sitter_typescript::LANGUAGE_TSX.into(),
        }
    }
}

/// Parses source files committed at `head` and creates a bounded local graph.
///
/// # Errors
/// Returns a descriptive error when a grammar cannot be initialized or a Git blob cannot be read.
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
        nodes: Vec::new(),
        edges: Vec::new(),
    };
    let mut remaining = MAX_TOTAL_BYTES;
    let mut parsed = Vec::new();
    let eligible_files = files
        .iter()
        .filter(|file| Grammar::for_path(&file.path).is_some() && !ignored_path(&file.path))
        .count();
    graph.truncated = eligible_files > MAX_FILES;

    for file in files.iter().take(MAX_FILES) {
        let Some(grammar) = Grammar::for_path(&file.path) else {
            continue;
        };
        if ignored_path(&file.path) {
            continue;
        }
        if remaining == 0 {
            graph.truncated = true;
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

        let mut parser = Parser::new();
        parser
            .set_language(&grammar.language())
            .map_err(|error| format!("Tree-sitter grammar could not be loaded: {error}"))?;
        let Some(tree) = parser.parse(&source, None) else {
            continue;
        };
        parsed.push((file.path.clone(), source, grammar, tree));
    }

    for (path, source, grammar, tree) in &parsed {
        let file_id = format!("file:{path}");
        graph.nodes.push(GraphNode {
            id: file_id.clone(),
            label: path.rsplit('/').next().unwrap_or(path).to_owned(),
            kind: "file".to_owned(),
            path: path.clone(),
            line: 1,
            content: None,
        });

        let mut symbols: HashMap<String, Vec<String>> = HashMap::new();
        collect_declarations(
            tree.root_node(),
            source.as_bytes(),
            *grammar,
            path,
            &file_id,
            &mut graph,
            &mut symbols,
        );
        collect_calls(
            tree.root_node(),
            source.as_bytes(),
            *grammar,
            path,
            &file_id,
            &symbols,
            &mut graph,
        );
        if graph.nodes.len() + graph.edges.len() >= MAX_GRAPH_ITEMS {
            graph.truncated = true;
            break;
        }
    }
    Ok(graph)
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
        return serde_json::from_str(&json)
            .map_err(|e| format!("No se pudo leer el mapa local: {e}"));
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

/// Indexes declaration signatures in the platform's managed vector database after explicit confirmation.
/// Source files and the knowledge graph remain local; the platform receives bounded symbol text and paths.
///
/// # Errors
/// Returns an error when confirmation, API credentials/configuration, or the platform is unavailable.
pub(crate) fn index_embeddings(
    app: &AppHandle,
    repo_id: i64,
    scope_path: &str,
    source_upload_confirmed: bool,
) -> Result<Value, String> {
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
    let client = platform_client(60)?;
    let database = ensure_vector_database(&client, &api_key, &org_id)?;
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
        let response = client
            .post(format!("{API_URL}/v1/vector/ingest"))
            .bearer_auth(&api_key)
            .header("X-Organization-Id", &org_id)
            .header("X-Operation-Id", crate::lumi::operation_id())
            .json(&serde_json::json!({ "scope": "local", "documents": batch }))
            .send()
            .map_err(|_| {
                "No se pudo cargar los símbolos en la base vectorial de la plataforma.".to_owned()
            })?;
        if !response.status().is_success() {
            return Err(format!(
                "La plataforma rechazó la indexación vectorial (HTTP {}).",
                response.status().as_u16()
            ));
        }
        let body: Value = response.json().map_err(|_| {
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
        delete_old_repository_vectors(&client, &api_key, &org_id, &old_vector_ids).is_err();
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
    let client = platform_client(60)?;
    let document_id = format!("sounding-{namespace}-{}", graph.head);
    let response = client
        .post(format!("{API_URL}/v1/vector/query"))
        .bearer_auth(&api_key)
        .header("X-Organization-Id", &org_id)
        .header("X-Operation-Id", crate::lumi::operation_id())
        .json(&serde_json::json!({
            "mode": "local",
            "query": query,
            "top_k": limit.clamp(1, MAX_SEARCH_RESULTS),
            "filter": { "source": document_id }
        }))
        .send()
        .map_err(|_| "No se pudo consultar la base vectorial de la plataforma.".to_owned())?;
    if !response.status().is_success() {
        return Err(format!(
            "La búsqueda vectorial de la plataforma falló (HTTP {}).",
            response.status().as_u16()
        ));
    }
    let body: Value = response
        .json()
        .map_err(|_| "La plataforma devolvió resultados vectoriales ilegibles.".to_owned())?;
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

fn api_credentials() -> Result<(String, String), String> {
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

fn platform_client(timeout_seconds: u64) -> Result<reqwest::blocking::Client, String> {
    reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(timeout_seconds))
        .build()
        .map_err(|_| "No se pudo preparar la conexión con api.inovacc.dev.".to_owned())
}

fn ensure_vector_database(
    client: &reqwest::blocking::Client,
    api_key: &str,
    org_id: &str,
) -> Result<Value, String> {
    let list_url = format!("{API_URL}/v1/vector/databases");
    let response = client
        .get(&list_url)
        .bearer_auth(api_key)
        .header("X-Organization-Id", org_id)
        .header("X-Operation-Id", crate::lumi::operation_id())
        .send()
        .map_err(|_| "No se pudo consultar la base vectorial de la organización.".to_owned())?;
    if !response.status().is_success() {
        return Err(format!(
            "La plataforma rechazó la consulta de la base vectorial (HTTP {}).",
            response.status().as_u16()
        ));
    }
    let databases: Value = response.json().map_err(|_| {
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

    let response = client
        .get(format!("{API_URL}/v1/vector/profiles"))
        .bearer_auth(api_key)
        .header("X-Organization-Id", org_id)
        .header("X-Operation-Id", crate::lumi::operation_id())
        .send()
        .map_err(|_| {
            "No se pudieron consultar los perfiles de embeddings de la plataforma.".to_owned()
        })?;
    if !response.status().is_success() {
        return Err(format!(
            "La plataforma rechazó la consulta de perfiles de embeddings (HTTP {}).",
            response.status().as_u16()
        ));
    }
    let profiles: Value = response
        .json()
        .map_err(|_| "La plataforma devolvió perfiles de embeddings ilegibles.".to_owned())?;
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
    let response = client
        .post(&list_url)
        .bearer_auth(api_key)
        .header("X-Organization-Id", org_id)
        .header("X-Operation-Id", crate::lumi::operation_id())
        .json(&serde_json::json!({ "profile": profile }))
        .send()
        .map_err(|_| "No se pudo crear la base vectorial en la plataforma.".to_owned())?;
    if response.status().as_u16() == 409 {
        return ensure_vector_database(client, api_key, org_id);
    }
    if !response.status().is_success() {
        return Err(format!(
            "La plataforma rechazó la creación de la base vectorial (HTTP {}).",
            response.status().as_u16()
        ));
    }
    let database: Value = response
        .json()
        .map_err(|_| "La plataforma devolvió una base vectorial ilegible.".to_owned())?;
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
    client: &reqwest::blocking::Client,
    api_key: &str,
    org_id: &str,
    vector_ids: &[String],
) -> Result<(), String> {
    for batch in vector_ids.chunks(VECTOR_BATCH) {
        let response = client
            .post(format!("{API_URL}/v1/vector/delete"))
            .bearer_auth(api_key)
            .header("X-Organization-Id", org_id)
            .header("X-Operation-Id", crate::lumi::operation_id())
            .json(&serde_json::json!({ "scope": "local", "ids": batch }))
            .send()
            .map_err(|_| "No se pudieron retirar documentos vectoriales antiguos.".to_owned())?;
        if !response.status().is_success() {
            return Err(format!(
                "La plataforma rechazó la limpieza de vectores antiguos (HTTP {}).",
                response.status().as_u16()
            ));
        }
    }
    Ok(())
}

// Retained for old local databases until the next schema cleanup; new vectors use the platform store.
#[allow(dead_code)]
fn embedding_route(api_key: &str, org_id: &str) -> Result<String, String> {
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|_| "No se pudo preparar la conexión con la plataforma de IA.".to_owned())?;
    let response = client
        .get(format!("{API_URL}/v1/models"))
        .bearer_auth(api_key)
        .header("X-Organization-Id", org_id)
        .header("X-Operation-Id", crate::lumi::operation_id())
        .send()
        .map_err(|_| "No se pudo consultar las rutas de embeddings de la plataforma.".to_owned())?;
    if !response.status().is_success() {
        return Err(format!(
            "La plataforma rechazó la consulta de modelos (HTTP {}).",
            response.status().as_u16()
        ));
    }
    let body: Value = response
        .json()
        .map_err(|_| "La plataforma devolvió una lista de modelos ilegible.".to_owned())?;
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
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(60))
        .build()
        .map_err(|_| "No se pudo preparar la conexión con la plataforma de IA.".to_owned())?;
    let response = client
        .post(format!("{API_URL}/v1/embeddings"))
        .bearer_auth(api_key)
        .header("Content-Type", "application/json")
        .header("X-Organization-Id", org_id)
        .header("X-Operation-Id", crate::lumi::operation_id())
        .json(&serde_json::json!({ "model": model, "input": inputs }))
        .send()
        .map_err(|_| "No se pudo pedir embeddings a la plataforma.".to_owned())?;
    if !response.status().is_success() {
        return Err(format!(
            "La plataforma rechazó la petición de embeddings (HTTP {}).",
            response.status().as_u16()
        ));
    }
    let body: Value = response
        .json()
        .map_err(|_| "La plataforma devolvió embeddings ilegibles.".to_owned())?;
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

fn declaration_kind(grammar: Grammar, kind: &str) -> bool {
    match grammar {
        Grammar::Rust => matches!(
            kind,
            "function_item"
                | "struct_item"
                | "enum_item"
                | "trait_item"
                | "mod_item"
                | "const_item"
                | "static_item"
                | "type_item"
        ),
        Grammar::JavaScript | Grammar::TypeScript | Grammar::Tsx => matches!(
            kind,
            "function_declaration"
                | "class_declaration"
                | "interface_declaration"
                | "type_alias_declaration"
                | "enum_declaration"
                | "method_definition"
        ),
    }
}

fn child_text<'a>(node: Node<'_>, field: &str, source: &'a [u8]) -> Option<&'a str> {
    node.child_by_field_name(field)?.utf8_text(source).ok()
}

fn collect_declarations(
    node: Node<'_>,
    source: &[u8],
    grammar: Grammar,
    path: &str,
    file_id: &str,
    graph: &mut KnowledgeGraph,
    symbols: &mut HashMap<String, Vec<String>>,
) {
    if declaration_kind(grammar, node.kind())
        && let Some(name) = child_text(node, "name", source)
    {
        if graph.nodes.len() + graph.edges.len() >= MAX_GRAPH_ITEMS {
            return;
        }
        let name = name.trim_matches('"').to_owned();
        let id = format!("symbol:{path}:{}:{}", node.start_position().row + 1, name);
        graph.nodes.push(GraphNode {
            id: id.clone(),
            label: name.clone(),
            kind: node.kind().to_owned(),
            path: path.to_owned(),
            line: node.start_position().row + 1,
            content: if matches!(node.kind(), "const_item" | "static_item") {
                None
            } else {
                signature(node, source)
            },
        });
        graph.edges.push(GraphEdge {
            source: file_id.to_owned(),
            target: id.clone(),
            kind: "contains".to_owned(),
        });
        symbols.entry(name).or_default().push(id);
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_declarations(child, source, grammar, path, file_id, graph, symbols);
        if graph.nodes.len() + graph.edges.len() >= MAX_GRAPH_ITEMS {
            return;
        }
    }
}

fn signature(node: Node<'_>, source: &[u8]) -> Option<String> {
    let start = node.start_byte();
    let end = node
        .child_by_field_name("body")
        .map_or(node.end_byte(), |body| body.start_byte());
    if end <= start {
        return None;
    }
    let text = std::str::from_utf8(source.get(start..end)?).ok()?.trim();
    let bounded: String = text.chars().take(4_000).collect();
    (!bounded.is_empty()).then_some(bounded)
}

fn collect_calls(
    node: Node<'_>,
    source: &[u8],
    grammar: Grammar,
    path: &str,
    file_id: &str,
    symbols: &HashMap<String, Vec<String>>,
    graph: &mut KnowledgeGraph,
) {
    if node.kind() == "call_expression"
        && graph.nodes.len() + graph.edges.len() < MAX_GRAPH_ITEMS
        && let Some(function) = child_text(node, "function", source)
    {
        let name = function
            .rsplit(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
            .find(|part| !part.is_empty())
            .unwrap_or_default();
        if let Some(targets) = symbols.get(name).filter(|targets| targets.len() == 1) {
            let source_id = nearest_declaration(node, source, grammar, path)
                .unwrap_or_else(|| file_id.to_owned());
            graph.edges.push(GraphEdge {
                source: source_id,
                target: targets[0].clone(),
                kind: "calls".to_owned(),
            });
        }
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_calls(child, source, grammar, path, file_id, symbols, graph);
        if graph.nodes.len() + graph.edges.len() >= MAX_GRAPH_ITEMS {
            return;
        }
    }
}

fn nearest_declaration(
    node: Node<'_>,
    source: &[u8],
    grammar: Grammar,
    path: &str,
) -> Option<String> {
    let mut ancestor = node.parent();
    while let Some(current) = ancestor {
        if declaration_kind(grammar, current.kind()) {
            let name = child_text(current, "name", source)?;
            return Some(format!(
                "symbol:{path}:{}:{name}",
                current.start_position().row + 1
            ));
        }
        ancestor = current.parent();
    }
    None
}
