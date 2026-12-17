# Readers' findings: docs/waves/2026-12-17-say-what-is.md

The findings of the two fresh readers of EGM stage 5, as the calling session handed them over, one heading per
reader. Their classes are in `goldfish_review_report.md` beside this file.

## Reader 1: egm-inventive-catalyst

1. CRITICAL, 4.1 (BUG-160 b) and decision 12: the item prunes only when the folder is missing, but BUG-160 reports a
   now-empty folder that still exists (`docs/BUGS.md:186`); the proof removes the folder with `Remove-Item`, which
   hides the gap. Use `organize::place::holds_git_tree` (`crates/organize/src/place.rs:23-28`), already used by
   `plan_with` (`plan.rs:367-374`); keep decision 12's guard; prove on an emptied folder.
2. MAJOR, 4.2 against decision 12: two removal rules; `remove_tree` can fail before `.git`
   (`crates/organize/src/intake.rs:312-317`), so 4.2 drops a repository still on disk. One rule: after `Copied` with
   `--delete`, `Cmd::Intake` runs the same prune on `t.root` (`crates/cli/src/lib.rs:2357-2364`).
3. MAJOR, 4.1 (and 3.1): the window's and Lumi's `add_folder` do not call `scan_into`; they use
   `cli::discover_roots`, `read_many`, `store_read` (`crates/app/src/organize_tools.rs:35-68`), and the window's re-read
   too (`crates/app/src/main.rs:786-802`). Put the prune in `cli::prune_gone_under(idx, root) -> Vec<String>`, called by
   both; reuse the prefix test at `lib.rs:2358-2361`.
4. MAJOR, 1.1 against decision 8: `against_base` sets `Feature.merged` in `list` (`worktree.rs:1055-1057`), which feeds
   `finished`/`delivered` (`:155-168`), the janitor's `--worktrees` removal (`janitor.rs:1061`), the janitor's finish
   and lock (`:1121-1133`), `land --apply` (`AGENTS.md:88-89`); and it adds a content comparison per listed worktree
   (`workspace.rs:1834`). Keep `against_base` ancestry-only; add `held_by_content` called only from `done`
   (`worktree.rs:1443-1453`) and `done_branch_only` (`:1506-1525`).
5. MAJOR, 1.1: a blob-by-blob test fails once `main` edits the same paths later. Use `repo.merge_commits(base, tip,
   None)`, no conflicts, `write_tree_to` equal to the base tree. Ancestry only for a branch that changes no path. Add a
   test with a later `main` commit to the same file.
6. MAJOR, decision 5 and 1.1: `--done` fetches with `--prune` (`workspace.rs:997-998`), and BUG-139's repository has
   `delete_branch_on_merge=true` (`BUGS.md:160`), so the squash case always stays. `tag_then_delete` keeps
   `archive/<name>` (`crates/cli/src/remote.rs:316-334`), and the janitor keeps `archive/` names
   (`janitor.rs:384-386`). Offer the operator: keep the tip under a local archive ref, then delete.
7. MAJOR, 2.2: BUG-143's ownership cause is "Not falsified" (`BUGS.md:164`); reproduce, then fix (`SKILL.md:118-119`).
   `status` reads via libgit2 (`crates/git/src/diff.rs:106-115`), which never yields «detected dubious ownership»;
   `diff_tree_to_workdir_with_index` (`diff.rs:136`) does not report failing submodule opens; `crates/git` disables
   owner validation only during open (`lib.rs:26-51`, `:284-298`), dropped before `worktree_diff` walks submodules.
   Falsify by holding the guard through `worktree_diff`; detect via `repo.submodules()` and `ErrorCode::Owner`; test
   the error via `git2::Error::new(ErrorCode::Owner, …)`.
8. MAJOR, 2.2: `carried` (`diff.rs:158-167`) already excludes a submodule at its recorded commit with only its own
   changes; `dirty_count`/`dirty_hash` apply it (`:154`, `:200`), `worktree_diff` does not (`:115-116`). Use `carried`
   in `status`.
9. MAJOR, 3.1 and decision 11: the design is fixed before the reproduction, ties the wave to another repository's
   merge, and omits the pin at `.github/workflows/release.yml:52-58` (`AGENTS.md:60-63`). Split: 3.1a stage lines and a
   timer in Sounding around `git::discover` (`lib.rs:864`); 3.1b only if the stall is in the walk, with the pin bump.
10. MINOR, 3.1 and 4.1: `scan_into` is also `sounding new`'s indexer (`newproject.rs:457`) and reports via `on_repo`
    `RepoEvent` (`lib.rs:832-838`, `:862`), printed by `Cmd::Scan` (`:2071-2088`). Add `RepoEvent` variants; the
    window maps them to its activity (`organize_tools.rs:52-66`).
11. MINOR, 3.2: `PlanOptions` derives `Debug, Clone` (`plan.rs:192-207`) and is rebuilt at `:378`; `apply` passes
    progress as a parameter (`apply.rs:78-90`). Add `plan_with_progress`.
12. MINOR, 1.2: the reflog's `@{1}` repeats the rewrite line forever; read `refs/remotes/origin/<base>` before
    `fetch_origin` and compare after (`workspace.rs:991-1007`), passing the line into `Done`.
