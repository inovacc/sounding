//! Sounding's command line, run by `sounding.exe` when it is given a command
//! (`sounding scan <folder>`, `sounding repos`, …): a headless front end over the
//! git reader and the index. Every listing command reads from the SQLite index,
//! not from the repository, so its output is what the index actually holds.

pub mod almanac;
mod app_install;
pub mod ask;
mod between;
mod build;
mod doctor;
pub mod newproject;
mod notary;
mod old_forms;
pub mod plugin;
pub mod remote;
pub mod repocmd;
pub mod sessions;
pub mod shims;
pub mod strings;
mod user_path;
pub mod workspace;
pub mod workstream;

use std::ffi::OsString;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

pub use almanac::almanac_repos;
use anyhow::{Context as _, Result};
use clap::{CommandFactory as _, FromArgMatches as _, Parser, Subcommand};
use index::Index;
use organize::{Project, Report, Verdict};

#[derive(Parser)]
#[command(
    name = "sounding",
    about = "Sounding: a local index of your repositories, and the life of their branches and worktrees"
)]
struct Cli {
    /// Index file; defaults to `SOUNDING_DB`, else %LOCALAPPDATA%\Sounding\index.sqlite.
    #[arg(long, global = true, env = "SOUNDING_DB")]
    db: Option<PathBuf>,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum NotaryPlanCmd {
    /// Hand in the plan of a session, or a corrected one: YAML from `--file` or from the standard input. It says what
    /// it lacks when it is not accepted, and the plan before it stays in force.
    Submit {
        /// The session's name or its identifier.
        #[arg(long)]
        session: String,
        #[arg(long)]
        file: Option<PathBuf>,
    },
    /// The plan in force, or an example when there is none.
    Show {
        #[arg(long)]
        session: String,
    },
}

#[derive(Subcommand)]
enum NotaryWaveCmd {
    /// Start the next wave of the plan in force.
    Start {
        #[arg(long)]
        session: String,
    },
    /// Deliver the active wave: what was shown and where to look. Only the operator accepts it.
    Deliver {
        #[arg(long)]
        session: String,
        #[arg(long)]
        shown: String,
    },
}

#[derive(Subcommand)]
enum NotaryCmd {
    /// Each session of Claude open now: its plan, how long since its last test in Quilate and its last action.
    Status,
    /// Ask for a plan before a session changes anything: one session by name, or `--all`.
    On {
        session: Option<String>,
        #[arg(long, conflicts_with = "session")]
        all: bool,
    },
    /// Stop asking: one session by name, or every one when none is named.
    Off {
        session: Option<String>,
        #[arg(long, conflicts_with = "session")]
        all: bool,
    },
    /// A session's plan: hand it in or read it.
    Plan {
        #[command(subcommand)]
        cmd: NotaryPlanCmd,
    },
    /// What the session may do next, best first, from what Sounding checked itself.
    Next {
        /// The session's name or its identifier.
        #[arg(long)]
        session: String,
        #[arg(long)]
        json: bool,
        /// Keep the calculated order; nothing is asked to Lumi.
        #[arg(long)]
        no_lumi: bool,
    },
    /// The waves of the plan in force: start the next one, deliver the active one.
    Wave {
        #[command(subcommand)]
        cmd: NotaryWaveCmd,
    },
    /// The `/project:` commands of this machine that the notary can recommend.
    Commands,
    /// The last actions of a session and what the notary answered to each.
    Log { session: String },
    /// What Claude Code runs before every tool call; it reads the call from the standard input.
    #[command(hide = true)]
    Hook,
}

#[derive(Subcommand)]
enum ShimsCmd {
    /// Rename the original `gh.exe` to `orig-gh.exe`, put the copy in this program's folder and point Git's GitHub
    /// credentials at the original's new name. Renaming in `Program Files` needs an administrator's terminal. Run
    /// again to renew the copy, or after an update of `gh` put the original back.
    Install {
        /// `gh` (`git` is not installed yet).
        tool: String,
        /// The original program; without it, the one a new terminal finds.
        #[arg(long)]
        original: Option<PathBuf>,
    },
    /// Give the original its name back, and Git's credentials its path, and take the copy out.
    Restore { tool: String },
    /// Whether a new terminal's `gh` goes through Sounding.
    Status,
    /// What was called, most called first: what Sounding still has to do itself.
    Report {
        /// Only the calls of the last days.
        #[arg(long)]
        since_days: Option<u32>,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum OrganizeCmd {
    /// Repositories that are the same project, which copy to keep and what each other copy still holds:
    /// own commits, stashes, uncommitted files. Reads the index only; nothing is written anywhere.
    Duplicates {
        /// Print the report as JSON (the contract of docs/ORGANIZE.md section 5).
        #[arg(long)]
        json: bool,
    },
    /// Where each indexed project would go under `--dest` (`<dest>\<org>\<repo>`), as `crear`, `añadir ramas`,
    /// `ya está`, `recuperable` (objects without refs: apply copies them and makes `recuperado/<oid>` branches), `omitir` or `conflicto`, with the refs to add and why. Reads the index and, for the
    /// target paths, the destination; nothing is written anywhere.
    Plan {
        #[arg(long, value_parser = folder_arg)]
        dest: PathBuf,
        /// Only the projects with a repository under this folder (a disk too); each keeps all its copies.
        #[arg(long, value_parser = folder_arg)]
        under: Option<PathBuf>,
        /// Print the plan as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Brings the local branches, stashes and uncommitted work of each `source` into the existing repository
    /// `target` as `copia/<slug>/...` branches: copies of a project the grouping keeps apart (another origin or root
    /// commit), joined by the person. Without `--apply` it prints what would be added; with it, it writes only into
    /// `target` (never a source, never a branch the target already has).
    Join {
        #[arg(value_parser = folder_arg)]
        target: PathBuf,
        #[arg(required = true, value_parser = folder_arg)]
        sources: Vec<PathBuf>,
        #[arg(long)]
        apply: bool,
        /// Print the plan or the outcome as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Whether `folder` can be let go: every repository under it held by `--dest` (as the plan says), every
    /// repository on disk indexed, no file outside a repository; names what is missing and what git ignores. Reads
    /// the index, the destination and the folder; deletes nothing.
    Release {
        #[arg(value_parser = folder_arg)]
        folder: PathBuf,
        #[arg(long, value_parser = folder_arg)]
        dest: PathBuf,
        /// Print the answer as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Whether each repository under `folder` stays there: it stays with a reason (files not committed, stashes, a
    /// commit of its own in the last 90 days, or it lies inside one that stays); without one it goes, once every
    /// commit its refs and stashes reach is in a repository under `--dest`, and until then it waits with what is
    /// missing. Read from the repositories as they are now. `--delete` deletes the folders that go, after checking
    /// each again, and drops them from the index.
    Keep {
        #[arg(value_parser = folder_arg)]
        folder: PathBuf,
        #[arg(long, value_parser = folder_arg)]
        dest: PathBuf,
        /// Delete the folders that go.
        #[arg(long)]
        delete: bool,
        /// List only the repositories of this verdict (`se queda`, `espera`, `se va`, `borrado`); the counts by
        /// reason and by folder are printed whole.
        #[arg(long)]
        fate: Option<String>,
        /// Print the answer as JSON.
        #[arg(long)]
        json: bool,
    },
    /// The first step of a move: every repository under `folder` (the outermost; a nested one travels inside it) is
    /// carried whole, as its folder, to `<parent of dest>\sounding\<dest name>\intake\<drive>\<path>`, beside the
    /// destination and never inside it: history, submodules, uncommitted work
    /// and what git ignores included. Across drives it is copied (`node_modules` and `target` left out), every file is
    /// compared, and `--delete` deletes a source only when all of its files match; on the same drive `--delete` renames
    /// the folder into the intake. `folder` may lie under `--dest` (a leftover of an older layout), never be `--dest`,
    /// hold it, or lie in Sounding's work area. The repositories are indexed where they land.
    Intake {
        #[arg(value_parser = folder_arg)]
        folder: PathBuf,
        #[arg(long, value_parser = folder_arg)]
        dest: PathBuf,
        /// Delete each source whose every file is in the intake and matches.
        #[arg(long)]
        delete: bool,
    },
    /// Moves every repository under `folder` to `--dest`, the one source of truth (operator, 2026-11-15): brings each
    /// one there with its history, branches, stashes and uncommitted work (as `apply` does, the person's own
    /// organizations included), then judges each again: it goes once `--dest` holds every commit its refs, stashes
    /// and HEAD reach and the content of every file it has not committed; until then it waits, named with what is
    /// missing. `--delete` deletes the folders that go, after checking each once more; without it nothing is deleted.
    Move {
        #[arg(value_parser = folder_arg)]
        folder: PathBuf,
        #[arg(long, value_parser = folder_arg)]
        dest: PathBuf,
        /// Delete the folders that go.
        #[arg(long)]
        delete: bool,
        /// List only the repositories of this verdict (`espera`, `se va`, `borrado`).
        #[arg(long)]
        fate: Option<String>,
    },
    /// The map of `folder` (a whole disk too): every entry directly under it, read from the disk, as `repositorio`,
    /// `con repositorios`, `código sin repositorio`, `bundle`, `comprimido`, `archivo de código` or `datos`, with its
    /// size and what lies below it (BUG-16). With `--dest`, also every indexed repository under it and the place the plan gives it
    /// (`<home>\<org>\<repo>` for your own organizations, `<dest>\<org>\<repo>` for the rest), counted per top-level
    /// folder as `en su sitio`, `fuera, ya está en su sitio` (a leftover copy), `fuera, por traer`, `anidado` or
    /// `sin sitio`. Reads the index, the destination and the repositories; moves and deletes nothing.
    Map {
        #[arg(value_parser = folder_arg)]
        folder: PathBuf,
        #[arg(long, value_parser = folder_arg)]
        dest: Option<PathBuf>,
        /// Also list every repository that is not in its place, with where it goes.
        #[arg(long)]
        all: bool,
        /// Print the answer as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Writes the plan under `--dest`, the one place Sounding writes: repositories are created from the canonical
    /// copy, other copies come in as `copia/<slug>/<branch>` branches, and an existing target only gets the refs it
    /// lacks. Resumable; sources are never written.
    Apply {
        #[arg(long, value_parser = folder_arg)]
        dest: PathBuf,
        /// Only this project, as `<org>/<repo>`.
        #[arg(long)]
        only: Option<String>,
        /// Only the projects with a repository under this folder (a disk too); each keeps all its copies.
        #[arg(long, value_parser = folder_arg)]
        under: Option<PathBuf>,
        /// Only part `I` of `N` (`I/N`, from 0): run N of these at once to write in parallel. Projects are split by
        /// destination path, so two parts never write the same target.
        #[arg(long, value_parser = parse_shard)]
        shard: Option<(u64, u64)>,
    },
    /// How many indexed repositories have an origin, have commits but no origin, are unborn or are linked
    /// worktrees, and the folders whose `.git` could not be read, by state. Reads the index only.
    States {
        /// Only what lives under this folder.
        #[arg(value_parser = folder_arg)]
        path: Option<PathBuf>,
        /// Print the answer as JSON.
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum Cmd {
    /// Install or upgrade Sounding from a signed Windows setup package.
    App {
        #[command(subcommand)]
        cmd: AppCmd,
    },
    /// Scan one repository, or every repository found under a folder.
    Scan {
        /// The folder to search; not used with `--from-almanac`.
        #[arg(
            required_unless_present = "from_almanac",
            conflicts_with = "from_almanac"
        )]
        path: Option<PathBuf>,
        /// Take the repositories from Almanac's index of this drive (`F`, `label:foo`): each one is scanned into the
        /// index, one already in the index is skipped, so a stopped run resumes. Needs `almanac` on the PATH.
        #[arg(long, value_name = "DRIVE", conflicts_with = "depth")]
        from_almanac: Option<String>,
        #[arg(long, default_value_t = 50_000)]
        max_commits: usize,
        /// How many folder levels to search for repositories; 0, the default, means no limit, as the window searches
        /// (a limit of 3 left most of one drive unread on 2026-11-14).
        #[arg(long, default_value_t = 0)]
        depth: usize,
    },
    /// The projects under your home folder (the one set with `--set-home`), by organization: name, stack, what its
    /// README says.
    Projects {
        /// Only this organization.
        org: Option<String>,
        /// Remember this folder as the home of your projects, then list it.
        #[arg(long, value_name = "DIR")]
        set_home: Option<PathBuf>,
        /// The home folder for this run only.
        #[arg(long)]
        home: Option<PathBuf>,
        #[arg(long)]
        json: bool,
    },
    /// A new project, made where it belongs: asks what it is (or takes the answers as flags), shows the projects that
    /// already look like it, ranks the organizations, creates `<home>\<org>\<name>` with README, AGENTS.md,
    /// licence, .gitignore and, for Rust and Go, a skeleton and CI; one commit on main; the GitHub repository (private
    /// unless --public) with main pushed; indexes it; opens claude or codex in it.
    New {
        name: Option<String>,
        #[arg(long)]
        org: Option<String>,
        /// What it does, in one sentence.
        #[arg(long)]
        about: Option<String>,
        /// Why it is wanted.
        #[arg(long)]
        why: Option<String>,
        /// Who uses it.
        #[arg(long)]
        users: Option<String>,
        /// rust, go, tauri, node, python, java, dotnet, other.
        #[arg(long)]
        stack: Option<String>,
        /// cli, library, service, desktop.
        #[arg(long)]
        kind: Option<String>,
        /// Anything else from the brief, one per flag.
        #[arg(long = "note")]
        notes: Vec<String>,
        #[arg(long)]
        public: bool,
        /// Only the local repository.
        #[arg(long)]
        no_github: bool,
        /// claude, codex or none: what to open in the new folder.
        #[arg(long)]
        harness: Option<String>,
        /// Ask nothing: every answer comes from the flags.
        #[arg(long)]
        yes: bool,
        /// Show the organizations, the projects alike and the files, and create nothing.
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        home: Option<PathBuf>,
    },
    /// The one door for a new branch: branch `<kind>/<name>` (`feat` by default) from the base branch, checked out in
    /// its own folder (`<home>\worktrees\<org>_<repo>_<name>`) with its submodules, and claude or codex opened there.
    /// `--check` only asks: it says whether the branch may be made now and makes nothing. Refused while the
    /// repository has a finished worktree that can be removed or a record without a folder (`sounding worktrees
    /// --finish` removes them), three open, or a branch of that name here or on the remote.
    /// With `--done`, its end: the folder goes when nothing in it is uncommitted, the branch when the base holds it.
    /// Every workstream is opened with an estimate of how long it will take (`--estimate 90m`, `2h`, `1d`): asked
    /// on the terminal when absent, refused before anything is made when nobody can be asked. The estimate is kept
    /// in the register (`sounding workstreams`) with its owner (`--owner`, else `SOUNDING_OWNER`, else `USERNAME`);
    /// `--done` and `--deliver` close it. Once it is overdue, every `feature`, `worktrees` and `janitor` of that
    /// repository prints a `reclamo:` line on stderr.
    /// With `--deliver`, the end of it in one command: the pull request of the pushed branch (`<kind>/<name>`) is
    /// opened (or the open one reused), with `--merge` merged, the base checkout brought up to date and indexed
    /// again, then what `--done` does. Nothing is pushed.
    Feature {
        name: String,
        /// The repository: a folder, `<org>/<repo>` or a repository name; the current folder's by default.
        #[arg(long)]
        repo: Option<String>,
        /// Start from this branch or commit instead of the base branch.
        #[arg(long)]
        from: Option<String>,
        #[arg(long)]
        done: bool,
        /// Deliver the feature: open or reuse its pull request, then `--done` (see above).
        #[arg(long, conflicts_with_all = ["done", "check"])]
        deliver: bool,
        /// With `--deliver`: merge the pull request (a merge commit where the repository allows one, else squash, else rebase) and update the base checkout.
        #[arg(long, requires = "deliver")]
        merge: bool,
        /// claude, codex or none.
        #[arg(long)]
        harness: Option<String>,
        /// The kind of branch, its prefix: feat, fix, chore, docs, refactor, test or perf. Without it, the kind of the
        /// branch `<kind>/<name>` that already exists here or on origin (refused when several do), else feat.
        #[arg(long)]
        kind: Option<String>,
        /// Only ask: says whether the branch may be made now and what would be made, and makes nothing. Exit code 1
        /// when it may not.
        #[arg(long, conflicts_with = "done")]
        check: bool,
        /// How long you estimate this workstream will take: `<n>m`, `<n>h` or `<n>d`. Asked when absent.
        #[arg(long)]
        estimate: Option<String>,
        /// Who owns the workstream; else `SOUNDING_OWNER`, else `USERNAME`.
        #[arg(long)]
        owner: Option<String>,
    },
    /// The open workstreams: repository, branch, owner, estimate, time elapsed, and whether it is overdue.
    Workstreams {
        /// Only this repository (a folder, `<org>/<repo>` or a name).
        #[arg(long, conflicts_with = "all")]
        repo: Option<String>,
        /// Old: it does nothing, every repository is listed when there is no `--repo`.
        #[arg(long)]
        all: bool,
        #[arg(long)]
        json: bool,
    },
    /// Repositories as `gh repo` handles them, each one in its place `<destination>\<org>\<repo>`.
    Repo {
        #[command(subcommand)]
        cmd: RepoCmd,
    },
    /// Add the public repositories of a GitHub organization to the configured local destination.
    Org {
        #[command(subcommand)]
        cmd: OrgCmd,
    },
    /// The local evidence store: records acquired from email, chat, meetings, Jira and the like, kept as they arrived,
    /// validated against the shared contract `acquisition/1`, never twice, a changed item as a new version.
    Evidence {
        #[command(subcommand)]
        cmd: EvidenceCmd,
    },
    /// The person's own values, kept in their index and never in the product's code: `owner-without-origin` (the
    /// account Organizar puts a repository with no origin under), `client-names` (comma-separated names that mark
    /// a repository as a client's) and `destination` (the one place of every repository, `<destination>\<org>\<repo>`).
    /// With no value it prints the current one; an empty value removes it.
    Setting {
        /// `owner-without-origin`, `client-names` or `destination`.
        key: String,
        value: Option<String>,
    },
    /// The claude and codex sessions you keep, each with its name and folder: listed with which ones are open now,
    /// and opened from a menu, one Windows Terminal tab each, continuing its last conversation. Without a
    /// subcommand it lists them.
    Sessions {
        #[command(subcommand)]
        cmd: Option<SessionsCmd>,
    },
    /// The worktrees of a repository: branch, state (`abierto`, `terminado`: nothing uncommitted and the branch on its
    /// remote, `sin carpeta`, or `resto vacío`: an empty folder left by a removal that failed half way, never counted
    /// as open and removed with its record by `--finish`), uncommitted files, whether the base holds it. `--all`: those of every repository
    /// under the home, with the totals. `--finish` removes the finished ones and the records without a folder (of
    /// one repository, or of all with `--all`); an open one is never touched and the branches stay. A worktree
    /// exists only while its feature is worked on: `sounding feature` refuses a new one while a finished one stays.
    /// `worktrees remove <name>` removes one.
    #[command(args_conflicts_with_subcommands = true)]
    Worktrees {
        #[arg(long, conflicts_with = "all")]
        repo: Option<String>,
        #[arg(long)]
        all: bool,
        #[arg(long)]
        finish: bool,
        #[arg(long)]
        json: bool,
        #[command(subcommand)]
        cmd: Option<WorktreesCmd>,
    },
    /// `worktrees remove` as it was written before: an old form ([`old_forms`]), not in the help.
    RemoveWorktree {
        /// The worktree's folder, its feature or its whole name.
        name: String,
        /// The repository it belongs to (a folder, `<org>/<repo>` or a name), when several have one of that name.
        #[arg(long)]
        repo: Option<String>,
    },
    /// The branches and worktrees a repository has piled up: those the base holds, those its remote holds in full, those
    /// whose remote branch is gone, those left untouched, the recent ones, the copies Organizar brought, the worktrees
    /// whose folder or record is gone. `--all`: every repository under the home, most first. `--sweep` deletes the
    /// branches the base holds that no worktree has checked out and the worktree records that point nowhere; with it,
    /// `--pushed` also deletes the branches whose commits their remote holds in full, `--gone` those whose remote branch
    /// is gone, `--stale` those untouched for `--stale-days` (these three delete commits the base does not hold: name
    /// only the classes you mean; they are skipped in a repository with no `origin/HEAD`, `main` or `master`, and a
    /// branch under `archive/`, `wip/`, `backup/` or `snapshot/` is never deleted as one of them). Never the base, `main`, a branch checked out anywhere or `copia/*`. Every deleted
    /// branch's tip is written first to `.git\sounding-janitor.log` (`git branch <name> <tip>` brings it back).
    /// `--rename-master` renames `master` to `main` where `main` does not exist, its tip written to the same log first.
    /// With several `--repo`, as with `--all`, a repository that fails is named in the answer and the others go on.
    /// With one repository a sweep that fails is named in the answer too, beside what the call already did there, and
    /// the exit code is 1.
    ///
    /// Besides the classes, in this order within one call: `--trunk <branch>` makes `main` at that branch's tip where no
    /// `main` exists (one `--repo`); `--sync-main` moves `main` to `origin/main` when `main` is behind it; `--adopt` puts
    /// the main checkout on `main` when its branch holds `main` (or `main` holds it, with a clean tree); `--worktrees`
    /// (with `--sweep`) removes the linked worktrees whose work is finished; `--branch <name>` (with `--sweep`, one
    /// `--repo`, repeatable) deletes exactly those local branches whatever their class, never the base, `main`, a branch
    /// checked out anywhere or `copia/*`. Each of these writes its line to `.git\sounding-janitor.log` first and says why
    /// when it refuses.
    Janitor {
        /// A repository (path, `<org>/<repo>` or name); repeatable.
        #[arg(long, conflicts_with = "all")]
        repo: Vec<String>,
        #[arg(long)]
        all: bool,
        /// Create `main` at the tip of this branch where the repository has no local `main`. One `--repo`.
        #[arg(long)]
        trunk: Option<String>,
        /// Move local `main` to `origin/main` when `main` is a strict ancestor of it (`origin` is fetched first).
        #[arg(long)]
        sync_main: bool,
        /// Put the main checkout on `main`: `main` moves up to the branch the checkout is on when it holds `main`
        /// (uncommitted files stay as they are), or the checkout moves to `main` when `main` holds that branch and the
        /// tree is clean.
        #[arg(long)]
        adopt: bool,
        /// With `--sweep`: remove the clean, unlocked linked worktrees on a branch the base holds, or named by `--branch`,
        /// or pushed/gone with `--pushed`/`--gone`; the branch is left to the sweep of the same call.
        #[arg(long, requires = "sweep")]
        worktrees: bool,
        /// With `--sweep` and one `--repo`: delete exactly this local branch whatever its class (repeatable).
        #[arg(long, requires = "sweep")]
        branch: Vec<String>,
        /// A branch the base does not hold is old after this many days without a commit.
        #[arg(long, default_value_t = 90)]
        stale_days: i64,
        #[arg(long)]
        sweep: bool,
        /// With `--sweep`: also delete the branches whose commits their remote branch holds in full.
        #[arg(long, requires = "sweep")]
        pushed: bool,
        /// With `--sweep`: also delete the branches whose remote branch no longer exists.
        #[arg(long, requires = "sweep")]
        gone: bool,
        /// With `--sweep`: also delete the branches untouched for `--stale-days` that the base does not hold.
        #[arg(long, requires = "sweep")]
        stale: bool,
        /// With `--sweep`: before a local branch whose commits the base does not hold is deleted (`--pushed`, `--gone`,
        /// `--stale`, `--branch`), keep its tip as the tag `archive/<branch>`; the branch goes only once the tag is
        /// read back on that commit. A branch the base holds gets no tag.
        #[arg(long, requires = "sweep")]
        archive: bool,
        /// Rename `master` to `main` where there is no `main` and no worktree has `master` checked out.
        #[arg(long)]
        rename_master: bool,
        /// Read the remote instead of the local clones (read only): for each `--repo <owner/name>` or every
        /// repository of `--org`, the open pull requests and the branches besides the default one, each classed
        /// (already in the base, with a pull request, with work and no pull request, no history in common, and on a
        /// fork: the upstream's or its own). Through the GitHub CLI.
        #[arg(long, conflicts_with_all = ["all", "trunk", "sync_main", "adopt", "stale_days", "sweep", "rename_master"])]
        remote: bool,
        /// With `--remote`: every repository of this owner that is not archived (repeatable).
        #[arg(long, requires = "remote")]
        org: Vec<String>,
        /// With `--remote`: act on it (operator's rule, 2026-12-04: only the default branch stays, no work lost). Each
        /// tip is written to `%LOCALAPPDATA%\Sounding\remote-janitor.log` first. A branch with work and no pull request
        /// gets one; a pull request is merged (the method the repository allows, its branch deleted, the pull requests stacked on it moved
        /// to the default branch first) only when GitHub can merge it, its checks passed and the leak scan of its diff
        /// is clean, and it is neither a draft nor a `copia/` one; any other is left open and listed with its reason. A branch the
        /// default branch holds is deleted; one with no history in common is kept as a tag `archive/<name>`. On a fork
        /// no pull request is ever opened: its own branches become tags and the upstream's are deleted.
        #[arg(long, requires = "remote")]
        apply: bool,
        #[arg(long)]
        json: bool,
    },
    /// Merge the open pull requests that merge without conflict, repository by repository, and clean up. Without
    /// `--apply` it only prints one line per pull request: `fusionar` or `deja` with the reason (held by `--skip`, head
    /// already in the base, draft, from a fork, aimed at another branch, in conflict, mergeability not computed yet,
    /// checks failing or running). The base is the default branch GitHub reports, not the clone's `origin/HEAD`. With
    /// `--apply` it merges the `fusionar` ones (never marking a draft ready; a merge GitHub refuses is printed with its
    /// reason and the run goes on), brings the base checkout up to date and sweeps the local branches the base holds and
    /// the finished worktrees. It never deletes a remote branch or a branch the base does not hold. `--all`: every
    /// repository under the home; one that fails is printed and the next one goes on.
    Land {
        /// A repository (path, `<org>/<repo>` or name); repeatable. Without it, the repository of the current folder.
        #[arg(long, conflicts_with = "all")]
        repo: Vec<String>,
        #[arg(long)]
        all: bool,
        /// Merge for real (without it nothing is written).
        #[arg(long)]
        apply: bool,
        /// A pull request number to leave alone (repeatable, or comma separated).
        #[arg(long, value_delimiter = ',')]
        skip: Vec<u64>,
        #[arg(long)]
        json: bool,
    },
    /// Projects that hold the same code under other names: every indexed repository's files reduced to a fingerprint
    /// of their contents, the pairs sharing at least `--min` of it grouped, with what each group suggests. Copies of one
    /// history (Organizar's) are left out unless `--include-copies`. Reads the index only; the whole report is also
    /// written next to the index as `synergy.json`.
    ///
    /// With `--between`, the lines the repositories named have in common instead, not only whole files.
    Synergy {
        /// The least share of contents in common, 0 to 1.
        #[arg(long, default_value_t = 0.5)]
        min: f64,
        #[arg(long)]
        include_copies: bool,
        /// Groups printed (the JSON file holds them all).
        #[arg(long, default_value_t = 30)]
        limit: usize,
        /// Two or more repositories (name, `<org>/<name>` or folder): how many lines each holds alone, and how many
        /// each pair and all of them have in common. Lines with a letter or a digit, from the commit the index holds;
        /// lock files are counted apart. Reads the repositories; writes no file.
        #[arg(
            long,
            value_name = "REPO",
            num_args = 2..,
            conflicts_with_all = ["min", "include_copies", "limit"]
        )]
        between: Vec<String>,
        #[arg(long)]
        json: bool,
    },
    /// Sounding's plugin for Claude Code and Codex: `install` writes it under your home and registers it, `uninstall`
    /// deregisters it and removes it, `status` and `doctor` read where it stands, `package --out <dir>` writes the tree
    /// to register by hand. Without `--host`, every harness installed here.
    Plugin {
        /// install, uninstall, status, doctor or package.
        action: String,
        /// claude, codex or all.
        #[arg(long)]
        host: Option<String>,
        #[arg(long)]
        out: Option<PathBuf>,
        #[arg(long)]
        json: bool,
    },
    /// Whether what Sounding needs here answers: the index, git, GitHub, Lumi's platform and key, the notary and the
    /// plugins, each with what to do when it does not. Exits with an error when one fails.
    Doctor {
        #[arg(long)]
        json: bool,
    },
    /// Whether a new terminal finds this program: says if its folder is in your PATH and which `sounding` is found
    /// first. The installer runs `--add` and the uninstaller `--remove`; every other entry of the PATH stays as it is.
    Path {
        /// Add this program's folder to your PATH, once.
        #[arg(long, conflicts_with = "remove")]
        add: bool,
        /// Take this program's folder out of your PATH.
        #[arg(long)]
        remove: bool,
    },
    /// Sounding in front of GitHub's `gh`: a new terminal's `gh` is a copy of this program that runs the original as
    /// typed and notes the call (the command and the names of its options, never a value).
    Shims {
        #[command(subcommand)]
        cmd: ShimsCmd,
    },
    /// The compile turns of this machine: one queue for every session, shared with `quilate build`.
    Build {
        #[command(subcommand)]
        cmd: build::BuildCmd,
    },
    /// The notary: a session hands in its plan before it changes anything, and Sounding writes down what it does.
    Notary {
        #[command(subcommand)]
        cmd: NotaryCmd,
    },
    /// List indexed repositories.
    Repos,
    /// Search indexed repository names, file paths and commit messages.
    Search { query: String },
    /// A question in plain words, answered from the code: `sounding ask "qué aplicaciones usan base64 o en qué
    /// partes se hace encoding"` takes the terms the question asks about (`base64`, `encoding`; text between
    /// quotes is kept whole) and names every project under the home that holds each one. The terms are printed
    /// first; `--term` replaces them. It answers from the index of strings (`sounding strings`): the files whose
    /// content holds the term as a whole word (`base64` is also found inside `base64Encode`), by project, with
    /// their paths. With `--scan`, or while that index is empty, it reads the HEAD of every repository instead and
    /// looks for the term as a literal: lines, files and `path:line`.
    Ask {
        question: String,
        /// Look for exactly this instead of the question's own terms; repeat for several.
        #[arg(long = "term", value_name = "TEXT")]
        terms: Vec<String>,
        /// Only this organization.
        #[arg(long)]
        org: Option<String>,
        /// The home folder for this run only.
        #[arg(long)]
        home: Option<PathBuf>,
        /// Places listed per project and term.
        #[arg(long, default_value_t = 3)]
        locations: usize,
        /// Upper and lower case differ (with `--scan`; the index of strings does not keep the case).
        #[arg(long)]
        case_sensitive: bool,
        /// Read the repositories instead of the index of strings.
        #[arg(long)]
        scan: bool,
        /// Every repository the index holds, not only the projects under the home; one outside it is named by its
        /// folder. From the index of strings only.
        #[arg(long, conflicts_with_all = ["scan", "org"])]
        all: bool,
        #[arg(long)]
        json: bool,
    },
    /// The index of strings: for every project under the home, stores the words of each file content the index
    /// does not hold yet, beside the path the index already keeps for it, so `sounding ask` answers from the index.
    /// A content shared by several files, copies or submodules is read once; a run that stops is continued by the
    /// next. Binary files and files over 1 MiB are left out. Reads the repositories the index names; writes only the
    /// index. `sounding scan` and `sounding repo rescan` do the same for what they read (`scan --from-almanac`
    /// does not), so this command is for an index
    /// made before it existed, or a run that was stopped.
    Strings {
        /// Only this organization.
        #[arg(long)]
        org: Option<String>,
        /// Every repository the index holds, not only the projects under the home.
        #[arg(long, conflicts_with = "org")]
        all: bool,
        /// The home folder for this run only.
        #[arg(long)]
        home: Option<PathBuf>,
        #[arg(long)]
        json: bool,
    },
    /// Organizar: which copies of a project there are, where each would go, and bringing them there.
    Organize {
        #[command(subcommand)]
        cmd: OrganizeCmd,
    },
    /// The same ten written at the root, as they were before `organize`: old forms ([`old_forms`]), not in the help.
    #[command(flatten)]
    Organizing(OrganizeCmd),
    /// The six reads of [`RepoReadCmd`] written at the root, as they were before `repo`: old forms, not in the help.
    #[command(flatten)]
    Reading(RepoReadCmd),
}

#[derive(Subcommand)]
enum AppCmd {
    /// Verify and run a local NSIS setup executable. Existing app data is backed up first.
    Install {
        /// The signed setup executable and its adjacent `.sig` file.
        #[arg(long, value_name = "SETUP_EXE")]
        from: PathBuf,
    },
}

#[derive(Subcommand)]
enum WorktreesCmd {
    /// Remove one worktree by its name, only when its work is committed and its remote or its base holds it. The
    /// branch stays.
    Remove {
        /// The worktree's folder, its feature or its whole name.
        name: String,
        /// The repository it belongs to (a folder, `<org>/<repo>` or a name), when several have one of that name.
        #[arg(long)]
        repo: Option<String>,
    },
}

#[derive(Subcommand)]
enum SessionsCmd {
    /// The saved sessions: position, name, harness, whether it is open now, folder.
    List {
        #[arg(long)]
        json: bool,
    },
    /// Saves a session, or replaces the one of the same name.
    Add {
        /// The tab's title and, for claude, the name other sessions address it by.
        name: String,
        /// The folder it opens in; the current one by default.
        #[arg(long, default_value = ".")]
        dir: PathBuf,
        /// claude or codex.
        #[arg(long, default_value = "claude")]
        harness: String,
        /// Your own arguments for the harness, after `--`.
        #[arg(last = true)]
        args: Vec<String>,
    },
    /// Takes a session off the list; its folder and its conversation are not touched.
    Remove { name: String },
    /// Opens sessions, one terminal tab each. Without names it shows the menu.
    Open {
        names: Vec<String>,
        /// Every saved session.
        #[arg(long, conflicts_with = "names")]
        all: bool,
        /// Also one that is already open.
        #[arg(long)]
        force: bool,
        /// Print the commands and open nothing.
        #[arg(long)]
        dry_run: bool,
        /// The shell the tab runs the harness in: powershell or cmd. It stays open when the harness ends.
        #[arg(long, default_value = "powershell")]
        shell: String,
    },
    /// After a restart: the saved sessions, with [x] on those seen open in the hours before the machine started;
    /// Enter opens the marked ones, `n` none, numbers only those. Every `sounding sessions` command records which
    /// sessions are open, so the marks are as fresh as the last one run before the restart.
    Restore {
        /// Open the marked ones without asking.
        #[arg(long)]
        yes: bool,
        /// Print the commands and open nothing.
        #[arg(long)]
        dry_run: bool,
        /// How many hours before the start a session may have been seen open and still be marked.
        #[arg(long, default_value_t = 24)]
        hours: u64,
        /// The shell the tab runs the harness in: powershell or cmd.
        #[arg(long, default_value = "powershell")]
        shell: String,
    },
    /// Records which saved sessions are open now and prints nothing; for a hook that runs at each session start.
    Seen,
}

/// What Sounding reads of one indexed repository. It is named by its folder, by `<org>/<repo>` or by its name
/// ([`named_repo`]).
#[derive(Subcommand)]
enum RepoReadCmd {
    /// Refresh all indexed repositories, or one: its folder, `<org>/<repo>` or its name.
    Rescan {
        #[arg(long)]
        repo: Option<String>,
    },
    /// Commits of an indexed repository, newest first.
    Log {
        repo: String,
        #[arg(short = 'n', long, default_value_t = 20)]
        limit: i64,
        #[arg(long, default_value_t = 0)]
        offset: i64,
        /// Print only full commit ids.
        #[arg(long)]
        oids: bool,
    },
    /// Files of the indexed HEAD tree.
    Files { repo: String },
    /// Branches and tags of an indexed repository.
    Refs { repo: String },
    /// Uncommitted changes against HEAD, untracked files included, as
    /// `added<TAB>removed<TAB>path` (`-` for binary); read from git, not the index.
    Status { repo: String },
    /// Changes a commit introduced against its first parent (read from git, not the index).
    Diff {
        repo: String,
        commit: String,
        /// Print `added<TAB>removed<TAB>path` per file, like `git diff-tree --numstat`.
        #[arg(long)]
        numstat: bool,
    },
}

#[derive(Subcommand)]
enum RepoCmd {
    #[command(flatten)]
    Read(RepoReadCmd),
    /// The repositories of an account on GitHub (yours by default), each with where it is on this machine.
    List {
        owner: Option<String>,
        #[arg(long, default_value_t = 100)]
        limit: usize,
        #[arg(long)]
        json: bool,
    },
    /// Clones a repository (`owner/name`, a URL, or a name of yours) into `<destination>\<org>\<repo>`, a fork with
    /// its `upstream`, and indexes it. One the index already holds on disk is not cloned again: where it is is said.
    Clone {
        repo: String,
        /// The destination for this run; the setting `destination` otherwise.
        #[arg(long, value_parser = folder_arg)]
        dest: Option<PathBuf>,
    },
    /// Moves a repository (`org/repo`) to another organization in one command: transfers it on GitHub, renames its
    /// folder to `<folder>\<new org>\<repo>`, points `origin` at the new address, re-indexes it and re-points the
    /// saved sessions in its folder. Refuses with uncommitted files, a linked worktree, or a taken target folder.
    Move {
        repo: String,
        /// The organization that receives it.
        #[arg(long)]
        to: String,
        /// The copy to move, when the project has several on this machine: its folder, one of the project's copies.
        /// Without it the canonical copy moves, the one `sounding organize duplicates` names. The other copies are not moved
        /// or changed: the answer gives, for each, the `git remote set-url` command its `origin` needs.
        #[arg(long, value_name = "FOLDER")]
        from: Option<PathBuf>,
        /// Say what would be done and change nothing.
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Subcommand)]
enum OrgCmd {
    /// Clone and index every public repository in an organization; existing paths are never overwritten.
    Add { organization: String },
}

#[derive(Subcommand)]
enum EvidenceCmd {
    /// Validate one evidence record (`acquisition/1` JSON) and store it; a refused record is kept with its reason.
    Import {
        /// The record's JSON file.
        file: PathBuf,
        /// The hand-off folder the acquirer named, for a record that carries an artifact.
        #[arg(long)]
        handoff: Option<PathBuf>,
    },
    /// The stored records, newest acquisition first.
    List,
    /// The records refused, with their reasons, newest first.
    Rejections,
    /// The records of a time window, oldest first, newest version of each item only: `24h`, `7d`, `30d`, or
    /// `<from>..<to>` (RFC 3339 instants or dates). By event time unless `--acquired`.
    Timeline {
        window: String,
        /// Bound the time of capture instead of the time the thing happened.
        #[arg(long)]
        acquired: bool,
        /// Only one source (`gmail`, `jira`, …).
        #[arg(long)]
        source: Option<String>,
    },
    /// Record a relation between two nodes written `<kind>:<key>` (`jira_issue:PAY-100`, `evidence:<id>`). With
    /// `--evidence <id>` (repeatable) it rests on stored records; otherwise `--inferred "<why>"` is required.
    Relate {
        from: String,
        /// originates_from, documents, implements, contradicts, depends_on, affects, validates, supersedes, blocks,
        /// has_evidence.
        kind: String,
        to: String,
        #[arg(long = "evidence")]
        support: Vec<String>,
        #[arg(long, conflicts_with = "support")]
        inferred: Option<String>,
    },
    /// Every relation touching a node `<kind>:<key>`, marked evidence or inferred, with its records or its reason.
    Relations { node: String },
    /// What the evidence says is missing between a mandate's requirements, Jira and the repositories (requirements
    /// with no story, stories with no business evidence or no repository, contradictions), each with its records, and
    /// the subtasks it proposes. Proposals are text: nothing is written to Jira.
    Gaps,
    /// Ask Motus for evidence: the request (`acquisition/1` JSON) goes to `motus mcp stdio` as `sounding`, the
    /// records it kept are stored here, and Motus is told they were delivered. Sounding never drives the desktop.
    Acquire {
        /// The request's JSON file.
        request: PathBuf,
        /// The motus program (default: `motus` on the PATH).
        #[arg(long, default_value = "motus")]
        motus: PathBuf,
        /// Motus's data folder (`MOTUS_HOME`), for a test run; by default Motus uses its own.
        #[arg(long)]
        motus_home: Option<PathBuf>,
        /// Minutes to wait for the execution to end.
        #[arg(long, default_value_t = 30)]
        minutes: u64,
    },
}

/// `<kind>:<key>`; the key may itself hold colons.
fn evidence_node(text: &str) -> Result<evidence::Node> {
    match text.split_once(':') {
        Some((k, v)) if !k.is_empty() && !v.is_empty() => Ok(evidence::Node::new(k, v)),
        _ => anyhow::bail!(
            "«{text}»: escribe el nodo como <tipo>:<clave>, por ejemplo jira_issue:PAY-100"
        ),
    }
}

/// The evidence store beside the index: `<index folder>\evidence\`.
fn evidence_dir(db: &Path) -> PathBuf {
    db.parent()
        .unwrap_or_else(|| Path::new("."))
        .join("evidence")
}

fn open_index(db: &Path) -> Result<Index> {
    if let Some(parent) = db.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("creating {}", parent.display()))?;
    }
    Index::open(db).with_context(|| format!("opening index {}", db.display()))
}

/// The lines `sounding ask` prints before any content match ([`ask::files_named`]): for each asked term that can be
/// a file's name, the indexed files of that name ([`Index::files_by_name`]), as `<repository>\<path>`, the nearest
/// repository first ([`ask::nearness`]) and inside it the file nearest its root.
fn files_named_in_index(idx: &Index, asked: &ask::Ask<'_>, home: &Path) -> Result<Vec<String>> {
    let terms = ask::asked_terms(asked)?;
    let names = ask::name_terms(&terms);
    if names.is_empty() {
        return Ok(Vec::new());
    }
    let here = asked_from();
    let home = home.to_string_lossy();
    let roots: std::collections::HashMap<i64, (ask::Nearness, String)> = idx
        .repositories()?
        .into_iter()
        .map(|r| {
            let near = ask::nearness(&r.root, r.origin_key.as_deref(), &home, &here);
            (r.id, (near, r.root))
        })
        .collect();
    let mut found = Vec::new();
    for name in names {
        for (repo, path) in idx.files_by_name(name)? {
            if let Some((near, root)) = roots.get(&repo) {
                let depth = path.matches('/').count();
                let path = path.replace('/', std::path::MAIN_SEPARATOR_STR);
                found.push((
                    *near,
                    depth,
                    format!("{root}{}{path}", std::path::MAIN_SEPARATOR),
                ));
            }
        }
    }
    found.sort();
    found.dedup();
    let paths: Vec<String> = found.into_iter().map(|(_, _, path)| path).collect();
    Ok(ask::files_named(&terms, &paths))
}

/// The roots of the repository the command runs in: its folder and, in a linked worktree, its main checkout. Empty
/// outside a repository.
fn asked_from() -> Vec<String> {
    let Ok(repo) = std::env::current_dir().and_then(|dir| {
        git2::Repository::discover(dir).map_err(|e| std::io::Error::other(e.to_string()))
    }) else {
        return Vec::new();
    };
    [repo.workdir(), repo.commondir().parent()]
        .into_iter()
        .flatten()
        .map(|p| p.to_string_lossy().into_owned())
        .collect()
}

/// After a scan or a rescan: the words of the file contents it brought go into the index of strings, so `sounding
/// ask` sees them without a second command.
fn strings_after(idx: &mut Index, db: &Path, scope: strings::Scope<'_>) -> Result<()> {
    let home = newproject::home(db, None).ok();
    let done = strings::index(idx, home.as_deref(), scope, |_, _| {})?;
    println!(
        "índice de strings: {} contenidos nuevos, {} con palabras en total",
        done.read, done.total_read
    );
    for u in &done.unreadable {
        println!("índice de strings: no se pudo leer {u}");
    }
    Ok(())
}

fn repo_id(idx: &Index, repo: &Path) -> Result<i64> {
    let root = git::canonical_root(repo)?;
    Ok(idx.repository_id(&root.to_string_lossy())?)
}

/// A folder given to Organizar. The journal and the index compare folders by their text, so a relative one is made
/// absolute (BUG-187) and an absolute one stays exactly as typed.
fn folder_arg(s: &str) -> std::result::Result<PathBuf, String> {
    if s.is_empty() {
        return Err("la ruta de la carpeta está vacía".to_owned());
    }
    let path = Path::new(s);
    if path.is_absolute() {
        return Ok(path.to_path_buf());
    }
    std::path::absolute(path).map_err(|e| format!("«{s}» no se puede leer como carpeta: {e}"))
}

/// `--shard I/N`: part `I` (from 0) of `N`.
fn parse_shard(s: &str) -> std::result::Result<(u64, u64), String> {
    let (i, n) = s.split_once('/').ok_or("usa I/N, por ejemplo 0/4")?;
    let i: u64 = i.trim().parse().map_err(|_| "I no es un número")?;
    let n: u64 = n.trim().parse().map_err(|_| "N no es un número")?;
    if n == 0 || i >= n {
        return Err(format!("{i}/{n}: hace falta 0 <= I < N"));
    }
    Ok((i, n))
}

fn short(id: &str) -> &str {
    id.get(..10).unwrap_or(id)
}

/// The search depth `discover` gets for the `--depth` the person typed: 0 is no limit.
fn scan_depth(depth: usize) -> usize {
    if depth == 0 { usize::MAX } else { depth }
}

/// What one repository of a scan came to.
pub enum RepoEvent<'a> {
    /// The search for repositories under this folder starts (before `git::discover`, which reports nothing itself).
    Searching(&'a Path),
    /// The search ended with this many repositories.
    Found(usize),
    /// One repository was read: `(done, total, root)`, `done` counting from 1.
    Reading(usize, usize, &'a Path),
    Indexed(&'a domain::RepoSnapshot),
    /// A folder with a `.git` that could not be read: recorded in the index with its state, not imported.
    Unreadable(&'a Path, &'a domain::Unreadable),
    /// Read or saved wrongly for a reason that is not a state of the `.git`.
    Failed(&'a Path, String),
    /// An index row whose folder no longer holds a repository was removed (see [`prune_gone_under`]).
    Pruned(&'a str),
}

/// Removes the repository rows under `root` whose folder is gone ([`organize::folder_is_gone`]) or is there and no
/// longer holds a Git tree, and returns their roots. A folder the disk cannot be asked about (no permission, a drive
/// that is not connected) keeps its row (BUG-179). Rows of folders recorded as unreadable are left: they exist because a `.git` was there and their
/// state is the record `states` reports.
///
/// # Errors
/// Fails when the index cannot be read or written.
pub fn prune_gone_under(idx: &Index, root: &Path) -> Result<Vec<String>> {
    let prefix = root.to_string_lossy();
    let mut removed = Vec::new();
    for row in idx.repositories()? {
        if organize::is_under(&row.root, &prefix) && repository_is_gone(Path::new(&row.root)) {
            idx.remove_repository(row.id)?;
            removed.push(row.root);
        }
    }
    Ok(removed)
}

/// True only when the disk answers that `folder` holds no repository any more: it is not there
/// ([`organize::folder_is_gone`]), or it is there and [`organize::holds_git_tree`] says no of entries that could all
/// be asked about.
fn repository_is_gone(folder: &Path) -> bool {
    match folder.try_exists() {
        Ok(true) => !organize::holds_git_tree(folder) && git_entries_answer(folder),
        _ => organize::folder_is_gone(folder),
    }
}

/// Whether the disk says «there» or «not there» for every entry [`organize::holds_git_tree`] looks at: its `no` for
/// an entry that cannot be asked about says nothing about the folder.
fn git_entries_answer(folder: &Path) -> bool {
    [".git", "HEAD", "objects", "refs"].iter().all(|name| {
        match std::fs::metadata(folder.join(name)) {
            Ok(_) => true,
            Err(e) => matches!(
                e.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
            ),
        }
    })
}

/// What an intake does to the index rows of one source: a source that was deleted (`Moved`) loses its rows (`rows`
/// is the index as it was before the intake); with `delete`, a source that could not be removed (`Copied`) goes
/// through [`prune_gone_under`], so its rows go when the folder no longer holds a repository and stay when it
/// still does. Returns the roots removed.
fn settle_source_rows(
    idx: &Index,
    rows: &[index::RepositoryRow],
    source: &str,
    outcome: organize::Carried,
    delete: bool,
) -> Result<Vec<String>> {
    match outcome {
        organize::Carried::Moved => {
            let mut removed = Vec::new();
            for r in rows.iter().filter(|r| organize::is_under(&r.root, source)) {
                idx.remove_repository(r.id)?;
                removed.push(r.root.clone());
            }
            Ok(removed)
        }
        organize::Carried::Copied if delete => prune_gone_under(idx, Path::new(source)),
        _ => Ok(Vec::new()),
    }
}

/// The line that names a row removed by [`prune_gone_under`].
#[must_use]
pub fn pruned_line(root: &str) -> String {
    format!("fuera del índice: {root} (ya no hay un repositorio en la carpeta)")
}

/// The line under a scanned repository whose history stops at `points` commits whose parent is not there.
#[must_use]
pub fn cut_history_line(points: usize) -> String {
    let word = if points == 1 { "punto" } else { "puntos" };
    format!("      su historia se corta en {points} {word}: falta la anterior")
}

/// The repository (its main folder) of the one worktree `name` means: `given` when it is one, else the only one that
/// has a worktree of that name among the indexed repositories under `home` and those of an indexed worktree whose
/// folder ends in it; when none under `home` has it, the others are asked too. Asking every repository of a slow disk took
/// minutes (BUG-222).
///
/// # Errors
/// `given` has no such worktree; or none, or more than one, of the repositories asked has it.
fn worktree_owner(
    idx: &Index,
    home: Option<&Path>,
    name: &str,
    given: Option<PathBuf>,
) -> Result<PathBuf> {
    if let Some(root) = given {
        return owners_among(std::slice::from_ref(&root), name)?
            .pop()
            .with_context(|| format!("{} no tiene un worktree «{name}»", root.display()));
    }
    let (first, rest): (Vec<_>, Vec<_>) = idx.repositories()?.into_iter().partition(|r| {
        let root = Path::new(&r.root);
        home.is_some_and(|h| workspace::is_under(root, h))
            || (r.linked_worktree == Some(true)
                && root
                    .file_name()
                    .is_some_and(|f| f.to_string_lossy().ends_with(name)))
    });
    let roots = |rows: Vec<index::RepositoryRow>| -> Vec<PathBuf> {
        rows.into_iter()
            .map(|r| PathBuf::from(r.root))
            .filter(|r| {
                let git = r.join(".git");
                git.join("worktrees").is_dir() || git.is_file()
            })
            .collect()
    };
    let mut owners = owners_among(&roots(first), name)?;
    let at_home = |o: &PathBuf| home.is_some_and(|h| workspace::is_under(o, h));
    if !owners.iter().any(at_home) && !rest.is_empty() {
        eprintln!(
            "«{name}» no está en la carpeta principal: lo busco en los otros {} repositorios",
            rest.len()
        );
        for o in owners_among(&roots(rest), name)? {
            if !owners.contains(&o) {
                owners.push(o);
            }
        }
    }
    match owners.as_slice() {
        [owner] => Ok(owner.clone()),
        [] => anyhow::bail!("ningún repositorio del índice tiene un worktree «{name}»"),
        several => {
            let several: Vec<String> = several.iter().map(|p| p.display().to_string()).collect();
            anyhow::bail!(
                "varios repositorios tienen un worktree «{name}»: {}; di cuál con --repo",
                several.join(", ")
            )
        }
    }
}

/// The main folders of the repositories at `roots` that have a worktree `name`, each once.
fn owners_among(roots: &[PathBuf], name: &str) -> Result<Vec<PathBuf>> {
    let mut asked = std::collections::BTreeSet::<PathBuf>::new();
    let mut owners = Vec::new();
    for path in roots {
        let Ok(repo) = project::worktree::main_repository(path) else {
            continue;
        };
        let Some(root) = repo.workdir().map(Path::to_path_buf) else {
            continue;
        };
        if asked.insert(root.clone()) && project::worktree::has_named(&repo, name)? {
            owners.push(root);
        }
    }
    Ok(owners)
}

/// `worktrees remove`: the one worktree `name` means, of `repo` when it is given.
fn remove_worktree(idx: &Index, db: &Path, name: &str, repo: Option<&str>) -> Result<()> {
    let home = newproject::home(db, None).ok();
    let given = repo
        .map(|r| workspace::resolve_repo_known(idx, home.as_deref(), Some(r)))
        .transpose()?;
    let owner = worktree_owner(idx, home.as_deref(), name, given)?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX));
    let folders = BeforeRemoval::read(
        idx,
        workspace::worktree_folders(idx, home.as_deref(), Some(&owner.to_string_lossy())),
    );
    // read before the act: afterwards the worktree is not listed and its local branch may be gone
    let before = workspace::removed_branch(idx, home.as_deref(), &owner, name);
    let result = project::janitor::finish_named(&owner, name, now);
    forget_removed_worktrees(idx, &folders);
    let result = result?;
    let removed = result.done.iter().any(|d| d.class == "worktree");
    for done in result.done {
        println!("quitado  {}  {}", done.class, done.what);
    }
    // BUG-81: a branch that is only pushed and has no pull request is said, after the removal
    if removed && let Some(before) = &before {
        let said = workspace::lines_after_removal(before, || {
            let origin = workspace::origin_url(&owner)?;
            Ok(Box::new(workspace::GithubForge::new(&origin)?))
        });
        for line in said {
            println!("{line}");
        }
    }
    for refused in result.refused {
        println!("conservado  {}  {}", refused.what, refused.reason);
    }
    Ok(())
}

/// What is read before a command removes worktree folders, for [`forget_removed_worktrees`] after it.
#[derive(Default)]
struct BeforeRemoval {
    /// The folders worktrees live in ([`workspace::worktree_folders`]).
    folders: Vec<PathBuf>,
    /// The saved sessions whose folder is there now.
    sessions: Vec<sessions::Saved>,
}

impl BeforeRemoval {
    fn read(idx: &Index, folders: Vec<PathBuf>) -> Self {
        let sessions = sessions::present_under(idx, &folders).unwrap_or_else(|e| {
            eprintln!("aviso: no se pudieron leer las sesiones guardadas: {e:#}");
            Vec::new()
        });
        Self { folders, sessions }
    }

    /// For a sweep of several repositories: the worktree folders of the home and of each of `repos`.
    fn of_repositories(idx: &Index, home: Option<&Path>, repos: &[String]) -> Self {
        let mut folders = workspace::worktree_folders(idx, home, None);
        for repo in repos {
            folders.extend(workspace::worktree_folders(idx, home, Some(repo)));
        }
        folders.sort();
        folders.dedup();
        Self::read(idx, folders)
    }
}

/// What a command that removes worktree folders does to the index once its act has returned (BUG-175): the rows
/// under each of `folders` (the folders worktrees live in, [`workspace::worktree_folders`]) whose folder no longer
/// holds a repository go, through [`prune_gone_under`]: any such row under them, not only that of the worktree just
/// removed; and each saved session whose folder went with the removal is dropped, said on stderr (BUG-219). Returns
/// the roots removed. A failure here is a warning on
/// stderr and never the command's failure: the removal it follows has already happened.
fn forget_removed_worktrees(idx: &Index, before: &BeforeRemoval) -> Vec<String> {
    match sessions::forget_gone(idx, &before.sessions) {
        Ok(names) => {
            for name in names {
                eprintln!("sesión guardada «{name}» quitada: su carpeta ya no existe");
            }
        }
        Err(e) => eprintln!(
            "aviso: no se pudieron quitar las sesiones guardadas de los worktrees quitados: {e:#}"
        ),
    }
    let mut removed = Vec::new();
    for folder in &before.folders {
        match prune_gone_under(idx, folder) {
            Ok(gone) => removed.extend(gone),
            Err(e) => eprintln!(
                "aviso: no se pudieron quitar del índice las filas de los worktrees quitados bajo {}: {e:#}",
                folder.display()
            ),
        }
    }
    removed
}

/// Starts the thread that says, every `interval` until `stop` is sent to (or its sender dropped), that the search of
/// `path` is still running: «la búsqueda sigue en <path> desde hace <s> s». `git::discover` is a walk with no
/// callback, so while it blocks this is the only sign of life (BUG-96). Join the handle after sending the stop.
pub fn spawn_search_timer<W>(
    interval: std::time::Duration,
    mut writer: W,
    path: PathBuf,
    stop: std::sync::mpsc::Receiver<()>,
) -> std::thread::JoinHandle<()>
where
    W: std::io::Write + Send + 'static,
{
    std::thread::spawn(move || {
        let started = std::time::Instant::now();
        // A message, or the sender dropped, is the stop; only a full interval with neither is a line.
        while let Err(std::sync::mpsc::RecvTimeoutError::Timeout) = stop.recv_timeout(interval) {
            let _ = writeln!(
                writer,
                "la búsqueda sigue en {} desde hace {} s",
                path.display(),
                started.elapsed().as_secs()
            );
            let _ = writer.flush();
        }
    })
}

/// The progress of a plan on stderr (BUG-113 a): each stage line when it starts, and «plan: <planned> de <total>
/// proyectos» at most once a second and once at the end.
fn plan_progress_printer() -> impl FnMut(organize::PlanProgress) {
    let mut last: Option<std::time::Instant> = None;
    move |step| match step {
        organize::PlanProgress::Checking(n) => eprintln!("plan: comprobando {n} carpetas"),
        organize::PlanProgress::ReadingHistories => eprintln!("plan: leyendo historias"),
        organize::PlanProgress::Planning(total) => {
            eprintln!("plan: planificando {total} proyectos")
        }
        organize::PlanProgress::Planned(planned, total) => {
            let due = last.is_none_or(|t| t.elapsed() >= std::time::Duration::from_secs(1));
            if due || planned == total {
                last = Some(std::time::Instant::now());
                eprintln!("plan: {planned} de {total} proyectos");
            }
        }
    }
}

/// The progress of a map on stderr (BUG-224): which folder is being read, at once and then at most once a second.
fn map_progress_printer() -> impl FnMut(git::SurveyStep<'_>) {
    let start = std::time::Instant::now();
    let mut last: Option<std::time::Instant> = None;
    move |step| {
        if last.is_none_or(|t| t.elapsed() >= std::time::Duration::from_secs(1)) {
            last = Some(std::time::Instant::now());
            eprintln!("{}", map_progress_line(&step, start.elapsed()));
        }
    }
}

fn map_progress_line(step: &git::SurveyStep<'_>, elapsed: std::time::Duration) -> String {
    format!(
        "mapa: {} de {} · {} · {} archivos, {} · {} s",
        step.number,
        step.total,
        step.entry
            .file_name()
            .unwrap_or(step.entry.as_os_str())
            .to_string_lossy(),
        step.files,
        human_bytes(step.bytes),
        elapsed.as_secs()
    )
}

/// The plan of everything indexed, or of what is under `under`, saying its progress on stderr.
fn plan_saying_progress(
    idx: &Index,
    dest: &Path,
    under: Option<&Path>,
) -> Result<organize::Plan, organize::OrganizeError> {
    let mut progress = plan_progress_printer();
    match under {
        Some(folder) => organize::plan_under_progress(idx, dest, folder, &mut progress),
        None => organize::plan_progress(idx, dest, &mut progress),
    }
}

/// The answer of `states` for a folder that is not on disk, before any category is computed (BUG-22): the line, or
/// `None` when the folder exists.
fn missing_folder_answer(idx: &Index, path: &Path) -> Result<Option<String>> {
    if path.exists() {
        return Ok(None);
    }
    let rows = organize::rows_under(idx, &path.to_string_lossy())?;
    Ok(Some(format!(
        "la carpeta no existe: {}; {rows} filas del índice bajo ella",
        path.display()
    )))
}

/// What a scan did, in counts.
#[derive(Debug, Default)]
pub struct ScanOutcome {
    pub found: usize,
    pub indexed: usize,
    /// Folders recorded with an unreadable state (see `organize::states`); not errors.
    pub unreadable: usize,
    /// `(root, error)` for each repository that failed for another reason.
    pub failed: Vec<(String, String)>,
    /// Roots whose rows were removed because the folder no longer holds a repository.
    pub pruned: Vec<String>,
}

/// Finds the repositories at or under `path` (`depth` 0 is no limit) and records each in `idx`: what `sounding scan`
/// does, and what Lumi's `add_folder` calls. Writes only the index; every repository is read, never written. A folder
/// whose `.git` cannot be opened is classified by [`git::diagnose`] and recorded, not counted as an error.
///
/// # Errors
/// Fails when `path` cannot be searched, or the index cannot be written.
pub fn scan_into(
    idx: &mut Index,
    path: &Path,
    depth: usize,
    limits: git::ScanLimits,
    on_repo: &mut dyn FnMut(RepoEvent<'_>),
) -> Result<ScanOutcome> {
    on_repo(RepoEvent::Searching(path));
    let roots = git::discover(path, scan_depth(depth))
        .with_context(|| format!("searching {}", path.display()))?;
    on_repo(RepoEvent::Found(roots.len()));
    let mut out = ScanOutcome {
        found: roots.len(),
        ..ScanOutcome::default()
    };
    let total = roots.len();
    let mut stored = Ok(());
    read_many(&roots, READERS, limits, &mut |done, root, read| {
        if stored.is_ok() {
            on_repo(RepoEvent::Reading(done, total, root));
            stored = store_read(idx, root, &read, &mut out);
            report_read(root, &read, on_repo);
        }
    });
    stored?;
    // After the walk and before the caller sees `found == 0`: a root left with no repository still loses its rows.
    for gone in prune_gone_under(idx, path)? {
        on_repo(RepoEvent::Pruned(&gone));
        out.pruned.push(gone);
    }
    Ok(out)
}

/// Repositories read at once by [`read_many`]. Operator, 2026-11-13: "no sé por qué lo está haciendo secuencial";
/// reading is git object IO per repository, independent between repositories, and only the index write is serial.
pub const READERS: usize = 6;

/// Reads `roots` with `threads` readers at once and hands each result to `on_read(done, root, read)` on the calling
/// thread, in the order they finish (`done` counts the results handed so far, from 1). The index is never touched
/// here, so the caller writes each result while the others are still being read.
pub fn read_many(
    roots: &[std::path::PathBuf],
    threads: usize,
    limits: git::ScanLimits,
    on_read: &mut dyn FnMut(usize, &Path, Read),
) {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let next = AtomicUsize::new(0);
    let (tx, rx) = std::sync::mpsc::channel::<(usize, Read)>();
    std::thread::scope(|s| {
        for _ in 0..threads.clamp(1, roots.len().max(1)) {
            let (tx, next) = (tx.clone(), &next);
            s.spawn(move || {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(root) = roots.get(i) else { break };
                    if tx.send((i, read_repo(root, limits))).is_err() {
                        break;
                    }
                }
            });
        }
        drop(tx);
        for (done, (i, read)) in rx.into_iter().enumerate() {
            on_read(done + 1, &roots[i], read);
        }
    });
}

/// What reading one repository gave, before anything is written.
pub enum Read {
    Snapshot(Box<domain::RepoSnapshot>),
    Unreadable(domain::Unreadable),
    Failed(String),
}

/// Reads one repository (read-only; the index is not touched, so a caller can do this without holding it).
pub fn read_repo(root: &Path, limits: git::ScanLimits) -> Read {
    match git::snapshot(root, limits) {
        Ok(snap) => Read::Snapshot(Box::new(snap)),
        Err(e) => {
            let u = git::diagnose(root);
            if u.state == domain::UnreadableState::Unknown {
                Read::Failed(format!("{e:#}; {}", u.detail))
            } else {
                Read::Unreadable(u)
            }
        }
    }
}

/// Records what [`read_repo`] gave in the index and in `out`.
///
/// # Errors
/// Fails when the index cannot be written.
pub fn store_read(idx: &mut Index, root: &Path, read: &Read, out: &mut ScanOutcome) -> Result<()> {
    match read {
        Read::Snapshot(snap) => {
            idx.save_snapshot(snap)
                .with_context(|| format!("saving {}", root.display()))?;
            out.indexed += 1;
            forget_parent_taken_for_a_gitdir(idx, &snap.root)?;
        }
        Read::Unreadable(u) => {
            idx.record_unreadable(&root.to_string_lossy(), u)
                .with_context(|| format!("recording {}", root.display()))?;
            out.unreadable += 1;
        }
        Read::Failed(error) => out.failed.push((root.display().to_string(), error.clone())),
    }
    Ok(())
}

/// Before 2026-11-14 a gitdir whose config says `bare = false` (git's and gitea's test fixtures) was recorded at its
/// parent folder, the working tree libgit2 gives it. When such a gitdir is read again, the row at its parent is
/// forgotten, but only when the parent is not a repository itself: the row named a folder that never held one. The
/// disk is not touched; a scan of the parent records it again if it ever becomes a repository.
fn forget_parent_taken_for_a_gitdir(idx: &mut Index, root: &Path) -> Result<()> {
    if !git::is_bare_repository(root) {
        return Ok(());
    }
    let Some(parent) = root.parent() else {
        return Ok(());
    };
    if parent.join(".git").exists() || git::is_bare_repository(parent) {
        return Ok(());
    }
    let parent_s = parent.to_string_lossy();
    if let Ok(id) = idx.repository_id(&parent_s) {
        idx.remove_repository(id)
            .with_context(|| format!("forgetting {parent_s}"))?;
    }
    Ok(())
}

fn report_read(root: &Path, read: &Read, on_repo: &mut dyn FnMut(RepoEvent<'_>)) {
    match read {
        Read::Snapshot(snap) => on_repo(RepoEvent::Indexed(snap)),
        Read::Unreadable(u) => on_repo(RepoEvent::Unreadable(root, u)),
        Read::Failed(error) => on_repo(RepoEvent::Failed(root, error.clone())),
    }
}

/// The repositories at or under `path`, `depth` 0 being no limit (the search `sounding scan` makes).
///
/// # Errors
/// Fails when `path` cannot be resolved.
pub fn discover_roots(path: &Path, depth: usize) -> Result<Vec<PathBuf>> {
    git::discover(path, scan_depth(depth)).with_context(|| format!("searching {}", path.display()))
}

/// The text of `sounding organize duplicates`, or its JSON: a printer over [`organize::duplicates`], which decides
/// everything shown here.
fn duplicates_output(idx: &Index, json: bool) -> Result<String> {
    let report = organize::duplicates(idx)?;
    if json {
        return Ok(serde_json::to_string_pretty(&report)?);
    }
    Ok(render_report(&report))
}

fn render_plan(plan: &organize::Plan) -> String {
    let mut out = String::new();
    if let Some(why) = &plan.refused {
        let _ = writeln!(out, "Destino rechazado: {why}");
        return out;
    }
    for item in &plan.items {
        let _ = writeln!(
            out,
            "{:<13} {}  <-  {}  ({})",
            item.action.as_str(),
            item.target.as_deref().unwrap_or("-"),
            item.source,
            item.reason
        );
        for b in &item.branches {
            let _ = writeln!(out, "    + {}  de {}", b.name, b.source);
        }
        for n in &item.notes {
            let _ = writeln!(out, "    ! {n}");
        }
    }
    let _ = writeln!(
        out,
        "
Por acción:"
    );
    for (action, n) in &plan.by_action {
        let _ = writeln!(out, "  {action:<14} {n}");
    }
    let _ = writeln!(out, "Por clase:");
    for (class, n) in &plan.by_class {
        let _ = writeln!(out, "  {class:<18} {n}");
    }
    let _ = writeln!(out, "{} anidados fuera del plan", plan.nested.len());
    out
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// What a copy's working tree holds, for the canonical line: nothing is said about a clean one.
fn state_of(dirty: Option<u32>, stashes: Option<u32>) -> String {
    let mut parts = Vec::new();
    match dirty {
        Some(0) => {}
        Some(n) => parts.push(plural(
            n as usize,
            "archivo sin confirmar",
            "archivos sin confirmar",
        )),
        None => parts.push("árbol de trabajo sin leer".to_owned()),
    }
    match stashes {
        Some(0) => {}
        Some(n) => parts.push(plural(n as usize, "stash", "stashes")),
        None => parts.push("stashes sin leer".to_owned()),
    }
    parts.join(", ")
}

fn verdict_word(v: Verdict) -> &'static str {
    match v {
        Verdict::Redundant => "redundante",
        Verdict::Adds => "aporta",
        Verdict::Unknown => "desconocido",
    }
}

fn render_project(out: &mut String, p: &Project) {
    let name = match &p.org {
        Some(org) => format!("{org}/{}", p.repo),
        None => format!("{} (sin origin)", p.repo),
    };
    let _ = writeln!(
        out,
        "{name}  [{}]  {}",
        p.key,
        plural(p.copies.len() + 1, "copia", "copias")
    );
    let state = state_of(p.canonical_dirty, p.canonical_stashes);
    let _ = writeln!(
        out,
        "  canónica  {}  {}{}",
        p.canonical,
        p.canonical_head.as_deref().map_or("(sin commits)", short),
        if state.is_empty() {
            String::new()
        } else {
            format!("  ({state})")
        }
    );
    for c in &p.copies {
        let _ = writeln!(
            out,
            "  copia     {}  {}  {}  ({})",
            c.root,
            c.head.as_deref().map_or("(sin commits)", short),
            verdict_word(c.verdict),
            c.reasons.join("; ")
        );
    }
}

fn render_report(report: &Report) -> String {
    let mut out = String::new();
    for p in &report.projects {
        render_project(&mut out, p);
        out.push('\n');
    }
    if !report.nested.is_empty() {
        let _ = writeln!(
            out,
            "Anidados, dentro de otro repositorio y fuera de todo grupo ({}):",
            report.nested.len()
        );
        for n in &report.nested {
            let _ = writeln!(out, "  {}  ->  {}", n.root, n.parent);
        }
        out.push('\n');
    }
    if !report.possible_forks.is_empty() {
        let _ = writeln!(
            out,
            "Posibles forks, mismo commit raíz y origin distinto ({}):",
            report.possible_forks.len()
        );
        for f in &report.possible_forks {
            let _ = writeln!(
                out,
                "  {}  {}",
                short(&f.root_commit),
                f.projects.join(", ")
            );
        }
        out.push('\n');
    }
    if !report.unclassified.is_empty() {
        let _ = writeln!(out, "Sin clasificar ({}):", report.unclassified.len());
        for u in &report.unclassified {
            let _ = writeln!(out, "  {}  {}", u.root, u.reason);
        }
        out.push('\n');
    }
    let copies: usize = report.projects.iter().map(|p| p.copies.len() + 1).sum();
    let _ = writeln!(
        out,
        "{} con más de una copia ({copies} repositorios), {}, {}, {}",
        plural(report.projects.len(), "proyecto", "proyectos"),
        plural(report.nested.len(), "anidado", "anidados"),
        plural(
            report.possible_forks.len(),
            "posible fork",
            "posibles forks"
        ),
        plural(
            report.unclassified.len(),
            "sin clasificar",
            "sin clasificar"
        ),
    );
    if report.gone_rows > 0 {
        let _ = writeln!(
            out,
            "{} filas del índice son de carpetas que ya no existen: `sounding scan <carpeta que existe>` las quita",
            report.gone_rows
        );
    }
    out
}

/// Runs the command line on `args` (the program's name first); the process exit code.
pub fn run<I, T>(args: I) -> i32
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let args: Vec<OsString> = args.into_iter().map(Into::into).collect();
    let old = command_start(&args).and_then(|start| old_forms::find(&slash_words(&args, start)));
    let args = match expand_slash_command(args) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("error: {e:#}");
            return 1;
        }
    };
    if let Some(form) = old {
        eprintln!("{}", form.notice());
    }
    let cli = match parse(args) {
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

/// Reads the command line; the old forms written as plain words are left out of the help.
fn parse(args: Vec<OsString>) -> std::result::Result<Cli, clap::Error> {
    let mut command = old_forms::OLD_FORMS
        .iter()
        .map(|f| f.old)
        .filter(|old| !old.starts_with('/'))
        .fold(Cli::command(), |c, old| {
            c.mut_subcommand(old, |s| s.hide(true))
        });
    let mut found = command.try_get_matches_from_mut(args)?;
    Cli::from_arg_matches_mut(&mut found).map_err(|e| e.format(&mut command))
}

/// Where the slash form begins, when the command is one. A `/` further on is an argument of the command before it
/// (`search /api`), not a command (BUG-203).
fn slash_start(args: &[OsString]) -> Option<usize> {
    command_start(args).filter(|i| args[*i].to_str().is_some_and(|a| a.starts_with('/')))
}

/// Where the command begins: the first argument that is not `--db` with its value.
fn command_start(args: &[OsString]) -> Option<usize> {
    let mut rest = args.iter().enumerate().skip(1);
    while let Some((i, arg)) = rest.next() {
        let arg = arg.to_str()?;
        if arg == "--db" {
            rest.next();
        } else if !arg.starts_with("--db=") {
            return Some(i);
        }
    }
    None
}

/// The index typed with `--db <x>` or `--db=<x>`, wherever it stands (BUG-215).
fn typed_db(args: &[OsString]) -> Option<PathBuf> {
    let mut rest = args.iter().skip(1);
    while let Some(arg) = rest.next() {
        if arg == "--db" {
            return rest.next().map(PathBuf::from);
        }
        if let Some(value) = arg.to_str().and_then(|a| a.strip_prefix("--db=")) {
            return Some(PathBuf::from(value));
        }
    }
    None
}

/// The words of the slash form that begins at `start`, without `--db` and its value.
fn slash_words(args: &[OsString], start: usize) -> Vec<String> {
    let mut words = Vec::new();
    let mut skip = false;
    for arg in args.iter().skip(start) {
        if skip {
            skip = false;
        } else if arg == "--db" {
            skip = true;
        } else if let Some(word) = arg.to_str().filter(|w| !w.starts_with("--db=")) {
            words.push(word.to_owned());
        }
    }
    words
}

/// Translate the slash forms ([`old_forms`]) to the operations they stand for. The slash form is also accepted in a
/// terminal; repository names are resolved from this same local index before Clap sees the command.
fn expand_slash_command(args: Vec<OsString>) -> Result<Vec<OsString>> {
    let Some(start) = slash_start(&args) else {
        return Ok(args);
    };
    let parts = slash_words(&args, start);
    let typed = typed_db(&args);
    let db = typed
        .clone()
        .or_else(|| std::env::var_os("SOUNDING_DB").map(PathBuf::from))
        .unwrap_or_else(index::default_path);
    let mut out: Vec<OsString> = vec![args[0].clone()];
    if parts == ["/repos"] {
        out.push("repos".into());
    } else if parts.len() >= 2 && parts[0] == "/repo" {
        match parts[1].as_str() {
            "index" if parts.get(2).is_some_and(|s| s == "destination") => {
                let idx = open_index(&db)?;
                let dest = idx.setting("destination")?.context(
                    "no hay un destino configurado (sounding setting destination <ruta>)",
                )?;
                out.extend(["scan".into(), dest.into(), "--depth".into(), "2".into()]);
            }
            "refresh" if parts.len() == 3 => {
                let repo = parts[2].as_str();
                out.extend(["repo".into(), "rescan".into()]);
                if repo != "all" {
                    out.extend(["--repo".into(), repo.into()]);
                }
            }
            action @ ("status" | "history" | "files" | "diff") if parts.len() == 3 => {
                let idx = open_index(&db)?;
                let root = resolve_repo_name(&idx, &parts[2])?;
                match action {
                    "status" => out.extend(["repo".into(), "status".into(), root.into()]),
                    "history" => out.extend(["repo".into(), "log".into(), root.into()]),
                    "files" => out.extend(["repo".into(), "files".into(), root.into()]),
                    "diff" => {
                        let id = idx.repository_id(&root)?;
                        let commit = idx
                            .commits(id, 0, 1)?
                            .first()
                            .map(|c| c.id.clone())
                            .context("el repositorio no tiene commits indexados")?;
                        out.extend(["repo".into(), "diff".into(), root.into(), commit.into()]);
                    }
                    _ => unreachable!(),
                }
            }
            "search" if parts.len() >= 3 => {
                out.extend(["search".into(), parts[2..].join(" ").into()])
            }
            _ => anyhow::bail!(
                "uso: /repo index destination | refresh <nombre|all> | status|history|files|diff <nombre> | search <texto>"
            ),
        }
    } else if parts == ["/organize", "duplicates"] {
        out.extend(["organize".into(), "duplicates".into()]);
    } else if parts == ["/organize", "status"] {
        out.extend(["organize".into(), "states".into(), "--json".into()]);
    } else if parts == ["/organize", "plan"] {
        let idx = open_index(&db)?;
        let dest = idx
            .setting("destination")?
            .context("no hay destino configurado (sounding setting destination <ruta>)")?;
        out.extend([
            "organize".into(),
            "plan".into(),
            "--dest".into(),
            dest.into(),
        ]);
    } else if parts.len() == 2 && parts[0] == "/worktrees" {
        let idx = open_index(&db)?;
        let repo = resolve_repo_name(&idx, &parts[1])?;
        out.extend(["worktrees".into(), "--repo".into(), repo.into()]);
    } else if parts.len() == 4 && parts[0] == "/worktree" && parts[1] == "create" {
        let idx = open_index(&db)?;
        let repo = resolve_repo_name(&idx, &parts[2])?;
        out.extend([
            "feature".into(),
            parts[3].clone().into(),
            "--repo".into(),
            repo.into(),
        ]);
    } else if parts.len() == 3 && parts[0] == "/worktree" && parts[1] == "remove" {
        out.extend(["worktrees".into(), "remove".into(), parts[2].clone().into()]);
    } else {
        anyhow::bail!("comando slash desconocido: {}", parts.join(" "))
    }
    // Preserve the selected database for the translated invocation.
    if typed.is_some() {
        out.extend(["--db".into(), db.into_os_string()]);
    }
    Ok(out)
}

/// How many commits, and how many files, `sounding search` shows.
const SEARCH_MAX: usize = 50;

/// The answer of `sounding search`: the repositories whose folder name holds `q`, then the commits and the files, and
/// whether there were more than [`SEARCH_MAX`] of either (BUG-206).
fn search_lines(idx: &Index, q: &str) -> Result<(Vec<String>, bool)> {
    let rows = idx.repositories()?;
    let root = |id: i64| {
        rows.iter()
            .find(|r| r.id == id)
            .map(|r| r.root.as_str())
            .unwrap_or_default()
    };
    let needle = q.to_lowercase();
    let mut out: Vec<String> = rows
        .iter()
        .filter(|r| {
            Path::new(&r.root)
                .file_name()
                .is_some_and(|n| n.to_string_lossy().to_lowercase().contains(&needle))
        })
        .map(|r| format!("repo    {}", r.root))
        .collect();
    // one more than is shown, to know whether there are more
    let ask = i64::try_from(SEARCH_MAX + 1)?;
    let commits = idx.search_commits(q, ask)?;
    let files = idx.search_files(q, ask)?;
    let cut = commits.len() > SEARCH_MAX || files.len() > SEARCH_MAX;
    out.extend(commits.iter().take(SEARCH_MAX).map(|c| {
        format!(
            "commit  {}  {}  {}",
            root(c.repo_id),
            short(&c.oid),
            c.summary
        )
    }));
    out.extend(
        files
            .iter()
            .take(SEARCH_MAX)
            .map(|f| format!("archivo {}  {}", root(f.repo_id), f.path)),
    );
    Ok((out, cut))
}

/// Whether the person typed `--db`: clap fills it from `SOUNDING_DB` too, and that is no request (BUG-207).
fn db_typed(db: Option<&Path>, env: Option<&std::ffi::OsStr>) -> bool {
    db.is_some_and(|d| env != Some(d.as_os_str()))
}

/// The options given that `mode` does not use, as one notice; `None` when there is none (BUG-208).
fn unused_with(mode: &str, given: &[(&str, bool)]) -> Option<String> {
    let names: Vec<&str> = given.iter().filter(|(_, g)| *g).map(|(n, _)| *n).collect();
    (!names.is_empty()).then(|| format!("aviso: {} no se usa con {mode}", names.join(", ")))
}

/// What `workstreams --all` says: the flag never did anything.
const WORKSTREAMS_ALL_NOTICE: &str = "aviso: «--all» no cambia nada: sin --repo ya salen todos los repositorios. Sigue aceptándose y no se quita antes de 2027-01-31";

/// Refuses `--delete` beside a `--fate` that would show other folders than the ones deleted (BUG-208).
fn check_fate_with_delete(fate: Option<&str>, delete: bool) -> Result<()> {
    if let Some(f) = fate
        && delete
        && f != organize::Fate::Deleted.as_str()
    {
        anyhow::bail!(
            "--fate «{f}» solo acota la lista y --delete borra todo lo que «se va»: usa uno de los dos (con --delete, --fate «borrado» lista lo borrado); no se tocó nada"
        );
    }
    Ok(())
}

/// The indexed repository `name` means: its whole path, or the name of its folder when only one has it (BUG-205).
fn resolve_repo_name(idx: &Index, name: &str) -> Result<String> {
    let needle = name.to_lowercase();
    let mut rows = idx.repositories()?;
    if let Some(at) = rows
        .iter()
        .position(|r| workspace::same_folder(Path::new(&r.root), Path::new(name)))
    {
        return Ok(rows.swap_remove(at).root);
    }
    let mut matches: Vec<_> = rows
        .into_iter()
        .filter(|r| {
            Path::new(&r.root)
                .file_name()
                .and_then(|s| s.to_str())
                .is_some_and(|s| s.to_lowercase() == needle)
        })
        .collect();
    if matches.len() != 1 {
        anyhow::bail!(
            "{} repositorios coinciden con «{name}»; usa la ruta completa para identificar uno",
            matches.len()
        );
    }
    Ok(matches.remove(0).root)
}

/// `sounding scan --from-almanac <drive>`: scans each repository root Almanac lists into the index, skipping those the
/// index already holds (a run that stopped resumes where it was).
fn scan_from_almanac(
    idx: &mut Index,
    drive: &str,
    limits: git::ScanLimits,
    db: &Path,
) -> Result<()> {
    let roots = almanac::almanac_repos(drive)?;
    let known = almanac::known_roots(idx)?;
    let mut out = ScanOutcome {
        found: roots.len(),
        ..ScanOutcome::default()
    };
    let mut skipped = 0usize;
    let mut gone: Vec<PathBuf> = Vec::new();
    let total = roots.len();
    for (n, root) in roots.iter().enumerate() {
        if almanac::is_known(&known, root) {
            skipped += 1;
            continue;
        }
        // Almanac's index is as old as its last scan: a folder moved or removed since then is not a failure here
        if !root.exists() {
            gone.push(root.clone());
            continue;
        }
        print!("[{}/{total}] ", n + 1);
        let read = read_repo(root, limits);
        store_read(idx, root, &read, &mut out)?;
        match &read {
            Read::Snapshot(snap) => {
                println!("ok    {}  commits={}", root.display(), snap.commits.len());
                if snap.cut_points > 0 {
                    println!("{}", cut_history_line(snap.cut_points));
                }
            }
            Read::Unreadable(u) => println!(
                "skip  {}  {}  {}",
                root.display(),
                u.state.as_str(),
                u.detail
            ),
            Read::Failed(e) => println!("fail  {}  {e}", root.display()),
        }
    }
    for g in gone.iter().take(10) {
        println!("gone  {}", g.display());
    }
    println!(
        "{} repositories found by almanac on {drive}, {} indexed, {} unreadable (recorded), {} failed, {} already in the index, {} no longer on disk (almanac's index predates their move: `almanac scan {drive}` refreshes it), index {}",
        out.found,
        out.indexed,
        out.unreadable,
        out.failed.len(),
        skipped,
        gone.len(),
        db.display()
    );
    if out.found == 0 {
        anyhow::bail!("almanac lists no git repository on {drive}");
    }
    Ok(())
}

fn evidence_command(dir: &Path, cmd: EvidenceCmd) -> Result<()> {
    let mut store = evidence::Store::open(dir)
        .with_context(|| format!("opening the evidence store {}", dir.display()))?;
    match cmd {
        EvidenceCmd::Import { file, handoff } => {
            let json = std::fs::read_to_string(&file)
                .with_context(|| format!("reading {}", file.display()))?;
            println!("{}", store.import(&json, handoff.as_deref())?);
        }
        EvidenceCmd::List => {
            let rows = store.list()?;
            for r in &rows {
                println!(
                    "{}  {}  v{}  {}  {}  {}  {}",
                    r.acquired_at,
                    r.source,
                    r.version,
                    r.completeness,
                    r.sensitivity,
                    r.evidence_id,
                    r.source_locator
                );
            }
            println!("{} registros", rows.len());
        }
        EvidenceCmd::Rejections => {
            let reasons = store.rejections()?;
            for r in &reasons {
                println!("{r}");
            }
            println!("{} rechazados", reasons.len());
        }
        EvidenceCmd::Timeline {
            window,
            acquired,
            source,
        } => {
            let basis = if acquired {
                evidence::Basis::Acquired
            } else {
                evidence::Basis::Event
            };
            let w = evidence::Window::parse(&window, evidence::now(), basis)?;
            let t = store.timeline(w, source.as_deref())?;
            for i in &t.items {
                let s = &i.summary;
                let when = if acquired {
                    s.acquired_at.as_str()
                } else {
                    s.event_at.as_deref().unwrap_or("")
                };
                println!(
                    "{when}  {}  v{}  {}  {}",
                    s.source, s.version, s.evidence_id, s.source_locator
                );
            }
            println!("{} registros", t.items.len());
            if t.undated > 0 {
                println!(
                    "{} sin hora del hecho: fuera de esta línea de tiempo",
                    t.undated
                );
            }
        }
        EvidenceCmd::Relate {
            from,
            kind,
            to,
            support,
            inferred,
        } => {
            let (origin, why) = match &inferred {
                Some(why) => (evidence::Origin::Inferred, Some(why.as_str())),
                None => (evidence::Origin::Evidence, None),
            };
            let ids: Vec<&str> = support.iter().map(String::as_str).collect();
            let id = store.relate(
                &evidence_node(&from)?,
                &kind,
                &evidence_node(&to)?,
                origin,
                why,
                &ids,
            )?;
            println!("relación {id}: {from} {kind} {to}");
        }
        EvidenceCmd::Relations { node } => {
            let rels = store.relations_of(&evidence_node(&node)?)?;
            for r in &rels {
                let basis = match r.origin {
                    evidence::Origin::Evidence => format!("evidencia: {}", r.support.join(", ")),
                    evidence::Origin::Inferred => {
                        format!("inferida: {}", r.rationale.as_deref().unwrap_or(""))
                    }
                };
                println!(
                    "{}:{} {} {}:{}  ({basis})",
                    r.from.kind, r.from.key, r.kind, r.to.kind, r.to.key
                );
            }
            println!("{} relaciones", rels.len());
        }
        EvidenceCmd::Gaps => {
            let r = evidence::gaps::analyze(&store)?;
            println!("{} requisitos, {} historias", r.requirements, r.issues);
            for g in &r.gaps {
                println!(
                    "- {}: {}  [registros: {}]",
                    g.kind.label(),
                    g.detail,
                    g.evidence.join(", ")
                );
            }
            println!("\nSubtareas propuestas (no se crea nada en Jira):");
            for p in &r.proposals {
                let parent = p
                    .parent
                    .as_ref()
                    .map_or_else(|| "sin padre".to_owned(), |n| n.key.clone());
                println!("* [{}] {} (padre: {parent})", p.kind, p.objective);
                println!("  por qué: {}", p.rationale);
                if !p.evidence.is_empty() {
                    println!("  registros: {}", p.evidence.join(", "));
                }
                for q in &p.questions {
                    println!("  pregunta: {q}");
                }
            }
            println!("{} huecos, {} propuestas", r.gaps.len(), r.proposals.len());
        }
        EvidenceCmd::Acquire {
            request,
            motus,
            motus_home,
            minutes,
        } => {
            let text = std::fs::read_to_string(&request)
                .with_context(|| format!("reading {}", request.display()))?;
            let request: serde_json::Value = serde_json::from_str(&text)
                .with_context(|| format!("{} no es JSON", request.display()))?;
            evidence::acquire::check_request(&request)?;
            let mut client = evidence::acquire::StdioMotus::start(
                &motus,
                motus_home.as_deref(),
                std::time::Duration::from_secs(120),
            )?;
            let waiting = evidence::acquire::Waiting {
                at_most: std::time::Duration::from_secs(minutes.saturating_mul(60)),
                ..evidence::acquire::Waiting::default()
            };
            let out = evidence::acquire::acquire(&mut client, &mut store, &request, waiting)?;
            println!(
                "ejecución {}: {}; {} registros en Motus, {} guardados, {} ya estaban, {} rechazados",
                out.execution_id.as_deref().unwrap_or("(ninguna)"),
                out.status,
                out.records_total,
                out.stored,
                out.duplicates,
                out.refused.len()
            );
            for e in &out.errors {
                println!("error de Motus: {e}");
            }
            for l in &out.limitations {
                println!("limitación: {l}");
            }
            for r in &out.refused {
                println!("rechazado: {r}");
            }
            println!(
                "{}",
                if out.delivered {
                    "Motus borró su copia: entregado"
                } else {
                    "Motus conserva su copia"
                }
            );
        }
    }
    Ok(())
}

fn execute(cli: Cli) -> Result<()> {
    if let Cmd::App {
        cmd: AppCmd::Install { from },
    } = &cli.cmd
    {
        if db_typed(
            cli.db.as_deref(),
            std::env::var_os("SOUNDING_DB").as_deref(),
        ) {
            anyhow::bail!(
                "sounding app install uses Sounding's normal LOCALAPPDATA folder; --db does not apply"
            );
        }
        return app_install::install(from);
    }

    if let Cmd::Shims { cmd } = &cli.cmd {
        let said = match cmd {
            ShimsCmd::Install { tool, original } => shims::install_here(tool, original.as_deref())?,
            ShimsCmd::Restore { tool } => shims::restore_here(tool)?,
            ShimsCmd::Status => shims::status_here()?,
            ShimsCmd::Report { since_days, json } => shims::report_here(*since_days, *json)?,
        };
        print!("{said}");
        return Ok(());
    }

    // Asked before every tool call of every session: it never opens the index.
    if let Cmd::Notary { cmd } = &cli.cmd {
        if matches!(cmd, NotaryCmd::Hook) {
            notary::hook();
        } else {
            print!("{}", notary::run(cmd)?);
        }
        return Ok(());
    }

    // The turns are the machine's: nothing of the index is read.
    if let Cmd::Build { cmd } = cli.cmd {
        let code = build::run(cmd)?;
        if code != 0 {
            std::process::exit(code);
        }
        return Ok(());
    }

    // The PATH is the machine's, not the index's: the installer runs this before there is an index.
    if let Cmd::Path { add, remove } = &cli.cmd {
        let act = match (add, remove) {
            (true, _) => user_path::Act::Add,
            (_, true) => user_path::Act::Remove,
            _ => user_path::Act::Show,
        };
        print!("{}", user_path::run(act)?);
        return Ok(());
    }

    let db = cli.db.unwrap_or_else(index::default_path);
    // Read before the index is opened: opening it would create a missing one.
    if let Cmd::Doctor { json } = cli.cmd {
        let (said, failed) = doctor::run(&db, json)?;
        print!("{said}");
        anyhow::ensure!(failed == 0, "{failed} comprobaciones fallan");
        return Ok(());
    }
    // The evidence store has its own file and never opens the index, so ingestion never holds the index's lock.
    if let Cmd::Evidence { cmd } = cli.cmd {
        return evidence_command(&evidence_dir(&db), cmd);
    }
    let mut idx = open_index(&db)?;

    match cli.cmd {
        Cmd::App { .. } => {
            anyhow::bail!("sounding app commands are handled before opening the index")
        }
        Cmd::Evidence { .. } => {
            anyhow::bail!("sounding evidence is handled before opening the index")
        }
        Cmd::Doctor { .. } => {
            anyhow::bail!("sounding doctor is handled before opening the index")
        }
        Cmd::Path { .. } => {
            anyhow::bail!("sounding path is handled before opening the index")
        }
        Cmd::Build { .. } => {
            anyhow::bail!("sounding build is handled before opening the index")
        }
        Cmd::Notary { .. } => {
            anyhow::bail!("sounding notary is handled before opening the index")
        }
        Cmd::Shims { .. } => {
            anyhow::bail!("sounding shims is handled before opening the index")
        }
        Cmd::Projects {
            org,
            set_home,
            home,
            json,
        } => {
            if let Some(dir) = &set_home {
                newproject::set_home(&db, dir)?;
            }
            let home = newproject::home(&db, home.or(set_home))?;
            print!("{}", newproject::projects(&home, org.as_deref(), json)?);
            if json {
                println!();
            }
        }
        Cmd::Ask {
            question,
            terms,
            org,
            home,
            locations,
            case_sensitive,
            scan,
            all,
            json,
        } => {
            let home = newproject::home(&db, home)?;
            let asked = ask::Ask {
                question: &question,
                terms: &terms,
                org: org.as_deref(),
                locations,
                case_sensitive,
            };
            // a term that is a file's name is answered by name first, whichever way the contents are read (BUG-140)
            if !json {
                let named = files_named_in_index(&idx, &asked, &home)?;
                for line in &named {
                    println!("{line}");
                }
                if !named.is_empty() {
                    println!();
                }
            }
            let indexed = !scan && (all || idx.text_counts()?.0 > 0);
            if indexed {
                let answer = strings::answer(&idx, &home, all, &asked)?;
                if json {
                    println!("{}", serde_json::to_string_pretty(&answer)?);
                } else {
                    print!("{}", strings::text(&answer));
                }
            } else {
                if !scan && !json {
                    println!(
                        "el índice de strings está vacío (`sounding strings` lo llena): leo los repositorios"
                    );
                }
                let answer = ask::answer(&home, &asked)?;
                if json {
                    println!("{}", serde_json::to_string_pretty(&answer)?);
                } else {
                    print!("{}", ask::text(&answer));
                }
            }
        }
        Cmd::Strings {
            org,
            all,
            home,
            json,
        } => {
            let home = newproject::home(&db, home)?;
            let scope = if all {
                strings::Scope::All
            } else {
                strings::Scope::Home {
                    org: org.as_deref(),
                }
            };
            let done = strings::index(&mut idx, Some(&home), scope, |name, n| {
                if !json {
                    println!("{name}  {n} contenidos");
                }
            })?;
            if done.repositories == 0 {
                anyhow::bail!(
                    "el índice no tiene repositorios bajo {}: `sounding scan {} --depth 2` los trae",
                    home.display(),
                    home.display()
                );
            }
            if json {
                println!("{}", serde_json::to_string_pretty(&done)?);
            } else {
                print!("{}", strings::indexed_text(&done));
            }
        }
        Cmd::New {
            name,
            org,
            about,
            why,
            users,
            stack,
            kind,
            notes,
            public,
            no_github,
            harness,
            yes,
            dry_run,
            home,
        } => {
            let home = newproject::home(&db, home)?;
            let args = newproject::NewArgs {
                name,
                org,
                about,
                why,
                users,
                stack,
                kind,
                notes,
                public,
                no_github,
                harness,
                yes,
                dry_run,
            };
            newproject::new(&mut idx, &home, &args)?;
        }
        Cmd::Feature {
            name,
            repo,
            from,
            done,
            deliver,
            merge,
            harness,
            kind,
            check,
            estimate,
            owner,
        } => {
            if done || deliver {
                let mode = if done { "--done" } else { "--deliver" };
                let given = [
                    ("--from", from.is_some()),
                    ("--harness", harness.is_some()),
                    ("--kind", done && kind.is_some()),
                    ("--estimate", estimate.is_some()),
                    ("--owner", owner.is_some()),
                ];
                if let Some(line) = unused_with(mode, &given) {
                    eprintln!("{line}");
                }
            }
            let home = newproject::home(&db, None).ok();
            // `--repo <org>/<repo>` is also found under the destination and by its origin (wave 2 item 2.1)
            let repo = match repo {
                Some(r) => Some(workspace::locate(&idx, home.as_deref(), &r)?),
                None => None,
            };
            if deliver {
                workspace::print_claims_for(
                    &idx,
                    home.as_deref(),
                    &repo.iter().cloned().collect::<Vec<_>>(),
                    false,
                );
                let path = workspace::resolve_repo(home.as_deref(), repo.as_deref())?;
                let forge = workspace::GithubForge::new(&workspace::origin_url(&path)?)?;
                // read before the act: afterwards the folder the command was run from may be gone
                let folders = BeforeRemoval::read(
                    &idx,
                    workspace::worktree_folders(&idx, home.as_deref(), repo.as_deref()),
                );
                let said = workspace::deliver(
                    home.as_deref(),
                    repo.as_deref(),
                    &name,
                    kind.as_deref(),
                    merge,
                    &forge,
                    &mut idx,
                );
                forget_removed_worktrees(&idx, &folders);
                println!("{}", said?);
                return Ok(());
            }
            let folders = if done {
                BeforeRemoval::read(
                    &idx,
                    workspace::worktree_folders(&idx, home.as_deref(), repo.as_deref()),
                )
            } else {
                BeforeRemoval::default()
            };
            let ended = workspace::feature(
                home.as_deref(),
                repo.as_deref(),
                &name,
                &workspace::FeatureAsk {
                    from: from.as_deref(),
                    done,
                    harness: harness.as_deref(),
                    kind: kind.as_deref(),
                    check,
                    estimate: estimate.as_deref(),
                    owner: owner.as_deref(),
                    interactive: std::io::IsTerminal::is_terminal(&std::io::stdin()),
                },
                &mut idx,
            );
            forget_removed_worktrees(&idx, &folders);
            ended?;
        }
        Cmd::Workstreams { repo, all, json } => {
            if all {
                eprintln!("{WORKSTREAMS_ALL_NOTICE}");
            }
            let home = newproject::home(&db, None).ok();
            let label = match repo.as_deref() {
                Some(r) => {
                    let path = workspace::resolve_repo_known(&idx, home.as_deref(), Some(r))?;
                    let main = project::worktree::main_repository(&path)?;
                    Some(workspace::workstream_repo(home.as_deref(), &main)?)
                }
                None => None,
            };
            let rows = idx.open_workstreams(label.as_deref())?;
            println!("{}", workstream::render(&rows, workspace::now(), json)?);
        }
        Cmd::Repo { cmd } => match cmd {
            RepoCmd::Read(cmd) => read_command(&mut idx, &db, cmd)?,
            RepoCmd::List { owner, limit, json } => {
                println!("{}", repocmd::list(&idx, owner, limit, json)?);
            }
            RepoCmd::Clone { repo, dest } => {
                let dest = repocmd::destination(&idx, dest)?;
                println!("{}", repocmd::clone(&mut idx, &repo, &dest)?);
            }
            RepoCmd::Move {
                repo,
                to,
                from,
                dry_run,
            } => {
                let from = from.as_deref();
                let said = if dry_run {
                    repocmd::move_repo_from(&mut idx, &repo, &to, from, true, &repocmd::NoTransfer)?
                } else {
                    let gh = repocmd::GithubTransfer::new()?;
                    repocmd::move_repo_from(&mut idx, &repo, &to, from, false, &gh)?
                };
                println!("{said}");
            }
        },
        Cmd::Org { cmd } => match cmd {
            OrgCmd::Add { organization } => {
                let dest = repocmd::destination(&idx, None)?;
                let (report, failed) =
                    repocmd::add_organization_counted(&mut idx, &organization, &dest)?;
                println!("{report}");
                // the report names each failure; the exit code says that there was one (BUG-170)
                if failed > 0 {
                    anyhow::bail!("{failed} repositorios no se agregaron");
                }
            }
        },
        Cmd::Setting { key, value } => {
            let stored = match key.as_str() {
                "owner-without-origin" => index::SETTING_OWNER_WITHOUT_ORIGIN,
                "client-names" => index::SETTING_CLIENT_NAMES,
                "destination" => index::SETTING_DESTINATION,
                other => anyhow::bail!(
                    "no existe el ajuste {other}: usa owner-without-origin, client-names o destination"
                ),
            };
            if let Some(value) = value {
                idx.set_setting(stored, &value)?;
            }
            match idx.setting(stored)? {
                Some(v) => println!("{key} = {v}"),
                None => println!("{key} sin valor"),
            }
        }
        Cmd::Sessions { cmd } => {
            let action = match cmd.unwrap_or(SessionsCmd::List { json: false }) {
                SessionsCmd::List { json } => sessions::Action::List { json },
                SessionsCmd::Add {
                    name,
                    dir,
                    harness,
                    args,
                } => sessions::Action::Add {
                    name,
                    dir,
                    harness,
                    args,
                },
                SessionsCmd::Remove { name } => sessions::Action::Remove { name },
                SessionsCmd::Open {
                    names,
                    all,
                    force,
                    dry_run,
                    shell,
                } => sessions::Action::Open {
                    names,
                    all,
                    force,
                    dry_run,
                    shell,
                },
                SessionsCmd::Restore {
                    yes,
                    dry_run,
                    hours,
                    shell,
                } => sessions::Action::Restore {
                    yes,
                    dry_run,
                    shell,
                    hours,
                },
                SessionsCmd::Seen => sessions::Action::Seen,
            };
            let said = sessions::run(&idx, action)?;
            if !said.is_empty() {
                println!("{said}");
            }
        }
        Cmd::Worktrees {
            repo,
            all,
            finish,
            json,
            cmd,
        } => {
            if let Some(WorktreesCmd::Remove { name, repo }) = cmd {
                return remove_worktree(&idx, &db, &name, repo.as_deref());
            }
            let home = newproject::home(&db, None).ok();
            let repo = match repo {
                Some(r) => Some(workspace::locate(&idx, home.as_deref(), &r)?),
                None => None,
            };
            workspace::print_claims_for(
                &idx,
                home.as_deref(),
                &repo.iter().cloned().collect::<Vec<_>>(),
                all,
            );
            let folders = if finish {
                BeforeRemoval::read(
                    &idx,
                    workspace::worktree_folders(&idx, home.as_deref(), repo.as_deref()),
                )
            } else {
                BeforeRemoval::default()
            };
            let said = workspace::worktrees(home.as_deref(), repo.as_deref(), all, finish, json);
            forget_removed_worktrees(&idx, &folders);
            println!("{}", said?);
        }
        Cmd::Janitor {
            repo,
            all,
            trunk,
            sync_main,
            adopt,
            worktrees,
            branch,
            stale_days,
            sweep,
            pushed,
            gone,
            stale,
            archive,
            rename_master,
            remote,
            org,
            apply,
            json,
        } => {
            if remote {
                if apply {
                    let (text, errors) =
                        remote::apply(&repo, &org, json).map_err(anyhow::Error::msg)?;
                    println!("{text}");
                    if errors > 0 {
                        anyhow::bail!("{errors} errores; cada uno está en su repositorio");
                    }
                    return Ok(());
                }
                let (text, failed) = remote::run(&repo, &org, json).map_err(anyhow::Error::msg)?;
                println!("{text}");
                // the inventory names each repository it could not read; the exit code says there was one (BUG-166)
                if failed > 0 {
                    anyhow::bail!("{failed} repositorios no se pudieron leer");
                }
                return Ok(());
            }
            let home = newproject::home(&db, None).ok();
            let opts = workspace::JanitorOpts {
                all,
                stale_days,
                sweep,
                what: project::janitor::SweepClasses {
                    pushed,
                    gone,
                    stale,
                    archive,
                },
                rename_master,
                trunk,
                sync_main,
                adopt,
                worktrees,
                branches: branch,
                json,
            };
            // a name that cannot be located is passed as given: the sweep names it as it does today
            let repo = workspace::locate_all(&idx, home.as_deref(), repo);
            workspace::print_claims_for(&idx, home.as_deref(), &repo, all);
            let folders = if opts.sweep || opts.worktrees || !opts.branches.is_empty() {
                BeforeRemoval::of_repositories(&idx, home.as_deref(), &repo)
            } else {
                BeforeRemoval::default()
            };
            let answer = workspace::janitor(home.as_deref(), &repo, &opts);
            forget_removed_worktrees(&idx, &folders);
            let answer = answer?;
            println!("{}", answer.out);
            // with one repository a failed sweep is in the answer just printed; the exit code still says it failed
            if let Some(e) = answer.failure {
                return Err(e);
            }
        }
        Cmd::Land {
            repo,
            all,
            apply,
            skip,
            json,
        } => {
            let home = newproject::home(&db, None).ok();
            let repo = workspace::locate_all(&idx, home.as_deref(), repo);
            workspace::print_claims_for(&idx, home.as_deref(), &repo, all);
            let folders = if apply {
                BeforeRemoval::of_repositories(&idx, home.as_deref(), &repo)
            } else {
                BeforeRemoval::default()
            };
            let answer = workspace::land(
                home.as_deref(),
                &repo,
                &workspace::LandOpts {
                    all,
                    apply,
                    skip,
                    json,
                },
                &|dir| {
                    Ok(Box::new(workspace::GithubForge::new(
                        &workspace::origin_url(dir)?,
                    )?))
                },
                &mut |line| println!("{line}"),
            );
            forget_removed_worktrees(&idx, &folders);
            let answer = answer?;
            if !answer.out.is_empty() {
                println!("{}", answer.out);
            }
            if let Some(e) = answer.failure {
                return Err(e);
            }
        }
        Cmd::Plugin {
            action,
            host,
            out,
            json,
        } => {
            print!(
                "{}",
                plugin::run(&action, host.as_deref(), out.as_deref(), json)?
            );
        }
        Cmd::Synergy { between, json, .. } if !between.is_empty() => {
            let home = newproject::home(&db, None).ok();
            let report = between::report(&idx, home.as_deref(), &between)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else {
                print!("{}", between::render(&report));
            }
        }
        Cmd::Synergy {
            min,
            include_copies,
            limit,
            between: _,
            json,
        } => {
            let opts = synergy::Options {
                min,
                include_copies,
                ..synergy::Options::default()
            };
            let report = synergy::from_index(&idx, opts, &mut |n| {
                eprint!("\r{n} archivos leídos");
            })?;
            eprintln!();
            let file = db.with_file_name("synergy.json");
            std::fs::write(&file, serde_json::to_string_pretty(&report)?)
                .with_context(|| format!("writing {}", file.display()))?;
            if json {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else {
                print!("{}", render_synergy(&report, limit));
                println!("informe completo: {}", file.display());
            }
        }
        Cmd::Scan {
            path,
            from_almanac,
            max_commits,
            depth,
        } => {
            let limits = git::ScanLimits { max_commits };
            if let Some(drive) = from_almanac {
                return scan_from_almanac(&mut idx, &drive, limits, &db);
            }
            let path = path.context("indica una carpeta o --from-almanac <unidad>")?;
            // The timer runs from `Searching` to `Found`; an error inside the walk stops it after `scan_into` returns.
            let mut timer: Option<(std::sync::mpsc::Sender<()>, std::thread::JoinHandle<()>)> =
                None;
            let scanned = scan_into(&mut idx, &path, depth, limits, &mut |event| match event {
                RepoEvent::Searching(p) => {
                    eprintln!("buscando repositorios en {}", p.display());
                    let (stop, rx) = std::sync::mpsc::channel();
                    let handle = spawn_search_timer(
                        std::time::Duration::from_secs(10),
                        std::io::stderr(),
                        p.to_path_buf(),
                        rx,
                    );
                    timer = Some((stop, handle));
                }
                RepoEvent::Found(n) => {
                    if let Some((stop, handle)) = timer.take() {
                        let _ = stop.send(());
                        let _ = handle.join();
                    }
                    eprintln!("{n} repositorios encontrados");
                }
                RepoEvent::Reading(i, n, root) => eprintln!("[{i}/{n}] {}", root.display()),
                RepoEvent::Indexed(snap) => {
                    println!(
                        "ok    {}  head={}  commits={}{}  files={}  refs={}",
                        snap.root.display(),
                        snap.head.as_deref().map_or("(none)", short),
                        snap.commits.len(),
                        if snap.commits_truncated { "+" } else { "" },
                        snap.files.len(),
                        snap.refs.len(),
                    );
                    if snap.cut_points > 0 {
                        println!("{}", cut_history_line(snap.cut_points));
                    }
                }
                RepoEvent::Unreadable(root, u) => println!(
                    "skip  {}  {}  {}",
                    root.display(),
                    u.state.as_str(),
                    u.detail
                ),
                RepoEvent::Failed(root, error) => println!("fail  {}  {error}", root.display()),
                RepoEvent::Pruned(root) => println!("{}", pruned_line(root)),
            });
            if let Some((stop, handle)) = timer.take() {
                let _ = stop.send(());
                let _ = handle.join();
            }
            let outcome = scanned?;
            if outcome.found == 0 {
                anyhow::bail!("no git repository at or under {}", path.display());
            }
            println!(
                "{} repositories, {} indexed, {} unreadable (recorded), {} failed, index {}",
                outcome.found,
                outcome.indexed,
                outcome.unreadable,
                outcome.failed.len(),
                db.display()
            );
            let folder = std::path::absolute(&path).unwrap_or(path);
            strings_after(&mut idx, &db, strings::Scope::Under(&folder))?;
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
        Cmd::Search { query } => {
            let q = query.trim();
            if q.is_empty() {
                anyhow::bail!("escribe el texto que quieres buscar");
            }
            let (lines, cut) = search_lines(&idx, q)?;
            for line in &lines {
                println!("{line}");
            }
            if cut {
                eprintln!("hay más: se muestran {SEARCH_MAX} de cada clase; acota el texto");
            }
        }
        Cmd::RemoveWorktree { name, repo } => {
            remove_worktree(&idx, &db, &name, repo.as_deref())?;
        }
        Cmd::Organize { cmd } | Cmd::Organizing(cmd) => match cmd {
            OrganizeCmd::Duplicates { json } => {
                print!("{}", duplicates_output(&idx, json)?);
                if json {
                    println!();
                }
            }
            OrganizeCmd::Plan { dest, under, json } => {
                let plan = plan_saying_progress(&idx, &dest, under.as_deref())?;
                if json {
                    println!("{}", serde_json::to_string_pretty(&plan)?);
                } else {
                    print!("{}", render_plan(&plan));
                }
                if plan.refused.is_some() {
                    anyhow::bail!("el destino no es aceptable");
                }
            }
            OrganizeCmd::Join {
                target,
                sources,
                apply,
                json,
            } => {
                let plan = organize::join(&idx, &target, &sources)?;
                if let Some(why) = &plan.refused {
                    anyhow::bail!("{why}");
                }
                if !apply {
                    if json {
                        println!("{}", serde_json::to_string_pretty(&plan)?);
                    } else {
                        print!("{}", render_plan(&plan));
                    }
                } else {
                    let outcome = organize::apply(&idx, &plan, None, &mut |event| {
                        if let organize::Event::Step { step, skipped, .. } = event {
                            println!("  {} {step}", if *skipped { "ya hecho" } else { "paso" });
                        }
                        organize::ControlFlow::Continue(())
                    })?;
                    if json {
                        println!("{}", serde_json::to_string_pretty(&outcome)?);
                    } else {
                        for p in &outcome.projects {
                            println!(
                                "{} {:?}: {} refs escritas, {} ya estaban{}",
                                p.key,
                                p.status,
                                p.refs_written,
                                p.refs_present,
                                p.error
                                    .as_deref()
                                    .map(|e| format!("; error: {e}"))
                                    .unwrap_or_default()
                            );
                            for c in &p.conflicts {
                                println!("  {c}");
                            }
                            for note in &p.notes {
                                println!("  {note}");
                            }
                        }
                    }
                    if outcome
                        .projects
                        .iter()
                        .any(|p| p.status == organize::ProjectStatus::Failed)
                    {
                        anyhow::bail!("la unión falló");
                    }
                }
            }
            OrganizeCmd::Release { folder, dest, json } => {
                let plan = organize::plan_under(&idx, &dest, &folder)?;
                if let Some(why) = &plan.refused {
                    anyhow::bail!("el destino no es aceptable: {why}");
                }
                let rel = organize::release(&idx, &plan, &folder)?;
                if json {
                    println!("{}", serde_json::to_string_pretty(&rel)?);
                } else {
                    print!("{}", render_release(&rel));
                }
            }
            OrganizeCmd::Keep {
                folder,
                dest,
                delete,
                fate,
                json,
            } => {
                if let Some(f) = &fate
                    && !organize::Fate::ALL.iter().any(|v| v.as_str() == f)
                {
                    anyhow::bail!(
                        "--fate no es un veredicto: {f} (se queda, espera, se va, borrado)"
                    );
                }
                check_fate_with_delete(fate.as_deref(), delete)?;
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX));
                let k = organize::keep(&idx, &folder, &dest, now, delete)?;
                if json {
                    if fate.is_some() {
                        eprintln!(
                            "aviso: --fate no acota la salida de --json: salen todos los veredictos"
                        );
                    }
                    println!("{}", serde_json::to_string_pretty(&k)?);
                } else {
                    print!("{}", render_keep(&k, fate.as_deref()));
                }
            }
            OrganizeCmd::Intake {
                folder,
                dest,
                delete,
            } => {
                let roots = git::discover(&folder, 32)?;
                let taken = organize::intake(&folder, &dest, &roots, delete)?;
                let rows = idx.repositories()?;
                let mut seen = ScanOutcome::default();
                let mut counts: std::collections::BTreeMap<&str, usize> = Default::default();
                for t in &taken.repos {
                    *counts.entry(t.outcome.as_str()).or_default() += 1;
                    if t.outcome == organize::Carried::Kept {
                        continue;
                    }
                    // the copy is indexed where it landed; a deleted source leaves the index
                    for r in git::discover(Path::new(&t.staged), 32).unwrap_or_default() {
                        store_read(
                            &mut idx,
                            &r,
                            &read_repo(&r, git::ScanLimits::default()),
                            &mut seen,
                        )?;
                    }
                    for gone in settle_source_rows(&idx, &rows, &t.root, t.outcome, delete)? {
                        if t.outcome == organize::Carried::Copied {
                            println!("{}", pruned_line(&gone));
                        }
                    }
                }
                println!(
                    "{}: {} repositorios hacia {}",
                    taken.folder,
                    taken.repos.len(),
                    taken.intake
                );
                for (outcome, n) in &counts {
                    println!("  {outcome:<14} {n}");
                }
                for t in &taken.repos {
                    println!(
                        "{} [{}] {} archivos, {} -> {}{}",
                        t.root,
                        t.outcome.as_str(),
                        t.files,
                        human_bytes(t.bytes),
                        t.staged,
                        if t.why.is_empty() {
                            String::new()
                        } else {
                            format!("; {}", t.why.join("; "))
                        }
                    );
                }
            }
            OrganizeCmd::Move {
                folder,
                dest,
                delete,
                fate,
            } => {
                if let Some(f) = &fate
                    && !organize::Fate::ALL.iter().any(|v| v.as_str() == f)
                {
                    anyhow::bail!("--fate no es un veredicto: {f} (espera, se va, borrado)");
                }
                check_fate_with_delete(fate.as_deref(), delete)?;
                let home = newproject::home(&db, None).ok();
                let plan = organize::plan_into_home_progress(
                    &idx,
                    &dest,
                    &folder,
                    home.as_deref(),
                    &mut plan_progress_printer(),
                )?;
                if let Some(why) = &plan.refused {
                    anyhow::bail!("el destino no es aceptable: {why}");
                }
                println!(
                    "trayendo {} proyectos a {}",
                    plan.items.len(),
                    dest.display()
                );
                let outcome = organize::apply_part(&idx, &plan, None, "1/1", &mut |event| {
                    if let organize::Event::Project { key } = event {
                        println!("proyecto {key}");
                    }
                    organize::ControlFlow::Continue(())
                })?;
                for p in outcome.projects.iter().filter(|p| p.error.is_some()) {
                    println!(
                        "  ERROR {}: {}",
                        p.key,
                        p.error.as_deref().unwrap_or_default()
                    );
                }
                // the targets as they are now, so the judgment finds what was just brought
                let mut seen = ScanOutcome::default();
                for item in &plan.items {
                    if let Some(t) = item.target.as_deref().map(Path::new)
                        && t.exists()
                    {
                        store_read(
                            &mut idx,
                            t,
                            &read_repo(t, git::ScanLimits::default()),
                            &mut seen,
                        )?;
                    }
                }
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX));
                let k = organize::moving_out(&idx, &folder, &dest, now, delete)?;
                print!("{}", render_keep(&k, fate.as_deref()));
            }
            OrganizeCmd::Map {
                folder,
                dest,
                all,
                json,
            } => {
                let s = git::survey_with(&folder, map_progress_printer())
                    .with_context(|| format!("listing {}", folder.display()))?;
                let Some(dest) = dest else {
                    if json {
                        println!("{}", serde_json::to_string_pretty(&s)?);
                    } else {
                        print!("{}", render_survey(&s));
                    }
                    return Ok(());
                };
                let plan = organize::plan_under(&idx, &dest, &folder)?;
                if let Some(why) = &plan.refused {
                    anyhow::bail!("el destino no es aceptable: {why}");
                }
                let m = organize::map(&idx, &plan, &folder)?;
                if json {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(
                            &serde_json::json!({"contents": s, "repositories": m})
                        )?
                    );
                } else {
                    print!("{}{}", render_survey(&s), render_map(&m, all));
                }
            }
            OrganizeCmd::Apply {
                dest,
                only,
                under,
                shard,
            } => {
                let mut plan = plan_saying_progress(&idx, &dest, under.as_deref())?;
                let (part, parts) = shard.unwrap_or((0, 1));
                if parts > 1 {
                    plan = organize::split(&plan, parts).swap_remove(usize::try_from(part)?);
                }
                let label = format!("{}/{parts}", part + 1);
                let outcome =
                    organize::apply_part(&idx, &plan, only.as_deref(), &label, &mut |event| {
                        match event {
                            organize::Event::Project { key } => println!("proyecto {key}"),
                            organize::Event::Step { step, skipped, .. } => {
                                println!("  {} {step}", if *skipped { "ya hecho" } else { "paso" });
                            }
                        }
                        organize::ControlFlow::Continue(())
                    })?;
                let mut failed = 0;
                for p in &outcome.projects {
                    println!(
                        "{:?} {}  pasos {}+{} refs {} creadas, {} ya estaban, {} verificadas",
                        p.status,
                        p.key,
                        p.steps_done,
                        p.steps_skipped,
                        p.refs_written,
                        p.refs_present,
                        p.refs_verified
                    );
                    for c in &p.conflicts {
                        println!("  conflicto: {c}");
                    }
                    for note in &p.notes {
                        println!("  {note}");
                    }
                    if let Some(e) = &p.error {
                        failed += 1;
                        println!("  ERROR: {e}");
                    }
                }
                if failed > 0 {
                    anyhow::bail!("{failed} proyectos fallaron");
                }
            }
            OrganizeCmd::States { path, json } => {
                if let Some(line) = path
                    .as_deref()
                    .map(|p| missing_folder_answer(&idx, p))
                    .transpose()?
                    .flatten()
                {
                    anyhow::bail!(line);
                }
                let path = path.map(|p| p.to_string_lossy().into_owned());
                let states = organize::states(&idx, path.as_deref())?;
                if json {
                    println!("{}", serde_json::to_string_pretty(&states)?);
                } else {
                    println!(
                        "{} indexados, {} sin poder leer",
                        states.indexed, states.unreadable
                    );
                    for (category, n) in &states.counts {
                        println!("{category:<24} {n}");
                    }
                }
            }
        },
        Cmd::Reading(cmd) => read_command(&mut idx, &db, cmd)?,
    }
    Ok(())
}

/// The folder of the repository `given` names: a path as typed, else the indexed repository of that name, else what
/// [`workspace::locate`] finds for `<org>/<repo>` or a name under the home.
///
/// # Errors
/// Nothing has that name, or several do.
fn named_repo(idx: &Index, home: Option<&Path>, given: &str) -> Result<PathBuf> {
    let given = given.trim();
    if given.is_empty() {
        anyhow::bail!("indica el repositorio: su carpeta, <org>/<repo> o su nombre");
    }
    if Path::new(given).exists() {
        return Ok(PathBuf::from(given));
    }
    let by_name = match resolve_repo_name(idx, given) {
        Ok(root) => return Ok(PathBuf::from(root)),
        Err(e) => e,
    };
    workspace::resolve_repo_known(idx, home, Some(given)).map_err(|e| {
        if given.contains(['/', '\\']) {
            e
        } else {
            by_name
        }
    })
}

/// The root, as the index writes it, of the indexed repository `given` names.
///
/// # Errors
/// As [`named_repo`]; also when the repository found is not in the index.
fn indexed_repo(idx: &Index, home: Option<&Path>, given: &str) -> Result<String> {
    resolve_repo_name(idx, given).or_else(|_| {
        let root = git::canonical_root(&named_repo(idx, home, given)?)?;
        resolve_repo_name(idx, &root.to_string_lossy())
    })
}

/// `sounding repo log|files|refs|status|diff|rescan`, and the same six written at the root.
fn read_command(idx: &mut Index, db: &Path, cmd: RepoReadCmd) -> Result<()> {
    let home = newproject::home(db, None).ok();
    let home = home.as_deref();
    match cmd {
        RepoReadCmd::Rescan { repo } => {
            let roots: Vec<PathBuf> = if let Some(name) = repo {
                vec![PathBuf::from(indexed_repo(idx, home, &name)?)]
            } else {
                idx.repositories()?
                    .into_iter()
                    .map(|r| PathBuf::from(r.root))
                    .collect()
            };
            let mut outcome = ScanOutcome {
                found: roots.len(),
                ..ScanOutcome::default()
            };
            let total = roots.len();
            for (n, root) in roots.iter().enumerate() {
                print!("[{}/{}] ", n + 1, total);
                let read = read_repo(root, git::ScanLimits::default());
                store_read(idx, root, &read, &mut outcome)?;
                match &read {
                    Read::Snapshot(s) => {
                        println!(
                            "ok    {}  commits={}  files={}",
                            root.display(),
                            s.commits.len(),
                            s.files.len()
                        );
                        if s.cut_points > 0 {
                            println!("{}", cut_history_line(s.cut_points));
                        }
                    }
                    Read::Unreadable(u) => println!(
                        "skip  {}  {}  {}",
                        root.display(),
                        u.state.as_str(),
                        u.detail
                    ),
                    Read::Failed(e) => println!("fail  {}  {e}", root.display()),
                }
            }
            println!(
                "{} repositorios refrescados, {} actualizados, {} fallidos",
                outcome.found,
                outcome.indexed,
                outcome.failed.len()
            );
            match roots.as_slice() {
                [one] => strings_after(idx, db, strings::Scope::Under(one))?,
                _ => strings_after(idx, db, strings::Scope::All)?,
            }
        }
        RepoReadCmd::Log {
            repo,
            limit,
            offset,
            oids,
        } => {
            let id = repo_id(idx, &named_repo(idx, home, &repo)?)?;
            for c in idx.commits(id, offset, limit)? {
                if oids {
                    println!("{}", c.id);
                } else {
                    println!("{}  {}  {}", short(&c.id), c.author_name, c.summary);
                }
            }
        }
        RepoReadCmd::Files { repo } => {
            let id = repo_id(idx, &named_repo(idx, home, &repo)?)?;
            for f in idx.files(id)? {
                println!("{}", f.path);
            }
        }
        RepoReadCmd::Diff {
            repo,
            commit,
            numstat,
        } => {
            let d = git::commit_diff(
                &named_repo(idx, home, &repo)?,
                &commit,
                git::DiffLimits::default(),
            )?;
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
        RepoReadCmd::Status { repo } => {
            let d = git::worktree_diff(&named_repo(idx, home, &repo)?, git::DiffLimits::default())?;
            for f in &d.files {
                if f.binary {
                    println!("-\t-\t{}", f.path);
                } else {
                    println!("{}\t{}\t{}", f.additions, f.deletions, f.path);
                }
            }
        }
        RepoReadCmd::Refs { repo } => {
            let id = repo_id(idx, &named_repo(idx, home, &repo)?)?;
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

/// The release answer as text: the verdict, the counts, then what keeps the folder.
fn render_synergy(r: &synergy::Report, limit: usize) -> String {
    let mut out = format!(
        "{} repositorios comparados ({} con muy pocos archivos fuera); {} grupos con al menos {:.0}% del código en común{}\n",
        r.compared,
        r.too_small,
        r.groups.len(),
        r.min * 100.0,
        if r.copy_groups_left_out > 0 {
            format!(
                " (y {} grupos de copias de una misma historia, que une Organizar)",
                r.copy_groups_left_out
            )
        } else {
            String::new()
        }
    );
    for (i, g) in r.groups.iter().take(limit).enumerate() {
        let _ = writeln!(
            out,
            "\n{}. {} repositorios, {} historias — {}",
            i + 1,
            g.members.len(),
            g.histories,
            g.advice
        );
        for m in &g.members {
            let _ = writeln!(out, "     {}  ({} archivos)", m.root, m.files);
        }
        for p in g.pairs.iter().take(6) {
            let _ = writeln!(
                out,
                "     {:>3.0}%  {}  ↔  {}{}",
                p.share * 100.0,
                p.a,
                p.b,
                if p.same_history {
                    "  (misma historia)"
                } else {
                    ""
                }
            );
        }
    }
    if r.groups.len() > limit {
        let _ = writeln!(out, "\n… y {} grupos más", r.groups.len() - limit);
    }
    out
}

/// The map as text: the totals with their share, one line per top-level folder, then (with `all`) each repository
/// that is not in its place and where it goes.
fn render_map(m: &organize::DriveMap, all: bool) -> String {
    use std::fmt::Write as _;
    let pct = |n: usize, of: usize| {
        if of == 0 {
            0.0
        } else {
            n as f64 * 100.0 / of as f64
        }
    };
    let mut out = format!(
        "{}: {} repositorios (destino {})\n",
        m.folder, m.total, m.dest
    );
    for p in organize::Place::ALL {
        let n = m.by_place.get(p.as_str()).copied().unwrap_or(0);
        let _ = writeln!(
            out,
            "  {:<28} {n:>5}  {:>5.1}%",
            p.as_str(),
            pct(n, m.total)
        );
    }
    let _ = writeln!(
        out,
        "\n  {:<28} {:>5} {:>8} {:>8} {:>8} {:>8} {:>8}",
        "carpeta", "total", "sitio", "ya está", "traer", "anidado", "sin sitio"
    );
    for a in &m.areas {
        let n = |p: organize::Place| a.by_place.get(p.as_str()).copied().unwrap_or(0);
        let _ = writeln!(
            out,
            "  {:<28} {:>5} {:>8} {:>8} {:>8} {:>8} {:>8}",
            a.name,
            a.total,
            n(organize::Place::InPlace),
            n(organize::Place::Held),
            n(organize::Place::ToBring),
            n(organize::Place::Nested),
            n(organize::Place::NoPlace)
        );
    }
    if all {
        for r in m
            .repos
            .iter()
            .filter(|r| r.place != organize::Place::InPlace)
        {
            let _ = writeln!(
                out,
                "{} [{}] → {}{}",
                r.root,
                r.place.as_str(),
                r.target.as_deref().unwrap_or("-"),
                if r.why.is_empty() {
                    String::new()
                } else {
                    format!("  ({})", r.why.join("; "))
                }
            );
        }
    }
    out
}

fn human_bytes(b: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = b as f64;
    let mut u = 0;
    while v >= 1024.0 && u + 1 < UNITS.len() {
        v /= 1024.0;
        u += 1;
    }
    if u == 0 {
        format!("{b} B")
    } else {
        format!("{v:.1} {}", UNITS[u])
    }
}

fn render_survey(s: &git::Survey) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    let _ = writeln!(
        out,
        "{}: {} entradas, {}",
        s.folder,
        s.entries.len(),
        human_bytes(s.bytes)
    );
    let _ = writeln!(
        out,
        "  {:>10}  {:<24} {:>6} {:>8} {:>7} {:>6}  entrada",
        "tamaño", "tipo", "repos", "código*", "bundles", "zips"
    );
    for e in &s.entries {
        let name = std::path::Path::new(&e.path)
            .file_name()
            .map_or_else(|| e.path.clone(), |n| n.to_string_lossy().into_owned());
        let unread = if e.unreadable > 0 {
            format!("  ({} carpetas ilegibles)", e.unreadable)
        } else {
            String::new()
        };
        let _ = writeln!(
            out,
            "  {:>10}  {:<24} {:>6} {:>8} {:>7} {:>6}  {name}{unread}",
            human_bytes(e.bytes),
            e.kind.as_str(),
            e.repositories,
            e.loose_code,
            e.bundles,
            e.archives
        );
    }
    let _ = writeln!(out, "  * archivos de código fuera de todo repositorio");
    if s.repository {
        let _ = writeln!(
            out,
            "  {} es un repositorio: lo que no es otro repositorio es suyo",
            s.folder
        );
    }
    out.push('\n');
    out
}

fn render_keep(k: &organize::Keep, only: Option<&str>) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    let total = k.repos.len().max(1);
    let _ = writeln!(
        out,
        "{}: {} repositorios (destino {}, actividad: {} días)",
        k.folder,
        k.repos.len(),
        k.dest,
        k.active_days
    );
    for fate in organize::Fate::ALL {
        let n = k.by_verdict.get(fate.as_str()).copied().unwrap_or(0);
        let pct = n as f64 * 100.0 / total as f64;
        let _ = writeln!(out, "  {:<10} {n:>6} {pct:>6.1}%", fate.as_str());
    }
    let _ = writeln!(out, "Por motivo:");
    for fate in organize::Fate::ALL {
        let Some(kinds) = k.by_reason.get(fate.as_str()) else {
            continue;
        };
        let mut kinds: Vec<(&String, &usize)> = kinds.iter().collect();
        kinds.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
        for (kind, n) in kinds {
            let _ = writeln!(out, "  {:<10} {n:>6}  {kind}", fate.as_str());
        }
    }
    let _ = writeln!(out, "Por carpeta:");
    for (dir, counts) in &k.by_folder {
        let parts: Vec<String> = organize::Fate::ALL
            .iter()
            .filter_map(|f| {
                counts
                    .get(f.as_str())
                    .map(|n| format!("{} {n}", f.as_str()))
            })
            .collect();
        let _ = writeln!(out, "  {dir}: {}", parts.join(", "));
    }
    for fate in organize::Fate::ALL {
        if only.is_some_and(|o| o != fate.as_str()) {
            continue;
        }
        for r in k.repos.iter().filter(|r| r.verdict == fate) {
            let _ = writeln!(out, "{} [{}] {}", r.root, fate.as_str(), r.why.join("; "));
        }
    }
    out
}

fn render_release(rel: &organize::Release) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    let verdict = if rel.releasable {
        "se puede liberar"
    } else {
        "no se puede liberar"
    };
    let _ = writeln!(out, "{}: {verdict} (destino {})", rel.folder, rel.dest);
    for (state, n) in &rel.by_state {
        let _ = writeln!(out, "  {state}: {n}");
    }
    for r in rel.repos.iter().filter(|r| {
        !matches!(
            r.state,
            organize::RepoState::Kept | organize::RepoState::NothingToKeep
        )
    }) {
        let _ = writeln!(
            out,
            "{} [{}] {}",
            r.root,
            r.state.as_str(),
            r.missing.join("; ")
        );
    }
    for p in &rel.not_indexed {
        let _ = writeln!(out, "{p} [no está en el índice]");
    }
    if rel.outside_files > 0 {
        let _ = writeln!(
            out,
            "{} archivos fuera de todo repositorio ({} bytes), por ejemplo:",
            rel.outside_files, rel.outside_bytes
        );
        for f in &rel.outside_sample {
            let _ = writeln!(out, "  {f}");
        }
    }
    for p in &rel.unreadable {
        let _ = writeln!(out, "{p} [no se pudo leer]");
    }
    for r in rel.repos.iter().filter(|r| r.ignored_total > 0) {
        let _ = writeln!(
            out,
            "{}: {} entradas que git ignora (no las guarda ningún repositorio): {}",
            r.root,
            r.ignored_total,
            r.ignored.join(", ")
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use std::fs;

    use git2::{Repository, Signature, Time};

    use super::*;

    #[test]
    fn the_map_says_which_folder_it_reads_how_far_it_is_and_for_how_long() {
        // BUG-224: the map of a whole disk said nothing for more than 14 minutes
        let step = git::SurveyStep {
            entry: std::path::Path::new("disk/platform"),
            number: 3,
            total: 24,
            files: 1200,
            bytes: 3 * 1024 * 1024,
        };
        assert_eq!(
            map_progress_line(&step, std::time::Duration::from_millis(12_900)),
            "mapa: 3 de 24 · platform · 1200 archivos, 3.0 MB · 12 s"
        );
    }

    #[test]
    fn shard_takes_i_of_n_from_zero() {
        assert_eq!(parse_shard("1/4"), Ok((1, 4)));
        assert!(parse_shard("4/4").is_err());
        assert!(parse_shard("0/0").is_err());
        assert!(parse_shard("x").is_err());
    }

    fn parsed(args: &[&str]) -> Cmd {
        match Cli::try_parse_from(args) {
            Ok(cli) => cli.cmd,
            Err(e) => panic!("{args:?}: {e}"),
        }
    }

    #[test]
    fn a_relative_folder_is_read_as_its_absolute_path() {
        let here = std::env::current_dir().expect("cwd");
        let Cmd::Organize {
            cmd: OrganizeCmd::Keep { folder, dest, .. },
        } = parsed(&["sounding", "organize", "keep", "a", "--dest", "b"])
        else {
            panic!("keep")
        };
        assert_eq!((folder, dest), (here.join("a"), here.join("b")));
        let Cmd::Organize {
            cmd: OrganizeCmd::Plan { dest, under, .. },
        } = parsed(&[
            "sounding", "organize", "plan", "--dest", "b", "--under", "c",
        ])
        else {
            panic!("plan")
        };
        assert_eq!((dest, under), (here.join("b"), Some(here.join("c"))));
    }

    #[test]
    fn an_absolute_folder_stays_as_typed() {
        let typed = std::env::temp_dir()
            .join("a")
            .to_string_lossy()
            .into_owned();
        for text in [typed.clone(), typed.replace('\\', "/")] {
            let Cmd::Organizing(OrganizeCmd::Apply { dest, .. }) =
                parsed(&["sounding", "apply", "--dest", &text])
            else {
                panic!("apply")
            };
            assert_eq!(dest.as_os_str(), OsString::from(&text).as_os_str());
        }
    }

    #[test]
    fn a_grouped_command_at_the_root_is_the_old_form_of_the_same_one() {
        let args = |a: &[&str]| -> Vec<OsString> { a.iter().map(|s| OsString::from(*s)).collect() };
        let words = |form: &old_forms::OldForm| !form.old.starts_with('/');
        let help = parse(args(&["sounding", "--help"]))
            .err()
            .expect("help")
            .to_string();
        for form in old_forms::OLD_FORMS.iter().filter(|f| words(f)) {
            let (group, name) = form.new.split_once(' ').expect("a group and a command");
            assert!(name == form.old || form.old == "remove-worktree", "{name}");
            assert!(
                ["organize", "repo", "worktrees"].contains(&group),
                "{group}"
            );
            let typed = args(&["sounding", "--db", "x", form.old, "--help"]);
            let start = command_start(&typed).expect("a command");
            let found = old_forms::find(&slash_words(&typed, start)).expect("in the table");
            assert_eq!(found.old, form.old);
            let old = parse(typed).err().expect("help").to_string();
            let new = parse(args(&["sounding", group, name, "--help"]))
                .err()
                .expect("help");
            let options = |s: &str| s.split_once("Options:").map(|(_, o)| o.to_owned());
            assert!(options(&old).is_some());
            assert_eq!(options(&old), options(&new.to_string()), "{}", form.old);
            assert!(!help.contains(&format!("\n  {} ", form.old)), "{help}");
        }
        assert_eq!(old_forms::OLD_FORMS.iter().filter(|f| words(f)).count(), 17);
        assert!(help.contains("\n  organize "), "{help}");
        let now = args(&["sounding", "organize", "plan"]);
        assert!(old_forms::find(&slash_words(&now, 1)).is_none());
    }

    #[test]
    fn a_repository_is_named_by_its_folder_its_owner_and_name_or_its_name() {
        let dir = scratch("named-repo");
        let home = dir.join("home");
        let root = home.join("acme").join("tool");
        fs::create_dir_all(&root).expect("repo folder");
        let repo = Repository::init(&root).expect("init");
        commit(&repo, &root, "README.md", "fixture\n", 1_000);
        let mut idx = Index::open(&dir.join("index.sqlite")).expect("index");
        idx.save_snapshot(&git::snapshot(&root, git::ScanLimits::default()).expect("snapshot"))
            .expect("save snapshot");
        let whole = root.to_string_lossy().into_owned();
        for given in [whole.as_str(), "acme/tool", "tool", " TOOL "] {
            let found = named_repo(&idx, Some(&home), given).expect(given);
            assert!(workspace::same_folder(&found, &root), "{given}");
            let row = indexed_repo(&idx, Some(&home), given).expect(given);
            assert!(workspace::same_folder(Path::new(&row), &root), "{given}");
        }
        for given in ["", "  ", "absent", "acme/absent"] {
            assert!(named_repo(&idx, Some(&home), given).is_err(), "{given:?}");
        }
        // a repository on disk that the index does not hold is read, and `rescan` does not add it
        let other = home.join("acme").join("other");
        fs::create_dir_all(&other).expect("repo folder");
        Repository::init(&other).expect("init");
        assert!(named_repo(&idx, Some(&home), "acme/other").is_ok());
        assert!(indexed_repo(&idx, Some(&home), "acme/other").is_err());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn the_destination_of_a_clone_is_made_absolute() {
        let Cmd::Repo {
            cmd: RepoCmd::Clone { dest, .. },
        } = parsed(&[
            "sounding",
            "repo",
            "clone",
            "acme/tool",
            "--dest",
            "somewhere",
        ])
        else {
            panic!("a clone")
        };
        let dest = dest.expect("given");
        assert!(
            dest.is_absolute() && dest.ends_with("somewhere"),
            "{dest:?}"
        );
    }

    #[test]
    fn an_empty_folder_is_refused() {
        assert!(Cli::try_parse_from(["sounding", "keep", "", "--dest", "b"]).is_err());
        assert!(Cli::try_parse_from(["sounding", "apply", "--dest", ""]).is_err());
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sounding-cli-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create folder");
        dir
    }

    /// A fixed-time signature, so the same commit made in two repositories has the same id.
    fn sig(seconds: i64) -> Signature<'static> {
        Signature::new("t", "t@example.invalid", &Time::new(seconds, 0)).expect("signature")
    }

    fn commit(repo: &Repository, dir: &Path, file: &str, text: &str, seconds: i64) {
        fs::write(dir.join(file), text).expect("write");
        let mut index = repo.index().expect("index");
        index.add_path(Path::new(file)).expect("add");
        index.write().expect("write index");
        let tree = repo
            .find_tree(index.write_tree().expect("tree"))
            .expect("find tree");
        let parent = repo.head().ok().and_then(|h| h.peel_to_commit().ok());
        let parents: Vec<&git2::Commit<'_>> = parent.iter().collect();
        repo.commit(
            Some("HEAD"),
            &sig(seconds),
            &sig(seconds),
            "step",
            &tree,
            &parents,
        )
        .expect("commit");
    }

    #[test]
    fn repo_refresh_slash_resolves_the_repository_name_once() {
        let dir = scratch("slash-refresh");
        let root = dir.join("repo-one");
        fs::create_dir_all(&root).expect("repo folder");
        let repo = Repository::init(&root).expect("init");
        commit(&repo, &root, "README.md", "fixture\n", 1_000);
        let db = dir.join("index.sqlite");
        let mut idx = Index::open(&db).expect("index");
        idx.save_snapshot(&git::snapshot(&root, git::ScanLimits::default()).expect("snapshot"))
            .expect("save snapshot");

        let expanded = expand_slash_command(vec![
            "sounding".into(),
            "/repo".into(),
            "refresh".into(),
            "repo-one".into(),
            "--db".into(),
            db.as_os_str().to_owned(),
        ])
        .expect("expand slash command");
        let shown: Vec<String> = expanded
            .iter()
            .map(|s| s.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            shown,
            [
                "sounding",
                "repo",
                "rescan",
                "--repo",
                "repo-one",
                "--db",
                &db.to_string_lossy()
            ]
        );
        let _ = fs::remove_dir_all(dir);
    }

    /// Every slash form of the table is one the program takes, and it runs the command the table names.
    #[test]
    fn every_slash_form_runs_the_command_its_notice_names() {
        let dir = scratch("slash-old-forms");
        let root = dir.join("repo-one");
        fs::create_dir_all(&root).expect("repo folder");
        let repo = Repository::init(&root).expect("init");
        commit(&repo, &root, "README.md", "fixture\n", 1_000);
        let db = dir.join("index.sqlite");
        let mut idx = Index::open(&db).expect("index");
        idx.save_snapshot(&git::snapshot(&root, git::ScanLimits::default()).expect("snapshot"))
            .expect("save snapshot");
        idx.set_setting("destination", "D:/dest").expect("setting");
        let mut seen = 0;
        for form in old_forms::OLD_FORMS
            .iter()
            .filter(|f| f.old.starts_with('/'))
        {
            let mut args: Vec<OsString> =
                vec!["sounding".into(), "--db".into(), db.as_os_str().to_owned()];
            args.extend(form.old.split(' ').map(|w| {
                if w.starts_with('<') {
                    "repo-one".into()
                } else {
                    w.into()
                }
            }));
            let start = slash_start(&args).expect("a slash form");
            let found = old_forms::find(&slash_words(&args, start)).expect("in the table");
            assert_eq!(found.old, form.old);
            let out = expand_slash_command(args).unwrap_or_else(|e| panic!("{}: {e:#}", form.old));
            let command = form.new.split(' ').next().expect("a command");
            assert_eq!(out[1], command, "{}", form.old);
            let cli = Cli::try_parse_from(out);
            assert!(cli.is_ok(), "{}: {}", form.old, cli.err().expect("error"));
            seen += 1;
        }
        assert!(seen > 0);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_slash_form_keeps_the_index_that_was_typed() {
        let args = |a: &[&str]| -> Vec<OsString> { a.iter().map(|s| OsString::from(*s)).collect() };
        for typed in [
            args(&["sounding", "--db", "x", "/repos"]),
            args(&["sounding", "--db=x", "/repos"]),
            args(&["sounding", "/repos", "--db", "x"]),
            args(&["sounding", "/repos", "--db=x"]),
        ] {
            assert_eq!(
                expand_slash_command(typed.clone()).expect("expand"),
                args(&["sounding", "repos", "--db", "x"]),
                "{typed:?}"
            );
        }
        assert_eq!(
            expand_slash_command(args(&["sounding", "/repos"])).expect("expand"),
            args(&["sounding", "repos"])
        );
    }

    #[test]
    fn a_slash_in_an_argument_is_not_a_command() {
        let args = |a: &[&str]| -> Vec<OsString> { a.iter().map(|s| OsString::from(*s)).collect() };
        for plain in [
            args(&["sounding", "search", "/api"]),
            args(&["sounding", "--db", "x", "ask", "/login"]),
            args(&["sounding", "--db", "/x", "repos"]),
            args(&["sounding"]),
            args(&["sounding", "--db"]),
        ] {
            assert_eq!(
                expand_slash_command(plain.clone()).expect("as given"),
                plain
            );
        }
        assert_eq!(slash_start(&args(&["sounding", "/repos"])), Some(1));
        assert_eq!(
            slash_start(&args(&["sounding", "--db", "x", "/repos"])),
            Some(3)
        );
        assert_eq!(
            slash_start(&args(&["sounding", "--db=x", "/repos"])),
            Some(2)
        );
    }

    #[test]
    fn a_repository_is_named_by_its_folder_or_by_its_whole_path() {
        let dir = scratch("resolve-name");
        let db = dir.join("index.sqlite");
        let mut idx = Index::open(&db).expect("index");
        let roots = [dir.join("one").join("same"), dir.join("two").join("same")];
        for root in &roots {
            fs::create_dir_all(root).expect("repo folder");
            let repo = Repository::init(root).expect("init");
            commit(&repo, root, "README.md", "fixture\n", 1_000);
            idx.save_snapshot(&git::snapshot(root, git::ScanLimits::default()).expect("snapshot"))
                .expect("save snapshot");
        }
        let two = resolve_repo_name(&idx, "same").expect_err("two of that name");
        assert!(format!("{two:#}").contains("2 repositorios"), "{two:#}");
        for root in &roots {
            let found = resolve_repo_name(&idx, &root.to_string_lossy()).expect("by its path");
            assert!(workspace::same_folder(Path::new(&found), root), "{found}");
        }
        assert!(resolve_repo_name(&idx, "none").is_err());
    }

    #[test]
    fn search_names_the_repository_and_says_when_there_is_more() {
        let dir = scratch("search-name");
        let mut idx = Index::open(&dir.join("index.sqlite")).expect("index");
        let root = dir.join("Agenda-App");
        fs::create_dir_all(&root).expect("repo folder");
        let repo = Repository::init(&root).expect("init");
        commit(&repo, &root, "README.md", "fixture\n", 1_000);
        idx.save_snapshot(&git::snapshot(&root, git::ScanLimits::default()).expect("snapshot"))
            .expect("save snapshot");
        let (lines, cut) = search_lines(&idx, "agenda").expect("search");
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(
            lines[0].starts_with("repo ") && lines[0].contains("Agenda-App"),
            "{lines:?}"
        );
        assert!(!cut);
        assert!(search_lines(&idx, "nowhere").expect("search").0.is_empty());
        for n in 0..=SEARCH_MAX {
            commit(&repo, &root, &format!("many-{n}.txt"), "x\n", 2_000);
        }
        idx.save_snapshot(&git::snapshot(&root, git::ScanLimits::default()).expect("snapshot"))
            .expect("save snapshot");
        let (lines, cut) = search_lines(&idx, "many-").expect("search");
        let files = lines.iter().filter(|l| l.starts_with("archivo ")).count();
        assert_eq!((files, cut), (SEARCH_MAX, true));
    }

    #[test]
    fn an_index_from_the_environment_is_not_an_index_typed() {
        let env = OsString::from("x.sqlite");
        assert!(!db_typed(None, None));
        assert!(!db_typed(Some(Path::new("x.sqlite")), Some(&env)));
        assert!(db_typed(Some(Path::new("y.sqlite")), Some(&env)));
        assert!(db_typed(Some(Path::new("x.sqlite")), None));
    }

    /// BUG-208: what would be accepted and ignored is refused, or said.
    #[test]
    fn options_that_would_be_ignored_are_refused_or_named() {
        let bad = |a: &[&str]| Cli::try_parse_from(a).is_err();
        assert!(bad(&["sounding", "janitor", "--remote", "--sweep"]));
        assert!(bad(&["sounding", "janitor", "--remote", "--all"]));
        assert!(!bad(&["sounding", "janitor", "--remote", "--apply"]));
        assert!(!bad(&["sounding", "janitor", "--sweep", "--pushed"]));
        assert!(bad(&[
            "sounding",
            "scan",
            "--from-almanac",
            "F",
            "--depth",
            "2"
        ]));
        assert!(!bad(&["sounding", "scan", "--from-almanac", "F"]));
        assert!(check_fate_with_delete(Some("se queda"), true).is_err());
        assert!(check_fate_with_delete(Some("se va"), true).is_err());
        assert!(check_fate_with_delete(Some("borrado"), true).is_ok());
        assert!(check_fate_with_delete(Some("se queda"), false).is_ok());
        assert!(check_fate_with_delete(None, true).is_ok());
        assert_eq!(
            unused_with(
                "--done",
                &[("--from", true), ("--kind", false), ("--owner", true)]
            )
            .as_deref(),
            Some("aviso: --from, --owner no se usa con --done")
        );
        assert!(unused_with("--done", &[("--from", false)]).is_none());
    }

    /// BUG-214: a repository named beside `--all` was ignored, and the command acted on every one.
    #[test]
    fn a_named_repository_and_all_are_not_taken_together() {
        let bad = |a: &[&str]| Cli::try_parse_from(a).is_err();
        for cmd in ["janitor", "worktrees", "land"] {
            assert!(bad(&["sounding", cmd, "--all", "--repo", "o/x"]), "{cmd}");
            assert!(!bad(&["sounding", cmd, "--all"]), "{cmd}");
            assert!(!bad(&["sounding", cmd, "--repo", "o/x"]), "{cmd}");
        }
        assert!(bad(&["sounding", "sessions", "open", "one", "--all"]));
        assert!(!bad(&["sounding", "sessions", "open", "--all"]));
    }

    /// BUG-202: `--check` makes nothing, so it cannot be asked together with the end of a feature.
    #[test]
    fn feature_refuses_check_with_done() {
        assert!(Cli::try_parse_from(["sounding", "feature", "x", "--done", "--check"]).is_err());
        assert!(Cli::try_parse_from(["sounding", "feature", "x", "--done"]).is_ok());
        assert!(Cli::try_parse_from(["sounding", "feature", "x", "--check"]).is_ok());
    }

    #[test]
    fn worktrees_slash_resolves_an_indexed_name_without_a_projects_home() {
        let dir = scratch("slash-worktrees");
        let root = dir.join("repo-one");
        fs::create_dir_all(&root).expect("repo folder");
        let repo = Repository::init(&root).expect("init");
        commit(&repo, &root, "README.md", "fixture\n", 1_000);
        let db = dir.join("index.sqlite");
        let mut idx = Index::open(&db).expect("index");
        idx.save_snapshot(&git::snapshot(&root, git::ScanLimits::default()).expect("snapshot"))
            .expect("save snapshot");

        let expanded = expand_slash_command(vec![
            "sounding".into(),
            "/worktrees".into(),
            "repo-one".into(),
            "--db".into(),
            db.as_os_str().to_owned(),
        ])
        .expect("expand slash command");
        let shown: Vec<String> = expanded
            .iter()
            .map(|s| s.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            shown,
            [
                "sounding",
                "worktrees",
                "--repo",
                &git::canonical_root(&root)
                    .expect("canonical")
                    .to_string_lossy(),
                "--db",
                &db.to_string_lossy()
            ]
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_gitdir_once_recorded_at_its_parent_is_recorded_at_itself_and_the_parent_row_forgotten() {
        let dir = scratch("fixture-parent");
        let work = dir.join("work");
        fs::create_dir_all(&work).expect("mkdir");
        let repo = Repository::init(&work).expect("init");
        commit(&repo, &work, "a.txt", "a\n", 1_000);
        let fixtures = dir.join("fixtures");
        let gitdir = fixtures.join("simple.git");
        Repository::init_bare(&gitdir).expect("init bare");
        let mut remote = repo
            .remote_anonymous(&gitdir.to_string_lossy())
            .expect("remote");
        let head = repo.head().expect("head").name().expect("name").to_owned();
        remote
            .push(&[format!("{head}:{head}")], None)
            .expect("push");
        let cfg = gitdir.join("config");
        let text = fs::read_to_string(&cfg).expect("config");
        fs::write(&cfg, text.replace("bare = true", "bare = false")).expect("config");
        // the row an earlier scan wrote: the gitdir's snapshot under its parent's name
        let mut idx = Index::open_in_memory().expect("index");
        let mut old = git::snapshot(&gitdir, git::ScanLimits::default()).expect("snapshot");
        old.root = git::canonical_root(&fixtures).expect("root");
        idx.save_snapshot(&old).expect("save");
        let mut out = ScanOutcome::default();
        let read = read_repo(&gitdir, git::ScanLimits::default());
        store_read(&mut idx, &gitdir, &read, &mut out).expect("store");
        let roots: Vec<String> = idx
            .repositories()
            .expect("rows")
            .into_iter()
            .map(|r| r.root)
            .collect();
        let want = git::canonical_root(&gitdir).expect("root");
        assert_eq!(
            roots,
            vec![want.to_string_lossy().into_owned()],
            "{roots:?}"
        );
    }

    /// Two working copies of one project: the first is ahead by two commits; the second has a commit of its
    /// own, a stash and two uncommitted files.
    #[test]
    fn scanning_two_copies_then_duplicates_says_what_the_extra_copy_holds() {
        let origin = "https://github.com/Inovacc/Omni.git";
        let a = scratch("dup-a-longer-name");
        let b = scratch("dup-b");
        let repo_a = Repository::init(&a).expect("init");
        let mut repo_b = Repository::init(&b).expect("init");
        for (repo, dir) in [(&repo_a, &a), (&repo_b, &b)] {
            repo.remote("origin", origin).expect("remote");
            commit(repo, dir, "a.txt", "1\n", 1_000);
            commit(repo, dir, "b.txt", "2\n", 2_000);
        }
        commit(&repo_a, &a, "c.txt", "3\n", 3_000);
        commit(&repo_a, &a, "d.txt", "4\n", 4_000);
        commit(&repo_b, &b, "own.txt", "mine\n", 3_500);
        fs::write(b.join("a.txt"), "stashed\n").expect("write");
        repo_b.stash_save(&sig(5_000), "wip", None).expect("stash");
        fs::write(b.join("a.txt"), "dirty\n").expect("write");
        fs::write(b.join("untracked.txt"), "u\n").expect("write");
        let branch = repo_b
            .head()
            .expect("head")
            .shorthand()
            .expect("branch")
            .to_owned();

        let mut idx = Index::open_in_memory().expect("index");
        for dir in [&a, &b] {
            let snap = git::snapshot(dir, git::ScanLimits::default()).expect("snapshot");
            idx.save_snapshot(&snap).expect("save");
        }

        let text = duplicates_output(&idx, false).expect("text");
        assert!(
            text.contains("inovacc/Omni  [github:inovacc/omni]  2 copias"),
            "{text}"
        );
        let canonical_root = git::canonical_root(&a).expect("root");
        let copy_root = git::canonical_root(&b).expect("root");
        assert!(
            text.contains(&format!("canónica  {}", canonical_root.display())),
            "{text}"
        );
        assert!(
            text.contains(&format!("copia     {}", copy_root.display())),
            "{text}"
        );
        assert!(text.contains("aporta"), "{text}");
        assert!(
            text.contains(&format!("1 commit propio en {branch}")),
            "{text}"
        );
        assert!(text.contains("1 stash"), "{text}");
        assert!(text.contains("2 archivos sin confirmar"), "{text}");

        let json: serde_json::Value =
            serde_json::from_str(&duplicates_output(&idx, true).expect("json")).expect("parse");
        let copy = &json["projects"][0]["copies"][0];
        assert_eq!(json["projects"][0]["key"], "github:inovacc/omni");
        assert_eq!(copy["verdict"], "aporta");
        assert_eq!(copy["stashes"], 1);
        assert_eq!(copy["dirty"], 2);
        assert_eq!(copy["branches"][0]["own_commits"], 1);
        for dir in [a, b] {
            let _ = fs::remove_dir_all(dir);
        }
    }

    #[test]
    fn nothing_to_group_says_so_in_the_summary() {
        let idx = Index::open_in_memory().expect("index");
        let text = duplicates_output(&idx, false).expect("text");
        assert!(text.contains("0 proyectos con más de una copia"), "{text}");
    }

    #[test]
    fn depth_zero_is_no_limit() {
        assert_eq!(scan_depth(0), usize::MAX);
        assert_eq!(scan_depth(3), 3);
    }

    fn tree(name: &str) -> PathBuf {
        scratch(name)
    }

    /// One folder with a normal repository, an unborn one, a gitfile into a missing gitdir and a copy whose HEAD is
    /// gone: the scan indexes two, records two with their state and fails none.
    #[test]
    fn scanning_a_folder_classifies_what_cannot_be_read_instead_of_failing() {
        let dir = tree("states");
        let ok = dir.join("ok");
        let unborn = dir.join("unborn");
        let gitfile = dir.join("agent-ab12");
        let partial = dir.join("partial");
        for d in [&ok, &unborn, &gitfile, &partial] {
            fs::create_dir_all(d).expect("mkdir");
        }
        let repo = Repository::init(&ok).expect("init");
        repo.remote("origin", "https://github.com/Inovacc/Ok.git")
            .expect("remote");
        commit(&repo, &ok, "a.txt", "1\n", 1_000);
        Repository::init(&unborn).expect("init");
        fs::write(
            gitfile.join(".git"),
            "gitdir: C:/gone/.git/worktrees/agent-ab12\n",
        )
        .expect("write");
        let repo = Repository::init(&partial).expect("init");
        commit(&repo, &partial, "a.txt", "1\n", 1_000);
        fs::remove_file(partial.join(".git").join("HEAD")).expect("remove");

        let mut idx = Index::open_in_memory().expect("index");
        let outcome =
            scan_into(&mut idx, &dir, 3, git::ScanLimits::default(), &mut |_| {}).expect("scan");
        assert_eq!(
            (outcome.found, outcome.indexed, outcome.unreadable),
            (4, 2, 2),
            "{outcome:?}"
        );
        assert!(outcome.failed.is_empty(), "{outcome:?}");

        let s = organize::states(&idx, Some(&dir.to_string_lossy())).expect("states");
        for (k, n) in [
            ("with_origin", 1),
            ("unborn", 1),
            ("broken_gitfile", 1),
            ("partial_recoverable", 1),
            ("empty", 0),
        ] {
            assert_eq!(s.counts[k], n, "{k}: {s:?}");
        }
        let _ = fs::remove_dir_all(dir);
    }

    /// Two repositories under one root, scanned.
    fn two_scanned(name: &str) -> (PathBuf, Index) {
        let dir = tree(name);
        for sub in ["a", "b"] {
            let root = dir.join(sub);
            fs::create_dir_all(&root).expect("mkdir");
            let repo = Repository::init(&root).expect("init");
            commit(&repo, &root, "f.txt", "1\n", 1_000);
        }
        let mut idx = Index::open_in_memory().expect("index");
        let out =
            scan_into(&mut idx, &dir, 3, git::ScanLimits::default(), &mut |_| {}).expect("scan");
        assert_eq!(out.indexed, 2, "{out:?}");
        (dir, idx)
    }

    /// Empties a folder and leaves it in place, as BUG-160's was.
    fn empty_in_place(folder: &Path) {
        for entry in fs::read_dir(folder).expect("read_dir") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                fs::remove_dir_all(&path).expect("rm dir");
            } else {
                fs::remove_file(&path).expect("rm file");
            }
        }
    }

    fn roots_of(idx: &Index) -> Vec<String> {
        let mut v: Vec<String> = idx
            .repositories()
            .expect("rows")
            .into_iter()
            .map(|r| r.root)
            .collect();
        v.sort();
        v
    }

    /// BUG-15, BUG-160 (b): a scan after one of two repositories was emptied drops its row, names it and keeps the
    /// other.
    #[test]
    fn a_scan_after_a_repository_was_emptied_drops_its_row_and_keeps_the_other() {
        let (dir, mut idx) = two_scanned("prune-one");
        empty_in_place(&dir.join("a"));
        let mut pruned: Vec<String> = Vec::new();
        let out = scan_into(&mut idx, &dir, 3, git::ScanLimits::default(), &mut |e| {
            if let RepoEvent::Pruned(r) = e {
                pruned.push(r.to_owned());
            }
        })
        .expect("scan");
        assert_eq!(out.found, 1, "{out:?}");
        assert_eq!(pruned.len(), 1, "{pruned:?}");
        assert!(pruned[0].ends_with('a'), "{pruned:?}");
        let rows = roots_of(&idx);
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert!(rows[0].ends_with('b'), "{rows:?}");
        let _ = fs::remove_dir_all(dir);
    }

    /// A root left with no repository drops its rows, and the walk still finds none (`Cmd::Scan` then fails with
    /// «no git repository»).
    #[test]
    fn a_scan_of_a_root_left_with_none_drops_the_rows_and_finds_none() {
        let (dir, mut idx) = two_scanned("prune-all");
        empty_in_place(&dir.join("a"));
        empty_in_place(&dir.join("b"));
        let mut pruned = 0usize;
        let out = scan_into(&mut idx, &dir, 3, git::ScanLimits::default(), &mut |e| {
            if matches!(e, RepoEvent::Pruned(_)) {
                pruned += 1;
            }
        })
        .expect("scan");
        assert_eq!(out.found, 0, "{out:?}");
        assert_eq!(pruned, 2);
        assert!(roots_of(&idx).is_empty());
        let _ = fs::remove_dir_all(dir);
    }

    /// A folder whose `.git` is present keeps its row; a folder gone altogether loses it.
    #[test]
    fn pruning_keeps_a_row_whose_git_is_present_and_drops_one_whose_folder_is_gone() {
        let (dir, idx) = two_scanned("prune-keep");
        assert!(prune_gone_under(&idx, &dir).expect("prune").is_empty());
        assert_eq!(roots_of(&idx).len(), 2);
        fs::remove_dir_all(dir.join("a")).expect("rm");
        let gone = prune_gone_under(&idx, &dir).expect("prune");
        assert_eq!(gone.len(), 1, "{gone:?}");
        assert_eq!(roots_of(&idx).len(), 1);
        let _ = fs::remove_dir_all(dir);
    }

    /// BUG-179 (b): only an answer of the disk removes a row. A name with a NUL cannot be asked about on any
    /// system, and a relative path none of whose folders exists stands for a drive that is not connected.
    #[test]
    fn a_folder_that_cannot_be_asked_about_is_not_gone() {
        let unaskable = Path::new("sounding-179\0");
        assert!(unaskable.try_exists().is_err());
        assert!(!git_entries_answer(unaskable));
        assert!(!repository_is_gone(unaskable));
        assert!(!repository_is_gone(Path::new("sounding-179-no-drive/repo")));
    }

    /// BUG-175 (b): what `feature --done`, `feature --deliver`, `worktrees --finish` and `remove-worktree` run once
    /// their act has returned drops the row of the worktree whose folder was removed, in an index on disk, and keeps
    /// the row of a repository that is still there.
    #[test]
    fn removing_a_worktree_drops_its_index_row() {
        let dir = tree("forget-worktree");
        let worktrees = dir.join("worktrees");
        let (removed, kept) = (worktrees.join("acme_tool_x"), dir.join("acme").join("tool"));
        for root in [&removed, &kept] {
            fs::create_dir_all(root).expect("mkdir");
            let repo = Repository::init(root).expect("init");
            commit(&repo, root, "f.txt", "1\n", 1_000);
        }
        let db = dir.join("index.sqlite");
        let mut idx = Index::open(&db).expect("index");
        let out =
            scan_into(&mut idx, &dir, 3, git::ScanLimits::default(), &mut |_| {}).expect("scan");
        assert_eq!(out.indexed, 2, "{out:?}");

        // BUG-219: a session saved for each, and one whose worktree was already gone before this removal
        let earlier = worktrees.join("acme_tool_earlier");
        fs::create_dir_all(&earlier).expect("mkdir");
        for folder in [&removed, &kept, &earlier] {
            sessions::keep(&idx, "claude", folder).expect("session saved");
        }
        fs::remove_dir_all(&earlier).expect("gone before");
        let before = BeforeRemoval::read(&idx, vec![worktrees.clone()]);
        assert_eq!(before.sessions.len(), 1);

        // nothing was removed yet: both rows and every session stay
        assert!(forget_removed_worktrees(&idx, &before).is_empty());
        assert_eq!(roots_of(&idx).len(), 2);
        let saved = |idx: &Index| {
            idx.setting(index::SETTING_SESSIONS)
                .expect("read")
                .unwrap_or_default()
        };
        assert!(saved(&idx).contains("acme_tool_x"));

        fs::remove_dir_all(&removed).expect("the worktree's folder is removed");
        let gone = forget_removed_worktrees(&idx, &before);
        let after = saved(&idx);
        assert!(!after.contains("acme_tool_x"), "{after}");
        assert!(after.contains("acme_tool_earlier"), "{after}");
        assert_eq!(after.matches("\"dir\"").count(), 2, "{after}");
        assert_eq!(gone.len(), 1, "{gone:?}");
        assert!(gone[0].ends_with("acme_tool_x"), "{gone:?}");
        let left = roots_of(&idx);
        assert_eq!(left.len(), 1, "{left:?}");
        assert!(left[0].ends_with("tool"), "{left:?}");
        assert_eq!(
            organize::rows_under(&idx, &removed.to_string_lossy()).expect("rows"),
            0
        );
        drop(idx);
        let _ = fs::remove_dir_all(dir);
    }

    /// Two repositories with a worktree of the same name: without `--repo` both are named and none is chosen; with it,
    /// that one; a name nobody has is refused, and `remove` does not mix with the flags of the listing.
    #[test]
    fn a_worktree_to_remove_is_the_only_one_of_its_name_or_that_of_the_repository_given() {
        let dir = tree("remove-worktree-owner");
        let mut roots = Vec::new();
        for (name, worktrees) in [("one", &["both", "only"][..]), ("two", &["both"][..])] {
            let root = dir.join("acme").join(name);
            fs::create_dir_all(&root).expect("mkdir");
            let repo = Repository::init(&root).expect("init");
            commit(&repo, &root, "f.txt", "1\n", 1_000);
            for w in worktrees {
                repo.worktree(w, &dir.join(format!("acme_{name}_{w}")), None)
                    .expect("worktree");
            }
            roots.push(root);
        }
        let mut idx = Index::open(&dir.join("index.sqlite")).expect("index");
        scan_into(&mut idx, &dir, 3, git::ScanLimits::default(), &mut |_| {}).expect("scan");
        let same = |a: &Path, b: &Path| assert!(workspace::same_folder(a, b), "{a:?} {b:?}");

        let only = worktree_owner(&idx, None, "only", None).expect("only");
        same(&only, &roots[0]);
        let several = worktree_owner(&idx, None, "both", None)
            .expect_err("two")
            .to_string();
        for part in ["one", "two", "--repo"] {
            assert!(several.contains(part), "{several}");
        }
        let given = worktree_owner(&idx, None, "both", Some(roots[1].clone())).expect("two");
        same(&given, &roots[1]);
        assert!(worktree_owner(&idx, None, "only", Some(roots[1].clone())).is_err());
        assert!(worktree_owner(&idx, None, "nobody", None).is_err());
        // the repositories of the home are asked first, and an indexed worktree elsewhere still counts
        let home = &roots[1];
        assert!(worktree_owner(&idx, Some(home), "both", None).is_err());
        same(
            &worktree_owner(&idx, Some(home), "only", None).expect("elsewhere"),
            &roots[0],
        );
        assert!(worktree_owner(&idx, Some(home), "nobody", None).is_err());
        drop(idx);
        let _ = fs::remove_dir_all(dir);

        let takes = |a: &[&str]| Cli::try_parse_from(a).is_ok();
        assert!(takes(&[
            "sounding",
            "worktrees",
            "remove",
            "x",
            "--repo",
            "a/b"
        ]));
        assert!(takes(&["sounding", "worktrees", "--all", "--finish"]));
        assert!(!takes(&[
            "sounding",
            "worktrees",
            "--finish",
            "remove",
            "x"
        ]));
    }

    #[test]
    fn the_cut_history_line_counts_its_points() {
        assert_eq!(
            cut_history_line(1),
            "      su historia se corta en 1 punto: falta la anterior"
        );
        assert_eq!(
            cut_history_line(2),
            "      su historia se corta en 2 puntos: falta la anterior"
        );
    }

    /// BUG-175 (b): the report's last line counts the rows of folders that are gone, and says nothing at zero.
    #[test]
    fn the_duplicates_text_ends_with_the_rows_of_gone_folders() {
        let mut report = Report {
            generated_at: String::new(),
            projects: Vec::new(),
            nested: Vec::new(),
            possible_forks: Vec::new(),
            unclassified: Vec::new(),
            gone_rows: 0,
        };
        assert!(!render_report(&report).contains("ya no existen"));
        report.gone_rows = 3;
        let text = render_report(&report);
        assert_eq!(
            text.lines().last(),
            Some(
                "3 filas del índice son de carpetas que ya no existen: `sounding scan <carpeta que existe>` las quita"
            ),
            "{text}"
        );
    }

    /// BUG-160 (a): an intake whose source could not be removed (`Copied` with `--delete`) but was emptied leaves no
    /// row under the source; one whose `.git` is still there keeps it. `settle_source_rows` is the step `OrganizeCmd::Intake`
    /// runs per source with the outcome, so the test hands it `Copied` without needing a locked folder.
    #[test]
    fn an_intake_that_could_not_remove_an_emptied_source_drops_its_row_and_keeps_one_with_git() {
        let (dir, idx) = two_scanned("intake-copied");
        let rows = idx.repositories().expect("rows");
        empty_in_place(&dir.join("a"));
        let (a, b) = (
            dir.join("a").to_string_lossy().into_owned(),
            dir.join("b").to_string_lossy().into_owned(),
        );
        let gone = settle_source_rows(&idx, &rows, &a, organize::Carried::Copied, true).expect("a");
        assert_eq!(gone.len(), 1, "{gone:?}");
        let kept = settle_source_rows(&idx, &rows, &b, organize::Carried::Copied, true).expect("b");
        assert!(kept.is_empty(), "{kept:?}");
        let left = roots_of(&idx);
        assert_eq!(left.len(), 1, "{left:?}");
        assert!(left[0].ends_with('b'), "{left:?}");
        // without --delete the source is meant to stay: nothing is touched
        empty_in_place(&dir.join("b"));
        let none =
            settle_source_rows(&idx, &rows, &b, organize::Carried::Copied, false).expect("c");
        assert!(none.is_empty() && roots_of(&idx).len() == 1);
        let _ = fs::remove_dir_all(dir);
    }

    /// BUG-22: a folder that is not on disk is said so, with the index rows under it, instead of every category 0.
    #[test]
    fn states_of_a_missing_folder_says_so_with_the_rows_under_it_and_fails() {
        let dir = tree("states-missing");
        let root = dir.join("gone").join("repo");
        fs::create_dir_all(&root).expect("mkdir");
        let repo = Repository::init(&root).expect("init");
        commit(&repo, &root, "a.txt", "1\n", 1_000);
        let db = dir.join("index.sqlite");
        let mut idx = Index::open(&db).expect("index");
        idx.save_snapshot(&git::snapshot(&root, git::ScanLimits::default()).expect("snapshot"))
            .expect("save");
        drop(idx);
        let missing = dir.join("gone");
        // indexed, then gone from the disk
        fs::remove_dir_all(&missing).expect("remove folder");

        let idx = Index::open(&db).expect("index");
        let line = missing_folder_answer(&idx, &missing)
            .expect("answer")
            .expect("the folder is missing");
        assert_eq!(
            line,
            format!(
                "la carpeta no existe: {}; 1 filas del índice bajo ella",
                missing.display()
            )
        );
        assert_eq!(
            missing_folder_answer(&idx, &dir).expect("answer"),
            None,
            "a folder on disk gets no such answer"
        );
        drop(idx);
        let code = run([
            OsString::from("sounding"),
            "--db".into(),
            db.as_os_str().to_owned(),
            "states".into(),
            missing.as_os_str().to_owned(),
        ]);
        assert_eq!(code, 1);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn scan_into_names_its_stages_in_order() {
        let dir = tree("stages");
        for name in ["one", "two"] {
            let root = dir.join(name);
            fs::create_dir_all(&root).expect("mkdir");
            let repo = Repository::init(&root).expect("init");
            commit(&repo, &root, "a.txt", "1\n", 1_000);
        }
        let mut idx = Index::open_in_memory().expect("index");
        let mut seen: Vec<String> = Vec::new();
        scan_into(
            &mut idx,
            &dir,
            3,
            git::ScanLimits::default(),
            &mut |e| match e {
                RepoEvent::Searching(p) => seen.push(format!("searching {}", p.display())),
                RepoEvent::Found(n) => seen.push(format!("found {n}")),
                RepoEvent::Reading(i, n, _) => seen.push(format!("reading {i}/{n}")),
                _ => {}
            },
        )
        .expect("scan");
        assert_eq!(
            seen,
            [
                format!("searching {}", dir.display()),
                "found 2".to_owned(),
                "reading 1/2".to_owned(),
                "reading 2/2".to_owned()
            ]
        );
        let _ = fs::remove_dir_all(dir);
    }

    /// A writer the test can read while the timer thread still owns it.
    #[derive(Clone, Default)]
    struct Shared(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

    impl std::io::Write for Shared {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.lock().expect("lock").extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    impl Shared {
        fn lines(&self) -> usize {
            String::from_utf8_lossy(&self.0.lock().expect("lock"))
                .lines()
                .filter(|l| l.starts_with("la búsqueda sigue en "))
                .count()
        }
    }

    #[test]
    fn search_timer_speaks_while_the_walk_blocks_and_stops_when_told() {
        let out = Shared::default();
        let (stop, rx) = std::sync::mpsc::channel();
        let handle = spawn_search_timer(
            std::time::Duration::from_millis(50),
            out.clone(),
            PathBuf::from("X:/somewhere"),
            rx,
        );
        std::thread::sleep(std::time::Duration::from_millis(300));
        stop.send(()).expect("stop");
        handle.join().expect("timer ends cleanly");
        let at_stop = out.lines();
        assert!(
            at_stop >= 1,
            "no «la búsqueda sigue en» line before the stop"
        );
        std::thread::sleep(std::time::Duration::from_millis(150));
        assert_eq!(out.lines(), at_stop, "the timer wrote after the stop");
        assert!(
            String::from_utf8_lossy(&out.0.lock().expect("lock"))
                .contains("la búsqueda sigue en X:/somewhere desde hace ")
        );
    }

    #[test]
    fn search_timer_is_silent_when_stopped_before_the_first_interval() {
        let out = Shared::default();
        let (stop, rx) = std::sync::mpsc::channel();
        let handle = spawn_search_timer(
            std::time::Duration::from_secs(30),
            out.clone(),
            PathBuf::from("X:/somewhere"),
            rx,
        );
        stop.send(()).expect("stop");
        handle.join().expect("timer ends cleanly");
        assert_eq!(out.lines(), 0);
    }
}
