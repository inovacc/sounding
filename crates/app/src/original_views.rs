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
use std::convert::Infallible;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::process::{Child, Command, Stdio};
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll};
use std::time::Duration;

use bytes::Bytes;
use http::header::{
    CACHE_CONTROL, CONTENT_SECURITY_POLICY, CONTENT_TYPE, HOST, ORIGIN, REFERER,
    X_CONTENT_TYPE_OPTIONS,
};
use http::{HeaderMap, HeaderValue, Request, Response, StatusCode};
use http_body_util::{Either, Full};
use hyper::body::Incoming;
use hyper_util::rt::TokioIo;
use serde::Serialize;
use tokio::net::TcpStream;
use tower_service::Service;

/// The loopback port the Conocimiento tab frames (the CSP's `frame-src` names it).
pub(crate) const GATEWAY_PORT: u16 = 5180;
/// The vendored upstream trees, in the source checkout.
const VENDOR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ui/vendor");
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
    if let Some(status) = unavailable() {
        return status;
    }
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

/// Why the gateway is not serving, once it failed to start; the tab shows it in place of a view.
static GATEWAY_FAILED: Mutex<Option<String>> = Mutex::new(None);

fn gateway_failed() -> MutexGuard<'static, Option<String>> {
    GATEWAY_FAILED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

/// What the tab shows while the gateway could not start: the reason, as a failed view.
fn unavailable() -> Option<ViewStatus> {
    gateway_failed().clone().map(ViewStatus::failed)
}

/// Binds the gateway on `port` (5180 in the app): loopback only, and a port already taken is the
/// typed [`serve::Error::PortTaken`], never another port, because the window's CSP names 5180.
async fn bind_gateway(port: u16) -> Result<serve::Server, serve::Error> {
    serve::bind(serve::Policy::loopback(port, serve::OnPortTaken::Fail)).await
}

/// The sentence the tab shows for a gateway that could not start.
fn gateway_failure(err: &serve::Error) -> String {
    match err {
        serve::Error::PortTaken { port } => format!(
            "El puerto {port} ya está en uso (¿otra copia de Sounding abierta?): las vistas \
             originales no están disponibles en esta copia."
        ),
        // On Windows a listener bound with SO_EXCLUSIVEADDRUSE answers WSAEACCES, the same code
        // as a reserved port; `serve` reports it as `Bind`, so the sentence names both.
        serve::Error::Bind { addr, source }
            if source.kind() == std::io::ErrorKind::PermissionDenied =>
        {
            format!(
                "El puerto {} está ocupado o reservado por Windows: las vistas originales no \
                 están disponibles en esta copia.",
                addr.port()
            )
        }
        other => format!("No se pudo abrir la pasarela de las vistas originales: {other}"),
    }
}

/// Logs why the gateway did not start and keeps it, so every view of the tab answers it.
fn record_failure(err: &serve::Error) {
    eprintln!("original views: the gateway did not start: {err}");
    *gateway_failed() = Some(gateway_failure(err));
}

/// Starts the gateway. When it cannot (port 5180 taken), the typed error is logged and kept, and
/// every view of the tab answers it as its failure; the views stay unavailable.
pub(crate) fn start_gateway() {
    tauri::async_runtime::spawn(async {
        match bind_gateway(GATEWAY_PORT).await {
            Ok(server) => server.run(Gateway, std::future::pending()).await,
            Err(err) => record_failure(&err),
        }
    });
}

/// The body of a gateway answer: its own text, or the viewer's body passed through.
type Body<B> = Either<Full<Bytes>, B>;

/// The gateway's service: Graphify's page from the selected copy, CodeGraph's viewer for the
/// rest, nothing for a repository other than the selected one.
#[derive(Clone, Copy)]
struct Gateway;

impl Service<Request<Incoming>> for Gateway {
    type Response = Response<Body<Incoming>>;
    type Error = Infallible;
    type Future = Pin<Box<dyn Future<Output = Result<Self::Response, Infallible>> + Send>>;

    fn poll_ready(&mut self, _: &mut Context<'_>) -> Poll<Result<(), Infallible>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, request: Request<Incoming>) -> Self::Future {
        Box::pin(async move { Ok(answer(request).await) })
    }
}

/// Whether `copy` is still the selected repository: an answer read while the selection changed
/// belongs to the previous repository and is not served.
fn still_selected(copy: &Path) -> bool {
    views().selected.as_deref() == Some(copy)
}

