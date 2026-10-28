//! The original CodeGraph and Graphify interfaces for the Conocimiento tab, bound to the repository the person selects.
//!
//! Each tool runs from its vendored upstream tree (`ui/vendor/codegraph`, `ui/vendor/graphify`) over a copy of the
//! selected repository's indexed HEAD, written by [`git::export_head`] under `<index dir>/views/`; the analyzed
//! repository is only read. The tab frames one loopback gateway on [`GATEWAY_PORT`], and the gateway answers for the
//! selected repository only: `/graphify/graph.html` is that copy's Graphify page, everything else goes to the
//! CodeGraph viewer started for that copy. Selecting another repository stops the previous viewer before anything
//! else, so a frame can never show a repository other than the selected one.
//!
//! As built: the vendored trees, CodeGraph's `dist/` and Graphify's `.venv` are read from the source checkout
//! ([`VENDOR`]), and CodeGraph runs on a Node 22 named by `SOUNDING_NODE22` or found under
//! `<index dir>/tools/node22/`; a packaged build does not carry them yet. Telemetry and every LLM backend are off.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde::Serialize;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

/// The loopback port the Conocimiento tab frames (the CSP's `frame-src` names it).
pub(crate) const GATEWAY_PORT: u16 = 5180;
/// The vendored upstream trees, in the source checkout.
const VENDOR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ui/vendor");
/// Longest request or response head the gateway reads.
const MAX_HEAD: usize = 64 * 1024;
/// Who may frame what the gateway serves: Sounding's own window, in development and when built.
const FRAME_ANCESTORS: &str =
    "frame-ancestors http://localhost:5173 tauri://localhost http://tauri.localhost";
/// Written into a copy once CodeGraph's index of it completed.
const CODEGRAPH_DONE: &str = ".sounding-codegraph-done";
/// Windows' CREATE_NO_WINDOW: the tools run without a console window.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Tool {
    CodeGraph,
    Graphify,
}

impl Tool {
    pub(crate) fn parse(name: &str) -> Option<Self> {
        match name {
            "codegraph" => Some(Self::CodeGraph),
            "graphify" => Some(Self::Graphify),
            _ => None,
        }
    }
}

/// What the tab shows: the frame's address once the view is ready, otherwise the step in progress or the failure.
#[derive(Clone, Serialize)]
pub(crate) struct ViewStatus {
    state: &'static str,
    step: String,
    url: Option<String>,
}

impl ViewStatus {
    fn preparing(step: impl Into<String>) -> Self {
        Self {
            state: "preparing",
            step: step.into(),
            url: None,
        }
    }
    fn failed(step: impl Into<String>) -> Self {
        Self {
            state: "failed",
            step: step.into(),
            url: None,
        }
    }
    fn ready(url: String) -> Self {
        Self {
            state: "ready",
            step: String::new(),
            url: Some(url),
        }
    }
}

enum Job {
    Preparing(String),
    Failed(String),
}

struct Server {
    copy: PathBuf,
    port: u16,
    child: Child,
}

#[derive(Default)]
struct Views {
    /// The copy the gateway answers for; no other is ever served.
    selected: Option<PathBuf>,
    /// The CodeGraph viewer, for one copy at a time.
    server: Option<Server>,
    jobs: HashMap<(PathBuf, Tool), Job>,
}

static VIEWS: LazyLock<Mutex<Views>> = LazyLock::new(Mutex::default);
/// One export at a time, so two tools preparing the same copy never write it twice.
static EXPORT: Mutex<()> = Mutex::new(());

fn views() -> MutexGuard<'static, Views> {
    VIEWS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The repository being shown: where its copy lives and what it was copied from.
pub(crate) struct Selection<'a> {
    pub(crate) repo_id: i64,
    pub(crate) name: &'a str,
    pub(crate) root: &'a Path,
    pub(crate) head: &'a str,
    pub(crate) views_dir: &'a Path,
}

