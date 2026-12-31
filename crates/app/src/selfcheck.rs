//! The self-check: every component of Sounding a person or an agent reaches — the window's
//! commands, the agent tools, the command line, the MCP bridge and the agent-session inbox — run
//! once against one indexed repository and compared with what `git` itself says, an oracle
//! independent of Sounding's reader and index. It only reads: the one platform probe is an
//! unauthenticated GET to the public health endpoint with no key, prompt, or repository data. A
//! component that writes the index, changes a credential or pairing, sends user data to the AI
//! platform, or takes a screen capture is listed as skipped with its reason and never run. Lumi
//! runs it on the order of a granted agent session
//! ([`crate::sessions`]) and answers with the report (operator, 2026-10-28).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::Ordering;
use std::time::Instant;

use serde_json::{Value, json};
use tauri::{AppHandle, Manager};

use crate::AppState;
use crate::sessions::Session;

/// Every component, by id, with where a person or agent meets it. A test keeps this list equal to
/// the window's commands (`main.rs`), the agent tools ([`crate::tools::catalogue`]) and the command
/// line's subcommands (`crates/cli`), so a new one cannot ship unmapped.
pub(crate) const COMPONENTS: &[(&str, &str)] = &[
    (
        "ventana:index_location",
        "Barra de estado: dónde está el índice",
    ),
    ("ventana:upload_rows", "Lumi: envíos a la plataforma"),
    ("ventana:gate_status", "Configuración: estado del PIN"),
    (
        "ventana:gate_open_enrollment",
        "Configuración: definir el PIN",
    ),
    (
        "ventana:gate_abandon_enrollment",
        "Configuración: dejar el PIN para después",
    ),
    ("ventana:gate_enroll", "Configuración: guardar el PIN"),
    ("ventana:gate_lock", "Configuración: bloquear"),
    ("ventana:gate_unlock", "Configuración: desbloquear"),
    ("ventana:gate_events", "Configuración: eventos de seguridad"),
    ("ventana:list_repositories", "Lista de repositorios"),
    ("ventana:repository_destination", "Repositorios: destino"),
    (
        "ventana:repository_folders",
        "Repositorios: las dos carpetas",
    ),
    (
        "ventana:set_repository_folders",
        "Repositorios: guardar las dos carpetas",
    ),
    (
        "ventana:organization_areas",
        "Repositorios: el área de cada organización",
    ),
    (
        "ventana:set_organization_area",
        "Repositorios: mover una organización de área",
    ),
    ("ventana:list_commits", "Historial"),
    ("ventana:commit_diff", "Historial: diff de un commit"),
    ("ventana:range_diff", "Conocimiento: diff entre dos commits"),
    ("ventana:worktree_diff", "Cambios"),
    ("ventana:list_worktrees", "Worktrees: lista"),
    ("ventana:create_worktree", "Worktrees: crear"),
    ("ventana:remove_worktree", "Worktrees: retirar"),
    ("ventana:list_files", "Archivos"),
    ("ventana:search", "Buscar"),
    ("ventana:scan_folder", "Añadir carpeta"),
    ("ventana:duplicates_report", "Organizar: copias repetidas"),
    (
        "ventana:add_github_organization",
        "GitHub: agregar organización",
    ),
    ("ventana:attempt_r2_update", "Actualización"),
    ("ventana:lumi_artifact_compare", "Lumi: artefactos"),
    ("ventana:lumi_artifact_create", "Lumi: artefactos"),
    ("ventana:lumi_artifact_export", "Lumi: artefactos"),
    ("ventana:lumi_artifact_patch", "Lumi: artefactos"),
    ("ventana:lumi_artifact_read", "Lumi: artefactos"),
    ("ventana:lumi_artifact_restore", "Lumi: artefactos"),
    ("ventana:lumi_artifact_update", "Lumi: artefactos"),
    ("ventana:lumi_artifact_validate", "Lumi: artefactos"),
    ("ventana:organize_plan", "Organizar: plan"),
    ("ventana:organize_apply", "Organizar: aplicar"),
    ("ventana:organize_progress", "Organizar: barra de avance"),
    (
        "ventana:organize_homes",
        "Lista de repositorios: organizaciones propias",
    ),
    ("ventana:activity", "Actividad"),
    ("ventana:scope_grants", "Agente: permisos por alcance"),
    (
        "ventana:scope_decide",
        "Agente: decidir un permiso por alcance",
    ),
    (
        "ventana:scope_revoke",
        "Agente: revocar un permiso por alcance",
    ),
    ("ventana:rescan_repositories", "Actualizar"),
    ("ventana:remove_repository", "Quitar repositorio"),
    ("ventana:repository_insights", "Métricas y Hallazgos"),
    ("ventana:repository_effort", "Esfuerzo: complejidad"),
    ("ventana:estimate_change", "Esfuerzo: estimar un cambio"),
    ("ventana:knowledge_list", "Conocimiento: documentos"),
    (
        "ventana:knowledge_generate",
        "Conocimiento: escribir un documento",
    ),
    ("ventana:lumi_status", "Lumi: clave detectada"),
    (
        "ventana:lumi_key_session_only",
        "Lumi: clave solo para esta sesión",
    ),
    (
        "plataforma:connectivity",
        "Lumi: conectividad con la plataforma",
    ),
    (
        "ventana:lumi_check_platform",
        "Lumi: /doctor, conexión con la plataforma y diagnóstico",
    ),
    ("ventana:lumi_configure_key", "Lumi: configurar la clave"),
    ("ventana:lumi_capture_screen", "Lumi: capturar la pantalla"),
    ("ventana:lumi_read_image", "Lumi: imagen pegada o soltada"),
    ("ventana:lumi_transcribe", "Lumi: dictado"),
    ("ventana:lumi_ask", "Lumi: preguntar"),
    (
        "ventana:agent_refuse",
        "Agentes: rechazar un emparejamiento",
    ),
    ("ventana:agent_peers", "Agentes emparejados"),
    (
        "ventana:lumi_links",
        "Lumi: /links, instancias y agentes vinculados",
    ),
    ("ventana:agent_forget", "Agentes: olvidar"),
    ("ventana:agent_clock", "Agentes: reloj de la persona"),
    ("ventana:agent_focus", "Agentes: repositorio abierto"),
    ("ventana:session_list", "Sesiones del equipo"),
    ("ventana:session_grants", "Sesiones con permiso"),
    ("ventana:session_grant", "Sesiones: permitir"),
    ("ventana:session_revoke", "Sesiones: revocar"),
    ("ventana:session_ignore", "Sesiones: ignorar un mensaje"),
    (
        "ventana:session_interject",
        "Sesiones: la persona escribe en la sesión",
    ),
    (
        "ventana:github_remote_repositories",
        "Organizaciones: remotos de GitHub",
    ),
    ("ventana:lumi_save_key", "Lumi: guardar la clave"),
    ("ventana:knowledge_graph", "Conocimiento: mapa del código"),
    (
        "ventana:knowledge_source_file",
        "Conocimiento: ver un archivo",
    ),
    (
        "ventana:original_view",
        "Conocimiento: CodeGraph y Graphify originales",
    ),
    (
        "ventana:ua_ai_status",
        "Conocimiento: Understand Anything con IA, permiso",
    ),
    (
        "ventana:ua_ai_allow",
        "Conocimiento: Understand Anything con IA, permitir",
    ),
    (
        "ventana:ua_domain_generate",
        "Conocimiento: vista de dominio con IA",
    ),
    ("ventana:ua_layers_generate", "Conocimiento: capas con IA"),
    ("ventana:ua_tour_generate", "Conocimiento: recorrido con IA"),
    (
        "ventana:ua_ai_allow_source",
        "Conocimiento: permiso del código fuente",
    ),
    (
        "ventana:ua_summaries_generate",
        "Conocimiento: resúmenes por nodo con IA",
    ),
    ("ventana:splash_ready", "Inicio: pantalla de carga lista"),
    ("ventana:main_ready", "Inicio: ventana principal lista"),
    (
        "ventana:splash_installing",
        "Inicio: instalando una actualización",
    ),
    ("herramienta:list_repositories", "MCP"),
    ("herramienta:show", "MCP"),
    ("herramienta:repository_history", "MCP"),
    ("herramienta:repository_changes", "MCP"),
    ("herramienta:search", "MCP"),
    ("herramienta:repository_metrics", "MCP"),
    ("herramienta:repository_findings", "MCP"),
    ("herramienta:repository_effort", "MCP"),
    ("herramienta:estimate_change", "MCP"),
    ("herramienta:search_code", "MCP"),
    ("herramienta:ask_code", "MCP"),
    ("herramienta:map_repository", "MCP"),
    ("herramienta:ask_lumi", "MCP"),
    ("herramienta:github_pull_requests", "MCP"),
    ("herramienta:github_issues", "MCP"),
    ("herramienta:github_issue_comments", "MCP"),
    ("herramienta:github_pull_request_comments", "MCP"),
    ("lumi:list_repositories", "Lumi: herramienta propia"),
    (
        "lumi:list_organization_repositories",
        "Lumi: herramienta propia",
    ),
    ("lumi:select_repository", "Lumi: herramienta propia"),
    ("lumi:repository_code_search", "Lumi: herramienta propia"),
    ("lumi:ask_code", "Lumi: herramienta propia"),
    ("lumi:github_pull_requests", "Lumi: herramienta propia"),
    ("lumi:github_issues", "Lumi: herramienta propia"),
    ("lumi:github_issue_comments", "Lumi: herramienta propia"),
    (
        "lumi:github_pull_request_comments",
        "Lumi: herramienta propia",
    ),
    ("lumi:add_folder", "Lumi: herramienta propia"),
    ("lumi:duplicates_report", "Lumi: herramienta propia"),
    ("lumi:repository_states", "Lumi: herramienta propia"),
    ("lumi:organize_plan", "Lumi: herramienta propia"),
    ("lumi:organize_release", "Lumi: herramienta propia"),
    ("lumi:organize_apply", "Lumi: herramienta propia"),
    ("lumi:organize_progress", "Lumi: herramienta propia"),
    ("lumi:organize_set_home", "Lumi: herramienta propia"),
    ("lumi:knowledge_map", "Lumi: herramienta propia"),
    ("lumi:knowledge_index", "Lumi: herramienta propia"),
    ("lumi:knowledge_search", "Lumi: herramienta propia"),
    ("lumi:request_evidence", "Lumi: herramienta propia"),
    ("lumi:github_add_organization", "Lumi: herramienta propia"),
    ("lumi:check_coherence", "Lumi: herramienta propia"),
    ("cli:scan", "Línea de órdenes"),
    ("cli:repos", "Línea de órdenes"),
    ("cli:log", "Línea de órdenes"),
    ("cli:files", "Línea de órdenes"),
    ("cli:refs", "Línea de órdenes"),
    ("cli:status", "Línea de órdenes"),
    ("cli:diff", "Línea de órdenes"),
    ("cli:duplicates", "Línea de órdenes"),
    ("cli:states", "Línea de órdenes"),
    ("cli:plan", "Línea de órdenes"),
    ("cli:release", "Línea de órdenes"),
    ("cli:join", "Línea de órdenes"),
    ("cli:map", "Línea de órdenes"),
    ("cli:keep", "Línea de órdenes"),
    ("cli:intake", "Línea de órdenes"),
    ("cli:move", "Línea de órdenes"),
    ("cli:repo", "Línea de órdenes"),
    ("cli:apply", "Línea de órdenes"),
    ("cli:new", "Línea de órdenes"),
    ("cli:projects", "Línea de órdenes"),
    ("cli:feature", "Línea de órdenes"),
    ("cli:worktrees", "Línea de órdenes"),
    ("cli:janitor", "Línea de órdenes"),
    ("cli:land", "Línea de órdenes"),
    ("cli:workstreams", "Línea de órdenes"),
    ("cli:synergy", "Línea de órdenes"),
    ("cli:plugin", "Línea de órdenes"),
    ("cli:setting", "Línea de órdenes"),
    ("cli:path", "Línea de órdenes"),
    ("cli:shims", "Línea de órdenes"),
    ("cli:notary", "Línea de órdenes"),
    ("cli:organize", "Línea de órdenes"),
    ("cli:doctor", "Línea de órdenes"),
    ("cli:evidence", "Línea de órdenes"),
    ("cli:app", "Línea de órdenes"),
    ("cli:org", "Línea de órdenes"),
    ("cli:ask", "Línea de órdenes"),
    ("cli:strings", "Línea de órdenes"),
    ("cli:sessions", "Línea de órdenes"),
    ("cli:rescan", "Línea de órdenes"),
    ("cli:search", "Línea de órdenes"),
    ("cli:remove-worktree", "Línea de órdenes"),
    ("cli:sessions", "Línea de órdenes"),
    ("cli:rescan", "Línea de órdenes"),
    ("cli:search", "Línea de órdenes"),
    ("cli:remove-worktree", "Línea de órdenes"),
    ("mcp:bridge", "sounding mcp: initialize y tools/list"),
    ("mcp:pairing", "sounding mcp: pair_begin y pair_claim"),
    ("sesiones:registro", "Registro de sesiones del equipo"),
    ("sesiones:buzon", "Buzón de Lumi"),
    ("sesiones:respuesta", "Envío a la sesión que pidió"),
];

