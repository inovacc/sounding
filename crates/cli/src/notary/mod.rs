//! `sounding notary`: a session says what it is going to deliver before it changes anything, and Sounding writes down
//! what it does. Claude Code asks [`hook`] before every tool call; a governed session with no accepted plan reads and
//! talks freely and changes nothing. Specification: `docs/designs/2026-12-31-notary.md`.
//!
//! When the notary itself fails the call goes through and the failure is written down: a broken notary must not stop
//! every session of the machine. It keeps names (session, tool, what was decided), never an argument or a file's text.

use std::fmt::Write as _;
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail};
use rusqlite::{Connection, OptionalExtension as _, params};

mod classify;
mod commands;
mod facts;
mod incidents;
mod lumi;
mod lumi_call;
mod manager;
mod next;
mod plan;
mod pulls;
mod quilate;
mod route;
mod scm;
mod waves;
mod writes;

use classify::{Act, inside, landing};
pub(crate) use lumi_call::{has_key, platform};

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS governed (session TEXT PRIMARY KEY, active INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS seen (session TEXT PRIMARY KEY, first INTEGER NOT NULL, last INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS plans (session TEXT NOT NULL, name TEXT NOT NULL, revision INTEGER NOT NULL, accepted INTEGER NOT NULL,
  value TEXT NOT NULL, demo TEXT NOT NULL, scope TEXT NOT NULL, waves INTEGER NOT NULL, yaml TEXT NOT NULL,
  PRIMARY KEY (session, revision));
CREATE TABLE IF NOT EXISTS events (id INTEGER PRIMARY KEY, ts INTEGER NOT NULL, session TEXT NOT NULL,
  tool TEXT NOT NULL, decision TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS events_session ON events (session, id);
";

/// The row of `governed` that stands for every session.
const EVERYONE: &str = "*";

/// After this long without a run the notary says so.
const STALE_MINUTES: i64 = 90;

/// Where the notary keeps its notes and which folders a session may always write in.
struct Desk {
    db: PathBuf,
    /// Sounding's own data: no session writes there.
    data: PathBuf,
    home: PathBuf,
    temp: PathBuf,
}

impl Desk {
    fn here() -> Self {
        let data = index::default_path()
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_default();
        Self {
            db: std::env::var_os("SOUNDING_NOTARY_DB")
                .map_or_else(|| data.join("notary.sqlite"), PathBuf::from),
            data,
            home: std::env::var_os("USERPROFILE")
                .map(PathBuf::from)
                .unwrap_or_default(),
            temp: std::env::temp_dir(),
        }
    }

    fn open(&self) -> Result<Connection> {
        if let Some(dir) = self.db.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let conn = Connection::open(&self.db)?;
        conn.busy_timeout(std::time::Duration::from_millis(1500))?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.execute_batch(SCHEMA)?;
        conn.execute_batch(waves::SCHEMA)?;
        Ok(conn)
    }

    /// Writes down a failure of the notary itself.
    fn failed(&self, what: &str, now: i64) {
        let log = self.db.with_file_name("notary-failures.log");
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(log)
        {
            let _ = writeln!(f, "{now}\t{what}");
        }
    }

    /// Notes of the session itself, not work: its temporary folder, its memory, its plans and its hand-offs.
    fn own_notes(&self, file: &Path) -> bool {
        let claude = self.home.join(".claude");
        let under = |d: PathBuf| inside(file, &landing(&d, &d));
        under(self.temp.clone())
            || under(claude.join("plans"))
            || under(self.home.join(".lensr").join("projects"))
            || (under(claude.join("projects"))
                && file
                    .components()
                    .any(|c| c.as_os_str().eq_ignore_ascii_case("memory")))
    }
}

/// What the notary answers to one call, and the word it writes down for it.
struct Ruling {
    word: &'static str,
    /// Why not, for the session; `None` lets the call through.
    refusal: Option<String>,
}

fn governed(conn: &Connection, session: &str) -> Result<bool> {
    let of = |s: &str| {
        conn.query_row("SELECT active FROM governed WHERE session = ?1", [s], |r| {
            r.get::<_, bool>(0)
        })
        .optional()
    };
    Ok(match of(session)? {
        Some(own) => own,
        None => of(EVERYONE)?.unwrap_or(false),
    })
}

/// The accepted plan of a session: its revision, when it was accepted, its value, its folders and its waves.
struct Accepted {
    revision: i64,
    accepted: i64,
    value: String,
    scope: Vec<PathBuf>,
    waves: i64,
}

fn current_plan(conn: &Connection, session: &str) -> Result<Option<Accepted>> {
    let row = conn
        .query_row(
            "SELECT revision, accepted, value, scope, waves FROM plans WHERE session = ?1 ORDER BY revision DESC LIMIT 1",
            [session],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get::<_, String>(3)?, r.get(4)?)),
        )
        .optional()?;
    row.map(|(revision, accepted, value, scope, waves)| {
        Ok(Accepted {
            revision,
            accepted,
            value,
            scope: serde_json::from_str(&scope)?,
            waves,
        })
    })
    .transpose()
}

/// Decides one call of a governed session.
fn rule(conn: &Connection, desk: &Desk, session: &str, cwd: &Path, act: &Act) -> Result<Ruling> {
    let pass = |word| {
        Ok(Ruling {
            word,
            refusal: None,
        })
    };
    let refuse = |word, why: String| {
        Ok(Ruling {
            word,
            refusal: Some(why),
        })
    };
    let control = || {
        refuse(
            "negado: control",
            "Notario de Sounding: encender, apagar o cambiar los datos del notario es del operador, no de una sesión. \
             Si hace falta, díselo a él."
                .to_owned(),
        )
    };
    let files: Vec<PathBuf> = match act {
        Act::Free => return pass("lectura"),
        Act::Control => return control(),
        Act::Write(files) | Act::Touches(files) => files.iter().map(|f| landing(f, cwd)).collect(),
        Act::Other => Vec::new(),
    };
    let data = landing(&desk.data, &desk.data);
    if files.iter().any(|f| inside(f, &data)) {
        return control();
    }
    // a command that writes a note may do more than that
    let only_files = matches!(act, Act::Write(_));
    if only_files && files.iter().all(|f| desk.own_notes(f)) {
        return pass("notas propias");
    }
    let Some(plan) = current_plan(conn, session)? else {
        return refuse(
            "negado: sin plan",
            format!(
                "Notario de Sounding: no tienes un plan aceptado, así que no puedes cambiar nada todavía. Leer, buscar y \
                 hablar con otras sesiones sí puedes. Escribe el plan en tu carpeta temporal con Write y entrégalo con esta orden sola, sin nada más en la línea: \
                 sounding notary plan submit --session {session} --file <plan.yaml>\nEl plan lleva esto:\n{}",
                plan::EXAMPLE
            ),
        );
    };
    let outside = files
        .iter()
        .any(|f| !desk.own_notes(f) && !plan.scope.iter().any(|root| inside(f, root)));
    if outside {
        return refuse(
            "negado: fuera del plan",
            format!(
                "Notario de Sounding: lo que quieres cambiar está fuera de las carpetas de tu plan (revisión {}). Si el trabajo lo \
                 necesita, corrige el plan y entrégalo otra vez: sounding notary plan submit --session {session} --file \
                 <plan.yaml>. El plan vigente: sounding notary plan show --session {session}",
                plan.revision
            ),
        );
    }
    pass(if only_files {
        "con plan"
    } else {
        "con plan, efecto no comprobado"
    })
}

/// One event of Claude Code: what to print, if anything. The session is noted as seen even when it is not governed, so
/// that `status` can say which sessions ask the notary at all.
fn answer(desk: &Desk, event: &str, now: i64) -> Result<Option<String>> {
    let v: serde_json::Value = serde_json::from_str(event).context("el aviso no es JSON")?;
    let session = v["session_id"]
        .as_str()
        .context("el aviso no dice la sesión")?;
    let tool = v["tool_name"]
        .as_str()
        .context("el aviso no dice la herramienta")?;
    let cwd = v["cwd"].as_str().unwrap_or("");
    let conn = desk.open()?;
    // what is only noted never changes the answer: a note that cannot be written is said and the call is still judged
    let noted = |r: rusqlite::Result<usize>| {
        if let Err(e) = r {
            desk.failed(&format!("no se pudo anotar: {e}"), now);
        }
    };
    noted(conn.execute(
        "INSERT INTO seen (session, first, last) VALUES (?1, ?2, ?2) ON CONFLICT (session) DO UPDATE SET last = ?2",
        params![session, now],
    ));
    if !governed(&conn, session)? {
        return Ok(None);
    }
    let act = classify::act(tool, &v["tool_input"]);
    let ruling = rule(&conn, desk, session, Path::new(cwd), &act)?;
    noted(conn.execute(
        "INSERT INTO events (ts, session, tool, decision) VALUES (?1, ?2, ?3, ?4)",
        params![now, session, tool, ruling.word],
    ));
    Ok(ruling.refusal.map(|why| {
        serde_json::json!({"hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "permissionDecision": "deny",
            "permissionDecisionReason": why,
        }})
        .to_string()
    }))
}

