//! External agents over MCP, Sounding's side (Lumi spec `14` §4.8, R-14.70: an agent's MCP
//! commands go to the host's Lumi, which carries them out inside the host, in sight). The MCP
//! bridge (`sounding mcp`, [`crate::bridge`]) connects to this instance's local endpoint, the named
//! pipe `\\.\pipe\lumi-<instance>` listed in the per-user registry
//! `%LOCALAPPDATA%\Lumi\instances\<instance>.json`; the messages are the spec's JSON-RPC lines.
//!
//! An agent pairs once by the eight-digit code Lumi's panel shows ([`crate::pairing`]); its token
//! then opens every connection (`lumi.link.open`).
//!
//! As built (distances from the spec, recorded in `docs/lumi/`): the link is plaintext, with no
//! Noise session; pairing is by the deprecated eight-digit code and bearer token, not the six-digit
//! code over X25519, and the host credential (Lumi's PIN, [`crate::pin`]) does not confirm it. A pairing reaches no
//! tool by itself: each call needs a grant of the tool's scope ([`crate::scopes`], `lumi.scope.request`, the person's
//! card in the Lumi panel). Outside the PIN's `ACTIVE` state every request is answered
//! `peer.refused` (spec `19` R-19.144). Each tool's answer has an upload row (`provider` `peer`, the
//! agent in `model`, `lumi.call/<tool>` as the route) committed before it is returned (spec `08` R-08.20); its data
//! kinds are the tool's name, not the spec's kind codes.

use std::path::PathBuf;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::pairing::{Book, Claim, PAIRINGS_FILE, Peer, shown, token_hash};
use crate::pin::Surface;
use crate::{scopes, tools};
use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::windows::named_pipe::{NamedPipeServer, ServerOptions};

/// The window's event for every step of an agent's session.
pub(crate) const EVENT: &str = "lumi-agent";
/// The product name this host answers a pairing with.
const HOST_NAME: &str = "sounding";
/// Longest line accepted from a bridge (the spec's agent request limit).
const MAX_REQUEST: usize = 64 * 1024;
/// Largest result returned (the spec's result limit).
const MAX_RESULT: usize = 200_000;
/// Calls per minute per session.
const CALLS_PER_MINUTE: usize = 30;

/// The pairings and paired agents, opened by [`start`].
static BOOK: Mutex<Option<Book>> = Mutex::new(None);
/// Minutes east of UTC of the person's clock, as the window last said.
pub(crate) static UTC_OFFSET: AtomicI64 = AtomicI64::new(0);
/// The repository the window has open (its index id), or -1 when none, as the window last said.
pub(crate) static FOCUS: AtomicI64 = AtomicI64::new(-1);

/// A ULID: 48 bits of milliseconds and 80 random bits, Crockford base 32.
pub(crate) fn ulid() -> String {
    use std::hash::{BuildHasher, Hasher};
    const A: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis())
        & ((1 << 48) - 1);
    let mut r: u128 = 0;
    for _ in 0..2 {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u128(ms);
        r = (r << 64) | u128::from(h.finish());
    }
    let v = (ms << 80) | (r & ((1 << 80) - 1));
    (0..26)
        .rev()
        .map(|i| char::from(A[usize::try_from((v >> (i * 5)) & 31).unwrap_or(0)]))
        .collect()
}

/// The registry folder of running Lumi instances for this OS user.
pub(crate) fn registry_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("Lumi").join("instances"))
}

/// This installation's instance id, created once beside the index.
pub(crate) fn instance_id(index_dir: &std::path::Path) -> String {
    let file = index_dir.join("lumi-instance");
    if let Ok(s) = std::fs::read_to_string(&file) {
        let s = s.trim();
        if s.len() == 26 && s.chars().all(|c| c.is_ascii_alphanumeric()) {
            return s.to_owned();
        }
    }
    let id = ulid();
    let _ = std::fs::write(&file, &id);
    id
}

