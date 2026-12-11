# Sounding closes the lifecycle gaps the sessions reported

*   **Author:** Dyam Marcano
*   **Status:** In Review
*   **Date:** 2026-12-11

--------------------------------------------------------------------------------

## Overview

Sounding is the tool that creates a branch and its worktree (`sounding feature`), ends them (`--done`, `--deliver`),
sweeps what piled up (`sounding janitor`) and handles repositories (`sounding repo`, `sounding new`). On 2026-12-11
the operator made it the owner of the whole life cycle of repositories, branches, pull requests and releases, and
told every session to report its pains to the `sounding` session. This document is the plan to close everything
they reported: 9 rows of `docs/BUGS.md` and 16 rows of `docs/BACKLOG.md`.

## The Problem

A session that changes one line of a document today runs eight acts, five of them by hand: `sounding feature`,
`git commit`, `git push`, `gh pr create --draft`, `gh pr ready`, `gh pr merge`, `git pull --ff-only` in the base
checkout, `sounding feature --done`. Each session repeats them in every feature, and each one found a place where
Sounding refused, answered wrongly or had no command. The reports group into five causes:

| Cause | Rows |
|---|---|
| 1. Sounding never fetches, so it judges against an old `origin/<base>` | BUG-127 (three reports), B-59 |
| 2. Sounding only finds repositories under the home folder | BUG-128, BUG-133, BUG-134, BUG-135, B-65 |
| 3. Sounding stops at the branch; the pull request is done by hand | B-39, B-58, B-67, BUG-131 |
| 4. An end that is not "merged" has no command | B-54, B-55, B-61, B-63, BUG-130 |
| 5. Around the branch: remote for a local repository, releases, stacks, search, the measuring instrument | B-50, B-53, B-56, B-57, B-60, B-62, B-64, B-66 |
| Wrong output | BUG-132, BUG-136, BUG-137 |

## Goals

*   Every row in the table above is closed. A row is closed when the command that fixes it has run on the
    repository named in the row (or one of the same shape) and its output is in the pull request that closes it.
*   A session takes a change from its first commit to merged, to ready for review, or to dropped, with Sounding's
    commands only. Measured: the eight acts above become three (`feature`, `feature --save`, `feature --deliver`).
*   Every Sounding command that takes `--repo` accepts a repository anywhere the index knows it, not only under
    `B:\platform`.
*   The passthrough shims of pull request 58 run on this machine, and `sounding passthrough report` over seven days
    lists no call of `gh pr`, `gh release`, `git tag`, `git branch -d`, `git worktree` or `git push` made by a
    session outside a Sounding command.

## Non-Goals

*   The string index's own debt (B-52) and the window's screens for these commands.
*   Replacing `git` for reading inside a worktree: `git status`, `git diff`, `git log` stay as they are.
*   Any other operating system. Windows first.
*   Deciding what is the operator's: the uncommitted files in the `specs` and `inovacc-core/ai` base checkouts, and
    whether a pull request is approved.
*   A background process that acts on repositories without a command.

## Open Questions

*   **Q1, who may merge.** `--deliver --merge` merges when GitHub allows it. The rule "a merge needs the operator's
    approval or a review recorded in the pull request" is not checked by Sounding. Wave 3 proposes that `--merge`
    refuses unless the pull request has an approving review or the repository is on a list the operator keeps
    (`sounding setting merge-own <org>/<repo>`). The operator decides whether that list exists.
*   **Q2, the shims.** Installing them renames `git.exe` and `gh.exe` for every session on the machine. Wave 6 does
    it only on the operator's word, after `sounding shims restore` has been proven on a copy.
*   **Q3, where a worktree of a repository outside the home goes.** This plan puts it in `<root>\worktrees`, where
    `<root>` is two folders above the repository (`D:\repos\dyammarcano\quilate` gives `D:\repos\worktrees`). For a
    repository with no `<org>` folder above it (`D:\Projects\planchet`) it is `<parent>\worktrees`
    (`D:\Projects\worktrees`). The operator may name another place.

