//! Sounding's command line, run by `sounding.exe` when it is given a command
//! (`sounding scan <folder>`, `sounding repos`, …): a headless front end over the
//! git reader and the index. Every listing command reads from the SQLite index,
//! not from the repository, so its output is what the index actually holds.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context as _, Result};
use clap::{Parser, Subcommand};
use index::Index;

#[derive(Parser)]
#[command(
    name = "sounding",
    about = "Sounding: a local, read-only repository index"
)]
struct Cli {
    /// Index file; defaults to %LOCALAPPDATA%\Sounding\index.sqlite.
    #[arg(long, global = true)]
    db: Option<PathBuf>,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Scan one repository, or every repository found under a folder.
    Scan {
        path: PathBuf,
        #[arg(long, default_value_t = 50_000)]
        max_commits: usize,
        /// How many folder levels to search for repositories.
        #[arg(long, default_value_t = 3)]
        depth: usize,
    },
    /// List indexed repositories.
    Repos,
    /// Commits of an indexed repository, newest first.
    Log {
        repo: PathBuf,
        #[arg(short = 'n', long, default_value_t = 20)]
        limit: i64,
        #[arg(long, default_value_t = 0)]
        offset: i64,
        /// Print only full commit ids.
        #[arg(long)]
        oids: bool,
    },
    /// Files of the indexed HEAD tree.
    Files { repo: PathBuf },
    /// Branches and tags of an indexed repository.
    Refs { repo: PathBuf },
    /// Uncommitted changes against HEAD, untracked files included, as
    /// `added<TAB>removed<TAB>path` (`-` for binary); read from git, not the index.
    Status { repo: PathBuf },
    /// Changes a commit introduced against its first parent (read from git, not the index).
    Diff {
        repo: PathBuf,
        commit: String,
        /// Print `added<TAB>removed<TAB>path` per file, like `git diff-tree --numstat`.
        #[arg(long)]
        numstat: bool,
    },
    /// Mirror every repository of a GitHub organization into a folder (clone, or fast-forward;
    /// never reset or delete). Progress is checkpointed in a history database, so an interrupted
    /// run continues with the next `mirror` of the same organization. Prints
    /// `outcome<TAB>full_name<TAB>message` per repository, then a count per outcome. Exits
    /// non-zero when a repository failed or the run did.
    Mirror {
        /// The GitHub organization.
        organization: String,
        /// Folder that receives `<dest>/<organization>/<repository>`.
        #[arg(long)]
        dest: PathBuf,
        /// Report what would happen without cloning, fetching or recording anything.
        #[arg(long)]
        dry_run: bool,
        /// Process at most this many repositories (0 is no cap); run again to continue.
        #[arg(long)]
        limit: Option<usize>,
        /// Minimum pause between repositories, in milliseconds.
        #[arg(long, default_value_t = 1000)]
        delay_ms: u64,
        /// Start a new run instead of continuing an interrupted one.
        #[arg(long)]
        no_resume: bool,
        /// History database; defaults to %LOCALAPPDATA%\Sounding\mirror.sqlite.
        #[arg(long)]
        history: Option<PathBuf>,
    },
    /// Report how each git repository under a folder stands against its remote, as
    /// `state<TAB>ahead/behind<TAB>dirty|clean<TAB>path<TAB>message`, then a count per state.
    /// Read-only: nothing is fetched, checked out or written.
    Verify {
        folder: PathBuf,
        /// How many folder levels to search for repositories.
        #[arg(long, default_value_t = 2)]
        depth: usize,
        /// Minimum pause between remote calls, in milliseconds.
        #[arg(long, default_value_t = 1000)]
        delay_ms: u64,
    },
}

fn open_index(db: &Path) -> Result<Index> {
    if let Some(parent) = db.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("creating {}", parent.display()))?;
    }
    Index::open(db).with_context(|| format!("opening index {}", db.display()))
}

fn repo_id(idx: &Index, repo: &Path) -> Result<i64> {
    let root = git::canonical_root(repo)?;
    Ok(idx.repository_id(&root.to_string_lossy())?)
}

fn short(id: &str) -> &str {
    id.get(..10).unwrap_or(id)
}

