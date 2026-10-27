//! Tauri host: a thin IPC surface over the index and the read-only git reader.
//! Every repository path the webview can read comes from the index; the one
//! path the webview supplies is the folder the person picks to scan, and a scan
//! only reads it (git is opened read-only) and records it in the index.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod agents;
mod bridge;
mod capture;
mod console;
mod effort;
mod kb;
mod lumi;
mod pairing;
mod tools;

use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use domain::{CommitDiff, CommitInfo, FileEntry, WorktreeDiff};
use index::{CommitHit, FileHit, Index, RepositoryRow};
use serde::Serialize;
use tauri::State;

struct AppState {
    index: Mutex<Index>,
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

#[tauri::command]
fn index_location(state: State<'_, AppState>) -> String {
    state.index_path.clone()
}

#[tauri::command]
fn list_repositories(state: State<'_, AppState>) -> Result<Vec<RepositoryRow>, String> {
    with_index(&state, Index::repositories)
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
        roots
            .into_iter()
            .map(|root| {
                let snap = git::snapshot(&root, git::ScanLimits::default());
                (root, snap)
            })
            .collect::<Vec<_>>()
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
    for (root, snap) in snaps {
        let saved = snap
            .map_err(|e| report(&e))
            .and_then(|s| idx.save_snapshot(&s).map_err(|e| report(&e)));
        match saved {
            Ok(_) => out.saved += 1,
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
async fn scan_folder(state: State<'_, AppState>, path: String) -> Result<ScanReport, String> {
    let folder = PathBuf::from(path);
    let roots = tauri::async_runtime::spawn_blocking(move || git::discover(&folder, 3))
        .await
        .map_err(|e| report(&e))?
        .map_err(|e| report(&e))?;
    snapshot_and_save(&state, roots).await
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

/// Whether Lumi has a platform credential on this machine.
#[tauri::command]
fn lumi_status() -> bool {
    lumi::configured()
}

/// Lumi answers the conversation's last question over a summary of the chosen repository.
#[tauri::command]
async fn lumi_ask(
    state: State<'_, AppState>,
    repo_id: Option<i64>,
    turns: Vec<lumi::Turn>,
    utc_offset_minutes: i64,
    image: Option<lumi::Image>,
) -> Result<lumi::Answer, String> {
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
    tauri::async_runtime::spawn_blocking(move || lumi::ask(&turns, &context, image.as_ref()))
        .await
        .map_err(|e| report(&e))?
}

fn main() {
    // One binary (operator, 2026-10-26): no argument opens the window; `sounding mcp` is the MCP
    // bridge an agent starts, with no window and no index; any other argument is the command line.
    let args: Vec<std::ffi::OsString> = std::env::args_os().collect();
    if args.len() > 1 {
        if args[1] == "mcp" {
            std::process::exit(bridge::run());
        }
        console::attach();
        std::process::exit(cli::run(args));
    }
    let path = index::default_path();
    if let Some(dir) = path.parent()
        && let Err(e) = std::fs::create_dir_all(dir)
    {
        eprintln!("cannot create {}: {e}", dir.display());
        std::process::exit(1);
    }
    let index = match Index::open(&path) {
        Ok(i) => i,
        Err(e) => {
            eprintln!("cannot open index {}: {}", path.display(), report(&e));
            std::process::exit(1);
        }
    };
    let state = AppState {
        index: Mutex::new(index),
        index_path: path.display().to_string(),
    };
    let result = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            index_location,
            list_repositories,
            list_commits,
            commit_diff,
            worktree_diff,
            list_files,
            search,
            scan_folder,
            rescan_repositories,
            remove_repository,
            lumi_status,
            lumi_capture_screen,
            lumi_read_image,
            lumi_transcribe,
            repository_insights,
            repository_effort,
            estimate_change,
            knowledge_list,
            knowledge_generate,
            lumi_ask,
            agent_refuse,
            agent_peers,
            agent_forget,
            agent_clock
        ])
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
    app.run(move |_, event| {
        if let tauri::RunEvent::Exit = event
            && let Some(e) = &entry
        {
            let _ = std::fs::remove_file(e);
        }
    });
}
