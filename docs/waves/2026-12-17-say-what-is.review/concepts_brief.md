# Concepts brief: waves 2026-12-17, second file (`say-what-is`)

Written by the session that collected the rows (steps 1 and 2 of `/project:waves:generate`), for the readers of the
review, and brought to the resolved file after EGM stage 5 (`goldfish_review_report.md`) and Codex's plan judgement
(`codex_plan.md`). It says why the rows were grouped this way, what was traded off and what was left out.

## What was read

- `docs/BUGS.md` at `6e7a5ca`: 168 rows, read by their words as `docs/waves/2026-12-17-waves.md` read them, with
  one refinement asked by the calling session: a row whose own words cite `(PR #N, wave k item x)` of a sealed file,
  and whose item reads `proven` or `already built` in that file's ledger, is *verdict owed* and excluded. Each of the
  35 was checked against the ledger it cites. Result: closed 11, verdict owed 35, built with proof owed 59, open 63.
- `docs/BACKLOG.md` at `6e7a5ca`: 85 rows, closed 2, open 83. Issue #1 (no acceptance). No `docs/ROADMAP.md`.
- Filed in this branch: BUG-172 (`92e95e0`), from the `warden` session's report, and B-87 to B-92 (d41b679), the work
  only stalled pull requests hold. Total 248.
