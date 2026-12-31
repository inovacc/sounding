//! Tauri host: a thin IPC surface over the index and the read-only git reader.
//! Every repository path the webview can read comes from the index; the one
//! path the webview supplies is the folder the person picks to scan, and a scan
//! only reads it (git is opened read-only) and records it in the index.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod activity;
mod agent_chat;
mod agents;
mod audit;
mod bridge;
mod capture;
mod console;
mod effect;
mod effort;
mod evidence_tools;
mod github;
mod kb;
mod knowledge;
mod lumi;
mod move_review;
mod net_config;
mod organize_tools;
mod organize_view;
mod original_views;
mod pairing;
mod pin;
mod scopes;
mod self_update;
mod selfcheck;
mod sessions;
mod splash;
mod tools;
mod ua_ai;

use splash::{main_ready, splash_installing, splash_ready};

use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use domain::{CommitDiff, CommitInfo, FileEntry, WorktreeDiff};
use index::{CommitHit, FileHit, Index, RepositoryRow};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;

struct AppState {
    pub(crate) index: Mutex<Index>,
    index_path: String,
}

/// The error and its causes on one line, for display in the UI.
fn report(e: &dyn Error) -> String {
    let mut s = e.to_string();
    let mut cur = e.source();
    while let Some(c) = cur {
        s.push_str(": ");
        s.push_str(&c.to_string());
        cur = c.source();
    }
    s
}

fn with_index<T>(
    state: &AppState,
    f: impl FnOnce(&Index) -> Result<T, index::IndexError>,
) -> Result<T, String> {
    let idx = state
        .index
        .lock()
        .map_err(|_| "index lock poisoned".to_owned())?;
    f(&idx).map_err(|e| report(&e))
}

fn requested_bug_id(turns: &[lumi::Turn]) -> Option<String> {
    let prompt = turns
        .last()
        .filter(|turn| turn.role == "user")?
        .content
        .to_ascii_uppercase();
    let start = prompt.find("BUG-")? + 4;
    let digits: String = prompt[start..]
        .chars()
        .take_while(char::is_ascii_digit)
        .take(6)
        .collect();
    (digits.len() >= 3).then(|| format!("BUG-{digits}"))
}

/// Reads one matching issue entry from the selected repository's indexed HEAD.
/// The document body stays on this machine and is returned directly to the Lumi panel.
async fn local_bug_answer(
    state: &AppState,
    repo_id: i64,
    bug_id: String,
) -> Result<Option<lumi::Answer>, String> {
    let (root, files) = with_index(state, |idx| {
        Ok((idx.repository_root(repo_id)?, idx.files(repo_id)?))
    })?;
    let heading_id = bug_id.clone();
    let found = tauri::async_runtime::spawn_blocking(
        move || -> Result<Option<(String, String, bool)>, String> {
            let doc = files
                .iter()
                .find(|file| file.path == "docs/BUGS.md")
                .or_else(|| files.iter().find(|file| file.path == "BUGS.md"));
            let Some(doc) = doc else {
                return Ok(None);
            };
            let Some(markdown) = git::blob_text(Path::new(&root), &doc.blob_id, 512 * 1024)
                .map_err(|e| report(&e))?
            else {
                return Ok(None);
            };
            let lines: Vec<&str> = markdown.lines().collect();
            let heading = format!("## {heading_id}");
            let Some(start) = lines.iter().position(|line| line.starts_with(&heading)) else {
                return Ok(None);
            };
            let end = lines
                .iter()
                .enumerate()
                .skip(start + 1)
                .find_map(|(index, line)| line.starts_with("## ").then_some(index))
                .unwrap_or(lines.len());
            let mut section = lines[start..end].join("\n");
            let truncated = section.chars().count() > 6_000;
            if truncated {
                section = section.chars().take(6_000).collect();
            }
            Ok(Some((doc.path.clone(), section, truncated)))
        },
    )
    .await
    .map_err(|e| report(&e))??;

    Ok(found.map(|(path, section, truncated)| lumi::Answer {
        text: format!("{section}\n\nFuente: `{path}` en el HEAD indexado. Este detalle se leyó localmente; no se envió a la plataforma.{ending}", ending = if truncated { "\n\n(Entrada recortada por longitud.)" } else { "" }),
        prompt_tokens: 0,
        completion_tokens: 0,
        cut_short: truncated,
        selected_repo_id: None,
        organization_view: None,
        activities: vec![format!("Lumi leyó {bug_id} desde el HEAD local")],
    }))
}

#[tauri::command]
fn index_location(state: State<'_, AppState>) -> String {
    state.index_path.clone()
}

#[tauri::command]
fn repository_destination(state: State<'_, AppState>) -> Result<Option<String>, String> {
    with_index(&state, |idx| idx.setting(index::SETTING_DESTINATION))
}

/// The person's two folders of repositories: where every repository lives (`<carpeta>\<org>\<repo>`, Organizar's
/// destination) and where the repositories in use live (`B:\platform`). A copy under either is the canonical one.
#[derive(Serialize)]
struct RepositoryFolders {
    repositories: Option<String>,
    workspace: Option<String>,
}

#[tauri::command]
fn repository_folders(state: State<'_, AppState>) -> Result<RepositoryFolders, String> {
    with_index(&state, |idx| {
        Ok(RepositoryFolders {
            repositories: idx.setting(index::SETTING_DESTINATION)?,
            workspace: idx.setting(index::SETTING_WORKSPACE)?,
        })
    })
}

/// The same folder however it is written: either slash, repeated separators, any case, no trailing separator. Built
/// from `Path::components`, which collapses separators; `.` and `..` are refused before this is compared.
fn folder_key(folder: &str) -> String {
    std::path::Path::new(&folder.replace('/', "\\"))
        .components()
        .filter(|c| !matches!(c, std::path::Component::RootDir))
        .map(|c| c.as_os_str().to_string_lossy().to_lowercase())
        .collect::<Vec<_>>()
        .join("\\")
}

/// A folder written in the one plain form Windows resolves to itself: a drive letter, `:`, a separator, and steps
/// that are not empty-of-name, do not end in `.` or a space (Windows drops those: `project.` is `project`, and `.`
/// and `..` are steps), with no `\\?\` or UNC prefix. Organizar compares paths as written, so any other spelling of
/// a folder could hide where it really is (Codex review of PR #34: `..`, `.`, `\\`, `project.`, `\\?\`).
fn plain_windows_folder(folder: &str) -> bool {
    let bytes = folder.as_bytes();
    bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && matches!(bytes[2], b'\\' | b'/')
        && folder[3..]
            .split(['\\', '/'])
            .filter(|step| !step.is_empty())
            .all(|step| !step.ends_with('.') && !step.ends_with(' '))
}

/// Each non-empty folder is in the plain form of [`plain_windows_folder`], and the two are not the same folder. The
/// folder of every repository is where Organizar writes, so it may not be, or be inside, a repository the index reads
/// (`indexed_roots`); the working folder is only read, and may itself be a repository (B:\platform is one), but a
/// working folder inside a repository is not created there: it must already exist (`exists`).
///
/// Answers both folders in the one spelling that is saved: drive letter upper-case, `\` between steps, no repeated or
/// trailing separator; so the plan's own check and the canonical-copy preference compare the same string.
fn check_repository_folders(
    repositories: &str,
    workspace: &str,
    indexed_roots: &[String],
    exists: impl Fn(&str) -> bool,
) -> Result<(String, String), String> {
    let mut plain = Vec::new();
    for folder in [repositories, workspace] {
        if folder.is_empty() {
            plain.push(String::new());
            continue;
        }
        if !plain_windows_folder(folder) {
            return Err(format!(
                "{folder} no es una ruta completa en su forma simple: unidad y carpetas, sin «.» ni «..», sin un punto o espacio al final de una carpeta y sin \\\\?\\."
            ));
        }
        let steps: Vec<&str> = folder[3..]
            .split(['\\', '/'])
            .filter(|s| !s.is_empty())
            .collect();
        plain.push(format!(
            "{}:\\{}",
            folder[..1].to_ascii_uppercase(),
            steps.join("\\")
        ));
    }
    let (repositories, workspace) = (plain[0].clone(), plain[1].clone());
    if !repositories.is_empty() && folder_key(&repositories) == folder_key(&workspace) {
        return Err("Las dos carpetas deben ser distintas.".to_owned());
    }
    let inside = |folder: &str| {
        let key = folder_key(folder);
        indexed_roots
            .iter()
            .find(|root| {
                let root = folder_key(root);
                key == root || key.starts_with(&format!("{root}\\"))
            })
            .cloned()
    };
    if !repositories.is_empty()
        && let Some(root) = inside(&repositories)
    {
        return Err(format!(
            "{repositories} está dentro del repositorio indexado {root}: Organizar escribe en esa carpeta, elige una fuera de cualquier repositorio."
        ));
    }
    if !workspace.is_empty()
        && !exists(&workspace)
        && let Some(root) = inside(&workspace)
    {
        return Err(format!(
            "{workspace} no existe y está dentro del repositorio indexado {root}: Sounding no crea carpetas dentro de un repositorio."
        ));
    }
    Ok((repositories, workspace))
}

/// `folder` as the disk resolves it: its deepest existing ancestor canonicalized (junctions and links followed), the
/// missing steps after it appended, in the plain `D:\…` form (no `\\?\`). `None` when no ancestor can be resolved.
fn real_folder(folder: &str) -> Option<String> {
    let path = std::path::Path::new(folder);
    let mut rest = Vec::new();
    let mut at = Some(path);
    while let Some(p) = at {
        if let Ok(real) = std::fs::canonicalize(p) {
            let mut real = real.to_string_lossy().into_owned();
            if let Some(plain) = real.strip_prefix(r"\\?\") {
                real = plain.to_owned();
            }
            for step in rest.iter().rev() {
                real = format!("{}\\{step}", real.trim_end_matches('\\'));
            }
            return Some(real);
        }
        rest.push(p.file_name()?.to_string_lossy().into_owned());
        at = p.parent();
    }
    None
}

// The one predicate for "this folder is inside a Git tree" lives in the organize crate (`organize::git_tree_holding`),
// shared with the plan and apply checks that refuse to write inside another repository.
use organize::git_tree_holding;