/// Whether the notary's notes can be read and how many sessions it holds. It creates nothing.
pub(crate) fn health() -> Result<String> {
    health_of(&Desk::here().db)
}

fn health_of(db: &Path) -> Result<String> {
    if !db.exists() {
        return Ok("sin encender".to_owned());
    }
    let conn = Connection::open_with_flags(db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    if governed(&conn, EVERYONE)? {
        return Ok("encendido en todas las sesiones".to_owned());
    }
    let on: i64 = conn.query_row("SELECT COUNT(*) FROM governed WHERE active = 1", [], |r| {
        r.get(0)
    })?;
    Ok(format!("encendido en {on} sesiones"))
}

/// Answers Claude Code before a tool call. It never fails: what goes wrong is written beside the notes and the call
/// goes through.
pub(crate) fn hook() {
    let desk = Desk::here();
    let mut event = String::new();
    let said = std::io::stdin()
        .read_to_string(&mut event)
        .context("no se pudo leer el aviso")
        .and_then(|_| answer(&desk, &event, crate::workspace::now()));
    match said {
        Ok(Some(json)) => println!("{json}"),
        Ok(None) => {}
        Err(e) => desk.failed(&format!("{e:#}"), crate::workspace::now()),
    }
}

/// A claude session open now.
struct Open {
    name: String,
    id: String,
}

/// The session a person or a session names, by its name or its id. The open sessions are only read when the id is not
/// one that already asked the notary.
fn session_id(
    given: &str,
    conn: &Connection,
    open: impl Fn() -> Result<Vec<Open>>,
) -> Result<String> {
    let seen: Option<String> = conn
        .query_row(
            "SELECT session FROM seen WHERE session = ?1",
            [given],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(id) = seen {
        return Ok(id);
    }
    let mut ids: Vec<String> = open()?
        .into_iter()
        .filter(|o| o.name == given || o.id == given)
        .map(|o| o.id)
        .collect();
    ids.sort();
    ids.dedup();
    match ids.as_slice() {
        [id] => Ok(id.clone()),
        [] => bail!("no hay ninguna sesión abierta que se llame {given}"),
        _ => bail!("hay varias sesiones abiertas llamadas {given}: usa su identificador"),
    }
}

fn open_now() -> Result<Vec<Open>> {
    Ok(crate::sessions::open_with_id()?
        .into_iter()
        .map(|(name, id)| Open { name, id })
        .collect())
}

/// Turns the notary on or off for one session, or for all of them. Off for all is the way out: it also forgets who was
/// governed one by one.
fn switch(
    conn: &Connection,
    open: impl Fn() -> Result<Vec<Open>>,
    session: Option<&str>,
    active: bool,
) -> Result<String> {
    let word = if active { "encendido" } else { "apagado" };
    let Some(given) = session else {
        conn.execute("DELETE FROM governed", [])?;
        conn.execute(
            "INSERT INTO governed (session, active) VALUES (?1, ?2)",
            params![EVERYONE, active],
        )?;
        return Ok(format!("notario {word} para todas las sesiones\n"));
    };
    let id = session_id(given, conn, open)?;
    conn.execute(
        "INSERT INTO governed (session, active) VALUES (?1, ?2) ON CONFLICT (session) DO UPDATE SET active = ?2",
        params![id, active],
    )?;
    let mut said = format!("notario {word} para {given} ({id})\n");
    let asks: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM seen WHERE session = ?1)",
        [&id],
        |r| r.get(0),
    )?;
    if active && !asks {
        said.push_str(
            "esa sesión todavía no consulta al notario: escribe /reload-plugins en ella\n",
        );
    }
    Ok(said)
}