## Critical User Journeys (CUJs)

### CUJ 1: A one-line document change

*   **Given**: a clean base checkout of `inovacc/casement`, the session in any folder.
*   **When**: the session runs `sounding feature bugs-row --repo inovacc/casement --kind docs`, edits one file, runs
    `sounding feature bugs-row --repo inovacc/casement --save -m "docs(bugs): …" docs/BUGS.md`, then
    `sounding feature bugs-row --repo inovacc/casement --deliver --merge`.
*   **Then**: the branch exists on the remote with one commit, a pull request was opened as a draft at the first
    save and marked ready at delivery, it is merged with a merge commit, the base checkout is at `origin/main`, the
    remote branch is pruned, the worktree and the local branch are gone. No `git` or `gh` was typed. The feature
    command for `--kind docs` did not clone submodules.

### CUJ 2: Ending a feature right after its pull request was merged elsewhere

*   **Given**: `feat/x` pushed, its pull request merged on GitHub a minute ago, no fetch since.
*   **When**: the session runs `sounding feature x --repo <org>/<repo> --done`.
*   **Then**: Sounding fetches `origin` first, sees the base holds the branch, removes the folder and the branch,
    and says the base checkout was brought up to date (or why not). With no network it says so and keeps the branch,
    naming the reason.

### CUJ 3: A repository outside `B:\platform`

*   **Given**: `D:\repos\dyammarcano\quilate`, indexed, with `origin`.
*   **When**: the session runs `sounding feature x --repo dyammarcano/quilate --kind docs --check`.
*   **Then**: the answer is `sí  docs/x  en D:\repos\worktrees\dyammarcano_quilate_x  desde main`, and the create
    command it prints uses `--repo dyammarcano/quilate`.

### CUJ 4: Dropping a pull request

*   **Given**: an open pull request whose content the base already holds, the operator's word to drop it.
*   **When**: the session runs `sounding feature desktop-stash --repo inovacc/motus --kind chore --drop`.
*   **Then**: the branch tip is written to `.git\sounding-janitor.log`, Sounding says how many commits the base does
    not hold, the pull request is closed with a comment naming the tip, the remote and local branches are deleted
    and the worktree is removed. When the base lacks commits, `--drop` refuses unless `--lose-commits` is given.

### CUJ 5: A release

*   **Given**: `inovacc/casement` at version 0.3.7, a clean base checkout.
*   **When**: the session runs `sounding repo release inovacc/casement --part patch --notes release-notes/v0.3.8.md`.
*   **Then**: the version is raised in the files the project declares, the release pull request is opened, and the
    command stops and prints the tag command it will run. With `--tag` (the publishing act, given by the operator's
    word) it tags the merge commit, pushes the tag, follows the workflow run to its end and prints the assets with
    their sha256.

## Technical Plan (Architecture)

The plan is six waves. Each wave is one or more features of `inovacc/sounding`, ends with `task check`, is
installed with `task install:cli`, and is proven on a real repository before the next wave starts. A wave that
fails its proof steps back; the next does not start.

```text
Wave 1  remote + resolution      ──►  every later command can trust origin and find any repository
Wave 2  wrong output             ──►  small, independent, can ship in parallel with wave 1
Wave 3  the pull request         ──►  save / deliver cover the middle of a feature
Wave 4  the other ends           ──►  drop, archive, squash-deliver, named remote sweep, ignored files
Wave 5  around the branch        ──►  publish a repository, releases, stacks, search
Wave 6  the shims                ──►  measure what still bypasses Sounding
```

### Wave 1: the remote and repository resolution

