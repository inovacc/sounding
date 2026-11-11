//! `verify <folder> [--depth N] [--delay-ms N]`
//!
//! Finds the git repositories under `<folder>` and reports how each stands against its remote:
//! `state<TAB>ahead/behind<TAB>dirty|clean<TAB>path<TAB>message`, then a count per state.
//! Read-only: nothing is fetched, checked out or written. The GitHub token is resolved the way the
//! GitHub CLI does, used only for `github.com` remotes, and never printed.

use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, bail};
use mirror::{VerifyRequest, verify_folder};

const USAGE: &str = "usage: verify <folder> [--depth N] [--delay-ms N]";

struct Args {
    folder: PathBuf,
    depth: usize,
    delay: Duration,
}

fn parse_args(mut args: impl Iterator<Item = String>) -> anyhow::Result<Args> {
    let mut folder = None;
    let mut depth = 2;
    let mut delay = Duration::from_millis(1000);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--depth" => {
                depth = args
                    .next()
                    .with_context(|| USAGE)?
                    .parse()
                    .context("--depth takes a number")?;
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
            name if folder.is_none() => folder = Some(PathBuf::from(name)),
            extra => bail!("unexpected argument {extra}\n{USAGE}"),
        }
    }
    Ok(Args {
        folder: folder.with_context(|| USAGE)?,
        depth,
        delay,
    })
}

fn main() -> anyhow::Result<()> {
    let args = parse_args(std::env::args().skip(1))?;
    let request = VerifyRequest {
        folder: &args.folder,
        depth: args.depth,
        delay: args.delay,
    };
    verify_folder(&request, &mut std::io::stdout().lock())?;
    Ok(())
}