/// Saves both folders (an empty one is cleared). Each must be an absolute path; a folder that does not exist yet is
/// created (operator, 2026-12-03: «quiero que crees una carpeta»). Creating an empty folder overwrites nothing.
#[tauri::command]
fn set_repository_folders(
    state: State<'_, AppState>,
    repositories: String,
    workspace: String,
) -> Result<RepositoryFolders, String> {
    let (repositories, workspace) = (repositories.trim(), workspace.trim());
    let roots = with_index(&state, |idx| {
        Ok(idx
            .repositories()?
            .into_iter()
            .map(|r| r.root)
            .collect::<Vec<_>>())
    })?;
    let (repositories, workspace) =
        check_repository_folders(repositories, workspace, &roots, |f| {
            std::path::Path::new(f).is_dir()
        })?;
    // The same check on the folders as the disk resolves them: a junction or a link on the way (`D:\alias` pointing at
    // an indexed repository) would otherwise slip past the comparison of spellings (Codex review of PR #34).
    let real_roots: Vec<String> = roots.iter().filter_map(|r| real_folder(r)).collect();
    let real = |f: &str| {
        if f.is_empty() {
            String::new()
        } else {
            real_folder(f).unwrap_or_else(|| f.to_owned())
        }
    };
    // What is saved is the resolved folder, so Organizar's canonical-copy preference and the plan compare the folder the
    // index scanned, not a junction's name for it.
    let (repositories, workspace) =
        check_repository_folders(&real(&repositories), &real(&workspace), &real_roots, |f| {
            std::path::Path::new(f).is_dir()
        })?;
    // A Git tree the index does not hold yet is still a repository: the folder of every repository is never in one, and
    // the working folder is not created in one (it may itself be one) (Codex review of PR #34).
    if let Some(tree) = git_tree_holding(&repositories) {
        return Err(format!(
            "{repositories} está dentro del repositorio {tree}: Organizar escribe en esa carpeta, elige una fuera de cualquier repositorio."
        ));
    }
    if !workspace.is_empty()
        && !std::path::Path::new(&workspace).is_dir()
        && let Some(tree) = git_tree_holding(&workspace)
    {
        return Err(format!(
            "{workspace} no existe y está dentro del repositorio {tree}: Sounding no crea carpetas dentro de un repositorio."
        ));
    }
    // Both are valid before either is created, so a refused save leaves nothing behind: a path that exists and is not a
    // folder is refused here, and a creation that still fails says which folder the save did create (Codex review of
    // PR #34, pass 27).
    for folder in [&repositories, &workspace]
        .into_iter()
        .filter(|f| !f.is_empty())
    {
        let path = std::path::Path::new(folder.as_str());
        if path.exists() && !path.is_dir() {
            return Err(format!("{folder} existe y no es una carpeta."));
        }
    }
    // What a creation may leave is the first missing folder of its path and what is below it (`create_dir_all` can stop
    // partway), so that is what a failure names (Codex review of PR #34, pass 28).
    let first_missing = |folder: &str| {
        std::path::Path::new(folder)
            .ancestors()
            .take_while(|a| !a.exists())
            .last()
            .map(|a| a.to_string_lossy().into_owned())
    };
    let mut touched: Vec<String> = Vec::new();
    for folder in [&repositories, &workspace]
        .into_iter()
        .filter(|f| !f.is_empty())
    {
        let top = first_missing(folder);
        let result = std::fs::create_dir_all(folder);
        touched.extend(top.filter(|t| std::path::Path::new(t).exists()).map(|t| {
            if folder_key(&t) == folder_key(folder) {
                t
            } else {
                format!("{t} (hasta {folder})")
            }
        }));
        if let Err(e) = result {
            let left = if touched.is_empty() {
                String::new()
            } else {
                format!(
                    " Pueden haber quedado carpetas nuevas en {}.",
                    touched.join(" y ")
                )
            };
            return Err(format!(
                "No se pudo crear {folder}: {e}.{left} No se guardó ninguna carpeta."
            ));
        }
    }
    // Both folders in one transaction, and the answer is what was written: no read after the write can fail and leave
    // the window unsure which folders are saved (Codex review of PR #34, pass 23).
    with_index(&state, |idx| {
        idx.set_settings(&[
            (index::SETTING_DESTINATION, &repositories),
            (index::SETTING_WORKSPACE, &workspace),
        ])
    })
    .map_err(|e| {
        let left = if touched.is_empty() {
            String::new()
        } else {
            format!(" Se crearon {}.", touched.join(" y "))
        };
        format!("No se guardaron las carpetas: {e}.{left}")
    })?;
    let saved = |f: String| (!f.is_empty()).then_some(f);
    Ok(RepositoryFolders {
        repositories: saved(repositories),
        workspace: saved(workspace),
    })
}

#[tauri::command]
fn add_github_organization(
    state: State<'_, AppState>,
    organization: String,
) -> Result<String, String> {
    let mut idx = state
        .index
        .lock()
        .map_err(|_| "No se pudo acceder al índice local.".to_owned())?;
    let dest = cli::repocmd::destination(&idx, None).map_err(|e| format!("{e:#}"))?;
    cli::repocmd::add_organization(&mut idx, &organization, &dest).map_err(|e| format!("{e:#}"))
}

/// The latest `limit` upload rows (at most 500), newest first: what left for the platform, as evidence only.
#[tauri::command]
fn upload_rows(state: State<'_, AppState>, limit: i64) -> Result<Vec<index::UploadRow>, String> {
    with_index(&state, |idx| idx.uploads(limit.clamp(1, 500)))
}

/// The person's own organizations and the root each lives under (`org`, `root`), from the index: the window marks
/// `<root>\<org>\<repo>` canonical with them instead of a list in its code (operator, 2026-11-14).
#[tauri::command]
fn organize_homes(state: State<'_, AppState>) -> Result<Vec<(String, String)>, String> {
    with_index(&state, Index::homes)
}

/// One organization of the index for Configuración: how many indexed repositories have it in their origin, and the
/// root it lives under when it has its own (`None`: the folder of every repository).
#[derive(Debug, Clone, serde::Serialize)]
struct OrganizationArea {
    org: String,
    repositories: usize,
    home: Option<String>,
}

/// Every organization the index's origins name, with its home (operator, 2026-12-03: «mueve esta organización para la
/// otra área»).
fn organization_areas_of(idx: &Index) -> Result<Vec<OrganizationArea>, String> {
    let homes = idx.homes().map_err(|e| report(&e))?;
    let mut counts = std::collections::BTreeMap::<String, usize>::new();
    for row in idx.repositories().map_err(|e| report(&e))? {
        // The organization as Organizar reads it, from the origin URL itself (Codex review of PR #34, pass 42).
        let org = row
            .origin
            .as_deref()
            .and_then(organize::normalize_origin)
            .map(|o| o.org)
            .filter(|o| !o.is_empty());
        if let Some(org) = org.as_deref() {
            *counts.entry(org.to_owned()).or_default() += 1;
        }
    }
    Ok(counts
        .into_iter()
        .map(|(org, repositories)| OrganizationArea {
            home: homes
                .iter()
                .find(|(o, _)| o.eq_ignore_ascii_case(&org))
                .map(|(_, r)| r.clone()),
            org,
            repositories,
        })
        .collect())
}

#[tauri::command]
fn organization_areas(state: State<'_, AppState>) -> Result<Vec<OrganizationArea>, String> {
    with_index(&state, |idx| Ok(organization_areas_of(idx)))?
}

/// Puts `org` in one of the two saved folders: the working folder makes it its home; the folder of every repository
/// (or an empty `root`) removes its home. Any other root is refused here (Lumi's `organize_set_home` still takes one).
/// Only where Organizar plans it changes: nothing moves until Aplicar.
#[tauri::command]
fn set_organization_area(
    state: State<'_, AppState>,
    org: String,
    root: String,
) -> Result<Vec<OrganizationArea>, String> {
    let (org, root) = (org.trim().to_lowercase(), root.trim().to_owned());
    if org.is_empty() {
        return Err("Falta la organización.".to_owned());
    }
    with_index(&state, |idx| {
        let workspace = idx.setting(index::SETTING_WORKSPACE)?.unwrap_or_default();
        let destination = idx.setting(index::SETTING_DESTINATION)?.unwrap_or_default();
        let home = if root.is_empty()
            || (!destination.is_empty() && folder_key(&root) == folder_key(&destination))
        {
            String::new()
        } else if !workspace.is_empty() && folder_key(&root) == folder_key(&workspace) {
            // A home is where Organizar writes: the working folder may itself be a repository (B:\platform is one),
            // but not sit inside another one, indexed or not (Codex review of PR #34, pass 15).
            let key = folder_key(&workspace);
            let inside_indexed = idx.repositories()?.into_iter().find(|r| {
                let root = folder_key(&r.root);
                key.starts_with(&format!("{root}\\"))
            });
            let inside_tree = std::path::Path::new(&workspace)
                .parent()
                .and_then(|p| git_tree_holding(&p.to_string_lossy()));
            // The folder itself may hold a working tree (`.git`), never be a bare repository: its root is Git's own data.
            let w = std::path::Path::new(&workspace);
            if !w.join(".git").exists()
                && w.join("HEAD").is_file()
                && w.join("objects").is_dir()
                && w.join("refs").is_dir()
            {
                return Ok(Err(format!(
                    "{workspace} es un repositorio sin árbol de trabajo (bare): Organizar no escribe dentro de él."
                )));
            }
            if let Some(tree) = inside_indexed.map(|r| r.root).or(inside_tree) {
                return Ok(Err(format!(
                    "{workspace} está dentro del repositorio {tree}: Organizar escribiría ahí. Elige como carpeta de trabajo una que no esté dentro de otro repositorio."
                )));
            }
            workspace
        } else {
            return Ok(Err(format!(
                "{root} no es ninguna de las dos carpetas guardadas en Configuración."
            )));
        };
        idx.set_homes(&home, std::slice::from_ref(&org))?;
        Ok(organization_areas_of(idx))
    })?
}