fn moved_on<B>() -> Response<Body<B>> {
    local(
        StatusCode::SERVICE_UNAVAILABLE,
        TEXT,
        "La selección cambió mientras se preparaba la respuesta.",
    )
}

async fn answer(request: Request<Incoming>) -> Response<Body<Incoming>> {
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
        return local(
            StatusCode::SERVICE_UNAVAILABLE,
            TEXT,
            "Ningún repositorio seleccionado.",
        );
    };
    let route = request.uri().path();
    if route.starts_with("/graphify/") {
        if route != "/graphify/graph.html" {
            return local(StatusCode::NOT_FOUND, TEXT, "");
        }
        return match tokio::fs::read(copy.join("graphify-out").join("graph.html")).await {
            Ok(_) if !still_selected(&copy) => moved_on(),
            Ok(page) => local(StatusCode::OK, "text/html; charset=utf-8", page),
            Err(_) => local(
                StatusCode::NOT_FOUND,
                TEXT,
                "Graphify todavía no generó el grafo de este repositorio.",
            ),
        };
    }
    let Some(port) = upstream else {
        return local(
            StatusCode::SERVICE_UNAVAILABLE,
            TEXT,
            "El visor de CodeGraph de este repositorio todavía no está listo.",
        );
    };
    match forward(request, port).await {
        Ok(_) if !still_selected(&copy) => moved_on(),
        Ok(answer) => answer,
        Err(err) => {
            eprintln!("original views: the CodeGraph viewer on port {port} did not answer: {err}");
            local(
                StatusCode::BAD_GATEWAY,
                TEXT,
                "El visor de CodeGraph no respondió.",
            )
        }
    }
}

const TEXT: &str = "text/plain; charset=utf-8";

/// Passes `request` to the viewer on `port` over one HTTP/1 connection, addressed to it, and
/// returns its answer shaped for Sounding's frame.
async fn forward<B>(
    mut request: Request<B>,
    port: u16,
) -> Result<Response<Body<Incoming>>, Box<dyn std::error::Error + Send + Sync>>
where
    B: hyper::body::Body<Data = Bytes> + Send + 'static,
    B::Error: Into<Box<dyn std::error::Error + Send + Sync>>,
{
    address_to_viewer(request.headers_mut(), port);
    // The viewer is asked in origin form (`/path?query`), whatever form reached the gateway.
    let target = request
        .uri()
        .path_and_query()
        .map_or("/", http::uri::PathAndQuery::as_str)
        .parse()?;
    *request.uri_mut() = target;
    let stream = TcpStream::connect(("127.0.0.1", port)).await?;
    let (mut sender, connection) =
        hyper::client::conn::http1::handshake(TokioIo::new(stream)).await?;
    tokio::spawn(async move {
        if let Err(err) = connection.await {
            eprintln!("original views: connection to the viewer ended: {err}");
        }
    });
    let answer = sender.send_request(request).await?;
    let (mut parts, body) = answer.into_parts();
    shape_for_frame(&mut parts.headers);
    Ok(Response::from_parts(parts, Either::Right(body)))
}

/// The headers that belong to one connection (RFC 9110 §7.6.1): the ones `Connection` names, then
/// the standard set. Each leg of the gateway has its own connection and hyper writes its framing,
/// so a message's `Transfer-Encoding` is dropped, and with it any `Content-Length` it overrides.
fn strip_hop_by_hop(headers: &mut HeaderMap) {
    // First, while `Transfer-Encoding` is still there whatever `Connection` names.
    if headers.contains_key(http::header::TRANSFER_ENCODING) {
        headers.remove(http::header::CONTENT_LENGTH);
    }
    let named: Vec<String> = headers
        .get_all(http::header::CONNECTION)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .map(|name| name.trim().to_ascii_lowercase())
        .filter(|name| !name.is_empty())
        .collect();
    for name in &named {
        headers.remove(name.as_str());
    }
    for hop in [
        "connection",
        "keep-alive",
        "proxy-connection",
        "proxy-authenticate",
        "proxy-authorization",
        "te",
        "trailer",
        "transfer-encoding",
        "upgrade",
    ] {
        headers.remove(hop);
    }
}

