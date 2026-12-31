//! The parts of the notary put together: what is known of a session is gathered from the witnesses, the route and
//! `next` say what to do about it, and a wave is started or delivered on the plan in force. Asking changes no wave.

use std::time::Duration;

use anyhow::{Context as _, Result, bail};
use rusqlite::{Connection, params};

use super::facts::{Facts, PlanNow, Run, WaveNow, WaveState};
use super::{Accepted, Desk, current_plan, governed, open_now, session_id};
use super::{commands, incidents, lumi, lumi_call, plan, pulls, quilate, route, scm, waves};

/// How long a session waits for Lumi before it gets the calculated order: at 3 seconds she never answered in time.
const LUMI_LIMIT: Duration = Duration::from_secs(20);

/// The words `rule` writes down for a call that changes something under a plan, and for one outside it.
const ACTED: [&str; 2] = ["con plan", "con plan, efecto no comprobado"];
const OUTSIDE: &str = "negado: fuera del plan";

/// The id and the present name of the session a command names. The name is empty when it is not open: Quilate then
/// has no run to show for it.
pub(super) fn named(conn: &Connection, given: &str) -> Result<(String, String)> {
    let id = session_id(given, conn, open_now)?;
    let name = open_now()
        .ok()
        .and_then(|l| l.into_iter().find(|o| o.id == id))
        .map(|o| o.name)
        .unwrap_or_default();
    Ok((id, name))
}

/// The `/project:` commands of this machine; none when their folder is not there.
pub(super) fn known(desk: &Desk) -> Vec<commands::Known> {
    let root = desk.home.join(".claude").join("commands").join("project");
    commands::catalogue(&root).unwrap_or_default()
}

/// Writes down the waves of a plan just accepted.
pub(super) fn lay_out(
    conn: &Connection,
    session: &str,
    revision: i64,
    yaml: &str,
    now: i64,
) -> Result<()> {
    waves::lay_out(conn, session, revision, &waves::of_plan(yaml)?, now)
}

/// The waves of the plan in force. A plan accepted before waves were kept has none written: they are laid out here.
fn waves_of(conn: &Connection, session: &str, revision: i64, now: i64) -> Result<Vec<WaveNow>> {
    let found = waves::now_of(conn, session, revision)?;
    if !found.is_empty() {
        return Ok(found);
    }
    let yaml: String = conn.query_row(
        "SELECT yaml FROM plans WHERE session = ?1 AND revision = ?2",
        params![session, revision],
        |r| r.get(0),
    )?;
    let laid = lay_out(conn, session, revision, &yaml, now);
    let found = waves::now_of(conn, session, revision)?;
    // another call may have written them first: only their absence is a failure
    if found.is_empty() {
        laid?;
    }
    Ok(found)
}

/// Quilate's turns for the session, by the name it has now.
fn runs_of(desk: &Desk, name: &str) -> Vec<Run> {
    if name.is_empty() {
        return Vec::new();
    }
    let log = desk
        .home
        .join(".claude")
        .join("tmp")
        .join("build-slots")
        .join("history.log");
    // no history is no run seen
    let log = std::fs::read(log).unwrap_or_default();
    quilate::runs(&String::from_utf8_lossy(&log), name)
}

fn times(conn: &Connection, session: &str, since: i64, words: [&str; 2]) -> Result<Vec<i64>> {
    let mut q = conn.prepare(
        "SELECT ts FROM events WHERE session = ?1 AND ts >= ?2 AND decision IN (?3, ?4) ORDER BY ts",
    )?;
    let rows = q.query_map(params![session, since, words[0], words[1]], |r| r.get(0))?;
    Ok(rows.collect::<rusqlite::Result<Vec<i64>>>()?)
}