/// Runs the command line on `args` (the program's name first); the process exit code.
pub fn run<I, T>(args: I) -> i32
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let cli = match Cli::try_parse_from(args) {
        Ok(c) => c,
        Err(e) => {
            let _ = e.print();
            return if e.use_stderr() { 2 } else { 0 };
        }
    };
    match execute(cli) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("error: {e:#}");
            1
        }
    }
}

fn execute(cli: Cli) -> Result<()> {
    // `mirror` and `verify` never touch Sounding's index, so it is not opened for them.
    match cli.cmd {
        Cmd::Mirror {
            organization,
            dest,
            dry_run,
            limit,
            delay_ms,
            no_resume,
            history,
        } => mirror_command(
            &organization,
            &dest,
            dry_run,
            limit,
            Duration::from_millis(delay_ms),
            no_resume,
            history,
        ),
        Cmd::Verify {
            folder,
            depth,
            delay_ms,
        } => verify_command(&folder, depth, Duration::from_millis(delay_ms)),
        cmd => execute_indexed(cmd, cli.db),
    }
}

fn mirror_command(
    organization: &str,
    dest: &Path,
    dry_run: bool,
    limit: Option<usize>,
    delay: Duration,
    no_resume: bool,
    history: Option<PathBuf>,
) -> Result<()> {
    let history_path = history
        .or_else(mirror::default_history_path)
        .context("LOCALAPPDATA is not set; pass --history <file>")?;
    let resolved = mirror::authenticate().context("resolve a GitHub token")?;
    println!("{}", mirror::authentication_line(&resolved));
    let request = mirror::MirrorRequest {
        organization,
        dest,
        mode: if dry_run {
            mirror::Mode::DryRun
        } else {
            mirror::Mode::Apply
        },
        // 0 means no cap, as in the Go tool.
        limit: limit.filter(|n| *n > 0),
        delay,
        no_resume,
        history_path: &history_path,
        // No signal crate: Ctrl+C ends the process and the run stays `running`, which the next
        // `mirror` of the organization continues.
        cancel: None,
    };
    let report = mirror::mirror_organization(&resolved, &request, &mut std::io::stdout().lock())?;
    match report.failed() {
        0 => Ok(()),
        failed => anyhow::bail!("{failed} repositories failed"),
    }
}

fn verify_command(folder: &Path, depth: usize, delay: Duration) -> Result<()> {
    let request = mirror::VerifyRequest {
        folder,
        depth,
        delay,
    };
    mirror::verify_folder(&request, &mut std::io::stdout().lock())?;
    Ok(())
}

