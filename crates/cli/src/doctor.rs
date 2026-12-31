//! `sounding doctor`: whether what Sounding needs on this machine answers, and what to do about what does not. It only
//! reads: it never creates the index, prints no key and sends nothing about a repository.

use std::fmt::Write as _;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use aihost::{Check, Cli, Env, Host, Outcome, SystemCli, Verdict};
use anyhow::Result;
use rusqlite::{Connection, OpenFlags};

use crate::{notary, plugin, workspace};

/// The window's bound for the same question (`crates/app/src/net_config.rs`).
const PLATFORM_LIMIT: Duration = Duration::from_secs(8);
/// A program that has not answered by then is reported as such.
const PROGRAM_LIMIT: Duration = Duration::from_secs(20);

fn check(what: &str, verdict: Verdict, observed: impl Into<String>, fix: &str) -> Check {
    Check {
        what: what.to_owned(),
        verdict,
        observed: observed.into(),
        fix: fix.to_owned(),
    }
}

fn index_of(db: &Path) -> Check {
    let what = "índice";
    if !db.exists() {
        return check(
            what,
            Verdict::Fail,
            format!("no está en {}", db.display()),
            "sounding scan <carpeta>",
        );
    }
    let counted = Connection::open_with_flags(db, OpenFlags::SQLITE_OPEN_READ_ONLY).and_then(|c| {
        c.query_row("SELECT COUNT(*) FROM repositories", [], |r| {
            r.get::<_, i64>(0)
        })
    });
    match counted {
        Ok(0) => check(what, Verdict::Warn, "vacío", "sounding scan <carpeta>"),
        Ok(n) => check(
            what,
            Verdict::Pass,
            format!("{n} repositorios en {}", db.display()),
            "",
        ),
        Err(e) => check(
            what,
            Verdict::Fail,
            format!("{} no se puede leer: {e}", db.display()),
            "cierra lo que lo tenga abierto y repite",
        ),
    }
}

/// Runs `program` and tells only how it ended: what it prints can name an account.
fn answers(
    what: &str,
    (program, args): (&str, &[&str]),
    limit: Duration,
    no: &str,
    fix: &str,
) -> Check {
    match workspace::run_within(Command::new(program).args(args), what, limit) {
        Ok(_) => check(what, Verdict::Pass, "responde", ""),
        Err(e) if e.root_cause().is::<std::io::Error>() => check(
            what,
            Verdict::Fail,
            format!("«{program}» no se puede ejecutar"),
            &format!("instala {program} o ponlo en el PATH"),
        ),
        Err(e) if e.to_string().contains("sin respuesta en") => check(
            what,
            Verdict::Fail,
            format!("no contesta en {} s", limit.as_secs()),
            fix,
        ),
        Err(_) => check(what, Verdict::Fail, no, fix),
    }
}

/// The harness's own command line, waited for at most [`PROGRAM_LIMIT`].
struct Patient<C>(C, Duration);

impl<C: Cli + Clone + Send + 'static> Cli for Patient<C> {
    fn run(&self, program: &str, args: &[&str]) -> Outcome {
        let (tx, rx) = std::sync::mpsc::channel();
        let (cli, name) = (self.0.clone(), program.to_owned());
        let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
        std::thread::spawn(move || {
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            let _ = tx.send(cli.run(&name, &args));
        });
        rx.recv_timeout(self.1).unwrap_or_else(|_| {
            Outcome::Failed(format!("«{program}» no contesta en {} s", self.1.as_secs()))
        })
    }

    fn on_path(&self, program: &str) -> bool {
        self.0.on_path(program)
    }
}

/// A part that Sounding works without, but less.
fn optional(what: &str, found: Result<String, String>, fix: &str) -> Check {
    match found {
        Ok(said) => check(what, Verdict::Pass, said, ""),
        Err(why) => check(what, Verdict::Warn, why, fix),
    }
}

fn checks(db: &Path) -> Vec<Check> {
    let mut all = vec![
        index_of(db),
        answers(
            "git",
            ("git", &["--version"]),
            PROGRAM_LIMIT,
            "no responde",
            "reinstala git",
        ),
        answers(
            "GitHub",
            ("gh", &["auth", "status"]),
            PROGRAM_LIMIT,
            "gh no tiene una sesión válida",
            "gh auth login",
        ),
        optional(
            "plataforma de Lumi",
            notary::platform(PLATFORM_LIMIT).map(|()| "responde".to_owned()),
            "revisa la red; /doctor en la ventana dice más",
        ),
        optional(
            "clave de Lumi",
            notary::has_key().map(|()| "guardada en este equipo".to_owned()),
            "escribe /setup en el chat de la ventana",
        ),
        optional(
            "notario",
            notary::health().map_err(|e| format!("su base no se puede leer: {e}")),
            "sounding notary status",
        ),
    ];
    if let Ok(home) = aihost::real_home() {
        let env = Env {
            home,
            cli: &Patient(SystemCli, PROGRAM_LIMIT),
        };
        for host in Host::ALL {
            // a harness that is not here owes nothing
            if aihost::detect(host, &env).present {
                all.extend(
                    aihost::doctor(host, &env)
                        .checks
                        .into_iter()
                        .map(|c| Check {
                            what: format!("plugin de {}, {}", host.display_name(), c.what),
                            ..c
                        }),
                );
            }
        }
    }
    all
}

