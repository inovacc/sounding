//! Agent sessions on this machine, Sounding's side (Lumi spec `14` section 4.13, PROPOSED; ADR
//! 0015, H-067): Lumi lists the coding-assistant sessions of this OS user, is listed by them,
//! receives their messages and answers them, over the harness's own cross-session protocol — the
//! binding section 4.13 records, read live on this machine on 2026-10-28 (Claude Code 2.1.311 and
//! 2.1.312): one record per live session in `~/.claude/sessions/<pid>.json`, its key file
//! `<pid>.<sha256(lowercase(inbox))>.key`, and an inbox that is a named pipe taking one auth line
//! and one frame per connection.
//!
//! Operator, 2026-10-28 (Sounding's answer to Q-14.1 and Q-14.2): a session acts through Lumi only
//! under a grant the person issued for that session id, for one or eight hours, revocable; a
//! message from a session without one is held in the panel, shown and not acted on. A granted
//! session's message is an order: the self-check ([`crate::selfcheck`]) when it asks for one,
//! otherwise a question Lumi answers. Either way the answer goes back to that session's inbox.
//! Issuing a grant asks Lumi's PIN; with the PIN not active a message that changes something is refused whatever the
//! grant (spec `19` R-19.124, R-19.144). Operator, 2026-11-12: a message is always admitted for a turn, unless the
//! person locked the gate; the tools the turn runs are gated one by one ([`crate::effect`]), not the words.
//!
//! As built (distances recorded in `docs/lumi/conformance/`): a grant covers both acting on the
//! order and the reply, there is no per-send card; dead sibling Lumi records are not cleaned; the
//! harness's control frames (`peer_idle_notice`, `peer_message_status`) are shown and not acted on.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tauri::AppHandle;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeServer, ServerOptions};

use crate::agents::step;
use crate::pairing::{hex, random_bytes, same};

/// The name other sessions address Lumi by (never the bare product name, which a session may
/// already carry).
pub(crate) const NAME: &str = "sounding-lumi";
/// The record's `kind`, so a reader never mistakes Lumi for a session of the harness.
const KIND: &str = "lumi";
/// The grants, beside the index.
pub(crate) const GRANTS_FILE: &str = "agent-sessions.json";
/// Longest connection read from a session (the binding's cap is about 1 000 000 characters).
const MAX_INBOUND: u64 = 4 * 1024 * 1024;
/// Longest text Lumi sends in one message (section 4.13 limits).
pub(crate) const MAX_TEXT_OUT: usize = 16 * 1024;
/// A send's whole budget (section 4.13 limits).
const SEND_TIMEOUT: Duration = Duration::from_secs(5);
/// The grant lengths the person can choose, in hours.
const GRANT_HOURS: [u64; 2] = [1, 8];
/// Messages held at once, oldest dropped first.
const MAX_HELD: usize = 20;
/// Windows' "all pipe instances are busy".
const ERROR_PIPE_BUSY: i32 = 231;

/// A session of this machine and user, as its registry record states it.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Session {
    /// Its session id: who it is across restarts.
    pub(crate) id: String,
    pub(crate) name: String,
    /// The last folder of its working directory.
    pub(crate) project: String,
    pub(crate) kind: String,
    pub(crate) status: String,
    /// Until when (seconds since the epoch) the person lets it act through Lumi.
    pub(crate) granted_until: Option<u64>,
    #[serde(skip)]
    pid: u64,
    #[serde(skip)]
    inbox: String,
}

/// A grant: the person lets session `session` act through Lumi until `until`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct Grant {
    pub(crate) session: String,
    pub(crate) name: String,
    pub(crate) until: u64,
}

/// A message from a session without a grant, waiting for the person.
struct Held {
    message: String,
    session: Session,
    text: String,
}

/// Lumi's own inbox, once published.
struct Inbox {
    path: String,
    token: String,
    record: PathBuf,
    key: PathBuf,
}

static INBOX: Mutex<Option<Inbox>> = Mutex::new(None);
static GRANTS: Mutex<Option<(PathBuf, Vec<Grant>)>> = Mutex::new(None);
static HELD: Mutex<Vec<Held>> = Mutex::new(Vec::new());

fn lock<T>(m: &'static Mutex<T>) -> MutexGuard<'static, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// The harness's per-user registry folder.
fn registry_dir() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE").map(|h| PathBuf::from(h).join(".claude").join("sessions"))
}