/// Addresses the request to the viewer: its Host, and the gateway's own Origin/Referer turned into
/// the viewer's, which its loopback checks require. Any other Origin passes unchanged and the
/// viewer refuses it as before (`serve` already refuses an Origin that is not the gateway's).
fn address_to_viewer(headers: &mut HeaderMap, port: u16) {
    let from = format!("http://127.0.0.1:{GATEWAY_PORT}");
    let to = format!("http://127.0.0.1:{port}");
    strip_hop_by_hop(headers);
    if let Ok(host) = HeaderValue::from_str(&format!("127.0.0.1:{port}")) {
        headers.insert(HOST, host);
    }
    if headers
        .get(ORIGIN)
        .is_some_and(|origin| origin == from.as_str())
        && let Ok(origin) = HeaderValue::from_str(&to)
    {
        headers.insert(ORIGIN, origin);
    }
    let referer = headers
        .get(REFERER)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix(&format!("{from}/")))
        .map(|rest| format!("{to}/{rest}"));
    if let Some(referer) = referer
        && let Ok(referer) = HeaderValue::from_str(&referer)
    {
        headers.insert(REFERER, referer);
    }
}

/// Lets Sounding frame the viewer and keeps the browser from caching one repository's answers for
/// another.
fn shape_for_frame(headers: &mut HeaderMap) {
    strip_hop_by_hop(headers);
    headers.remove("x-frame-options");
    let policies: Vec<String> = headers
        .get_all(CONTENT_SECURITY_POLICY)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .map(|value| {
            value
                .split(';')
                .map(str::trim)
                .filter(|d| !d.is_empty() && !d.starts_with("frame-ancestors"))
                .chain([FRAME_ANCESTORS])
                .collect::<Vec<_>>()
                .join("; ")
        })
        .collect();
    headers.remove(CONTENT_SECURITY_POLICY);
    for policy in policies {
        if let Ok(policy) = HeaderValue::from_str(&policy) {
            headers.append(CONTENT_SECURITY_POLICY, policy);
        }
    }
    headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
}

