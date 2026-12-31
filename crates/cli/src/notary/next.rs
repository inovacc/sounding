//! "What is my next step?": the actions that are valid now, computed from the facts and the signals of the route. The
//! same facts give the same answer, and nothing here changes a wave: asking is not doing.

use std::fmt::Write as _;

use serde_json::{Value, json};

use super::facts::{Choice, Code, Facts, RunKind, Signal, Step, WaveNow, WaveState};

/// A choice not yet numbered; `insist` only orders inside its level.
struct Candidate {
    step: Step,
    level: u8,
    insist: bool,
    reason: String,
    instruction: String,
}

fn candidate(step: Step, level: u8, reason: &str, instruction: String) -> Candidate {
    Candidate {
        step,
        level,
        insist: false,
        reason: reason.to_owned(),
        instruction,
    }
}

/// Without the notary in the way of its calls nothing else said here would hold.
fn connect(f: &Facts) -> Candidate {
    let who = if f.name.is_empty() || f.name.contains(char::is_whitespace) {
        &f.session
    } else {
        &f.name
    };
    let (reason, instruction) = if f.governed {
        (
            "Sus llamadas no llegan al notario.",
            "Una persona tiene que escribir /reload-plugins en esta sesión.".to_owned(),
        )
    } else {
        (
            "El notario está apagado para esta sesión.",
            format!("Lo enciende el operador con: sounding notary on {who}"),
        )
    };
    candidate(Step::Connect, 0, reason, instruction)
}

fn hand_in_plan(f: &Facts) -> Candidate {
    let instruction = format!(
        "Escribe el plan y entrégalo con: sounding notary plan submit --session {} --file <plan.yaml>",
        f.session
    );
    candidate(
        Step::HandInPlan,
        2,
        "No tienes un plan aceptado.",
        instruction,
    )
}

/// The way back from one signal.
fn from_signal(f: &Facts, s: &Signal) -> Candidate {
    let (step, level, instruction) = match s.code {
        Code::Vulnerability => (
            Step::FixVulnerability,
            1,
            "Corrige la dependencia afectada y pruébalo antes de seguir con otra cosa. Si la corrección ya está subida, falta \
             integrarla: mientras tanto sigue con la siguiente acción.".to_owned(),
        ),
        Code::OutsideScope => (
            Step::RevisePlan,
            2,
            format!(
                "Si el trabajo necesita esa carpeta, corrige el plan y entrégalo con: sounding notary plan submit \
                 --session {} --file <plan.yaml>",
                f.session
            ),
        ),
        Code::SameFailure => (
            Step::ChangeApproach,
            2,
            "Mira `quilate lessons` y cambia algo antes de volver a ejecutar lo mismo.".to_owned(),
        ),
        Code::NoRecentTest => (
            Step::TestNow,
            3,
            "Pide ahora a Quilate una prueba de lo que llevas hecho.".to_owned(),
        ),
        Code::WaveTooLong | Code::BusyWithoutDemo => (
            Step::ShowDelivery,
            3,
            "Muestra la parte usable más pequeña del entregable de la ola y pasa el resto a otra ola."
                .to_owned(),
        ),
        Code::PullsPiling => (
            Step::IntegrateWork,
            3,
            "Integra o cierra tus pull requests abiertos antes de abrir más.".to_owned(),
        ),
        Code::WorkOnlyHere => (
            Step::SaveWork,
            3,
            "Haz commit y súbelo a su rama remota: ese trabajo solo está en esta máquina."
                .to_owned(),
        ),
        Code::DocsBehind => (
            Step::UpdateDocs,
            3,
            "Actualiza los documentos con lo que ha cambiado en la rama.".to_owned(),
        ),
    };
    Candidate {
        insist: s.insist,
        ..candidate(step, level, &s.what, instruction)
    }
}

/// Whether Quilate ran a test or the product, successfully, since the wave started, or all its work is pushed documents.
fn has_something_to_show(f: &Facts, wave: &WaveNow) -> bool {
    let Some(started) = wave.started else {
        return false;
    };
    f.documents
        || f.runs.iter().any(|r| {
            r.at >= started
                && r.exit == Some(0)
                && matches!(r.kind, RunKind::Test | RunKind::Product)
        })
}

fn active_wave(f: &Facts) -> Option<&WaveNow> {
    f.waves.iter().find(|w| w.state == WaveState::Active)
}

