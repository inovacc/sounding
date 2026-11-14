//! Scope grants for paired agents (Lumi spec `14` sections 4.3 and 4.8; L20, L21): an agent holds no grant at pairing
//! and reaches a tool only under a grant the person gave it for that tool's scope, `read.<tool>` (every Sounding tool
//! reads). A call with no covering grant is answered `peer.scope_missing` naming the scope; the agent's bridge then asks
//! `lumi.scope.request`, the Lumi panel shows the person a card, and the answer waits up to the scope decision timeout.
//!
//! The person approves only this once or for 1, 7 or 30 days, both with the PIN (R-14.52; Sounding declares no
//! `read_once` press), optionally only for the repository of the call that asked; or refuses with one press, after
//! which the same scope from that agent is answered `peer.scope_refused` for the refusal hold. Revoking a grant is one
//! press; forgetting the agent drops its grants; locking refuses every request still waiting. Each decision is a
//! security event (R-14.66). Grants live in [`SCOPES_FILE`] beside the index.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::json;
use tauri::AppHandle;
use tokio::sync::oneshot;

use crate::agents::step;
use crate::pin::Surface;

/// The grants, beside the index.
pub(crate) const SCOPES_FILE: &str = "agent-scopes.json";
/// How long a request waits for the person (section 9, the scope decision timeout).
const DECISION_TIMEOUT: Duration = Duration::from_secs(120);
/// How long a refused scope is refused again without asking (section 9, the refusal hold).
const REFUSAL_HOLD: Duration = Duration::from_secs(60);
/// A `once` grant unused this long expires (section 9).
const ONCE_LIFETIME: u64 = 600;
/// The lengths the person can choose for a persistent grant, at most 30 days (R-14.62).
const DAYS: [u64; 3] = [1, 7, 30];

/// One grant: one scope, for one agent, maybe only for one repository.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Grant {
    pub(crate) id: i64,
    pub(crate) agent: String,
    pub(crate) token_sha256: String,
    pub(crate) scope: String,
    pub(crate) tool: String,
    /// The repository it is limited to (index id and name); `None` covers every repository.
    pub(crate) repository: Option<(i64, String)>,
    /// For exactly one call.
    pub(crate) once: bool,
    /// Seconds since the Unix epoch.
    pub(crate) granted_at: u64,
    pub(crate) expires_at: u64,
}

/// How a request ended, for the agent.
pub(crate) enum Answer {
    Granted {
        once: bool,
        expires_at: u64,
    },
    /// Refused by the person, by the timeout, or within the refusal hold.
    Refused,
    /// Lumi was locked before the person decided (`peer.refused` on the wire, section 4.3's grant table).
    Locked,
}

/// A request waiting for the person.
struct Waiting {
    request: String,
    session: String,
    agent: String,
    token_sha256: String,
    scope: String,
    tool: String,
    repository: Option<(i64, String)>,
    answer: oneshot::Sender<Answer>,
}

static GRANTS: Mutex<Option<(PathBuf, Vec<Grant>)>> = Mutex::new(None);
static WAITING: Mutex<Vec<Waiting>> = Mutex::new(Vec::new());
/// Scopes refused per agent, and when.
static HOLDS: Mutex<Vec<(String, String, Instant)>> = Mutex::new(Vec::new());
/// The repository of the last call a session made without a grant, per scope: what a card may limit the grant to.
static MISSING: Mutex<Vec<Missing>> = Mutex::new(Vec::new());
/// `(session, scope, (repository id, root))` of a call made without a grant.
type Missing = (String, String, Option<(i64, String)>);

