//! Lumi's tool catalogue in Sounding: what an agent's MCP command can ask Lumi to do inside the
//! application (Lumi spec R-14.70, the symbiosis). Every tool reads; none writes to a repository
//! or to the index, and `show` only moves what the window shows. A tool runs through the same
//! code as the window's own views and answers with names, never a folder path or an email.

use serde_json::{Value, json};
use tauri::{AppHandle, Manager};

use crate::AppState;

/// The tabs `show` can open, as the window names them.
const TABS: [&str; 7] = [
    "Historial",
    "Cambios",
    "Archivos",
    "Conocimiento",
    "Hallazgos",
    "Métricas",
    "Esfuerzo",
];

fn repo_arg() -> Value {
    json!({ "type": "string", "description": "Nombre del repositorio, tal como lo da list_repositories." })
}

/// The catalogue as MCP `tools/list` gives it: name, description and input schema.
pub(crate) fn catalogue() -> Value {
    json!([
        { "name": "list_repositories", "description": "Lista los repositorios del índice de Sounding: nombre, rama, commits y archivos.",
          "inputSchema": { "type": "object", "properties": {} } },
        { "name": "show", "description": "Muestra en la ventana de Sounding un repositorio y una de sus pestañas, para que la persona vea lo que se consulta.",
          "inputSchema": { "type": "object", "properties": { "repository": repo_arg(), "tab": { "type": "string", "enum": TABS } }, "required": ["repository"] } },
        { "name": "repository_history", "description": "Los commits más recientes de un repositorio: id corto, resumen, autor y fecha.",
          "inputSchema": { "type": "object", "properties": { "repository": repo_arg(), "limit": { "type": "integer", "minimum": 1, "maximum": 50 } }, "required": ["repository"] } },
        { "name": "repository_changes", "description": "Los cambios sin confirmar de un repositorio: archivos, estado y líneas.",
          "inputSchema": { "type": "object", "properties": { "repository": repo_arg() }, "required": ["repository"] } },
        { "name": "search", "description": "Busca en el índice commits (por su mensaje) y archivos (por su ruta) de todos los repositorios.",
          "inputSchema": { "type": "object", "properties": { "query": { "type": "string", "minLength": 1 } }, "required": ["query"] } },
        { "name": "repository_metrics", "description": "Métricas de un repositorio: commits, autores, actividad por mes, tamaño por extensión.",
          "inputSchema": { "type": "object", "properties": { "repository": repo_arg() }, "required": ["repository"] } },
        { "name": "repository_findings", "description": "Hallazgos de un repositorio: nombres que suelen guardar secretos, archivos grandes, binarios, carpetas generadas.",
          "inputSchema": { "type": "object", "properties": { "repository": repo_arg() }, "required": ["repository"] } },
        { "name": "repository_effort", "description": "La complejidad del código de un repositorio con el analizador integrado: puntuación 0-100, talla y dimensiones.",
          "inputSchema": { "type": "object", "properties": { "repository": repo_arg() }, "required": ["repository"] } },
        { "name": "github_pull_requests", "description": "Lista pull requests de un repositorio indexado en Sounding mediante GitHub API; solo lectura.",
          "inputSchema": { "type": "object", "properties": { "repository": repo_arg(), "state": { "type": "string", "enum": ["open", "closed", "all"] } }, "required": ["repository"] } },
        { "name": "github_issues", "description": "Lista issues, excluyendo pull requests, de un repositorio indexado; solo lectura.",
          "inputSchema": { "type": "object", "properties": { "repository": repo_arg(), "state": { "type": "string", "enum": ["open", "closed", "all"] } }, "required": ["repository"] } },
        { "name": "github_issue_comments", "description": "Lee los comentarios de una issue de GitHub; solo lectura.",
          "inputSchema": { "type": "object", "properties": { "repository": repo_arg(), "number": { "type": "integer", "minimum": 1 } }, "required": ["repository", "number"] } },
        { "name": "github_pull_request_comments", "description": "Lee comentarios de conversación, reviews y comentarios en línea de una pull request; solo lectura.",
          "inputSchema": { "type": "object", "properties": { "repository": repo_arg(), "number": { "type": "integer", "minimum": 1 } }, "required": ["repository", "number"] } },
        { "name": "estimate_change", "description": "El tamaño relativo de un cambio descrito en palabras: los archivos de los que trata y cuánto cuesta tocarlos.",
          "inputSchema": { "type": "object", "properties": { "repository": repo_arg(), "change": { "type": "string", "minLength": 1 } }, "required": ["repository", "change"] } },
        { "name": "search_code", "description": "Cuenta y ubica textos literales dentro de los archivos de HEAD de un repositorio (donde está algo y cuántas veces): líneas, archivos, carpetas y las primeras ubicaciones archivo:línea. Lee el repositorio en vivo; no devuelve el texto del código.",
          "inputSchema": { "type": "object", "properties": { "repository": repo_arg(), "patterns": { "type": "array", "items": { "type": "string", "minLength": 2, "maxLength": 200 }, "minItems": 1, "maxItems": 20, "description": "Textos literales de una línea (no expresiones regulares)." }, "case_sensitive": { "type": "boolean", "description": "Por defecto sí." }, "exclude_dirs": { "type": "array", "items": { "type": "string" }, "description": "Nombres de carpeta que se dejan fuera. Por defecto: node_modules, target, dist, vendor, .git." } }, "required": ["repository", "patterns"] } },
        { "name": "ask_code", "description": "Responde una pregunta en palabras sobre el código de todos los proyectos («qué aplicaciones usan base64», «dónde se hace encoding»): toma los términos de la pregunta y dice qué proyectos tienen archivos con cada uno, cuántos, en qué carpetas y los primeros archivo:línea. Lee el índice de strings (palabras enteras; «encod*» busca las que empiezan así); no devuelve el texto del código. pending dice cuántos contenidos aún no están en ese índice.",
          "inputSchema": { "type": "object", "properties": { "question": { "type": "string", "description": "La pregunta, tal como la hizo la persona." }, "terms": { "type": "array", "items": { "type": "string", "minLength": 2, "maxLength": 200 }, "maxItems": 20, "description": "Los términos exactos que buscar, en lugar de los que salen de la pregunta." }, "organization": { "type": "string", "description": "Solo los proyectos de esta organización." }, "locations": { "type": "integer", "minimum": 0, "maximum": 20, "description": "Archivos que se listan por proyecto y término. Por defecto 3." } } } },
        { "name": "map_repository", "description": "El mapa de un repositorio según el índice local: carpetas y lenguajes por tamaño, manifiestos de compilación, archivos de prueba (heurística), archivos de CI. Con patterns añade el resultado de search_code.",
          "inputSchema": { "type": "object", "properties": { "repository": repo_arg(), "patterns": { "type": "array", "items": { "type": "string", "minLength": 2, "maxLength": 200 }, "maxItems": 20 } }, "required": ["repository"] } },
        { "name": "ask_lumi", "description": "Hace una pregunta a Lumi sobre un repositorio; Lumi responde con lo que sabe de él (rama, commits recientes, cambios).",
          "inputSchema": { "type": "object", "properties": { "question": { "type": "string", "minLength": 1 }, "repository": repo_arg(), "session_id": { "type": "integer", "minimum": 1, "description": "La conversación de este agente que continúa; por defecto, la última. Cada respuesta indica su session_id." }, "new_session": { "type": "boolean", "description": "true: empieza una conversación nueva, sin historial." } }, "required": ["question"] } }
    ])
}