#[tauri::command]
fn list_repositories(state: State<'_, AppState>) -> Result<Vec<RepositoryRow>, String> {
    // A folder moved or removed since it was indexed is not listed: its repository, if it still exists, is listed
    // where it is now (operator, 2026-11-13: D:\Github and the mirror moved under D:\repos\_origen).
    let rows = with_index(&state, Index::repositories)?;
    Ok(rows
        .into_iter()
        .filter(|r| Path::new(&r.root).exists())
        .collect())
}

#[derive(Serialize)]
struct GitHubRemoteRow {
    repo_id: i64,
    owner: Option<String>,
    name: Option<String>,
}

/// Reads GitHub owner/name from each indexed repository's local remotes; no network calls.
#[tauri::command]
async fn github_remote_repositories(
    state: State<'_, AppState>,
) -> Result<Vec<GitHubRemoteRow>, String> {
    let repos = with_index(&state, |idx| {
        Ok(idx
            .repositories()?
            .into_iter()
            .map(|repo| (repo.id, repo.root))
            .collect::<Vec<_>>())
    })?;
    tauri::async_runtime::spawn_blocking(move || {
        repos
            .into_iter()
            .map(|(repo_id, root)| {
                let remote = git::github_repository(Path::new(&root)).ok().flatten();
                GitHubRemoteRow {
                    repo_id,
                    owner: remote.as_ref().map(|remote| remote.owner.clone()),
                    name: remote.map(|remote| remote.name),
                }
            })
            .collect()
    })
    .await
    .map_err(|e| report(&e))
}

#[tauri::command]
fn list_commits(
    state: State<'_, AppState>,
    repo_id: i64,
    offset: i64,
    limit: i64,
) -> Result<Vec<CommitInfo>, String> {
    let limit = limit.clamp(1, 500);
    with_index(&state, |idx| idx.commits(repo_id, offset.max(0), limit))
}

#[tauri::command]
async fn commit_diff(
    state: State<'_, AppState>,
    repo_id: i64,
    commit: String,
) -> Result<CommitDiff, String> {
    let root = with_index(&state, |idx| idx.repository_root(repo_id))?;
    tauri::async_runtime::spawn_blocking(move || {
        git::commit_diff(Path::new(&root), &commit, git::DiffLimits::default())
    })
    .await
    .map_err(|e| report(&e))?
    .map_err(|e| report(&e))
}

/// The changes of an indexed repository from `base` to `commit` (Understand Anything's Diff over a chosen range).
#[tauri::command]
async fn range_diff(
    state: State<'_, AppState>,
    repo_id: i64,
    base: String,
    commit: String,
) -> Result<CommitDiff, String> {
    let root = with_index(&state, |idx| idx.repository_root(repo_id))?;
    tauri::async_runtime::spawn_blocking(move || {
        git::range_diff(
            Path::new(&root),
            Some(&base),
            &commit,
            git::DiffLimits::default(),
        )
    })
    .await
    .map_err(|e| report(&e))?
    .map_err(|e| report(&e))
}

/// Uncommitted changes of an indexed repository, read from its working tree now.
#[tauri::command]
async fn worktree_diff(state: State<'_, AppState>, repo_id: i64) -> Result<WorktreeDiff, String> {
    let root = with_index(&state, |idx| idx.repository_root(repo_id))?;
    tauri::async_runtime::spawn_blocking(move || {
        git::worktree_diff(Path::new(&root), git::DiffLimits::default())
    })
    .await
    .map_err(|e| report(&e))?
    .map_err(|e| report(&e))
}

fn repository_by_name(state: &AppState, name: &str) -> Result<String, String> {
    let needle = name.to_lowercase();
    let rows = with_index(state, |idx| idx.repositories())?;
    let mut found = rows.into_iter().filter(|r| {
        Path::new(&r.root)
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.to_lowercase() == needle)
    });
    let root = found
        .next()
        .ok_or_else(|| format!("No encuentro el repositorio «{name}» en el índice."))?
        .root;
    if found.next().is_some() {
        return Err(format!(
            "Hay más de un repositorio llamado «{name}»; usa un nombre único."
        ));
    }
    Ok(root)
}

#[tauri::command]
fn list_worktrees(state: State<'_, AppState>, repo: String) -> Result<String, String> {
    let root = repository_by_name(&state, &repo)?;
    let git_repo =
        project::worktree::main_repository(Path::new(&root)).map_err(|e| e.to_string())?;
    let rows = project::worktree::list(&git_repo).map_err(|e| e.to_string())?;
    serde_json::to_string_pretty(&rows).map_err(|e| e.to_string())
}

#[tauri::command]
fn create_worktree(
    state: State<'_, AppState>,
    repo: String,
    name: String,
) -> Result<String, String> {
    let root = repository_by_name(&state, &repo)?;
    let home =
        cli::newproject::home(Path::new(&state.index_path), None).map_err(|e| e.to_string())?;
    let git_repo =
        project::worktree::main_repository(Path::new(&root)).map_err(|e| e.to_string())?;
    let created = project::worktree::start(
        &git_repo,
        &name,
        None,
        &project::worktree::worktrees_root(&home),
    )
    .map_err(|e| e.to_string())?;
    serde_json::to_string_pretty(&created).map_err(|e| e.to_string())
}

#[tauri::command]
fn remove_worktree(state: State<'_, AppState>, name: String) -> Result<String, String> {
    let rows = with_index(&state, |idx| idx.repositories())?;
    let mut roots = Vec::<PathBuf>::new();
    for row in rows {
        let Ok(repo) = project::worktree::main_repository(Path::new(&row.root)) else {
            continue;
        };
        let Some(root) = repo.workdir().map(Path::to_path_buf) else {
            continue;
        };
        if roots.iter().any(|p| p == &root) {
            continue;
        }
        if project::worktree::list(&repo)
            .map_err(|e| e.to_string())?
            .iter()
            .any(|f| project::worktree::matches_name(f, &name))
        {
            roots.push(root);
        }
    }
    if roots.len() != 1 {
        return Err(format!(
            "Se encontraron {} worktrees llamados «{name}»; usa un nombre de carpeta único.",
            roots.len()
        ));
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX));
    let result =
        project::janitor::finish_named(&roots[0], &name, now).map_err(|e| e.to_string())?;
    serde_json::to_string_pretty(&result).map_err(|e| e.to_string())
}

#[tauri::command]
fn list_files(state: State<'_, AppState>, repo_id: i64) -> Result<Vec<FileEntry>, String> {
    with_index(&state, |idx| idx.files(repo_id))
}

#[derive(Serialize)]
struct SearchResult {
    commits: Vec<CommitHit>,
    files: Vec<FileHit>,
}

#[tauri::command]
fn search(state: State<'_, AppState>, query: String) -> Result<SearchResult, String> {
    let q = query.trim();
    if q.is_empty() {
        return Ok(SearchResult {
            commits: Vec::new(),
            files: Vec::new(),
        });
    }
    with_index(&state, |idx| {
        Ok(SearchResult {
            commits: idx.search_commits(q, 50)?,
            files: idx.search_files(q, 50)?,
        })
    })
}

#[derive(Serialize)]
struct ScanFailure {
    root: String,
    error: String,
}

#[derive(Serialize)]
struct ScanReport {
    found: usize,
    saved: usize,
    failed: Vec<ScanFailure>,
}

/// Reads each root read-only (off the async runtime) and records it in the
/// index, replacing an earlier record of the same root.
async fn snapshot_and_save(state: &AppState, roots: Vec<PathBuf>) -> Result<ScanReport, String> {
    let snaps = tauri::async_runtime::spawn_blocking(move || {
        let busy = activity::start(format!(
            "Leyendo los repositorios del índice ({} a la vez)",
            cli::READERS
        ));
        let total = roots.len() as u64;
        let mut snaps = Vec::with_capacity(roots.len());
        cli::read_many(
            &roots,
            cli::READERS,
            git::ScanLimits::default(),
            &mut |done, root, read| {
                busy.progress(done as u64, total, Some(&root.to_string_lossy()));
                snaps.push((root.to_path_buf(), read));
            },
        );
        snaps
    })
    .await
    .map_err(|e| report(&e))?;

    let mut out = ScanReport {
        found: snaps.len(),
        saved: 0,
        failed: Vec::new(),
    };
    let mut idx = state
        .index
        .lock()
        .map_err(|_| "index lock poisoned".to_owned())?;
    for (root, read) in snaps {
        // A folder whose .git cannot be read is recorded with its state (Organizar), not reported as a failure.
        let mut counted = cli::ScanOutcome::default();
        let saved =
            cli::store_read(&mut idx, &root, &read, &mut counted).map_err(|e| format!("{e:#}"));
        let saved = match (saved, &read) {
            (Ok(()), cli::Read::Failed(error)) => Err(error.clone()),
            (other, _) => other,
        };
        match saved {
            Ok(()) => out.saved += counted.indexed,
            Err(error) => out.failed.push(ScanFailure {
                root: root.display().to_string(),
                error,
            }),
        }
    }
    Ok(out)
}

/// Finds every repository at or up to three levels under `path` and indexes it.
#[tauri::command]
async fn scan_folder(
    state: State<'_, AppState>,
    path: String,
    depth: Option<usize>,
) -> Result<ScanReport, String> {
    let folder = PathBuf::from(path);
    let roots = tauri::async_runtime::spawn_blocking(move || {
        git::discover(&folder, depth.unwrap_or(usize::MAX))
    })
    .await
    .map_err(|e| report(&e))?
    .map_err(|e| report(&e))?;
    snapshot_and_save(&state, roots).await
}

/// The Organizar view: which indexed repositories are the same project and what each extra copy still holds.
/// Read-only; the decisions are `organize::duplicates`'s, the same ones `sounding organize duplicates` prints. It reads
/// repositories with git for the branches the index cannot judge (BUG-95), so it runs off the main thread on a
/// connection of its own, as [`organize_plan`] does: the window's index stays free while git is read.
#[tauri::command]
async fn duplicates_report(state: State<'_, AppState>) -> Result<organize::Report, String> {
    let db = state.index_path.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let idx = Index::open(Path::new(&db)).map_err(|e| report(&e))?;
        organize_view::report_for(&idx)
    })
    .await
    .map_err(|e| report(&e))?
}

/// One Organizar run at a time: a plan applied twice at once would race on the same targets.
static ORGANIZE_BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Releases [`ORGANIZE_BUSY`] when the run ends, however it ends.
struct OrganizeBusy;

