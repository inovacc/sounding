//! What Lumi DOES for a local session, in one place (operator, 2026-11-12): *"la idea no es tener al usuario enfrente
//! de la máquina… eso no es una tarea destructiva, así que no se necesita PIN"*, and *non-destructive work never waits
//! on the person: no PIN, no click; destructive acts stay gated*.
//!
//! The gate is on the tools Lumi's turn runs, not on the words of the message (a word classifier cannot tell "no
//! borres nada" from "borra", nor "cada copia y" from "copia "):
//! - A message of a local coding-assistant session ([`crate::sessions`], the same Windows user over a named pipe) is
//!   always admitted for a turn ([`admitted`]), with one security event, unless the person locked the gate or it is in
//!   recovery. Admission acts on nothing.
//! - Each tool the turn calls has an effect in [`TOOLS`]. [`Effect::ReadOnly`] runs. [`Effect::Gated`] (writes outside
//!   Sounding's own index, deletes, rotates a credential, spends money, sends source signatures off the machine) runs
//!   only with the gate `ACTIVE` and a grant for the session ([`guarded`]); otherwise the tool returns a refusal result
//!   to the model, which tells the session in words, and a held card appears for the person
//!   ([`crate::sessions`]). A tool [`TOOLS`] does not list is gated.
//!
//! Scanning or adding a folder to the index writes only Sounding's own index, so it is read-only here (`add_folder`,
//! `duplicates_report`, `repository_states`). Departs from Lumi spec `19` R-19.144 for local sessions
//! (docs/lumi/conformance/2026-11-12-sounding-agent-session-chat.md). The MCP pairing of external agents (`agents.rs`)
//! is not touched: its tool calls run as [`Caller::Person`] here.

use std::collections::HashSet;
use std::sync::{Mutex, PoisonError};

use gate::State;
use serde_json::{Value, json};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Effect {
    ReadOnly,
    Gated,
}

/// What each tool of Lumi's turn does. A tool missing from here is gated ([`effect_of`]).
pub(crate) const TOOLS: &[(&str, Effect)] = &[
    ("list_repositories", Effect::ReadOnly),
    ("list_organization_repositories", Effect::ReadOnly),
    // Clones external public repositories into the configured destination; autonomous sessions need the gate.
    ("github_add_organization", Effect::Gated),
    // Moves the window's selection; the index is untouched.
    ("select_repository", Effect::ReadOnly),
    ("repository_code_search", Effect::ReadOnly),
    // Reads the local index of strings and, for the lines, the files it names.
    ("ask_code", Effect::ReadOnly),
    ("github_pull_requests", Effect::ReadOnly),
    ("github_issues", Effect::ReadOnly),
    ("github_issue_comments", Effect::ReadOnly),
    ("github_pull_request_comments", Effect::ReadOnly),
    ("knowledge_map", Effect::ReadOnly),
    // Sends only the query text and reads matches back.
    ("knowledge_search", Effect::ReadOnly),
    // Motus may only navigate, search, open, read and scroll; the records go to Sounding's own store.
    ("request_evidence", Effect::ReadOnly),
    ("check_coherence", Effect::ReadOnly),
    // Organizar slice 1. add_folder discovers and indexes the repositories under a folder with the code `sounding
    // scan` runs: it reads them without modifying them and writes only Sounding's own index.
    ("add_folder", Effect::ReadOnly),
    ("duplicates_report", Effect::ReadOnly),
    ("repository_states", Effect::ReadOnly),
    // Organizar slice 2: the plan reads the index and the destination and writes nothing.
    ("organize_plan", Effect::ReadOnly),
    // Phase 9: whether a source folder can be let go; computes the plan and reads the folder, deletes nothing.
    ("organize_release", Effect::ReadOnly),
    // Organizar slice 3: creates repositories and refs under the destination; it never overwrites an existing target
    // and never writes a source. Operator, 2026-11-12: "remapear una organización con repositorios no es una tarea
    // destructiva… el PIN no era necesario", so it runs like the read-only tools: no PIN, no grant.
    ("organize_apply", Effect::ReadOnly),
    // Reads the apply runs recorded in the index.
    ("organize_progress", Effect::ReadOnly),
    ("organize_set_home", Effect::ReadOnly),
    // Uploads paths and symbol signatures to api.inovacc.dev: it writes outside Sounding's own index.
    ("knowledge_index", Effect::Gated),
];