/// An answer of the gateway's own: not cached, not sniffed, framed by Sounding only.
fn local<B>(status: StatusCode, kind: &'static str, body: impl Into<Bytes>) -> Response<Body<B>> {
    let mut answer = Response::new(Either::Left(Full::new(body.into())));
    *answer.status_mut() = status;
    let headers = answer.headers_mut();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static(kind));
    headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    headers.insert(
        CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(FRAME_ANCESTORS),
    );
    answer
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_is_addressed_to_the_viewer() {
        let mut headers = HeaderMap::new();
        headers.insert(HOST, HeaderValue::from_static("127.0.0.1:5180"));
        headers.insert(ORIGIN, HeaderValue::from_static("http://127.0.0.1:5180"));
        headers.insert(
            REFERER,
            HeaderValue::from_static("http://127.0.0.1:5180/?repo=1"),
        );
        headers.insert("connection", HeaderValue::from_static("keep-alive"));
        headers.insert("accept", HeaderValue::from_static("*/*"));
        address_to_viewer(&mut headers, 6001);
        assert_eq!(headers[HOST], "127.0.0.1:6001");
        assert_eq!(headers[ORIGIN], "http://127.0.0.1:6001");
        assert_eq!(headers[REFERER], "http://127.0.0.1:6001/?repo=1");
        assert_eq!(headers["accept"], "*/*");
        assert!(!headers.contains_key("connection"));
    }

    #[test]
    fn foreign_origin_is_left_for_the_viewer_to_refuse() {
        let mut headers = HeaderMap::new();
        headers.insert(ORIGIN, HeaderValue::from_static("http://evil.example"));
        address_to_viewer(&mut headers, 6001);
        assert_eq!(headers[ORIGIN], "http://evil.example");
    }

    #[test]
    fn response_can_be_framed_by_sounding_only_and_is_not_cached() {
        let mut headers = HeaderMap::new();
        headers.insert("x-frame-options", HeaderValue::from_static("DENY"));
        headers.insert(CACHE_CONTROL, HeaderValue::from_static("max-age=3600"));
        headers.insert(
            CONTENT_SECURITY_POLICY,
            HeaderValue::from_static("default-src 'none'; frame-ancestors 'none'"),
        );
        shape_for_frame(&mut headers);
        assert!(!headers.contains_key("x-frame-options"));
        assert_eq!(headers[CACHE_CONTROL], "no-store");
        assert_eq!(
            headers[CONTENT_SECURITY_POLICY],
            format!("default-src 'none'; {FRAME_ANCESTORS}").as_str()
        );
    }

    #[test]
    fn copy_names_are_plain() {
        assert_eq!(
            copy_name("closure compiler/x", "57d81fc7a335d7dd"),
            "closure_compiler_x-57d81fc7a335"
        );
    }

    /// CUJ 4 below the window: with the gateway's port held by another listener, the gateway does
    /// not start, the error is the typed `PortTaken` with that port, and the tab's views answer
    /// the failure sentence naming the port. Falsified by binding with `OnPortTaken::AnyFree`, or
    /// by not keeping the failure for the tab.
    #[test]
    fn a_taken_gateway_port_is_typed_and_shown_in_the_tab() {
        tauri::async_runtime::block_on(async {
            let held = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let port = held.local_addr().unwrap().port();
            let err = match bind_gateway(port).await {
                Ok(server) => panic!("bound {} while the port was held", server.local_addr()),
                Err(err) => err,
            };
            assert!(
                matches!(err, serve::Error::PortTaken { port: p } if p == port),
                "{err:?}"
            );

            /// Clears the process-wide failure whatever the test's outcome.
            struct Cleared;
            impl Drop for Cleared {
                fn drop(&mut self) {
                    *gateway_failed() = None;
                }
            }
            let _cleared = Cleared;
            record_failure(&err);
            let shown = unavailable().expect("the tab shows no failure");
            let shown = serde_json::to_value(&shown).unwrap();
            assert_eq!(shown["state"], "failed");
            let step = shown["step"].as_str().unwrap();
            assert!(
                step.contains(&format!("El puerto {port} ya está en uso")),
                "{step}"
            );
        });
    }

    /// Windows' exclusive listener answers WSAEACCES, which `serve` reports as `Bind`: the tab
    /// still names the port as taken or reserved, not a generic failure.
    #[test]
    fn an_exclusively_held_port_is_named_in_the_tab() {
        let err = serve::Error::Bind {
            addr: ([127, 0, 0, 1], GATEWAY_PORT).into(),
            source: std::io::Error::from(std::io::ErrorKind::PermissionDenied),
        };
        let step = gateway_failure(&err);
        assert!(
            step.starts_with(&format!(
                "El puerto {GATEWAY_PORT} está ocupado o reservado"
            )),
            "{step}"
        );
    }

    /// An answer read for one copy is not served once another copy is selected.
    #[test]
    fn an_answer_for_a_copy_no_longer_selected_is_not_served() {
        struct Restored(Option<PathBuf>);
        impl Drop for Restored {
            fn drop(&mut self) {
                views().selected = self.0.take();
            }
        }
        let _restored = Restored(views().selected.take());
        let (a, b) = (Path::new("copies/a"), Path::new("copies/b"));
        views().selected = Some(a.to_owned());
        assert!(still_selected(a));
        views().selected = Some(b.to_owned());
        assert!(!still_selected(a));
        assert_eq!(
            moved_on::<Incoming>().status(),
            StatusCode::SERVICE_UNAVAILABLE
        );
    }

    #[test]
    fn connection_scoped_headers_do_not_cross_the_gateway() {
        let mut headers = HeaderMap::new();
        headers.insert(
            "connection",
            HeaderValue::from_static("keep-alive, X-Secret"),
        );
        headers.insert("x-secret", HeaderValue::from_static("1"));
        headers.insert("te", HeaderValue::from_static("trailers"));
        headers.insert("trailer", HeaderValue::from_static("x-sum"));
        headers.insert("upgrade", HeaderValue::from_static("websocket"));
        headers.insert("proxy-authorization", HeaderValue::from_static("basic x"));
        headers.insert("transfer-encoding", HeaderValue::from_static("chunked"));
        headers.insert("content-length", HeaderValue::from_static("5"));
        headers.insert("accept", HeaderValue::from_static("*/*"));
        strip_hop_by_hop(&mut headers);
        let left: Vec<&str> = headers.keys().map(http::HeaderName::as_str).collect();
        assert_eq!(left, ["accept"]);

        // `Connection` naming `Transfer-Encoding` must not save the `Content-Length` it overrides.
        let mut headers = HeaderMap::new();
        headers.insert("connection", HeaderValue::from_static("transfer-encoding"));
        headers.insert("transfer-encoding", HeaderValue::from_static("chunked"));
        headers.insert("content-length", HeaderValue::from_static("5"));
        strip_hop_by_hop(&mut headers);
        assert!(headers.is_empty(), "{headers:?}");
    }

    /// The gateway's forwarding, against a real viewer stand-in: the request reaches it addressed
    /// to it (Host, Origin, Referer), in origin form, with its body, and the answer comes back
    /// framed by Sounding only and not cached. Falsified by forwarding without
    /// `address_to_viewer` or without `shape_for_frame`.
    #[test]
    fn forwarding_addresses_the_viewer_and_shapes_its_answer() {
        tauri::async_runtime::block_on(async {
            use http_body_util::BodyExt;

            #[derive(Clone, Copy)]
            struct Viewer;
            impl Service<Request<Incoming>> for Viewer {
                type Response = Response<Full<Bytes>>;
                type Error = Infallible;
                type Future =
                    Pin<Box<dyn Future<Output = Result<Self::Response, Infallible>> + Send>>;
                fn poll_ready(&mut self, _: &mut Context<'_>) -> Poll<Result<(), Infallible>> {
                    Poll::Ready(Ok(()))
                }
                fn call(&mut self, request: Request<Incoming>) -> Self::Future {
                    Box::pin(async move {
                        let hops: Vec<&str> = ["x-secret", "te", "upgrade", "proxy-authorization"]
                            .into_iter()
                            .filter(|name| request.headers().contains_key(*name))
                            .collect();
                        let seen = format!(
                            "{} {} host={:?} origin={:?} referer={:?} hops={hops:?} body=",
                            request.method(),
                            request.uri(),
                            request.headers().get(HOST),
                            request.headers().get(ORIGIN),
                            request.headers().get(REFERER),
                        );
                        let body = request.into_body().collect().await.unwrap().to_bytes();
                        let mut answer = Response::new(Full::new(Bytes::from(
                            [seen.as_bytes(), &body].concat(),
                        )));
                        let headers = answer.headers_mut();
                        headers.insert("connection", HeaderValue::from_static("x-hop"));
                        headers.insert("x-hop", HeaderValue::from_static("1"));
                        headers.insert("x-frame-options", HeaderValue::from_static("DENY"));
                        headers.insert(CACHE_CONTROL, HeaderValue::from_static("max-age=60"));
                        headers.insert(
                            CONTENT_SECURITY_POLICY,
                            HeaderValue::from_static("default-src 'self'; frame-ancestors 'none'"),
                        );
                        Ok(answer)
                    })
                }
            }

            let viewer = serve::bind(serve::Policy::loopback(0, serve::OnPortTaken::Fail))
                .await
                .unwrap();
            let port = viewer.local_addr().port();
            tokio::spawn(viewer.run(Viewer, std::future::pending()));

            let request = Request::post(format!("http://127.0.0.1:{GATEWAY_PORT}/api/x?y=1"))
                .header(HOST, format!("127.0.0.1:{GATEWAY_PORT}"))
                .header(ORIGIN, format!("http://127.0.0.1:{GATEWAY_PORT}"))
                .header(REFERER, format!("http://127.0.0.1:{GATEWAY_PORT}/?repo=1"))
                .header("connection", "x-secret")
                .header("x-secret", "1")
                .header("te", "trailers")
                .header("upgrade", "websocket")
                .header("proxy-authorization", "basic x")
                .header("transfer-encoding", "chunked")
                .body(Full::new(Bytes::from_static(b"payload")))
                .unwrap();
            let answer = tokio::time::timeout(Duration::from_secs(10), forward(request, port))
                .await
                .expect("the viewer answered in time")
                .unwrap();
            assert_eq!(answer.status(), StatusCode::OK);
            assert!(!answer.headers().contains_key("x-frame-options"));
            assert!(!answer.headers().contains_key("x-hop"));
            assert_eq!(answer.headers()[CACHE_CONTROL], "no-store");
            assert_eq!(
                answer.headers()[CONTENT_SECURITY_POLICY],
                format!("default-src 'self'; {FRAME_ANCESTORS}").as_str()
            );
            let text = tokio::time::timeout(Duration::from_secs(10), answer.into_body().collect())
                .await
                .expect("the body arrived in time")
                .unwrap()
                .to_bytes();
            let text = String::from_utf8_lossy(&text);
            assert_eq!(
                text,
                format!(
                    "POST /api/x?y=1 host=Some(\"127.0.0.1:{port}\") \
                 origin=Some(\"http://127.0.0.1:{port}\") \
                 referer=Some(\"http://127.0.0.1:{port}/?repo=1\") hops=[] body=payload"
                )
            );
        });
    }
}