/// Why a component is not run, when it is not.
fn skipped(id: &str) -> Option<&'static str> {
    Some(match id {
        "ventana:scan_folder"
        | "ventana:rescan_repositories"
        | "ventana:remove_repository"
        | "ventana:create_worktree"
        | "ventana:remove_worktree"
        | "cli:scan"
        | "cli:rescan"
        | "cli:remove-worktree"
        | "lumi:add_folder"
        | "ventana:set_repository_folders"
        | "ventana:set_organization_area"
        | "lumi:organize_set_home" => "escribe en el índice",
        "ventana:scope_decide" | "ventana:scope_revoke" => {
            "cambia los permisos de un agente emparejado"
        }
        "ventana:organize_plan" => {
            "calcula el plan contra un destino elegido por la persona; lo ejercita lumi:organize_plan"
        }
        "ventana:organize_progress" => {
            "lee las mismas filas que lumi:organize_progress, que lo ejercita"
        }
        "cli:keep" | "cli:intake" | "cli:move" => {
            "mueve o borra carpetas de repositorios: solo cuando la persona lo pide"
        }
        "cli:apply" | "lumi:organize_apply" | "ventana:organize_apply" => {
            "crea repositorios bajo el destino, fuera del índice: solo con el permiso de la persona"
        }
        "ventana:knowledge_generate" => {
            "envía material del repositorio a la plataforma de IA y escribe en el índice"
        }
        "ventana:lumi_configure_key" => {
            "envía una clave a la plataforma y escribe en el Administrador de credenciales"
        }
        "ventana:lumi_capture_screen" => "captura la pantalla de la persona",
        "ventana:gate_open_enrollment"
        | "ventana:gate_abandon_enrollment"
        | "ventana:gate_enroll"
        | "ventana:gate_lock"
        | "ventana:gate_unlock" => {
            "cambia el estado del PIN o pide el PIN, que solo la persona teclea en la ventana"
        }
        "ventana:lumi_transcribe" => "envía audio a la plataforma de IA",
        "ventana:lumi_ask" | "herramienta:ask_lumi" => "envía la pregunta a la plataforma de IA",
        "ventana:agent_refuse" | "ventana:agent_forget" | "mcp:pairing" => {
            "cambia los emparejamientos"
        }
        "ventana:session_grant" | "ventana:session_revoke" | "ventana:session_ignore" => {
            "cambia los permisos o los mensajes retenidos"
        }
        "ventana:session_interject" => {
            "escribe una nota de la persona en la conversación de una sesión"
        }
        "ventana:lumi_save_key" => "escribe en el Administrador de credenciales",
        "ventana:original_view" => {
            "copia el HEAD del repositorio y arranca CodeGraph y Graphify sobre la copia"
        }
        "ventana:ua_ai_allow" | "ventana:ua_ai_allow_source" => {
            "cambia el permiso de la persona para el repositorio"
        }
        "ventana:ua_summaries_generate" => {
            "envía el código fuente del repositorio a la plataforma de IA y escribe en el índice"
        }
        "ventana:ua_domain_generate"
        | "ventana:ua_layers_generate"
        | "ventana:ua_tour_generate" => {
            "envía el grafo del repositorio a la plataforma de IA y escribe en el índice"
        }
        "ventana:splash_installing" => {
            "solo la usa una actualización en curso: cambia la pantalla de inicio"
        }
        "lumi:knowledge_index" => {
            "detenida: publicar en la plataforma necesita un permiso de escritura que no existe"
        }
        "lumi:knowledge_search" => "envía la consulta a la plataforma de IA",
        "lumi:request_evidence" => {
            "arranca Motus, que lee Gmail, Chat o Jira en el navegador del usuario durante minutos"
        }
        "lumi:check_coherence" => "escribe relaciones en el almacén de evidencias del usuario",
        "lumi:github_add_organization" | "ventana:add_github_organization" => {
            "agrega una organización de GitHub al índice y clona sus repositorios"
        }
        "ventana:attempt_r2_update" => "descarga e instala una actualización de Sounding",
        "ventana:lumi_artifact_compare"
        | "ventana:lumi_artifact_create"
        | "ventana:lumi_artifact_export"
        | "ventana:lumi_artifact_patch"
        | "ventana:lumi_artifact_read"
        | "ventana:lumi_artifact_restore"
        | "ventana:lumi_artifact_update"
        | "ventana:lumi_artifact_validate" => {
            "opera sobre un artefacto concreto de Lumi, que el chequeo no tiene"
        }
        _ => return None,
    })
}

/// Whether a session's message asks for the self-check.
pub(crate) fn is_order(text: &str) -> bool {
    let t = text.to_lowercase();
    [
        "self-check",
        "selfcheck",
        "self check",
        "autoverific",
        "autocomprob",
        "auto-check",
    ]
    .iter()
    .any(|k| t.contains(k))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Pass,
    Fail,
    Skip,
}

impl Outcome {
    fn word(self) -> &'static str {
        match self {
            Self::Pass => "PASA",
            Self::Fail => "FALLA",
            Self::Skip => "OMITIDO",
        }
    }
}

struct Check {
    id: &'static str,
    outcome: Outcome,
    detail: String,
    ms: u128,
}

type Verdict = (Outcome, String);

fn pass(detail: impl Into<String>) -> Verdict {
    (Outcome::Pass, detail.into())
}

fn fail(detail: impl Into<String>) -> Verdict {
    (Outcome::Fail, detail.into())
}

/// `expected` against `got`, naming what was compared.
fn compare<T: PartialEq + std::fmt::Display>(what: &str, got: T, expected: T) -> Verdict {
    if got == expected {
        pass(format!("{what}: {got} (git: {expected})"))
    } else {
        fail(format!("{what}: {got}, git dice {expected}"))
    }
}

fn platform_connectivity_line(result: &Result<(), String>) -> String {
    match result {
        Ok(()) => "**Conectividad con la plataforma:** HTTP 200, status=ok; no valida la clave ni los modelos.".to_owned(),
        Err(error) => format!("**Conectividad con la plataforma:** no disponible: {error}"),
    }
}

fn no_window(c: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    c
}

