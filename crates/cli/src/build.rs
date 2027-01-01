//! `sounding build`: the compile turns of this machine. The code is Quilate's, in the shared library `turns`; the slot
//! folder and the lines it prints are the same, so the sessions on `quilate build` and the ones on this command wait in
//! one queue (`docs/absorption/2026-12-31-quilate-turns.md`).

use std::io::Write as _;
use std::path::{Path, PathBuf};

use anyhow::Result;
use clap::Subcommand;
use turns::build_slots::{self, Action, Outcome, RunRequest};
use turns::{feedback, query_window, serve};

/// The words that start this program as the queue's server.
const SERVE: &str = "build serve";

#[derive(Debug, Subcommand)]
pub(crate) enum BuildCmd {
    /// Read the memory verdict, wait for a turn, run the command inside it, give the turn back. `{jobs}` in an
    /// argument becomes the number of jobs. Exit: the command's own; 5 when it left the queue at its longest wait.
    Run {
        #[arg(long)]
        session: String,
        #[arg(long)]
        target: String,
        /// At most this many jobs (the verdict's and 2 cap it too).
        #[arg(long)]
        jobs: Option<i64>,
        /// A step that starts no compiler (a format check, a type check): run it now, with no memory wait and no turn.
        #[arg(long)]
        light: bool,
        #[arg(last = true, required = true, num_args = 1..)]
        command: Vec<String>,
    },
    /// Who holds a turn, who waits, and the compilers running now.
    List {
        #[arg(long)]
        json: bool,
    },
    /// The turns of history.log per repository: how many ended 0 or failed, their minutes, their kind and their waits.
    Report {
        /// Only lines at or after this time: RFC 3339, or YYYY-MM-DD (00:00 UTC).
        #[arg(long, value_name = "WHEN")]
        since: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Poll until a turn is free and take it.
    Wait {
        #[command(flatten)]
        ask: Ask,
    },
    /// Take a turn: `GO ticket=<id>` (exit 0) or `WAIT` (exit 3). Give it back with the ticket.
    Acquire {
        #[command(flatten)]
        ask: Ask,
    },
    /// Give a turn back: `--ticket <id>`, or `--session <s> --target <t>`. An unknown ticket exits 4 and frees nothing.
    Release {
        #[arg(long, conflicts_with_all = ["session", "target"])]
        ticket: Option<String>,
        #[arg(long, required_unless_present = "ticket", requires = "target")]
        session: Option<String>,
        #[arg(long, required_unless_present = "ticket", requires = "session")]
        target: Option<String>,
        #[arg(long = "exit", default_value = "?")]
        exit_code: String,
    },
    /// The order in which waiting sessions get the next free turn.
    Priority {
        #[command(subcommand)]
        cmd: PriorityCmd,
    },
    /// The queue's server: a job that has to wait starts it, and it ends by itself.
    #[command(hide = true)]
    Serve {
        #[arg(long)]
        slots: PathBuf,
    },
}

#[derive(Debug, clap::Args)]
pub(crate) struct Ask {
    #[arg(long)]
    session: String,
    #[arg(long)]
    target: String,
    /// Never more than 2 on this machine.
    #[arg(long, default_value_t = 2)]
    jobs: i64,
    /// The process that holds the turn: once it ends, the turn is given back without a `release`.
    #[arg(long)]
    pid: Option<u32>,
}

#[derive(Debug, Subcommand)]
pub(crate) enum PriorityCmd {
    /// Write the order, first session first; the others go after them. With `--only`, just those sessions get a new
    /// turn, until `--until` or `priority clear`.
    Set {
        #[arg(required_unless_present = "only", num_args = 1.., conflicts_with = "only")]
        sessions: Vec<String>,
        #[arg(long, num_args = 1..)]
        only: Vec<String>,
        /// RFC 3339, or HH:MM local time.
        #[arg(long, requires = "only")]
        until: Option<String>,
    },
    /// Print the order.
    Show,
    /// Remove the order: first come, first served.
    Clear,
}

/// Runs the command and gives the exit code of the process.
pub(crate) fn run(cmd: BuildCmd) -> Result<i32> {
    if let BuildCmd::Serve { slots } = &cmd {
        if !serve::run(slots)? {
            println!("SERVE  already running for {}", slots.display());
        }
        return Ok(0);
    }
    if let Ok(program) = std::env::current_exe() {
        serve::allow_clients(program, SERVE);
    }
    let dir = build_slots::slots_dir_from_env()?;
    let caller = std::env::var(query_window::CALLER_ENV)
        .ok()
        .filter(|c| !c.is_empty());
    let code = run_in(cmd, &dir, caller.as_deref())?;
    // the process ends with this code, without the usual way out of `main`
    std::io::stdout().flush()?;
    Ok(code)
}

fn run_in(cmd: BuildCmd, dir: &Path, caller: Option<&str>) -> Result<i32> {
    match cmd {
        BuildCmd::Run {
            session,
            target,
            jobs,
            light,
            command,
        } => {
            let request = RunRequest {
                session,
                target,
                jobs,
                command,
                light,
                feedback: std::env::current_dir().ok(),
            };
            build_slots::run_command_now(&request, dir, &mut |line| eprintln!("{line}"))
        }
        BuildCmd::Wait { ask } => {
            let outcome = build_slots::wait_now(
                &ask.session,
                &ask.target,
                ask.jobs,
                ask.pid,
                dir,
                &mut |line| println!("{line}"),
            )?;
            say(&outcome);
            say_forced_out(dir, (&ask.session, &ask.target), &outcome);
            Ok(outcome.exit_code)
        }
        BuildCmd::List { json } => {
            let (kind, action) = if json {
                ("list-json", Action::ListJson)
            } else {
                ("list", Action::List)
            };
            // A session that asks again and again gets a saved answer; a person never does.
            let outcome = match caller {
                Some(caller) => query_window::answer_now(dir, caller, kind, &mut || {
                    build_slots::run_now(&action, dir)
                })?,
                None => build_slots::run_now(&action, dir)?,
            };
            say(&outcome);
            Ok(outcome.exit_code)
        }
        BuildCmd::Acquire { ask } => {
            let job = (ask.session.clone(), ask.target.clone());
            let outcome = build_slots::run_now(
                &Action::Acquire {
                    session: ask.session,
                    target: ask.target,
                    jobs: ask.jobs,
                    holder: ask.pid,
                    asked: None,
                },
                dir,
            )?;
            say(&outcome);
            say_forced_out(dir, (&job.0, &job.1), &outcome);
            Ok(outcome.exit_code)
        }
        BuildCmd::Release {
            ticket,
            session,
            target,
            exit_code,
        } => {
            let action = match (ticket, session, target) {
                (Some(ticket), _, _) => Action::ReleaseTicket { ticket, exit_code },
                (None, Some(session), Some(target)) => Action::Release {
                    session,
                    target,
                    exit_code,
                },
                _ => {
                    anyhow::bail!("sounding build release: da --ticket, o --session y --target")
                }
            };
            act(&action, dir)
        }
        BuildCmd::Report { since, json } => act(&Action::Report { since, json }, dir),
        BuildCmd::Priority { cmd } => act(&priority(cmd), dir),
        BuildCmd::Serve { .. } => unreachable!("`run` serves before it asks for the slot folder"),
    }
}

fn priority(cmd: PriorityCmd) -> Action {
    match cmd {
        PriorityCmd::Set { only, until, .. } if !only.is_empty() => Action::PriorityOnly {
            sessions: only,
            until,
        },
        PriorityCmd::Set { sessions, .. } => Action::PrioritySet { sessions },
        PriorityCmd::Show => Action::PriorityShow,
        PriorityCmd::Clear => Action::PriorityClear,
    }
}

fn act(action: &Action, dir: &Path) -> Result<i32> {
    let outcome = build_slots::run_now(action, dir)?;
    say(&outcome);
    Ok(outcome.exit_code)
}

fn say(outcome: &Outcome) {
    for line in &outcome.lines {
        println!("{line}");
    }
}

/// A job the queue put out at its longest wait is reported in the repository it was asked from.
fn say_forced_out(dir: &Path, job: (&str, &str), outcome: &Outcome) {
    if let Some(line) = feedback::report_if_forced_out_now(dir, job, outcome) {
        println!("{line}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[derive(Parser)]
    struct Line {
        #[command(subcommand)]
        cmd: BuildCmd,
    }

    fn typed(words: &str) -> std::result::Result<BuildCmd, clap::Error> {
        Line::try_parse_from(std::iter::once("build").chain(words.split(' '))).map(|l| l.cmd)
    }

    fn folder(name: &str) -> Result<PathBuf> {
        let dir =
            std::env::temp_dir().join(format!("sounding-build-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir)?;
        Ok(dir)
    }

    #[test]
    fn a_light_run_gives_the_exit_code_of_its_command() -> Result<()> {
        let dir = folder("light")?;
        for (code, words) in [
            (0, "run --session s --target r/t --light -- cmd /c exit 0"),
            (7, "run --session s --target r/t --light -- cmd /c exit 7"),
        ] {
            assert_eq!(run_in(typed(words)?, &dir, None)?, code);
        }
        std::fs::remove_dir_all(&dir)?;
        Ok(())
    }

    #[test]
    fn the_order_of_the_sessions_is_written_and_removed() -> Result<()> {
        let dir = folder("order")?;
        let file = dir.join("priority.txt");
        assert_eq!(run_in(typed("priority set uno dos")?, &dir, None)?, 0);
        let order = std::fs::read_to_string(&file)?;
        assert!(order.find("uno") < order.find("dos") && order.contains("uno"));
        assert_eq!(run_in(typed("priority clear")?, &dir, None)?, 0);
        assert!(!file.exists());
        let BuildCmd::Priority { cmd } = typed("priority set --only uno --until 23:59")? else {
            anyhow::bail!("not read as a priority command");
        };
        assert!(matches!(priority(cmd), Action::PriorityOnly { .. }));
        std::fs::remove_dir_all(&dir)?;
        Ok(())
    }

    #[test]
    fn a_ticket_nobody_holds_frees_nothing_and_a_release_names_its_turn() -> Result<()> {
        let dir = folder("ticket")?;
        assert_eq!(run_in(typed("release --ticket no-existe")?, &dir, None)?, 4);
        assert!(typed("release").is_err());
        assert!(typed("release --session s").is_err());
        assert!(typed("run --session s --target t").is_err());
        std::fs::remove_dir_all(&dir)?;
        Ok(())
    }
}