/// Starts listening for bridges and writes this instance's registry entry; returns the entry's
/// path, to delete at exit.
pub(crate) fn start(app: &AppHandle, index_dir: &std::path::Path) -> Option<PathBuf> {
    *book() = Some(Book::open(index_dir.join(PAIRINGS_FILE)));
    scopes::start(index_dir);
    let instance = instance_id(index_dir);
    let pipe = format!(r"\\.\pipe\lumi-{instance}");
    let entry = registry_dir().map(|d| d.join(format!("{instance}.json")));
    let app = app.clone();
    let written = entry.clone();
    // The pipe needs the async runtime's reactor, so it is created inside the task; the registry
    // entry is written once it listens.
    tauri::async_runtime::spawn(async move { serve(app, pipe, instance, written).await });
    entry
}

fn register(path: &std::path::Path, instance: &str, pipe: &str) {
    let started_at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let body = json!({ "instance": instance, "name": HOST_NAME, "pipe": pipe, "pid": std::process::id(), "started_at": started_at });
    let ok = path
        .parent()
        .is_some_and(|dir| std::fs::create_dir_all(dir).is_ok())
        && std::fs::write(path, body.to_string()).is_ok();
    if !ok {
        eprintln!(
            "lumi agents: cannot write the registry entry {}",
            path.display()
        );
    }
}

async fn serve(app: AppHandle, pipe: String, instance: String, entry: Option<PathBuf>) {
    let mut server = match ServerOptions::new()
        .first_pipe_instance(true)
        .reject_remote_clients(true)
        .create(&pipe)
    {
        Ok(s) => s,
        Err(e) => {
            eprintln!("lumi agents: cannot listen on {pipe}: {e}");
            return;
        }
    };
    if let Some(path) = &entry {
        register(path, &instance, &pipe);
    }
    loop {
        if server.connect().await.is_err() {
            continue;
        }
        let conn = server;
        server = match ServerOptions::new()
            .reject_remote_clients(true)
            .create(&pipe)
        {
            Ok(s) => s,
            Err(e) => {
                eprintln!("lumi agents: cannot reopen {pipe}: {e}");
                return;
            }
        };
        let app = app.clone();
        tauri::async_runtime::spawn(async move { session(app, conn).await });
    }
}

fn book() -> MutexGuard<'static, Option<Book>> {
    BOOK.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The person refuses pairing `pairing` in the window.
pub(crate) fn refuse(app: &AppHandle, pairing: &str) -> bool {
    let Some(name) = book().as_mut().and_then(|b| b.deny(pairing)) else {
        return false;
    };
    step(app, "", &name, "refused", json!({ "pairing": pairing }));
    true
}

/// The paired agents, oldest first.
pub(crate) fn peers() -> Vec<Peer> {
    book().as_ref().map(Book::peers).unwrap_or_default()
}

/// The person forgets a paired agent: its token is refused from now on, live sessions included.
pub(crate) fn forget(token_sha256: &str) -> bool {
    let forgotten = book().as_mut().is_some_and(|b| b.forget(token_sha256));
    scopes::forget(token_sha256);
    forgotten
}

/// One row of `/links` (operator, 2026-12-04): a Lumi instance on this machine or an agent paired with this one.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub(crate) struct Link {
    /// The name the instance gives in its registry entry, or the paired agent's name.
    pub(crate) name: String,
    /// Its registry entry's instance id; `None` for a paired agent with no entry.
    pub(crate) instance: Option<String>,
    /// Its local endpoint answers now.
    pub(crate) active: bool,
    /// Paired with this instance.
    pub(crate) paired: bool,
    /// Its request to pair waits for the person now (the code is in the panel).
    pub(crate) waiting: bool,
}

/// A registry entry of another instance, as the file states it (a hint, never trust: spec `14` section 8).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    pub(crate) instance: String,
    pub(crate) name: String,
    pub(crate) pipe: String,
    pub(crate) started_at: u64,
}

/// An entry's `started_at` in seconds since the Unix epoch. Spec `14` section 8 does not fix its type and the hosts
/// differ (seen 2026-12-04 in the registry: seconds as a number, and RFC 3339 text with or without a fraction and with
/// `Z` or `+00:00`), so both are read. Anything else is `None`.
fn started_seconds(v: &Value) -> Option<u64> {
    v.as_u64().or_else(|| rfc3339_seconds(v.as_str()?))
}