impl OrganizeBusy {
    fn take() -> Result<Self, String> {
        use std::sync::atomic::Ordering;
        ORGANIZE_BUSY
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .map(|_| Self)
            .map_err(|_| "Ya hay un plan aplicándose; espera a que termine.".to_owned())
    }
}

impl Drop for OrganizeBusy {
    fn drop(&mut self) {
        ORGANIZE_BUSY.store(false, std::sync::atomic::Ordering::SeqCst);
    }
}

/// The plan as the window gets it: the plan's own fields and [`organize::Plan::fingerprint`], which Aplicar sends back.
#[derive(Serialize)]
struct ShownPlan {
    #[serde(flatten)]
    plan: organize::Plan,
    fingerprint: String,
}

/// What Aplicar answers when the plan it recomputes is not the one shown. `ui/src/api.ts` (`PLAN_CHANGED`) reads its
/// first words to show the new plan.
const PLAN_CHANGED: &str = "El plan cambió desde que se mostró: no se escribió nada. Revisa el plan nuevo antes de aplicar.";

/// Lets an apply through when the fingerprint `shown` to the person is the one of the plan about to be written (`now`).
/// Without `shown` (an older caller) nothing is compared.
///
/// # Errors
/// Fails with [`PLAN_CHANGED`] when the two differ.
fn plan_still_shown(shown: Option<&str>, now: &str) -> Result<(), String> {
    match shown {
        Some(shown) if shown != now => Err(PLAN_CHANGED.to_owned()),
        _ => Ok(()),
    }
}

/// The destination plan: where each indexed project goes under `dest`. The decisions are `organize::plan`'s, the same
/// ones `sounding organize plan` and Lumi's `organize_plan` print. Reads the index and the destination; writes nothing. Runs on
/// a connection of its own so the window's stays free.
#[tauri::command]
async fn organize_plan(state: State<'_, AppState>, dest: String) -> Result<ShownPlan, String> {
    let dest = dest.trim().to_owned();
    if dest.is_empty() {
        return Err("Indica la carpeta destino.".to_owned());
    }
    let db = state.index_path.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let idx = Index::open(Path::new(&db)).map_err(|e| report(&e))?;
        let plan = organize::plan(&idx, Path::new(&dest)).map_err(|e| report(&e))?;
        let fingerprint = plan.fingerprint().map_err(|e| report(&e))?;
        Ok(ShownPlan { plan, fingerprint })
    })
    .await
    .map_err(|e| report(&e))?
}

/// Applies the plan under `dest`: what `sounding organize apply` and Lumi's `organize_apply` run. It creates repositories and
/// refs only under the destination, never overwrites and never writes a source, so it is not destructive and takes no
/// PIN (operator, 2026-11-12). Progress goes out as `organize-apply` events: `{ kind: "project", key, n, total }`
/// before each project that writes and `{ kind: "step", key, step, skipped }` for each of its steps. The plan is
/// computed again; when its fingerprint is not `fingerprint`, the one of the plan shown, nothing is written (BUG-110).
#[tauri::command]
async fn organize_apply(
    app: AppHandle,
    state: State<'_, AppState>,
    dest: String,
    fingerprint: Option<String>,
) -> Result<organize::Outcome, String> {
    let dest = dest.trim().to_owned();
    if dest.is_empty() {
        return Err("Indica la carpeta destino.".to_owned());
    }
    let busy = OrganizeBusy::take()?;
    let db = state.index_path.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _busy = busy;
        let idx = Index::open(Path::new(&db)).map_err(|e| report(&e))?;
        let plan = organize::plan(&idx, Path::new(&dest)).map_err(|e| report(&e))?;
        let now = plan.fingerprint().map_err(|e| report(&e))?;
        plan_still_shown(fingerprint.as_deref(), &now)?;
        let total = plan
            .items
            .iter()
            .filter(|i| {
                matches!(
                    i.action,
                    organize::Action::Create | organize::Action::AddBranches
                ) || (i.action == organize::Action::Recoverable && i.target.is_some())
            })
            .count();
        let mut n = 0usize;
        organize::apply(&idx, &plan, None, &mut |event| {
            let payload = match event {
                organize::Event::Project { key } => {
                    n += 1;
                    serde_json::json!({ "kind": "project", "key": key, "n": n, "total": total })
                }
                organize::Event::Step { project, step, skipped } => {
                    serde_json::json!({ "kind": "step", "key": project, "step": step, "skipped": skipped })
                }
            };
            let _ = app.emit("organize-apply", payload);
            organize::ControlFlow::Continue(())
        })
        .map_err(|e| report(&e))
    })
    .await
    .map_err(|e| report(&e))?
}

/// What the window is doing right now (an index walk, a Lumi turn for a session, an Organizar plan), for the
/// activity line; operator, 2026-11-13.
#[tauri::command]
fn activity() -> Vec<activity::Activity> {
    activity::current()
}

/// Every Organizar apply on this index and how far each is, whoever started it (this window, Lumi or the command
/// line): the rows of `organize_runs`. The progress bar polls it. Reads the index on a connection of its own.
#[tauri::command]
async fn organize_progress(state: State<'_, AppState>) -> Result<organize::Progress, String> {
    let db = state.index_path.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let idx = Index::open(Path::new(&db)).map_err(|e| report(&e))?;
        organize::progress(&idx).map_err(|e| report(&e))
    })
    .await
    .map_err(|e| report(&e))?
}

/// Reads the given indexed repositories again; an empty list means all of them.
#[tauri::command]
async fn rescan_repositories(
    state: State<'_, AppState>,
    repo_ids: Vec<i64>,
) -> Result<ScanReport, String> {
    let roots = with_index(&state, |idx| {
        if repo_ids.is_empty() {
            Ok(idx.repositories()?.into_iter().map(|r| r.root).collect())
        } else {
            repo_ids
                .iter()
                .map(|&id| idx.repository_root(id))
                .collect::<Result<Vec<_>, _>>()
        }
    })?;
    snapshot_and_save(&state, roots.into_iter().map(PathBuf::from).collect()).await
}

/// Forgets a repository in the index; nothing on disk is touched.
#[tauri::command]
fn remove_repository(state: State<'_, AppState>, repo_id: i64) -> Result<bool, String> {
    with_index(&state, |idx| idx.remove_repository(repo_id))
}

#[derive(Serialize)]
struct Insights {
    metrics: domain::insight::Metrics,
    findings: Vec<domain::insight::Finding>,
    per_kind: usize,
}

/// The Métricas and Hallazgos tabs of a repository, from what the index holds.
#[tauri::command]
fn repository_insights(
    state: State<'_, AppState>,
    repo_id: i64,
    utc_offset_minutes: i64,
) -> Result<Insights, String> {
    let (commits, files) = with_index(&state, |idx| {
        Ok((idx.commits(repo_id, 0, i64::MAX)?, idx.files(repo_id)?))
    })?;
    Ok(Insights {
        metrics: domain::insight::metrics(
            &commits,
            &files,
            utc_offset_minutes.clamp(-14 * 60, 14 * 60),
        ),
        findings: domain::insight::findings(&files),
        per_kind: domain::insight::FINDINGS_PER_KIND,
    })
}

/// The Esfuerzo tab: the repository's complexity, measured now from its working tree.
#[tauri::command]
async fn repository_effort(
    state: State<'_, AppState>,
    repo_id: i64,
) -> Result<serde_json::Value, String> {
    let root = with_index(&state, |idx| idx.repository_root(repo_id))?;
    tauri::async_runtime::spawn_blocking(move || effort::measure(Path::new(&root)))
        .await
        .map_err(|e| report(&e))?
}

#[derive(Serialize)]
struct KnowledgeEntry {
    id: &'static str,
    title: &'static str,
    doc: Option<index::KnowledgeDoc>,
}

/// The knowledge-base documents of a repository, written or not yet.
#[tauri::command]
fn knowledge_list(state: State<'_, AppState>, repo_id: i64) -> Result<Vec<KnowledgeEntry>, String> {
    let mut saved = with_index(&state, |idx| idx.knowledge(repo_id))?;
    Ok(kb::KINDS
        .iter()
        .map(|k| KnowledgeEntry {
            id: k.id,
            title: k.title,
            doc: saved
                .iter()
                .position(|d| d.doc == k.id)
                .map(|i| saved.swap_remove(i)),
        })
        .collect())
}

/// Lumi writes (or rewrites) one knowledge-base document from the repository's documentation,
/// manifests, folders, tags and commits, and the index keeps it.
#[tauri::command]
async fn knowledge_generate(
    state: State<'_, AppState>,
    repo_id: i64,
    doc: String,
    utc_offset_minutes: i64,
) -> Result<index::KnowledgeDoc, String> {
    let kind = kb::KINDS
        .iter()
        .find(|k| k.id == doc)
        .ok_or("Documento desconocido.")?;
    let (row, files, commits, refs) = with_index(&state, |idx| {
        let row = idx.repositories()?.into_iter().find(|r| r.id == repo_id);
        Ok((
            row,
            idx.files(repo_id)?,
            idx.commits(repo_id, 0, i64::MAX)?,
            idx.refs(repo_id)?,
        ))
    })?;
    let row = row.ok_or("El repositorio ya no está en el índice.")?;
    let offset = utc_offset_minutes.clamp(-14 * 60, 14 * 60);
    let written = tauri::async_runtime::spawn_blocking(move || {
        let root = Path::new(&row.root);
        let texts: Vec<(String, String)> = kb::chosen(&files)
            .into_iter()
            .filter_map(|(f, max)| {
                git::blob_text(root, &f.blob_id, max)
                    .ok()
                    .flatten()
                    .map(|t| (f.path.clone(), t))
            })
            .collect();
        let name = root
            .file_name()
            .map_or_else(|| row.root.clone(), |n| n.to_string_lossy().into_owned());
        let m = kb::Material {
            name: &name,
            head_ref: row.head_ref.as_deref(),
            head: row.head.as_deref(),
            files: &files,
            commits: &commits,
            refs: &refs,
            texts: &texts,
            utc_offset_minutes: offset,
        };
        kb::write(&m, kind).map(|md| (md, row.head.clone()))
    })
    .await
    .map_err(|e| report(&e))??;
    let saved = index::KnowledgeDoc {
        doc: kind.id.to_owned(),
        markdown: written.0,
        head: written.1,
        model: kb::MODEL.to_owned(),
        generated_at: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64),
    };
    with_index(&state, |idx| idx.save_knowledge(repo_id, &saved))?;
    Ok(saved)
}