*   **One fetch helper** (`project::remote_sync`): runs `git fetch --prune origin` in the main checkout with a
    time limit of 30 seconds and returns `Fetched`, `Offline(reason)` or `NoOrigin`. It is called at the start of
    `worktree::done`, `deliver`, `janitor::inspect` (local) and `worktree::consult`. `Offline` never fails the
    command: the answer carries the line «no se pudo consultar origin (<reason>): se juzga con lo último conocido».
    Closes BUG-127.
*   **Base brought up to date** (B-59): after a fetch, when the main checkout is on the base, is clean and is only
    behind `origin/<base>`, `done` fast-forwards it (the code `deliver` already has at `workspace.rs:502`, moved to
    one function both use). When it is ahead or dirty the answer says so and changes nothing.
*   **Repository lookup** (BUG-133, BUG-135, B-65): `resolve_repo` (`crates/cli/src/workspace.rs:15`) tries, in
    order: an existing folder; `<home>\<org>\<repo>`; the index, for a repository whose `origin` is
    `<org>/<repo>` or whose path ends in `<org>\<repo>`; a bare name found once in the index. Two matches are an
    error that lists both paths.
*   **Worktree root by repository** (BUG-134): `worktrees_root` takes the repository's path, not the home. Under
    the home it is `<home>\worktrees` as today; elsewhere it follows Q3.
*   **Printed commands** (BUG-128, second half of BUG-136): every command Sounding prints for the person to paste
    names the repository as `<org>/<repo>` when the lookup above resolves that form back to the same folder, else as
    the path with forward slashes in double quotes.

### Wave 2: wrong output

*   BUG-132: `janitor --sweep --worktrees` counts the worktrees it removed, and the tables are computed after the
    sweep (or the pre-sweep table is headed «antes del barrido»).
*   BUG-136: `feature` writes the owner in the worktree's record (`.git\worktrees\<name>\sounding-owner`: the
    session's name from `CLAUDE_SESSION_NAME` or `--owner`, and the date). `open_notice` names the owner of each open
    worktree and only says «entrégalo» for the caller's own.
*   BUG-137: `sessions open` reports the name `sessions list` reports. The cause is not known; the first act of
    this item is to reproduce it with `sounding sessions open` and read `crates/cli/src/sessions.rs:419, 475, 910`.

### Wave 3: the pull request

`sounding feature <name>` gains the middle of a feature. All GitHub calls go through the `Forge` trait
(`crates/cli/src/workspace.rs:216`), which grows; nothing new shells out to `gh`.