/// `YYYY-MM-DDTHH:MM:SS[.fraction](Z|±HH:MM)` as seconds since the Unix epoch; `None` for any other text or a time
/// before the epoch.
fn rfc3339_seconds(s: &str) -> Option<u64> {
    let b = s.as_bytes();
    let num = |from: usize, len: usize| -> Option<i64> {
        let part = s.get(from..from.checked_add(len)?)?;
        part.bytes()
            .all(|c| c.is_ascii_digit())
            .then(|| part.parse().ok())?
    };
    if b.len() < 20
        || b[4] != b'-'
        || b[7] != b'-'
        || !matches!(b[10], b'T' | b't')
        || b[13] != b':'
        || b[16] != b':'
    {
        return None;
    }
    let (y, mo, d, h, mi, se) = (
        num(0, 4)?,
        num(5, 2)?,
        num(8, 2)?,
        num(11, 2)?,
        num(14, 2)?,
        num(17, 2)?,
    );
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 || se > 60 {
        return None;
    }
    let mut rest = &s[19..];
    if let Some(frac) = rest.strip_prefix('.') {
        let digits = frac.bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 {
            return None;
        }
        rest = &frac[digits..];
    }
    let offset = match rest.as_bytes() {
        [b'Z' | b'z'] => 0,
        [sign @ (b'+' | b'-'), _, _, b':', _, _] => {
            let (oh, om) = (num(s.len() - 5, 2)?, num(s.len() - 2, 2)?);
            if oh > 23 || om > 59 {
                return None;
            }
            let o = oh * 3600 + om * 60;
            if *sign == b'+' { o } else { -o }
        }
        _ => return None,
    };
    // Days from the civil date (Howard Hinnant's days_from_civil), proleptic Gregorian.
    let yy = if mo <= 2 { y - 1 } else { y };
    let era = yy.div_euclid(400);
    let yoe = yy - era * 400;
    let mp = (mo + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    let secs = days
        .checked_mul(86_400)?
        .checked_add(h * 3600 + mi * 60 + se)?
        .checked_sub(offset)?;
    u64::try_from(secs).ok()
}

/// The registry's entries other than instance `own`, newest first. An unreadable or partial file is skipped.
pub(crate) fn entries(dir: &std::path::Path, own: &str) -> Vec<Entry> {
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<Entry> = read
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| std::fs::read_to_string(e.path()).ok())
        .filter_map(|text| serde_json::from_str::<Value>(&text).ok())
        .filter_map(|v| {
            Some(Entry {
                instance: v["instance"].as_str()?.to_owned(),
                name: v["name"].as_str()?.trim().to_owned(),
                pipe: v["pipe"].as_str()?.to_owned(),
                started_at: started_seconds(&v["started_at"]).unwrap_or(0),
            })
        })
        .filter(|e| e.instance != own && !e.name.is_empty() && e.pipe.starts_with(r"\\.\pipe\"))
        .collect();
    out.sort_by(|a, b| {
        b.started_at
            .cmp(&a.started_at)
            .then(a.instance.cmp(&b.instance))
    });
    out
}

/// The rows of `/links`: one per name, from the registry's entries (each with whether its endpoint answered), the
/// paired agents and the names waiting to pair. A name with several entries (a host restarted, an entry left by a
/// crash) shows the entry that answered, else the newest. Names compare without case. Ordered by name.
pub(crate) fn merge_links(
    probed: &[(Entry, bool)],
    peers: &[Peer],
    waiting: &[String],
) -> Vec<Link> {
    let key = |s: &str| s.to_lowercase();
    let mut rows: Vec<Link> = Vec::new();
    for (entry, active) in probed {
        match rows.iter_mut().find(|r| key(&r.name) == key(&entry.name)) {
            Some(row) if *active && !row.active => {
                row.instance = Some(entry.instance.clone());
                row.active = true;
            }
            Some(_) => {}
            None => rows.push(Link {
                name: entry.name.clone(),
                instance: Some(entry.instance.clone()),
                active: *active,
                paired: false,
                waiting: false,
            }),
        }
    }
    let mut mark =
        |name: &str, paired: bool| match rows.iter_mut().find(|r| key(&r.name) == key(name)) {
            Some(row) if paired => row.paired = true,
            Some(row) => row.waiting = true,
            None => rows.push(Link {
                name: name.to_owned(),
                instance: None,
                active: false,
                paired,
                waiting: !paired,
            }),
        };
    for p in peers {
        mark(&p.agent, true);
    }
    for w in waiting {
        mark(w, false);
    }
    rows.sort_by_key(|r| key(&r.name));
    rows
}

/// Whether the local endpoint `pipe` answers: it accepts a connection now, or all its instances are busy. The
/// connection is closed at once (spec `14` section 4.1 step 1, "whose local endpoint answers").
async fn answers(pipe: &str) -> bool {
    const ERROR_PIPE_BUSY: i32 = 231;
    match tokio::net::windows::named_pipe::ClientOptions::new().open(pipe) {
        Ok(_) => true,
        Err(e) => e.raw_os_error() == Some(ERROR_PIPE_BUSY),
    }
}

/// `/links`: the Lumi instances of this machine other than `own`, the agents paired with this one, and those
/// waiting to pair.
pub(crate) async fn links(own: &str) -> Vec<Link> {
    let found = registry_dir().map(|d| entries(&d, own)).unwrap_or_default();
    let mut probed = Vec::with_capacity(found.len());
    for e in found {
        let active = answers(&e.pipe).await;
        probed.push((e, active));
    }
    let (peers, waiting) = book()
        .as_ref()
        .map_or_else(Default::default, |b| (b.peers(), b.waiting(Instant::now())));
    merge_links(&probed, &peers, &waiting)
}

pub(crate) fn step(app: &AppHandle, session: &str, agent: &str, kind: &str, extra: Value) {
    let mut v = json!({ "session": session, "agent": agent, "kind": kind });
    if let (Some(o), Value::Object(e)) = (v.as_object_mut(), extra) {
        o.extend(e);
    }
    let _ = app.emit(EVENT, v);
}

/// Whether Lumi takes a new request from agent `name` (spec `19` R-19.144): only with the PIN active. A refused
/// request is answered `peer.refused` with no data, whatever the gate state; the state goes only to the security
/// events, checked after `peer.unknown` so an unpaired caller learns nothing of it (spec `14` section 4.11).
fn admitted(name: &str, surface: Surface) -> bool {
    crate::pin::admit(&format!("agent:{name}"), surface)
}

fn error(id: &Value, code: i64, message: &str, data: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message, "data": data } })
}