/// Parses committed source files with Tree-sitter and keeps the graph in the local index.
#[tauri::command]
async fn knowledge_graph(
    app: AppHandle,
    repo_id: i64,
) -> Result<knowledge::KnowledgeGraph, String> {
    tauri::async_runtime::spawn_blocking(move || {
        knowledge::ensure_graph(app.state::<AppState>(), repo_id)
    })
    .await
    .map_err(|e| report(&e))?
}

/// Understand Anything with AI for one repository: whether the person allowed it, whether it is a client's (never
/// allowed), and what UA's agents wrote for the current HEAD: the domain graph and the layers.
#[derive(serde::Serialize)]
struct UaAiStatus {
    allowed: bool,
    client: Option<String>,
    domain: Option<String>,
    generated_at: Option<i64>,
    layers: Option<String>,
    layers_at: Option<i64>,
    tour: Option<String>,
    tour_at: Option<i64>,
    /// The person also allowed the source text to leave, for the node summaries.
    source_allowed: bool,
    summaries: Option<String>,
    summaries_at: Option<i64>,
}

fn ua_ai_status_of(state: &State<'_, AppState>, repo_id: i64) -> Result<UaAiStatus, String> {
    let (root, row, docs) = with_index(state, |idx| {
        Ok((
            idx.repository_root(repo_id)?,
            idx.repositories()?.into_iter().find(|r| r.id == repo_id),
            idx.knowledge(repo_id)?,
        ))
    })?;
    let head = row.and_then(|r| r.head);
    let remotes = git::remote_urls(Path::new(&root)).unwrap_or_default();
    let kept = with_index(state, |idx| idx.setting(index::SETTING_CLIENT_NAMES))?;
    let client = ua_ai::client_of(&root, &remotes, kept.as_deref());
    let dir = index_dir(state)?;
    let current = |name: &str| {
        docs.iter()
            .find(|d| d.doc == name && d.head.is_some() && d.head == head)
            .map(|d| (d.markdown.clone(), d.generated_at))
    };
    let domain = current(ua_ai::DOMAIN_DOC);
    let layers = current(ua_ai::LAYERS_DOC);
    let tour = current(ua_ai::TOUR_DOC);
    let summaries = current(ua_ai::SUMMARIES_DOC);
    Ok(UaAiStatus {
        source_allowed: client.is_none() && ua_ai::source_allowed(&dir, repo_id, &root),
        allowed: client.is_none() && ua_ai::allowed(&dir, repo_id, &root),
        client,
        generated_at: domain.as_ref().map(|d| d.1),
        domain: domain.map(|d| d.0),
        layers_at: layers.as_ref().map(|d| d.1),
        layers: layers.map(|d| d.0),
        tour_at: tour.as_ref().map(|d| d.1),
        tour: tour.map(|d| d.0),
        summaries_at: summaries.as_ref().map(|d| d.1),
        summaries: summaries.map(|d| d.0),
    })
}

fn index_dir(state: &State<'_, AppState>) -> Result<PathBuf, String> {
    Path::new(&state.index_path)
        .parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| "No se encontró la carpeta del índice.".to_owned())
}

#[tauri::command]
fn ua_ai_status(state: State<'_, AppState>, repo_id: i64) -> Result<UaAiStatus, String> {
    ua_ai_status_of(&state, repo_id)
}

/// The person allows (or stops allowing) Understand Anything to send this repository's graph to the platform.
#[tauri::command]
fn ua_ai_allow(
    state: State<'_, AppState>,
    repo_id: i64,
    allow: bool,
) -> Result<UaAiStatus, String> {
    let root = with_index(&state, |idx| idx.repository_root(repo_id))?;
    let remotes = git::remote_urls(Path::new(&root)).unwrap_or_default();
    let kept = with_index(&state, |idx| idx.setting(index::SETTING_CLIENT_NAMES))?;
    if allow && let Some(client) = ua_ai::client_of(&root, &remotes, kept.as_deref()) {
        return Err(format!(
            "Es un repositorio de un cliente ({client}): Understand Anything con IA no se usa con él."
        ));
    }
    ua_ai::set(&index_dir(&state)?, repo_id, &root, allow)?;
    ua_ai_status_of(&state, repo_id)
}

/// The person allows (or stops allowing) the source text of this repository's files to leave too, for the node
/// summaries; only on a repository already allowed, never a client's.
#[tauri::command]
fn ua_ai_allow_source(
    state: State<'_, AppState>,
    repo_id: i64,
    allow: bool,
) -> Result<UaAiStatus, String> {
    let root = with_index(&state, |idx| idx.repository_root(repo_id))?;
    let remotes = git::remote_urls(Path::new(&root)).unwrap_or_default();
    let kept = with_index(&state, |idx| idx.setting(index::SETTING_CLIENT_NAMES))?;
    if allow && let Some(client) = ua_ai::client_of(&root, &remotes, kept.as_deref()) {
        return Err(format!(
            "Es un repositorio de un cliente ({client}): Understand Anything con IA no se usa con él."
        ));
    }
    ua_ai::set_source(&index_dir(&state)?, repo_id, &root, allow)?;
    ua_ai_status_of(&state, repo_id)
}

/// UA's `file-analyzer` writes the summaries of the repository's files and declarations from their HEAD text, on the
/// platform; only when the person also allowed the source text, never for a client's repository.
#[tauri::command]
async fn ua_summaries_generate(app: AppHandle, repo_id: i64) -> Result<String, String> {
    let status = ua_ai_status_of(&app.state::<AppState>(), repo_id)?;
    if status.client.is_none() && status.allowed && !status.source_allowed {
        return Err("Primero permite enviar el código fuente de este repositorio.".to_owned());
    }
    let (root, files) = with_index(&app.state::<AppState>(), |idx| {
        Ok((idx.repository_root(repo_id)?, idx.files(repo_id)?))
    })?;
    ua_generate(app, repo_id, ua_ai::SUMMARIES_DOC, move |graph| {
        let wanted: std::collections::HashSet<&str> = graph
            .nodes
            .iter()
            .filter(|n| n.kind == "file")
            .map(|n| n.path.as_str())
            .collect();
        let sources: Vec<(String, String)> = files
            .into_iter()
            .filter(|f| wanted.contains(f.path.as_str()))
            .filter_map(|f| {
                git::blob_text(Path::new(&root), &f.blob_id, 512 * 1024)
                    .ok()
                    .flatten()
                    .map(|text| (f.path, text))
            })
            .collect();
        ua_ai::summaries(graph, &sources)
    })
    .await
}

/// UA's `domain-analyzer` writes the repository's domain graph over its knowledge graph, on the platform, and the index
/// keeps it for the current HEAD. Only for a repository the person allowed, never a client's.
#[tauri::command]
async fn ua_domain_generate(app: AppHandle, repo_id: i64) -> Result<String, String> {
    ua_generate(app, repo_id, ua_ai::DOMAIN_DOC, ua_ai::domain_graph).await
}

/// UA's `architecture-analyzer` writes the repository's layers over its knowledge graph, on the platform; same rules as
/// the domain view.
#[tauri::command]
async fn ua_layers_generate(app: AppHandle, repo_id: i64) -> Result<String, String> {
    ua_generate(app, repo_id, ua_ai::LAYERS_DOC, ua_ai::layers).await
}

/// UA's `tour-builder` writes the repository's guided tour over its knowledge graph and the layers written for this
/// HEAD (else the directory groups), on the platform; same rules as the domain view.
#[tauri::command]
async fn ua_tour_generate(app: AppHandle, repo_id: i64) -> Result<String, String> {
    let layers = ua_ai_status_of(&app.state::<AppState>(), repo_id)?.layers;
    ua_generate(app, repo_id, ua_ai::TOUR_DOC, move |graph| {
        ua_ai::tour(graph, layers.as_deref())
    })
    .await
}

/// Runs one of UA's agents for an allowed repository that is not a client's and keeps its answer in the index for the
/// current HEAD.
async fn ua_generate(
    app: AppHandle,
    repo_id: i64,
    doc: &'static str,
    agent: impl FnOnce(&knowledge::KnowledgeGraph) -> Result<String, String> + Send + 'static,
) -> Result<String, String> {
    let status = ua_ai_status_of(&app.state::<AppState>(), repo_id)?;
    if let Some(client) = status.client {
        return Err(format!(
            "Es un repositorio de un cliente ({client}): Understand Anything con IA no se usa con él."
        ));
    }
    if !status.allowed {
        return Err("Primero permite Understand Anything con IA para este repositorio.".to_owned());
    }
    let handle = app.clone();
    let (graph, written) = tauri::async_runtime::spawn_blocking(move || {
        let graph = knowledge::ensure_graph(handle.state::<AppState>(), repo_id)?;
        let written = agent(&graph)?;
        Ok::<_, String>((graph, written))
    })
    .await
    .map_err(|e| report(&e))??;
    let saved = index::KnowledgeDoc {
        doc: doc.to_owned(),
        markdown: written.clone(),
        head: Some(graph.head),
        model: ua_ai::MODEL.to_owned(),
        generated_at: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64),
    };
    with_index(&app.state::<AppState>(), |idx| {
        idx.save_knowledge(repo_id, &saved)
    })?;
    Ok(written)
}