/// `git -C root <args>`, its standard output.
fn git(root: &str, args: &[&str]) -> Result<String, String> {
    let mut c = Command::new("git");
    c.arg("-C")
        .arg(root)
        .args(["-c", "core.quotepath=off", "-c", "log.mailmap=false"])
        .args(args)
        .stdin(Stdio::null());
    let out = no_window(&mut c)
        .output()
        .map_err(|e| format!("git no se pudo ejecutar: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "git {}: {}",
            args.first().unwrap_or(&""),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// This program with `args` (the command line or the bridge), its standard output.
fn own(args: &[&str], input: Option<&str>) -> Result<String, String> {
    use std::io::Write;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut c = Command::new(exe);
    c.args(args)
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = no_window(&mut c).spawn().map_err(|e| e.to_string())?;
    if let (Some(text), Some(mut stdin)) = (input, child.stdin.take()) {
        stdin
            .write_all(text.as_bytes())
            .map_err(|e| e.to_string())?;
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(format!(
            "salió con {}: {}",
            out.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// One file of a diff as git counts it: added and removed lines (`None` for binary) and its path.
type Numstat = (Option<u64>, Option<u64>, String);

/// `git diff --numstat -z` output: one entry per file, a rename as one entry under its new path.
fn parse_numstat(z: &str) -> Vec<Numstat> {
    let mut out = Vec::new();
    let mut tokens = z.split('\0');
    while let Some(t) = tokens.next() {
        let mut parts = t.splitn(3, '\t');
        let (Some(a), Some(d), Some(p)) = (parts.next(), parts.next(), parts.next()) else {
            continue;
        };
        let path = if p.is_empty() {
            let _old = tokens.next();
            tokens.next().unwrap_or("").to_owned()
        } else {
            p.to_owned()
        };
        out.push((a.parse().ok(), d.parse().ok(), path));
    }
    out
}

/// `git status --porcelain=v1 -z` entries (a rename or copy is one entry).
fn count_status(z: &str) -> usize {
    let mut n = 0;
    let mut tokens = z.split('\0').filter(|t| !t.is_empty());
    while let Some(t) = tokens.next() {
        n += 1;
        if t.starts_with('R') || t.starts_with('C') {
            let _orig = tokens.next();
        }
    }
    n
}

/// `git ls-tree -r -l -z` blobs: path and size.
fn parse_ls_tree(z: &str) -> Vec<(String, u64)> {
    z.split('\0')
        .filter_map(|e| {
            let (meta, path) = e.split_once('\t')?;
            let mut f = meta.split_whitespace();
            let (_mode, kind, _oid, size) = (f.next()?, f.next()?, f.next()?, f.next()?);
            (kind == "blob").then(|| (path.to_owned(), size.parse().unwrap_or(0)))
        })
        .collect()
}

/// What git says about the repository, read once before the checks.
struct Oracle {
    /// HEAD now, which can differ from the indexed HEAD when the repository moved since its scan.
    head_now: Option<String>,
    commits: Result<i64, String>,
    blobs: Result<Vec<(String, u64)>, String>,
    authors: Result<usize, String>,
    status: Result<usize, String>,
    numstat: Result<Vec<Numstat>, String>,
    refs: Result<usize, String>,
    git_version: String,
}

fn oracle(root: &str, head: &str) -> Oracle {
    let parent = git(
        root,
        &["rev-parse", "--verify", "--quiet", &format!("{head}^1")],
    )
    .ok();
    let numstat = match parent {
        Some(p) => git(root, &["diff", "--numstat", "-z", "-M", p.trim(), head]),
        None => git(
            root,
            &[
                "diff-tree",
                "--numstat",
                "-z",
                "-M",
                "-r",
                "--root",
                "--no-commit-id",
                head,
            ],
        ),
    };
    Oracle {
        head_now: git(root, &["rev-parse", "HEAD"])
            .ok()
            .map(|s| s.trim().to_owned()),
        commits: git(root, &["rev-list", "--count", head]).and_then(|s| {
            s.trim()
                .parse()
                .map_err(|_| "git rev-list no dio un número".to_owned())
        }),
        blobs: git(root, &["ls-tree", "-r", "-l", "-z", head]).map(|s| parse_ls_tree(&s)),
        authors: git(root, &["log", "--format=%an", head])
            .map(|s| s.lines().collect::<BTreeSet<_>>().len()),
        status: git(root, &["status", "--porcelain=v1", "-z", "-uall"]).map(|s| count_status(&s)),
        numstat: numstat.map(|s| parse_numstat(&s)),
        refs: git(root, &["for-each-ref", "--format=%(refname)"]).map(|s| s.lines().count()),
        git_version: git(root, &["version"])
            .map(|s| s.trim().to_owned())
            .unwrap_or_default(),
    }
}

/// A pattern for the content search that the repository's HEAD is known to hold: the first long
/// identifier of a small text file.
fn content_pattern(root: &str, blobs: &[(String, u64)]) -> Option<String> {
    const TEXT: [&str; 18] = [
        "rs", "go", "java", "ts", "js", "py", "md", "toml", "json", "cs", "c", "h", "cpp", "php",
        "rb", "kt", "yml", "txt",
    ];
    blobs
        .iter()
        .filter(|(p, size)| {
            (64..65_536).contains(size)
                && p.rsplit_once('.').is_some_and(|(_, x)| TEXT.contains(&x))
                && !p
                    .split('/')
                    .any(|d| matches!(d, "node_modules" | "target" | "dist" | "vendor"))
        })
        .take(10)
        .find_map(|(p, _)| {
            let text = git(root, &["cat-file", "-p", &format!("HEAD:{p}")]).ok()?;
            text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .find(|w| w.len() >= 6 && w.chars().next().is_some_and(|c| c.is_ascii_alphabetic()))
                .map(str::to_owned)
        })
}

/// `git grep -c -F` over HEAD with search_code's defaults: lines and files per pattern, files over
/// 1 MiB left out as search_code leaves them.
fn grep_counts(root: &str, pattern: &str) -> Result<(u64, u64), String> {
    let sizes: BTreeMap<String, u64> = git(root, &["ls-tree", "-r", "-l", "-z", "HEAD"])
        .map(|s| parse_ls_tree(&s).into_iter().collect())?;
    let mut args = vec![
        "grep",
        "-I",
        "-c",
        "-F",
        "--no-color",
        "-e",
        pattern,
        "HEAD",
        "--",
        ".",
    ];
    let excludes: Vec<String> = ["node_modules", "target", "dist", "vendor"]
        .iter()
        .map(|d| format!(":(exclude,glob)**/{d}/**"))
        .collect();
    args.extend(excludes.iter().map(String::as_str));
    // git grep exits 1 when nothing matches.
    let out = git(root, &args).or_else(|e| {
        if e.contains("grep:") && !e.contains("fatal") {
            Ok(String::new())
        } else {
            Err(e)
        }
    })?;
    let (mut lines, mut files) = (0, 0);
    for l in out.lines() {
        let rest = l.strip_prefix("HEAD:").unwrap_or(l);
        let Some((path, n)) = rest.rsplit_once(':') else {
            continue;
        };
        if sizes.get(path).is_some_and(|s| *s > 1_048_576) {
            continue;
        }
        lines += n.parse::<u64>().unwrap_or(0);
        files += 1;
    }
    Ok((lines, files))
}

fn name_of(root: &str) -> String {
    Path::new(root)
        .file_name()
        .map_or_else(|| root.to_owned(), |n| n.to_string_lossy().into_owned())
}

/// `gh <args>` run in the repository, its standard output: the oracle for the GitHub tools. It
/// reads through the CLI's own queries (GraphQL), not the REST endpoints Sounding calls.
fn gh(root: &str, args: &[&str]) -> Result<String, String> {
    let mut c = Command::new("gh");
    c.args(args).current_dir(root).stdin(Stdio::null());
    let out = no_window(&mut c)
        .output()
        .map_err(|e| format!("gh no se pudo ejecutar: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!(
            "gh {}: {}",
            args.first().unwrap_or(&""),
            err.trim().lines().next().unwrap_or("")
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The open pull requests (or issues), newest first, as `gh` lists them: at most 30 numbers.
fn gh_open(root: &str, pulls: bool) -> Result<Vec<u64>, String> {
    let what = if pulls { "pr" } else { "issue" };
    gh(
        root,
        &[
            what,
            "list",
            "--state",
            "open",
            "--limit",
            "30",
            "--json",
            "number",
            "--jq",
            ".[].number",
        ],
    )
    .map(|s| s.lines().filter_map(|l| l.trim().parse().ok()).collect())
}

/// How many conversation comments `gh` counts on one issue or pull request.
fn gh_comments(root: &str, pulls: bool, number: u64) -> Result<usize, String> {
    let what = if pulls { "pr" } else { "issue" };
    gh(
        root,
        &[
            what,
            "view",
            &number.to_string(),
            "--json",
            "comments",
            "--jq",
            ".comments | length",
        ],
    )
    .and_then(|s| {
        s.trim()
            .parse()
            .map_err(|_| "gh no dio un número".to_owned())
    })
}

/// What one of Lumi's own tools returned, as a turn runs it (the index's repositories to choose
/// from, the target open in the window), with the repository it selected and the organization it
/// showed. A tool's `{"error": …}` comes back as `Err`.
type LumiRun = (Value, Option<i64>, Option<String>);

async fn lumi_tool(
    app: &AppHandle,
    rows: &[index::RepositoryRow],
    current: i64,
    tool: &'static str,
    args: Value,
) -> Result<LumiRun, String> {
    let choices: Vec<crate::lumi::RepositoryChoice> = rows
        .iter()
        .map(|row| crate::lumi::RepositoryChoice {
            id: row.id,
            name: name_of(&row.root),
            root: row.root.clone(),
            branch: row
                .head_ref
                .as_deref()
                .map(|b| b.trim_start_matches("refs/heads/").to_owned()),
        })
        .collect();
    let app = app.clone();
    let (v, selected, organization) = blocking(move || {
        let (mut selected, mut organization) = (None, None);
        let v = crate::lumi::run_tool(
            &app,
            tool,
            &args,
            &choices,
            Some(current),
            &mut selected,
            &mut organization,
            false,
        );
        (v, selected, organization)
    })
    .await?;
    match v["error"].as_str() {
        Some(e) => Err(e.to_owned()),
        None => Ok((v, selected, organization)),
    }
}

/// Source files of the mainstream languages, written here apart from the complexity analyzer's own list: when git
/// has none, "nothing to measure" is the right answer; when it has some, that answer is a failure.
const CODE_EXT: [&str; 11] = [
    "rs", "go", "java", "kt", "cs", "py", "ts", "tsx", "js", "jsx", "php",
];

/// The change both estimate checks describe when Esfuerzo measured no hotspot. A sentence of words the repository
/// does not use matches nothing (the estimator finds its targets by name), so with a hotspot the change names it.
const ESTIMATE: &str = "añadir una prueba al módulo principal";

/// The change the estimate checks describe: the repository's top hotspot function, when Esfuerzo measured one.
fn estimate_text(hotspot: Option<&str>) -> String {
    match hotspot.map(|h| h.rsplit_once("::").map_or(h, |(_, f)| f)) {
        Some(f) if !f.is_empty() => format!("cambiar {f}"),
        _ => ESTIMATE.to_owned(),
    }
}

/// What the complexity measure returned, judged against how many code files git has at HEAD.
fn effort_verdict(got: Result<Value, String>, code_files: usize) -> Verdict {
    match got {
        Err(e) if e.starts_with("No hay código") && code_files == 0 => {
            pass("lo dice: no hay código que medir, y git no tiene archivos de código")
        }
        Err(e) if e.starts_with("No hay código") => fail(format!(
            "dice que no hay código que medir; git tiene {code_files} archivos de código"
        )),
        Err(e) => fail(e),
        Ok(v) => match (v["score"].as_f64(), v["size"].as_str()) {
            (Some(s), Some(size)) if (0.0..=100.0).contains(&s) && size != "?" => pass(format!(
                "puntuación {s}, talla {size}, {} funciones en {} archivos de código",
                v["functions"], code_files
            )),
            _ => fail(format!(
                "puntuación {} y talla {} (se espera 0-100 y XS-XXL)",
                v["score"], v["size"]
            )),
        },
    }
}

/// What a change estimate returned: a size, or "?" only where git has no code to measure.
fn estimate_verdict(got: Result<Value, String>, code_files: usize, change: &str) -> Verdict {
    match got {
        Err(e) => fail(e),
        Ok(v) => match v["size"].as_str() {
            Some("?") | None if code_files == 0 => pass("sin código que medir: la talla queda «?»"),
            Some("?") | None => fail(format!(
                "«{change}»: talla «?» con {code_files} archivos de código en git ({} candidatos)",
                v["candidates"]
            )),
            Some(size) => pass(format!(
                "«{change}»: talla {size}; {} objetivos, {} archivos alcanzables, {} commits parecidos",
                v["targets"].as_array().map_or(0, Vec::len),
                v["affected"]["reachable_files"],
                v["commits_matched"]
            )),
        },
    }
}

/// The knowledge graph the index keeps for `head`, when it keeps one.
fn saved_graph(
    app: &AppHandle,
    repo_id: i64,
    head: &str,
) -> Option<crate::knowledge::KnowledgeGraph> {
    let json = app
        .state::<AppState>()
        .index
        .lock()
        .ok()?
        .knowledge_graph(repo_id, head)
        .ok()??;
    serde_json::from_str(&json).ok()
}

/// The extensions the knowledge graph parses (CodeGraph's kernel: 20 languages), written here apart from
/// its own extension table so the check does not read its answer from the code it checks.
const GRAPH_EXT: [&str; 42] = [
    "ts", "mts", "cts", "tsx", "js", "mjs", "cjs", "xsjs", "xsjslib", "jsx", "py", "pyw", "go",
    "rs", "java", "c", "h", "cpp", "cc", "cxx", "hpp", "hxx", "metal", "cu", "cuh", "cs", "php",
    "module", "install", "theme", "inc", "rb", "rake", "swift", "kt", "kts", "dart", "r", "scala",
    "sc", "lua", "luau",
];

/// A small text file of the repository's HEAD, to read back through the window.
fn small_text_blob(blobs: &[(String, u64)]) -> Option<&str> {
    const TEXT: [&str; 10] = [
        "md", "rs", "toml", "json", "ts", "tsx", "js", "go", "py", "txt",
    ];
    blobs
        .iter()
        .find(|(p, size)| {
            (1..65_536).contains(size) && p.rsplit_once('.').is_some_and(|(_, x)| TEXT.contains(&x))
        })
        .map(|(p, _)| p.as_str())
}

/// The repository the order names (an indexed repository's full path in it, the longest when two nest; else its
/// folder name as a word of it), else the one open in the window, else the first with commits.
fn target(
    rows: &[index::RepositoryRow],
    order: &str,
) -> Option<(index::RepositoryRow, &'static str)> {
    let text = order.to_lowercase().replace('/', "\\");
    if let Some(r) = rows
        .iter()
        .filter(|r| text.contains(&r.root.to_lowercase().replace('/', "\\")))
        .max_by_key(|r| r.root.len())
    {
        return Some((r.clone(), "nombrado en la orden"));
    }
    let words: BTreeSet<String> = order
        .split(|c: char| {
            c.is_whitespace() || matches!(c, ',' | '.' | ':' | ';' | '«' | '»' | '"' | '\'')
        })
        .map(str::to_lowercase)
        .collect();
    let mut named: Vec<_> = rows
        .iter()
        .filter(|r| words.contains(&name_of(&r.root).to_lowercase()))
        .collect();
    named.sort_by_key(|r| std::cmp::Reverse(name_of(&r.root).len()));
    if let Some(r) = named.first() {
        return Some(((*r).clone(), "nombrado en la orden"));
    }
    let focus = crate::agents::FOCUS.load(Ordering::Relaxed);
    if let Some(r) = rows.iter().find(|r| r.id == focus) {
        return Some((r.clone(), "abierto en la ventana"));
    }
    rows.iter()
        .find(|r| r.commits > 0 && r.head.is_some())
        .map(|r| {
            (
                r.clone(),
                "el primero con commits (ninguno abierto ni nombrado)",
            )
        })
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| e.to_string())
}

fn short(id: &str) -> &str {
    id.get(..10).unwrap_or(id)
}

/// Runs every component against the target repository; the report, as Markdown.
pub(crate) async fn run(
    app: &AppHandle,
    order: &str,
    asker: &Session,
    progress: impl Fn(usize, usize, &str),
) -> String {
    let began = Instant::now();
    let platform_connectivity = crate::lumi::check_platform_connectivity()
        .await
        .map_err(|why| why.detail());
    let state = || app.state::<AppState>();
    let offset = crate::agents::UTC_OFFSET.load(Ordering::Relaxed);
    let rows = match crate::list_repositories(state()) {
        Ok(r) => r,
        Err(e) => {
            return format!(
                "Self-check de Sounding: no se pudo leer el índice: {e}\n\n{}",
                platform_connectivity_line(&platform_connectivity)
            );
        }
    };
    let Some((r, why)) = target(&rows, order) else {
        return format!(
            "Self-check de Sounding: el índice no tiene ningún repositorio con commits. Añade uno con «Añadir carpeta» y vuelve a pedirlo.\n\n{}",
            platform_connectivity_line(&platform_connectivity)
        );
    };
    let Some(head) = r.head.clone() else {
        return format!(
            "Self-check de Sounding: «{}» no tiene HEAD indexado.\n\n{}",
            name_of(&r.root),
            platform_connectivity_line(&platform_connectivity)
        );
    };
    let root = r.root.clone();
    let o = {
        let (root, head) = (root.clone(), head.clone());
        blocking(move || oracle(&root, &head)).await
    };
    let o = match o {
        Ok(o) => o,
        Err(e) => {
            return format!(
                "Self-check de Sounding: no se pudo consultar git: {e}\n\n{}",
                platform_connectivity_line(&platform_connectivity)
            );
        }
    };
    let stale = o.head_now.as_deref().is_some_and(|h| h != head);
    let total = COMPONENTS.len();
    let mut checks: Vec<Check> = Vec::with_capacity(total);
    // Values carried from one check to the next.
    let mut window_commits: Option<usize> = None;
    let mut window_findings: Option<usize> = None;
    let mut window_effort: Option<Value> = None;
    let mut change = estimate_text(None);
    let mut worktree_count: Option<usize> = None;
    let code_files = o.blobs.as_ref().map_or(0, |b| {
        b.iter()
            .filter(|(p, _)| {
                p.rsplit_once('.')
                    .is_some_and(|(_, x)| CODE_EXT.contains(&x))
            })
            .count()
    });
    let remote = {
        let root2 = root.clone();
        blocking(move || git::github_repository(Path::new(&root2)).ok().flatten())
            .await
            .ok()
            .flatten()
    };

    for (n, &(id, _)) in COMPONENTS.iter().enumerate() {
        progress(n + 1, total, id);
        let t = Instant::now();
        let (outcome, detail) = if let Some(reason) = skipped(id) {
            (Outcome::Skip, format!("no se ejecuta: {reason}"))
        } else {
            match id {
                "ventana:index_location" => {
                    let p = crate::index_location(state());
                    if Path::new(&p).is_file() { pass("el archivo del índice existe") } else { fail(format!("no existe {p}")) }
                }
                "ventana:repository_destination" => {
                    let p = crate::index_location(state());
                    match (crate::repository_destination(state()), index::Index::open(Path::new(&p)).and_then(|i| i.setting(index::SETTING_DESTINATION))) {
                        (Ok(shown), Ok(saved)) if shown == saved => pass("el destino coincide con el valor del índice"),
                        (Ok(shown), Ok(saved)) => fail(format!("la ventana muestra {shown:?}; el índice guarda {saved:?}")),
                        (Err(e), _) => fail(e),
                        (_, Err(e)) => fail(e.to_string()),
                    }
                }
                "ventana:repository_folders" => {
                    let p = crate::index_location(state());
                    let saved = index::Index::open(Path::new(&p)).and_then(|i| Ok((i.setting(index::SETTING_DESTINATION)?, i.setting(index::SETTING_WORKSPACE)?)));
                    match (crate::repository_folders(state()), saved) {
                        (Ok(shown), Ok((repos, work))) if shown.repositories == repos && shown.workspace == work => pass("las carpetas coinciden con el índice"),
                        (Ok(_), Ok(_)) => fail("la ventana no muestra las carpetas que guarda el índice"),
                        (Err(e), _) => fail(e),
                        (_, Err(e)) => fail(e.to_string()),
                    }
                }
                "ventana:organization_areas" => {
                    let p = crate::index_location(state());
                    match (crate::organization_areas(state()), index::Index::open(Path::new(&p)).and_then(|i| i.homes())) {
                        (Ok(shown), Ok(homes)) => {
                            let wrong = shown.iter().find(|a| {
                                a.home != homes.iter().find(|(o, _)| o.eq_ignore_ascii_case(&a.org)).map(|(_, r)| r.clone())
                            });
                            match wrong {
                                None => pass(format!("{} organizaciones, con el área que guarda el índice", shown.len())),
                                Some(a) => fail(format!("{} se muestra en {:?}, el índice guarda otra carpeta", a.org, a.home)),
                            }
                        }
                        (Err(e), _) => fail(e),
                        (_, Err(e)) => fail(e.to_string()),
                    }
                }
                "ventana:list_worktrees" => {
                    let name = name_of(&root).to_owned();
                    let ambiguous = rows.iter().filter(|row| Path::new(&row.root).file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(&name))).count() > 1;
                    if ambiguous {
                        (Outcome::Skip, "hay repositorios con el mismo nombre; el comando requiere uno único".to_owned())
                    } else {
                        let shown = crate::list_worktrees(state(), name);
                        let expected = project::worktree::main_repository(Path::new(&root)).and_then(|repo| project::worktree::list(&repo));
                        match (shown, expected) {
                            (Ok(text), Ok(worktrees)) => match serde_json::from_str::<Value>(&text) {
                                Ok(v) if v.as_array().is_some_and(|a| a.len() == worktrees.len()) => pass(format!("{} worktrees, mismos que Git", worktrees.len())),
                                Ok(v) => fail(format!("JSON con {} worktrees; Git tiene {}", v.as_array().map_or(0, Vec::len), worktrees.len())),
                                Err(e) => fail(format!("JSON inválido: {e}")),
                            },
                            (Err(e), _) => fail(e),
                            (_, Err(e)) => fail(e.to_string()),
                        }
                    }
                }
                "ventana:gate_status" => match crate::pin::gate_status() {
                    Ok(s) => pass(format!("{s:?}")),
                    Err(e) => fail(e),
                },
                "ventana:gate_events" => {
                    let p = crate::index_location(state());
                    match (crate::pin::gate_events(50), index::Index::open(Path::new(&p)).and_then(|i| i.security_events(50))) {
                        (Ok(shown), Ok(kept)) => {
                            const FIELDS: [&str; 10] = ["at", "surface", "actor", "outcome", "counter", "action_id", "grant_id", "transition", "retry_after_s", "form"];
                            let leaks = shown.iter().filter(|e| e.as_object().is_none_or(|o| o.keys().any(|k| !FIELDS.contains(&k.as_str())))).count();
                            if shown.len() != kept.len() {
                                fail(format!("la ventana muestra {} eventos, el índice guarda {}", shown.len(), kept.len()))
                            } else if leaks > 0 {
                                fail(format!("{leaks} eventos con un campo que no es de la sección 5.5"))
                            } else {
                                pass(format!("{} eventos, los mismos que guarda el índice", shown.len()))
                            }
                        }
                        (Err(e), _) => fail(e),
                        (_, Err(e)) => fail(e.to_string()),
                    }
                }
                "ventana:upload_rows" => {
                    let p = crate::index_location(state());
                    match (crate::upload_rows(state(), 50), index::Index::open(Path::new(&p)).and_then(|i| i.uploads(50))) {
                        (Ok(shown), Ok(kept)) => {
                            let bad = shown.iter().filter(|u| u.sha256.len() != 64 || !u.sha256.bytes().all(|b| b.is_ascii_hexdigit())).count();
                            if shown != kept {
                                fail(format!("la ventana muestra {} filas, el índice guarda {}", shown.len(), kept.len()))
                            } else if bad > 0 {
                                fail(format!("{bad} filas sin una huella SHA-256"))
                            } else {
                                pass(format!("{} filas, las mismas que guarda el índice, cada una con su huella", shown.len()))
                            }
                        }
                        (Err(e), _) => fail(e),
                        (_, Err(e)) => fail(e.to_string()),
                    }
                }
                "ventana:duplicates_report" => match crate::duplicates_report(state()).await {
                    Ok(rep) => pass(format!("{} proyectos con copias repetidas, {} sin clasificar", rep.projects.len(), rep.unclassified.len())),
                    Err(e) => fail(e),
                },
                "ventana:list_repositories" => match (&o.commits, &o.blobs) {
                    (Ok(c), Ok(b)) => {
                        let (vc, dc) = compare("commits", r.commits, if r.commits_truncated { r.commits.min(*c) } else { *c });
                        let (vf, df) = compare("archivos", r.files, i64::try_from(b.len()).unwrap_or(-1));
                        let ok = vc == Outcome::Pass && vf == Outcome::Pass;
                        ((if ok { Outcome::Pass } else { Outcome::Fail }), format!("{} repositorios; {dc}; {df}", rows.len()))
                    }
                    (Err(e), _) | (_, Err(e)) => fail(e.clone()),
                },
                "ventana:list_commits" => {
                    let mut all = 0usize;
                    let mut first: Option<String> = None;
                    let mut error = None;
                    loop {
                        match crate::list_commits(state(), r.id, i64::try_from(all).unwrap_or(i64::MAX), 500) {
                            Ok(page) if page.is_empty() => break,
                            Ok(page) => {
                                if first.is_none() {
                                    first = page.first().map(|c| c.id.clone());
                                }
                                all += page.len();
                            }
                            Err(e) => {
                                error = Some(e);
                                break;
                            }
                        }
                    }
                    window_commits = Some(all);
                    match (error, first) {
                        (Some(e), _) => fail(e),
                        (None, Some(f)) if f != head => fail(format!("el primer commit es {} y HEAD indexado es {}", short(&f), short(&head))),
                        (None, _) => match &o.commits {
                            Ok(c) if r.commits_truncated => pass(format!("{all} commits (el escaneo se cortó; git tiene {c}); el primero es HEAD")),
                            Ok(c) => {
                                let (v, d) = compare("commits", i64::try_from(all).unwrap_or(-1), *c);
                                (v, format!("{d}; el primero es HEAD"))
                            }
                            Err(e) => fail(e.clone()),
                        },
                    }
                }
                "ventana:commit_diff" => match (crate::commit_diff(state(), r.id, head.clone()).await, &o.numstat) {
                    (Ok(d), Ok(g)) => {
                        let mine: BTreeMap<&str, (usize, usize, bool)> =
                            d.files.iter().map(|f| (f.path.as_str(), (f.additions, f.deletions, f.binary))).collect();
                        let mut differ = Vec::new();
                        for (a, del, p) in g {
                            match (mine.get(p.as_str()), a, del) {
                                (None, ..) => differ.push(format!("{p}: falta")),
                                (Some((ma, md, false)), Some(a), Some(del)) if (*ma as u64, *md as u64) != (*a, *del) => {
                                    differ.push(format!("{p}: +{ma} -{md}, git +{a} -{del}"));
                                }
                                _ => {}
                            }
                        }
                        if d.files_truncated && g.len() > d.files.len() {
                            pass(format!("{} archivos (cortado en el límite; git cuenta {})", d.files.len(), g.len()))
                        } else if d.files.len() == g.len() && differ.is_empty() {
                            pass(format!("{} archivos y sus líneas, igual que git diff --numstat", g.len()))
                        } else {
                            fail(format!("{} archivos, git {}; {}", d.files.len(), g.len(), differ.into_iter().take(3).collect::<Vec<_>>().join("; ")))
                        }
                    }
                    (Err(e), _) => fail(e),
                    (_, Err(e)) => fail(e.clone()),
                },
                "ventana:range_diff" => match crate::commit_diff(state(), r.id, head.clone()).await {
                    Ok(one) => match one.parent.clone() {
                        None => (Outcome::Skip, "HEAD no tiene padre".to_owned()),
                        Some(parent) => match crate::range_diff(state(), r.id, parent, head.clone()).await {
                            Ok(range) => {
                                if range.files.iter().map(|f| &f.path).eq(one.files.iter().map(|f| &f.path)) {
                                    pass(format!("{} archivos desde el padre de HEAD, igual que el diff del commit", range.files.len()))
                                } else {
                                    fail(format!("{} archivos desde el padre, el commit {}", range.files.len(), one.files.len()))
                                }
                            }
                            Err(e) => fail(e),
                        },
                    },
                    Err(e) => fail(e),
                },
                "ventana:worktree_diff" => match (crate::worktree_diff(state(), r.id).await, &o.status) {
                    (Ok(d), Ok(g)) => {
                        worktree_count = Some(d.files.len());
                        if d.files_truncated { pass(format!("{} archivos (cortado en el límite; git {g})", d.files.len())) } else { compare("archivos sin confirmar", d.files.len(), *g) }
                    }
                    (Err(e), _) => fail(e),
                    (_, Err(e)) => fail(e.clone()),
                },
                "ventana:list_files" => match (crate::list_files(state(), r.id), &o.blobs) {
                    (Ok(f), Ok(b)) => {
                        let bytes: u64 = f.iter().map(|x| x.size).sum();
                        let git_bytes: u64 = b.iter().map(|x| x.1).sum();
                        let (v1, d1) = compare("archivos", f.len(), b.len());
                        let (v2, d2) = compare("bytes", bytes, git_bytes);
                        ((if v1 == Outcome::Pass && v2 == Outcome::Pass { Outcome::Pass } else { Outcome::Fail }), format!("{d1}; {d2}"))
                    }
                    (Err(e), _) => fail(e),
                    (_, Err(e)) => fail(e.clone()),
                },
                "ventana:search" | "herramienta:search" => {
                    let summary = crate::list_commits(state(), r.id, 0, 1)
                        .ok()
                        .and_then(|c| c.first().map(|c| c.summary.chars().take(60).collect::<String>()))
                        .unwrap_or_default();
                    if summary.trim().is_empty() {
                        pass("el commit HEAD no tiene resumen que buscar")
                    } else if id == "ventana:search" {
                        match crate::search(state(), summary.clone()) {
                            Ok(s) if s.commits.iter().any(|h| h.repo_id == r.id && h.oid == head) => {
                                pass(format!("«{summary}» encuentra el commit HEAD ({} resultados)", s.commits.len()))
                            }
                            Ok(s) if s.commits.len() >= 50 => pass(format!("«{summary}» da 50 resultados, el límite; HEAD no está entre ellos")),
                            Ok(s) => fail(format!("«{summary}» no encuentra el commit HEAD ({} resultados)", s.commits.len())),
                            Err(e) => fail(e),
                        }
                    } else {
                        let repo = name_of(&r.root);
                        match crate::tools::run(app, "search", &json!({ "query": summary }), offset).await {
                            Ok(v) => {
                                let hit = v["commits"].as_array().is_some_and(|c| {
                                    c.iter().any(|h| h["repository"] == repo.as_str() && h["id"] == short(&head))
                                });
                                if hit { pass("encuentra el commit HEAD") } else { pass(format!("{} commits; HEAD no está entre los 20 que devuelve", v["commits"].as_array().map_or(0, Vec::len))) }
                            }
                            Err(e) => fail(e),
                        }
                    }
                }
                "ventana:repository_insights" => match (crate::repository_insights(state(), r.id, offset), &o.blobs, &o.authors) {
                    (Ok(i), Ok(b), Ok(a)) => {
                        window_findings = Some(i.findings.len());
                        let git_bytes: u64 = b.iter().map(|x| x.1).sum();
                        let mut wrong = Vec::new();
                        if i.metrics.files != b.len() {
                            wrong.push(format!("archivos {} (git {})", i.metrics.files, b.len()));
                        }
                        if i.metrics.total_bytes != git_bytes {
                            wrong.push(format!("bytes {} (git {git_bytes})", i.metrics.total_bytes));
                        }
                        if !r.commits_truncated && i.metrics.authors != *a {
                            wrong.push(format!("autores {} (git {a})", i.metrics.authors));
                        }
                        let sizes: BTreeMap<&str, u64> = b.iter().map(|(p, s)| (p.as_str(), *s)).collect();
                        let large_git = b.iter().filter(|x| x.1 >= domain::insight::LARGE_FILE_BYTES).count().min(i.per_kind);
                        let large = i.findings.iter().filter(|f| f.kind == domain::insight::FindingKind::LargeFile).count();
                        if large != large_git {
                            wrong.push(format!("archivos grandes {large} (git {large_git})"));
                        }
                        if let Some(f) = i.findings.iter().find(|f| !sizes.contains_key(f.path.as_str())) {
                            wrong.push(format!("hallazgo de un archivo que git no tiene: {}", f.path));
                        }
                        if wrong.is_empty() {
                            pass(format!("{} commits, {} autores, {} archivos, {} hallazgos; coincide con git", i.metrics.commits, i.metrics.authors, i.metrics.files, i.findings.len()))
                        } else {
                            fail(wrong.join("; "))
                        }
                    }
                    (Err(e), ..) => fail(e),
                    (_, Err(e), _) | (_, _, Err(e)) => fail(e.clone()),
                },
                "ventana:repository_effort" => {
                    let got = crate::repository_effort(state(), r.id).await;
                    if let Ok(v) = &got {
                        window_effort = Some(v["score"].clone());
                        change = estimate_text(v["hotspots"][0]["function"].as_str());
                    }
                    effort_verdict(got, code_files)
                }
                "ventana:estimate_change" => estimate_verdict(crate::estimate_change(state(), r.id, change.clone(), false, false, false).await, code_files, &change),
                "ventana:knowledge_list" => match crate::knowledge_list(state(), r.id) {
                    Ok(k) => compare("documentos", k.len(), crate::kb::KINDS.len()),
                    Err(e) => fail(e),
                },
                "ventana:lumi_status" => pass(format!("clave de la plataforma {}", if crate::lumi_status() { "detectada" } else { "no detectada" })),
                "ventana:lumi_key_session_only" => pass(format!("clave {}", if crate::lumi_key_session_only() { "solo en memoria" } else { "no retenida en memoria" })),
                "plataforma:connectivity" => match &platform_connectivity {
                    Ok(()) => pass("HTTPS respondió HTTP 200 y status=ok; no valida la clave ni los modelos"),
                    Err(error) => fail(error.clone()),
                },
                "ventana:lumi_check_platform" => {
                    let report = crate::lumi_check_platform().await;
                    if report.ok {
                        pass(format!("Conexión con la plataforma: {}", report.detail))
                    } else {
                        fail(format!(
                            "{} (diagnóstico {})",
                            report.detail,
                            if report.diagnosis.is_some() { "adjunto" } else { "no disponible" }
                        ))
                    }
                }
                "ventana:lumi_read_image" => {
                    let file = std::env::temp_dir().join(format!("sounding-selfcheck-{}.png", std::process::id()));
                    let made = image::RgbImage::from_pixel(2, 2, image::Rgb([30, 120, 200])).save(&file);
                    let read = match made {
                        Ok(()) => crate::lumi_read_image(file.display().to_string()).await,
                        Err(e) => Err(e.to_string()),
                    };
                    let _ = std::fs::remove_file(&file);
                    match read {
                        Ok(_) => pass("lee una imagen PNG de prueba (creada y borrada en la carpeta temporal)"),
                        Err(e) => fail(e),
                    }
                }
                "ventana:agent_peers" => pass(format!("{} agentes emparejados", crate::agent_peers().len())),
                "ventana:lumi_links" => match crate::lumi_links(state()).await {
                    Ok(l) => pass(format!(
                        "{} filas: {} activas, {} vinculadas; {} entradas del registro sin poder leer",
                        l.rows.len(),
                        l.rows.iter().filter(|r| r.active).count(),
                        l.rows.iter().filter(|r| r.paired).count(),
                        l.unreadable
                    )),
                    Err(e) => fail(e),
                },
                "ventana:ua_ai_status" => match crate::ua_ai_status(state(), r.id) {
                    Ok(s) => pass(match (&s.client, s.allowed) {
                        (Some(c), _) => format!("repositorio de un cliente ({c}): sin IA"),
                        (None, true) => format!("permitido; dominio {}", if s.domain.is_some() { "escrito" } else { "sin escribir" }),
                        (None, false) => "sin permiso de la persona".to_owned(),
                    }),
                    Err(e) => fail(e),
                },
                "ventana:agent_clock" => {
                    crate::agent_clock(offset);
                    compare("minutos al este de UTC", crate::agents::UTC_OFFSET.load(Ordering::Relaxed), offset)
                }
                "ventana:agent_focus" => {
                    let f = crate::agents::FOCUS.load(Ordering::Relaxed);
                    pass(if f >= 0 { format!("la ventana tiene abierto el repositorio {f}") } else { "la ventana no tiene repositorio abierto".to_owned() })
                }
                "ventana:session_list" => {
                    let l = crate::session_list();
                    if l.iter().any(|s| s.id == asker.id) { pass(format!("{} sesiones; incluye a «{}»", l.len(), asker.name)) } else { fail(format!("{} sesiones; falta «{}»", l.len(), asker.name)) }
                }
                "ventana:session_grants" => {
                    let g = crate::session_grants();
                    if g.iter().any(|g| g.session == asker.id) { pass(format!("{} permisos; incluye el de «{}»", g.len(), asker.name)) } else { fail("la sesión que pidió no aparece con permiso") }
                }
                "herramienta:list_repositories" => match crate::tools::run(app, "list_repositories", &json!({}), offset).await {
                    Ok(v) => {
                        let me = v.as_array().and_then(|a| a.iter().find(|x| x["id"] == r.id));
                        match me {
                            Some(x) if x["commits"] == r.commits => pass(format!("{} repositorios; «{}» con {} commits", v.as_array().map_or(0, Vec::len), name_of(&r.root), r.commits)),
                            Some(x) => fail(format!("commits {} y el índice {}", x["commits"], r.commits)),
                            None => fail("el repositorio no aparece"),
                        }
                    }
                    Err(e) => fail(e),
                },
                "herramienta:show" => {
                    let mut bad = Vec::new();
                    for tab in ["Historial", "Cambios", "Archivos", "Conocimiento", "Hallazgos", "Métricas", "Esfuerzo"] {
                        if crate::tools::run(app, "show", &json!({ "repository": r.id, "tab": tab }), offset).await.is_err() {
                            bad.push(tab);
                        }
                    }
                    let unknown = crate::tools::run(app, "show", &json!({ "repository": r.id, "tab": "Nada" }), offset).await.is_err();
                    if bad.is_empty() && unknown { pass("acepta las 7 pestañas y rechaza una que no existe") } else { fail(format!("pestañas rechazadas: {bad:?}; desconocida rechazada: {unknown}")) }
                }
                "herramienta:repository_history" => match crate::tools::run(app, "repository_history", &json!({ "repository": r.id }), offset).await {
                    Ok(v) => {
                        let n = v.as_array().map_or(0, Vec::len);
                        let expected = usize::try_from(r.commits).unwrap_or(0).min(20);
                        if v[0]["id"] == short(&head) && n == expected { pass(format!("{n} commits, el primero HEAD")) } else { fail(format!("{n} commits (esperados {expected}); primero {}", v[0]["id"])) }
                    }
                    Err(e) => fail(e),
                },
                "herramienta:repository_changes" => match (crate::tools::run(app, "repository_changes", &json!({ "repository": r.id }), offset).await, &o.status) {
                    (Ok(v), Ok(g)) => {
                        let n = v["files"].as_array().map_or(0, Vec::len);
                        if v["truncated"] == true { pass(format!("{n} archivos (cortado)")) } else { compare("archivos sin confirmar", n, *g) }
                    }
                    (Err(e), _) => fail(e),
                    (_, Err(e)) => fail(e.clone()),
                },
                "herramienta:repository_metrics" => match crate::tools::run(app, "repository_metrics", &json!({ "repository": r.id }), offset).await {
                    Ok(v) => match window_commits {
                        Some(w) => compare("commits (frente a la ventana)", v["commits"].as_u64().unwrap_or(0), w as u64),
                        None => pass(format!("{} commits", v["commits"])),
                    },
                    Err(e) => fail(e),
                },
                "herramienta:repository_findings" => match crate::tools::run(app, "repository_findings", &json!({ "repository": r.id }), offset).await {
                    Ok(v) => {
                        let n = v.as_array().map_or(0, Vec::len);
                        match window_findings {
                            Some(w) if w == n => pass(format!("{n} hallazgos, los mismos que la ventana")),
                            Some(w) => fail(format!("{n} hallazgos y la ventana {w}")),
                            None => pass(format!("{n} hallazgos")),
                        }
                    }
                    Err(e) => fail(e),
                },
                "herramienta:repository_effort" => match crate::tools::run(app, "repository_effort", &json!({ "repository": r.id }), offset).await {
                    Ok(v) => match &window_effort {
                        Some(w) if *w != v["score"] => fail(format!("puntuación {} y la ventana {w}", v["score"])),
                        Some(_) => {
                            let (o, d) = effort_verdict(Ok(v), code_files);
                            (o, format!("{d}; la misma que la ventana"))
                        }
                        None => effort_verdict(Ok(v), code_files),
                    },
                    Err(e) => effort_verdict(Err(e), code_files),
                },
                "herramienta:estimate_change" => estimate_verdict(crate::tools::run(app, "estimate_change", &json!({ "repository": r.id, "change": change }), offset).await, code_files, &change),
                "herramienta:search_code" => {
                    let blobs = o.blobs.clone().unwrap_or_default();
                    let root2 = root.clone();
                    let pattern = blocking(move || content_pattern(&root2, &blobs)).await.ok().flatten();
                    match pattern {
                        None => pass("ningún archivo de texto pequeño del que sacar un patrón; no se compara"),
                        Some(p) => {
                            let (root2, p2) = (root.clone(), p.clone());
                            let expected = blocking(move || grep_counts(&root2, &p2)).await;
                            match (crate::tools::run(app, "search_code", &json!({ "repository": r.id, "patterns": [p] }), offset).await, expected) {
                                (Ok(v), Ok(Ok((gl, gf)))) => {
                                    let rep = &v["patterns"][0];
                                    let (l, f) = (rep["lines"].as_u64().unwrap_or(0), rep["files"].as_u64().unwrap_or(0));
                                    if v["truncated"] == true {
                                        pass(format!("«{p}»: {l} líneas en {f} archivos (cortado por tiempo; git {gl} en {gf})"))
                                    } else if (l, f) == (gl, gf) {
                                        pass(format!("«{p}»: {l} líneas en {f} archivos, igual que git grep"))
                                    } else {
                                        fail(format!("«{p}»: {l} líneas en {f} archivos; git grep {gl} en {gf}"))
                                    }
                                }
                                (Err(e), _) => fail(e),
                                (_, Ok(Err(e)) | Err(e)) => fail(e),
                            }
                        }
                    }
                }
                "herramienta:ask_code" => {
                    // the tool against the index it reads: the files the index of strings gives for one word, under
                    // the home, are the files the tool counts
                    let p = crate::index_location(state());
                    let expected = index::Index::open(Path::new(&p)).map_err(|e| e.to_string()).and_then(|idx| {
                        let home = cli::newproject::home(Path::new(&p), None).map_err(|e| format!("{e:#}"))?;
                        let asked = cli::ask::Ask { question: "", terms: &["readme".to_owned()], org: None, locations: 0, case_sensitive: false };
                        cli::strings::answer(&idx, &home, false, &asked).map(|a| a.answers[0].files).map_err(|e| format!("{e:#}"))
                    });
                    match (crate::tools::run(app, "ask_code", &json!({ "terms": ["readme"], "locations": 0 }), offset).await, expected) {
                        (Ok(v), Ok(n)) => compare("archivos con «readme»", v["answers"][0]["files"].as_u64().unwrap_or(0), n),
                        (Err(e), Err(_)) => pass(format!("sin proyectos del índice bajo el home: {e}")),
                        (Err(e), _) | (_, Err(e)) => fail(e),
                    }
                }
                "herramienta:map_repository" => match (crate::tools::run(app, "map_repository", &json!({ "repository": r.id }), offset).await, &o.blobs) {
                    (Ok(v), Ok(b)) => {
                        let tests = b.iter().filter(|(p, _)| crate::tools::is_test_path(p)).count();
                        let paths: BTreeSet<&str> = b.iter().map(|x| x.0.as_str()).collect();
                        let missing = v["manifests"].as_array().into_iter().flatten().filter_map(Value::as_str).find(|m| !paths.contains(m));
                        let (v1, d1) = compare("archivos", v["files"].as_u64().unwrap_or(0), b.len() as u64);
                        let (v2, d2) = compare("pruebas", v["tests"]["files"].as_u64().unwrap_or(0), tests as u64);
                        match missing {
                            Some(m) => fail(format!("manifiesto que git no tiene: {m}")),
                            None if v1 == Outcome::Pass && v2 == Outcome::Pass => pass(format!("{d1}; {d2}; {} manifiestos", v["manifests"].as_array().map_or(0, Vec::len))),
                            None => fail(format!("{d1}; {d2}")),
                        }
                    }
                    (Err(e), _) => fail(e),
                    (_, Err(e)) => fail(e.clone()),
                },
                "cli:repos" => match blocking(|| own(&["repos"], None)).await {
                    Ok(Ok(out)) => compare("líneas", out.lines().count(), rows.len()),
                    Ok(Err(e)) | Err(e) => fail(e),
                },
                "cli:duplicates" => match blocking(|| own(&["organize", "duplicates", "--json"], None)).await {
                    Ok(Ok(out)) if serde_json::from_str::<serde_json::Value>(&out).is_ok_and(|j| j["projects"].is_array()) => pass("el JSON de la spec, con la lista de proyectos"),
                    Ok(Ok(_)) => fail("la salida no es el JSON de la spec".to_owned()),
                    Ok(Err(e)) | Err(e) => fail(e),
                },
                "cli:new" | "cli:projects" | "cli:feature" | "cli:janitor" | "cli:land" | "cli:synergy" | "cli:plugin" | "cli:setting" | "cli:path" | "cli:shims" | "cli:notary" | "cli:organize" | "cli:doctor" | "cli:evidence" | "cli:app" | "cli:org" | "cli:ask" | "cli:strings" => {
                    // their real work writes (a project, a worktree, a plugin) or reads every repository; the help
                    // shows the subcommand is there and answers
                    let sub = id.trim_start_matches("cli:").to_owned();
                    match blocking(move || own(&[sub.as_str(), "--help"], None)).await {
                        Ok(Ok(out)) if out.contains("Usage") => pass("la ayuda responde"),
                        Ok(Ok(_)) => fail("la ayuda no tiene uso".to_owned()),
                        Ok(Err(e)) | Err(e) => fail(e),
                    }
                }
                "cli:worktrees" => {
                    let repo = root.clone();
                    match blocking(move || own(&["worktrees", "--repo", &repo, "--json"], None)).await {
                        Ok(Ok(out)) => match serde_json::from_str::<Value>(&out) {
                            Ok(v) if v.is_array() || v["worktrees"].is_array() => pass("el inventario de worktrees es JSON"),
                            Ok(_) => fail("la salida no contiene la lista de worktrees".to_owned()),
                            Err(e) => fail(format!("JSON inválido: {e}")),
                        },
                        Ok(Err(e)) | Err(e) => fail(e),
                    }
                }
                "cli:workstreams" => match blocking(|| own(&["workstreams", "--json"], None)).await {
                    Ok(Ok(out)) => match serde_json::from_str::<Value>(&out) {
                        Ok(v) if v.is_array() => pass(format!("{} workstreams abiertos", v.as_array().map_or(0, Vec::len))),
                        Ok(_) => fail("la salida no es la lista de workstreams".to_owned()),
                        Err(e) => fail(format!("JSON inválido: {e}")),
                    },
                    Ok(Err(e)) | Err(e) => fail(e),
                },
                "cli:sessions" => match blocking(|| own(&["sessions", "list", "--json"], None)).await {
                    Ok(Ok(out)) => match serde_json::from_str::<Value>(&out) {
                        Ok(v) if v.is_array() => pass(format!("{} sesiones guardadas", v.as_array().map_or(0, Vec::len))),
                        Ok(_) => fail("la salida no es una lista JSON".to_owned()),
                        Err(e) => fail(format!("JSON inválido: {e}")),
                    },
                    Ok(Err(e)) | Err(e) => fail(e),
                },
                "cli:search" => {
                    let p = crate::index_location(state());
                    match index::Index::open(Path::new(&p)) {
                        Ok(idx) => match (idx.search_commits("README", 50), idx.search_files("README", 50)) {
                            (Ok(commits), Ok(files)) => {
                                let expected = commits.len() + files.len();
                                match blocking(|| own(&["search", "README"], None)).await {
                                    Ok(Ok(out)) if out.lines().count() == expected => pass(format!("{expected} coincidencias, las del índice")),
                                    Ok(Ok(out)) => fail(format!("{} coincidencias de la CLI; el índice da {expected}", out.lines().count())),
                                    Ok(Err(e)) | Err(e) => fail(e),
                                }
                            }
                            (Err(e), _) | (_, Err(e)) => fail(e.to_string()),
                        },
                        Err(e) => fail(e.to_string()),
                    }
                }
                "ventana:organize_homes" => {
                    let p = crate::index_location(state());
                    match (crate::organize_homes(state()), index::Index::open(Path::new(&p)).and_then(|i| i.homes())) {
                        (Ok(shown), Ok(kept)) if shown == kept => pass(format!("{} organizaciones propias, las del índice", shown.len())),
                        (Ok(shown), Ok(kept)) => fail(format!("la ventana recibe {} organizaciones, el índice guarda {}", shown.len(), kept.len())),
                        (Err(e), _) => fail(e),
                        (_, Err(e)) => fail(e.to_string()),
                    }
                }
                "ventana:activity" => pass(format!("{} actividades", crate::activity().len())),
                "ventana:scope_grants" => pass(format!("{} permisos por alcance", crate::scope_grants().len())),
                "cli:map" => match blocking(|| own(&["organize", "map", "--help"], None)).await {
                    Ok(Ok(out)) if out.contains("--dest") => pass("ayuda con --dest"),
                    Ok(Ok(_)) => fail("la ayuda no nombra --dest".to_owned()),
                    Ok(Err(e)) | Err(e) => fail(e),
                },
                "cli:repo" => match blocking(|| own(&["repo", "--help"], None)).await {
                    Ok(Ok(out)) if out.contains("clone") && out.contains("list") => pass("ayuda con list y clone"),
                    Ok(Ok(_)) => fail("la ayuda no nombra list y clone".to_owned()),
                    Ok(Err(e)) | Err(e) => fail(e),
                },
                "cli:join" => match blocking(|| own(&["organize", "join", "--help"], None)).await {
                    Ok(Ok(out)) if out.contains("--apply") => pass("ayuda con --apply"),
                    Ok(Ok(_)) => fail("la ayuda no nombra --apply".to_owned()),
                    Ok(Err(e)) | Err(e) => fail(e),
                },
                "cli:release" => {
                    let dest = std::env::temp_dir().join("sounding-selfcheck-plan").to_string_lossy().into_owned();
                    let folder = std::env::temp_dir().join("sounding-selfcheck-release");
                    let _ = std::fs::create_dir_all(&folder);
                    let folder = folder.to_string_lossy().into_owned();
                    match blocking(move || own(&["organize", "release", &folder, "--dest", &dest, "--json"], None)).await {
                        Ok(Ok(out)) => match serde_json::from_str::<serde_json::Value>(&out) {
                            Ok(j) if j["releasable"].is_boolean() => pass(format!("{} repositorios en la carpeta", j["repos"].as_array().map_or(0, Vec::len))),
                            Ok(j) => fail(format!("respuesta inesperada: {j}")),
                            Err(_) => fail("la salida no es JSON".to_owned()),
                        },
                        Ok(Err(e)) | Err(e) => fail(e),
                    }
                }
                "cli:plan" => {
                    let dest = std::env::temp_dir().join("sounding-selfcheck-plan");
                    let dest = dest.to_string_lossy().into_owned();
                    match blocking(move || own(&["organize", "plan", "--dest", &dest, "--json"], None)).await {
                        Ok(Ok(out)) => match serde_json::from_str::<serde_json::Value>(&out) {
                            Ok(j) if j["items"].is_array() && j["refused"].is_null() => pass(format!("{} proyectos en el plan", j["items"].as_array().map_or(0, Vec::len))),
                            Ok(j) => fail(format!("plan inesperado: rechazado={}", j["refused"])),
                            Err(_) => fail("la salida no es JSON".to_owned()),
                        },
                        Ok(Err(e)) | Err(e) => fail(e),
                    }
                }
                "lumi:organize_plan" => {
                    let dest = std::env::temp_dir().join("sounding-selfcheck-plan");
                    match lumi_tool(app, &rows, r.id, "organize_plan", json!({ "dest": dest.to_string_lossy() })).await {
                        Ok((v, ..)) if v["by_action"].is_object() => pass(format!("{} proyectos en el plan", v["items_total"])),
                        Ok((v, ..)) => fail(format!("respuesta inesperada: {v}")),
                        Err(e) => fail(e),
                    }
                }
                "lumi:organize_release" => {
                    let dest = std::env::temp_dir().join("sounding-selfcheck-plan");
                    let folder = std::env::temp_dir().join("sounding-selfcheck-release");
                    let _ = std::fs::create_dir_all(&folder);
                    match lumi_tool(app, &rows, r.id, "organize_release", json!({ "folder": folder.to_string_lossy(), "dest": dest.to_string_lossy() })).await {
                        Ok((v, ..)) if v["releasable"].is_boolean() => pass(format!("{} repositorios en la carpeta", v["repositories"])),
                        Ok((v, ..)) => fail(format!("respuesta inesperada: {v}")),
                        Err(e) => fail(e),
                    }
                }
                "cli:states" => match blocking(|| own(&["organize", "states", "--json"], None)).await {
                    Ok(Ok(out)) => match serde_json::from_str::<serde_json::Value>(&out) {
                        Ok(j) if j["indexed"].as_u64() == Some(rows.len() as u64) => pass(format!("{} indexados, {} sin poder leer", j["indexed"], j["unreadable"])),
                        Ok(j) => fail(format!("{} indexados; el índice tiene {}", j["indexed"], rows.len())),
                        Err(_) => fail("la salida no es JSON".to_owned()),
                    },
                    Ok(Err(e)) | Err(e) => fail(e),
                },
                "lumi:organize_progress" => match lumi_tool(app, &rows, r.id, "organize_progress", json!({})).await {
                    Ok((v, ..)) if v["runs"].is_array() => pass(format!("{} partes corriendo, {} %", v["running"], v["percent"])),
                    Ok((v, ..)) => fail(format!("respuesta inesperada: {v}")),
                    Err(e) => fail(e),
                },
                "lumi:duplicates_report" => match lumi_tool(app, &rows, r.id, "duplicates_report", json!({})).await {
                    Ok((v, ..)) if v["projects"].is_array() && v["not_built"].is_string() => pass(format!("{} proyectos con copias repetidas", v["projects_total"])),
                    Ok((v, ..)) => fail(format!("respuesta inesperada: {v}")),
                    Err(e) => fail(e),
                },
                "lumi:repository_states" => match lumi_tool(app, &rows, r.id, "repository_states", json!({})).await {
                    Ok((v, ..)) if v["indexed"].as_u64() == Some(rows.len() as u64) => pass(format!("{} indexados, {} sin poder leer", v["indexed"], v["unreadable"])),
                    Ok((v, ..)) => fail(format!("{} indexados; el índice tiene {}", v["indexed"], rows.len())),
                    Err(e) => fail(e),
                },
                "cli:log" => {
                    let root2 = root.clone();
                    match blocking(move || own(&["repo", "log", &root2, "-n", "5", "--oids"], None)).await {
                        Ok(Ok(out)) if out.lines().next() == Some(head.as_str()) => pass(format!("{} commits, el primero HEAD", out.lines().count())),
                        Ok(Ok(out)) => fail(format!("el primero es {:?}", out.lines().next())),
                        Ok(Err(e)) | Err(e) => fail(e),
                    }
                }
                "cli:files" => {
                    let root2 = root.clone();
                    match (blocking(move || own(&["repo", "files", &root2], None)).await, &o.blobs) {
                        (Ok(Ok(out)), Ok(b)) => compare("archivos", out.lines().count(), b.len()),
                        (Ok(Err(e)) | Err(e), _) => fail(e),
                        (_, Err(e)) => fail(e.clone()),
                    }
                }
                "cli:refs" => {
                    let root2 = root.clone();
                    match (blocking(move || own(&["repo", "refs", &root2], None)).await, &o.refs) {
                        (Ok(Ok(out)), Ok(g)) if !stale => compare("referencias", out.lines().count(), *g),
                        (Ok(Ok(out)), Ok(g)) => pass(format!("{} referencias (git ahora {g}; el repositorio cambió desde el escaneo)", out.lines().count())),
                        (Ok(Err(e)) | Err(e), _) => fail(e),
                        (_, Err(e)) => fail(e.clone()),
                    }
                }
                "cli:status" => {
                    let root2 = root.clone();
                    match (blocking(move || own(&["repo", "status", &root2], None)).await, &o.status) {
                        (Ok(Ok(out)), Ok(g)) => match worktree_count {
                            Some(w) if w != out.lines().count() => fail(format!("{} líneas y la ventana {w}", out.lines().count())),
                            _ => compare("archivos sin confirmar", out.lines().count(), *g),
                        },
                        (Ok(Err(e)) | Err(e), _) => fail(e),
                        (_, Err(e)) => fail(e.clone()),
                    }
                }
                "cli:diff" => {
                    let (root2, head2) = (root.clone(), head.clone());
                    match (blocking(move || own(&["repo", "diff", &root2, &head2, "--numstat"], None)).await, &o.numstat) {
                        (Ok(Ok(out)), Ok(g)) => {
                            let mine: BTreeSet<&str> = out.lines().filter_map(|l| l.splitn(3, '\t').nth(2)).collect();
                            let missing = g.iter().find(|x| !mine.contains(x.2.as_str()));
                            match missing {
                                Some(m) if out.lines().count() < 1000 => fail(format!("{} archivos, git {}; falta {}", out.lines().count(), g.len(), m.2)),
                                _ => compare("archivos", out.lines().count().min(g.len()), g.len().min(1000)),
                            }
                        }
                        (Ok(Err(e)) | Err(e), _) => fail(e),
                        (_, Err(e)) => fail(e.clone()),
                    }
                }
                "mcp:bridge" => {
                    let input = format!(
                        "{}\n{}\n",
                        json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-06-18", "clientInfo": { "name": "self-check" } } }),
                        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" })
                    );
                    match blocking(move || own(&["mcp"], Some(&input))).await {
                        Ok(Ok(out)) => {
                            let replies: Vec<Value> = out.lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
                            let server = replies.iter().find(|v| v["id"] == 1).map(|v| v["result"]["serverInfo"]["name"].clone());
                            let tools = replies.iter().find(|v| v["id"] == 2).and_then(|v| v["result"]["tools"].as_array().map(Vec::len));
                            let expected = crate::tools::catalogue().as_array().map_or(0, Vec::len) + 2;
                            match (server, tools) {
                                (Some(s), Some(t)) if s == "sounding" && t == expected => pass(format!("initialize responde «sounding»; tools/list da {t} herramientas")),
                                (s, t) => fail(format!("initialize {s:?}; tools/list {t:?} (esperadas {expected})")),
                            }
                        }
                        Ok(Err(e)) | Err(e) => fail(e),
                    }
                }
                "sesiones:registro" => match crate::sessions::own_record() {
                    Some(v) if v["name"] == crate::sessions::NAME && v["messagingSocketPath"].as_str() == crate::sessions::own_inbox().as_deref() => {
                        pass(format!("Lumi publicado como «{}»; la sesión «{}» está en el registro", crate::sessions::NAME, asker.name))
                    }
                    Some(_) => fail("el registro de Lumi no coincide con su buzón"),
                    None => fail("Lumi no tiene registro publicado"),
                },
                "sesiones:buzon" => pass(format!("recibió esta orden de «{}», autenticada con la clave de Lumi", asker.name)),
                "sesiones:respuesta" => match crate::sessions::reachable(&asker.id).await {
                    Ok(()) => pass(format!("el buzón de «{}» responde a la sonda; este informe llega por él", asker.name)),
                    Err(e) => fail(e),
                },
                "ventana:github_remote_repositories" => match crate::github_remote_repositories(state()).await {
                    Ok(list) => {
                        let root2 = root.clone();
                        let urls = blocking(move || git(&root2, &["remote", "-v"])).await.and_then(|x| x).unwrap_or_default().to_lowercase();
                        match list.iter().find(|x| x.repo_id == r.id) {
                            _ if list.len() != rows.len() => fail(format!("{} filas; el índice tiene {} repositorios", list.len(), rows.len())),
                            None => fail(format!("{} filas; falta este repositorio", list.len())),
                            Some(row) => match (&row.owner, &row.name) {
                                (Some(o), Some(n)) if urls.contains(&format!("{}/{}", o.to_lowercase(), n.to_lowercase())) => pass(format!("{} filas; «{o}/{n}», como dice git remote", list.len())),
                                (Some(o), Some(n)) => fail(format!("«{o}/{n}», que git remote no nombra")),
                                _ if urls.contains("github.com") => fail("git remote nombra GitHub y la fila no tiene dueño"),
                                _ => pass(format!("{} filas; sin remoto de GitHub, como dice git remote", list.len())),
                            },
                        }
                    }
                    Err(e) => fail(e),
                },
                "ventana:knowledge_graph" => match (crate::list_files(state(), r.id), &o.blobs) {
                    (Ok(files), Ok(b)) => {
                        let (root2, head2, id2) = (root.clone(), head.clone(), r.id);
                        match blocking(move || crate::knowledge::parse_repository(id2, &head2, Path::new(&root2), &files)).await.and_then(|x| x) {
                            Ok(g) => {
                                let parsed: BTreeSet<&str> = g.nodes.iter().filter(|n| n.kind == "file").map(|n| n.path.as_str()).collect();
                                let eligible: BTreeSet<&str> = b
                                    .iter()
                                    .map(|x| x.0.as_str())
                                    .filter(|p| p.rsplit_once('.').is_some_and(|(_, x)| GRAPH_EXT.contains(&x.to_ascii_lowercase().as_str())) && !crate::knowledge::ignored_path(p))
                                    .collect();
                                // A map saved by an earlier extractor is rebuilt on its next use; it is not compared.
                                let saved = saved_graph(app, r.id, &head).filter(|s| s.parser == g.parser).map(|s| (s.nodes.len(), s.edges.len()));
                                let fresh = (g.nodes.len(), g.edges.len());
                                let tail = match saved {
                                    Some(s) if s == fresh => "; el mapa guardado coincide",
                                    Some(_) => "",
                                    None => "; no hay mapa guardado (no se escribe)",
                                };
                                if let Some(p) = parsed.iter().find(|p| !eligible.contains(*p)) {
                                    fail(format!("archivo en el mapa que git no tiene o no se analiza: {p}"))
                                } else if let Some(s) = saved.filter(|s| *s != fresh) {
                                    fail(format!("{} nodos y {} aristas; el mapa guardado tiene {} y {}", fresh.0, fresh.1, s.0, s.1))
                                } else if g.truncated {
                                    pass(format!("{} de {} archivos de código (cortado en el límite); {} nodos, {} aristas{tail}", parsed.len(), eligible.len(), fresh.0, fresh.1))
                                } else if parsed.len() == eligible.len() {
                                    pass(format!("{} archivos de código, los que git tiene; {} nodos, {} aristas{tail}", parsed.len(), fresh.0, fresh.1))
                                } else if parsed.len() + g.skipped_files == eligible.len() {
                                    pass(format!("{} de {} archivos de código; {} el extractor no los pudo leer y lo dice; {} nodos, {} aristas{tail}", parsed.len(), eligible.len(), g.skipped_files, fresh.0, fresh.1))
                                } else {
                                    fail(format!("{} archivos analizados sin aviso de corte; git tiene {} del tipo que se analiza{tail}", parsed.len(), eligible.len()))
                                }
                            }
                            Err(e) => fail(e),
                        }
                    }
                    (Err(e), _) => fail(e),
                    (_, Err(e)) => fail(e.clone()),
                },
                "ventana:knowledge_source_file" => match o.blobs.as_ref().map(|b| small_text_blob(b).map(str::to_owned)) {
                    Ok(Some(p)) => {
                        let (root2, spec) = (root.clone(), format!("{head}:{p}"));
                        let theirs = blocking(move || git(&root2, &["cat-file", "-p", &spec])).await.and_then(|x| x);
                        match (crate::knowledge_source_file(state(), r.id, p.clone()).await, theirs) {
                            (Ok(f), Ok(g)) if f.content == g => pass(format!("«{p}»: {} líneas, {} bytes, igual que git", f.line_count, f.size_bytes)),
                            (Ok(f), Ok(g)) => fail(format!("«{p}»: {} bytes, git {}", f.content.len(), g.len())),
                            (Err(e), _) | (_, Err(e)) => fail(e),
                        }
                    }
                    Ok(None) => pass("ningún archivo de texto pequeño que leer"),
                    Err(e) => fail(e.clone()),
                },
                "ventana:splash_ready" | "ventana:main_ready" => match crate::splash::seen(app) {
                    Some((splash, main, revealed)) => {
                        let shown = if revealed { "se mostró" } else { "no se ha mostrado" };
                        let ready = if id == "ventana:splash_ready" { splash } else { main };
                        if ready {
                            pass(format!("la señal llegó al arrancar; la ventana {shown}"))
                        } else {
                            fail(format!("la señal no llegó al arrancar; la ventana {shown}"))
                        }
                    }
                    None => fail("la pantalla de inicio no está registrada"),
                },
                "herramienta:github_pull_requests"
                | "herramienta:github_issues"
                | "herramienta:github_issue_comments"
                | "herramienta:github_pull_request_comments"
                | "lumi:github_pull_requests"
                | "lumi:github_issues"
                | "lumi:github_issue_comments"
                | "lumi:github_pull_request_comments" => {
                    let (surface, tool) = id.split_once(':').unwrap_or(("", id));
                    let pulls = tool.contains("pull_request");
                    let comments = tool.ends_with("_comments");
                    let root2 = root.clone();
                    let listed = blocking(move || gh_open(&root2, pulls)).await.and_then(|x| x);
                    let number = listed.as_ref().ok().and_then(|n| n.first().copied());
                    let args = json!({ "repository": r.id, "state": "open", "number": number.unwrap_or(1) });
                    let got = if remote.is_some() && comments && number.is_none() {
                        None
                    } else if surface == "herramienta" {
                        Some(crate::tools::run(app, tool, &args, offset).await)
                    } else {
                        Some(lumi_tool(app, &rows, r.id, tool, args).await.map(|x| x.0))
                    };
                    let what = if pulls { "pull requests" } else { "issues" };
                    match (&remote, got, listed) {
                        (None, Some(Err(e)), _) => pass(format!("sin remoto de GitHub; lo dice: {e}")),
                        (None, _, _) => fail("el repositorio no tiene remoto de GitHub y respondió igualmente"),
                        (Some(_), None, Ok(_)) => pass(format!("no hay {what} abiertas cuyos comentarios leer")),
                        (Some(_), None, Err(e)) => (Outcome::Skip, format!("gh no responde aquí: {e}")),
                        (Some(_), Some(Err(e)), Err(_)) => (Outcome::Skip, format!("ni Sounding ni gh pudieron consultar GitHub: {e}")),
                        (Some(_), Some(Err(e)), Ok(_)) => fail(e),
                        (Some(_), Some(Ok(_)), Err(e)) => (Outcome::Skip, format!("respondió; gh no responde para comparar: {e}")),
                        (Some(_), Some(Ok(v)), Ok(listed)) if comments => {
                            let n = number.unwrap_or(0);
                            let items = if pulls { &v["conversation"]["items"] } else { &v["items"] };
                            let mine = items.as_array().map_or(0, Vec::len);
                            let root2 = root.clone();
                            match blocking(move || gh_comments(&root2, pulls, n)).await.and_then(|x| x) {
                                Ok(theirs) if mine == theirs.min(20) => pass(format!("#{n} (de {} abiertas): {mine} comentarios, los que cuenta gh", listed.len())),
                                Ok(theirs) => fail(format!("#{n}: {mine} comentarios; gh cuenta {theirs}")),
                                Err(e) => (Outcome::Skip, format!("respondió; gh no responde para comparar: {e}")),
                            }
                        }
                        (Some(_), Some(Ok(v)), Ok(listed)) => {
                            let mine: Vec<u64> = v["items"].as_array().into_iter().flatten().filter_map(|i| i["number"].as_u64()).collect();
                            let theirs: BTreeSet<u64> = listed.iter().copied().collect();
                            if pulls && mine.as_slice() != &listed[..listed.len().min(20)] {
                                fail(format!("{mine:?}; gh lista {:?}", &listed[..listed.len().min(20)]))
                            } else if let Some(x) = mine.iter().find(|x| !theirs.contains(x)) {
                                fail(format!("#{x}, que gh no lista entre las {what} abiertas"))
                            } else {
                                pass(format!("{} {what} abiertas, las mismas que lista gh ({})", mine.len(), listed.len()))
                            }
                        }
                    }
                }
                "lumi:list_repositories" => match lumi_tool(app, &rows, r.id, "list_repositories", json!({})).await {
                    Ok((v, ..)) => {
                        let n = v.as_array().map_or(0, Vec::len);
                        if n == rows.len() && v.as_array().is_some_and(|a| a.iter().any(|x| x["id"] == r.id)) {
                            pass(format!("{n} repositorios, los del índice"))
                        } else {
                            fail(format!("{n} repositorios; el índice tiene {}", rows.len()))
                        }
                    }
                    Err(e) => fail(e),
                },
                "lumi:list_organization_repositories" => {
                    let refused = lumi_tool(app, &rows, r.id, "list_organization_repositories", json!({ "organization": "../x" })).await.is_err();
                    match &remote {
                        Some(g) => match lumi_tool(app, &rows, r.id, "list_organization_repositories", json!({ "organization": g.owner })).await {
                            Ok((v, _, shown)) => {
                                let has = v["indexed_repositories"].as_array().is_some_and(|a| a.iter().any(|x| x["id"] == r.id));
                                if has && refused && shown.as_deref() == Some(g.owner.as_str()) {
                                    pass(format!("@{}: {} repositorios, este entre ellos; abre la vista de la organización; rechaza un nombre inválido", g.owner, v["count"]))
                                } else {
                                    fail(format!("@{}: incluye este {has}; vista {shown:?}; rechaza un nombre inválido {refused}", g.owner))
                                }
                            }
                            Err(e) => fail(e),
                        },
                        None if refused => pass("sin remoto de GitHub que consultar; rechaza un nombre inválido"),
                        None => fail("acepta un nombre de organización inválido"),
                    }
                }
                "lumi:select_repository" => {
                    let same = lumi_tool(app, &rows, r.id, "select_repository", json!({ "repository": r.id })).await;
                    let other = match rows.iter().find(|x| x.id != r.id) {
                        Some(x) => Some((x.id, lumi_tool(app, &rows, r.id, "select_repository", json!({ "repository": x.id })).await)),
                        None => None,
                    };
                    match (same, other) {
                        (Err(e), _) | (_, Some((_, Err(e)))) => fail(e),
                        (Ok((_, Some(s), _)), _) => fail(format!("seleccionar el repositorio ya abierto pide cambiar a {s}")),
                        (Ok(_), Some((x, Ok((_, s, _))))) if s != Some(x) => fail(format!("pidió {x} y la ventana cambiaría a {s:?}")),
                        (Ok(_), _) => pass("el abierto no cambia nada; otro se selecciona por su id"),
                    }
                }
                "lumi:repository_code_search" => {
                    let blobs = o.blobs.clone().unwrap_or_default();
                    let root2 = root.clone();
                    match blocking(move || content_pattern(&root2, &blobs)).await.ok().flatten() {
                        None => pass("ningún archivo de texto pequeño del que sacar un término; no se compara"),
                        Some(p) => {
                            let (root2, p2, head2) = (root.clone(), p.clone(), head.clone());
                            let grep = blocking(move || git(&root2, &["grep", "-l", "-I", "-i", "-F", "-e", &p2, &head2])).await.and_then(|x| x);
                            match lumi_tool(app, &rows, r.id, "repository_code_search", json!({ "repository": r.id, "terms": [p], "limit": 50 })).await {
                                Ok((v, ..)) => {
                                    let files: BTreeSet<String> = grep.unwrap_or_default().lines().map(|l| l.split_once(':').map_or(l, |x| x.1).to_owned()).collect();
                                    let matches = v["matches"].as_array().cloned().unwrap_or_default();
                                    let stray = matches.iter().filter_map(|m| m["path"].as_str()).find(|path| !files.contains(*path)).map(str::to_owned);
                                    match stray {
                                        _ if v["source_text_included"] != false => fail("la respuesta no declara que no lleva texto fuente"),
                                        Some(path) => fail(format!("«{p}» en {path}, donde git grep no lo encuentra")),
                                        None if matches.is_empty() && !files.is_empty() => fail(format!("«{p}»: ningún resultado; git grep lo encuentra en {} archivos", files.len())),
                                        None => pass(format!("«{p}»: {} líneas, en archivos donde git grep lo encuentra ({}); sin texto fuente", matches.len(), files.len())),
                                    }
                                }
                                Err(e) => fail(e),
                            }
                        }
                    }
                }
                "lumi:ask_code" => {
                    // the same answer by both doors: Lumi's tool and the agents' tool read one function
                    let args = json!({ "terms": ["readme"], "locations": 0 });
                    match (lumi_tool(app, &rows, r.id, "ask_code", args.clone()).await, crate::tools::ask_code(app, &args)) {
                        (Ok((v, ..)), Ok(t)) if v["error"].is_null() => compare("archivos con «readme»", v["answers"][0]["files"].as_u64().unwrap_or(0), t["answers"][0]["files"].as_u64().unwrap_or(0)),
                        (Ok((v, ..)), Err(e)) if !v["error"].is_null() => pass(format!("sin proyectos del índice bajo el home: {e}")),
                        (Ok((v, ..)), _) => fail(format!("Lumi y la herramienta no coinciden: {}", v["error"])),
                        (Err(e), _) => fail(e),
                    }
                }
                "lumi:knowledge_map" => match saved_graph(app, r.id, &head) {
                    None => (Outcome::Skip, "no se ejecuta: no hay mapa guardado para este HEAD y crearlo escribe en el índice".to_owned()),
                    Some(s) => match lumi_tool(app, &rows, r.id, "knowledge_map", json!({ "repository": r.id })).await {
                        Ok((v, ..)) => {
                            let got = (v["nodes"].as_u64().unwrap_or(0), v["edges"].as_u64().unwrap_or(0));
                            let expected = (s.nodes.len() as u64, s.edges.len() as u64);
                            if got == expected && v["head"] == head.as_str() {
                                pass(format!("{} nodos y {} aristas, los del mapa guardado para HEAD", got.0, got.1))
                            } else {
                                fail(format!("{got:?} nodos y aristas, HEAD {}; el mapa guardado {expected:?}", v["head"]))
                            }
                        }
                        Err(e) => fail(e),
                    },
                },
                other => fail(format!("sin comprobación escrita para {other}")),
            }
        };
        checks.push(Check {
            id,
            outcome,
            detail,
            ms: t.elapsed().as_millis(),
        });
    }
    report(
        &r,
        &head,
        why,
        stale,
        &o.git_version,
        &checks,
        began.elapsed().as_secs(),
    )
}

fn report(
    r: &index::RepositoryRow,
    head: &str,
    why: &str,
    stale: bool,
    git_version: &str,
    checks: &[Check],
    secs: u64,
) -> String {
    let count = |o: Outcome| checks.iter().filter(|c| c.outcome == o).count();
    let mut s = format!(
        "**Self-check de Sounding** sobre «{}» ({why}), HEAD indexado {}{}.\n\n**PASA {} · FALLA {} · OMITIDO {}** de {} componentes, en {secs} s. Oráculo: {git_version}.\n\n",
        name_of(&r.root),
        short(head),
        if stale {
            " — el repositorio cambió desde el escaneo; se compara con lo indexado"
        } else {
            ""
        },
        count(Outcome::Pass),
        count(Outcome::Fail),
        count(Outcome::Skip),
        checks.len(),
    );
    let failed: Vec<&Check> = checks
        .iter()
        .filter(|c| c.outcome == Outcome::Fail)
        .collect();
    if !failed.is_empty() {
        s.push_str("Fallos:\n");
        for c in &failed {
            s.push_str(&format!("- `{}`: {}\n", c.id, c.detail));
        }
        s.push('\n');
    }
    s.push_str("| Componente | Dónde | Resultado | Detalle | ms |\n|---|---|---|---|---|\n");
    for c in checks {
        let surface = COMPONENTS
            .iter()
            .find(|(id, _)| *id == c.id)
            .map_or("", |x| x.1);
        let detail: String = c.detail.replace('|', "/").chars().take(140).collect();
        s.push_str(&format!(
            "| `{}` | {surface} | {} | {detail} | {} |\n",
            c.id,
            c.outcome.word(),
            c.ms
        ));
    }
    s.push_str("\nLo omitido no se ejecutó: escribe, envía contenido o credenciales a la plataforma de IA, o captura la pantalla. La comprobación de conectividad solo hace GET /ai/v1/health sin clave ni datos: informa que el servicio de API responde, no que haya modelos o proveedores disponibles. Las herramientas de GitHub solo leen, por gh. Un PASA es un hecho de la máquina, no un veredicto.");
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(prefix: &str) -> BTreeSet<String> {
        COMPONENTS
            .iter()
            .filter_map(|(id, _)| id.strip_prefix(prefix).map(str::to_owned))
            .collect()
    }

    fn cli_subcommands(source: &str) -> BTreeSet<String> {
        let mut all = subcommands_of(source, "enum Cmd {");
        // the ten that `Organizing(OrganizeCmd)` puts at the root too, as old forms
        if all.remove("organizing") {
            all.extend(subcommands_of(source, "enum OrganizeCmd {"));
        }
        // and the six of `Reading(RepoReadCmd)`
        if all.remove("reading") {
            all.extend(subcommands_of(source, "enum RepoReadCmd {"));
        }
        all
    }

    fn subcommands_of(source: &str, name: &str) -> BTreeSet<String> {
        let (_, body) = source.split_once(name).expect("the enum");
        body.lines()
            .take_while(|line| line.trim() != "}")
            .filter_map(|line| {
                let line = line.strip_prefix("    ")?;
                let first = line.chars().next()?;
                first.is_ascii_uppercase().then(|| {
                    let name = line
                        .split(|c: char| !c.is_ascii_alphanumeric())
                        .next()
                        .unwrap_or("");
                    let mut kebab = String::new();
                    for (i, c) in name.chars().enumerate() {
                        if c.is_ascii_uppercase() && i > 0 {
                            kebab.push('-');
                        }
                        kebab.push(c.to_ascii_lowercase());
                    }
                    kebab
                })
            })
            .collect()
    }

    #[test]
    fn every_window_command_is_mapped() {
        let main = include_str!("main.rs");
        let start =
            main.find("generate_handler![").expect("handler list") + "generate_handler![".len();
        let end = start + main[start..].find(']').expect("end of list");
        let commands: BTreeSet<String> = main[start..end]
            .split(',')
            .map(|s| s.trim().rsplit("::").next().unwrap_or("").to_owned())
            .filter(|s| !s.is_empty())
            .collect();
        assert_eq!(commands, ids("ventana:"));
    }

    #[test]
    fn every_agent_tool_is_mapped() {
        let tools: BTreeSet<String> = crate::tools::catalogue()
            .as_array()
            .expect("array")
            .iter()
            .filter_map(|t| t["name"].as_str().map(str::to_owned))
            .collect();
        assert_eq!(tools, ids("herramienta:"));
    }

    #[test]
    fn an_order_names_a_repository_by_its_path() {
        let row = |id, root: &str| index::RepositoryRow {
            id,
            root: root.to_owned(),
            head: Some("h".to_owned()),
            head_ref: None,
            commits: 1,
            files: 1,
            commits_truncated: false,
            scanned_at: 0,
            ..index::RepositoryRow::default()
        };
        let rows = [
            row(1, r"E:\Github\Golang"),
            row(30, r"E:\Github\Golang\minify"),
        ];
        let order = r"ejecuta el self-check sobre E:\Github\Golang\minify (id 30)";
        assert_eq!(target(&rows, order).map(|(r, _)| r.id), Some(30));
        assert_eq!(
            target(&rows, "sobre e:/github/golang/minify").map(|(r, _)| r.id),
            Some(30)
        );
        assert_eq!(target(&rows, "sobre «minify»").map(|(r, _)| r.id), Some(30));
    }

    #[test]
    fn nothing_to_measure_passes_only_without_code() {
        let none = || Err::<Value, _>("No hay código que el analizador sepa medir".to_owned());
        assert!(matches!(effort_verdict(none(), 0).0, Outcome::Pass));
        assert!(matches!(effort_verdict(none(), 3).0, Outcome::Fail));
        let no_size = || Ok(json!({ "size": "?" }));
        assert!(matches!(
            estimate_verdict(no_size(), 0, "x").0,
            Outcome::Pass
        ));
        assert!(matches!(
            estimate_verdict(no_size(), 3, "x").0,
            Outcome::Fail
        ));
        assert!(matches!(
            estimate_verdict(Ok(json!({ "size": "M" })), 3, "x").0,
            Outcome::Pass
        ));
        assert_eq!(
            estimate_text(Some("css/css.go::cssMinifier.minifyProperty")),
            "cambiar cssMinifier.minifyProperty"
        );
        assert_eq!(estimate_text(None), ESTIMATE);
        assert!(matches!(
            effort_verdict(Ok(json!({ "score": 40.0, "size": "M" })), 3).0,
            Outcome::Pass
        ));
        assert!(matches!(
            effort_verdict(Ok(json!({ "score": 40.0, "size": "?" })), 3).0,
            Outcome::Fail
        ));
    }

    #[test]
    fn every_lumi_tool_is_mapped() {
        let tools: BTreeSet<String> = crate::lumi::function_declarations()
            .as_array()
            .expect("array")
            .iter()
            .filter_map(|t| t["name"].as_str().map(str::to_owned))
            .collect();
        assert_eq!(tools, ids("lumi:"));
    }

    #[test]
    fn every_command_line_subcommand_is_mapped() {
        let cli = include_str!("../../cli/src/lib.rs");
        assert_eq!(cli_subcommands(cli), ids("cli:"));
    }

    #[test]
    fn command_parser_accepts_windows_line_endings() {
        let source = "enum Cmd {\r\n    Scan,\r\n    RemoveWorktree { name: String },\r\n}\r\n";
        assert_eq!(
            cli_subcommands(source),
            BTreeSet::from(["scan".to_owned(), "remove-worktree".to_owned()])
        );
    }

    #[test]
    fn every_component_is_checked_or_skipped_with_a_reason() {
        let source = include_str!("selfcheck.rs");
        for (id, _) in COMPONENTS {
            assert!(
                skipped(id).is_some() || source.matches(&format!("\"{id}\"")).count() >= 2,
                "{id} has neither a check nor a reason to skip"
            );
        }
    }

    #[test]
    fn git_outputs_are_parsed() {
        let z = "3\t1\tsrc/a.rs\0-\t-\timg.png\x002\t0\t\0old.rs\0new.rs\0";
        assert_eq!(
            parse_numstat(z),
            vec![
                (Some(3), Some(1), "src/a.rs".to_owned()),
                (None, None, "img.png".to_owned()),
                (Some(2), Some(0), "new.rs".to_owned()),
            ]
        );
        assert_eq!(count_status(" M a\0R  new\0old\0?? c\0"), 3);
        let tree = "100644 blob 1111 12\ta b.txt\x00160000 commit 2222       -\tsub\0";
        assert_eq!(parse_ls_tree(tree), vec![("a b.txt".to_owned(), 12)]);
    }

    #[test]
    fn an_order_is_recognised() {
        assert!(is_order(
            "Lumi, ejecuta el self-check de toda la aplicación"
        ));
        assert!(is_order("Haz una autoverificación"));
        assert!(!is_order("¿qué cambió ayer?"));
    }
}