/// This machine as the records name it (`win32:<host>`, lowercase).
fn domain() -> String {
    let host = std::env::var("COMPUTERNAME").unwrap_or_default();
    format!("win32:{}", host.to_lowercase())
}

/// Where a session's key file is: `<pid>.<sha256 of the lowercase inbox path, hex>.key`.
fn key_path(dir: &Path, pid: u64, inbox: &str) -> PathBuf {
    let h = hex(&Sha256::digest(inbox.to_lowercase().as_bytes()));
    dir.join(format!("{pid}.{h}.key"))
}

/// When this process was created, as a FILETIME (100 ns ticks since 1601), the value a record's
/// `procStart` carries so a reader can tell a live record from one whose pid was reused.
#[allow(unsafe_code)]
fn process_start() -> Option<u64> {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
    let zero = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let (mut created, mut exited, mut kernel, mut user) = (zero, zero, zero, zero);
    // SAFETY: GetCurrentProcess returns a pseudo-handle that needs no closing; GetProcessTimes
    // writes four FILETIMEs into the stack values passed by exclusive reference and reads nothing
    // else Rust owns.
    let ok = unsafe {
        GetProcessTimes(
            GetCurrentProcess(),
            &raw mut created,
            &raw mut exited,
            &raw mut kernel,
            &raw mut user,
        )
    };
    (ok != 0).then(|| (u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime))
}

fn last_folder(path: &str) -> String {
    path.trim_end_matches(['\\', '/'])
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(path)
        .to_owned()
}

/// One record, when it is of this machine and well formed.
fn parse_record(v: &Value, here: &str) -> Option<Session> {
    if v["pidDomain"].as_str()? != here {
        return None;
    }
    let inbox = v["messagingSocketPath"].as_str()?.to_owned();
    Some(Session {
        id: v["sessionId"].as_str()?.to_owned(),
        name: v["name"].as_str().unwrap_or("").to_owned(),
        project: last_folder(v["cwd"].as_str().unwrap_or("")),
        kind: v["kind"].as_str().unwrap_or("").to_owned(),
        status: v["status"].as_str().unwrap_or("").to_owned(),
        granted_until: None,
        pid: v["pid"].as_u64()?,
        inbox,
    })
}

/// The sessions of this machine and user, Lumi's own record left out, with their grants. The
/// registry is a hint (section 4.13): an address is resolved again at every send.
pub(crate) fn list() -> Vec<Session> {
    let Some(dir) = registry_dir() else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let here = domain();
    let ours = lock(&INBOX).as_ref().map(|i| i.path.to_lowercase());
    let grants = grants();
    let mut out: Vec<Session> = entries
        .filter_map(Result::ok)
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| std::fs::read(e.path()).ok())
        .filter_map(|b| serde_json::from_slice::<Value>(&b).ok())
        .filter_map(|v| parse_record(&v, &here))
        .filter(|s| ours.as_deref() != Some(s.inbox.to_lowercase().as_str()))
        .collect();
    for s in &mut out {
        s.granted_until = grants.iter().find(|g| g.session == s.id).map(|g| g.until);
    }
    out.sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
    out
}

/// Publishes Lumi's inbox and record and starts listening; the record and key file are removed by
/// [`stop`] at exit.
pub(crate) fn start(app: &AppHandle, index_dir: &Path, instance: &str) {
    *lock(&GRANTS) = Some((
        index_dir.join(GRANTS_FILE),
        read_grants(&index_dir.join(GRANTS_FILE)),
    ));
    let (Some(dir), Some(name_bytes), Some(token_bytes)) =
        (registry_dir(), random_bytes::<16>(), random_bytes::<16>())
    else {
        eprintln!("lumi sessions: no registry folder or no randomness; not published");
        return;
    };
    let path = format!(r"\\.\pipe\LOCAL\cc-msg-{}", hex(&name_bytes));
    let token = hex(&token_bytes);
    let pid = u64::from(std::process::id());
    let inbox = Inbox {
        record: dir.join(format!("{pid}.json")),
        key: key_path(&dir, pid, &path),
        path,
        token,
    };
    let app = app.clone();
    let instance = instance.to_owned();
    tauri::async_runtime::spawn(async move { serve(app, inbox, dir, instance).await });
}