/// What the person reads, and how many checks failed.
fn told(all: &[Check]) -> (String, usize) {
    let mut text = String::new();
    for c in all {
        plugin::check_line(&mut text, c);
    }
    let count = |v| all.iter().filter(|c| c.verdict == v).count();
    let failed = count(Verdict::Fail);
    let _ = writeln!(text, "{failed} fallos, {} avisos", count(Verdict::Warn));
    (text, failed)
}

/// `sounding doctor`: the text to print and the number of failures.
///
/// # Errors
///
/// Only when the JSON cannot be written.
pub(crate) fn run(db: &Path, json: bool) -> Result<(String, usize)> {
    let all = checks(db);
    let (text, failed) = told(&all);
    if json {
        return Ok((serde_json::to_string_pretty(&all)? + "\n", failed));
    }
    Ok((text, failed))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("sounding-doctor-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch");
        dir
    }

    #[test]
    fn a_missing_index_fails_and_is_not_created() {
        let db = scratch("none").join("index.sqlite");
        assert_eq!(index_of(&db).verdict, Verdict::Fail);
        assert!(!db.exists());
    }

    #[test]
    fn the_index_is_counted_empty_or_unreadable() {
        let dir = scratch("index");
        let db = dir.join("index.sqlite");
        let conn = Connection::open(&db).expect("open");
        conn.execute_batch("CREATE TABLE repositories (id INTEGER)")
            .expect("schema");
        assert_eq!(index_of(&db).verdict, Verdict::Warn);
        conn.execute_batch("INSERT INTO repositories VALUES (1), (2)")
            .expect("rows");
        let full = index_of(&db);
        assert_eq!(full.verdict, Verdict::Pass);
        assert!(full.observed.starts_with("2 repositorios"), "{full:?}");
        let odd = dir.join("odd.sqlite");
        std::fs::write(&odd, "this is not a database, only a text long enough").expect("odd");
        assert_eq!(index_of(&odd).verdict, Verdict::Fail);
    }

    #[test]
    fn a_program_answers_refuses_hangs_or_is_not_there() {
        let git = |args: &[&str]| {
            answers(
                "git",
                ("git", args),
                Duration::from_secs(1),
                "no",
                "arréglalo",
            )
        };
        let said = answers("git", ("git", &["--version"]), PROGRAM_LIMIT, "no", "");
        assert_eq!(said.verdict, Verdict::Pass);
        let refused = answers(
            "git",
            ("git", &["--no-such"]),
            PROGRAM_LIMIT,
            "no",
            "arréglalo",
        );
        assert_eq!(
            (refused.observed.as_str(), refused.fix.as_str()),
            ("no", "arréglalo")
        );
        let hung = git(&["-c", "alias.never=!sleep 6", "never"]);
        assert_eq!(hung.observed, "no contesta en 1 s");
        let gone = answers(
            "x",
            ("sounding-no-such-program", &[]),
            PROGRAM_LIMIT,
            "no",
            "",
        );
        assert!(gone.observed.contains("no se puede ejecutar"), "{gone:?}");
    }

    #[derive(Clone)]
    struct Slow(Duration);

    impl Cli for Slow {
        fn run(&self, _: &str, args: &[&str]) -> Outcome {
            std::thread::sleep(self.0);
            Outcome::Ok(args.join(" "))
        }
        fn on_path(&self, _: &str) -> bool {
            true
        }
    }

    #[test]
    fn a_harness_that_hangs_is_not_waited_for() {
        let quick = Patient(Slow(Duration::ZERO), PROGRAM_LIMIT);
        assert!(
            matches!(quick.run("claude", &["plugin", "list"]), Outcome::Ok(s) if s == "plugin list")
        );
        let slow = Patient(Slow(Duration::from_secs(5)), Duration::from_millis(100));
        assert!(
            matches!(slow.run("claude", &[]), Outcome::Failed(why) if why.contains("no contesta"))
        );
    }

    #[test]
    fn the_text_counts_failures_and_warnings_and_gives_the_way_out() {
        let (text, failed) = told(&[
            check("a", Verdict::Pass, "bien", ""),
            optional("b", Err("sin red".to_owned()), "mira la red"),
            check("c", Verdict::Fail, "mal", "hazlo"),
        ]);
        assert_eq!(failed, 1);
        assert!(
            text.contains("aviso b: sin red") && text.contains("→ mira la red"),
            "{text}"
        );
        assert!(
            text.contains("FALLA c: mal") && text.ends_with("1 fallos, 1 avisos\n"),
            "{text}"
        );
    }
}
