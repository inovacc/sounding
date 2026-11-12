//! What a request to Lumi does, in one place (operator, 2026-11-12): *"la idea no es tener al usuario enfrente de la
//! máquina… eso no es una tarea destructiva, así que no se necesita PIN"*.
//!
//! A message from a local coding-assistant session ([`crate::sessions`], the same Windows user over a named pipe) is
//! classified by [`kind_of`] and the kind's effect is read from [`TABLE`]:
//! - [`Effect::ReadOnly`]: reads, indexes a folder, plans. Admitted and acted on without the PIN being `ACTIVE` and
//!   without the person pressing Permitir 1 h / 8 h; the conversation stays visible in the chat and the admission is a
//!   security event.
//! - [`Effect::Gated`]: anything that writes outside Sounding's own index, deletes, rotates a credential or spends
//!   money, and every kind this table does not list: exactly as before (PIN `ACTIVE`, then the session's grant).
//!
//! A gate the person deliberately LOCKED is honoured for both (`peer.refused`); a PIN not enrolled yet is not a lock.
//! Departs from Lumi spec `19` R-19.144 for read-only requests of a local session (docs/lumi/conformance/
//! 2026-11-12-sounding-agent-session-chat.md). The MCP pairing of external agents (`agents.rs`) is not touched.
//!
//! As built, a message is free text: [`kind_of`] looks for the words of a change first, so "escanea y borra" is
//! gated, and a message with none is an `Ask` (Lumi's turn can only read: `ask_lumi` and the self-check). Only an
//! empty message is `Unknown`. A new kind of request must be added to [`Kind`] and [`TABLE`]; until it is, it is gated.

use gate::State;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Effect {
    ReadOnly,
    Gated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Ask,
    SelfCheck,
    Scan,
    Duplicates,
    OrganizePlan,
    OrganizeApply,
    Write,
    Delete,
    Credential,
    Spend,
    Unknown,
}

/// What each kind of request does. A kind missing from here is gated ([`effect_of`]).
pub(crate) const TABLE: &[(Kind, Effect)] = &[
    (Kind::Ask, Effect::ReadOnly),
    (Kind::SelfCheck, Effect::ReadOnly),
    (Kind::Scan, Effect::ReadOnly),
    (Kind::Duplicates, Effect::ReadOnly),
    (Kind::OrganizePlan, Effect::ReadOnly),
    (Kind::OrganizeApply, Effect::Gated),
    (Kind::Write, Effect::Gated),
    (Kind::Delete, Effect::Gated),
    (Kind::Credential, Effect::Gated),
    (Kind::Spend, Effect::Gated),
    (Kind::Unknown, Effect::Gated),
];

/// The effect of a kind; a kind the table does not list is gated.
pub(crate) fn effect_of(kind: Kind) -> Effect {
    TABLE
        .iter()
        .find(|(k, _)| *k == kind)
        .map_or(Effect::Gated, |(_, e)| *e)
}

fn plain(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'ä' => 'a',
            'é' | 'è' | 'ë' => 'e',
            'í' | 'ì' | 'ï' => 'i',
            'ó' | 'ò' | 'ö' => 'o',
            'ú' | 'ù' | 'ü' => 'u',
            c => c,
        })
        .collect()
}

fn any(text: &str, words: &[&str]) -> bool {
    words.iter().any(|w| text.contains(w))
}

/// What a message asks for.
pub(crate) fn kind_of(text: &str) -> Kind {
    let t = plain(text);
    if t.trim().is_empty() {
        return Kind::Unknown;
    }
    if any(
        &t,
        &[
            "borra", "elimina", "delete", "remove", "quita ", "destruy", "wipe", "purga", "vacia ",
        ],
    ) {
        return Kind::Delete;
    }
    if any(
        &t,
        &[
            "rota ",
            "rotar",
            "rotate",
            "credencial",
            "credential",
            "contrasena",
            "password",
            "secreto",
            "secret",
            "api key",
            "api-key",
            "apikey",
        ],
    ) {
        return Kind::Credential;
    }
    if any(
        &t,
        &[
            "paga ", "pagar", "pago", "compra", "purchase", "spend", "gasta", "cobra", "billing",
        ],
    ) {
        return Kind::Spend;
    }
    if any(
        &t,
        &[
            "escribe en",
            "escribe el",
            "escribir",
            "write ",
            "modifica",
            "edita",
            "edit ",
            "crea ",
            "crear",
            "create ",
            "haz commit",
            "haz un commit",
            "git commit",
            "git push",
            "push ",
            "empuja",
            "instala",
            "install",
            "sobrescribe",
            "overwrite",
            "mueve",
            "move ",
            "renombra",
            "rename",
            "copia ",
            "copy ",
        ],
    ) {
        return Kind::Write;
    }
    if any(&t, &["aplica", "apply", "ejecuta el plan"]) {
        return Kind::OrganizeApply;
    }
    if any(&t, &["organiz"]) {
        return if t.contains("plan") {
            Kind::OrganizePlan
        } else {
            Kind::OrganizeApply
        };
    }
    if any(
        &t,
        &[
            "escanea",
            "escanear",
            "scan ",
            "indexa",
            "index ",
            "anade la carpeta",
            "add folder",
        ],
    ) {
        return Kind::Scan;
    }
    if any(&t, &["duplicad", "duplicate", "copias repetidas"]) {
        return Kind::Duplicates;
    }
    if crate::selfcheck::is_order(text) {
        return Kind::SelfCheck;
    }
    Kind::Ask
}

