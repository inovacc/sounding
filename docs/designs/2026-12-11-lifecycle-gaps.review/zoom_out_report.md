# Stage 5: Initial Zoom Out Review

* **Target:** `docs/designs/2026-12-11-lifecycle-gaps.md`, the draft committed on 2026-12-11
* **Reviewers:** `egm:egm-zoom-out` (ZO) and `egm:egm-inventive-catalyst` (IC), fresh and read-only
* **Verdict:** needs revision before stages 6 to 9. No Blocker. ZO: 12 Major, 7 Nit. IC: 10 Major, 4 Nit. They
  overlap on seven points; the list below merges them.
* **Checked by the author** means the reviewer's claim was looked up in the code after the review; the line is
  given. `not checked` means it was not.

## Merged findings

### Z-01 (ZO M1): the base fast-forward already exists

The plan proposes a new `fast_forward_base`. `janitor::sync_main` (`crates/project/src/janitor.rs:813`, flag
`--sync-main` at `crates/cli/src/lib.rs:240`) already moves `main` to `origin/main` only when it is a strict
ancestor, refuses a dirty checkout, and writes the old tip to the janitor log.

* **Fix:** `sync_main` takes the base name; `done` and `deliver` call it after the fetch; the `git pull` in
  `deliver` (`workspace.rs:503`) is removed.
* **Checked:** `pub fn sync_main(path: &Path, now: i64)` is at `janitor.rs:813`.
* **Disposition:** accepted.

### Z-02 (ZO M2): the GitHub operations already exist in the shared `github` crate

`pr_ready` (`pr_write.rs:683`), `pr_edit` (`:404`), `pr_close` (`:623`), `pr_comment` (`:457`), `pr_merge`
(`:518`), `pr_checks` (`pr.rs:1045`), `job_log` (`run.rs:288`), `watch_run` (`watch.rs:220`), `issue_create`
(`issue.rs:289`), `issue_comment` (`issue.rs:389`), `release_download` (`release.rs:869`, which checks the sha256
digest). Signature verification exists as `update::manifest::verify_artifact` (used at
`crates/cli/src/app_install.rs:48`). Creating a repository and pushing it exists as `publish` in
`crates/cli/src/newproject.rs`.

* **Fix:** each new `Forge` method only passes through; `fetch-release` is `release_download` plus
  `verify_artifact`; `repo publish` reuses `publish` with a leak check before it.
* **Checked:** every `github` function is at the cited line; `verify_artifact` is at `app_install.rs:48`. The
  `publish` function in `newproject.rs` was not checked.
* **Disposition:** accepted.

### Z-03 (ZO M3): two GitHub layers and several leak checks

`Forge` uses the `github` crate; `janitor --remote` shells out to `gh` (`crates/cli/src/remote.rs:11`) and already
has `pr_check` (`:299`), `tag_then_delete` (`:259`) and a gitleaks call in `diff_has_secret` (`:353`). The plan
extends both sides and adds a second leak check in `save.rs`. Two pushes skip the check: `janitor --sweep
--archive` pushing the tag of a branch that was never pushed, and `sounding new`.

* **Fix:** one GitHub interface for the lifecycle commands, or a stated reason for two; one function that
  leak-checks and then pushes, used by every push (branch, tag, publish, rescue, squash).
* **Checked:** the three functions are at the cited lines of `crates/cli/src/remote.rs`.
* **Disposition:** accepted.

### Z-04 (ZO M4, IC 1): the merge has two doors, and the three-act goal hangs on Q1

`janitor --remote --apply` merges on `project::remote::verdict` (mergeable, checks passed, no secret).
`--deliver --merge` calls `Forge::merge` with no check. Q1 invents a third rule and never cites B-41
(`docs/BACKLOG.md:49`), which already specifies the authorisation. `--deliver` also marks ready and merges in one
call, so nobody can review in between.

* **Fix A (ZO):** B-41 is the rule; it is implemented once in `verdict`; both doors call it.
* **Fix B (IC):** GitHub holds the gate (a required review plus auto-merge); `--deliver` marks ready and turns
  auto-merge on; the cleanup runs at the next `--done` or janitor run.
* **Disposition:** A accepted. B changes who merges and when, which is the operator's decision; it goes into Q1 as
  the second option.

### Z-05 (ZO M5, ZO M6, IC 2): where the fetch lives, and the boundary in AGENTS.md