/// Checks the plan of `who`, a session's id and its name now, and puts it in force. The name is kept because Quilate
/// knows sessions by it.
fn submit(
    conn: &Connection,
    desk: &Desk,
    who: (&str, &str),
    text: &str,
    now: i64,
) -> Result<String> {
    let kept = [
        landing(&desk.data, &desk.data),
        landing(&desk.home, &desk.home),
    ];
    let session = who.0;
    let before = current_plan(conn, session)?;
    let plan = match plan::read(text, &kept) {
        Ok(p) => p,
        Err(gaps) => {
            let still = before.map_or_else(
                || "Sigues sin plan aceptado.".to_owned(),
                |b| format!("Sigue vigente la revisión {}.", b.revision),
            );
            bail!(
                "plan no aceptado. Falta o sobra:\n  - {}\n{still}",
                gaps.join("\n  - ")
            );
        }
    };
    let revision = before.map_or(1, |b| b.revision.saturating_add(1));
    conn.execute(
        "INSERT INTO plans (session, name, revision, accepted, value, demo, scope, waves, yaml) VALUES (?1, ?9, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            session,
            revision,
            now,
            plan.value,
            plan.demo,
            serde_json::to_string(&plan.scope)?,
            i64::try_from(plan.waves)?,
            text,
            who.1
        ],
    )?;
    if let Err(e) = manager::lay_out(conn, session, revision, text, now) {
        desk.failed(&format!("no se pudieron preparar las olas: {e:#}"), now);
    }
    Ok(format!(
        "plan aceptado, revisión {revision}: {} ola(s). Puedes cambiar archivos en:\n{}",
        plan.waves,
        plan.scope
            .iter()
            .map(|p| format!("  {}\n", p.display()))
            .collect::<String>()
    ))
}

