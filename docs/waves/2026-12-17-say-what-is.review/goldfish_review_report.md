# Goldfish review resolve: docs/waves/2026-12-17-say-what-is.md

EGM stage 5 resolve of the readers' findings in `zoom_out_report.md`, for the waves file at d41b679. Each finding's
cited code was read at that commit before it was classed. PROPOSE FIX means the change is already in the waves file.
The calling session's choices A1 to A7 are recorded in the file's decisions as defaults taken by the calling session,
with whose decision each one is.

## Reader 1: egm-inventive-catalyst

| # | Class | Code read | What changed in the waves file |
|---|---|---|---|
| 1 | PROPOSE FIX | `place.rs:23-28` (`holds_git_tree`), `plan.rs:371-375` (`plan_with` filters on `exists` and `holds_git_tree`), `BUGS.md:186` ("that now-empty folder") | Decision 12 and 4.1 prune rows whose folder is missing or no longer holds a Git tree; the proof empties the folder and leaves it in place (A7) |
| 2 | PROPOSE FIX | `intake.rs:312-317` (`remove_tree` error leaves `Copied`) | 4.2 runs 4.1's `prune_gone_under` on the source after `Copied`: one rule; a source whose `.git` is still there keeps its row (A7) |
| 3 | PROPOSE FIX | `organize_tools.rs:35-68` (`discover_roots`, `read_many`, `store_read`, no `scan_into`) | 4.1's prune is one public `cli::prune_gone_under`, called by `scan_into` and by `add_folder`; the window's call has its proof owed under decision 3. The window's re-read of the whole index (`main.rs:786-802`) is not given the prune: it reads known roots, not a folder |
| 4 | PROPOSE FIX | `worktree.rs:150-168`, `:1055-1060`; `janitor.rs:1119-1135` | Decision 8 rewritten: `against_base` stays ancestry-only; the content check is called only from `done` and `done_branch_only` (A1) |
| 5 | PROPOSE FIX | `worktree.rs:1440-1455` | 1.1's check is the in-memory `merge_commits(base, tip)`, no conflicts, merged tree equal to the base tree; its proof and test add a later `main` commit to the same file (A1) |
| 6 | ESCALATE | `workspace.rs:991-1000` (`fetch --prune`), `remote.rs:316-334` (`tag_then_delete`), `janitor.rs:1061` (`KEPT_PREFIXES` holds `archive/`; the finding's `:384-386` is that constant's earlier place) | Decision 5 lists the local `archive/<name>` ref as one of the operator's two options; the default keeps the branch with its line (A2) |
| 7 | PROPOSE FIX | `diff.rs:106-136`; `lib.rs:26-51`, `:284-298` | Item 2.1 (was 2.2) is "reproduce, then fix": Before, then the falsification by holding the owner guard through `worktree_diff`, then detection by `ErrorCode::Owner` on each submodule, nested ones too (A5) |
| 8 | PROPOSE FIX | `diff.rs:142-167` (`dirty_count` filters with `carried`; `worktree_diff` does not) | 2.1's change applies `carried` in `worktree_diff`, with a test (A5) |
| 9 | PROPOSE FIX | `.github/workflows/release.yml:52-58` (pin `14509fc…` at `:56`) | 3.1 is inside Sounding only; the shared crate's callback and the pin move are a later file's, only if the Before shows the stall in the walk; decision 11 rewritten; wave 3 needs nothing of the operator (A3) |
| 10 | PROPOSE FIX | `lib.rs:830-840` (`RepoEvent`), `newproject.rs:455-459` (silent callback) | 3.1's stages and 4.1's removals are new `RepoEvent` variants printed by `Cmd::Scan`; `sounding new` stays silent (A6) |
| 11 | PROPOSE FIX | `plan.rs:366-390` (`PlanOptions` rebuilt) | 3.2 adds `plan_with_progress` with the callback as its own parameter (A6) |
| 12 | PROPOSE FIX | `workspace.rs:240-258`, `:991-1000` | 1.2 reads `refs/remotes/origin/<base>` before `fetch_origin` and compares after, so the line is said once; the line is printed with `done_lines` in the `--done` path, not carried in `Done` |
| 13 | PROPOSE FIX | `workspace.rs:970-988` (`git_in`); `lib.rs:26-51` | 2.2 (was 2.3) says why these commands keep the owner check: they run git afterwards, and git refuses the folder on its own |

## Reader 2: egm-zoom-out