/// The words the window shows for a tool in the agent's session.
pub(crate) fn label(tool: &str) -> &'static str {
    match tool {
        "list_repositories" => "Listar los repositorios",
        "show" => "Mostrar en la ventana",
        "repository_history" => "Leer el historial",
        "repository_changes" => "Leer los cambios sin confirmar",
        "search" => "Buscar en el índice",
        "repository_metrics" => "Calcular las métricas",
        "repository_findings" => "Revisar los hallazgos",
        "repository_effort" => "Medir la complejidad",
        "github_pull_requests" => "Leer las pull requests de GitHub",
        "github_issues" => "Leer los issues de GitHub",
        "github_issue_comments" => "Leer comentarios del issue",
        "github_pull_request_comments" => "Leer comentarios de la pull request",
        "estimate_change" => "Estimar un cambio",
        "search_code" => "Buscar en el código",
        "ask_code" => "Preguntar al código de los proyectos",
        "map_repository" => "Mapear el repositorio",
        "ask_lumi" => "Preguntar a Lumi",
        _ => "Herramienta desconocida",
    }
}

/// The tab the window follows to for a tool, when it reads one repository.
pub(crate) fn tab_of(tool: &str, args: &Value) -> Option<String> {
    match tool {
        "show" => Some(args["tab"].as_str().unwrap_or("Historial").to_owned()),
        "repository_history" => Some("Historial".to_owned()),
        "repository_changes" => Some("Cambios".to_owned()),
        "repository_metrics" => Some("Métricas".to_owned()),
        "repository_findings" => Some("Hallazgos".to_owned()),
        "repository_effort" | "estimate_change" => Some("Esfuerzo".to_owned()),
        "github_pull_requests"
        | "github_issues"
        | "github_issue_comments"
        | "github_pull_request_comments" => Some("Historial".to_owned()),
        "search_code" | "map_repository" => Some("Archivos".to_owned()),
        _ => None,
    }
}

