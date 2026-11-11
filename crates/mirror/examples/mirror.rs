//! `mirror <org> --dest <dir> [--dry-run] [--limit N] [--delay-ms N]`
//!
//! Mirrors every repository of a GitHub organization under `<dir>/<org>/`. Prints one line per
//! repository (`outcome  full_name  message`) and a count per outcome. The token is resolved the
//! way the GitHub CLI does and is never printed.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, bail};
use mirror::{
    GithubSource, MirrorOptions, Mode, OsRunner, Outcome, Pacer, PacerOptions, ProgressEvent,
    ProgressKind, RateLimited, ReqwestGetter, Resolver, RetryPolicy, Service, SyncResult,
};

const HOST: &str = "github.com";
const USAGE: &str = "usage: mirror <org> --dest <dir> [--dry-run] [--limit N] [--delay-ms N]";

struct Args {
    organization: String,
    dest: PathBuf,
    mode: Mode,
    limit: Option<usize>,
    delay: Duration,
}

fn parse_args(mut args: impl Iterator<Item = String>) -> anyhow::Result<Args> {
    let mut organization = None;
    let mut dest = None;
    let mut mode = Mode::Apply;
    let mut limit = None;
    let mut delay = Duration::from_millis(1000);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--dest" => dest = Some(PathBuf::from(args.next().with_context(|| USAGE)?)),
            "--dry-run" => mode = Mode::DryRun,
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
    })
}

fn main() -> anyhow::Result<()> {
    let args = parse_args(std::env::args().skip(1))?;

    let resolved = Resolver::system()
        .resolve(HOST)
        .context("resolve a GitHub token")?;
    match &resolved.user {
        Some(user) => println!("authenticated as {user} (token from {:?})", resolved.source),
        None => println!("authenticated (token from {:?})", resolved.source),
    }

    let client = RateLimited::new(ReqwestGetter::new(HOST, resolved.token.clone())?)
        .with_notify(|reason, wait| eprintln!("waiting {}s: {reason}", wait.as_secs()));
    let source = GithubSource::new(client);
    match source.rate_limit() {
        Ok(core) => println!(
            "rate limit: {}/{} remaining, resets at unix {}",
            core.remaining, core.limit, core.reset
        ),
        Err(error) => eprintln!("could not read the rate limit: {error}"),
    }

    let runner = OsRunner::new(Some(resolved.token));
    let pacer = Pacer::new(PacerOptions {
        interval: args.delay,
        jitter: 0.3,
        ..PacerOptions::default()
    });
    let retry = RetryPolicy::exponential(3, Duration::from_secs(2), Duration::from_secs(60));
    let service = Service::new(&runner).with_source(&source).with_retry(retry);

    let mut counts: BTreeMap<Outcome, usize> = BTreeMap::new();
    let options = MirrorOptions {
        report: Some(Box::new(|event: &ProgressEvent| {
            if event.kind == ProgressKind::DiscoveryCompleted {
                eprintln!("discovered {} repositories", event.total);
            }
        })),
        pacer: Some(&pacer),
        limit: args.limit,
        on_result: Some(Box::new(|result: &SyncResult| {
            println!(
                "{:<22}  {}  {}",
                result.outcome, result.repository.name_with_owner, result.message
            );
            *counts.entry(result.outcome).or_insert(0) += 1;
            Ok(())
        })),
        ..MirrorOptions::default()
    };
    let metadata = service
        .mirror_with_options(&args.organization, &args.dest, args.mode, options)
        .with_context(|| format!("mirror {}", args.organization))?;

    println!();
    for (outcome, count) in &counts {
        println!("{outcome:<22}  {count}");
    }
    if metadata.truncated {
        println!("truncated: the limit stopped the run; run again to continue");
    }
    let failed = counts.get(&Outcome::Error).copied().unwrap_or(0);
    if failed > 0 {
        bail!("{failed} repositories failed");
    }
    Ok(())
}
