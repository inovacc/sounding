//! Lumi's gate on Sounding (Lumi spec `19` sections 3.1, 4.1, 4.2, 5.5): the gate state, the PIN's enrollment, lock and
//! unlock, through the shared `gate` crate. The PIN is typed only in Sounding's own window (R-19.40, R-19.110); its
//! Argon2id verifier lives in the Windows Credential Manager under the service `sounding`, the state file beside the
//! index, and every security event in the index, where the window reads them (R-19.53).
//!
//! As built (distances recorded in `docs/lumi/conformance/`): no rotation, removal or recovery surface yet, and nothing
//! in Sounding asks the PIN yet; Sounding has no protected mutation (its tools only read).

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use gate::{EventSink, Gate, KeyringStore, Pin, Refusal, SecurityEvent, State};
use serde::Serialize;

/// The credential service of the verifier, the one Sounding's platform key uses; its entry is `lumi-gate-<instance>`,
/// one per installation (R-19.45), so a second data folder never reads another's verifier.
const SERVICE: &str = "sounding";

/// Security events go to the index, one row each, as the event's JSON.
struct IndexEvents(PathBuf);

impl EventSink for IndexEvents {
    fn record(&self, event: &SecurityEvent) {
        let written = serde_json::to_string(event).ok().is_some_and(|json| {
            index::Index::open(&self.0)
                .is_ok_and(|i| i.add_security_event(&event.at, &json).is_ok())
        });
        if !written {
            eprintln!("lumi gate: a security event could not be written");
        }
    }
}

static GATE: OnceLock<Gate<KeyringStore, IndexEvents>> = OnceLock::new();
static INDEX: OnceLock<PathBuf> = OnceLock::new();

/// Opens the gate at start, from the state file in `dir` and the verifier in the credential store (R-19.29).
pub(crate) fn init(dir: &Path, index_path: &Path) {
    let store = KeyringStore {
        service: SERVICE.to_owned(),
        entry: format!("lumi-gate-{}", crate::agents::instance_id(dir)),
    };
    let _ = INDEX.set(index_path.to_owned());
    let _ = GATE.set(Gate::open(dir, store, IndexEvents(index_path.to_owned())));
}

/// Runs `f`, which verifies or hashes the PIN (Argon2id, 64 MiB), off the window's thread.
async fn off_thread(
    f: impl FnOnce() -> Result<GateStatus, String> + Send + 'static,
) -> Result<GateStatus, String> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| e.to_string())?
}

fn gate() -> Result<&'static Gate<KeyringStore, IndexEvents>, String> {
    GATE.get().ok_or_else(|| "gate not started".to_owned())
}

/// What the window shows: the state, its text, the delay left and when the PIN was set.
#[derive(Debug, Serialize)]
pub(crate) struct GateStatus {
    state: State,
    text: &'static str,
    retry_after_s: i64,
    enrolled_at: Option<i64>,
}

/// The gate state as the person reads it (R-19.11).
fn text(state: State) -> &'static str {
    match state {
        State::Uninitialized => "Sin PIN: Lumi aún no se ha configurado en este equipo",
        State::InitializationPending => {
            "Sin PIN: los cambios no están disponibles hasta que se defina uno"
        }
        State::PinEnrollment => "Definiendo el PIN",
        State::Active => "PIN activo: Sounding está desbloqueado",
        State::Locked => "Bloqueado: desbloquea con tu PIN",
        State::RecoveryRequired => "El PIN no se puede verificar: hace falta recuperarlo",
        State::RecoveryInProgress => "Recuperación del PIN en curso",
    }
}

fn status() -> Result<GateStatus, String> {
    let g = gate()?;
    let state = g.state();
    Ok(GateStatus {
        state,
        text: text(state),
        retry_after_s: g.retry_after_s(),
        enrolled_at: g.enrolled_at(),
    })
}

/// A refusal as the window reads it: the spec's code where it names one, with what the window needs.
fn refused(r: &Refusal) -> String {
    match r {
        Refusal::Wrong { counter } => format!("gate.wrong:{counter}"),
        Refusal::Throttled { retry_after_s } => format!("gate.throttled:{retry_after_s}"),
        Refusal::Format => "gate.format".to_owned(),
        other => other
            .code()
            .map_or_else(|| other.to_string(), str::to_owned),
    }
}

#[tauri::command]
pub(crate) fn gate_status() -> Result<GateStatus, String> {
    status()
}

/// Starts setup (G1, when it never ran) and opens the PIN's enrollment (G2).
#[tauri::command]
pub(crate) fn gate_open_enrollment() -> Result<GateStatus, String> {
    let g = gate()?;
    if g.state() == State::Uninitialized {
        g.start_setup().map_err(|r| refused(&r))?;
    }
    g.open_enrollment().map_err(|r| refused(&r))?;
    status()
}

/// The person leaves the enrollment without a PIN (G4).
#[tauri::command]
pub(crate) fn gate_abandon_enrollment() -> Result<GateStatus, String> {
    gate()?.abandon_enrollment().map_err(|r| refused(&r))?;
    status()
}

/// Enrolls the PIN typed in the window (G3); a value that is not 6 to 12 digits is refused (G4).
#[tauri::command]
pub(crate) async fn gate_enroll(pin: String) -> Result<GateStatus, String> {
    off_thread(move || {
        gate()?.enroll(&Pin::new(pin)).map_err(|r| refused(&r))?;
        status()
    })
    .await
}

/// The person locks (G5).
#[tauri::command]
pub(crate) fn gate_lock() -> Result<GateStatus, String> {
    gate()?.lock_now().map_err(|r| refused(&r))?;
    status()
}

/// The person unlocks with the PIN typed in the window (G6).
#[tauri::command]
pub(crate) async fn gate_unlock(pin: String) -> Result<GateStatus, String> {
    off_thread(move || {
        gate()?.unlock(&Pin::new(pin)).map_err(|r| refused(&r))?;
        status()
    })
    .await
}

/// The latest `limit` security events (at most 200), newest first, as their JSON.
#[tauri::command]
pub(crate) fn gate_events(limit: i64) -> Result<Vec<serde_json::Value>, String> {
    let path = INDEX.get().ok_or_else(|| "gate not started".to_owned())?;
    let rows = index::Index::open(path)
        .and_then(|i| i.security_events(limit.clamp(1, 200)))
        .map_err(|e| e.to_string())?;
    Ok(rows
        .iter()
        .filter_map(|json| serde_json::from_str(json).ok())
        .collect())
}