/// The effect of a tool; a tool the table does not list is gated.
pub(crate) fn effect_of(tool: &str) -> Effect {
    TOOLS
        .iter()
        .find(|(t, _)| *t == tool)
        .map_or(Effect::Gated, |(_, e)| *e)
}

/// Who asks for a tool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Caller {
    /// The person's window, the self-check and the MCP pairing (which has its own scopes): not gated here.
    Person,
    /// A local session, by the id its registry record proved.
    Session(String),
}

/// Whether a message of a known local session is let into a turn: always, unless the person locked the gate or it is
/// in recovery (the session then gets `peer.refused`).
pub(crate) fn admitted(state: State) -> bool {
    !matches!(
        state,
        State::Locked | State::RecoveryRequired | State::RecoveryInProgress
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Verdict {
    Run,
    /// Gate `ACTIVE`, session not granted: a held card is due for the person.
    NeedsGrant,
    /// The gate is not `ACTIVE`: no grant can exist yet.
    NeedsGate,
}

/// Whether `tool` runs for `caller`, given the gate and whether the session has a grant now.
pub(crate) fn verdict(tool: &str, caller: &Caller, state: State, granted: bool) -> Verdict {
    if *caller == Caller::Person || effect_of(tool) == Effect::ReadOnly {
        return Verdict::Run;
    }
    match (state, granted) {
        (State::Active, true) => Verdict::Run,
        (State::Active, false) => Verdict::NeedsGrant,
        _ => Verdict::NeedsGate,
    }
}

/// What the model reads when a gated tool did not run, so it tells the session in words.
fn refusal(tool: &str, v: Verdict) -> Value {
    let why = match v {
        Verdict::NeedsGate => {
            "el PIN de Lumi aún no está activo, así que la persona no puede darlo todavía"
        }
        _ => "la persona debe darle permiso a esta sesión en la ventana de Lumi",
    };
    json!({
        "error": format!(
            "necesita el permiso de la persona: la herramienta {tool} cambia algo fuera del índice de Sounding y no se ejecutó; {why}. Dile a la sesión que la petición queda pendiente de ese permiso."
        )
    })
}

static NEEDED: Mutex<Option<HashSet<String>>> = Mutex::new(None);

fn mark_needed(session: &str) {
    NEEDED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get_or_insert_default()
        .insert(session.to_owned());
}

/// Whether a gated tool was refused for `session` since the last call; clears the mark. The session's turn then
/// leaves a held card for the person.
pub(crate) fn take_needed(session: &str) -> bool {
    NEEDED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .as_mut()
        .is_some_and(|s| s.remove(session))
}

/// Runs `run` (the tool) when [`verdict`] says so; otherwise returns the refusal result and runs nothing.
pub(crate) fn guarded_with(
    tool: &str,
    caller: &Caller,
    state: State,
    granted: bool,
    run: impl FnOnce() -> Value,
) -> Value {
    match verdict(tool, caller, state, granted) {
        Verdict::Run => run(),
        v => {
            if v == Verdict::NeedsGrant
                && let Caller::Session(id) = caller
            {
                mark_needed(id);
            }
            refusal(tool, v)
        }
    }
}

/// [`guarded_with`] with the gate and the session's grant as they are now.
pub(crate) fn guarded(tool: &str, caller: &Caller, run: impl FnOnce() -> Value) -> Value {
    let granted = match caller {
        Caller::Session(id) => crate::sessions::is_granted(id),
        Caller::Person => false,
    };
    guarded_with(tool, caller, crate::pin::state(), granted, run)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    const THE_REPORTED_MESSAGE: &str = r#"Añade al índice la carpeta B:\projects\shared\laptop\projects y detecta sus repositorios. Dime qué proyectos tienen copias repetidas: la canónica, qué aporta cada copia y cuáles son redundantes. Propón cómo quedarían en D:\repos\<org>\<repo> (sin origin → sin-origen). No escribas nada."#;

    fn session() -> Caller {
        Caller::Session("s-1".to_owned())
    }

    #[test]
    fn the_reported_read_only_message_is_admitted_with_the_gate_uninitialized() {
        // Admission never reads the words: the message is not an input to it.
        let _ = THE_REPORTED_MESSAGE;
        assert!(admitted(State::Uninitialized));
        for state in [
            State::Uninitialized,
            State::InitializationPending,
            State::PinEnrollment,
            State::Active,
        ] {
            assert!(admitted(state), "{state:?}");
        }
    }

    #[test]
    fn a_locked_or_recovering_gate_refuses_the_message() {
        for state in [
            State::Locked,
            State::RecoveryRequired,
            State::RecoveryInProgress,
        ] {
            assert!(!admitted(state), "{state:?}");
        }
    }

    #[test]
    fn a_gated_tool_with_no_grant_returns_the_refusal_and_runs_nothing() {
        for state in [State::Uninitialized, State::PinEnrollment, State::Active] {
            let ran = Cell::new(false);
            let out = guarded_with("knowledge_index", &session(), state, false, || {
                ran.set(true);
                json!({ "ok": true })
            });
            assert!(!ran.get(), "{state:?}");
            let text = out["error"].as_str().unwrap_or_default();
            assert!(text.contains("necesita el permiso de la persona"), "{text}");
        }
    }

    #[test]
    fn a_gated_tool_runs_only_with_the_gate_active_and_a_grant() {
        let ran = Cell::new(false);
        let out = guarded_with("knowledge_index", &session(), State::Active, true, || {
            ran.set(true);
            json!({ "ok": true })
        });
        assert!(ran.get());
        assert_eq!(out["ok"], true);
        // A grant without an active gate does not run it.
        assert_eq!(
            verdict("knowledge_index", &session(), State::Uninitialized, true),
            Verdict::NeedsGate
        );
    }

    #[test]
    fn a_read_only_tool_runs_for_a_session_whatever_the_gate() {
        for (tool, effect) in TOOLS {
            if *effect != Effect::ReadOnly {
                continue;
            }
            for state in [State::Uninitialized, State::PinEnrollment, State::Active] {
                assert_eq!(
                    verdict(tool, &session(), state, false),
                    Verdict::Run,
                    "{tool}"
                );
            }
        }
    }

    #[test]
    fn the_organizar_tools_are_read_only_so_a_session_needs_no_pin_for_them() {
        for tool in [
            "add_folder",
            "duplicates_report",
            "repository_states",
            "organize_plan",
            "organize_release",
        ] {
            assert_eq!(effect_of(tool), Effect::ReadOnly, "{tool}");
            assert_eq!(
                verdict(tool, &session(), State::Uninitialized, false),
                Verdict::Run,
                "{tool}"
            );
        }
    }

    #[test]
    fn organize_apply_is_not_destructive_so_it_runs_without_pin_or_grant() {
        assert_eq!(effect_of("organize_apply"), Effect::ReadOnly);
        for state in [State::Uninitialized, State::PinEnrollment, State::Active] {
            let ran = Cell::new(false);
            guarded_with("organize_apply", &session(), state, false, || {
                ran.set(true);
                json!({})
            });
            assert!(ran.get(), "{state:?}");
            assert_eq!(
                verdict("organize_apply", &session(), state, false),
                Verdict::Run
            );
        }
    }

    #[test]
    fn an_unknown_tool_is_gated() {
        assert_eq!(effect_of("run_shell"), Effect::Gated);
        assert_eq!(
            verdict("run_shell", &session(), State::Active, false),
            Verdict::NeedsGrant
        );
    }

    #[test]
    fn the_person_and_the_window_are_not_gated_here() {
        assert_eq!(
            verdict(
                "knowledge_index",
                &Caller::Person,
                State::Uninitialized,
                false
            ),
            Verdict::Run
        );
    }

    #[test]
    fn an_active_gate_without_a_grant_marks_a_held_card_once() {
        let id = "s-needed";
        let caller = Caller::Session(id.to_owned());
        let _ = guarded_with("knowledge_index", &caller, State::Active, false, || {
            json!({})
        });
        assert!(take_needed(id));
        assert!(!take_needed(id));
        // Not Active: nothing to grant yet, no card.
        let _ = guarded_with(
            "knowledge_index",
            &caller,
            State::PinEnrollment,
            false,
            || json!({}),
        );
        assert!(!take_needed(id));
    }
}