/// A member named like a credential at any depth (R-14.20).
fn carries_credential(v: &Value) -> bool {
    match v {
        Value::Object(o) => o.iter().any(|(k, v)| {
            matches!(
                k.to_ascii_lowercase().as_str(),
                "pin" | "credential" | "automationtoken"
            ) || carries_credential(v)
        }),
        Value::Array(a) => a.iter().any(carries_credential),
        _ => false,
    }
}

fn valid_name(name: &str) -> bool {
    let n = name.trim();
    let folded = n.to_lowercase();
    (1..=64).contains(&n.chars().count())
        && !n.chars().any(char::is_control)
        && folded != HOST_NAME
        && !matches!(folded.as_str(), "you" | "tú" | "tu" | "yo")
}

async fn session(app: AppHandle, conn: NamedPipeServer) {
    let id = ulid();
    let (r, mut w) = tokio::io::split(conn);
    let mut lines = BufReader::new(r).lines();
    let mut agent: Option<Paired> = None;
    let mut calls: Vec<std::time::Instant> = Vec::new();
    while let Ok(Some(line)) = lines.next_line().await {
        let (reply, answered) = if line.len() > MAX_REQUEST {
            (
                error(&Value::Null, -32602, "request too large", Value::Null),
                None,
            )
        } else {
            match serde_json::from_str::<Value>(&line) {
                Ok(msg) => {
                    let reply = handle(&app, &id, &mut agent, &mut calls, &msg).await;
                    // A tool ran and its result is about to leave; an error reply carries no host data.
                    let answered = (msg["method"] == "lumi.call" && reply.get("result").is_some())
                        .then_some(agent.as_ref())
                        .flatten()
                        .map(|p| Answered {
                            agent: p.name.clone(),
                            tool: msg["params"]["tool"].as_str().unwrap_or("").to_owned(),
                        });
                    (reply, answered)
                }
                Err(_) => (
                    error(&Value::Null, -32700, "parse error", Value::Null),
                    None,
                ),
            }
        };
        let mut out = reply.to_string();
        out.push('\n');
        // A tool's answer leaves only once its row is committed, over exactly the line written (spec `08` R-08.20).
        let row = match &answered {
            Some(a) => {
                match crate::audit::commit_answer(&a.agent, &a.tool, out.as_bytes(), &[&a.tool]) {
                    Ok(row) => Some(row),
                    Err(_) => {
                        step(
                            &app,
                            &id,
                            &a.agent,
                            "error",
                            json!({ "tool": a.tool, "message": "transport.audit_failed" }),
                        );
                        out = json!({ "jsonrpc": "2.0", "id": reply["id"], "result": { "ok": false, "error": "transport.audit_failed", "kinds": [], "bytes": 0, "truncated": false } }).to_string();
                        out.push('\n');
                        None
                    }
                }
            }
            None => None,
        };
        let written = w.write_all(out.as_bytes()).await.is_ok();
        if let Some(row) = row {
            row.complete(written);
        }
        if !written {
            break;
        }
    }
    let voided = book().as_mut().map(|b| b.close(&id)).unwrap_or_default();
    for (pairing, name) in voided {
        step(&app, &id, &name, "expired", json!({ "pairing": pairing }));
    }
    if let Some(p) = agent {
        step(&app, &id, &p.name, "closed", json!({}));
    }
}

