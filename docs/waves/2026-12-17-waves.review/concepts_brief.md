# Concepts brief: waves 2026-12-17

Written by the session that collected the rows (steps 1 and 2 of `/project:waves:generate`), for the readers of
the review. It says why the rows were grouped this way, what was traded off and what was left out.

## What was read

- `docs/BUGS.md` at `5fad9d6`: 168 rows, no state column, read by their words as the earlier file read them
  (`docs/waves/2026-12-12-branch-lifecycle.md`, Register reading): closed 11, built with proof owed 79, open 78.
- `docs/BACKLOG.md` at `5fad9d6`: 85 rows; closed 2 (B-10, B-11), open 83. Crystallization debt (class 3) is the
  17 rows whose own text says so: B-42, 44, 45, 46, 48, 50, 51, 56, 58, 59, 60, 62, 66, 71, 73, 75, 76.
- One open issue (#1, no acceptance). No `docs/ROADMAP.md`.
- The product path, run on the installed program before anything else (`sounding worktrees --repo
  inovacc/sounding`, `sounding feature x --repo inovacc/sounding --kind docs --check`, `sounding janitor --repo
  inovacc/sounding`): no new defect.
- The one advisory open on GitHub that `docs/ISSUES.md` did not accept (Dependabot #9, vite, critical) was fixed
  before this run, as its own change (pull request #141). The other open alert (#1, glib) is accepted by
  `docs/ISSUES.md` I-18.

## The causes, by size

The open bug rows fall into a few causes by the module they change:

| Cause | Module | Rows not closed |
|---|---|---|
| A worktree's end, and the folder another process holds | `crates/project/src/worktree.rs`, `janitor.rs` | 67, 68, 70, 83, 85, 89, 150 open, and the built rows of the branch life cycle |
| `sessions open` and `sessions list` | `crates/cli/src/sessions.rs` | 38, 42, 44, 54, 55, 79, 101, 147 open; 37, 39, 41, 58, 59, 60, 137 built |
| `keep`'s verdict on a copy | `crates/organize/src/keep.rs` | 17, 97, 98, 99 open; 148, 168, 169 built |
| Where Organizar's apply writes | `crates/organize/src/apply.rs`, `plan.rs` | 9, 10, 110, 111, 112 open |
| What a copy's `copia/*` branches carry | `crates/organize/src/plan.rs`, `apply.rs` | 19, 94, 100 open |
| Organizar and the index are slow and silent | `organize`, `index`, `cli` | 1, 13, 20, 22, 23, 96, 113 open |
| The window and Lumi | `crates/app`, `ui` | 11, 102, 104, 105, 106, 107, 108 open |
| GitHub merge rules, drafts and the remote | `crates/project/src/remote.rs`, `workspace.rs` | 109, 118, 126, 139, 141, 142, 143, 144 open |
| `duplicates` and `intake` | `crates/organize` | 93, 95, 145, 153, 160 open |

## Why these four waves

1. **The folder another process holds.** Seven open rows from four sessions (`specs`, `platform`, `hubblr`,
   `motus`) describe one situation: a shell, a dev server or a session has its working directory in the
   worktree when `--done`, `--deliver` or `--finish` runs. Since BUG-73 the folder is renamed aside before
   anything is deleted, so nothing is half removed any more (`worktree.rs:1228-1265`). What is still missing is
   what the rows ask beyond that: the answer names the process (BUG-89), says what stays and how to end it later
   (BUG-150), `--finish` says what it did (BUG-83), and a worktree someone is working in is not read as finished
   (BUG-68). One new capability serves all four: the processes whose working directory is in a folder.
2. **`keep`'s verdict.** `keep` keeps copies the destination already holds: uncommitted files that `join`
   already carried into a `copia/*/wip` commit (BUG-99, live on `D:\extract-d7z\herald`, whose 12 files match
   `c2944a7` byte for byte), and ignored output a build makes (BUG-97). Two built rows of the same function
   (BUG-98, BUG-148) are proven with them, on the live copies, read-only.
3. **Where apply writes.** Two rows found by Codex on 2026-12-03 say apply can write outside the destination
   through a junction (BUG-111) or create a repository inside a checkout (BUG-112); BUG-9 says a source that is
   no longer a repository is still planned. All three are in `apply.rs` `item()` and `plan.rs` `plan_with`.
4. **What a copy's branches carry.** Sounding's own `copia/*` branches come back nested on every round (BUG-94,
   live in `D:\repos\dyammarcano\herald` and `D:\repos\dyammarcano\krov-rs`), and a copy's `wip` commit carries
   untracked build output, which GitHub then refuses (BUG-100).

## What was traded off

- **Sessions has more rows than waves 2 to 4.** Every proof of `sessions open` starts claude with
  `--remote-control <name>` (`crates/cli/src/sessions.rs:313`), which registers a session on the operator's
  claude.ai account: an act outside this machine, and the profile's standing go covers pull requests, merges and
  local installs only (`AGENTS.md:68-72`). It is deferred with that reason, and named under "Waiting on you".
- **Naming the holder needs code nobody has.** Searched `crates`, `shared`, `inovacc-shared`, `inovacc/almanac`
  and `inovacc/motus` for `RmGetList`, `RmRegisterResources`, `NtQueryInformationProcess` and
  `ProcessParameters`: no hit. Sounding lists processes only through `tasklist` (`sessions.rs:412-420`), which
  gives no working directory. The wave adds the `sysinfo` crate, whose `Process::cwd` reads another process's
  working directory on Windows, rather than hand-written `unsafe` code. A process that holds only a file in the
  folder (not its working directory) is not named.
- **A folder named `classes` is often source.** `D:\repos\atlassian\puppet-bamboo\spec\classes`,
  `D:\repos\atlassian\prettier\tests\classes` and others are tracked source. BUG-97's compiled classes are
  therefore judged by content (a folder whose files are all `.class`), not by name.
- **BUG-110 is left out.** It needs the window: Aplicar would send the plan it showed. The console program
  computes and applies in one call.
- **Rows whose fix is on main and whose row still says Open** (BUG-84, BUG-91, BUG-101) are checkoff lines, not
  items: no wave of this run has room, and BUG-101's proof needs a claude tab.

## What is left out

Every other open row is "not reached" or excluded in the file, with its class. The window, performance,
GitHub-remote, `duplicates`/`intake` and sessions causes wait for later runs.
