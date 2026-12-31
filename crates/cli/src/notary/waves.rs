//! The state of each wave of a session's plan: pending, active, delivered. Every change of state names the state it
//! starts from in its `WHERE`, so that two calls at once cannot both pass. A delivered wave is not an accepted one:
//! that is the operator's word.

use anyhow::{Context as _, Result, bail};
use rusqlite::{Connection, Transaction, TransactionBehavior, params};
use serde::Deserialize;

use super::facts::{Run, RunKind, WaveNow, WavePlan, WaveState};

pub(super) const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS waves (session TEXT NOT NULL, revision INTEGER NOT NULL, number INTEGER NOT NULL,
  name TEXT NOT NULL, deliverable TEXT NOT NULL, proof TEXT NOT NULL, minutes INTEGER NOT NULL, state TEXT NOT NULL,
  started INTEGER, delivered INTEGER, observed TEXT, PRIMARY KEY (session, revision, number));
";

const PENDING: &str = "pending";
const ACTIVE: &str = "active";
const DELIVERED: &str = "delivered";

/// How much of what a session says it showed is kept, in characters.
const SHOWN_MAX: usize = 300;

/// The waves of a stored plan; its other fields were checked when it was accepted and are not read.
#[derive(Deserialize)]
struct Stored {
    waves: Vec<Item>,
}

#[derive(Deserialize)]
struct Item {
    name: String,
    deliverable: String,
    proof: String,
    minutes: i64,
}

pub(super) fn of_plan(yaml: &str) -> Result<Vec<WavePlan>> {
    let stored: Stored =
        yaml_serde::from_str(yaml).context("no se pueden leer las olas del plan guardado")?;
    Ok(stored
        .waves
        .into_iter()
        .map(|w| WavePlan {
            name: w.name,
            deliverable: w.deliverable,
            proof: w.proof,
            minutes: w.minutes,
        })
        .collect())
}

/// A wave as it is kept: what the others see of it, and what its session said it showed.
struct Kept {
    wave: WaveNow,
    observed: Option<String>,
}

fn word(state: WaveState) -> &'static str {
    match state {
        WaveState::Pending => PENDING,
        WaveState::Active => ACTIVE,
        WaveState::Delivered => DELIVERED,
    }
}

fn kept(conn: &Connection, session: &str, revision: i64) -> Result<Vec<Kept>> {
    let mut q = conn.prepare(
        "SELECT number, name, deliverable, proof, minutes, state, started, delivered, observed FROM waves
         WHERE session = ?1 AND revision = ?2 ORDER BY number",
    )?;
    let rows = q.query_map(params![session, revision], |r| {
        let wave = WaveNow {
            number: r.get(0)?,
            plan: WavePlan {
                name: r.get(1)?,
                deliverable: r.get(2)?,
                proof: r.get(3)?,
                minutes: r.get(4)?,
            },
            state: WaveState::Pending,
            started: r.get(6)?,
            delivered: r.get(7)?,
        };
        Ok((wave, r.get::<_, String>(5)?, r.get::<_, Option<String>>(8)?))
    })?;
    rows.map(|row| -> Result<Kept> {
        let (mut wave, state, observed) = row?;
        wave.state = match state.as_str() {
            PENDING => WaveState::Pending,
            ACTIVE => WaveState::Active,
            DELIVERED => WaveState::Delivered,
            _ => bail!("la ola {} tiene un estado desconocido", wave.number),
        };
        Ok(Kept { wave, observed })
    })
    .collect()
}