/// Everything known of one session, `who` being its id and its name now.
pub(super) fn facts(conn: &Connection, desk: &Desk, who: (&str, &str), now: i64) -> Result<Facts> {
    let (session, name) = who;
    let asks: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM seen WHERE session = ?1)",
        [session],
        |r| r.get(0),
    )?;
    let mut facts = Facts {
        now,
        session: session.to_owned(),
        name: name.to_owned(),
        governed: governed(conn, session)?,
        asks,
        plan: None,
        waves: Vec::new(),
        runs: runs_of(desk, name),
        repos: Vec::new(),
        pulls: Ok(Vec::new()),
        incidents: Ok(Vec::new()),
        refused_outside: None,
        documents: false,
        actions: Vec::new(),
    };
    let Some(Accepted {
        revision,
        accepted,
        value,
        scope,
        ..
    }) = current_plan(conn, session)?
    else {
        let why = "sin plan no hay carpetas que mirar";
        facts.pulls = Err(why.to_owned());
        facts.incidents = Err(why.to_owned());
        return Ok(facts);
    };
    let demo: String = conn.query_row(
        "SELECT demo FROM plans WHERE session = ?1 AND revision = ?2",
        params![session, revision],
        |r| r.get(0),
    )?;
    facts.waves = waves_of(conn, session, revision, now)?;
    facts.documents = documents_of(conn, session, revision)?;
    facts.refused_outside = times(conn, session, 0, [OUTSIDE, OUTSIDE])?.pop();
    // a corrected plan does not wipe the work already done on the wave it carries on
    let since = facts
        .waves
        .iter()
        .filter(|w| w.state == WaveState::Active)
        .filter_map(|w| w.started)
        .fold(accepted, i64::min);
    facts.actions = times(conn, session, since, ACTED)?;
    let first: i64 = conn.query_row(
        "SELECT MIN(accepted) FROM plans WHERE session = ?1",
        [session],
        |r| r.get(0),
    )?;
    let repos = scm::repos(&scope, first);
    // at the same time: each may take its whole limit
    let (pulls, incidents) = std::thread::scope(|s| {
        let pulls = s.spawn(|| pulls::read(&repos, first));
        let incidents = s.spawn(|| incidents::read(&repos));
        let lost = || "la consulta a GitHub se interrumpió".to_owned();
        (
            pulls.join().unwrap_or_else(|_| Err(lost())),
            incidents.join().unwrap_or_else(|_| Err(lost())),
        )
    });
    facts.pulls = pulls;
    facts.incidents = incidents;
    facts.repos = repos;
    facts.plan = Some(PlanNow {
        revision,
        accepted,
        value,
        demo,
        scope,
    });
    Ok(facts)
}

fn note(conn: &Connection, now: i64, session: &str, tool: &str, word: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO events (ts, session, tool, decision) VALUES (?1, ?2, ?3, ?4)",
        params![now, session, tool, word],
    )?;
    Ok(())
}

/// Whether the plan and its waves are still those of `f`.
fn unchanged(conn: &Connection, f: &Facts) -> Result<bool> {
    let revision = current_plan(conn, &f.session)?.map(|p| p.revision);
    if revision != f.plan.as_ref().map(|p| p.revision) {
        return Ok(false);
    }
    Ok(match revision {
        Some(r) => waves::now_of(conn, &f.session, r)? == f.waves,
        None => true,
    })
}

/// What the session may do next, for a person or as JSON; `lumi` lets Lumi reorder it.
pub(super) fn next(
    conn: &Connection,
    desk: &Desk,
    who: (&str, &str),
    json: bool,
    lumi: bool,
    now: i64,
) -> Result<String> {
    let ask = |system: &str, question: &str| lumi_call::ask(system, question, LUMI_LIMIT);
    next_with(conn, desk, who, json, lumi.then_some(ask), now)
}

