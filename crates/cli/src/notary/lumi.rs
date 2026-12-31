//! Lumi, Sounding's internal assistant, may reorder the valid actions inside one level and say why. It never adds an
//! action or changes a level or a state: whatever it answers is checked here, and when it does not pass, the calculated
//! order stays. The call itself is a parameter, so nothing here touches the network.

use serde::Deserialize;
use serde_json::json;

use super::facts::{Choice, Facts, Signal, WaveState};

const SYSTEM: &str = "Eres Lumi, la asistente interna de Sounding. Recibes en JSON las acciones válidas de una sesión \
     y los códigos de las señales. Solo puedes reordenar acciones del mismo nivel: un nivel mayor nunca va antes que \
     uno menor. No añadas, quites ni repitas acciones. Responde únicamente con JSON estricto, sin más texto: \
     {\"order\":[\"a2\",\"a1\"],\"why\":\"…\"}. `order` lleva cada id recibido exactamente una vez. `why` es una sola \
     frase en español, de 200 caracteres como máximo, sobre los códigos recibidos.";

const WHY_MAX: usize = 200;
const FAILURE_MAX: usize = 120;

/// The choices in the order to offer them, and who decided it.
pub(super) struct Order {
    pub(super) choices: Vec<Choice>,
    pub(super) source: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Answer {
    order: Vec<String>,
    why: String,
}

/// The system and user texts. Only closed vocabulary leaves the machine: nothing the plan, a repository or a session
/// wrote is read here.
pub(super) fn question(f: &Facts, choices: &[Choice], signals: &[Signal]) -> (String, String) {
    let options: Vec<_> = choices
        .iter()
        .map(|c| json!({"id": c.id, "step": format!("{:?}", c.step), "level": c.level}))
        .collect();
    let codes: Vec<_> = signals
        .iter()
        .map(|s| json!({"code": format!("{:?}", s.code), "insist": s.insist}))
        .collect();
    let minutes = f
        .waves
        .iter()
        .find(|w| w.state == WaveState::Active)
        .and_then(|w| w.started)
        .map(|started| f.now.saturating_sub(started).max(0) / 60);
    let user = json!({
        "choices": options,
        "signals": codes,
        "readable": {"pulls": f.pulls.is_ok(), "incidents": f.incidents.is_ok()},
        "active_wave_minutes": minutes,
    });
    (SYSTEM.to_owned(), user.to_string())
}

/// The JSON inside a fenced block, or the text itself.
fn unfenced(answer: &str) -> &str {
    let text = answer.trim();
    text.strip_prefix("```")
        .and_then(|t| t.strip_suffix("```"))
        .map_or(text, |t| t.strip_prefix("json").unwrap_or(t).trim())
}

/// Lumi's sentence is shown to a session, so it may carry no path, code or link.
fn sentence(why: &str) -> Result<&str, String> {
    let why = why.trim();
    if why.is_empty() {
        return Err("la explicación está vacía".to_owned());
    }
    if why.chars().count() > WHY_MAX {
        return Err("la explicación es demasiado larga".to_owned());
    }
    if why.chars().any(|c| c.is_control() || c == '\\' || c == '`')
        || why.to_lowercase().contains("http")
    {
        return Err("la explicación trae texto no permitido".to_owned());
    }
    Ok(why)
}

/// Takes Lumi's order only when it is a permutation of the choices that leaves every level where it was.
pub(super) fn apply(choices: Vec<Choice>, answer: &str) -> Result<Order, String> {
    let answer: Answer = serde_json::from_str(unfenced(answer))
        .map_err(|_| "la respuesta no es el JSON pedido".to_owned())?;
    let why = sentence(&answer.why)?;
    if answer.order.len() != choices.len() {
        return Err("faltan o sobran opciones".to_owned());
    }
    let levels: Vec<u8> = choices.iter().map(|c| c.level).collect();
    let mut rest = choices;
    let mut ordered = Vec::with_capacity(rest.len());
    for (id, level) in answer.order.iter().zip(levels) {
        let Some(at) = rest.iter().position(|c| &c.id == id) else {
            return Err("nombra una opción que no existe o la repite".to_owned());
        };
        let choice = rest.remove(at);
        if choice.level != level {
            return Err("cambia el orden de los niveles".to_owned());
        }
        ordered.push(choice);
    }
    Ok(Order {
        choices: ordered,
        source: format!("Lumi ordenó: {why}"),
    })
}

/// The order to offer: Lumi's when there is something to choose and its answer passes, else the calculated one.
pub(super) fn ordered(
    f: &Facts,
    choices: Vec<Choice>,
    signals: &[Signal],
    ask: impl FnOnce(&str, &str) -> Result<String, String>,
) -> Order {
    let first = choices.first().map(|c| c.level);
    if choices.iter().filter(|c| Some(c.level) == first).count() < 2 {
        return Order {
            choices,
            source: "orden calculado: no había nada que elegir".to_owned(),
        };
    }
    let (system, user) = question(f, &choices, signals);
    match ask(&system, &user).and_then(|answer| apply(choices.clone(), &answer)) {
        Ok(order) => order,
        Err(reason) => {
            let reason: String = reason.chars().take(FAILURE_MAX).collect();
            Order {
                choices,
                source: format!("orden calculado: Lumi no participó ({reason})"),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::super::facts::{Code, Incident, PlanNow, RepoNow, Step, WaveNow, WavePlan};
    use super::*;

    fn choice(id: &str, step: Step, level: u8) -> Choice {
        Choice {
            id: id.to_owned(),
            step,
            level,
            reason: "razonprivada".to_owned(),
            instruction: "instruccionprivada".to_owned(),
            command: Some("/project:privado".to_owned()),
        }
    }

    fn three() -> Vec<Choice> {
        vec![
            choice("a1", Step::TestNow, 2),
            choice("a2", Step::ShowDelivery, 2),
            choice("a3", Step::UpdateDocs, 3),
        ]
    }

    fn facts() -> Facts {
        Facts {
            now: 10_000,
            session: "sesionprivada".to_owned(),
            name: "nombreprivado".to_owned(),
            governed: true,
            asks: true,
            plan: Some(PlanNow {
                revision: 1,
                accepted: 0,
                value: "valorprivado".to_owned(),
                demo: "demoprivada".to_owned(),
                scope: vec![PathBuf::from("carpetaprivada")],
            }),
            waves: vec![WaveNow {
                number: 1,
                plan: WavePlan {
                    name: "olaprivada".to_owned(),
                    deliverable: "entregaprivada".to_owned(),
                    proof: "pruebaprivada".to_owned(),
                    minutes: 30,
                },
                state: WaveState::Active,
                started: Some(9_400),
                delivered: None,
            }],
            runs: Vec::new(),
            repos: vec![RepoNow {
                root: PathBuf::from("raizprivada"),
                name: Some("duenoprivado/repoprivado".to_owned()),
                branch: Some("ramaprivada".to_owned()),
                base: "baseprivada".to_owned(),
                ahead: 1,
                unpushed: 1,
                uncommitted: 1,
                last_commit: None,
                last_doc: None,
                only_here_since: None,
            }],
            pulls: Err("falloprivado".to_owned()),
            incidents: Ok(vec![Incident {
                repo: "repoprivado".to_owned(),
                id: "avisoprivado".to_owned(),
                package: "paqueteprivado".to_owned(),
                severity: "high".to_owned(),
                since: 0,
                fixed_in: None,
            }]),
            refused_outside: None,
            documents: false,
            actions: Vec::new(),
        }
    }

    fn signals() -> Vec<Signal> {
        vec![Signal {
            code: Code::NoRecentTest,
            what: "hechoprivado".to_owned(),
            insist: true,
        }]
    }

    fn ids(order: &Order) -> Vec<&str> {
        order.choices.iter().map(|c| c.id.as_str()).collect()
    }

    fn run(answer: Result<&str, &str>) -> Order {
        ordered(&facts(), three(), &signals(), |_, _| {
            answer.map(str::to_owned).map_err(str::to_owned)
        })
    }

    fn assert_kept(answer: Result<&str, &str>) {
        let order = run(answer);
        assert_eq!(ids(&order), ["a1", "a2", "a3"]);
        assert!(
            order
                .source
                .starts_with("orden calculado: Lumi no participó ("),
            "{}",
            order.source
        );
    }

    #[test]
    fn a_valid_answer_reorders_inside_a_level() {
        let json = r#"{"order":["a2","a1","a3"],"why":"Primero mostrar lo hecho."}"#;
        let fenced = format!("```json\n{json}\n```");
        for answer in [json, fenced.as_str()] {
            let order = run(Ok(answer));
            assert_eq!(ids(&order), ["a2", "a1", "a3"]);
            assert_eq!(order.choices[0].step, Step::ShowDelivery);
            assert_eq!(order.source, "Lumi ordenó: Primero mostrar lo hecho.");
        }
    }

    #[test]
    fn a_wrong_set_of_ids_keeps_the_calculated_order() {
        assert_kept(Ok(r#"{"order":["a2","a1","a9"],"why":"x"}"#));
        assert_kept(Ok(r#"{"order":["a2","a1"],"why":"x"}"#));
        assert_kept(Ok(r#"{"order":["a2","a2","a3"],"why":"x"}"#));
        assert_kept(Ok(r#"{"order":["a2","a1","a3","a3"],"why":"x"}"#));
    }

    #[test]
    fn a_broken_level_keeps_the_calculated_order() {
        assert_kept(Ok(r#"{"order":["a3","a1","a2"],"why":"x"}"#));
    }

    #[test]
    fn a_bad_answer_or_a_failure_keeps_the_calculated_order() {
        assert_kept(Ok("creo que primero a2"));
        assert_kept(Ok(""));
        assert_kept(Ok(r#"{"order":["a2","a1","a3"],"why":"x","extra":1}"#));
        assert_kept(Err("sin red"));
        assert_eq!(
            run(Err("sin red")).source,
            "orden calculado: Lumi no participó (sin red)"
        );
    }

    #[test]
    fn a_failure_reason_is_cut() {
        let long = "ñ".repeat(FAILURE_MAX + 1);
        assert_eq!(
            run(Err(&long)).source,
            format!(
                "orden calculado: Lumi no participó ({})",
                "ñ".repeat(FAILURE_MAX)
            )
        );
    }

    #[test]
    fn the_explanation_is_checked() {
        let with = |why: &str| {
            let answer = json!({"order": ["a1", "a2", "a3"], "why": why}).to_string();
            apply(three(), &answer).map(|o| o.source)
        };
        assert!(with(&"ñ".repeat(WHY_MAX)).is_ok());
        assert!(with(&"ñ".repeat(WHY_MAX + 1)).is_err());
        for bad in ["  ", "a\nb", "a\\b", "usa `x`", "ve a HTTP://x"] {
            assert!(with(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn lumi_is_not_asked_without_a_choice() {
        let alone = vec![
            choice("a1", Step::TestNow, 1),
            choice("a2", Step::UpdateDocs, 2),
            choice("a3", Step::StartWave, 2),
        ];
        for choices in [Vec::new(), alone] {
            let count = choices.len();
            let order = ordered(&facts(), choices, &[], |_, _| {
                unreachable!("Lumi was asked")
            });
            assert_eq!(order.choices.len(), count);
            assert_eq!(order.source, "orden calculado: no había nada que elegir");
        }
    }

    #[test]
    fn the_question_carries_only_closed_vocabulary() {
        let (system, user) = question(&facts(), &three(), &signals());
        assert!(!format!("{system}{user}").contains("privad"), "{user}");
        let sent: serde_json::Value = serde_json::from_str(&user).unwrap_or_default();
        assert_eq!(
            sent,
            json!({
                "choices": [
                    {"id": "a1", "step": "TestNow", "level": 2},
                    {"id": "a2", "step": "ShowDelivery", "level": 2},
                    {"id": "a3", "step": "UpdateDocs", "level": 3},
                ],
                "signals": [{"code": "NoRecentTest", "insist": true}],
                "readable": {"pulls": false, "incidents": true},
                "active_wave_minutes": 10,
            })
        );
    }
}