/// Selects `repo_id` for the original CodeGraph or Graphify view and says whether it is ready (with the frame's
/// address), being prepared, or failed. Only the selected repository is ever served to the frame.
#[tauri::command]
async fn original_view(
    app: AppHandle,
    repo_id: i64,
    tool: String,
    retry: bool,
) -> Result<original_views::ViewStatus, String> {
    let tool = original_views::Tool::parse(&tool).ok_or("Herramienta desconocida.")?;
    let state = app.state::<AppState>();
    let (root, row) = with_index(&state, |idx| {
        Ok((
            idx.repository_root(repo_id)?,
            idx.repositories()?.into_iter().find(|r| r.id == repo_id),
        ))
    })?;
    let row = row.ok_or("El repositorio ya no está en el índice.")?;
    let head = row
        .head
        .ok_or("El repositorio no tiene un HEAD confirmado.")?;
    let views_dir = Path::new(&state.index_path)
        .parent()
        .map(|dir| dir.join("views"))
        .ok_or("No se encontró la carpeta del índice.")?;
    let name = Path::new(&root)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| format!("repo{repo_id}"));
    tauri::async_runtime::spawn_blocking(move || {
        original_views::open(
            &original_views::Selection {
                repo_id,
                name: &name,
                root: Path::new(&root),
                head: &head,
                views_dir: &views_dir,
            },
            tool,
            retry,
        )
    })
    .await
    .map_err(|e| report(&e))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct KnowledgeSourceFile {
    path: String,
    language: String,
    content: String,
    size_bytes: usize,
    line_count: usize,
}

/// Reads an indexed HEAD blob for the Understand Anything code viewer.
/// The browser can request only paths already present in Sounding's local index.
#[tauri::command]
async fn knowledge_source_file(
    state: State<'_, AppState>,
    repo_id: i64,
    path: String,
) -> Result<KnowledgeSourceFile, String> {
    let (root, file) = with_index(&state, |idx| {
        let root = idx.repository_root(repo_id)?;
        let file = idx
            .files(repo_id)?
            .into_iter()
            .find(|file| file.path == path);
        Ok((root, file))
    })?;
    let file = file.ok_or_else(|| format!("El archivo {path} no está en el índice local."))?;
    tauri::async_runtime::spawn_blocking(move || {
        let content = git::blob_text(Path::new(&root), &file.blob_id, 2 * 1024 * 1024)
            .map_err(|e| report(&e))?
            .ok_or_else(|| format!("El archivo {path} supera el límite o no es texto UTF-8."))?;
        let language = Path::new(&file.path)
            .extension()
            .and_then(|extension| extension.to_str())
            .map_or("text", |extension| match extension {
                "rs" => "rust",
                "js" | "mjs" | "cjs" => "javascript",
                "jsx" => "jsx",
                "ts" | "mts" | "cts" => "typescript",
                "tsx" => "tsx",
                "json" => "json",
                "md" => "markdown",
                "py" => "python",
                "go" => "go",
                "css" => "css",
                "html" => "markup",
                "yaml" | "yml" => "yaml",
                _ => "text",
            })
            .to_owned();
        Ok(KnowledgeSourceFile {
            path: file.path,
            language,
            size_bytes: content.len(),
            line_count: content.lines().count(),
            content,
        })
    })
    .await
    .map_err(|e| report(&e))?
}

/// Esfuerzo: the relative size of a change described in words.
#[tauri::command]
async fn estimate_change(
    state: State<'_, AppState>,
    repo_id: i64,
    change: String,
    external_integration: bool,
    schema_change: bool,
    migration: bool,
) -> Result<serde_json::Value, String> {
    let root = with_index(&state, |idx| idx.repository_root(repo_id))?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut flags = Vec::new();
        if external_integration {
            flags.push("--external-integration");
        }
        if schema_change {
            flags.push("--schema-change");
        }
        if migration {
            flags.push("--migration");
        }
        effort::estimate(Path::new(&root), &change, &flags)
    })
    .await
    .map_err(|e| report(&e))?
}

/// Lumi: a capture of the screen Sounding is on, taken with Sounding's window hidden; it rides
/// with the next question only and is never stored.
#[tauri::command]
async fn lumi_capture_screen(window: tauri::WebviewWindow) -> Result<lumi::Image, String> {
    tauri::async_runtime::spawn_blocking(move || capture::screen(&window))
        .await
        .map_err(|e| report(&e))?
}

/// Lumi: an image file the person dropped, checked and read to ride with the next question.
#[tauri::command]
async fn lumi_read_image(path: String) -> Result<lumi::Image, String> {
    tauri::async_runtime::spawn_blocking(move || capture::file(Path::new(&path)))
        .await
        .map_err(|e| report(&e))?
}

/// Lumi: the words of a recorded question, for the question box; the recording is not kept.
#[tauri::command]
async fn lumi_transcribe(audio: lumi::Audio) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || lumi::transcribe(&audio))
        .await
        .map_err(|e| report(&e))?
}

/// The person refuses an agent's request to pair, whose code Lumi's panel shows.
#[tauri::command]
fn agent_refuse(app: tauri::AppHandle, pairing: String) -> bool {
    agents::refuse(&app, &pairing)
}

/// The agents paired with Sounding, oldest first (never their tokens).
#[tauri::command]
fn agent_peers() -> Vec<pairing::Peer> {
    agents::peers()
}

/// `/links` (operator, 2026-12-04): the Lumi instances of this machine, whether each answers now, and the agents
/// paired with Sounding or waiting to pair.
#[tauri::command]
async fn lumi_links(state: State<'_, AppState>) -> Result<agents::Links, String> {
    let own = agents::instance_id(&index_dir(&state)?);
    Ok(agents::links(&own))
}

/// The person forgets a paired agent: it must pair again with a new code.
#[tauri::command]
fn agent_forget(token_sha256: String) -> bool {
    agents::forget(&token_sha256)
}

/// The person's clock, for the dates an agent's call answers with.
#[tauri::command]
fn agent_clock(utc_offset_minutes: i64) {
    agents::UTC_OFFSET.store(
        utc_offset_minutes.clamp(-14 * 60, 14 * 60),
        std::sync::atomic::Ordering::Relaxed,
    );
}

/// The repository the window has open, for what an agent session asks without naming one.
#[tauri::command]
fn agent_focus(repo_id: Option<i64>) {
    agents::FOCUS.store(repo_id.unwrap_or(-1), std::sync::atomic::Ordering::Relaxed);
}

/// The coding-assistant sessions of this machine and user (Lumi spec 14 section 4.13).
#[tauri::command]
fn session_list() -> Vec<sessions::Session> {
    sessions::list()
}

/// The sessions the person lets act through Lumi, and until when.
#[tauri::command]
fn session_grants() -> Vec<sessions::Grant> {
    sessions::grants()
}

/// The person lets a session act through Lumi for one or eight hours, confirmed with the PIN typed in the window
/// (spec `19` R-19.124); its held messages run now.
#[tauri::command]
async fn session_grant(
    app: tauri::AppHandle,
    session: String,
    hours: u64,
    pin: String,
) -> Result<u64, String> {
    pin::confirm(pin::Surface::GrantIssue, pin).await?;
    sessions::grant(&app, &session, hours)
}

/// The person withdraws a session's grant.
#[tauri::command]
fn session_revoke(session: String) -> bool {
    sessions::revoke(&session)
}

/// The paired agents' scope grants in force (Lumi spec `14` section 4.3).
#[tauri::command]
fn scope_grants() -> Vec<scopes::Grant> {
    scopes::grants()
}

/// The person answers an agent's scope request: `once` or `days` (1, 7 or 30) with the PIN typed in the window,
/// optionally only for the repository of the call that asked, or `refuse` with one press.
#[tauri::command]
async fn scope_decide(
    app: tauri::AppHandle,
    request: String,
    choice: String,
    days: u64,
    only_repository: bool,
    pin: String,
) -> Result<(), String> {
    scopes::decide(&app, &request, &choice, days, only_repository, pin).await
}

/// The person revokes an agent's grant: one press.
#[tauri::command]
fn scope_revoke(id: i64) -> bool {
    scopes::revoke(id)
}

/// The person drops a held message without acting on it.
#[tauri::command]
fn session_ignore(app: tauri::AppHandle, message: String) -> bool {
    sessions::ignore(&app, &message)
}

/// The person writes into a running agent session from Lumi's window: the note joins that session's conversation and
/// its next turn reads it. Nothing goes to the external agent or the platform from here.
#[tauri::command]
fn session_interject(session: String, text: String) -> Result<u64, String> {
    if !sessions::list().iter().any(|s| s.id == session) {
        return Err("Esa sesión ya no está en el registro de este equipo.".to_owned());
    }
    agent_chat::interject(&format!("session:{session}"), &text)
}

/// Whether Lumi has a platform credential on this machine.
#[tauri::command]
fn lumi_status() -> bool {
    lumi::configured()
}

/// Whether Lumi's key is held only for this session, because this machine would not store it.
#[tauri::command]
fn lumi_key_session_only() -> bool {
    lumi::session_only()
}

/// `/doctor`: the platform's health check, and on a failure `net`'s redacted diagnosis of the same address. Sends no
/// key, prompt or repository data.
#[tauri::command]
async fn lumi_check_platform() -> lumi::PlatformReport {
    lumi::platform_report().await
}

/// Saves Lumi's API key directly in the Windows Credential Manager.
#[tauri::command]
async fn lumi_save_key(api_key: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || lumi::save_credential(&api_key))
        .await
        .map_err(|e| report(&e))?
}

/// Verify and store a platform credential without returning or exposing its value.
#[tauri::command]
async fn lumi_configure_key(key: String) -> lumi::SetupResult {
    tauri::async_runtime::spawn_blocking(move || lumi::configure_platform_credential(key))
        .await
        .unwrap_or(lumi::SetupResult::Unreachable)
}

/// Lumi answers the conversation's last question over a summary of the chosen repository.
#[tauri::command]
async fn lumi_ask(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: Option<i64>,
    current_view: String,
    turns: Vec<lumi::Turn>,
    utc_offset_minutes: i64,
    image: Option<lumi::Image>,
) -> Result<lumi::Answer, String> {
    lumi_ask_as(
        app,
        state,
        repo_id,
        current_view,
        turns,
        utc_offset_minutes,
        image,
        effect::Caller::Person,
    )
    .await
}

#[derive(Debug, Deserialize)]
struct LumiArtifactCreateRequest {
    id: String,
    workspace_id: String,
    conversation_id: String,
    message_id: String,
    author: String,
    mime_type: String,
    filename: Option<String>,
    content: String,
    draft: bool,
    metadata_json: String,
    audit_json: String,
}