fn lock<T>(m: &'static Mutex<T>) -> MutexGuard<'static, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Opens the grants at start.
pub(crate) fn start(index_dir: &Path) {
    let path = index_dir.join(SCOPES_FILE);
    let list = std::fs::read(&path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    *lock(&GRANTS) = Some((path, list));
}

fn save(g: &mut Option<(PathBuf, Vec<Grant>)>) -> bool {
    let now = now_secs();
    let Some((path, list)) = g.as_mut() else {
        return false;
    };
    list.retain(|g| g.expires_at > now);
    serde_json::to_vec(list).is_ok_and(|b| std::fs::write(path, b).is_ok())
}

/// The scope a tool is under.
pub(crate) fn scope_of(tool: &str) -> String {
    format!("read.{tool}")
}

/// The tool a scope covers, when it is one of the catalogue's.
pub(crate) fn tool_of(scope: &str) -> Option<String> {
    scope
        .strip_prefix("read.")
        .filter(|t| crate::tools::catalogued(t))
        .map(str::to_owned)
}

/// Whether a grant covers the agent's call of `tool` on `repository` (section 4.4 step 2). A `once` grant is spent here,
/// whatever the call's outcome.
pub(crate) fn authorize(token_sha256: &str, tool: &str, repository: Option<i64>) -> bool {
    let now = now_secs();
    let scope = scope_of(tool);
    let mut g = lock(&GRANTS);
    let Some((_, list)) = g.as_mut() else {
        return false;
    };
    let found = list.iter().position(|g| {
        g.token_sha256 == token_sha256
            && g.scope == scope
            && g.expires_at > now
            && g.repository
                .as_ref()
                .is_none_or(|(id, _)| Some(*id) == repository)
    });
    let Some(i) = found else {
        return false;
    };
    if list[i].once {
        list.remove(i);
        save(&mut g);
    }
    true
}

/// Remembers the repository of a call refused `peer.scope_missing`, for the card the request will show.
pub(crate) fn note_missing(session: &str, scope: &str, repository: Option<(i64, String)>) {
    let mut m = lock(&MISSING);
    m.retain(|(s, sc, _)| !(s == session && sc == scope));
    m.push((session.to_owned(), scope.to_owned(), repository));
}

fn held(token_sha256: &str, scope: &str) -> bool {
    let mut h = lock(&HOLDS);
    h.retain(|(_, _, at)| at.elapsed() < REFUSAL_HOLD);
    h.iter().any(|(t, s, _)| t == token_sha256 && s == scope)
}

/// The agent's request for `scope` (section 4.3 steps 2–4): the card in the Lumi panel, and the person's answer, or a
/// refusal at the timeout. Within the refusal hold it is refused with no card.
pub(crate) async fn request(
    app: &AppHandle,
    session: &str,
    agent: &str,
    token_sha256: &str,
    scope: &str,
    tool: &str,
    reason: &str,
) -> Answer {
    if held(token_sha256, scope) {
        return Answer::Refused;
    }
    let repository = {
        let mut m = lock(&MISSING);
        let at = m.iter().position(|(s, sc, _)| s == session && sc == scope);
        at.and_then(|i| m.remove(i).2)
    };
    let request = crate::agents::ulid();
    let (tx, rx) = oneshot::channel();
    {
        let mut w = lock(&WAITING);
        w.retain(|w| !(w.token_sha256 == token_sha256 && w.scope == scope));
        w.push(Waiting {
            request: request.clone(),
            session: session.to_owned(),
            agent: agent.to_owned(),
            token_sha256: token_sha256.to_owned(),
            scope: scope.to_owned(),
            tool: tool.to_owned(),
            repository: repository.clone(),
            answer: tx,
        });
    }
    crate::agents::bring_forward(app);
    step(
        app,
        session,
        agent,
        "scope_request",
        json!({
            "request": request, "scope": scope, "tool": tool, "label": crate::tools::label(tool),
            "repository": repository.as_ref().map(|(_, n)| n), "reason": reason,
            "seconds": DECISION_TIMEOUT.as_secs(),
        }),
    );
    if let Ok(Ok(answer)) = tokio::time::timeout(DECISION_TIMEOUT, rx).await {
        return answer;
    }
    if take(&request).is_some() {
        step(
            app,
            session,
            agent,
            "scope_answered",
            json!({ "request": request, "scope": scope, "answer": "timeout" }),
        );
    }
    Answer::Refused
}

fn take(request: &str) -> Option<Waiting> {
    let mut w = lock(&WAITING);
    let at = w.iter().position(|w| w.request == request)?;
    Some(w.remove(at))
}

/// The person's decision on a waiting request: `once` or `days` with the PIN, or `refuse` with one press.
pub(crate) async fn decide(
    app: &AppHandle,
    request: &str,
    choice: &str,
    days: u64,
    only_repository: bool,
    pin: String,
) -> Result<(), String> {
    if !lock(&WAITING).iter().any(|w| w.request == request) {
        return Err("Esa petición ya no espera respuesta.".to_owned());
    }
    let once = match choice {
        "refuse" => {
            let w = take(request).ok_or("Esa petición ya no espera respuesta.")?;
            crate::pin::pressed(Surface::ScopeApproval, true, None);
            lock(&HOLDS).push((w.token_sha256.clone(), w.scope.clone(), Instant::now()));
            step(
                app,
                &w.session,
                &w.agent,
                "scope_answered",
                json!({ "request": request, "scope": w.scope, "answer": "refused" }),
            );
            let _ = w.answer.send(Answer::Refused);
            return Ok(());
        }
        "once" => true,
        "days" if DAYS.contains(&days) => false,
        _ => return Err("Un permiso dura 1, 7 o 30 días, o solo esta vez.".to_owned()),
    };
    crate::pin::confirm(Surface::ScopeApproval, pin).await?;
    let w = take(request).ok_or("Esa petición ya no espera respuesta.")?;
    let now = now_secs();
    let expires_at = now + if once { ONCE_LIFETIME } else { days * 86_400 };
    let id = i64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_micros()),
    )
    .unwrap_or(i64::MAX);
    let saved = {
        let mut g = lock(&GRANTS);
        if let Some((_, list)) = g.as_mut() {
            list.push(Grant {
                id,
                agent: w.agent.clone(),
                token_sha256: w.token_sha256.clone(),
                scope: w.scope.clone(),
                tool: w.tool.clone(),
                repository: if only_repository {
                    w.repository.clone()
                } else {
                    None
                },
                once,
                granted_at: now,
                expires_at,
            });
        }
        save(&mut g)
    };
    if !saved {
        eprintln!("lumi scopes: the grants could not be written");
    }
    step(
        app,
        &w.session,
        &w.agent,
        "scope_answered",
        json!({
            "request": request, "scope": w.scope, "answer": if once { "once" } else { "active" },
            "until": expires_at,
            "repository": if only_repository { w.repository.as_ref().map(|(_, n)| n.clone()) } else { None },
        }),
    );
    let _ = w.answer.send(Answer::Granted { once, expires_at });
    Ok(())
}