/// Writes the waves of a revision just accepted. A wave that keeps its name and deliverable keeps what was done of it.
/// It opens its own transaction: call it outside one.
pub(super) fn lay_out(
    conn: &Connection,
    session: &str,
    revision: i64,
    waves: &[WavePlan],
    now: i64,
) -> Result<()> {
    // immediate: the previous revision must not change between reading it and writing this one
    let tx = Transaction::new_unchecked(conn, TransactionBehavior::Immediate)?;
    let previous: Option<i64> = tx.query_row(
        "SELECT MAX(revision) FROM waves WHERE session = ?1 AND revision < ?2",
        params![session, revision],
        |r| r.get(0),
    )?;
    let mut done = match previous {
        Some(p) => kept(&tx, session, p)?,
        None => Vec::new(),
    };
    done.retain(|k| k.wave.state != WaveState::Pending);
    for (number, plan) in (1_i64..).zip(waves) {
        // each earlier wave is carried once, even if the new plan repeats it
        let carried = done
            .iter()
            .position(|k| {
                k.wave.plan.name == plan.name && k.wave.plan.deliverable == plan.deliverable
            })
            .map(|i| done.remove(i));
        let (state, started, delivered, observed) = match carried {
            Some(k) => (
                k.wave.state,
                // a start in the future would hide every run from the witness
                k.wave.started.map(|t| t.min(now)),
                k.wave.delivered,
                k.observed,
            ),
            None => (WaveState::Pending, None, None, None),
        };
        tx.execute(
            "INSERT INTO waves (session, revision, number, name, deliverable, proof, minutes, state, started, delivered,
             observed) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                session,
                revision,
                number,
                plan.name,
                plan.deliverable,
                plan.proof,
                plan.minutes,
                word(state),
                started,
                delivered,
                observed
            ],
        )?;
    }
    tx.commit()?;
    Ok(())
}

pub(super) fn now_of(conn: &Connection, session: &str, revision: i64) -> Result<Vec<WaveNow>> {
    Ok(kept(conn, session, revision)?
        .into_iter()
        .map(|k| k.wave)
        .collect())
}

/// Starts the first pending wave, if none is active.
pub(super) fn start(conn: &Connection, session: &str, revision: i64, now: i64) -> Result<WaveNow> {
    // one statement: the choice of the wave and the check that none is active cannot be split by another call
    let number: Option<i64> = conn
        .prepare(
            "UPDATE waves SET state = ?4, started = ?3
             WHERE session = ?1 AND revision = ?2 AND state = ?5
               AND number = (SELECT MIN(number) FROM waves WHERE session = ?1 AND revision = ?2 AND state = ?5)
               AND NOT EXISTS (SELECT 1 FROM waves WHERE session = ?1 AND revision = ?2 AND state = ?4)
             RETURNING number",
        )?
        .query_map(params![session, revision, now, ACTIVE, PENDING], |r| r.get(0))?
        .collect::<rusqlite::Result<Vec<i64>>>()?
        .first()
        .copied();
    let waves = now_of(conn, session, revision)?;
    if let Some(wave) = waves.iter().find(|w| Some(w.number) == number) {
        return Ok(wave.clone());
    }
    match waves.iter().find(|w| w.state == WaveState::Active) {
        Some(w) => bail!(
            "ya tienes activa la ola {} «{}»: entrégala antes de empezar otra",
            w.number,
            w.plan.name
        ),
        None => bail!("al plan no le quedan olas por empezar"),
    }
}