13. MINOR, 2.3 and decision 9: say why these commands refuse a folder that `scan` reads (`crates/git/src/lib.rs:26-29`,
    `:275-298` against `worktree.rs:27-28`; the git CLI refuses on its own, `worktree.rs:585-596`,
    `workspace.rs:973-986`).

## Reader 2: egm-zoom-out

1. MAJOR, 1.1, decision 5 and BUG-139 (c): the ref is removed by `--done`'s `--prune` (`workspace.rs:997-998`), by
   `--deliver --merge` deleting the remote branch (`:1223`) before `worktree::done` (`:1225`), and by the rule that
   keeps only the default branch on the remote (`AGENTS.md:77-78`). Either (i) judge and end before
   `delete_remote_branch` (swap `:1223`/`:1225`) or (ii) count `ls-remote` `refs/pull/*/head`; mark BUG-139 (c)'s
   `--deliver --merge` half `part left open`.
2. MAJOR, 1.2 (BUG-118): changed paths taken from the merge base with the rewritten `base_ref` fail after
   `filter-repo`; a proof with `commit --amend --date` cannot show it. Take the paths from the merge base with the
   previous `origin/<base>`; prove with a rewrite that drops a file (`filter-branch --index-filter 'git rm --cached
   --ignore-unmatch <f>'`, then a force push to the scratch remote).
3. MINOR, 1.2 (c): `--done` only fetches and calls `worktree::done` (`workspace.rs:244-256`); `rev-parse main` is the
   same before and after. Checkoff (c); keep `rev-parse` as a regression check in the test.
4. MINOR, 1.2's proof: `git merge --ff-only origin/docs/rw-a` in `other` without a fetch first fails. Add `git fetch`.
5. MINOR, 1.1's seam: `remote_holds` (`janitor.rs:206-211`) is private; `list` computes `pushed`/`gone` via
   `janitor::on_remote` (`worktree.rs:1058-1060`). Use `f.pushed` in `done`, `on_remote` in `done_branch_only`.
6. MAJOR, 3.1's order and decision 11: the callback and the 10 s watchdog are designed before the reproduction; the
   folder has 4 entries now; waves 3 and 4 wait on the operator's merge only through `lib.rs`; the pin at
   `release.yml:56` is omitted. Limit 3.1 to the reproduction and the stage lines; the callback, the pin bump and part
   (b) later, only if the walk stalls.
7. MAJOR, 3.1's proof: "repositorios encontrados, or la búsqueda sigue en" passes when the stall does not reproduce.
   Require the stage line plus one outcome; "not reproduced" recorded; (c) open.
8. MAJOR, 3.2 (BUG-113 a): the count is only in the per-project loop (`plan.rs:485-487`); before it `plan_with` checks
   `exists`/`holds_git_tree` for every row (`:371-375`) and reads history in `group_min` (`:449-451`); the 830 s are
   unmeasured. A stage line before each step, then the count; the proof expects a first line within seconds. The
   window's «Calculando…» part left open (decision 3).
9. MINOR, 3.2: the callback in `PlanOptions` (`Debug, Clone`, `plan.rs:191-193`, copied at `:378-387`); pass it
   separately like `apply`'s `Event` (`apply.rs:78-90`).
10. MINOR, 3.1 and 4.1: `scan_into` prints; it is shared with Lumi's `add_folder` (`lib.rs:851-853`) and `sounding new`
    (`newproject.rs:457`). Add `RepoEvent` variants (`lib.rs:832-838`), print in `Cmd::Scan` (`:2071-2088`).
11. MINOR, 2.1: `janitor --sync-main` already words a diverged `main` (`janitor.rs:844-852`) and a dirty checkout
    (`:864-870`); the `--all` paths skip repositories with no worktrees or branches (`workspace.rs:1837-1838`,
    `:2300`). Reuse the wording or `base_lag_line`; say whether `worktrees --all` / `janitor --all` are covered.
12. MINOR, 2.2: it names the unreadable submodule in `status`, 2.1's base lines and `update_base`; the rows do not ask
    for the base lines; `update_base` (`workspace.rs:1313-1340`) runs only under `--deliver --merge` or
    `land --apply`, unreachable this run. Drop the base-lines surface; `update_base`'s naming: test, proof owed.
13. MINOR, 2.2: detection in `crates/git` translating git's text, but `crates/git` runs no git command. Open each
    submodule (nested too) with libgit2 and use `ErrorCode::Owner`, the same code item 2.3 maps; check whether
    `carried` (`diff.rs:158-180`) applied to `worktree_diff` (`:106-123`) stops counting `crates/safe`.
14. MINOR, 2.3 and decision 9: say why `feature` keeps the owner check (`git_in`, `workspace.rs:973-986`, obeys
    `safe.directory` anyway) while `crates/git` turns it off on purpose (`lib.rs:26-51`).
15. MINOR, the cut between waves 1 and 2: 2.1 shares wave 1's cause (concepts brief lines 28, 47) and file; move 2.1
    into wave 1; wave 2 = ownership.
16. MINOR, 3.3's default: refusing a missing folder hides the index rows under it (`states` filters by prefix,
    `states.rs:88`; BUG-15's 488 rows). Answer «la carpeta no existe; N filas del índice bajo ella»; add it as an
    operator decision with both options (the row asks it, `BUGS.md:30`).
17. MINOR, Not in this run: B-68's `part left open` is for a part of a row in this run (`waves-file.md:95-96`); B-68 is
    not in this run. Move it to not reached or give it its own class.