#[tauri::command]
fn lumi_artifact_create(
    state: State<'_, AppState>,
    artifact: LumiArtifactCreateRequest,
) -> Result<index::Artifact, String> {
    let mut idx = state
        .index
        .lock()
        .map_err(|_| "El índice está ocupado.".to_owned())?;
    idx.create_artifact(&index::ArtifactInput {
        id: &artifact.id,
        workspace_id: &artifact.workspace_id,
        conversation_id: &artifact.conversation_id,
        message_id: &artifact.message_id,
        author: &artifact.author,
        mime_type: &artifact.mime_type,
        filename: artifact.filename.as_deref(),
        content: &artifact.content,
        draft: artifact.draft,
        metadata_json: &artifact.metadata_json,
        audit_json: &artifact.audit_json,
    })
    .map_err(|error| report(&error))
}

#[tauri::command]
fn lumi_artifact_read(state: State<'_, AppState>, id: String) -> Result<index::Artifact, String> {
    with_index(&state, |idx| {
        idx.artifact(&id)?
            .ok_or_else(|| index::IndexError::ArtifactNotFound(id))
    })
}

#[tauri::command]
fn lumi_artifact_update(
    state: State<'_, AppState>,
    id: String,
    expected_revision: i64,
    author: String,
    content: String,
    audit_json: String,
) -> Result<index::Artifact, String> {
    let mut idx = state
        .index
        .lock()
        .map_err(|_| "El índice está ocupado.".to_owned())?;
    idx.update_artifact(&id, expected_revision, &author, &content, &audit_json)
        .map_err(|error| report(&error))
}

#[tauri::command]
fn lumi_artifact_patch(
    state: State<'_, AppState>,
    id: String,
    expected_revision: i64,
    author: String,
    start_byte: usize,
    delete_bytes: usize,
    insert: String,
) -> Result<index::Artifact, String> {
    let mut idx = state
        .index
        .lock()
        .map_err(|_| "El índice está ocupado.".to_owned())?;
    idx.patch_artifact(
        &id,
        expected_revision,
        &author,
        start_byte,
        delete_bytes,
        &insert,
    )
    .map_err(|error| report(&error))
}

#[tauri::command]
fn lumi_artifact_compare(
    state: State<'_, AppState>,
    id: String,
    left_revision: i64,
    right_revision: i64,
) -> Result<(index::ArtifactRevision, index::ArtifactRevision), String> {
    with_index(&state, |idx| {
        idx.compare_artifact(&id, left_revision, right_revision)
    })
}

#[tauri::command]
fn lumi_artifact_restore(
    state: State<'_, AppState>,
    id: String,
    expected_revision: i64,
    restore_revision: i64,
    author: String,
) -> Result<index::Artifact, String> {
    let mut idx = state
        .index
        .lock()
        .map_err(|_| "El índice está ocupado.".to_owned())?;
    idx.restore_artifact(&id, expected_revision, restore_revision, &author)
        .map_err(|error| report(&error))
}

#[tauri::command]
fn lumi_artifact_validate(
    state: State<'_, AppState>,
    id: String,
) -> Result<index::ArtifactValidation, String> {
    with_index(&state, |idx| idx.validate_artifact(&id))
}