fn execute_indexed(cmd: Cmd, db: Option<PathBuf>) -> Result<()> {
    let db = db.unwrap_or_else(index::default_path);
    let mut idx = open_index(&db)?;

    match cmd {
        Cmd::Scan {
            path,
            max_commits,
            depth,
        } => {
            let roots = git::discover(&path, depth)
                .with_context(|| format!("searching {}", path.display()))?;
            if roots.is_empty() {
                anyhow::bail!("no git repository at or under {}", path.display());
            }
            let limits = git::ScanLimits { max_commits };
            let mut failed = 0;
            for root in &roots {
                match git::snapshot(root, limits) {
                    Ok(snap) => {
                        idx.save_snapshot(&snap)
                            .with_context(|| format!("saving {}", root.display()))?;
                        println!(
                            "ok    {}  head={}  commits={}{}  files={}  refs={}",
                            snap.root.display(),
                            snap.head.as_deref().map_or("(none)", short),
                            snap.commits.len(),
                            if snap.commits_truncated { "+" } else { "" },
                            snap.files.len(),
                            snap.refs.len(),
                        );
                    }
                    Err(e) => {
                        failed += 1;
                        println!("fail  {}  {e:#}", root.display());
                    }
                }
            }
            println!(
                "{} repositories, {} failed, index {}",
                roots.len(),
                failed,
                db.display()
            );
        }
        Cmd::Repos => {
            for r in idx.repositories()? {
                println!(
                    "{}  {}  commits={}{}  files={}",
                    r.root,
                    r.head_ref.as_deref().unwrap_or("(detached)"),
                    r.commits,
                    if r.commits_truncated { "+" } else { "" },
                    r.files
                );
            }
        }
        Cmd::Log {
            repo,
            limit,
            offset,
            oids,
        } => {
            let id = repo_id(&idx, &repo)?;
            for c in idx.commits(id, offset, limit)? {
                if oids {
                    println!("{}", c.id);
                } else {
                    println!("{}  {}  {}", short(&c.id), c.author_name, c.summary);
                }
            }
        }
        Cmd::Files { repo } => {
            let id = repo_id(&idx, &repo)?;
            for f in idx.files(id)? {
                println!("{}", f.path);
            }
        }
        Cmd::Diff {
            repo,
            commit,
            numstat,
        } => {
            let d = git::commit_diff(&repo, &commit, git::DiffLimits::default())?;
            for f in &d.files {
                if numstat {
                    if f.binary {
                        println!("-\t-\t{}", f.path);
                    } else {
                        println!("{}\t{}\t{}", f.additions, f.deletions, f.path);
                    }
                    continue;
                }
                println!(
                    "{:?} {} +{} -{}",
                    f.change, f.path, f.additions, f.deletions
                );
                for h in &f.hunks {
                    println!("{}", h.header);
                    for l in &h.lines {
                        let sign = match l.kind {
                            domain::DiffLineKind::Added => '+',
                            domain::DiffLineKind::Removed => '-',
                            domain::DiffLineKind::Context => ' ',
                        };
                        println!("{sign}{}", l.text);
                    }
                }
            }
        }
        Cmd::Status { repo } => {
            let d = git::worktree_diff(&repo, git::DiffLimits::default())?;
            for f in &d.files {
                if f.binary {
                    println!("-\t-\t{}", f.path);
                } else {
                    println!("{}\t{}\t{}", f.additions, f.deletions, f.path);
                }
            }
        }
        // Dispatched in `execute` before the index is opened.
        Cmd::Mirror { .. } | Cmd::Verify { .. } => {}
        Cmd::Refs { repo } => {
            let id = repo_id(&idx, &repo)?;
            for r in idx.refs(id)? {
                println!(
                    "{:6}  {}  {}",
                    r.kind.as_str(),
                    r.target.as_deref().map_or("-", short),
                    r.name
                );
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Cli {
        Cli::try_parse_from(args.iter().copied()).expect("arguments parse")
    }

    #[test]
    fn mirror_takes_its_defaults() {
        let cli = parse(&["sounding", "mirror", "acme", "--dest", "mirrors"]);
        let Cmd::Mirror {
            organization,
            dest,
            dry_run,
            limit,
            delay_ms,
            no_resume,
            history,
        } = cli.cmd
        else {
            panic!("expected the mirror command");
        };
        assert_eq!(organization, "acme");
        assert_eq!(dest, PathBuf::from("mirrors"));
        assert!(!dry_run && !no_resume);
        assert_eq!((limit, delay_ms, history), (None, 1000, None));
    }

    #[test]
    fn mirror_takes_all_of_its_flags() {
        let cli = parse(&[
            "sounding",
            "mirror",
            "acme",
            "--dest",
            "d",
            "--dry-run",
            "--limit",
            "5",
            "--delay-ms",
            "250",
            "--no-resume",
            "--history",
            "h.sqlite",
        ]);
        let Cmd::Mirror {
            dry_run,
            limit,
            delay_ms,
            no_resume,
            history,
            ..
        } = cli.cmd
        else {
            panic!("expected the mirror command");
        };
        assert!(dry_run && no_resume);
        assert_eq!((limit, delay_ms), (Some(5), 250));
        assert_eq!(history, Some(PathBuf::from("h.sqlite")));
    }

    #[test]
    fn mirror_requires_a_destination() {
        assert!(Cli::try_parse_from(["sounding", "mirror", "acme"]).is_err());
    }

    #[test]
    fn verify_takes_its_defaults() {
        let cli = parse(&["sounding", "verify", "repos"]);
        let Cmd::Verify {
            folder,
            depth,
            delay_ms,
        } = cli.cmd
        else {
            panic!("expected the verify command");
        };
        assert_eq!(folder, PathBuf::from("repos"));
        assert_eq!((depth, delay_ms), (2, 1000));
    }

    #[test]
    fn verify_takes_depth_and_delay() {
        let cli = parse(&["sounding", "verify", "r", "--depth", "4", "--delay-ms", "0"]);
        let Cmd::Verify {
            depth, delay_ms, ..
        } = cli.cmd
        else {
            panic!("expected the verify command");
        };
        assert_eq!((depth, delay_ms), (4, 0));
    }
}