/// Whether `tool` is in the catalogue.
pub(crate) fn catalogued(tool: &str) -> bool {
    catalogue()
        .as_array()
        .is_some_and(|all| all.iter().any(|t| t["name"] == tool))
}

pub(crate) fn name_of(root: &str) -> String {
    std::path::Path::new(root)
        .file_name()
        .map_or_else(|| root.to_owned(), |n| n.to_string_lossy().into_owned())
}

/// The repository an argument names, by its name (case-insensitive) or its id.
///
/// # Errors
///
/// No repository argument, or none or several match.
pub(crate) fn resolve(app: &AppHandle, args: &Value) -> Result<index::RepositoryRow, String> {
    let wanted = match &args["repository"] {
        Value::String(s) => s.trim().to_owned(),
        Value::Number(n) => n.to_string(),
        _ => return Err("Falta el repositorio (argumento repository).".to_owned()),
    };
    let rows = crate::list_repositories(app.state::<AppState>())?;
    let mut hits: Vec<_> = rows
        .into_iter()
        .filter(|r| name_of(&r.root).eq_ignore_ascii_case(&wanted) || r.id.to_string() == wanted)
        .collect();
    match hits.len() {
        1 => Ok(hits.remove(0)),
        0 => Err(format!(
            "No hay ningún repositorio «{wanted}» en el índice; list_repositories da los nombres."
        )),
        _ => Err(format!(
            "Hay varios repositorios «{wanted}»; usa su id de list_repositories."
        )),
    }
}

/// Runs `tool` with `args` the way the window's own views do, with the person's clock offset.
///
/// # Errors
///
/// An unknown tool, a missing or wrong argument, or the view's own error.
pub(crate) async fn run(
    app: &AppHandle,
    tool: &str,
    args: &Value,
    utc_offset_minutes: i64,
) -> Result<Value, String> {
    run_as(app, tool, args, utc_offset_minutes, None).await
}