/// What the plan itself asks for next.
fn from_waves(f: &Facts) -> Vec<Candidate> {
    if let Some(w) = active_wave(f) {
        let mut out = Vec::new();
        if has_something_to_show(f, w) {
            out.push(candidate(
                Step::ShowDelivery,
                4,
                &if f.documents {
                    format!("La ola {} es solo de documentos y ya están subidos.", w.number)
                } else {
                    format!("La ola {} ya tiene una ejecución correcta en Quilate.", w.number)
                },
                format!(
                    "Muestra el entregable y anótalo con: sounding notary wave deliver --session {} --shown \
                     \"<qué y dónde>\"",
                    f.session
                ),
            ));
        }
        out.push(candidate(
            Step::GoOnWithWave,
            4,
            &format!("La ola {} «{}» está en marcha.", w.number, w.plan.name),
            format!(
                "Entregable: {}. Se prueba así: {}.",
                w.plan.deliverable.trim_end_matches('.'),
                w.plan.proof.trim_end_matches('.')
            ),
        ));
        return out;
    }
    if let Some(w) = f.waves.iter().find(|w| w.state == WaveState::Pending) {
        return vec![candidate(
            Step::StartWave,
            4,
            &format!("La ola {} «{}» está pendiente.", w.number, w.plan.name),
            format!(
                "Empiézala con: sounding notary wave start --session {}",
                f.session
            ),
        )];
    }
    vec![candidate(
        Step::CloseOrPlanNext,
        4,
        "Todas las olas del plan están entregadas.",
        "Entrega el plan de lo que sigue. Las entregas quedan sin veredicto hasta que el operador lo dé, y no hay que \
         esperarlo."
            .to_owned(),
    )]
}

/// Most urgent first: by level, then the insisting ones, then the order of [`Code`].
pub(super) fn choices(f: &Facts, signals: &[Signal]) -> Vec<Choice> {
    let mut found = if !f.governed || !f.asks {
        vec![connect(f)]
    } else {
        let planned = f.plan.is_some();
        let mut said: Vec<&Signal> = signals
            .iter()
            .filter(|s| planned || s.code == Code::Vulnerability)
            .collect();
        said.sort_by(|a, b| (a.code, !a.insist, &a.what).cmp(&(b.code, !b.insist, &b.what)));
        let mut found: Vec<Candidate> = said.into_iter().map(|s| from_signal(f, s)).collect();
        if planned {
            found.extend(from_waves(f));
        } else {
            found.push(hand_in_plan(f));
        }
        found
    };
    // stable: equals keep the order they were found in
    found.sort_by_key(|c| (c.level, !c.insist));
    let mut taken = std::collections::HashSet::new();
    found.retain(|c| taken.insert(c.step));
    found
        .into_iter()
        .zip(1_usize..)
        .map(|(c, n)| Choice {
            id: format!("a{n}"),
            step: c.step,
            level: c.level,
            reason: c.reason,
            instruction: c.instruction,
            command: None,
        })
        .collect()
}

/// The stable name of a step for programs, and its title for a person.
fn names(step: Step) -> (&'static str, &'static str) {
    match step {
        Step::Connect => ("connect", "conectar con el notario"),
        Step::HandInPlan => ("hand_in_plan", "entregar el plan"),
        Step::RevisePlan => ("revise_plan", "corregir el plan"),
        Step::FixVulnerability => ("fix_vulnerability", "corregir la vulnerabilidad"),
        Step::ChangeApproach => ("change_approach", "cambiar de enfoque"),
        Step::TestNow => ("test_now", "probar ahora"),
        Step::ShowDelivery => ("show_delivery", "mostrar la entrega"),
        Step::SaveWork => ("save_work", "subir el trabajo"),
        Step::IntegrateWork => ("integrate_work", "integrar el trabajo"),
        Step::UpdateDocs => ("update_docs", "actualizar los documentos"),
        Step::StartWave => ("start_wave", "empezar la siguiente ola"),
        Step::GoOnWithWave => ("go_on_with_wave", "seguir con la ola"),
        Step::CloseOrPlanNext => ("close_or_plan_next", "cerrar o planear lo que sigue"),
    }
}

/// What a witness could not read, with its reason.
fn unknown(f: &Facts) -> Vec<String> {
    let pulls = f
        .pulls
        .as_ref()
        .err()
        .map(|e| format!("pull requests: {e}"));
    let incidents = f
        .incidents
        .as_ref()
        .err()
        .map(|e| format!("vulnerabilidades: {e}"));
    pulls.into_iter().chain(incidents).collect()
}

/// The answer for a person. `source` is who put the choices in this order.
pub(super) fn render(f: &Facts, choices: &[Choice], source: &str) -> String {
    let mut out = String::new();
    // writing into a String cannot fail
    if let Some((first, rest)) = choices.split_first() {
        let _ = writeln!(out, "Siguiente paso: {}", names(first.step).1);
        let _ = writeln!(out, "Por qué: {}", first.reason);
        let _ = writeln!(out, "Qué hacer: {}", first.instruction);
        if let Some(command) = &first.command {
            let _ = writeln!(out, "Comando: {command}");
        }
        if !rest.is_empty() {
            out.push_str("También puedes:\n");
            for c in rest {
                let _ = writeln!(out, "- {}: {}", names(c.step).1, c.reason);
            }
        }
    } else {
        out.push_str("Siguiente paso: ninguno calculado\n");
    }
    let _ = writeln!(out, "Orden: {source}");
    for what in unknown(f) {
        let _ = writeln!(out, "No se pudo mirar: {what}");
    }
    out
}