/// [`next`] with the question to Lumi given.
fn next_with(
    conn: &Connection,
    desk: &Desk,
    who: (&str, &str),
    json: bool,
    ask: Option<impl FnOnce(&str, &str) -> Result<String, String>>,
    now: i64,
) -> Result<String> {
    let f = facts(conn, desk, who, now)?;
    let signals = route::signals(&f);
    let mut choices = super::next::choices(&f, &signals);
    commands::fill(&mut choices, &known(desk));
    let mut source = "orden calculado: sin Lumi".to_owned();
    if let Some(ask) = ask {
        let mut asked = false;
        let order = lumi::ordered(&f, choices.clone(), &signals, |system, question| {
            // what leaves the machine is written down first; with no note nothing is sent
            note(conn, now, &f.session, "Lumi", "consultada")
                .map_err(|_| "no se pudo anotar la consulta".to_owned())?;
            asked = true;
            ask(system, question)
        });
        if asked && !unchanged(conn, &f)? {
            "orden calculado: el plan o las olas cambiaron mientras respondía Lumi"
                .clone_into(&mut source);
        } else {
            choices = order.choices;
            source = order.source;
        }
    }
    let said = super::next::to_json(&f, &choices, &source);
    let first = said["choices"][0]["step"].as_str().unwrap_or("ninguno");
    if let Err(e) = note(conn, now, &f.session, "next", first) {
        desk.failed(&format!("no se pudo anotar: {e:#}"), now);
    }
    if json {
        let text = serde_json::to_string_pretty(&said).context("no se pudo escribir el JSON")?;
        return Ok(text + "\n");
    }
    Ok(super::next::render(&f, &choices, &source))
}

fn revision_of(conn: &Connection, session: &str) -> Result<i64> {
    match current_plan(conn, session)? {
        Some(p) => Ok(p.revision),
        None => bail!(
            "no tienes un plan aceptado: entrégalo con: sounding notary plan submit --session {session} --file \
             <plan.yaml>"
        ),
    }
}

/// Starts the next wave of the plan in force.
pub(super) fn wave_start(conn: &Connection, who: (&str, &str), now: i64) -> Result<String> {
    let session = who.0;
    let revision = revision_of(conn, session)?;
    waves_of(conn, session, revision, now)?;
    let wave = waves::start(conn, session, revision, now)?;
    Ok(format!(
        "ola {} «{}» en marcha, {} min.\nEntregable: {}\nSe prueba así: {}\n",
        wave.number, wave.plan.name, wave.plan.minutes, wave.plan.deliverable, wave.plan.proof
    ))
}

/// Whether all the work of the active wave is documents already on a remote.
fn documents_of(conn: &Connection, session: &str, revision: i64) -> Result<bool> {
    let started = waves::now_of(conn, session, revision)?
        .into_iter()
        .find(|w| w.state == WaveState::Active)
        .and_then(|w| w.started);
    let (Some(started), Some(plan)) = (started, current_plan(conn, session)?) else {
        return Ok(false);
    };
    Ok(scm::only_documents(&plan.scope, started))
}