* The fetch is placed inside `worktree::consult` and `janitor::inspect`, which are readers. `janitor --all` calls
  `inspect` for every repository, one after another; `feature` calls `consult` twice (`workspace.rs:99`, `:127`).
  The `project` crate uses libgit2 only; process spawning lives in `cli`.
* `AGENTS.md:48` says no code path may write to or fetch into a repository the app analyses, and lists each
  exception. The plan adds writes and does not amend that list.
* Killing `git fetch` at 30 seconds can leave lock files behind on Windows. Lock contention between two sessions
  would come back as `Offline`, and the command would judge with old data, which is BUG-127 again.
* **Fix:** fetch once per command in the `cli` layer and pass the result down; commands that only read (`--check`,
  the inventory) ask the remote without writing (`git ls-remote`, already used at `workspace.rs:450`); git's own
  network timeouts in place of a kill; a `Busy` result distinct from `Offline`; `AGENTS.md` Boundaries lists each
  new writing act, citing the operator's order in B-57.
* **Checked:** `AGENTS.md:48` holds the rule.
* **Disposition:** accepted. The reviewer's "skip the fetch when FETCH_HEAD is recent" is not adopted: it brings
  back a stale judgement.

### Z-06 (IC 3): BUG-131 is probably not in the filter

`GithubForge::open_prs` calls `pr_list`, which builds a search query (`github/src/pr.rs:791`, `repo:… is:pr`).
GitHub's search index lags, so a pull request opened moments earlier can be missing, and `create_pr` then answers
"already exists". A fake `Forge` cannot reproduce the lag.

* **Fix:** the pull request number is recorded in the worktree record when it is opened, and `--deliver` reads it;
  otherwise the lookup uses the repository's own `pullRequests(headRefName:)` (`prs_for_branch`, `pr.rs:886`,
  private today); "already exists" from `create_pr` becomes a hint to look the pull request up.
* **Checked:** `pr.rs:791` builds the search query; `fn prs_for_branch` is at `pr.rs:886` and is not public.
* **Disposition:** accepted. `inovacc-shared/github` becomes a target of the plan.

### Z-07 (IC 4): `--lose-commits` contradicts "no work is lost"

The tip written to the janitor log becomes unreachable once the branch is deleted, and `git gc` removes it.

* **Fix:** `--drop` creates and pushes `archive/<branch>` before deleting, as `janitor --remote --apply` does. The
  flag goes away. A tip whose history fails the leak check gets a local tag and a refusal that names it.
* **Disposition:** accepted.

### Z-08 (ZO M7, IC 5): `--keep-ignored` makes the base checkout dirty

