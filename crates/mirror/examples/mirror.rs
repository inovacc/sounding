//! `mirror <org> --dest <dir> [--dry-run] [--limit N] [--delay-ms N] [--no-resume] [--history <file>]`
//!
//! Mirrors every repository of a GitHub organization under `<dir>/<org>/`, checkpointing into the
//! history database so an interrupted run continues. Prints one line per repository
//! (`outcome<TAB>full_name<TAB>message`), a count per outcome and the number of repositories
//! recorded in the run. The token is resolved the way the GitHub CLI does and is never printed.

use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, bail};
use mirror::{
    MirrorRequest, Mode, authenticate, authentication_line, default_history_path,
    mirror_organization,
};

const USAGE: &str = "usage: mirror <org> --dest <dir> [--dry-run] [--limit N] [--delay-ms N] \
                     [--no-resume] [--history <file>]";

struct Args {
    organization: String,
    dest: PathBuf,
    mode: Mode,
    limit: Option<usize>,
    delay: Duration,
    no_resume: bool,
    history: Option<PathBuf>,
}

fn parse_args(mut args: impl Iterator<Item = String>) -> anyhow::Result<Args> {
    let mut organization = None;
    let mut dest = None;
    let mut mode = Mode::Apply;
    let mut limit = None;
    let mut delay = Duration::from_millis(1000);
    let mut no_resume = false;
    let mut history = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--dest" => dest = Some(PathBuf::from(args.next().with_context(|| USAGE)?)),
            "--history" => history = Some(PathBuf::from(args.next().with_context(|| USAGE)?)),
            "--dry-run" => mode = Mode::DryRun,
            "--no-resume" => no_resume = true,
            "--limit" => {
                let value: usize = args
                    .next()
                    .with_context(|| USAGE)?
                    .parse()
                    .context("--limit takes a number")?;
                // 0 means no cap, as in the Go tool.
                limit = (value > 0).then_some(value);
            }
            "--delay-ms" => {
                let value: u64 = args
                    .next()
                    .with_context(|| USAGE)?
                    .parse()
                    .context("--delay-ms takes a number")?;
                delay = Duration::from_millis(value);
            }
            flag if flag.starts_with("--") => bail!("unknown flag {flag}\n{USAGE}"),
            name if organization.is_none() => organization = Some(name.to_owned()),
            extra => bail!("unexpected argument {extra}\n{USAGE}"),
        }
    }
    Ok(Args {
        organization: organization.with_context(|| USAGE)?,
        dest: dest.with_context(|| USAGE)?,
        mode,
        limit,
        delay,
        no_resume,
        history,
    })
}

fn main() -> anyhow::Result<()> {
    let args = parse_args(std::env::args().skip(1))?;
    let history_path = args
        .history
        .or_else(default_history_path)
        .context("LOCALAPPDATA is not set; pass --history <file>")?;

    let resolved = authenticate().context("resolve a GitHub token")?;
    println!("{}", authentication_line(&resolved));

    let request = MirrorRequest {
        organization: &args.organization,
        dest: &args.dest,
        mode: args.mode,
        limit: args.limit,
        delay: args.delay,
        no_resume: args.no_resume,
        history_path: &history_path,
        cancel: None,
    };
    let report = mirror_organization(&resolved, &request, &mut std::io::stdout().lock())?;
    let failed = report.failed();
    if failed > 0 {
        bail!("{failed} repositories failed");
    }
    Ok(())
}