- The calling session ran the product path before this run: no live defect, so class 1 is empty.
- Read-only facts taken while writing: three answers of the installed `sounding` (BUG-87's owner error, BUG-143's
  `1	1	crates/safe`, BUG-22's zeros after 14.4 s on a missing folder); `Get-Acl` on the folders the ownership rows
  name (all owned by `S-1-5-21-1848885711-…-1001`, not by the current user, except `B:\platform\inovacc\sounding`);
  `D:\extract-d7z` still exists with 4 entries; `D:\repos\_staging` and `B:\projects` are gone.

## The causes, by size

Rows not closed and not verdict owed, grouped by the reason of the defect. A row in no group here was not grouped
in this run and is not reached.

| Cause | Module | Rows not closed |
|---|---|---|
| `sessions open` and `sessions list` | `crates/cli/src/sessions.rs` | 38, 42, 44, 54, 55, 79, 147 open; 37, 39, 41, 58, 59, 60, 137 built |
| A branch's end and its base checkout | `crates/project/src/worktree.rs`, `remote.rs`, `crates/cli/src/workspace.rs` | 109, 118, 126, 139, 141, 142, 143, 144, 172 open; 114, 117, 127, 149, 151, 154 to 159, 161, 166 built |
| A long command says nothing, or is slow | `organize`, `index`, `cli` | 1, 13, 20, 22, 23, 96, 113 open; 164 built (`land`) |
| The window and Lumi | `crates/app`, `ui` | 102, 104, 105, 106, 107, 110 open; 6, 57 built |
| `duplicates`, `intake` and the index's rows | `crates/organize`, `crates/cli/src/lib.rs` | 15, 93, 95, 145, 153, 160 open |
| The janitor's local acts | `crates/project/src/janitor.rs` | 24 to 35 built; 47 open by its words (built in wave 1 of the 2026-12-12 file); 123 open (a test that failed once) |
| A folder another Windows account owns | `crates/project`, `crates/organize`, `crates/git` | 5, 87, and part (b) of 143 |

## Why these four waves

The skill takes the cause with more rows first. Sessions is the largest and stays out for the reason the earlier
file gave: each proof starts claude with `--remote-control`, which registers a session on the operator's claude.ai
account.

1. **A branch and its base are read against the remote by ancestry only.** The branch-end cause is the next
   largest. Most of its rows need a write on GitHub to be proven (`janitor --remote --apply`, `--deliver --merge`),
   which this run may not do. Three rows can be proven on copies made afresh. A squash merge (BUG-109, and part (c)
   of BUG-139) and a rewritten base (BUG-118) both fail because `done` knows only ancestry. A squash and a rewrite
   both leave the branch's change in the base under other commit ids, so one content check serves both. The check is
   called only from `done` and `done_branch_only`; `against_base` and everything that reads `Feature.merged` stay
   ancestry-only (decision 8). BUG-118 adds the line that names the rewrite. BUG-141 (a base checkout apart from its
   remote, with uncommitted work, never mentioned by `worktrees` and `janitor`) is the same cause, reading the base
   against its remote, and the same file, so it is item 1.3 of this wave.
2. **What another Windows account owns is not named.** A submodule another account owns, which `status` counts as
   modified and nothing names (BUG-143 b), and a `--repo` folder another account owns, answered in libgit2's words
   (BUG-87). Both are an owner check on a folder another account owns. BUG-143's ownership cause is not falsified
   yet, so its item reproduces it first. Both proofs only read real folders.
3. **A long command says nothing.** The rows that ask for words, not speed: `scan` silent on `D:\extract-d7z`
   (BUG-96), `plan` with no count (BUG-113 a), `states` on a missing folder (BUG-22). The speed rows wait for a
   measurement (R7). BUG-96's item stays inside Sounding: stage lines and a timer, and the Before decides whether the
   stall is in the walk.
4. **The index keeps rows of repositories that are gone.** From the `duplicates`/`intake` cause, the two rows a
   scratch copy can prove: a scan never removes a row (BUG-15, BUG-160 b), and an intake that could not delete its
   source keeps the source's row (BUG-160 a). One function removes the rows of folders that are missing or no longer
   hold a Git tree, for `scan`, `intake --delete` and the window's «añadir carpeta».

Waves 2, 3 and 4 each depend on the one before through a shared file (`worktree.rs`, then `crates/cli/src/lib.rs`).

## What was traded off

- **Deleting a squash-merged branch.** `AGENTS.md:103-107` says nothing `--done` removes may be held nowhere else.
  A squash leaves the branch's commits outside the base. The default keeps that rule: the branch goes only when
  `origin/<branch>` holds its tip, and stays with a line otherwise. `--deliver --merge` judges the branch before it
  deletes the remote branch, so there the tip is still on `origin`. Where GitHub deletes the branch on merge and a
  plain `--done` runs later, the local branch stays. The operator may choose instead a local `archive/<name>` ref, or
  counting `refs/pull/*/head` (decision 5).
- **Empty branches.** Every feature starts with an empty commit that states its done-signal. A branch that changes
  no path would pass a content check by default, so such a branch is judged by ancestry only (decision 7).
- **The janitor, `worktrees`, `land`** keep judging by ancestry: the content check is not in `against_base`, so no
  listing reads extra trees and no sweep deletes by content (decision 8).
- **BUG-96's walk lives in another repository.** `git::discover` is `github::disk::discover` of
  inovacc-shared/github. Naming the folder inside the walk needs a callback there and a move of the pin at
  `.github/workflows/release.yml:56`. That waits for a later file, and only if item 3.1's Before shows the stall
  inside the walk (decision 11). This file changes nothing outside Sounding.
- **BUG-22's answer.** Refusing a missing folder with `scan`'s «cannot resolve» would hide the index rows still under
  it; the default says the folder is missing and how many rows lie under it (decision 14, the operator's).
- **`update_base`** is reached only through `--deliver --merge` or `land --apply`, so BUG-143 (a)'s proof and the
  line item 2.1 adds there have tests only; their proofs are left open (decision 2).
- **BUG-5** has the same cause as BUG-87 but needs a destination another account owns. On this machine those are
  under `B:\platform`, where a proof may not write. It waits.
- **BUG-164** (`land` prints as it goes) is built and belongs to wave 3's cause. Its proof needs a long run over
  clones whose origin is GitHub, which writes their fetched refs: it was not taken.
- **BUG-144 (b)** could be proven locally, but its seam is the `--remote` handling it shares with BUG-126 and
  BUG-142, which need GitHub writes. It waits with them.
- **BUG-172**, filed today, belongs to the branch-end cause (judged against refs fetched before the merge). It can
  only be reproduced through `--deliver --merge`, which merges on GitHub, so it is not reached.

## What is left out

Sessions, the window and Lumi (the window's part of BUG-113 included), the speed rows, the GitHub remote and
`--deliver --merge` rows, and the rest of `duplicates`/`intake` (BUG-93, 95, 145, 153) wait for later runs. B-68 is
not reached. The janitor's built rows (BUG-24 to 35) form a cause with no open row that needs code, so they make no
wave (the skill: a cause of only proof-owed rows gives no wave). BUG-123 asks for a test to stop failing, which no
proof on real data can show. Every row is in the file's count, either in this run, excluded with its class, or not
reached: 11 + 0 + 46 + 191 = 248.