/// [`run`] for a command of a paired agent, `agent` being the identity the host proved (never a name the command
/// wrote): `ask_lumi` then continues that agent's one conversation session (Lumi spec R-14.71, [`crate::agent_chat`]).
/// Without an agent every `ask_lumi` is a one-off question, as the self-check asks them.
///
/// # Errors
///
/// As [`run`], and `turn.session_not_found` / `turn.session_other_context` for a `session_id` that is not the
/// agent's own.
pub(crate) async fn run_as(
    app: &AppHandle,
    tool: &str,
    args: &Value,
    utc_offset_minutes: i64,
    agent: Option<&str>,
) -> Result<Value, String> {
    let state = || app.state::<AppState>();
    let ser = |v: Result<Value, serde_json::Error>| v.map_err(|e| e.to_string());
    match tool {
        "list_repositories" => {
            let rows = crate::list_repositories(state())?;
            Ok(Value::Array(
                rows.iter()
                    .map(|r| {
                        json!({
                            "id": r.id, "name": name_of(&r.root),
                            "branch": r.head_ref.as_deref().map(|h| h.trim_start_matches("refs/heads/")),
                            "commits": r.commits, "files": r.files,
                        })
                    })
                    .collect(),
            ))
        }
        "show" => {
            let r = resolve(app, args)?;
            let tab = args["tab"].as_str().unwrap_or("Historial");
            if !TABS.contains(&tab) {
                return Err(format!("La pestaña «{tab}» no existe."));
            }
            Ok(json!({ "shown": name_of(&r.root), "tab": tab }))
        }
        "repository_history" => {
            let r = resolve(app, args)?;
            let limit = args["limit"].as_i64().unwrap_or(20).clamp(1, 50);
            let commits = crate::list_commits(state(), r.id, 0, limit)?;
            Ok(Value::Array(
                commits
                    .iter()
                    .map(|c| {
                        json!({
                            "id": &c.id[..c.id.len().min(10)], "summary": c.summary, "author": c.author_name,
                            "date": crate::lumi::local_day(c.author_time, utc_offset_minutes),
                        })
                    })
                    .collect(),
            ))
        }
        "repository_changes" => {
            let r = resolve(app, args)?;
            let d = crate::worktree_diff(state(), r.id).await?;
            Ok(json!({
                "files": d.files.iter().map(|f| json!({
                    "path": f.path, "status": f.change, "additions": f.additions, "deletions": f.deletions,
                })).collect::<Vec<_>>(),
                "truncated": d.files_truncated,
            }))
        }
        "search" => {
            let q = args["query"].as_str().unwrap_or("").to_owned();
            if q.trim().is_empty() {
                return Err("Falta lo que hay que buscar (argumento query).".to_owned());
            }
            let s = crate::search(state(), q)?;
            let rows = crate::list_repositories(state())?;
            let repo = |id: i64| {
                rows.iter()
                    .find(|r| r.id == id)
                    .map_or_else(String::new, |r| name_of(&r.root))
            };
            Ok(json!({
                "commits": s.commits.iter().take(20).map(|h| json!({
                    "repository": repo(h.repo_id), "id": &h.oid[..h.oid.len().min(10)], "summary": h.summary, "author": h.author_name,
                })).collect::<Vec<_>>(),
                "files": s.files.iter().take(20).map(|h| json!({ "repository": repo(h.repo_id), "path": h.path })).collect::<Vec<_>>(),
            }))
        }
        "repository_metrics" | "repository_findings" => {
            let r = resolve(app, args)?;
            let i = crate::repository_insights(state(), r.id, utc_offset_minutes)?;
            if tool == "repository_metrics" {
                ser(serde_json::to_value(&i.metrics))
            } else {
                ser(serde_json::to_value(&i.findings))
            }
        }
        "repository_effort" => {
            let r = resolve(app, args)?;
            let mut v = crate::repository_effort(state(), r.id).await?;
            if let Some(o) = v.as_object_mut() {
                o.remove("revision");
            }
            Ok(v)
        }
        "estimate_change" => {
            let r = resolve(app, args)?;
            let change = args["change"].as_str().unwrap_or("").to_owned();
            crate::estimate_change(state(), r.id, change, false, false, false).await
        }
        "github_pull_requests" | "github_issues" => {
            let row = resolve(app, args)?;
            let repo = github_repository(&row);
            let state = args["state"].as_str().unwrap_or("open");
            if tool == "github_pull_requests" {
                crate::github::pull_requests(&repo, state)
            } else {
                crate::github::issues(&repo, state)
            }
        }
        "github_issue_comments" | "github_pull_request_comments" => {
            let row = resolve(app, args)?;
            let repo = github_repository(&row);
            let number = args["number"]
                .as_u64()
                .ok_or_else(|| "Falta el número del issue o pull request.".to_owned())?;
            if tool == "github_issue_comments" {
                crate::github::issue_comments(&repo, number)
            } else {
                crate::github::pull_request_comments(&repo, number)
            }
        }
        "search_code" => {
            let r = resolve(app, args)?;
            search_in(&r.root, args).await
        }
        "ask_code" => ask_code(app, args),
        "map_repository" => {
            let r = resolve(app, args)?;
            let files = crate::list_files(state(), r.id)?;
            let mut map = repository_map(
                &name_of(&r.root),
                r.head_ref
                    .as_deref()
                    .map(|h| h.trim_start_matches("refs/heads/")),
                r.head.as_deref(),
                r.commits,
                &files,
            );
            if args["patterns"].is_array() {
                map["search"] = search_in(&r.root, args).await?;
            }
            Ok(map)
        }
        "ask_lumi" => {
            let question = args["question"].as_str().unwrap_or("").trim().to_owned();
            if question.is_empty() {
                return Err("Falta la pregunta (argumento question).".to_owned());
            }
            let repo_id = match &args["repository"] {
                Value::Null => None,
                // BUG-6: an id comes from the window's focus; when that repository has left the disk (moved, removed),
                // the question is still answered, without a repository, instead of failing every turn.
                Value::Number(_) => resolve(app, args).ok().map(|r| r.id),
                _ => Some(resolve(app, args)?.id),
            };
            let (requested, fresh) = session_args(args)?;
            // R-14.71: an agent's commands continue one session, keyed by the identity the host proved; the turn
            // waits for the session's earlier one (R-02.7), so its history holds that answer.
            let chat = match agent {
                Some(owner) => Some(
                    crate::agent_chat::settle(owner, requested, fresh)
                        .map_err(|(code, why)| format!("{code}: {why}"))?,
                ),
                None => None,
            };
            let lock = chat.and_then(crate::agent_chat::turn_lock);
            let _turn = match &lock {
                Some(lock) => Some(lock.lock().await),
                None => None,
            };
            let mut turns = chat.map(crate::agent_chat::history).unwrap_or_default();
            turns.push(crate::lumi::Turn {
                role: "user".to_owned(),
                content: question.clone(),
                content_blocks: Vec::new(),
            });
            let caller = match agent.and_then(|o| o.strip_prefix("session:")) {
                Some(id) => crate::effect::Caller::Session(id.to_owned()),
                None => crate::effect::Caller::Person,
            };
            let asked = crate::lumi_ask_as(
                app.clone(),
                state(),
                repo_id,
                "MCP".to_owned(),
                turns,
                utc_offset_minutes,
                None,
                caller,
            )
            .await;
            if let Some(id) = chat {
                crate::agent_chat::record(
                    id,
                    &question,
                    asked
                        .as_ref()
                        .map(|a| a.text.as_str())
                        .map_err(String::as_str),
                );
            }
            let a = asked?;
            let mut answer = json!({ "answer": a.text, "cut_short": a.cut_short });
            if let Some(id) = chat {
                answer["session_id"] = json!(id);
            }
            Ok(answer)
        }
        other => Err(format!("La herramienta «{other}» no existe en Sounding.")),
    }
}