/// How long ago, in the unit a person would use.
fn ago(then: i64, now: i64) -> String {
    let m = now.saturating_sub(then).max(0) / 60;
    match m {
        0..=119 => format!("hace {m} min"),
        120..=2879 => format!("hace {} h", m / 60),
        _ => format!("hace {} días", m / 1440),
    }
}

/// The last test or check that Quilate ran for `name`: when, which task and its exit code.
fn last_test(log: &str, name: &str) -> Option<(i64, String, i64)> {
    quilate::runs(log, name)
        .into_iter()
        .rev()
        .filter(|r| r.kind == facts::RunKind::Test)
        .find_map(|r| Some((r.at, r.task, r.exit?)))
}

fn status(conn: &Connection, open: &[Open], quilate: &str, now: i64) -> Result<String> {
    let mut out = String::new();
    let mut open: Vec<&Open> = open.iter().collect();
    open.sort_by_key(|o| o.name.to_lowercase());
    for o in &open {
        let on = governed(conn, &o.id)?;
        let seen: Option<i64> = conn
            .query_row("SELECT last FROM seen WHERE session = ?1", [&o.id], |r| {
                r.get(0)
            })
            .optional()?;
        let state = match (on, seen) {
            (true, Some(_)) => "con notario",
            (true, None) => "con notario, pero todavía no lo consulta (falta /reload-plugins)",
            (false, _) => "sin notario",
        };
        writeln!(out, "{}: {state}", o.name)?;
        match current_plan(conn, &o.id)? {
            Some(p) => writeln!(
                out,
                "  plan: {} (revisión {}, {}, {} ola(s))",
                p.value,
                p.revision,
                ago(p.accepted, now),
                p.waves
            )?,
            None => writeln!(out, "  plan: ninguno")?,
        }
        match last_test(quilate, &o.name) {
            Some((at, task, exit)) => {
                let late = now.saturating_sub(at) / 60 > STALE_MINUTES;
                writeln!(
                    out,
                    "  última prueba en Quilate: {}, task {task}, salida {exit}{}",
                    ago(at, now),
                    if late {
                        "; hace demasiado que no prueba nada"
                    } else {
                        ""
                    }
                )?;
            }
            None => writeln!(
                out,
                "  última prueba en Quilate: ninguna anotada con ese nombre"
            )?,
        }
        let last: Option<(i64, String, String)> = conn
            .query_row(
                "SELECT ts, tool, decision FROM events WHERE session = ?1 ORDER BY id DESC LIMIT 1",
                [&o.id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        if let Some((ts, tool, decision)) = last {
            writeln!(out, "  última acción: {tool}, {decision}, {}", ago(ts, now))?;
        }
    }
    if open.is_empty() {
        out.push_str("ninguna sesión de Claude abierta\n");
    }
    Ok(out)
}

fn log(conn: &Connection, session: &str, now: i64) -> Result<String> {
    let mut q = conn.prepare(
        "SELECT ts, tool, decision FROM events WHERE session = ?1 ORDER BY id DESC LIMIT 40",
    )?;
    let mut out = String::new();
    for row in q.query_map([session], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
        ))
    })? {
        let (ts, tool, decision) = row?;
        writeln!(out, "{}: {tool}, {decision}", ago(ts, now))?;
    }
    if out.is_empty() {
        out.push_str("nada anotado de esa sesión\n");
    }
    Ok(out)
}

