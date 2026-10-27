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
        { "name": "repository_effort", "description": "La complejidad del código de un repositorio según cargo complexity: puntuación 0-100, talla y dimensiones.",
          "inputSchema": { "type": "object", "properties": { "repository": repo_arg() }, "required": ["repository"] } },
        { "name": "estimate_change", "description": "El tamaño relativo de un cambio descrito en palabras: los archivos de los que trata y cuánto cuesta tocarlos.",
          "inputSchema": { "type": "object", "properties": { "repository": repo_arg(), "change": { "type": "string", "minLength": 1 } }, "required": ["repository", "change"] } },
        { "name": "ask_lumi", "description": "Hace una pregunta a Lumi sobre un repositorio; Lumi responde con lo que sabe de él (rama, commits recientes, cambios).",
          "inputSchema": { "type": "object", "properties": { "question": { "type": "string", "minLength": 1 }, "repository": repo_arg() }, "required": ["question"] } }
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
        "estimate_change" => "Estimar un cambio",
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
        _ => None,
    }
}

fn name_of(root: &str) -> String {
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
        "ask_lumi" => {
            let question = args["question"].as_str().unwrap_or("").trim().to_owned();
            if question.is_empty() {
                return Err("Falta la pregunta (argumento question).".to_owned());
            }
            let repo_id = if args["repository"].is_null() {
                None
            } else {
                Some(resolve(app, args)?.id)
            };
            let turns = vec![crate::lumi::Turn {
                role: "user".to_owned(),
                content: question,
            }];
            let a = crate::lumi_ask(state(), repo_id, turns, utc_offset_minutes, None).await?;
            Ok(json!({ "answer": a.text, "cut_short": a.cut_short }))
        }
        other => Err(format!("La herramienta «{other}» no existe en Sounding.")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_catalogued_tool_has_a_label() {
        let tools = catalogue();
        let names: Vec<&str> = tools
            .as_array()
            .expect("array")
            .iter()
            .filter_map(|t| t["name"].as_str())
            .collect();
        assert_eq!(names.len(), 10);
        for n in names {
            assert_ne!(label(n), "Herramienta desconocida", "{n}");
        }
    }
}
