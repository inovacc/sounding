//! Read-only GitHub API access through the authenticated GitHub CLI (`gh`).
//!
//! Only fixed GET endpoints are exposed. Repository names come from Sounding's
//! index; user or model input is never treated as a shell command or API path.

use std::path::Path;
use std::process::{Command, Output};

use serde_json::{Value, json};

const MAX_ITEMS: usize = 20;
const MAX_BODY_CHARS: usize = 1200;

/// An indexed local repository that may be selected or queried remotely.
#[derive(Clone)]
pub(crate) struct IndexedRepository {
    pub(crate) id: i64,
    pub(crate) name: String,
    pub(crate) root: String,
    pub(crate) branch: Option<String>,
}

/// Public, path-free identity passed to Lumi.
pub(crate) fn list(repositories: &[IndexedRepository]) -> Value {
    Value::Array(
        repositories
            .iter()
            .map(|repo| {
                json!({
                    "id": repo.id,
                    "name": repo.name,
                    "branch": repo.branch,
                })
            })
            .collect(),
    )
}

/// Chooses a unique indexed repository by numeric id or case-insensitive name.
pub(crate) fn resolve<'a>(
    repositories: &'a [IndexedRepository],
    wanted: &Value,
) -> Result<&'a IndexedRepository, String> {
    let key = match wanted {
        Value::String(value) => value.trim().to_owned(),
        Value::Number(value) => value.to_string(),
        _ => return Err("Falta el repositorio en la lista de Sounding.".to_owned()),
    };
    let mut matches = repositories
        .iter()
        .filter(|repo| repo.name.eq_ignore_ascii_case(&key) || repo.id.to_string() == key);
    let first = matches
        .next()
        .ok_or_else(|| format!("El repositorio «{key}» no está en el índice de Sounding."))?;
    if matches.next().is_some() {
        return Err(format!(
            "Hay varios repositorios llamados «{key}»; usa el id que da list_repositories."
        ));
    }
    Ok(first)
}

pub(crate) fn pull_requests(repo: &IndexedRepository, state: &str) -> Result<Value, String> {
    let state = checked_state(state)?;
    let full_name = remote_name(&repo.root)?;
    let result = api(
        &repo.root,
        &format!("repos/{full_name}/pulls"),
        &[("state", state), ("per_page", "30")],
    )?;
    Ok(compact_list(
        result,
        &[
            "number",
            "title",
            "state",
            "html_url",
            "user",
            "created_at",
            "updated_at",
            "draft",
            "comments",
            "review_comments",
            "head",
            "base",
        ],
    ))
}

pub(crate) fn issues(repo: &IndexedRepository, state: &str) -> Result<Value, String> {
    let state = checked_state(state)?;
    let full_name = remote_name(&repo.root)?;
    let result = api(
        &repo.root,
        &format!("repos/{full_name}/issues"),
        &[("state", state), ("per_page", "30")],
    )?;
    let items = result
        .as_array()
        .ok_or_else(|| "GitHub devolvió un formato de issues inesperado.".to_owned())?;
    let issues: Vec<Value> = items
        .iter()
        .filter(|item| item.get("pull_request").is_none())
        .take(MAX_ITEMS)
        .map(|item| {
            compact_item(
                item,
                &[
                    "number",
                    "title",
                    "state",
                    "html_url",
                    "user",
                    "created_at",
                    "updated_at",
                    "comments",
                    "labels",
                ],
            )
        })
        .collect();
    Ok(json!({ "items": issues, "truncated": items.len() > MAX_ITEMS }))
}

pub(crate) fn issue_comments(repo: &IndexedRepository, number: u64) -> Result<Value, String> {
    let full_name = remote_name(&repo.root)?;
    let result = api(
        &repo.root,
        &format!("repos/{full_name}/issues/{number}/comments"),
        &[("per_page", "30")],
    )?;
    Ok(compact_list(
        result,
        &["id", "body", "html_url", "created_at", "user"],
    ))
}