/// Selects the repository and returns what `tool`'s view of it is: ready (with the frame's address), being prepared
/// (the step), or failed. Preparation runs in the background; the tab asks again until it is ready. `retry` starts a
/// failed preparation over.
pub(crate) fn open(sel: &Selection<'_>, tool: Tool, retry: bool) -> ViewStatus {
    let copy = sel.views_dir.join(copy_name(sel.name, sel.head));
    let mut v = views();
    v.selected = Some(copy.clone());
    // The viewer of another repository (or of an older HEAD) stops before anything else is answered.
    if v.server.as_ref().is_some_and(|s| s.copy != copy) {
        stop_server(&mut v);
    }
    let key = (copy.clone(), tool);
    match v.jobs.get(&key) {
        Some(Job::Preparing(step)) => return ViewStatus::preparing(step.clone()),
        Some(Job::Failed(reason)) if !retry => return ViewStatus::failed(reason.clone()),
        _ => {}
    }
    if !prepared(tool, &copy) {
        v.jobs
            .insert(key, Job::Preparing("Copiando el HEAD indexado…".to_owned()));
        let (root, head) = (sel.root.to_owned(), sel.head.to_owned());
        std::thread::spawn(move || {
            let result = prepare(tool, &root, &head, &copy);
            let mut v = views();
            match result {
                Ok(()) => v.jobs.remove(&(copy, tool)),
                Err(reason) => v.jobs.insert((copy, tool), Job::Failed(reason)),
            };
        });
        return ViewStatus::preparing("Copiando el HEAD indexado…");
    }
    v.jobs.remove(&key);
    let stamp = format!("repo={}&head={}", sel.repo_id, short(sel.head));
    match tool {
        Tool::Graphify => ViewStatus::ready(format!(
            "http://127.0.0.1:{GATEWAY_PORT}/graphify/graph.html?{stamp}"
        )),
        Tool::CodeGraph => {
            if v.server.is_none() {
                match start_server(&copy) {
                    Ok(server) => v.server = Some(server),
                    Err(reason) => return ViewStatus::failed(reason),
                }
            }
            let Some(server) = v.server.as_mut() else {
                return ViewStatus::failed("El visor de CodeGraph no arrancó.");
            };
            if let Ok(Some(status)) = server.child.try_wait() {
                v.server = None;
                return ViewStatus::failed(format!("El visor de CodeGraph se cerró ({status})."));
            }
            if listening(server.port) {
                ViewStatus::ready(format!("http://127.0.0.1:{GATEWAY_PORT}/?{stamp}"))
            } else {
                ViewStatus::preparing("Arrancando el visor de CodeGraph…")
            }
        }
    }
}

/// Stops the CodeGraph viewer (at exit).
pub(crate) fn stop() {
    stop_server(&mut views());
}