/// Delivers the active wave; `shown` says what was shown and where to look.
pub(super) fn wave_deliver(
    conn: &Connection,
    desk: &Desk,
    who: (&str, &str),
    shown: &str,
    now: i64,
) -> Result<String> {
    let (session, name) = who;
    if plan::has_secret(shown) {
        bail!(
            "lo que has escrito parece llevar una clave o un token: quítalo. No se ha guardado nada."
        );
    }
    let revision = revision_of(conn, session)?;
    waves_of(conn, session, revision, now)?;
    let documents = documents_of(conn, session, revision)?;
    let runs = runs_of(desk, name);
    let wave = waves::deliver(conn, documents, session, revision, &runs, shown, now)?;
    let pending = waves::now_of(conn, session, revision)?
        .into_iter()
        .find(|w| w.state == WaveState::Pending);
    let after = match pending {
        Some(w) => format!(
            "Sigue la ola {} «{}», sin esperar el veredicto: sounding notary wave start --session {session}",
            w.number, w.plan.name
        ),
        None => format!(
            "No quedan olas: entrega el plan de lo que sigue, sin esperar el veredicto: sounding notary plan submit \
             --session {session} --file <plan.yaml>"
        ),
    };
    Ok(format!(
        "ola {} «{}» entregada, sin veredicto: solo el operador la acepta.\n{after}\n",
        wave.number, wave.plan.name
    ))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::super::{Open, answer, submit, switch};
    use super::*;

    const WHO: (&str, &str) = ("s1", "uno");
    type NoLumi = fn(&str, &str) -> Result<String, String>;

    /// A desk over a temporary folder. The scope is a repository with no remote, so GitHub is never asked.
    struct Bench {
        root: PathBuf,
        desk: Desk,
        conn: Connection,
    }

    impl Bench {
        fn new(tag: &str) -> Self {
            let root =
                std::env::temp_dir().join(format!("notary-manager-{tag}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            for d in ["repo", "data", "home/.claude/tmp/build-slots", "temp"] {
                std::fs::create_dir_all(root.join(d)).expect("dir");
            }
            git2::Repository::init(root.join("repo")).expect("repo");
            let desk = Desk {
                db: root.join("data").join("notary.sqlite"),
                data: root.join("data"),
                home: root.join("home"),
                temp: root.join("temp"),
            };
            let conn = desk.open().expect("open");
            conn.execute_batch(waves::SCHEMA).expect("waves");
            let open = || {
                Ok(vec![Open {
                    name: "uno".into(),
                    id: "s1".into(),
                }])
            };
            switch(&conn, open, Some("uno"), true).expect("on");
            let bench = Self { root, desk, conn };
            bench.write("temp/nota", 1);
            bench
        }
        fn write(&self, file: &str, now: i64) {
            let event = serde_json::json!({"session_id": "s1", "cwd": self.root.join("repo"),
                "tool_name": "Write", "tool_input": {"file_path": self.root.join(file)}});
            answer(&self.desk, &event.to_string(), now).expect("answer");
        }
        fn plan(&self, now: i64) {
            let wave = |n: &str| format!("{{name: {n}, deliverable: d, proof: p, minutes: 30}}");
            let text = format!(
                "value: podrá ver X\ndemo: la pantalla\nscope: ['{}']\nwaves: [{}, {}]\n",
                self.root.join("repo").display(),
                wave("a"),
                wave("b")
            );
            submit(&self.conn, &self.desk, WHO, &text, now).expect("plan");
        }
        /// A test that Quilate ran well at 00:20:00 of the first day, second 1200.
        fn tested(&self) {
            let log = self.desk.home.join(".claude/tmp/build-slots/history.log");
            std::fs::write(
                log,
                "1970-01-01T00:20:00+00:00\tuno\tuno/x\texit=0\tcmd=task test\n",
            )
            .expect("log");
        }
        fn step(&self, now: i64) -> String {
            let said = next(&self.conn, &self.desk, WHO, true, false, now).expect("next");
            let v: serde_json::Value = serde_json::from_str(&said).expect("json");
            v["choices"][0]["step"].as_str().expect("step").to_owned()
        }
        fn waves(&self) -> Vec<WaveNow> {
            waves::now_of(&self.conn, "s1", 1).expect("waves")
        }
    }

    impl Drop for Bench {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn from_no_plan_to_a_delivered_wave() {
        let b = Bench::new("road");
        assert_eq!(b.step(900), "hand_in_plan");
        assert!(wave_start(&b.conn, WHO, 900).is_err(), "no plan");
        assert!(
            wave_deliver(&b.conn, &b.desk, WHO, "x", 900).is_err(),
            "no plan"
        );
        b.plan(1000);
        assert_eq!(b.step(1000), "start_wave");
        assert!(
            wave_start(&b.conn, WHO, 1000)
                .expect("start")
                .contains("«a»")
        );
        assert_eq!(b.step(1100), "go_on_with_wave");
        let early = wave_deliver(&b.conn, &b.desk, WHO, "en la pantalla", 1100);
        assert!(
            early
                .expect_err("no witness")
                .to_string()
                .contains("Quilate")
        );
        b.tested();
        assert_eq!(b.step(1300), "show_delivery");
        // built here so that no credential-shaped text is in the source
        let token = format!("{}{}", "aB3".repeat(9), "x9");
        let said = wave_deliver(&b.conn, &b.desk, WHO, &token, 1300)
            .expect_err("token")
            .to_string();
        assert!(said.contains("token") && !said.contains(&token), "{said}");
        let said = wave_deliver(&b.conn, &b.desk, WHO, "en la pantalla", 1300).expect("delivered");
        assert!(
            said.contains("sin veredicto") && said.contains("Sigue la ola 2 «b»"),
            "{said}"
        );
        assert_eq!(b.waves()[0].state, WaveState::Delivered);
    }

    #[test]
    fn asking_twice_changes_no_wave_and_writes_the_step_down() {
        let b = Bench::new("twice");
        b.plan(1000);
        let before = b.waves();
        let one = next(&b.conn, &b.desk, WHO, false, false, 1000).expect("next");
        let two = next(&b.conn, &b.desk, WHO, false, false, 1000).expect("next");
        assert_eq!(one, two);
        assert!(
            one.contains("Siguiente paso: empezar la siguiente ola"),
            "{one}"
        );
        assert_eq!(b.waves(), before);
        let noted: i64 = b
            .conn
            .query_row(
                "SELECT COUNT(*) FROM events WHERE tool = 'next' AND decision = 'start_wave'",
                [],
                |r| r.get(0),
            )
            .expect("count");
        assert_eq!(noted, 2);
    }

    #[test]
    fn the_events_of_the_gate_become_actions_and_refusals() {
        let b = Bench::new("events");
        let none = facts(&b.conn, &b.desk, WHO, 900).expect("facts");
        assert!(none.plan.is_none() && none.repos.is_empty() && none.actions.is_empty());
        assert!(
            none.pulls.is_err() && none.incidents.is_err(),
            "not looked at"
        );
        b.plan(1000);
        b.write("repo/a.rs", 1000);
        b.write("temp/nota", 1001);
        b.write("other", 1002);
        let f = facts(&b.conn, &b.desk, WHO, 1100).expect("facts");
        assert_eq!((f.actions, f.refused_outside), (vec![1000], Some(1002)));
        assert_eq!(f.plan.expect("plan").demo, "la pantalla");
        assert_eq!(f.repos.len(), 1);
        b.plan(1001);
        let f = facts(&b.conn, &b.desk, WHO, 1100).expect("facts");
        assert!(f.actions.is_empty(), "before the plan in force");
        wave_start(&b.conn, WHO, 1001).expect("start");
        b.write("repo/a.rs", 1002);
        b.plan(1003);
        let f = facts(&b.conn, &b.desk, WHO, 1100).expect("facts");
        assert_eq!(f.actions, [1002], "the wave goes on");
    }

    #[test]
    fn a_plan_without_written_waves_gets_them() {
        let b = Bench::new("old");
        b.plan(1000);
        b.conn.execute("DELETE FROM waves", []).expect("delete");
        assert_eq!(
            facts(&b.conn, &b.desk, WHO, 1100)
                .expect("facts")
                .waves
                .len(),
            2
        );
        b.conn.execute("DELETE FROM waves", []).expect("delete");
        assert!(wave_start(&b.conn, WHO, 1100).is_ok());
    }

    #[test]
    fn lumi_is_asked_only_after_the_note_and_loses_to_a_change() {
        let b = Bench::new("lumi");
        b.plan(1000);
        wave_start(&b.conn, WHO, 1000).expect("start");
        b.tested();
        let said = next_with(
            &b.conn,
            &b.desk,
            WHO,
            false,
            Some(|_: &str, _: &str| {
                let noted: i64 = b
                    .conn
                    .query_row("SELECT COUNT(*) FROM events WHERE tool = 'Lumi'", [], |r| {
                        r.get(0)
                    })
                    .expect("count");
                assert_eq!(noted, 1);
                wave_deliver(&b.conn, &b.desk, WHO, "vista", 1300).expect("meanwhile");
                Ok(String::new())
            }),
            1300,
        )
        .expect("next");
        assert!(said.contains("cambiaron mientras respondía Lumi"), "{said}");

        wave_start(&b.conn, WHO, 1000).expect("second");
        b.conn
            .execute_batch(
                "CREATE TRIGGER no_notes BEFORE INSERT ON events BEGIN SELECT RAISE(ABORT, 'x'); END;",
            )
            .expect("trigger");
        let ask: NoLumi = |_, _| panic!("sent without a note");
        let said = next_with(&b.conn, &b.desk, WHO, false, Some(ask), 1300).expect("next");
        assert!(said.contains("no se pudo anotar la consulta"), "{said}");
    }
}