/// Removes Lumi's record and key file.
pub(crate) fn stop() {
    if let Some(i) = lock(&INBOX).take() {
        let _ = std::fs::remove_file(&i.record);
        let _ = std::fs::remove_file(&i.key);
    }
}

fn publish(inbox: &Inbox, dir: &Path, instance: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let start = process_start().map(|t| t.to_string()).unwrap_or_default();
    let here = domain();
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    // The key file first, then the record, both BOM-less UTF-8 (section 4.13).
    let key = json!({ "peerToken": inbox.token, "procStartFt": start, "pidDomain": here });
    std::fs::write(&inbox.key, key.to_string())?;
    let record = json!({
        "pid": std::process::id(), "sessionId": instance,
        "cwd": std::env::current_dir().map(|d| d.display().to_string()).unwrap_or_default(),
        "startedAt": ms, "procStart": start, "version": env!("CARGO_PKG_VERSION"),
        "peerProtocol": 1, "peerFeatures": [], "kind": KIND, "entrypoint": "sounding",
        "pidDomain": here, "messagingSocketPath": inbox.path, "name": NAME, "nameSource": "app",
        "status": "idle", "updatedAt": ms, "statusUpdatedAt": ms,
    });
    std::fs::write(&inbox.record, record.to_string())
}

async fn serve(app: AppHandle, inbox: Inbox, dir: PathBuf, instance: String) {
    let mut server = match ServerOptions::new()
        .first_pipe_instance(true)
        .reject_remote_clients(true)
        .create(&inbox.path)
    {
        Ok(s) => s,
        Err(e) => {
            eprintln!("lumi sessions: cannot open the inbox: {e}");
            return;
        }
    };
    if let Err(e) = publish(&inbox, &dir, &instance) {
        eprintln!("lumi sessions: cannot publish the record: {e}");
        let _ = std::fs::remove_file(&inbox.key);
        return;
    }
    let path = inbox.path.clone();
    *lock(&INBOX) = Some(inbox);
    loop {
        if server.connect().await.is_err() {
            continue;
        }
        let conn = server;
        // A new instance before handling, so the inbox keeps accepting (the liveness probe
        // connects and closes without writing).
        server = match ServerOptions::new()
            .reject_remote_clients(true)
            .create(&path)
        {
            Ok(s) => s,
            Err(e) => {
                eprintln!("lumi sessions: cannot reopen the inbox: {e}");
                return;
            }
        };
        let app = app.clone();
        tauri::async_runtime::spawn(async move { connection(app, conn).await });
    }
}

async fn connection(app: AppHandle, conn: NamedPipeServer) {
    let mut lines = BufReader::new(conn.take(MAX_INBOUND)).lines();
    // Nothing written: a liveness probe.
    let Ok(Some(auth)) = lines.next_line().await else {
        return;
    };
    let token = serde_json::from_str::<Value>(&auth)
        .ok()
        .filter(|v| v["type"] == "auth")
        .and_then(|v| v["token"].as_str().map(str::to_owned));
    let ours = lock(&INBOX).as_ref().map(|i| i.token.clone());
    let (Some(token), Some(ours)) = (token, ours) else {
        return;
    };
    if !same(&token, &ours) {
        return;
    }
    while let Ok(Some(line)) = lines.next_line().await {
        if line.trim().is_empty() {
            continue;
        }
        if let Ok(frame) = serde_json::from_str::<Value>(&line) {
            inbound(&app, &frame);
        }
    }
}

