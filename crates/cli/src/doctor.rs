//! `sounding doctor`: whether what Sounding needs on this machine answers, and what to do about what does not. It only
//! reads: it never creates the index, prints no key and sends nothing about a repository.

use std::fmt::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use aihost::{Check, Env, Host, SystemCli, Verdict};
use anyhow::Result;
use rusqlite::{Connection, OpenFlags};

use crate::{notary, plugin};

/// The window's bound for the same question (`crates/app/src/net_config.rs`).
const PLATFORM_LIMIT: Duration = Duration::from_secs(8);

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
fn answers(what: &str, program: &str, args: &[&str], no: &str, fix: &str) -> Check {
    let ended = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    match ended {
        Ok(s) if s.success() => check(what, Verdict::Pass, "responde", ""),
        Ok(_) => check(what, Verdict::Fail, no, fix),
        Err(_) => check(
            what,
            Verdict::Fail,
            format!("«{program}» no está en el PATH"),
            &format!("instala {program}"),
        ),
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
        answers("git", "git", &["--version"], "no responde", "reinstala git"),
        answers(
            "GitHub",
            "gh",
            &["auth", "status"],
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
            cli: &SystemCli,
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
pub fn run(db: &Path, json: bool) -> Result<(String, usize)> {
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
    fn a_program_answers_refuses_or_is_not_there() {
        let git = |arg: &str| answers("git", "git", &[arg], "no", "arréglalo");
        assert_eq!(git("--version").verdict, Verdict::Pass);
        let refused = git("--no-such-option");
        assert_eq!(
            (refused.verdict, refused.fix.as_str()),
            (Verdict::Fail, "arréglalo")
        );
        let gone = answers("x", "sounding-no-such-program", &[], "no", "");
        assert!(gone.observed.contains("no está en el PATH"), "{gone:?}");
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