/// An `ask_lumi` command's optional session fields: `session_id` (a whole number from 1) and `new_session`.
fn session_args(args: &Value) -> Result<(Option<u64>, bool), String> {
    let requested = match args.get("session_id") {
        None | Some(Value::Null) => None,
        Some(v) => Some(
            v.as_u64()
                .filter(|id| *id > 0)
                .ok_or("session_id es un número entero desde 1.")?,
        ),
    };
    let fresh = match args.get("new_session") {
        None | Some(Value::Null) => false,
        Some(v) => v.as_bool().ok_or("new_session es true o false.")?,
    };
    Ok((requested, fresh))
}

fn github_repository(row: &index::RepositoryRow) -> crate::github::IndexedRepository {
    crate::github::IndexedRepository {
        id: row.id,
        name: name_of(&row.root),
        root: row.root.clone(),
        branch: row
            .head_ref
            .as_deref()
            .map(|branch| branch.trim_start_matches("refs/heads/").to_owned()),
    }
}

/// `ask_code`, for an agent's command and for Lumi's own turn alike: a question in plain words (or the exact
/// terms) answered from the index of strings, for the projects under the home (`sounding ask`, `cli::strings`).
/// Projects are named `<org>/<repo>` and files by their path inside the project: no folder path of the machine, no
/// line of code.
///
/// # Errors
///
/// No question and no terms, a term that is not text, no home folder set, or no project of the index under it.
pub(crate) fn ask_code(app: &AppHandle, args: &Value) -> Result<Value, String> {
    let question = args["question"].as_str().unwrap_or("").trim().to_owned();
    let terms = match &args["terms"] {
        Value::Null => Vec::new(),
        Value::Array(list) => list
            .iter()
            .map(|v| v.as_str().map(str::to_owned))
            .collect::<Option<Vec<String>>>()
            .ok_or_else(|| "Cada término debe ser un texto.".to_owned())?,
        _ => return Err("terms es una lista de textos.".to_owned()),
    };
    if question.is_empty() && terms.is_empty() {
        return Err("Falta la pregunta (argumento question) o los términos (terms).".to_owned());
    }
    let locations = usize::try_from(args["locations"].as_u64().unwrap_or(3).min(20))
        .map_err(|e| e.to_string())?;
    let state = app.state::<AppState>();
    let home = cli::newproject::home(std::path::Path::new(&state.index_path), None)
        .map_err(|e| format!("{e:#}"))?;
    let asked = cli::ask::Ask {
        question: &question,
        terms: &terms,
        org: args["organization"].as_str(),
        locations,
        case_sensitive: false,
    };
    let idx = state
        .index
        .lock()
        .map_err(|_| "El índice no está disponible.".to_owned())?;
    let answer = cli::strings::answer(&idx, &home, false, &asked).map_err(|e| format!("{e:#}"))?;
    Ok(json!({
        "terms": answer.terms, "projects": answer.projects, "pending": answer.pending,
        "answers": answer.answers, "source_text_included": false,
    }))
}