/// The same answer for a program.
pub(super) fn to_json(f: &Facts, choices: &[Choice], source: &str) -> Value {
    let listed: Vec<Value> = choices
        .iter()
        .map(|c| {
            json!({
                "id": c.id,
                "step": names(c.step).0,
                "level": c.level,
                "reason": c.reason,
                "instruction": c.instruction,
                "command": c.command,
            })
        })
        .collect();
    json!({
        "session": f.session,
        "plan_revision": f.plan.as_ref().map(|p| p.revision),
        "wave": active_wave(f).map(|w| w.number),
        "choices": listed,
        "selected": choices.first().map(|c| &c.id),
        "source": source,
        "unknown": unknown(f),
    })
}

#[cfg(test)]
mod tests {
    use super::super::facts::{PlanNow, Run, WavePlan};
    use super::*;

    fn wave(number: i64, state: WaveState) -> WaveNow {
        WaveNow {
            number,
            plan: WavePlan {
                name: format!("ola {number}"),
                deliverable: "la lista en pantalla".to_owned(),
                proof: "abrirla con datos reales".to_owned(),
                minutes: 60,
            },
            state,
            started: (state != WaveState::Pending).then_some(100),
            delivered: (state == WaveState::Delivered).then_some(200),
        }
    }

    fn facts(waves: Vec<WaveNow>) -> Facts {
        Facts {
            now: 1000,
            session: "ses-1".to_owned(),
            name: "demo".to_owned(),
            governed: true,
            asks: true,
            plan: Some(PlanNow {
                revision: 2,
                accepted: 50,
                value: "ver la lista".to_owned(),
                demo: "la lista".to_owned(),
                scope: Vec::new(),
            }),
            waves,
            runs: Vec::new(),
            repos: Vec::new(),
            pulls: Ok(Vec::new()),
            incidents: Ok(Vec::new()),
            refused_outside: None,
            documents: false,
            actions: Vec::new(),
        }
    }

    fn signal(code: Code, insist: bool) -> Signal {
        Signal {
            code,
            what: format!("aviso {code:?}."),
            insist,
        }
    }

    fn run_of(at: i64, kind: RunKind, exit: Option<i64>) -> Run {
        Run {
            at,
            started: Some(at),
            waited: 0,
            target: "t".to_owned(),
            task: "test".to_owned(),
            kind,
            exit,
        }
    }

    fn steps(c: &[Choice]) -> Vec<Step> {
        c.iter().map(|c| c.step).collect()
    }

    #[test]
    fn not_connected_is_the_only_choice() {
        let mut f = facts(vec![wave(1, WaveState::Active)]);
        let all = [signal(Code::Vulnerability, true)];
        f.governed = false;
        let off = choices(&f, &all);
        assert_eq!(steps(&off), [Step::Connect]);
        assert!(off[0].instruction.contains("sounding notary on demo"));
        f.governed = true;
        f.asks = false;
        let deaf = choices(&f, &all);
        assert_eq!(steps(&deaf), [Step::Connect]);
        assert!(deaf[0].instruction.contains("/reload-plugins"));
    }

    #[test]
    fn without_a_plan_only_the_plan_and_a_vulnerability() {
        let mut f = facts(Vec::new());
        f.plan = None;
        assert_eq!(steps(&choices(&f, &[])), [Step::HandInPlan]);
        let got = choices(
            &f,
            &[
                signal(Code::NoRecentTest, true),
                signal(Code::Vulnerability, false),
            ],
        );
        assert_eq!(steps(&got), [Step::FixVulnerability, Step::HandInPlan]);
        assert!(got[1].instruction.contains("--session ses-1"));
    }

    #[test]
    fn each_signal_yields_its_step_and_level_with_no_wave_left() {
        let f = facts(vec![wave(1, WaveState::Delivered)]);
        for (code, step, level) in [
            (Code::Vulnerability, Step::FixVulnerability, 1),
            (Code::OutsideScope, Step::RevisePlan, 2),
            (Code::SameFailure, Step::ChangeApproach, 2),
            (Code::NoRecentTest, Step::TestNow, 3),
            (Code::WaveTooLong, Step::ShowDelivery, 3),
            (Code::BusyWithoutDemo, Step::ShowDelivery, 3),
            (Code::PullsPiling, Step::IntegrateWork, 3),
            (Code::WorkOnlyHere, Step::SaveWork, 3),
            (Code::DocsBehind, Step::UpdateDocs, 3),
        ] {
            let got = choices(&f, &[signal(code, false)]);
            assert_eq!(steps(&got), [step, Step::CloseOrPlanNext]);
            assert_eq!((got[0].level, got[1].level), (level, 4));
            assert_eq!(got[0].reason, format!("aviso {code:?}."));
        }
    }