*   **`--save -m <message> <paths…>`**: stages only the named paths in the feature's worktree, commits, runs the
    leak check over `origin/<branch>..HEAD` (the whole branch on the first push) by calling `gitleaks`, pushes the
    branch, and on the first push opens the pull request as a draft with the message as title and the done-signal
    (`--done-signal <text>`, else the first commit's message) as body. A leak finding stops before the push and
    prints `file:line` without the value. Closes B-39 and the commit half of B-65.
*   **`--evidence <file>`**: sets the pull request's description from a file. **`--ready`**: marks it ready for
    review. **`--checks`**: prints each check with its state and, for a failed job, the tail of its log read from the
    jobs API while the run is still going. Closes B-58 for pull requests.
*   **`--deliver`** (BUG-131, B-67): reuses the open pull request. The reported failure («already exists» from
    `create_pr`) means `open_prs` returned none for a pull request that existed; the first act is a test with the
    shape of motus #93 (a non-draft pull request opened by `gh pr create` from the same repository) against the
    `Forge` fake, then the fix where the filter at `workspace.rs:461` drops it. `--deliver` also marks a draft
    ready before merging.
*   **`--merge`** follows Q1.
*   **Documents skip submodules** (B-67): `feature --kind docs` does not run `git submodule update` unless
    `--submodules` is given.
*   **Issues** (the rest of B-58): `sounding repo issue <org>/<repo> --title … --body-file …` and
    `--comment <n> --body-file …`.

### Wave 4: the other ends

*   **`feature <name> --drop`** (B-55): as in CUJ 4.
*   **`janitor --remote --apply --branch <name>`** (B-55, second case): acts on the named remote branches only;
    no pull request of the repository is merged by that call.
*   **`janitor --sweep --archive`** (B-61): before deleting a local branch the base does not hold, creates the tag
    `archive/<branch>` at its tip; with `origin`, pushes the tag. The answer also says when every commit the branch
    alone holds changes only files whose blobs another branch already has.
*   **`feature <name> --deliver --squash`** (B-63): makes `<kind>/<name>-landed` from `origin/<base>` with the tip's
    tree as one commit, runs the leak check over that commit, pushes it, opens its pull request, and says which
    commits of the old branch stay only on this machine. The old branch is not deleted.
*   **Ignored files at `--done`** (B-54, BUG-130): a build output inside a nested package (`dist/` beside a
    `package.json` whose build script writes there) counts as rebuildable. For an ignored file no build remakes,
    `--done --keep-ignored` moves it to `<main checkout>\.sounding\kept\<feature>\<relative path>` and lists each
    move; without the flag the refusal names the flag.

### Wave 5: around the branch

*   **`repo publish <folder> --as <owner>/<name>`** (B-62): leak check over every ref, creates the private
    repository through the `github` client, adds `origin`, pushes the base branch.
*   **A base ahead of its remote** (B-50): `janitor --rescue-base` moves the commits `origin/<base>` lacks to
    `rescue/<base>-<date>`, leak-checks and pushes that branch, opens its pull request, and prints the reset
    command; the reset itself is not run.
*   **`feature --adopt <branch>`** (B-65): takes a branch made by hand: gives it a worktree and a draft pull request
    if it has none, and records the owner.
*   **`repo release <org>/<repo>`** (B-66): as in CUJ 5. The files that carry the version are declared per project
    in `.sounding\release.toml` (path and pattern for each); Sounding's and Casement's are written with this wave.
*   **`repo fetch-release <org>/<repo> <tag> --asset <pattern> --to <folder>`** (B-60): downloads the asset,
    checks it against the release's `.sha256` file and, when the release has a `.sig` and a public key is given,
    the signature; prints the path. A missing or wrong checksum is an error and the file is removed.
*   **`janitor --remote --stacks`** (B-56): per stack, the tip, the branches it contains in order with their own
    commit counts, the tips beside it, and the files that conflict with the base at each level.
*   **The index follows the home, and search reads descriptions** (B-53, B-64): `scan <home>` is run by `rescan`
    for every root the index knows; `search --about "<words>"` ranks projects by the words of their `README.md`,
    `AGENTS.md` and `specs/` taken from the string index.

### Wave 6: the shims

Pull request 58 is finished as its own description says (`sounding shims install|status|restore`,
`sounding passthrough report`), then installed on the operator's word (Q2). The report after seven days is the
measure of the fourth goal; each verb it still lists becomes a row.

## Alternatives Considered

### Alternative A: fix each row on its own, in the order it was reported

*   **Pros**: each fix is small and ships at once.
*   **Cons**: twelve rows touch `resolve_repo` and `deliver`; the functions would be rewritten many times, and the
    early fixes would be made against a Sounding that still does not fetch.
*   **Reason for Rejection**: Rejected by author: the shared causes are fixed once in wave 1.

### Alternative B: thin aliases over `gh` and `git`

*   **Pros**: a day of work; every `gh pr` verb available at once.
*   **Cons**: the session still decides which pull request, which base and when to stop; the leak check and the
    merge guard stay outside Sounding.
*   **Reason for Rejection**: Rejected by author: the rows ask for the decisions to live in the application.

### Alternative C: the shims first

*   **Pros**: the order of work comes from measured calls, not from reports.
*   **Cons**: replacing `git.exe` for nine live sessions before Sounding has the commands logs thousands of calls
    that are already known, and a defect in the launcher stops every session's git.
*   **Reason for Rejection**: Rejected by author: the reports already rank the calls; the shims measure what is
    left.

### Alternative D: a new `sounding pr` command group instead of flags on `feature`

*   **Pros**: mirrors `gh pr`; easy to discover.
*   **Cons**: a session would again have to say which pull request; `feature <name>` already identifies the branch,
    its worktree and its pull request.
*   **Reason for Rejection**: Rejected by author: one noun (`feature`) for one unit of work.

--------------------------------------------------------------------------------

## Non-Functional Requirements

*   **Secrets**: every push Sounding makes runs the leak check first and never prints a finding's value. A token is
    never written to a log; the passthrough log keeps flag names only.
*   **Acts that need a word**: a merge (Q1), a tag push (`--tag`), a delete of commits the base does not hold
    (`--lose-commits`), a base reset (never run), the shims (Q2). No wave weakens an existing guard.
*   **Network**: a fetch has a 30-second limit and its failure never fails a local command.
*   **Compatibility**: no existing flag changes meaning. `resolve_repo` keeps its current order first, so every
    call that works today resolves to the same folder.
*   **Rollback**: each wave is one or more merged pull requests; `~/.local/bin/sounding.exe` is copied to
    `sounding.prev.exe` by `task install:cli` before it is replaced.

--------------------------------------------------------------------------------

### Additional Resources

*   `docs/BUGS.md` rev:088 and `docs/BACKLOG.md` rev:061 of `inovacc/sounding`: the rows.
*   Pull request 58 of `inovacc/sounding`: the shims.
*   `~/.claude/CLAUDE.md`, *Every branch lands on main and on the remote* and *Worktrees*: the rules these commands
    serve.

--------------------------------------------------------------------------------

## Detailed Implementation Plan

Each wave is delivered as the features listed, in this order. Tests are in the same file as the code they test,
as the repository already does.

### Target Files to Create/Modify

#### 1. `crates/project/src/remote_sync.rs` (Create), wave 1

*   **Type / Scope**: Rust module of the `project` crate.
*   **Proposed Changes**: `pub enum Synced { Fetched, Offline(String), NoOrigin }`;
    `pub fn fetch(main_dir: &Path, limit: Duration) -> Synced` running `git -C <dir> fetch --prune origin` with
    stdin closed and the child killed at the limit; `pub fn fast_forward_base(repo: &Repository, base: &str) ->
    Result<BaseStep, ProjectError>` returning `UpToDate`, `Moved { from, to }`, `Skipped(reason)`. Tests: a bare
    repository as `origin` in a temporary folder (fetched, pruned branch gone); a remote URL that does not exist
    (`Offline`); a repository with no `origin`; a base behind, ahead, and dirty.

#### 2. `crates/project/src/lib.rs` (Modify), wave 1

*   **Type / Scope**: crate root.
*   **Proposed Changes**: `pub mod remote_sync;`.

#### 3. `crates/project/src/worktree.rs` (Modify), waves 1, 2 and 4

*   **Type / Scope**: worktree life cycle.
*   **Proposed Changes**: wave 1: `done` (line 1118) and `consult` (line 351) call `remote_sync::fetch` first and
    carry its result in `Done` / `Verdict`; `done` calls `fast_forward_base`; `worktrees_root` (line 15) takes the
    repository path and applies Q3. Wave 2: `start_kind` (line 403) writes `sounding-owner`; `Feature` gains
    `owner: Option<String>`; `open_notice` (line 251) names owners. Wave 4: the rebuildable test near line 584
    accepts `dist` beside a `package.json` whose `scripts.build` names an output folder equal to it; a new
    `keep_ignored(repo, feature) -> Vec<Moved>`. Tests: BUG-127's shape (branch merged on the remote, no fetch
    before `done`); a repository outside the home for the root; the owner in the notice; the nested `dist`; an
    ignored `tmp/notes.txt` moved and listed.