/// Folder names left out of a code search unless the caller names its own.
const DEFAULT_EXCLUDED: [&str; 5] = ["node_modules", "target", "dist", "vendor", ".git"];

/// The `patterns` argument: 1 to 20 single-line literals of 2 to 200 characters.
fn patterns_arg(args: &Value) -> Result<Vec<String>, String> {
    let list = args["patterns"].as_array().ok_or_else(|| {
        "Faltan los patrones (argumento patterns, una lista de textos).".to_owned()
    })?;
    if list.is_empty() || list.len() > 20 {
        return Err("Pasa entre 1 y 20 patrones.".to_owned());
    }
    list.iter()
        .map(|v| {
            let s = v
                .as_str()
                .ok_or_else(|| "Cada patrón debe ser un texto.".to_owned())?;
            if !(2..=200).contains(&s.chars().count()) || s.chars().any(char::is_control) {
                return Err(
                    "Un patrón debe tener de 2 a 200 caracteres y ocupar una sola línea."
                        .to_owned(),
                );
            }
            Ok(s.to_owned())
        })
        .collect()
}

/// The `exclude_dirs` argument, or the defaults.
fn exclude_arg(args: &Value) -> Result<Vec<String>, String> {
    let Some(list) = args["exclude_dirs"].as_array() else {
        return Ok(DEFAULT_EXCLUDED.iter().map(|d| (*d).to_owned()).collect());
    };
    list.iter()
        .map(|v| match v.as_str() {
            Some(d) if !d.is_empty() && d.len() <= 100 && !d.contains(['/', '\\']) => {
                Ok(d.to_owned())
            }
            _ => Err("exclude_dirs lleva nombres de carpeta, sin barras.".to_owned()),
        })
        .collect()
}

/// Runs the literal search over HEAD of the repository at `root`, off the async runtime.
async fn search_in(root: &str, args: &Value) -> Result<Value, String> {
    let patterns = patterns_arg(args)?;
    let exclude = exclude_arg(args)?;
    let case_sensitive = args["case_sensitive"].as_bool().unwrap_or(true);
    let root = root.to_owned();
    let report = tauri::async_runtime::spawn_blocking(move || {
        let request = git::SearchRequest {
            patterns: &patterns,
            exclude_dirs: &exclude,
            case_sensitive,
        };
        git::search_literals(
            std::path::Path::new(&root),
            &request,
            git::SearchLimits::default(),
        )
    })
    .await
    .map_err(|_| "La búsqueda se interrumpió.".to_owned())?
    .map_err(|e| format!("No se pudo leer el repositorio: {e}"))?;
    serde_json::to_value(report).map_err(|e| e.to_string())
}