/// Stops the viewer and every process under it: CodeGraph relaunches itself as a child (`--liftoff-only`), so
/// stopping only the launcher would leave the process that holds the port.
fn stop_server(v: &mut Views) {
    if let Some(mut server) = v.server.take() {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            let _ = Command::new("taskkill")
                .args(["/PID", &server.child.id().to_string(), "/T", "/F"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .creation_flags(CREATE_NO_WINDOW)
                .status();
        }
        let _ = server.child.kill();
        let _ = server.child.wait();
    }
}

fn short(head: &str) -> &str {
    &head[..head.len().min(12)]
}

fn copy_name(name: &str, head: &str) -> String {
    let name: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    format!("{name}-{}", short(head))
}

fn prepared(tool: Tool, copy: &Path) -> bool {
    match tool {
        Tool::CodeGraph => copy.join(CODEGRAPH_DONE).is_file(),
        Tool::Graphify => copy.join("graphify-out").join("graph.html").is_file(),
    }
}

fn set_step(copy: &Path, tool: Tool, step: &str) {
    views()
        .jobs
        .insert((copy.to_owned(), tool), Job::Preparing(step.to_owned()));
}

fn prepare(tool: Tool, root: &Path, head: &str, copy: &Path) -> Result<(), String> {
    {
        let _export = EXPORT.lock().unwrap_or_else(PoisonError::into_inner);
        if !copy.join(".git").is_dir() {
            let partial = copy.with_extension("partial");
            let _ = std::fs::remove_dir_all(&partial);
            git::export_head(root, head, &partial)
                .map_err(|e| format!("No se pudo copiar el HEAD: {}", crate::report(&e)))?;
            std::fs::rename(&partial, copy)
                .map_err(|e| format!("No se pudo preparar la copia: {e}"))?;
        }
    }
    match tool {
        Tool::CodeGraph => {
            set_step(copy, tool, "CodeGraph está indexando el repositorio…");
            let node = node22()?;
            run(codegraph(&node).arg("init").arg(copy), "codegraph init")?;
            std::fs::write(copy.join(CODEGRAPH_DONE), head)
                .map_err(|e| format!("No se pudo marcar el índice de CodeGraph: {e}"))
        }
        Tool::Graphify => {
            set_step(copy, tool, "Graphify está extrayendo el código…");
            run(
                graphify()
                    .arg("extract")
                    .arg(".")
                    .arg("--code-only")
                    .current_dir(copy),
                "graphify extract",
            )?;
            set_step(copy, tool, "Graphify está agrupando las comunidades…");
            run(
                graphify().arg("cluster-only").arg(copy),
                "graphify cluster-only",
            )
        }
    }
}

fn command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut c = Command::new(program);
    c.env("DO_NOT_TRACK", "1")
        .env("CODEGRAPH_TELEMETRY", "0")
        .env("CODEGRAPH_UI", "1")
        .env("GRAPHIFY_BACKEND", "none")
        .stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c
}

fn codegraph(node: &Path) -> Command {
    let mut c = command(node);
    c.arg(
        Path::new(VENDOR)
            .join("codegraph")
            .join("dist")
            .join("bin")
            .join("codegraph.js"),
    );
    c
}

fn graphify() -> Command {
    command(
        Path::new(VENDOR)
            .join("graphify")
            .join(".venv")
            .join("Scripts")
            .join("graphify.exe"),
    )
}

/// The Node 22 CodeGraph needs (it refuses newer majors): `SOUNDING_NODE22`, else `<index dir>/tools/node22/node.exe`.
fn node22() -> Result<PathBuf, String> {
    let named = std::env::var_os("SOUNDING_NODE22").map(PathBuf::from);
    let bundled = index::default_path()
        .parent()
        .map(|dir| dir.join("tools").join("node22").join("node.exe"));
    named
        .into_iter()
        .chain(bundled)
        .find(|p| p.is_file())
        .ok_or_else(|| "CodeGraph necesita Node 22: no está en SOUNDING_NODE22 ni en la carpeta tools\\node22 del índice.".to_owned())
}

fn run(c: &mut Command, what: &str) -> Result<(), String> {
    let out = c
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("No se pudo ejecutar {what}: {e}"))?;
    if out.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&out.stderr);
    let last = stderr
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("");
    Err(format!("{what} terminó con {}: {last}", out.status))
}

fn start_server(copy: &Path) -> Result<Server, String> {
    let port = std::net::TcpListener::bind(("127.0.0.1", 0))
        .and_then(|l| l.local_addr())
        .map(|a| a.port())
        .map_err(|e| format!("No hay un puerto libre para el visor: {e}"))?;
    let node = node22()?;
    let child = codegraph(&node)
        .arg("ui")
        .arg(copy)
        .args(["--port", &port.to_string(), "--no-open", "--read-only"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("No se pudo arrancar el visor de CodeGraph: {e}"))?;
    Ok(Server {
        copy: copy.to_owned(),
        port,
        child,
    })
}

fn listening(port: u16) -> bool {
    std::net::TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_millis(200))
        .is_ok()
}