| # | Class | Code read | What changed in the waves file |
|---|---|---|---|
| 1 | PROPOSE FIX | `workspace.rs:1214-1226` (merge, `update_base`, `delete_remote_branch`, then `worktree::done`); `:1313-1340` (`update_base` pulls, no `--prune`) | Option (i) taken: `deliver` calls `worktree::done` before `delete_remote_branch`; option (ii) listed for the operator in decision 5; BUG-139 (c)'s `--deliver --merge` half is `part left open`, its `FakeForge` test kept (A2) |
| 2 | PROPOSE FIX | `workspace.rs:991-1000` | 1.2's check takes its merge base from the `origin/<base>` read before the fetch; the proof rewrites with `git filter-branch --index-filter 'git rm --cached --ignore-unmatch README.md' -- HEAD~3..main`, which drops a file |
| 3 | PROPOSE FIX | `workspace.rs:244-256` (fetch, `worktree::done`, nothing else) | BUG-118 (c) is a checkoff in its row; `rev-parse main` stays in 1.2's proof as a regression check |
| 4 | PROPOSE FIX | the proof's own steps | `git fetch origin` added in `other` before `git merge --ff-only` |
| 5 | PROPOSE FIX | `janitor.rs:215-222` (`on_remote` is `pub(crate)`, returns `(pushed, gone)`) | 1.1 uses `f.pushed` in `done` and `janitor::on_remote` in `done_branch_only` |
| 6 | PROPOSE FIX | `release.yml:52-58` | Same as reader 1 finding 9: 3.1 inside Sounding only, the operator's merge removed from wave 3 (A3) |
| 7 | PROPOSE FIX | the proof's own line | 3.1's proof requires the stage line within 1 s plus one outcome written into the ledger; "not reproduced" is an outcome, and part (c)'s fix stays open (A3) |
| 8 | PROPOSE FIX | `plan.rs:371-375`, `:445-451`, `:483-490` | 3.2 reports a stage before each step and the proof expects the first line within 5 s; the window's «Calculando…» is `part left open` (A6) |
| 9 | PROPOSE FIX | `plan.rs:366-390` | Same as reader 1 finding 11 (A6) |
| 10 | PROPOSE FIX | `lib.rs:830-840`, `newproject.rs:457` | Same as reader 1 finding 10 (A6) |
| 11 | PROPOSE FIX | `janitor.rs:840-872`; `workspace.rs:1834-1840`, `:2298-2302` | 1.3 (was 2.1) reuses `base_lag_line`'s line and cites the `--sync-main` wording; it says that under `--all` a repository skipped for having no worktree and no branch stays skipped |
| 12 | PROPOSE FIX | `workspace.rs:1313-1345` | The base-lines surface dropped from 2.1; `update_base`'s naming kept with a test, its proof `part left open` (decision 2) (A5) |
| 13 | PROPOSE FIX | `diff.rs:106-167` | Detection with libgit2 and `ErrorCode::Owner` on each submodule, nested too; `carried` applied to `worktree_diff`; the translation of git's text removed (A5) |
| 14 | PROPOSE FIX | `workspace.rs:970-988`; `lib.rs:26-51` | Same as reader 1 finding 13 |
| 15 | PROPOSE FIX | the wave table | BUG-141 is item 1.3 of wave 1 (3 items); wave 2 is the ownership cause (2 items) on `fix/name-other-owner`, depending on wave 1 for `worktree.rs` (A4) |
| 16 | PROPOSE FIX | `states.rs:88` region (prefix filter); `BUGS.md:30` | Decision 14 added, the operator's, with both options; default «la carpeta no existe: <path>; <N> filas del índice bajo ella», exit 1; 3.3 and its proof follow it |
| 17 | PROPOSE FIX | `~/.claude/skills/project-waves/references/waves-file.md:95-96` | B-68 moved to not reached (now 89 backlog rows there); excluded 47 → 46, not reached 190 → 191, 11 + 0 + 46 + 191 = 248. The parts left open of rows in this run (BUG-139 (c) half, BUG-143 (b) half, BUG-96 (b) and (c) halves, BUG-113 window part and (b)) are listed under that class and not counted again |

## Codex (plan)

Codex 0.172.0 judged the plan at 1cd4eb3 (`codex_plan.md`). All five findings applied to the waves file.

| # | Kind | Code read | What changed in the waves file |
|---|---|---|---|
| 1 | ALREADY-BUILT | `worktree.rs:2289-2300`, `:2367-2376`, `:1017-1032` | The two tests pin ancestry against `base_ref` (BUG-91 b) and contain no content check, so 1.1's change still stands. 1.1 now cites both and says they stay unchanged and must still pass, because the content check uses the same `base_ref` and only runs where ancestry says "not merged". Both positions, for the operator: Codex reads them as the behaviour being already built; the code shows ancestry only |
| 2 | PROOF | `workspace.rs:240-258`, `:991-1000` | 1.2 states part (b): the ancestor is `merge_base(tip, <earlier origin/<base> id>)`, and `merge_trees(ancestor, <rewritten origin/<base> tree>, <tip tree>)` must give no conflicts and a tree equal to the rewritten one |
| 3 | ACCEPTANCE | `workspace.rs:1313-1340` | BUG-143 (a) is now built at 1809d68 with its proof `part left open` (decision 2), because no proof on this machine runs `update_base`; listed under "Not in this run" with (b)'s `update_base` line; decision 2 reworded. Counts unchanged: the row stays in this run |
| 4 | PROOF | `lib.rs:830-840` | 3.1's timer is one function taking an interval, a writer and a stop signal; its test blocks for 300 ms at a 50 ms interval and asserts at least one «la búsqueda sigue en» line before the stop and none after, and none when the stop comes first |
| 5 | DEPENDENCY | `organize_tools.rs:35-68` | 4.1 builds the window's `add_folder` call with its own test in `crates/app`, its real-data proof owed under decision 3 (no row asks for the window, so no part left open); wave 4's dependency line names `crates/app/src/organize_tools.rs`; decision 12 says the same |

## Counts after the resolve

Waves: 1 (3 items), 2 (2), 3 (3), 4 (2). Rows in this run 11, unchanged. In this run 11 · in an undelivered wave of
an earlier file 0 · excluded 46 · not reached 191 · 11 + 0 + 46 + 191 = 248.

`docs/waves/2026-12-17-say-what-is.review/concepts_brief.md` was brought to the resolved file after Codex's plan
judgement: BUG-141 in wave 1, 3.1 inside Sounding only.

## Escalated

- Reader 1 finding 6, decision 5: when a branch the base holds by content has lost its remote branch, the default
  keeps it with its line. The operator's alternatives: keep the tip under a local `archive/<name>` ref and then delete
  it, or count `refs/pull/*/head` from `git ls-remote origin` as holding the tip. Pendiente de la decisión del operador.
- Decisions 8 and 14 are the operator's, defaults taken (8 by the calling session's A1; 14 from reader 2 finding 16).