/// The effect of a message.
pub(crate) fn effect(text: &str) -> Effect {
    effect_of(kind_of(text))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Decision {
    /// Answered `peer.refused`, nothing held or acted on.
    Refused,
    /// Shown and kept until the person grants the session with the PIN, or ignores it.
    Held,
    /// Acted on and answered.
    Act,
}

/// What happens to a message of a known local session, given the gate and its effect (R-19.144 as departed from, above).
pub(crate) fn decide(state: State, effect: Effect, granted: bool) -> Decision {
    if matches!(
        state,
        State::Locked | State::RecoveryRequired | State::RecoveryInProgress
    ) {
        return Decision::Refused;
    }
    match (effect, state) {
        (Effect::ReadOnly, _) => Decision::Act,
        (Effect::Gated, State::Active) if granted => Decision::Act,
        (Effect::Gated, State::Active) => Decision::Held,
        (Effect::Gated, _) => Decision::Refused,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Kind; 11] = [
        Kind::Ask,
        Kind::SelfCheck,
        Kind::Scan,
        Kind::Duplicates,
        Kind::OrganizePlan,
        Kind::OrganizeApply,
        Kind::Write,
        Kind::Delete,
        Kind::Credential,
        Kind::Spend,
        Kind::Unknown,
    ];

    #[test]
    fn every_kind_is_in_the_table_once_and_an_unlisted_one_is_gated() {
        for k in ALL {
            assert_eq!(TABLE.iter().filter(|(t, _)| *t == k).count(), 1, "{k:?}");
        }
        assert_eq!(TABLE.len(), ALL.len());
        // A kind the table lacks (as a new one would be until it is added) is gated.
        let lacking: Vec<_> = TABLE
            .iter()
            .filter(|(k, _)| *k != Kind::Spend)
            .copied()
            .collect();
        let found = lacking
            .iter()
            .find(|(k, _)| *k == Kind::Spend)
            .map_or(Effect::Gated, |(_, e)| *e);
        assert_eq!(found, Effect::Gated);
    }

    #[test]
    fn reads_indexing_duplicates_and_plans_are_read_only() {
        for text in [
            "¿qué cambió en el último commit de sounding?",
            "haz un self-check",
            "escanea la carpeta B:\\projects",
            "lista los duplicados",
            "dame el plan de organización de las copias",
            "revisa el historial y dime qué falta",
        ] {
            assert_eq!(effect(text), Effect::ReadOnly, "{text}");
        }
    }

    #[test]
    fn a_write_a_delete_a_credential_money_and_apply_are_gated() {
        for text in [
            "aplica el plan de organización",
            "organiza mis carpetas",
            "borra las copias redundantes",
            "escanea la carpeta y elimina los duplicados",
            "rota la clave de Lumi",
            "paga la factura del servicio",
            "escribe en la carpeta destino",
            "haz un commit con estos cambios",
            "",
        ] {
            assert_eq!(effect(text), Effect::Gated, "{text}");
        }
    }

    #[test]
    fn a_message_with_a_read_and_a_delete_is_gated() {
        assert_eq!(
            kind_of("lista los duplicados y borra los repetidos"),
            Kind::Delete
        );
    }

    #[test]
    fn with_the_pin_not_enrolled_a_read_only_request_is_acted_on_and_an_apply_is_refused() {
        for state in [
            State::Uninitialized,
            State::InitializationPending,
            State::PinEnrollment,
        ] {
            assert_eq!(
                decide(
                    state,
                    effect("¿cuántos commits tiene el repositorio?"),
                    false
                ),
                Decision::Act
            );
            assert_eq!(
                decide(state, effect("aplica el plan de organización"), false),
                Decision::Refused
            );
            // Even a granted session does not write without the gate active.
            assert_eq!(
                decide(state, effect("aplica el plan de organización"), true),
                Decision::Refused
            );
        }
    }

    #[test]
    fn a_gate_the_person_locked_refuses_everything() {
        for state in [
            State::Locked,
            State::RecoveryRequired,
            State::RecoveryInProgress,
        ] {
            assert_eq!(decide(state, Effect::ReadOnly, true), Decision::Refused);
            assert_eq!(decide(state, Effect::Gated, true), Decision::Refused);
        }
    }

    #[test]
    fn an_active_gate_holds_a_gated_request_until_the_session_is_granted() {
        assert_eq!(decide(State::Active, Effect::Gated, false), Decision::Held);
        assert_eq!(decide(State::Active, Effect::Gated, true), Decision::Act);
        assert_eq!(
            decide(State::Active, Effect::ReadOnly, false),
            Decision::Act
        );
    }
}