/// A message's sender, text and id, from a `user` frame.
#[derive(Debug, PartialEq, Eq)]
struct Message {
    from: String,
    from_name: String,
    text: String,
    id: String,
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn attribute(tag: &str, name: &str) -> Option<String> {
    let start = tag.find(&format!("{name}=\""))? + name.len() + 2;
    let len = tag[start..].find('"')?;
    Some(unescape(&tag[start..start + len]))
}

fn parse_message(frame: &Value) -> Option<Message> {
    if frame["type"] != "user" {
        return None;
    }
    let content = &frame["message"]["content"];
    let raw = match content {
        Value::String(s) => s.clone(),
        Value::Array(parts) => parts
            .iter()
            .filter_map(|p| p["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n"),
        _ => return None,
    };
    let mut from = frame["from"].as_str().unwrap_or("").to_owned();
    let mut from_name = String::new();
    let mut text = raw.trim().to_owned();
    if let Some(rest) = text.strip_prefix("<cross-session-message")
        && let Some(end) = rest.find('>')
    {
        let tag = &rest[..end];
        from_name = attribute(tag, "from-name").unwrap_or_default();
        if from.is_empty() {
            from = attribute(tag, "from").unwrap_or_default();
        }
        let body = &rest[end + 1..];
        let body = body
            .rfind("</cross-session-message>")
            .map_or(body, |i| &body[..i]);
        text = body.trim().to_owned();
    }
    Some(Message {
        from: from.trim_start_matches("uds:").to_owned(),
        from_name,
        text,
        id: frame["msg_id"].as_str().unwrap_or("").to_owned(),
    })
}

fn sender(inbox: &str) -> Option<Session> {
    list()
        .into_iter()
        .find(|s| s.inbox.eq_ignore_ascii_case(inbox))
}

pub(crate) fn is_granted(session: &str) -> bool {
    let now = now_secs();
    grants()
        .iter()
        .any(|g| g.session == session && g.until > now)
}

/// The build-semaphore notices sessions on this machine broadcast to every inbox (`BUILD?`, `BUILD-START`, `BUILD-END`,
/// `BUILDING`). Sounding never compiles, so they are dropped: no turn for Lumi, no bubble in the chat. Operator,
/// 2026-11-13: the chat filled with them and Lumi spent turns answering them.
fn is_build_notice(text: &str) -> bool {
    let t = text.trim_start();
    ["BUILD?", "BUILD-START", "BUILD-END", "BUILDING"]
        .iter()
        .any(|p| t.starts_with(p))
}

fn inbound(app: &AppHandle, frame: &Value) {
    if frame["type"] == "control" {
        let action = frame["action"].as_str().unwrap_or("");
        let who = frame["from"]
            .as_str()
            .map(|f| f.trim_start_matches("uds:"))
            .and_then(sender);
        let (id, name) = who.map_or((String::new(), String::new()), |s| (s.id, s.name));
        step(
            app,
            &id,
            &name,
            "session_status",
            json!({ "label": action, "status": frame["status"] }),
        );
        return;
    }
    let Some(m) = parse_message(frame) else {
        return;
    };
    if is_build_notice(&m.text) {
        return;
    }
    let message = if m.id.is_empty() {
        crate::agents::ulid()
    } else {
        m.id.clone()
    };
    let shown: String = m.text.chars().take(4000).collect();
    let Some(s) = sender(&m.from) else {
        // agent.unknown: no record of this machine for that inbox; shown, never acted on.
        step(
            app,
            "",
            &m.from_name,
            "session_message",
            json!({
                "message": message, "text": shown, "granted": false, "unknown": true,
            }),
        );
        return;
    };
    // Operator, 2026-11-12: a message is always admitted for a turn (a gate the person locked, or in recovery, refuses
    // it); what Lumi then DOES is gated tool by tool (`crate::effect::TOOLS`), never by the words of the message.
    let actor = format!("peer:{}", s.id);
    if !crate::effect::admitted(crate::pin::state()) {
        // Spec 19 R-19.144: no grant lets a message through then; it is not held or acted on,
        // and the session gets `peer.refused`, never the gate state. `admit` writes the state's refusal event.
        let _ = crate::pin::admit(&actor, crate::pin::Surface::Remote);
        step(
            app,
            &s.id,
            &s.name,
            "session_message",
            json!({
                "message": message, "project": s.project, "text": shown, "granted": false, "refused": true,
            }),
        );
        let id = s.id.clone();
        tauri::async_runtime::spawn(async move {
            let _ = send(&id, "peer.refused").await;
        });
        return;
    }
    crate::pin::record_admitted(&actor);
    crate::agents::bring_forward(app);
    step(
        app,
        &s.id,
        &s.name,
        "session_message",
        json!({
            "message": message, "project": s.project, "text": shown, "granted": true,
        }),
    );
    let app = app.clone();
    tauri::async_runtime::spawn(async move { act(app, s, m.text, message).await });
}

/// Carries out a granted session's order and sends the answer back to it.
async fn act(app: AppHandle, s: Session, text: String, message: String) {
    let _busy = crate::activity::start(format!("Lumi atiende un mensaje de la sesión {}", s.name));
    let reply = if crate::selfcheck::is_order(&text) {
        let progress = |done: usize, total: usize, current: &str| {
            step(
                &app,
                &s.id,
                &s.name,
                "session_work",
                json!({
                    "label": format!("Self-check {done}/{total}: {current}"), "done": done, "total": total,
                }),
            );
        };
        crate::selfcheck::run(&app, &text, &s, progress).await
    } else {
        step(
            &app,
            &s.id,
            &s.name,
            "session_work",
            json!({ "label": "Lumi responde la pregunta" }),
        );
        let focus = crate::agents::FOCUS.load(std::sync::atomic::Ordering::Relaxed);
        let mut args = json!({ "question": text });
        if focus >= 0 {
            args["repository"] = json!(focus);
        }
        let offset = crate::agents::UTC_OFFSET.load(std::sync::atomic::Ordering::Relaxed);
        // A granted session is an agent of the machine: its messages continue one Lumi session, keyed by its
        // session id as the harness's registry proved it (Lumi spec R-14.71).
        let owner = format!("session:{}", s.id);
        match crate::tools::run_as(&app, "ask_lumi", &args, offset, Some(&owner)).await {
            Ok(v) => v["answer"].as_str().unwrap_or("").to_owned(),
            Err(e) => format!("Lumi no pudo responder: {e}"),
        }
    };
    if crate::effect::take_needed(&s.id) {
        // A gated tool was refused for want of the person's permission: leave the card the person answers with the
        // PIN, as a message held before. Granting runs the request again, now allowed.
        let card = format!("{message}:permiso");
        step(
            &app,
            &s.id,
            &s.name,
            "session_message",
            json!({
                "message": card, "project": s.project, "text": text, "granted": false,
            }),
        );
        let mut held = lock(&HELD);
        held.push(Held {
            message: card,
            session: s.clone(),
            text: text.clone(),
        });
        let excess = held.len().saturating_sub(MAX_HELD);
        held.drain(..excess);
    }
    match send(&s.id, &reply).await {
        Ok(bytes) => step(
            &app,
            &s.id,
            &s.name,
            "session_reply",
            json!({ "bytes": bytes, "text": reply }),
        ),
        Err(e) => step(
            &app,
            &s.id,
            &s.name,
            "session_error",
            json!({ "message": e, "text": reply }),
        ),
    }
}

/// `text` cut to at most `max` bytes on a character boundary, saying so when cut.
pub(crate) fn capped(text: &str, max: usize) -> String {
    if text.len() <= max {
        return text.to_owned();
    }
    let note =
        "\n\n[cortado: el mensaje superaba 16 KiB; el informe completo está en el panel de Lumi]";
    let mut end = max.saturating_sub(note.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}{note}", &text[..end])
}

/// A random UUID (version 4), the shape the binding's `msg_id` takes.
fn uuid() -> String {
    let mut b = random_bytes::<16>().unwrap_or([0; 16]);
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h = hex(&b);
    format!(
        "{}-{}-{}-{}-{}",
        &h[..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..]
    )
}

/// The frame Lumi sends: one `user` message wrapped in the protocol's own envelope.
fn frame(from_inbox: &str, text: &str) -> Value {
    let body = text.replace("</cross-session-message>", "</cross-session-message >");
    let content = format!(
        "<cross-session-message from=\"uds:{}\" from-name=\"{NAME}\" from-mode=\"default\">\n{body}\n</cross-session-message>",
        escape(from_inbox)
    );
    json!({
        "msgV": 1, "msg_id": uuid(), "type": "user",
        "message": { "role": "user", "content": content },
        "priority": "next", "from": format!("uds:{from_inbox}"),
    })
}

async fn open(path: &str) -> std::io::Result<tokio::net::windows::named_pipe::NamedPipeClient> {
    loop {
        match ClientOptions::new().open(path) {
            Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY) => {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            r => return r,
        }
    }
}

/// Whether session `id`'s inbox is there right now (a connect-only probe).
pub(crate) async fn reachable(id: &str) -> Result<(), String> {
    let s = list()
        .into_iter()
        .find(|s| s.id == id)
        .ok_or("agent.unknown")?;
    tokio::time::timeout(SEND_TIMEOUT, open(&s.inbox))
        .await
        .map_err(|_| "agent.unreachable (tiempo agotado)".to_owned())?
        .map(drop)
        .map_err(|e| format!("agent.unreachable: {e}"))
}

/// Sends `text` to session `id`, resolving its address now; the bytes sent.
pub(crate) async fn send(id: &str, text: &str) -> Result<usize, String> {
    let s = list()
        .into_iter()
        .find(|s| s.id == id)
        .ok_or("agent.unknown: la sesión ya no está en el registro")?;
    let dir = registry_dir().ok_or("agent.unknown: no hay registro de sesiones")?;
    let key: Value = std::fs::read(key_path(&dir, s.pid, &s.inbox))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .ok_or("agent.unreachable: la sesión no tiene archivo de clave")?;
    let token = key["peerToken"]
        .as_str()
        .ok_or("agent.unreachable: archivo de clave sin token")?
        .to_owned();
    let ours = lock(&INBOX)
        .as_ref()
        .map(|i| i.path.clone())
        .ok_or("el buzón de Lumi no está abierto")?;
    let text = capped(text, MAX_TEXT_OUT);
    let auth = format!("{}\n", json!({ "type": "auth", "token": token }));
    let line = format!("{}\n", frame(&ours, &text));
    let sent = async {
        drop(open(&s.inbox).await?);
        let mut c = open(&s.inbox).await?;
        c.write_all(auth.as_bytes()).await?;
        c.write_all(line.as_bytes()).await?;
        c.flush().await?;
        // Whatever the receiver writes back, until it closes.
        let mut sink = Vec::new();
        let _ = tokio::time::timeout(Duration::from_secs(2), c.read_to_end(&mut sink)).await;
        std::io::Result::Ok(line.len())
    };
    tokio::time::timeout(SEND_TIMEOUT, sent)
        .await
        .map_err(|_| "agent.unreachable: tiempo agotado".to_owned())?
        .map_err(|e| format!("agent.unreachable: {e}"))
}

fn read_grants(path: &Path) -> Vec<Grant> {
    std::fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

/// The grants still in force.
pub(crate) fn grants() -> Vec<Grant> {
    let now = now_secs();
    lock(&GRANTS)
        .as_ref()
        .map(|(_, g)| g.iter().filter(|g| g.until > now).cloned().collect())
        .unwrap_or_default()
}

fn save_grants(g: &mut Option<(PathBuf, Vec<Grant>)>) -> bool {
    let now = now_secs();
    let Some((path, list)) = g.as_mut() else {
        return false;
    };
    list.retain(|g| g.until > now);
    serde_json::to_vec(list).is_ok_and(|b| std::fs::write(path, b).is_ok())
}

/// The person lets session `session` act through Lumi for `hours`; its held messages are carried
/// out now.
pub(crate) fn grant(app: &AppHandle, session: &str, hours: u64) -> Result<u64, String> {
    if !GRANT_HOURS.contains(&hours) {
        return Err("Un permiso dura 1 u 8 horas.".to_owned());
    }
    let s = list()
        .into_iter()
        .find(|s| s.id == session)
        .ok_or("Esa sesión ya no está en este equipo.")?;
    let until = now_secs() + hours * 3600;
    {
        let mut g = lock(&GRANTS);
        let Some((_, list)) = g.as_mut() else {
            return Err("Los permisos no están disponibles.".to_owned());
        };
        list.retain(|g| g.session != session);
        list.push(Grant {
            session: session.to_owned(),
            name: s.name.clone(),
            until,
        });
        if !save_grants(&mut g) {
            return Err("No se pudo guardar el permiso.".to_owned());
        }
    }
    step(
        app,
        &s.id,
        &s.name,
        "session_granted",
        json!({ "until": until }),
    );
    let ready: Vec<Held> = {
        let mut held = lock(&HELD);
        let (mine, rest): (Vec<Held>, Vec<Held>) =
            held.drain(..).partition(|h| h.session.id == session);
        *held = rest;
        mine
    };
    for h in ready {
        let app = app.clone();
        let message = h.message;
        tauri::async_runtime::spawn(async move { act(app, h.session, h.text, message).await });
    }
    Ok(until)
}

/// The person withdraws session `session`'s grant; true when there was one.
pub(crate) fn revoke(session: &str) -> bool {
    let mut g = lock(&GRANTS);
    let Some((_, list)) = g.as_mut() else {
        return false;
    };
    let before = list.len();
    list.retain(|g| g.session != session);
    let removed = list.len() != before;
    save_grants(&mut g);
    removed
}

/// The person drops a held message without acting on it.
pub(crate) fn ignore(app: &AppHandle, message: &str) -> bool {
    let mut held = lock(&HELD);
    let Some(i) = held.iter().position(|h| h.message == message) else {
        return false;
    };
    let h = held.remove(i);
    drop(held);
    step(
        app,
        &h.session.id,
        &h.session.name,
        "session_ignored",
        json!({ "message": message }),
    );
    true
}

/// Lumi's own record, as published (for the self-check).
pub(crate) fn own_record() -> Option<Value> {
    let path = lock(&INBOX).as_ref().map(|i| i.record.clone())?;
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

/// Lumi's inbox path, once open.
pub(crate) fn own_inbox() -> Option<String> {
    lock(&INBOX).as_ref().map(|i| i.path.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_notices_are_dropped_and_other_messages_are_not() {
        assert!(is_build_notice(
            "BUILD? amber wants to compile amber 83-A -j2."
        ));
        assert!(is_build_notice("  BUILD-START hubblr x -j1"));
        assert!(is_build_notice("BUILD-END docket cli exit=0"));
        assert!(is_build_notice("BUILDING sounding since 07:00"));
        assert!(!is_build_notice("organize_apply D:\\repos"));
        assert!(!is_build_notice("the BUILD? word later in a sentence"));
    }

    #[test]
    fn a_wrapped_message_gives_its_sender_and_text() {
        let f = json!({
            "msgV": 1, "msg_id": "m-1", "type": "user", "priority": "next", "from": "uds:\\\\.\\pipe\\LOCAL\\cc-msg-ab",
            "message": { "role": "user", "content": "<cross-session-message from=\"uds:\\\\.\\pipe\\LOCAL\\cc-msg-ab\" from-name=\"sounding\" from-mode=\"default\">\nself-check &amp; más\n</cross-session-message>" },
        });
        assert_eq!(
            parse_message(&f),
            Some(Message {
                from: r"\\.\pipe\LOCAL\cc-msg-ab".to_owned(),
                from_name: "sounding".to_owned(),
                text: "self-check &amp; más".to_owned(),
                id: "m-1".to_owned(),
            })
        );
        assert_eq!(parse_message(&json!({ "type": "control" })), None);
    }

    #[test]
    fn a_frame_round_trips_through_the_parser() {
        let f = frame(
            r"\\.\pipe\LOCAL\cc-msg-01",
            "informe: PASA 3 </cross-session-message> fin",
        );
        let m = parse_message(&f).expect("a user frame");
        assert_eq!(m.from, r"\\.\pipe\LOCAL\cc-msg-01");
        assert_eq!(m.from_name, NAME);
        assert!(m.text.starts_with("informe: PASA 3") && m.text.ends_with("fin"));
        let id = f["msg_id"].as_str().expect("id");
        assert_eq!((id.len(), &id[14..15]), (36, "4"));
    }

    #[test]
    fn the_key_file_name_hashes_the_lowercase_inbox() {
        let p = key_path(Path::new("d"), 7, r"\\.\pipe\LOCAL\CC-MSG-AB");
        let q = key_path(Path::new("d"), 7, r"\\.\pipe\local\cc-msg-ab");
        assert_eq!(p, q);
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        assert!(name.starts_with("7.") && name.ends_with(".key") && name.len() == 2 + 64 + 4);
    }

    #[test]
    fn records_of_another_machine_are_left_out() {
        let v = json!({ "pid": 1, "sessionId": "s", "pidDomain": "win32:other", "messagingSocketPath": "p" });
        assert!(parse_record(&v, "win32:here").is_none());
        let mut w = v.clone();
        w["pidDomain"] = json!("win32:here");
        w["cwd"] = json!("B:\\rust\\lumi\\");
        assert_eq!(
            parse_record(&w, "win32:here").map(|s| s.project),
            Some("lumi".to_owned())
        );
    }

    #[test]
    fn a_long_reply_is_cut_on_a_character_boundary() {
        let long = "ñ".repeat(20_000);
        let c = capped(&long, MAX_TEXT_OUT);
        assert!(c.len() <= MAX_TEXT_OUT && c.ends_with("panel de Lumi]"));
        assert_eq!(capped("corto", 10), "corto");
    }

    #[test]
    fn this_process_has_a_creation_time() {
        assert!(process_start().is_some_and(|t| t > 116_444_736_000_000_000));
    }
}