/// Runs `sounding notary <cmd>`, except the hook.
pub(crate) fn run(cmd: &crate::NotaryCmd) -> Result<String> {
    use crate::{NotaryCmd as N, NotaryPlanCmd as P, NotaryWaveCmd as W};
    let desk = Desk::here();
    let conn = desk.open()?;
    let now = crate::workspace::now();
    match cmd {
        N::Hook => bail!("sounding notary hook is handled before this"),
        N::On { session, all } | N::Off { session, all } => {
            let active = matches!(cmd, N::On { .. });
            if active && session.is_none() && !all {
                bail!("di qué sesión, o --all para todas");
            }
            switch(&conn, open_now, session.as_deref(), active)
        }
        N::Status => {
            let log = std::fs::read_to_string(
                desk.home
                    .join(".claude")
                    .join("tmp")
                    .join("build-slots")
                    .join("history.log"),
            )
            .unwrap_or_default();
            status(&conn, &open_now()?, &log, now)
        }
        N::Log { session } => log(&conn, &session_id(session, &conn, open_now)?, now),
        N::Plan {
            cmd: P::Show { session },
        } => {
            let id = session_id(session, &conn, open_now)?;
            let yaml: Option<String> = conn
                .query_row(
                    "SELECT yaml FROM plans WHERE session = ?1 ORDER BY revision DESC LIMIT 1",
                    [&id],
                    |r| r.get(0),
                )
                .optional()?;
            Ok(yaml.unwrap_or_else(|| {
                format!("sin plan aceptado. Un plan lleva esto:\n{}", plan::EXAMPLE)
            }))
        }
        N::Plan {
            cmd: P::Submit { session, file },
        } => {
            let (id, name) = manager::named(&conn, session)?;
            let text = match file {
                Some(f) => std::fs::read_to_string(f)
                    .with_context(|| format!("no se pudo leer {}", f.display()))?,
                None => std::io::read_to_string(std::io::stdin())?,
            };
            submit(&conn, &desk, (&id, &name), &text, now)
        }
        N::Next {
            session,
            json,
            no_lumi,
        } => {
            let (id, name) = manager::named(&conn, session)?;
            manager::next(&conn, &desk, (&id, &name), *json, !no_lumi, now)
        }
        N::Wave {
            cmd: W::Start { session },
        } => {
            let (id, name) = manager::named(&conn, session)?;
            manager::wave_start(&conn, (&id, &name), now)
        }
        N::Wave {
            cmd: W::Deliver { session, shown },
        } => {
            let (id, name) = manager::named(&conn, session)?;
            manager::wave_deliver(&conn, &desk, (&id, &name), shown, now)
        }
        N::Commands => Ok(commands::render(&manager::known(&desk))),
    }
}

#[cfg(test)]
mod tests;