/// Whether a path looks like an automated test (a heuristic: folder and file-name conventions).
pub(crate) fn is_test_path(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    let (dirs, file) = lower
        .rsplit_once('/')
        .map_or(("", lower.as_str()), |(d, f)| (d, f));
    dirs.split('/')
        .any(|d| matches!(d, "test" | "tests" | "__tests__" | "spec" | "specs"))
        || [
            "test.java",
            "tests.java",
            "_test.go",
            ".test.ts",
            ".test.tsx",
            ".test.js",
            ".spec.ts",
            ".spec.js",
            "_test.py",
            "test.cs",
            "tests.cs",
        ]
        .iter()
        .any(|suffix| file.ends_with(suffix))
        || (file.starts_with("test_") && file.ends_with(".py"))
}

fn is_manifest(file: &str) -> bool {
    matches!(
        file,
        "Cargo.toml"
            | "pom.xml"
            | "build.gradle"
            | "build.gradle.kts"
            | "settings.gradle"
            | "package.json"
            | "go.mod"
            | "requirements.txt"
            | "pyproject.toml"
            | "composer.json"
            | "Gemfile"
            | "Dockerfile"
            | "docker-compose.yml"
    ) || file.ends_with(".csproj")
        || file.ends_with(".sln")
}

fn is_ci(path: &str) -> bool {
    let file = path.rsplit('/').next().unwrap_or(path);
    matches!(
        file,
        "Jenkinsfile" | ".gitlab-ci.yml" | "azure-pipelines.yml" | "bitbucket-pipelines.yml"
    ) || path.starts_with(".github/workflows/")
}