/// Locking refuses every request still waiting (section 4.3's grant table: `requested` → `refused`).
pub(crate) fn refuse_waiting(app: &AppHandle) {
    let waiting: Vec<Waiting> = lock(&WAITING).drain(..).collect();
    for w in waiting {
        step(
            app,
            &w.session,
            &w.agent,
            "scope_answered",
            json!({ "request": w.request, "scope": w.scope, "answer": "locked" }),
        );
        let _ = w.answer.send(Answer::Locked);
    }
}

/// The grants in force, newest first.
pub(crate) fn grants() -> Vec<Grant> {
    let now = now_secs();
    let mut list: Vec<Grant> = lock(&GRANTS)
        .as_ref()
        .map(|(_, g)| g.iter().filter(|g| g.expires_at > now).cloned().collect())
        .unwrap_or_default();
    list.sort_by_key(|g| std::cmp::Reverse(g.granted_at));
    list
}

/// The person revokes a grant: one press, in any gate state (R-19.143).
pub(crate) fn revoke(id: i64) -> bool {
    let mut g = lock(&GRANTS);
    let Some((_, list)) = g.as_mut() else {
        return false;
    };
    let before = list.len();
    list.retain(|g| g.id != id);
    let gone = list.len() < before;
    if gone {
        save(&mut g);
        drop(g);
        crate::pin::pressed(Surface::GrantRevoke, false, Some(id));
    }
    gone
}

/// A forgotten agent's grants go with it, and its waiting requests are refused.
pub(crate) fn forget(token_sha256: &str) {
    let mut g = lock(&GRANTS);
    if let Some((_, list)) = g.as_mut() {
        list.retain(|g| g.token_sha256 != token_sha256);
    }
    save(&mut g);
    drop(g);
    let mut w = lock(&WAITING);
    let (gone, kept): (Vec<Waiting>, Vec<Waiting>) =
        w.drain(..).partition(|w| w.token_sha256 == token_sha256);
    *w = kept;
    drop(w);
    for w in gone {
        let _ = w.answer.send(Answer::Refused);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grant(scope: &str, repository: Option<i64>, once: bool) -> Grant {
        Grant {
            id: 1,
            agent: "claude-code".to_owned(),
            token_sha256: "t".to_owned(),
            scope: scope.to_owned(),
            tool: scope.trim_start_matches("read.").to_owned(),
            repository: repository.map(|id| (id, "r".to_owned())),
            once,
            granted_at: now_secs(),
            expires_at: now_secs() + 60,
        }
    }

    #[test]
    fn a_grant_covers_its_tool_its_repository_and_a_once_grant_one_call() {
        let dir = std::env::temp_dir().join(format!("sounding-scopes-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("scratch folder");
        start(&dir);
        assert!(!authorize("t", "repository_history", Some(3)));
        if let Some((_, list)) = lock(&GRANTS).as_mut() {
            list.push(grant("read.repository_history", Some(3), false));
            list.push(grant("read.search", None, true));
        }
        assert!(authorize("t", "repository_history", Some(3)));
        assert!(!authorize("t", "repository_history", Some(4)));
        assert!(!authorize("other", "repository_history", Some(3)));
        assert!(!authorize("t", "repository_changes", Some(3)));
        assert!(authorize("t", "search", None));
        assert!(!authorize("t", "search", None));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_scope_names_one_catalogued_tool() {
        assert_eq!(tool_of("read.search").as_deref(), Some("search"));
        assert_eq!(tool_of("read.nothing"), None);
        assert_eq!(tool_of("write.search"), None);
        assert_eq!(scope_of("search"), "read.search");
    }
}
