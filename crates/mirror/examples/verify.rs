//! `verify <folder> [--depth N] [--delay-ms N]`
//!
//! Finds the git repositories under `<folder>` and reports how each stands against its remote:
//! `state  ahead/behind  dirty  path  message`, then a count per state. Read-only: nothing is
//! fetched, checked out or written. The GitHub token is resolved the way the GitHub CLI does,
//! used only for `github.com` remotes, and never printed.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, bail};
use mirror::{
    OsRunner, Pacer, PacerOptions, Resolver, RetryPolicy, Verifier, VerifyResult, find_repositories,
};

const HOST: &str = "github.com";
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

    // Without a token public repositories still verify; private GitHub ones report unreachable.
    let token = match Resolver::system().resolve(HOST) {
        Ok(resolved) => {
            println!("token from {:?}", resolved.source);
            Some(resolved.token)
        }
        Err(error) => {
            eprintln!("no GitHub token ({error}); continuing without one");
            None
        }
    };
    let plain = OsRunner::new(None);
    let github = OsRunner::new(token);
    let retry = RetryPolicy::exponential(3, Duration::from_secs(2), Duration::from_secs(60));
    let verifier = Verifier::new(&plain)
        .with_github_runner(&github)
        .with_retry(retry);
    let pacer = Pacer::new(PacerOptions {
        interval: args.delay,
        jitter: 0.3,
        ..PacerOptions::default()
    });

    let paths = find_repositories(&args.folder, args.depth);
    eprintln!("found {} repositories", paths.len());

    let mut counts: BTreeMap<&'static str, usize> = BTreeMap::new();
    verifier
        .verify_many(&paths, Some(&pacer), &mut |result: &VerifyResult| {
            let count =
                |value: Option<u32>| value.map_or_else(|| "?".to_owned(), |n| n.to_string());
            println!(
                "{:<20}  {:>5}/{:<5}  {:<5}  {}  {}",
                result.state.as_str(),
                count(result.ahead),
                count(result.behind),
                if result.dirty { "dirty" } else { "clean" },
                result.path,
                result.message
            );
            *counts.entry(result.state.as_str()).or_insert(0) += 1;
        })
        .context("verify repositories")?;

    println!();
    for (state, count) in &counts {
        println!("{state:<20}  {count}");
    }
    Ok(())
}