/// The map of one repository from the files the index holds: where its bytes are, by folder and by
/// language, which build manifests and test files it has. Counts and paths only.
fn repository_map(
    name: &str,
    branch: Option<&str>,
    head: Option<&str>,
    commits: i64,
    files: &[domain::FileEntry],
) -> Value {
    use std::collections::BTreeMap;
    let mut folders: BTreeMap<&str, (u64, u64)> = BTreeMap::new();
    let mut exts: BTreeMap<String, (u64, u64)> = BTreeMap::new();
    let (mut manifests, mut ci) = (Vec::new(), Vec::new());
    let mut tests: Vec<&str> = Vec::new();
    let mut total = 0u64;
    for f in files {
        total += f.size;
        let top = f.path.split_once('/').map_or(".", |(t, _)| t);
        let e = folders.entry(top).or_default();
        e.0 += 1;
        e.1 += f.size;
        let file = f.path.rsplit('/').next().unwrap_or(&f.path);
        let ext = file
            .rsplit_once('.')
            .filter(|(stem, _)| !stem.is_empty())
            .map_or_else(
                || "(sin extensión)".to_owned(),
                |(_, x)| x.to_ascii_lowercase(),
            );
        let e = exts.entry(ext).or_default();
        e.0 += 1;
        e.1 += f.size;
        if is_manifest(file) && manifests.len() < 40 {
            manifests.push(f.path.as_str());
        }
        if is_ci(&f.path) && ci.len() < 10 {
            ci.push(f.path.as_str());
        }
        if is_test_path(&f.path) {
            tests.push(f.path.as_str());
        }
    }
    let mut folder_rows: Vec<_> = folders.into_iter().collect();
    folder_rows.sort_by(|a, b| b.1.1.cmp(&a.1.1).then(a.0.cmp(b.0)));
    let mut ext_rows: Vec<_> = exts.into_iter().collect();
    ext_rows.sort_by(|a, b| b.1.1.cmp(&a.1.1).then(a.0.cmp(&b.0)));
    let mut test_folders: BTreeMap<&str, u64> = BTreeMap::new();
    for t in &tests {
        *test_folders
            .entry(t.split_once('/').map_or(".", |(top, _)| top))
            .or_default() += 1;
    }
    json!({
        "repository": name, "branch": branch, "indexed_head": head, "commits": commits,
        "files": files.len(), "bytes": total,
        "folders": folder_rows.iter().take(20).map(|(n, (f, b))| json!({ "folder": n, "files": f, "bytes": b })).collect::<Vec<_>>(),
        "languages": ext_rows.iter().take(12).map(|(x, (f, b))| json!({ "extension": x, "files": f, "bytes": b })).collect::<Vec<_>>(),
        "manifests": manifests, "ci": ci,
        "tests": { "heuristic": true, "files": tests.len(), "by_folder": test_folders, "examples": tests.iter().take(5).collect::<Vec<_>>() },
        "note": "Mapa del índice local: refleja el último escaneo (indexed_head). La búsqueda de contenido, search_code, lee HEAD en vivo.",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ask_lumi_takes_a_session_id_and_new_session_and_nothing_else_in_their_place() {
        assert_eq!(session_args(&json!({})), Ok((None, false)));
        assert_eq!(
            session_args(&json!({ "session_id": 3, "new_session": true })),
            Ok((Some(3), true))
        );
        assert_eq!(
            session_args(&json!({ "session_id": null, "new_session": null })),
            Ok((None, false))
        );
        assert!(session_args(&json!({ "session_id": "3" })).is_err());
        assert!(session_args(&json!({ "session_id": 0 })).is_err());
        assert!(session_args(&json!({ "session_id": -1 })).is_err());
        assert!(session_args(&json!({ "new_session": "yes" })).is_err());
        let tools = catalogue();
        let ask = tools
            .as_array()
            .and_then(|t| t.iter().find(|t| t["name"] == "ask_lumi"))
            .expect("ask_lumi");
        assert!(ask["inputSchema"]["properties"]["session_id"].is_object());
        assert!(ask["inputSchema"]["properties"]["new_session"].is_object());
    }

    #[test]
    fn every_catalogued_tool_has_a_label() {
        let tools = catalogue();
        let tools = tools.as_array().expect("array");
        assert!(!tools.is_empty());
        for tool in tools {
            let n = tool["name"].as_str().expect("tool name");
            assert_ne!(label(n), "Herramienta desconocida", "{n}");
        }
    }

    #[test]
    fn patterns_are_checked_and_defaults_apply() {
        assert!(patterns_arg(&json!({ "patterns": ["T_BIN", "substring(0, 6)"] })).is_ok());
        assert!(patterns_arg(&json!({})).is_err());
        assert!(patterns_arg(&json!({ "patterns": [] })).is_err());
        assert!(patterns_arg(&json!({ "patterns": ["x"] })).is_err());
        assert!(patterns_arg(&json!({ "patterns": ["a\nb"] })).is_err());
        assert_eq!(exclude_arg(&json!({})).map(|v| v.len()), Ok(5));
        assert!(exclude_arg(&json!({ "exclude_dirs": ["a/b"] })).is_err());
    }

    #[test]
    fn the_map_counts_folders_languages_manifests_and_tests() {
        let f = |p: &str, size: u64| domain::FileEntry {
            path: p.to_owned(),
            size,
            blob_id: String::new(),
        };
        let files = vec![
            f("src/main/Bin.java", 900),
            f("src/test/BinTest.java", 100),
            f("pom.xml", 50),
            f("Jenkinsfile", 10),
            f("README", 5),
        ];
        let m = repository_map("as", Some("main"), Some("abc"), 7, &files);
        assert_eq!(
            (m["files"].as_u64(), m["bytes"].as_u64()),
            (Some(5), Some(1065))
        );
        assert_eq!(
            m["folders"][0],
            json!({ "folder": "src", "files": 2, "bytes": 1000 })
        );
        assert_eq!(m["languages"][0]["extension"], "java");
        assert_eq!(m["manifests"], json!(["pom.xml"]));
        assert_eq!(m["ci"], json!(["Jenkinsfile"]));
        assert_eq!(m["tests"]["files"], 1);
        assert!(
            is_test_path("a/__tests__/x.js")
                && is_test_path("t/test_x.py")
                && !is_test_path("src/Bin.java")
        );
    }
}