/// Starts the gateway; a port already taken is reported and the views stay unavailable.
pub(crate) fn start_gateway() {
    tauri::async_runtime::spawn(async {
        let listener = match TcpListener::bind(("127.0.0.1", GATEWAY_PORT)).await {
            Ok(l) => l,
            Err(e) => {
                eprintln!("original views: cannot listen on 127.0.0.1:{GATEWAY_PORT}: {e}");
                return;
            }
        };
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                continue;
            };
            tauri::async_runtime::spawn(async move {
                let _ = serve(stream).await;
            });
        }
    });
}

async fn serve(mut client: TcpStream) -> std::io::Result<()> {
    let Some((head, rest)) = read_head(&mut client).await? else {
        return Ok(());
    };
    let path = head.split_whitespace().nth(1).unwrap_or("/").to_owned();
    let (selected, upstream) = {
        let v = views();
        let upstream = v
            .server
            .as_ref()
            .filter(|s| v.selected.as_ref() == Some(&s.copy))
            .map(|s| s.port);
        (v.selected.clone(), upstream)
    };
    let Some(copy) = selected else {
        return respond(
            &mut client,
            "503 Service Unavailable",
            "text/plain; charset=utf-8",
            "Ningún repositorio seleccionado.".as_bytes(),
        )
        .await;
    };
    let route = path.split('?').next().unwrap_or("/");
    if route.starts_with("/graphify/") {
        if route != "/graphify/graph.html" {
            return respond(
                &mut client,
                "404 Not Found",
                "text/plain; charset=utf-8",
                b"",
            )
            .await;
        }
        return match tokio::fs::read(copy.join("graphify-out").join("graph.html")).await {
            Ok(page) => respond(&mut client, "200 OK", "text/html; charset=utf-8", &page).await,
            Err(_) => {
                respond(
                    &mut client,
                    "404 Not Found",
                    "text/plain; charset=utf-8",
                    "Graphify todavía no generó el grafo de este repositorio.".as_bytes(),
                )
                .await
            }
        };
    }
    let Some(port) = upstream else {
        return respond(
            &mut client,
            "503 Service Unavailable",
            "text/plain; charset=utf-8",
            "El visor de CodeGraph de este repositorio todavía no está listo.".as_bytes(),
        )
        .await;
    };
    let mut upstream = TcpStream::connect(("127.0.0.1", port)).await?;
    upstream
        .write_all(rewrite_request(&head, port).as_bytes())
        .await?;
    upstream.write_all(&rest).await?;
    let Some((response, body)) = read_head(&mut upstream).await? else {
        return Ok(());
    };
    client
        .write_all(rewrite_response(&response).as_bytes())
        .await?;
    client.write_all(&body).await?;
    tokio::io::copy(&mut upstream, &mut client).await?;
    client.shutdown().await
}

/// Reads up to the blank line ending an HTTP head; returns the head (without it) and any bytes read past it.
async fn read_head(stream: &mut TcpStream) -> std::io::Result<Option<(String, Vec<u8>)>> {
    let mut buf = Vec::with_capacity(4096);
    let mut chunk = [0u8; 4096];
    loop {
        if let Some(end) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&buf[..end]).into_owned();
            return Ok(Some((head, buf[end + 4..].to_vec())));
        }
        if buf.len() > MAX_HEAD {
            return Ok(None);
        }
        let n = stream.read(&mut chunk).await?;
        if n == 0 {
            return Ok(None);
        }
        buf.extend_from_slice(&chunk[..n]);
    }
}

/// Addresses the request to the viewer: its Host, and the gateway's own Origin/Referer turned into the viewer's,
/// which its loopback checks require. Any other Origin passes unchanged and the viewer refuses it as before.
fn rewrite_request(head: &str, port: u16) -> String {
    let from = format!("http://127.0.0.1:{GATEWAY_PORT}");
    let to = format!("http://127.0.0.1:{port}");
    let mut lines = head.split("\r\n");
    let mut out = String::from(lines.next().unwrap_or(""));
    for line in lines {
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim();
        match name.trim().to_ascii_lowercase().as_str() {
            "host" | "connection" | "keep-alive" | "proxy-connection" => continue,
            "origin" if value == from => out.push_str(&format!("\r\nOrigin: {to}")),
            "referer" if value.starts_with(&format!("{from}/")) => {
                out.push_str(&format!("\r\nReferer: {to}{}", &value[from.len()..]));
            }
            _ => {
                out.push_str("\r\n");
                out.push_str(line);
            }
        }
    }
    out.push_str(&format!(
        "\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
    ));
    out
}

