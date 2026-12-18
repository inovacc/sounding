# Goldfish review resolve: docs/waves/2026-12-18-judge-fresh-state.md

EGM stage 5 resolve, for the waves file at e25bfea. The readers' findings are in `zoom_out_report.md`. The code behind
the findings that change a wave was read before they were classed. PROPOSE FIX means the change is already in the file.

## Reader 1: egm-inventive-catalyst

| # | Class | What changed, or why not |
|---|---|---|
| C-1 | PROPOSE FIX | `AGENTS.md:91-92` and decision 3 of the 2026-12-12 file read: a listing asks with `ls-remote` and writes nothing. Decision 8 rewritten; 2.3 fetches nothing; the fetch is named as the operator's option |
| C-2 | PROPOSE FIX | `keep.rs:10`, `:626`, `:1114-1115` read. Filed as BUG-173 and put first in wave 3 (3.1); the claim that an unknown verdict keeps a copy removed from the brief and corrected in BUG-95's row |
| C-3 | PROPOSE FIX, part ESCALATE | the listing marks a branch gone from origin; `git push -u` in 2.3. A squash merge reading `terminado` reverses decision 8 of the 2026-12-17 file, which is the operator's: escalated |
| C-4 | PROPOSE FIX | `worktree.rs:83-90` read: a local branch is required. BUG-163 is a code change now (2.2) |
| C-5 | PROPOSE FIX | one seam, `organize::duplicates`; the window compares off its lock; time before and after; the verdict of `rpm` named from a run of `keep`. Counts the index gives are left, and decision 9 says so |
| C-6 | PROPOSE FIX | every setup listed there corrected (1.2, 1.5, 2.3, 4.2 to 4.5, "pushed" is `push -u`) |
| C-7 | PROPOSE FIX | B-90 enters the run (2.1); the pool, the filter by record and the `--json` field are in 2.3 |
| C-8 | DECLINE | the session's name from claude's registry is a new source of identity that Codex lacks. Decision 6 says what a worktree opened without `--owner` shows |
| C-9 | PROPOSE FIX | decision 7: `--done` and `--deliver` take the worktree's own kind; test and proof `kin-c` |
| C-10 | PROPOSE FIX | 1.3: full names, compared exactly; test with `copia/a/fix/kin-d` |
| C-11 | PROPOSE FIX | the age line is gone; `janitor --all` asks for the repositories it prints |
| C-12 | PROPOSE FIX, part DECLINE | the `set-url` command is printed and only this project's rows are grouped. Setting the `workspace` value changes the canonical copy of every project: not part of BUG-145 |

## Reader 2: egm-zoom-out

| # | Class | What changed, or why not |
|---|---|---|
| Z-1 | PROPOSE FIX | same as C-1 |
| Z-2 | PROPOSE FIX | B-90 in 1.4 and 2.1 |
| Z-3 | PROPOSE FIX | same as C-4 |
| Z-4 | PROPOSE FIX | `workspace.rs:2265-2272` read: `sweep` is not called with nothing to sweep. `empty` has a `ghost` record; `--branch y` in the second call |
| Z-5 | PROPOSE FIX | `janitor.rs:841-854` read: the act returns first when `main` equals its remote. The remote moves first; a lock file makes the refused branch |
| Z-6 | PROPOSE FIX, part DECLINE | brief, goal and row corrected; `keep` was run on one copy (`rpm`: `espera`, a branch the destination lacks). Folders that are gone are dropped from the index by a scan since PR #151, so `duplicates` is left as it is |
| Z-7 | PROPOSE FIX | same as C-5; the helper covers reftable repositories |
| Z-8 | PROPOSE FIX | same as C-6; every feature is created before the remote moves |
| Z-9 | PROPOSE FIX | 1.5 proves the row's own case, ignored content |
| Z-10 | PROPOSE FIX | 4.2 rebuilt with `feat/y`, `feat/z` and the checked-out branch stated |
| Z-11 | PROPOSE FIX | same as C-9; 1.1 uses `WorktreeRule` |
| Z-12 | PROPOSE FIX | `stale_origin_line` is cited and reused; its test keeps holding, since nothing fetches |
| Z-13 | PROPOSE FIX | `blocked` uses the git count; `D:\repos\dyammarcano\rpm` has 0 uncommitted files and no linked worktree on 2026-12-18; the first fact has a scratch reproduction |
| Z-14 | PROPOSE FIX | wave 4 has a change of its own, B-61; BUG-71 is a checkoff; the open rows not reached are said to come later in order, none judged unbuildable |
| Z-15 | PROPOSE FIX, part CONTEST | BUG-36, 64, 114 and 117 are verdict owed with their lines; B-75 and B-8 are excluded. B-3 and B-86 stay open: their rows name parts not built |

## Escalated to the operator

- Whether a branch merged by squash should read `terminado` in the listing (C-3).
- Whether a listing may fetch (C-1, decision 8).

## Codex, the plan (`codex_plan.md`)

The first run read a truncated file and graded nothing: INCONCLUSIVE, run again with the order to read in ranges. The
second read the four waves and checked the counts (249 = 31 + 0 + 96 + 122).

| # | Class | What changed, or why not |
|---|---|---|
| 1.2 ACCEPTANCE | CONTEST | BUG-136 (b) was delivered in PR #136 and waits for the operator's verdict; "Rows in this run" says so. Nothing is left to build for it |
| 3.2 PROOF | PROPOSE FIX | a scratch proof of the three cases is added beside the live one |
| MISSING #1 | CONTEST | the issue has its line in the table of "Not in this run", class `no acceptance`, as the finding itself says |