#[tauri::command]
fn lumi_artifact_export(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<Option<String>, String> {
    let artifact = with_index(&state, |idx| {
        idx.artifact(&id)?
            .ok_or_else(|| index::IndexError::ArtifactNotFound(id.clone()))
    })?;
    let filename = artifact
        .filename
        .as_deref()
        .and_then(|name| Path::new(name).file_name())
        .map_or_else(
            || "artifact.txt".to_owned(),
            |name| name.to_string_lossy().into_owned(),
        );
    let Some(selected) = app
        .dialog()
        .file()
        .set_file_name(filename)
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let path = selected
        .into_path()
        .map_err(|_| "La ubicación elegida no está disponible para exportar.".to_owned())?;
    std::fs::write(&path, artifact.content.as_bytes())
        .map_err(|_| "No se pudo escribir el archivo en la ubicación elegida.".to_owned())?;
    Ok(Some(path.to_string_lossy().into_owned()))
}

/// [`lumi_ask`] for a given caller: a local session's tool calls are gated by what each tool does.
#[allow(clippy::too_many_arguments)] // The command's own arguments plus who asks.
async fn lumi_ask_as(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: Option<i64>,
    current_view: String,
    turns: Vec<lumi::Turn>,
    utc_offset_minutes: i64,
    image: Option<lumi::Image>,
    caller: effect::Caller,
) -> Result<lumi::Answer, String> {
    if let (Some(repo_id), Some(bug_id)) = (repo_id, requested_bug_id(&turns))
        && let Some(answer) = local_bug_answer(&state, repo_id, bug_id).await?
    {
        return Ok(answer);
    }
    let repositories = with_index(&state, Index::repositories)?
        .into_iter()
        .map(|row| lumi::RepositoryChoice {
            id: row.id,
            name: Path::new(&row.root).file_name().map_or_else(
                || row.root.clone(),
                |name| name.to_string_lossy().into_owned(),
            ),
            root: row.root,
            branch: row
                .head_ref
                .as_deref()
                .map(|branch| branch.trim_start_matches("refs/heads/").to_owned()),
        })
        .collect::<Vec<_>>();
    let context = match repo_id {
        Some(id) => {
            let (row, recent) = with_index(&state, |idx| {
                let row = idx.repositories()?.into_iter().find(|r| r.id == id);
                Ok((row, idx.commits(id, 0, lumi::RECENT_COMMITS)?))
            })?;
            let row = row.ok_or("El repositorio ya no está en el índice.")?;
            let root = row.root.clone();
            let changes = tauri::async_runtime::spawn_blocking(move || {
                git::worktree_diff(Path::new(&root), git::DiffLimits::default()).ok()
            })
            .await
            .map_err(|e| report(&e))?;
            lumi::summary(&lumi::RepoContext {
                root: &row.root,
                head_ref: row.head_ref.as_deref(),
                head: row.head.as_deref(),
                commits: row.commits,
                files: row.files,
                recent: &recent,
                changes: changes.as_ref(),
                utc_offset_minutes: utc_offset_minutes.clamp(-14 * 60, 14 * 60),
            })
        }
        None => "No hay repositorio seleccionado.".to_owned(),
    };
    let current_view = match current_view.as_str() {
        "Historial" | "Cambios" | "Archivos" | "Conocimiento" | "Hallazgos" | "Métricas"
        | "Esfuerzo" | "MCP" => current_view,
        _ => "Inicio".to_owned(),
    };
    let context = format!("{context}\nPantalla activa de Sounding: {current_view}.");
    tauri::async_runtime::spawn_blocking(move || {
        lumi::ask(
            &app,
            &turns,
            &context,
            image.as_ref(),
            &repositories,
            repo_id,
            &caller,
        )
    })
    .await
    .map_err(|e| report(&e))?
}

/// The command tree and generated platform schemas exceed Windows' 1 MiB main-thread stack.
const COMMAND_STACK_BYTES: usize = 32 * 1024 * 1024;

fn run_with_command_stack(task: impl FnOnce() -> i32 + Send + 'static) -> i32 {
    match std::thread::Builder::new()
        .name("sounding-command".into())
        .stack_size(COMMAND_STACK_BYTES)
        .spawn(task)
    {
        Ok(handle) => handle.join().unwrap_or_else(|_| {
            eprintln!("Sounding: el comando terminó de forma inesperada");
            101
        }),
        Err(error) => {
            eprintln!("Sounding: no se pudo iniciar el hilo del comando: {error}");
            1
        }
    }
}

/// What the error dialog says when the window cannot open the index at `path`.
fn index_open_message(path: &Path, error: &index::IndexError) -> String {
    match error {
        index::IndexError::SchemaTooNew { .. } => format!(
            "El índice de Sounding lo escribió una versión más nueva de Sounding, así que esta no puede abrirlo.\n\n\
             No se cambió nada. Se resuelve instalando la versión más reciente de Sounding.\n\nÍndice: {}",
            path.display()
        ),
        _ => format!(
            "No se pudo abrir el índice de Sounding.\n\nÍndice: {}\nError: {}",
            path.display(),
            report(error)
        ),
    }
}

/// A native error dialog for a start that fails before there is a window; returns when the person closes it.
fn show_startup_error(text: &str) {
    let _ = rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title("Sounding")
        .set_description(text)
        .show();
}

fn main() {
    // One binary (operator, 2026-10-26): no argument opens the window; `sounding mcp` is the MCP
    // bridge an agent starts, with no window and no index; any other argument is the command line.
    let args: Vec<std::ffi::OsString> = std::env::args_os().collect();
    if args.len() > 1 {
        if args[1] == "mcp" {
            std::process::exit(run_with_command_stack(bridge::run));
        }
        console::attach();
        // Lumi's review of a move needs the platform client, which lives here and not in the command-line crate
        if args[1] == "move-review" {
            std::process::exit(run_with_command_stack(move || move_review::run(&args)));
        }
        std::process::exit(run_with_command_stack(move || cli::run(args)));
    }
    let path = index::default_path();
    if let Some(dir) = path.parent()
        && let Err(e) = std::fs::create_dir_all(dir)
    {
        eprintln!("cannot create {}: {e}", dir.display());
        show_startup_error(&format!(
            "No se pudo crear la carpeta del índice de Sounding.\n\nCarpeta: {}\nError: {e}",
            dir.display()
        ));
        std::process::exit(1);
    }
    let index = match Index::open(&path) {
        Ok(i) => i,
        Err(e) => {
            eprintln!("cannot open index {}: {}", path.display(), report(&e));
            show_startup_error(&index_open_message(&path, &e));
            std::process::exit(1);
        }
    };
    audit::init(&path);
    if let Some(dir) = path.parent() {
        pin::init(dir, &path);
        // `sounding` in a terminal (the console program) opens the window through this path.
        if let Ok(exe) = std::env::current_exe() {
            let _ = std::fs::write(dir.join("window.path"), exe.to_string_lossy().as_bytes());
        }
    }
    let state = AppState {
        index: Mutex::new(index),
        index_path: path.display().to_string(),
    };
    let result = tauri::Builder::default()
        // Keep one graphical Sounding instance. CLI commands have already returned above.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if !splash::seen(app).is_some_and(|(_, _, revealed)| revealed) {
                return;
            }
            if let Some(main) = app.get_webview_window("main") {
                let _ = main.unminimize();
                let _ = main.show();
                let _ = main.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .manage(state)
        .manage(splash::SplashGate::default())
        .invoke_handler(tauri::generate_handler![
            index_location,
            repository_destination,
            repository_folders,
            set_repository_folders,
            organization_areas,
            set_organization_area,
            add_github_organization,
            upload_rows,
            pin::gate_status,
            pin::gate_open_enrollment,
            pin::gate_abandon_enrollment,
            pin::gate_enroll,
            pin::gate_lock,
            pin::gate_unlock,
            pin::gate_events,
            list_repositories,
            organize_homes,
            github_remote_repositories,
            list_commits,
            commit_diff,
            worktree_diff,
            list_worktrees,
            create_worktree,
            remove_worktree,
            list_files,
            search,
            scan_folder,
            duplicates_report,
            organize_plan,
            organize_apply,
            organize_progress,
            activity,
            rescan_repositories,
            remove_repository,
            lumi_status,
            lumi_key_session_only,
            lumi_check_platform,
            lumi_save_key,
            lumi_configure_key,
            lumi_capture_screen,
            lumi_read_image,
            lumi_transcribe,
            repository_insights,
            repository_effort,
            estimate_change,
            knowledge_list,
            knowledge_generate,
            knowledge_graph,
            knowledge_source_file,
            original_view,
            ua_ai_status,
            ua_ai_allow,
            ua_ai_allow_source,
            range_diff,
            ua_summaries_generate,
            ua_domain_generate,
            ua_layers_generate,
            ua_tour_generate,
            lumi_ask,
            lumi_artifact_create,
            lumi_artifact_read,
            lumi_artifact_update,
            lumi_artifact_patch,
            lumi_artifact_compare,
            lumi_artifact_restore,
            lumi_artifact_validate,
            lumi_artifact_export,
            agent_refuse,
            agent_peers,
            lumi_links,
            agent_forget,
            agent_clock,
            splash_ready,
            main_ready,
            splash_installing,
            self_update::attempt_r2_update,
            agent_focus,
            session_list,
            session_grants,
            session_grant,
            session_revoke,
            session_ignore,
            session_interject,
            scope_grants,
            scope_decide,
            scope_revoke
        ])
        .setup(|app| {
            let main_config = app.config().app.windows.first().ok_or_else(|| {
                std::io::Error::other("Sounding main window is missing from configuration")
            })?;
            tauri::WebviewWindowBuilder::from_config(app.handle(), main_config)?
                .visible(false)
                .build()?;
            lumi::attach_window(app.handle().clone());
            splash::start_safety_timer(app.handle().clone());
            Ok(())
        })
        .build(tauri::generate_context!());
    let app = match result {
        Ok(a) => a,
        Err(e) => {
            eprintln!("Sounding failed: {}", report(&e));
            std::process::exit(1);
        }
    };
    let entry = path
        .parent()
        .and_then(|dir| agents::start(app.handle(), dir));
    if let Some(dir) = path.parent() {
        sessions::start(app.handle(), dir, &agents::instance_id(dir));
    }
    original_views::start_gateway();
    app.run(move |_, event| {
        if let tauri::RunEvent::Exit = event {
            sessions::stop();
            original_views::stop();
            if let Some(e) = &entry {
                let _ = std::fs::remove_file(e);
            }
        }
    });
}

#[cfg(test)]
mod repository_folder_tests {
    fn check(repositories: &str, workspace: &str) -> Result<(String, String), String> {
        let indexed = [r"B:\platform".to_owned(), "D:/src/project".to_owned()];
        super::check_repository_folders(repositories, workspace, &indexed, |f| {
            [r"B:\platform", r"B:\platform\existing"].contains(&f)
        })
    }

    #[test]
    fn a_missing_folder_resolves_through_its_deepest_existing_ancestor() {
        let base = std::env::temp_dir();
        let real_base =
            super::real_folder(&base.to_string_lossy()).expect("the temp folder resolves");
        assert!(!real_base.starts_with(r"\\?\"), "plain form: {real_base}");
        let missing = base.join("sounding-not-there").join("deeper");
        assert_eq!(
            super::real_folder(&missing.to_string_lossy()),
            Some(format!(
                "{}\\sounding-not-there\\deeper",
                real_base.trim_end_matches('\\')
            ))
        );
    }

    #[test]
    fn a_folder_in_a_git_tree_is_found_whether_indexed_or_not() {
        let tree = std::env::temp_dir().join(format!("sounding-git-tree-{}", std::process::id()));
        std::fs::create_dir_all(tree.join(".git")).unwrap();
        let bare = tree.with_extension("git");
        std::fs::create_dir_all(bare.join("objects")).unwrap();
        std::fs::create_dir_all(bare.join("refs")).unwrap();
        std::fs::write(
            bare.join("HEAD"),
            "ref: refs/heads/main
",
        )
        .unwrap();
        let in_bare = super::git_tree_holding(&bare.join("imports").to_string_lossy());
        std::fs::remove_dir_all(&bare).unwrap();
        assert_eq!(
            in_bare,
            Some(bare.to_string_lossy().into_owned()),
            "a bare repository"
        );
        let inside = tree.join("imports").join("deeper");
        let found = super::git_tree_holding(&inside.to_string_lossy());
        let outside = super::git_tree_holding(&tree.parent().unwrap().to_string_lossy());
        std::fs::remove_dir_all(&tree).unwrap();
        assert_eq!(found, Some(tree.to_string_lossy().into_owned()));
        assert_eq!(super::git_tree_holding(""), None);
        assert_ne!(outside, Some(tree.to_string_lossy().into_owned()));
    }

    #[test]
    fn the_folders_are_saved_in_one_spelling() {
        assert_eq!(
            check(r"d:/work\\repos/", r"b:\platform").unwrap(),
            (r"D:\work\repos".to_owned(), r"B:\platform".to_owned())
        );
    }

    #[test]
    fn a_working_folder_inside_a_repository_is_not_created() {
        assert!(
            check("", r"B:\platform\new-folder").is_err(),
            "missing, inside B:\\platform"
        );
        assert!(check("", r"B:\platform\existing").is_ok(), "already there");
        assert!(
            check("", r"E:\work").is_ok(),
            "outside any repository, it may be created"
        );
    }

    #[test]
    fn the_two_folders_are_absolute_without_dot_steps_and_distinct() {
        assert!(
            check(r"D:\repos", r"B:\platform").is_ok(),
            "the working folder may be a repository"
        );
        assert!(check("", "").is_ok(), "both cleared");
        assert!(check(r"D:\repos", "").is_ok(), "one cleared");
        assert!(check("repos", "").is_err(), "relative");
        assert!(check(r"D:\repos\..\src\project", "").is_err(), "a .. step");
        assert!(check(r"D:\repos\.", "").is_err(), "a . step");
        assert!(
            check(r"D:\repos", "d:/repos/").is_err(),
            "the same folder written two ways"
        );
        assert!(
            check(r"D:\repos", r"D:\repos2").is_ok(),
            "a sibling with the same prefix"
        );
    }

    #[test]
    fn the_folder_of_every_repository_is_outside_any_indexed_repository() {
        assert!(
            check(r"d:\src\project\imports", "").is_err(),
            "inside an indexed repository"
        );
        assert!(
            check(r"D:\src\project", "").is_err(),
            "an indexed repository itself"
        );
        assert!(
            check(r"B:\platform\repos", "").is_err(),
            "inside the working repository"
        );
        assert!(
            check(r"D:\src\project2", "").is_ok(),
            "a sibling with the same prefix"
        );
        assert!(
            check(r"D:\src\\project\imports", "").is_err(),
            "a repeated separator"
        );
        assert!(
            check(r"D:\\repos", r"D:\repos").is_err(),
            "the same folder with a repeated separator"
        );
        assert!(
            check(r"D:\src\project.\imports", "").is_err(),
            "a trailing period Windows drops"
        );
        assert!(
            check(r"D:\src\project \imports", "").is_err(),
            "a trailing space Windows drops"
        );
        assert!(
            check(r"\\?\D:\src\project\imports", "").is_err(),
            "an extended-length prefix"
        );
        assert!(
            check(r"\\server\share\repos", "").is_err(),
            "a network share"
        );
        assert!(
            check(r"D:\repos\.config\x", "").is_ok(),
            "a step that starts with a period"
        );
    }
}

#[cfg(test)]
mod startup_and_apply_tests {
    use std::path::Path;

    /// REL-1: a newer index is explained in plain words; any other error keeps its text. Both name the index.
    #[test]
    fn the_index_dialog_says_what_happened_and_where() {
        let path = Path::new(r"C:\datos\Sounding\index.sqlite");
        let newer = super::index_open_message(
            path,
            &index::IndexError::SchemaTooNew {
                found: 13,
                supported: 6,
            },
        );
        assert!(newer.contains("versión más nueva de Sounding"), "{newer}");
        assert!(newer.contains("No se cambió nada"), "{newer}");
        assert!(newer.contains("la versión más reciente"), "{newer}");
        assert!(newer.contains(r"C:\datos\Sounding\index.sqlite"), "{newer}");
        let other = index::IndexError::UnknownRepository("x".to_owned());
        let text = super::index_open_message(path, &other);
        assert!(text.starts_with("No se pudo abrir el índice"), "{text}");
        assert!(text.contains(r"C:\datos\Sounding\index.sqlite"), "{text}");
        assert!(text.contains(&other.to_string()), "{text}");
        assert!(!text.contains("más nueva"), "{text}");
    }

    /// BUG-110: another fingerprint than the one shown writes nothing; an older caller sends none.
    #[test]
    fn apply_goes_on_only_with_the_plan_shown() {
        assert_eq!(super::plan_still_shown(Some("a"), "a"), Ok(()));
        assert_eq!(super::plan_still_shown(None, "a"), Ok(()));
        let refused = super::plan_still_shown(Some("a"), "b").unwrap_err();
        // ui/src/api.ts `PLAN_CHANGED`
        assert!(refused.starts_with("El plan cambió desde que se mostró"));
        assert!(refused.contains("no se escribió nada"));
    }
}

#[cfg(test)]
mod command_stack_tests {
    #[test]
    fn command_help_runs_on_the_expanded_stack() {
        let code = super::run_with_command_stack(|| cli::run(["sounding", "--help"]));
        assert_eq!(code, 0);
    }
}
