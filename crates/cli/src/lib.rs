//! Sounding's command line, run by `sounding.exe` when it is given a command
//! (`sounding scan <folder>`, `sounding repos`, …): a headless front end over the
//! git reader and the index. Every listing command reads from the SQLite index,
//! not from the repository, so its output is what the index actually holds.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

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
    let db = cli.db.unwrap_or_else(index::default_path);
    let mut idx = open_index(&db)?;

    match cli.cmd {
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