Files moved to `<main checkout>\.sounding\kept\` are untracked files there; the clean test counts them
(`workspace.rs:493`), so the base would never be brought up to date again.

* **Fix:** keep them under `.git\sounding\kept\<feature>\`.
* **Disposition:** accepted.

### Z-09 (IC 6): the only measurement is the shim, last, with no baseline

Nothing shows that waves 1 to 5 changed anything, and the plan does not say how the shim tells Sounding's own git
calls from a session's.

* **Fix:** a baseline now from the session transcripts (B-40 already reads them); the shim only if the transcript
  count shows a gap.
* **Disposition:** the baseline is accepted. The shim stays in the plan: it is the operator's order (B-57).

### Z-10 (IC 7): a leak check with no exception path

A synthetic literal in an old commit blocks every later save. "The whole branch on the first push" is ambiguous.

* **Fix:** the first push scans `origin/<base>..HEAD`; exceptions live in a committed `.gitleaksignore` whose
  changes need a review.
* **Disposition:** the range is accepted. An ignore file touches the operator's secret rule; it becomes an open
  question.

### Z-11 (IC 8, ZO N1): the index lookup

Copies share an origin, so `<org>/<repo>` often matches two folders. The index knows about 70 of 967 projects
(B-53), and its fix is in wave 5, after the lookup that depends on it. A linked worktree under `D:\repos\worktrees`
may be indexed as a second match.

* **Fix:** reuse `local_roots` and `key_of` (`crates/cli/src/repocmd.rs:41`, `:54`); break ties with the canonical
  copy the `organize` crate computes; leave out linked worktrees and staging folders; move the rescan of B-53 into
  wave 1.
* **Checked:** both functions are at the cited lines.
* **Disposition:** accepted.

### Z-12 (IC 9): BUG-133 is misfiled

`inovacc-shared/specs` is under the home and already resolves (`workspace.rs:26`). The new lookup cannot be what
fixes the failed reopen.

* **Fix:** reproduce first, as for BUG-137.
* **Disposition:** accepted.

### Z-13 (ZO M12, IC 10): a dozen action flags on `feature`

The plan adds about twelve flags and declares three conflict rules. Some undeclared combinations delete a branch
or close a pull request.

* **Fix:** keep the noun and make the actions subcommands (`sounding feature save|deliver|drop|checks <name>`);
  the existing `--done` and `--deliver` stay as aliases.
* **Disposition:** accepted.

### Z-14 (ZO M8): wave 5 is outside the root problem

Stacks (B-56), squash delivery (B-63), search by description (B-64) and release download (B-60) rest on one report
each. The `Ancestry` trait and `.sounding/release.toml` are speculative; the latter leaves two sources of truth
beside `task version:next`.

* **Fix proposed:** the goal is waves 1 to 4; the rest go to their own designs or stay as rows.
* **Disposition:** the operator's goal is every row, so the rows stay. Each one is cut to its smallest form: no
  new trait where `Source::ahead_by` answers, and the release command calls the project's own `task version:next`.

### Z-15 (ZO M9): rows claimed closed that are only partly covered

B-39 has five parts and `--save` covers one. B-50 asks for the base's extra commits to be sorted into three groups
and only the third pushed. B-54(b), no empty folder left behind, is dropped. B-53's rescan does not reach the
projects the index does not know. B-41, B-46 (which B-66 repeats) and B-40 are not cited.

* **Fix:** a table of every row with each of its acceptance criteria and the wave item that covers it; a row not
  fully covered is marked partial, with what stays open.
* **Checked:** B-40, B-41 and B-46 are at `docs/BACKLOG.md:46`, `:49` and `:52`.
* **Disposition:** accepted.

### Z-16 (ZO M10): CUJ 1 promises a pruned remote branch that nothing deletes

* **Fix:** `deliver` deletes the head branch after the merge.
* **Disposition:** accepted.

### Z-17 (ZO M11): the rollback claim is false

`task install:cli` copies the new binary over `~/.local/bin/sounding.exe`. It keeps no previous copy.

* **Checked:** the task's two commands are `task: build:cli` and one `cp`.
* **Disposition:** accepted. The task gains the copy, and `Taskfile.yml` becomes a target.

### Nits

* **ZO N1:** `feature --adopt` collides with `janitor --adopt` (`lib.rs:245`); a new `release.rs` collides with
  `sounding release <folder>` (`lib.rs:420`) and `crates/organize/src/release.rs`. Accepted: other names.
* **ZO N2, IC 11:** Q3's "two folders above" rule is a guess. Use the scan root the index recorded, or the
  `destination` setting (`repocmd.rs:21`). CUJ 3 names a path where the repository does not live (Quilate is at
  `…\autonomous-quality-guardian-mcp`). Accepted.
* **ZO N3, IC 12:** `CLAUDE_SESSION_NAME` is not set. Checked: the session's environment has
  `CLAUDE_CODE_SESSION_ID` and no `CLAUDE_SESSION_NAME`. Accepted: the record holds the stable id and the name is
  shown through `sessions`.
* **ZO N4, IC 13:** the wave order contradicts itself (strict gating, yet wave 2 in parallel). Accepted: the order
  is by dependency.
* **ZO N5:** exact gitleaks flags, output strings and line anchors sit in the architecture section. Accepted: they
  move to the implementation section.
* **ZO N6:** the general `.sig` path, the `repo issue` alias and the blob detection of B-61 are small YAGNI items.
  Accepted: each is cut to what its row asks.
* **ZO N7:** `--drop` logs a remote act to the local janitor log; remote acts are logged to
  `%LOCALAPPDATA%\Sounding\remote-janitor.log`. Accepted: one log per kind of act.
* **IC 14:** the release is two calls with no state between them. Accepted: the first call records the intended
  tag in the release pull request; `--tag` reads it and tags that pull request's merge commit.

## Trade-offs the reviewers accept as real

* A squash delivery leaves the old commits on this machine only.
* The base reset in a rescue is never run.
* `Offline` keeps the branch.

## What happens next

The plan is rewritten with these dispositions before stages 6 to 9 run.