pub(crate) fn pull_request_comments(
    repo: &IndexedRepository,
    number: u64,
) -> Result<Value, String> {
    let full_name = remote_name(&repo.root)?;
    let conversation = api(
        &repo.root,
        &format!("repos/{full_name}/issues/{number}/comments"),
        &[("per_page", "30")],
    )?;
    let reviews = api(
        &repo.root,
        &format!("repos/{full_name}/pulls/{number}/reviews"),
        &[("per_page", "30")],
    )?;
    let inline = api(
        &repo.root,
        &format!("repos/{full_name}/pulls/{number}/comments"),
        &[("per_page", "30")],
    )?;
    Ok(json!({
        "conversation": compact_list(conversation, &["id", "body", "html_url", "created_at", "user"]),
        "reviews": compact_list(reviews, &["id", "body", "state", "html_url", "submitted_at", "user"]),
        "inline": compact_list(inline, &["id", "body", "html_url", "created_at", "user", "path", "line", "in_reply_to_id"]),
    }))
}

fn checked_state(state: &str) -> Result<&'static str, String> {
    match state {
        "open" => Ok("open"),
        "closed" => Ok("closed"),
        "all" => Ok("all"),
        _ => Err("El estado debe ser open, closed o all.".to_owned()),
    }
}

fn remote_name(root: &str) -> Result<String, String> {
    let output = run_gh(
        Path::new(root),
        &[
            "repo",
            "view",
            "--json",
            "nameWithOwner",
            "--jq",
            ".nameWithOwner",
        ],
    )?;
    let full_name = String::from_utf8(output.stdout)
        .map_err(|_| "gh devolvió un nombre de repositorio ilegible.".to_owned())?;
    let full_name = full_name.trim();
    let mut pieces = full_name.split('/');
    let owner = pieces.next().unwrap_or_default();
    let name = pieces.next().unwrap_or_default();
    let valid = |value: &str| {
        !value.is_empty()
            && value.len() <= 100
            && value
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
            && value != "."
            && value != ".."
    };
    if pieces.next().is_some() || !valid(owner) || !valid(name) {
        return Err("El remoto no identifica un repositorio válido de GitHub.".to_owned());
    }
    Ok(format!("{owner}/{name}"))
}

fn api(root: &str, endpoint: &str, fields: &[(&str, &str)]) -> Result<Value, String> {
    let mut args = vec!["api", "--method", "GET", endpoint];
    let encoded_fields: Vec<String> = fields
        .iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect();
    for field in &encoded_fields {
        args.push("-f");
        args.push(field);
    }
    let output = run_gh(Path::new(root), &args)?;
    serde_json::from_slice(&output.stdout)
        .map_err(|_| "No se pudo interpretar la respuesta de la API de GitHub.".to_owned())
}

fn run_gh(root: &Path, args: &[&str]) -> Result<Output, String> {
    let output = Command::new("gh")
        .args(args)
        .current_dir(root)
        .output()
        .map_err(|_| {
            "No se encontró GitHub CLI (gh); instálalo y autentícate con gh auth login.".to_owned()
        })?;
    if output.status.success() {
        return Ok(output);
    }
    let status = output.status.code().unwrap_or_default();
    let detail = String::from_utf8_lossy(&output.stderr).to_ascii_lowercase();
    if detail.contains("not logged") || detail.contains("authentication") {
        return Err("GitHub CLI no está autenticado; ejecuta gh auth login.".to_owned());
    }
    if detail.contains("rate limit") {
        return Err("GitHub aplicó su límite de consultas; inténtalo más tarde.".to_owned());
    }
    Err(format!(
        "GitHub CLI no pudo completar la consulta (código {status})."
    ))
}

fn compact_list(value: Value, fields: &[&str]) -> Value {
    let items = value
        .as_array()
        .map(|items| {
            items
                .iter()
                .take(MAX_ITEMS)
                .map(|item| compact_item(item, fields))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let total = value.as_array().map_or(0, Vec::len);
    json!({ "items": items, "truncated": total > MAX_ITEMS })
}

fn compact_item(item: &Value, fields: &[&str]) -> Value {
    let mut result = serde_json::Map::new();
    for field in fields {
        if let Some(value) = item.get(*field) {
            let value = if *field == "body" {
                value.as_str().map_or_else(
                    || value.clone(),
                    |body| json!(body.chars().take(MAX_BODY_CHARS).collect::<String>()),
                )
            } else {
                value.clone()
            };
            result.insert((*field).to_owned(), value);
        }
    }
    Value::Object(result)
}