/// Lets Sounding frame the viewer and keeps the browser from caching one repository's answers for another.
fn rewrite_response(head: &str) -> String {
    let mut lines = head.split("\r\n");
    let mut out = String::from(lines.next().unwrap_or(""));
    for line in lines {
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        match name.trim().to_ascii_lowercase().as_str() {
            "x-frame-options" | "cache-control" | "connection" | "keep-alive" => continue,
            "content-security-policy" => {
                let csp: Vec<String> = value
                    .split(';')
                    .map(str::trim)
                    .filter(|d| !d.is_empty() && !d.starts_with("frame-ancestors"))
                    .map(str::to_owned)
                    .chain([FRAME_ANCESTORS.to_owned()])
                    .collect();
                out.push_str(&format!("\r\nContent-Security-Policy: {}", csp.join("; ")));
            }
            _ => {
                out.push_str("\r\n");
                out.push_str(line);
            }
        }
    }
    out.push_str("\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n");
    out
}

async fn respond(
    client: &mut TcpStream,
    status: &str,
    kind: &str,
    body: &[u8],
) -> std::io::Result<()> {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: {FRAME_ANCESTORS}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    client.write_all(head.as_bytes()).await?;
    client.write_all(body).await?;
    client.shutdown().await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_is_addressed_to_the_viewer() {
        let head = "GET /assets/a.js HTTP/1.1\r\nHost: 127.0.0.1:5180\r\nOrigin: http://127.0.0.1:5180\r\nReferer: http://127.0.0.1:5180/?repo=1\r\nConnection: keep-alive\r\nAccept: */*";
        let out = rewrite_request(head, 6001);
        assert!(out.starts_with("GET /assets/a.js HTTP/1.1\r\n"));
        assert!(out.contains("\r\nOrigin: http://127.0.0.1:6001\r\n"));
        assert!(out.contains("\r\nReferer: http://127.0.0.1:6001/?repo=1\r\n"));
        assert!(out.contains("\r\nHost: 127.0.0.1:6001\r\n"));
        assert!(out.contains("\r\nAccept: */*\r\n"));
        assert!(!out.contains("keep-alive"));
        assert!(out.ends_with("Connection: close\r\n\r\n"));
    }

    #[test]
    fn foreign_origin_is_left_for_the_viewer_to_refuse() {
        let out = rewrite_request("GET / HTTP/1.1\r\nOrigin: http://evil.example", 6001);
        assert!(out.contains("\r\nOrigin: http://evil.example\r\n"));
    }

    #[test]
    fn response_can_be_framed_by_sounding_only_and_is_not_cached() {
        let head = "HTTP/1.1 200 OK\r\nX-Frame-Options: DENY\r\nCache-Control: max-age=3600\r\nContent-Security-Policy: default-src 'none'; frame-ancestors 'none'";
        let out = rewrite_response(head);
        assert!(!out.to_ascii_lowercase().contains("x-frame-options"));
        assert!(!out.contains("max-age"));
        assert!(out.contains(&format!(
            "Content-Security-Policy: default-src 'none'; {FRAME_ANCESTORS}\r\n"
        )));
        assert!(out.contains("\r\nCache-Control: no-store\r\n"));
    }

    #[test]
    fn copy_names_are_plain() {
        assert_eq!(
            copy_name("closure compiler/x", "57d81fc7a335d7dd"),
            "closure_compiler_x-57d81fc7a335"
        );
    }
}