/// Delivers the active wave, when Quilate saw a test or the product run well since it began, or when `documents` says that
/// all its work is documents already on a remote (there is nothing to run then). `shown` is kept as what the
/// session says it showed, never as proof.
pub(super) fn deliver(
    conn: &Connection,
    documents: bool,
    session: &str,
    revision: i64,
    runs: &[Run],
    shown: &str,
    now: i64,
) -> Result<WaveNow> {
    let Some(mut wave) = now_of(conn, session, revision)?
        .into_iter()
        .find(|w| w.state == WaveState::Active)
    else {
        bail!("no tienes ninguna ola activa que entregar");
    };
    let started = wave
        .started
        .context("la ola activa no tiene anotado cuándo empezó")?;
    let witnessed = documents
        || runs.iter().any(|r| {
            matches!(r.kind, RunKind::Test | RunKind::Product)
                && r.exit == Some(0)
                && r.at > started
                && r.at <= now
        });
    if !witnessed {
        bail!(
            "Quilate no tiene ninguna prueba ni ejecución del producto que saliera bien desde que empezó la ola {} «{}»: \
             corre una tarea de prueba o del producto (quilate build run … -- task test) y entrégala después; un comando \
             suelto, sin task, no cuenta. Si la ola es solo de documentos, basta con que todos sus commits estén \
             subidos y no quede ningún archivo sin commit",
            wave.number,
            wave.plan.name
        );
    }
    let line = shown.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.is_empty() {
        bail!("di en una línea qué has enseñado y dónde mirarlo");
    }
    let line: String = line.chars().take(SHOWN_MAX).collect();
    let changed = conn.execute(
        "UPDATE waves SET state = ?5, delivered = ?6, observed = ?7
         WHERE session = ?1 AND revision = ?2 AND number = ?3 AND state = ?4 AND started = ?8",
        params![
            session,
            revision,
            wave.number,
            ACTIVE,
            DELIVERED,
            now,
            line,
            started
        ],
    )?;
    if changed == 0 {
        bail!("la ola cambió mientras la entregabas: mira cómo está y vuelve a intentarlo");
    }
    wave.state = WaveState::Delivered;
    wave.delivered = Some(now);
    Ok(wave)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db() -> Connection {
        let c = Connection::open_in_memory().expect("db");
        c.execute_batch(SCHEMA).expect("schema");
        c
    }
    fn plan(name: &str) -> WavePlan {
        WavePlan {
            name: name.to_owned(),
            deliverable: format!("entrega {name}"),
            proof: "captura".to_owned(),
            minutes: 30,
        }
    }
    fn run(at: i64, kind: RunKind, exit: Option<i64>) -> Run {
        Run {
            at,
            started: None,
            waited: 0,
            target: "t".to_owned(),
            task: "test".to_owned(),
            kind,
            exit,
        }
    }
    fn states(c: &Connection, revision: i64) -> Vec<WaveState> {
        now_of(c, "s", revision)
            .expect("waves")
            .iter()
            .map(|w| w.state)
            .collect()
    }
    fn observed(c: &Connection, revision: i64) -> Option<String> {
        kept(c, "s", revision).expect("waves").remove(0).observed
    }

    #[test]
    fn the_waves_are_read_and_the_other_fields_ignored() {
        let waves = of_plan(super::super::plan::EXAMPLE).expect("plan");
        assert_eq!(waves.len(), 1);
        assert_eq!((waves[0].name.as_str(), waves[0].minutes), ("La lista", 90));
        assert!(of_plan("value: x\nwaves: []\n").expect("empty").is_empty());
        for bad in ["value: x\n", "waves: 3\n", "waves:\n  - {name: a}\n", "["] {
            assert!(of_plan(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn one_wave_at_a_time_in_order_until_none_is_left() {
        let c = db();
        assert!(start(&c, "s", 1, 10).is_err(), "no waves");
        lay_out(&c, "s", 1, &[plan("a"), plan("b")], 5).expect("lay");
        assert_eq!(states(&c, 1), [WaveState::Pending, WaveState::Pending]);
        let a = start(&c, "s", 1, 10).expect("start");
        assert_eq!(
            (a.number, a.state, a.started),
            (1, WaveState::Active, Some(10))
        );
        let again = start(&c, "s", 1, 11).expect_err("active").to_string();
        assert!(again.contains("«a»"), "{again}");
        assert_eq!(states(&c, 1), [WaveState::Active, WaveState::Pending]);
        let ok = [run(12, RunKind::Test, Some(0))];
        deliver(&c, false, "s", 1, &ok, "lista en la pantalla", 20).expect("a");
        assert_eq!(start(&c, "s", 1, 21).expect("b").number, 2);
        deliver(
            &c,
            false,
            "s",
            1,
            &[run(22, RunKind::Product, Some(0))],
            "b",
            23,
        )
        .expect("b");
        let none = start(&c, "s", 1, 24).expect_err("none").to_string();
        assert!(none.contains("no le quedan"), "{none}");
    }

    #[test]
    fn a_delivery_needs_a_good_test_or_run_since_the_wave_began() {
        let c = db();
        lay_out(&c, "s", 1, &[plan("a")], 1).expect("lay");
        let ok = run(11, RunKind::Test, Some(0));
        assert!(
            deliver(&c, false, "s", 1, std::slice::from_ref(&ok), "x", 20).is_err(),
            "not started"
        );
        start(&c, "s", 1, 10).expect("start");
        for bad in [
            run(9, RunKind::Test, Some(0)),
            run(10, RunKind::Test, Some(0)),
            run(21, RunKind::Test, Some(0)),
            run(15, RunKind::Test, Some(1)),
            run(15, RunKind::Test, None),
            run(15, RunKind::Build, Some(0)),
            run(15, RunKind::Other, Some(0)),
        ] {
            let said = deliver(&c, false, "s", 1, std::slice::from_ref(&bad), "x", 20);
            assert!(said.is_err(), "{bad:?}");
        }
        assert!(deliver(&c, false, "s", 1, &[], "x", 20).is_err(), "no runs");
        assert!(
            deliver(&c, false, "s", 1, std::slice::from_ref(&ok), " \n\t", 20).is_err(),
            "blank"
        );
        assert_eq!(states(&c, 1), [WaveState::Active]);
        let w = deliver(
            &c,
            false,
            "s",
            1,
            &[run(20, RunKind::Test, Some(0))],
            "x",
            20,
        )
        .expect("at now");
        assert_eq!((w.state, w.delivered), (WaveState::Delivered, Some(20)));
        assert_eq!(now_of(&c, "s", 1).expect("kept"), [w]);
    }

    /// BUG-223: a wave of documents has nothing to run.
    #[test]
    fn pushed_documents_are_delivered_without_a_run() {
        let c = db();
        lay_out(&c, "s", 1, &[plan("a")], 1).expect("lay");
        start(&c, "s", 1, 10).expect("start");
        assert!(deliver(&c, true, "s", 1, &[], " ", 20).is_err(), "blank");
        let w = deliver(&c, true, "s", 1, &[], "los commits", 20).expect("documents");
        assert_eq!(w.state, WaveState::Delivered);
    }

    #[test]
    fn what_was_shown_is_one_line_of_300_characters_at_most() {
        for (given, len) in [(299, 299), (300, 300), (301, 300)] {
            let c = db();
            lay_out(&c, "s", 1, &[plan("a")], 1).expect("lay");
            start(&c, "s", 1, 10).expect("start");
            let ok = [run(11, RunKind::Test, Some(0))];
            deliver(&c, false, "s", 1, &ok, &"ñ".repeat(given), 12).expect("deliver");
            assert_eq!(observed(&c, 1).expect("line").chars().count(), len);
        }
        let c = db();
        lay_out(&c, "s", 1, &[plan("a")], 1).expect("lay");
        start(&c, "s", 1, 10).expect("start");
        let ok = [run(11, RunKind::Test, Some(0))];
        deliver(&c, false, "s", 1, &ok, " en la\npantalla ", 12).expect("deliver");
        assert_eq!(observed(&c, 1).as_deref(), Some("en la pantalla"));
    }

    #[test]
    fn a_new_revision_keeps_what_was_done_of_the_same_waves() {
        let c = db();
        lay_out(&c, "s", 1, &[plan("a"), plan("b"), plan("c")], 1).expect("lay");
        start(&c, "s", 1, 10).expect("a");
        deliver(
            &c,
            false,
            "s",
            1,
            &[run(11, RunKind::Test, Some(0))],
            "vista",
            12,
        )
        .expect("a");
        start(&c, "s", 1, 13).expect("b");
        let mut other = plan("c");
        other.deliverable = "otra cosa".to_owned();
        let new = [plan("nueva"), plan("b"), plan("a"), other, plan("a")];
        lay_out(&c, "s", 2, &new, 20).expect("lay");
        let w = now_of(&c, "s", 2).expect("waves");
        assert_eq!(
            states(&c, 2),
            [
                WaveState::Pending,
                WaveState::Active,
                WaveState::Delivered,
                WaveState::Pending,
                WaveState::Pending
            ]
        );
        assert_eq!(w[1].started, Some(13));
        assert_eq!((w[2].started, w[2].delivered), (Some(10), Some(12)));
        assert_eq!(
            kept(&c, "s", 2).expect("kept")[2].observed.as_deref(),
            Some("vista")
        );
        assert!(now_of(&c, "other", 2).expect("other").is_empty());
    }

    #[test]
    fn a_revision_is_written_whole_or_not_at_all() {
        let c = db();
        c.execute(
            "INSERT INTO waves (session, revision, number, name, deliverable, proof, minutes, state)
             VALUES ('s', 1, 2, 'x', 'x', 'x', 1, 'pending')",
            [],
        )
        .expect("in the way");
        assert!(lay_out(&c, "s", 1, &[plan("a"), plan("b")], 1).is_err());
        assert_eq!(now_of(&c, "s", 1).expect("waves").len(), 1);
    }
}