#### 4. `crates/project/src/janitor.rs` (Modify), waves 1, 2, 4 and 5

*   **Type / Scope**: local janitor.
*   **Proposed Changes**: `inspect` (line 238) fetches first and records `Synced` in `Janitor`; `Swept` gains
    `removed_worktrees: usize` filled by `remove_worktrees` (line 991); `sweep` (line 474) takes `archive: bool`
    and tags before deleting; a new `rescue_base(path, now) -> Result<Acts, ProjectError>`. Tests: the three-branch
    sweep of BUG-132 counts three; an archived branch has its tag at the old tip; a base two commits ahead ends on
    a `rescue/` branch with the base untouched.

#### 5. `crates/project/src/remote.rs` (Modify), wave 5

*   **Type / Scope**: remote inventory.
*   **Proposed Changes**: `pub struct Stack { tip, contains: Vec<StackBranch>, beside: Vec<String> }` and
    `pub fn stacks(inv: &RemoteInventory, ancestry: &dyn Ancestry) -> Vec<Stack>`; `Ancestry` answers "is A an
    ancestor of B" and "commits only in A", implemented over the local clone after a fetch. Test: the specs shape
    (a chain of five, two side tips, one independent branch).

#### 6. `crates/cli/src/workspace.rs` (Modify), waves 1, 3 and 4