    #[test]
    fn urgent_first_insisting_first_and_the_same_every_time() {
        let f = facts(vec![wave(1, WaveState::Pending)]);
        let mut signals = vec![
            signal(Code::DocsBehind, true),
            signal(Code::NoRecentTest, false),
            signal(Code::SameFailure, false),
            signal(Code::Vulnerability, false),
        ];
        let got = choices(&f, &signals);
        assert_eq!(
            steps(&got),
            [
                Step::FixVulnerability,
                Step::ChangeApproach,
                Step::UpdateDocs,
                Step::TestNow,
                Step::StartWave
            ]
        );
        let ids: Vec<&str> = got.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, ["a1", "a2", "a3", "a4", "a5"]);
        assert!(got.iter().all(|c| c.command.is_none()));
        signals.reverse();
        assert_eq!(choices(&f, &signals), got);
    }

    #[test]
    fn one_choice_per_step_and_it_is_the_urgent_one() {
        let mut f = facts(vec![wave(1, WaveState::Active)]);
        f.runs.push(run_of(100, RunKind::Test, Some(0)));
        let got = choices(
            &f,
            &[
                signal(Code::WaveTooLong, false),
                signal(Code::BusyWithoutDemo, true),
            ],
        );
        assert_eq!(steps(&got), [Step::ShowDelivery, Step::GoOnWithWave]);
        assert_eq!(got[0].level, 3);
        assert_eq!(got[0].reason, "aviso BusyWithoutDemo.");
    }

    #[test]
    fn delivery_is_offered_only_after_a_good_run_since_the_wave_started() {
        let mut f = facts(vec![wave(1, WaveState::Active)]);
        for run in [
            run_of(99, RunKind::Test, Some(0)),
            run_of(150, RunKind::Test, Some(1)),
            run_of(150, RunKind::Test, None),
            run_of(150, RunKind::Build, Some(0)),
        ] {
            f.runs = vec![run];
            assert_eq!(steps(&choices(&f, &[])), [Step::GoOnWithWave]);
        }
        for kind in [RunKind::Test, RunKind::Product] {
            f.runs = vec![run_of(100, kind, Some(0))];
            let got = choices(&f, &[]);
            assert_eq!(steps(&got), [Step::ShowDelivery, Step::GoOnWithWave]);
            assert!(got[0].instruction.contains("wave deliver --session ses-1"));
            assert!(got[1].instruction.contains("la lista en pantalla"));
            assert!(got[1].instruction.contains("abrirla con datos reales"));
        }
        f.runs = Vec::new();
        f.documents = true;
        let got = choices(&f, &[]);
        assert_eq!(steps(&got), [Step::ShowDelivery, Step::GoOnWithWave]);
        assert!(got[0].reason.contains("documentos"));
    }

    #[test]
    fn the_person_sees_the_first_the_rest_and_what_was_not_read() {
        let mut f = facts(vec![wave(1, WaveState::Active)]);
        f.pulls = Err("sin red".to_owned());
        let got = choices(&f, &[signal(Code::NoRecentTest, false)]);
        let text = render(&f, &got, "reglas");
        assert!(text.starts_with("Siguiente paso: probar ahora\n"));
        assert!(text.contains("También puedes:\n- seguir con la ola: "));
        assert!(text.contains("Orden: reglas\n"));
        assert!(text.contains("No se pudo mirar: pull requests: sin red"));
        assert!(!text.contains("Comando:"));
        assert!(render(&f, &[], "reglas").contains("ninguno calculado"));
    }

    #[test]
    fn the_program_gets_names_revision_wave_and_unknowns() {
        let mut f = facts(vec![wave(1, WaveState::Active)]);
        f.incidents = Err("sin permiso".to_owned());
        let v = to_json(&f, &choices(&f, &[]), "reglas");
        assert_eq!(v["session"], "ses-1");
        assert_eq!(v["plan_revision"], 2);
        assert_eq!(v["wave"], 1);
        assert_eq!(v["choices"][0]["step"], "go_on_with_wave");
        assert_eq!(v["selected"], "a1");
        assert_eq!(v["unknown"], json!(["vulnerabilidades: sin permiso"]));
        f.plan = None;
        f.waves.clear();
        let empty = to_json(&f, &[], "reglas");
        assert_eq!(empty["plan_revision"], Value::Null);
        assert_eq!(empty["wave"], Value::Null);
        assert_eq!(empty["selected"], Value::Null);
    }
}