/// A tool's answer to a paired agent, whose row is committed before it is returned.
struct Answered {
    agent: String,
    tool: String,
}

/// The agent a session speaks for, once paired or reconnected.
struct Paired {
    name: String,
    token_sha256: String,
}

/// Asks for the person's attention without taking it: the taskbar button flashes until the window is used. Operator,
/// 2026-11-13: the window jumping in front on every session message (build notices included) interrupted their work,
/// so nothing an agent sends may raise or focus the window.
pub(crate) fn bring_forward(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.request_user_attention(Some(tauri::UserAttentionType::Informational));
    }
}

async fn handle(
    app: &AppHandle,
    session_id: &str,
    agent: &mut Option<Paired>,
    calls: &mut Vec<std::time::Instant>,
    msg: &Value,
) -> Value {
    let id = &msg["id"];
    let params = &msg["params"];
    if carries_credential(params) {
        return error(id, -31013, "gate.remote_refused", Value::Null);
    }
    match msg["method"].as_str() {
        Some("lumi.pair.request") => {
            let name = params["name"].as_str().unwrap_or("").trim().to_owned();
            if !valid_name(&name) || !admitted(&name, Surface::Pairing) {
                return error(id, -31002, "peer.refused", Value::Null);
            }
            if !params["protocols"]
                .as_array()
                .is_some_and(|p| p.iter().any(|v| v.as_i64() == Some(1)))
            {
                return error(id, -31012, "peer.protocol_mismatch", Value::Null);
            }
            let begun = book().as_mut().map_or(Err("no book"), |b| {
                b.begin(session_id, &name, Instant::now())
            });
            match begun {
                Ok((pairing, code)) => {
                    bring_forward(app);
                    step(
                        app,
                        session_id,
                        &name,
                        "pair",
                        json!({ "pairing": pairing, "code": shown(&code), "seconds": crate::pairing::CODE_LIFETIME.as_secs() }),
                    );
                    json!({ "jsonrpc": "2.0", "id": id, "result": { "pairing": pairing, "name": HOST_NAME, "protocol": 1 } })
                }
                Err(_) => error(
                    id,
                    -31008,
                    "peer.rate_limited",
                    json!({ "retry_after_s": 60 }),
                ),
            }
        }
        Some("lumi.pair.claim") => {
            let pairing = params["pairing"].as_str().unwrap_or("");
            // Checked before the claim, so a code is never spent while Lumi is not available.
            let asking = book().as_ref().and_then(|b| b.asking(pairing));
            if !admitted(asking.as_deref().unwrap_or(""), Surface::Pairing) {
                return error(id, -31002, "peer.refused", Value::Null);
            }
            let mut guard = book();
            let Some(b) = guard.as_mut() else {
                return error(id, -31004, "peer.pairing_expired", Value::Null);
            };
            let name = b.asking(pairing);
            let claimed = b.claim(pairing, params["code"].as_str(), Instant::now());
            drop(guard);
            let name = name.unwrap_or_default();
            match claimed {
                Claim::Paired(token) => {
                    step(
                        app,
                        session_id,
                        &name,
                        "paired",
                        json!({ "pairing": pairing }),
                    );
                    *agent = Some(Paired {
                        name,
                        token_sha256: token_hash(&token),
                    });
                    json!({ "jsonrpc": "2.0", "id": id, "result": { "token": token, "name": HOST_NAME, "protocol": 1 } })
                }
                Claim::NeedsCode => error(
                    id,
                    -31003,
                    "peer.code_mismatch",
                    json!({ "needs_code": true }),
                ),
                Claim::Wrong(left) => {
                    step(
                        app,
                        session_id,
                        &name,
                        "wrong_code",
                        json!({ "pairing": pairing, "tries_left": left }),
                    );
                    error(
                        id,
                        -31003,
                        "peer.code_mismatch",
                        json!({ "tries_left": left }),
                    )
                }
                Claim::Gone(why) => {
                    if !name.is_empty() {
                        step(
                            app,
                            session_id,
                            &name,
                            "expired",
                            json!({ "pairing": pairing }),
                        );
                    }
                    error(id, -31004, "peer.pairing_expired", json!({ "why": why }))
                }
            }
        }
        Some("lumi.link.open") => {
            let token = params["token"].as_str().unwrap_or("");
            let found = book()
                .as_mut()
                .and_then(|b| b.agent_of(token, Instant::now()));
            let Some(name) = found else {
                return error(id, -31001, "peer.unknown", Value::Null);
            };
            if !admitted(&name, Surface::Remote) {
                return error(id, -31002, "peer.refused", Value::Null);
            }
            step(app, session_id, &name, "resumed", json!({}));
            *agent = Some(Paired {
                name,
                token_sha256: token_hash(token),
            });
            json!({ "jsonrpc": "2.0", "id": id, "result": { "paired": true, "name": HOST_NAME, "protocol": 1 } })
        }
        Some("lumi.call") => {
            let still = agent
                .as_ref()
                .is_some_and(|p| book().as_ref().is_some_and(|b| b.holds(&p.token_sha256)));
            let Some(name) = agent.as_ref().filter(|_| still).map(|p| p.name.clone()) else {
                *agent = None;
                return error(id, -31001, "peer.unknown", Value::Null);
            };
            if !admitted(&name, Surface::Remote) {
                return error(id, -31002, "peer.refused", Value::Null);
            }
            let now = std::time::Instant::now();
            calls.retain(|t| now.duration_since(*t) < Duration::from_secs(60));
            if calls.len() >= CALLS_PER_MINUTE {
                return error(
                    id,
                    -31008,
                    "peer.rate_limited",
                    json!({ "retry_after_s": 60 }),
                );
            }
            calls.push(now);
            let tool = params["tool"].as_str().unwrap_or("").to_owned();
            let args = params["args"].clone();
            let repository = tools::resolve(app, &args).ok();
            // A grant for the tool's scope, on this repository, or nothing is read (spec `14` section 4.4 step 2, L20).
            let token = agent.as_ref().map_or("", |p| p.token_sha256.as_str());
            if tools::catalogued(&tool)
                && !scopes::authorize(token, &tool, repository.as_ref().map(|r| r.id))
            {
                let scope = scopes::scope_of(&tool);
                scopes::note_missing(
                    session_id,
                    &scope,
                    repository.map(|r| (r.id, tools::name_of(&r.root))),
                );
                return error(id, -31005, "peer.scope_missing", json!({ "scope": scope }));
            }
            let call = ulid();
            let follow = match (tools::tab_of(&tool, &args), &repository) {
                (Some(tab), Some(r)) => json!({ "repo_id": r.id, "tab": tab }),
                _ => Value::Null,
            };
            step(
                app,
                session_id,
                &name,
                "call",
                json!({
                    "call": call, "tool": tool, "label": tools::label(&tool), "follow": follow,
                }),
            );
            let offset = UTC_OFFSET.load(Ordering::Relaxed);
            // The identity the host proved, not the name the agent wrote: ask_lumi's session is keyed by it.
            let key = agent.as_ref().map(|p| p.token_sha256.clone());
            match tools::run_as(app, &tool, &args, offset, key.as_deref()).await {
                Ok(json) => {
                    let text = json.to_string();
                    let truncated = text.len() > MAX_RESULT;
                    let (json, bytes) = if truncated {
                        (
                            json!({ "truncated": true, "note": "El resultado superó 200 000 bytes y no se envió." }),
                            text.len(),
                        )
                    } else {
                        (json, text.len())
                    };
                    step(
                        app,
                        session_id,
                        &name,
                        "result",
                        json!({ "call": call, "tool": tool, "bytes": bytes, "truncated": truncated }),
                    );
                    json!({ "jsonrpc": "2.0", "id": id, "result": { "ok": true, "json": json, "kinds": [tool], "bytes": bytes, "truncated": truncated } })
                }
                Err(e) => {
                    step(
                        app,
                        session_id,
                        &name,
                        "error",
                        json!({ "call": call, "tool": tool, "message": e }),
                    );
                    json!({ "jsonrpc": "2.0", "id": id, "result": { "ok": false, "error": e, "kinds": [tool], "bytes": 0, "truncated": false } })
                }
            }
        }
        Some("lumi.scope.request") => {
            let still = agent
                .as_ref()
                .is_some_and(|p| book().as_ref().is_some_and(|b| b.holds(&p.token_sha256)));
            let Some(p) = agent.as_ref().filter(|_| still) else {
                *agent = None;
                return error(id, -31001, "peer.unknown", Value::Null);
            };
            let (name, token) = (p.name.clone(), p.token_sha256.clone());
            if !admitted(&name, Surface::Remote) {
                return error(id, -31002, "peer.refused", Value::Null);
            }
            // One scope per request, one of the catalogue's (section 4.3 step 5); nothing shown otherwise.
            let Some((scope, tool)) = params["scope"]
                .as_str()
                .and_then(|s| scopes::tool_of(s).map(|t| (s.to_owned(), t)))
            else {
                return error(id, -32602, "invalid params", Value::Null);
            };
            let reason: String = params["reason"]
                .as_str()
                .unwrap_or("")
                .chars()
                .filter(|c| !c.is_control())
                .take(280)
                .collect();
            match scopes::request(app, session_id, &name, &token, &scope, &tool, &reason).await {
                scopes::Answer::Granted { once, expires_at } => json!({
                    "jsonrpc": "2.0", "id": id,
                    "result": {
                        "scope": scope, "status": if once { "once" } else { "active" },
                        "expires_at": crate::ua_ai::rfc3339(i64::try_from(expires_at).unwrap_or(i64::MAX)),
                    }
                }),
                scopes::Answer::Refused => {
                    error(id, -31006, "peer.scope_refused", json!({ "scope": scope }))
                }
                scopes::Answer::Locked => error(id, -31002, "peer.refused", Value::Null),
            }
        }
        _ => error(id, -32601, "method not found", Value::Null),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ulids_are_26_crockford_characters_and_differ() {
        let a = ulid();
        let b = ulid();
        assert_eq!(a.len(), 26);
        assert!(
            a.chars()
                .all(|c| "0123456789ABCDEFGHJKMNPQRSTVWXYZ".contains(c))
        );
        assert_ne!(a, b);
    }

    #[test]
    fn a_credential_member_is_found_at_any_depth() {
        assert!(carries_credential(
            &json!({ "args": { "x": [{ "PIN": "1" }] } })
        ));
        assert!(!carries_credential(&json!({ "args": { "pinned": true } })));
    }

    #[test]
    fn a_name_equal_to_the_host_or_you_is_refused() {
        assert!(valid_name("claude-code"));
        assert!(!valid_name("Sounding"));
        assert!(!valid_name("You"));
        assert!(!valid_name(""));
    }

    fn entry(instance: &str, name: &str, started_at: u64) -> Entry {
        Entry {
            instance: instance.into(),
            name: name.into(),
            pipe: format!(r"\\.\pipe\lumi-{instance}"),
            started_at,
        }
    }

    fn peer(agent: &str) -> Peer {
        Peer {
            agent: agent.into(),
            token_sha256: format!("h-{agent}"),
            created_at: 1,
            last_seen: 1,
        }
    }

    #[test]
    fn the_registry_lists_the_others_newest_first_and_skips_its_own_and_broken_entries() {
        let dir = std::env::temp_dir().join(format!("sounding-links-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let write = |file: &str, body: Value| {
            std::fs::write(dir.join(file), body.to_string()).expect("write")
        };
        write(
            "me.json",
            json!({ "instance": "ME", "name": "sounding", "pipe": r"\\.\pipe\lumi-ME", "started_at": 9 }),
        );
        write(
            "a.json",
            json!({ "instance": "A", "name": "casement", "pipe": r"\\.\pipe\lumi-A", "started_at": 5 }),
        );
        write(
            "b.json",
            json!({ "instance": "B", "name": "motus", "pipe": r"\\.\pipe\lumi-B", "started_at": 7 }),
        );
        write(
            "c.json",
            json!({ "instance": "C", "name": "x", "pipe": "C:/not-a-pipe", "started_at": 8 }),
        );
        write(
            "d.json",
            json!({ "instance": "D", "pipe": r"\\.\pipe\lumi-D" }),
        );
        std::fs::write(dir.join("e.json"), "{ half").expect("write");
        std::fs::write(dir.join("f.txt"), "{}").expect("write");
        let got: Vec<String> = entries(&dir, "ME")
            .into_iter()
            .map(|e| e.instance)
            .collect();
        assert_eq!(got, ["B", "A"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn started_at_is_read_as_seconds_or_rfc3339_text() {
        assert_eq!(
            started_seconds(&json!(1_796_375_442_u64)),
            Some(1_796_375_442)
        );
        assert_eq!(started_seconds(&json!("1970-01-01T00:00:00Z")), Some(0));
        assert_eq!(
            started_seconds(&json!("2026-12-04T12:36:16Z")),
            Some(1_796_387_776)
        );
        assert_eq!(
            started_seconds(&json!("2026-11-26T19:28:35.111661200+00:00")),
            Some(1_795_721_315)
        );
        assert_eq!(
            started_seconds(&json!("2026-12-04T09:36:16-03:00")),
            Some(1_796_387_776)
        );
        assert_eq!(
            started_seconds(&json!("2000-02-29T00:00:00Z")),
            Some(951_782_400)
        );
        for bad in [
            "",
            "-",
            "Z",
            "2026-12-04",
            "2026-12-04T12:36:16",
            "2026-13-04T12:36:16Z",
            "2026-12-04T24:00:00Z",
            "2026-12-04T12:36:16.Z",
            "2026-12-04T12:36:16+0000",
            "1969-12-31T23:59:59Z",
            "２026-12-04T12:36:16Z",
        ] {
            assert_eq!(started_seconds(&json!(bad)), None, "{bad}");
        }
        assert_eq!(started_seconds(&json!(-1)), None);
        assert_eq!(started_seconds(&Value::Null), None);
    }

    #[test]
    fn links_merge_entries_pairings_and_waiting_by_name() {
        let probed = [
            (entry("C2", "Casement", 9), false), // a newer entry left by a crash
            (entry("C1", "casement", 5), true),
            (entry("M1", "motus", 4), false),
        ];
        let rows = merge_links(
            &probed,
            &[peer("casement"), peer("claude-code")],
            &["motus".into(), "hubx".into()],
        );
        let link =
            |name: &str, instance: Option<&str>, active: bool, paired: bool, waiting: bool| Link {
                name: name.into(),
                instance: instance.map(Into::into),
                active,
                paired,
                waiting,
            };
        assert_eq!(
            rows,
            [
                link("Casement", Some("C1"), true, true, false),
                link("claude-code", None, false, true, false),
                link("hubx", None, false, false, true),
                link("motus", Some("M1"), false, false, true),
            ]
        );
        assert!(merge_links(&[], &[], &[]).is_empty());
    }
}