*   **Type / Scope**: the `feature`, `worktrees` and `janitor` commands.
*   **Proposed Changes**: wave 1: `resolve_repo` (line 15) takes the index and adds the two lookups; a new
    `repo_label(path) -> String` used by every printed command (lines 105 and 111 first); `deliver` (line 409)
    uses `remote_sync` in place of its own pull at line 502. Wave 3: `Forge` (line 216) gains `mark_ready`,
    `set_body`, `checks`, `close`, `comment`; `feature` handles `--save`, `--evidence`, `--ready`, `--checks`,
    skips submodules for `docs`; `deliver` marks ready, and the open-pull-request filter at line 461 is corrected
    after the test that reproduces BUG-131. Wave 4: `--drop`, `--deliver --squash`, `--done --keep-ignored`;
    `janitor` prints the count from `Swept` and the post-sweep table (lines 801, 1109). Tests against the fake
    `Forge` for each new flag, including: save with a leak finding does not push; drop with commits the base lacks
    refuses without `--lose-commits`.

#### 7. `crates/cli/src/save.rs` (Create), wave 3

*   **Type / Scope**: the `--save` act.
*   **Proposed Changes**: `pub fn save(feature: &Feature, message: &str, paths: &[PathBuf], forge: &dyn Forge,
    done_signal: Option<&str>) -> Result<String>`: stage, commit, leak check (`gitleaks detect --source <dir>
    --log-opts <range> --no-banner --redact`), push, open the draft on the first push. `gitleaks` missing from
    `PATH` is an error that names it; there is no flag to skip the check.

#### 8. `crates/cli/src/remote.rs` (Modify), waves 4 and 5

*   **Type / Scope**: `janitor --remote`.
*   **Proposed Changes**: `apply_repo` (line 425) takes `only: &[String]` and, when it is not empty, acts on those
    branches and merges nothing; `run` (line 167) prints stacks with `--stacks`.

#### 9. `crates/cli/src/repocmd.rs` (Modify) and `crates/cli/src/release.rs` (Create), wave 5

*   **Type / Scope**: `sounding repo`.
*   **Proposed Changes**: `repocmd.rs`: `publish`, `issue`. `release.rs`: `ReleaseFiles` read from
    `.sounding/release.toml`; `raise(part)`; `tag_and_follow`; `fetch_release` with the sha256 and signature
    checks. Tests: a version raised in four sample files; a wrong checksum removes the file and fails.

#### 10. `crates/cli/src/sessions.rs` (Modify), wave 2

*   **Type / Scope**: `sounding sessions`.
*   **Proposed Changes**: after the reproduction, `open` reads the name the same way `list` does (lines 419, 475,
    910 are where «claude la llama» is printed).

#### 11. `crates/cli/src/lib.rs` (Modify), every wave

*   **Type / Scope**: command-line definitions (`Feature` at line 131, `Janitor` at 229, `Repo` at 159).
*   **Proposed Changes**: the new flags and subcommands with their help text; `--save` conflicts with `--done`,
    `--deliver` and `--drop`; `--tag` requires the release subcommand; `--lose-commits` requires `--drop`.

#### 12. `crates/cli/src/strings.rs` and `crates/cli/src/ask.rs` (Modify), wave 5

*   **Type / Scope**: search.
*   **Proposed Changes**: `search --about` ranks projects by term hits in files named `README.md`, `AGENTS.md` or
    under `specs/`; `rescan` walks every root the index holds.

#### 13. `crates/cli/src/shims/*` (from pull request 58), wave 6

*   **Type / Scope**: passthrough shims.
*   **Proposed Changes**: the branch `feat/git-gh-shim` merged with `main`, compiled, its tests run, its
    done-signal proven on a copy of `git.exe` in a temporary folder before any install.

#### 14. `crates/app/src/selfcheck.rs` (Modify), waves 3 and 5

*   **Type / Scope**: self-check components (the `cli:` list near line 241).
*   **Proposed Changes**: the help of each new subcommand is a checked component.

#### 15. `crates/aihost/src/assets.rs` (Modify), waves 3, 4 and 5

*   **Type / Scope**: the plugin's skill and commands for Claude Code and Codex.
*   **Proposed Changes**: the `/sounding:feature` text names `--save`, `--deliver`, `--drop`; a new
    `commands/release.md`.

#### 16. `.sounding/release.toml` (Create), wave 5

*   **Type / Scope**: project configuration.
*   **Proposed Changes**: Sounding's own version files (`Cargo.toml`, `Cargo.lock`, `ui/package.json`,
    `ui/package-lock.json`), replacing what `scripts/release-version.ps1` knows.

#### 17. `AGENTS.md`, `README.md`, `docs/RELEASING.md`, `docs/BUGS.md`, `docs/BACKLOG.md` (Modify), every wave

*   **Type / Scope**: documents.
*   **Proposed Changes**: each wave removes the rows it closes, with the evidence in its pull request, and
    documents its commands; `docs/RELEASING.md` names `sounding repo release` in wave 5.

### Verification Plan

*   **Compilation/Build**: `task build:cli`.
*   **Unit Tests**: `task test` (narrowed while working: `task test -- -p project worktree`).
*   **Static Analysis & Linting**: `task lint`, `task fmt:check`; the three together are `task check`.
*   **Test Coverage Requirement**: every new public function has a test of its refusal path and of its success
    path; no percentage is set.
*   **E2E/Integration**: per wave, on real repositories after `task install:cli`:
    *   Wave 1: CUJ 2 on a throwaway branch of `inovacc/sounding`; CUJ 3's `--check` on
        `dyammarcano/quilate`.
    *   Wave 2: `janitor --sweep --worktrees` on three throwaway worktrees; `feature --check` in
        `inovacc-core/ai` naming the owner; `sessions open` then `sessions list`.
    *   Wave 3: CUJ 1 on `inovacc/sounding` with a real `docs/BACKLOG.md` row.
    *   Wave 4: CUJ 4 on a throwaway pull request of `inovacc/sounding`; `--archive` on a throwaway branch.
    *   Wave 5: `repo fetch-release inovacc/motus <latest tag>` compared with the sha256 `marina` computed;
        `janitor --remote --stacks --repo inovacc-shared/specs` compared with the answer of 2026-12-10.
    *   Wave 6: the shims' own done-signal.
    The machine results are reported as facts; the operator declares a wave accepted.

--------------------------------------------------------------------------------

*Drafted with EGM*
