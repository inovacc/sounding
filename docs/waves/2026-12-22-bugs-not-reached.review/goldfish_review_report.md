# Goldfish review: the waves of 2026-12-22

Stage 5, two fresh read-only readers (opus), 2026-12-22: `egm:egm-zoom-out` (14 findings, none critical; 61 citations
checked, 58 held) and `egm:egm-inventive-catalyst` (13 findings, 2 critical). Neither compiled or ran anything. Each
claim about the code was read at its line before it was applied (`crates/cli/src/lib.rs:1799-1813`,
`crates/project/src/worktree.rs:217-219`, `crates/project/src/janitor.rs:1311` and `:429-441`,
`crates/cli/src/workspace.rs:2445-2450` and `:1589`, `crates/cli/src/lib.rs:2398`; `docs/BACKLOG.md` has 93 rows).

| # | Reader | Finding | Class | What was done |
|---|---|---|---|---|
| 1 | zoom-out 1 | the backlog has 93 rows, B-93 and B-94 filed after the last reading: the counts are two short | PROPOSE FIX | filed since 6, total 255, not reached 91 |
| 2 | zoom-out 2, catalyst 1 | 1.1's proof asks no remote (no worktree record), quotes the wrong words, and `tasklist` shows no parent | PROPOSE FIX | a worktree is made first; the line is `aviso: origin no contestó`; the process is looked for by its command line (`sleep 297`); the item says its evidence is the falsified test |
| 3 | catalyst 2 | 1.1's test asserts only an absence | PROPOSE FIX | a `<started>` file must exist; margins widened |
| 4 | zoom-out 3, catalyst 3 | 1.2's proof cannot show the wrong line | PROPOSE FIX | expects `[espera]` with «no se pudieron leer sus stashes»; the test uses the same staging as the proof; a Before reading `[se queda]` changes the staging first |
| 5 | catalyst 4, 5; zoom-out 10 | 1.3 (e) through a transaction loses the config and reflog removal and needs a tag | PROPOSE FIX | (e) is now a comparison of the tip inside `delete_branch`, through `Branch::delete` |
| 6 | catalyst 6; zoom-out 10 | 1.3 (a)'s test passes without the change; the window is narrowed, not closed; (c) decided before anyone looked | PROPOSE FIX | the test puts the tag on the tip and asserts the words; the row will say narrowed; (c) is decided by the Before; the proof says it covers (c) only |
| 7 | zoom-out 11 | 1.4 accepts both outcomes | PROPOSE FIX | on 5 of 5 the row stays open, and the item says so |
| 8 | catalyst 7, 8; zoom-out 9 | 2.1: not all ends, no index in `worktrees`, a drive not mounted counted as gone, `feature` refused without `--estimate` | PROPOSE FIX | one `prune_gone_under` after the four commands, in `lib.rs`; the two other ends named as left open; an ancestor must exist; `--estimate 1h`; `P states` shows the row went |
| 9 | catalyst 9; zoom-out 12 | 2.2's rule can name another repository; no command named; language | PROPOSE FIX | the candidate's own `gitdir` back-pointer must name this worktree; `P states`; English detail; a second test |
| 10 | catalyst 10; zoom-out 4 | 2.3 misses a path into the copy; the control cannot reach `[se va]`; waits or stays | PROPOSE FIX | the folder or below it; commits dated 2026-01-01; decision 6 says waits and why, and that any indexed repository holds |
| 11 | catalyst 11 (critical) | 2.4 changed `search.rs`, which the live `ask` does not reach | PROPOSE FIX | the lookup is before the branch at `lib.rs:1799`, on the index's paths |
| 12 | catalyst 12 (critical); zoom-out 5 | 3.1: `--finish` removes only merged branches, so the staged worktree stays and the line would name delivered work | PROPOSE FIX | the line is on the removal by name (`Cmd::RemoveWorktree`), only for a branch the base does not hold, one `open_prs(branch)` call; the proof is owed when GitHub has no such branch |
| 13 | catalyst 13; zoom-out 6 | 3.2: `--check` has no forge and would say `no` while `feature` creates; a new `Forge` method duplicates `Source::meta` | PROPOSE FIX | `feature --check` left alone (decision 7); `archived` in `RemoteFacts`, read through `Source::meta` |
| 14 | zoom-out 7 | wave 4: `land --dry-run` does not exist; BUG-164 cannot be seen on two skipped clones; expectations left to the Before | PROPOSE FIX | `P land --all`; a slow third clone and a look at the file after five seconds; each line from the row's `Changed` note |
| 15 | zoom-out 8 | the dependency on a shared file is applied unevenly | PROPOSE FIX | wave 3 after wave 2, wave 4 after wave 3; wave 1 free |
| 16 | zoom-out 13 | fourteen rows in four ledger lines; a change inside a test wave | PROPOSE FIX | one item per row; decision 8: a different line reopens the row |
| 17 | zoom-out 14 | citations: `isArchived`, `dirty_count`, `open_prs` | PROPOSE FIX | corrected |
| 18 | catalyst 2, smaller change | edit the existing test's fixture instead of a new test | DECLINE | it relies on how MSYS re-parents a subshell; the new test calls `end_tree` on a tree it builds, which is the function the row names |

Not checked by either reader: the vendored libgit2 (what `reflog` does with a folder, what a transaction leaves of a
reflog), the manifests of the row's two examples in BUG-17, whether the live strings index is filled, and whether
GitHub holds a pushed branch of `inovacc/sounding` without a pull request. Items 1.2, 1.3 (c) and 3.1 each say what
their Before does with the answer.

No ESCALATE.

## Codex on the plan

One run, read-only, 2026-12-22, `codex_plan.md`. One finding and a `CLEAN` line.

| Finding | Answer |
|---|---|
| `[MISSING] 7`: the total should be 253 and "not reached" 89, because B-10 and B-11 are closed (249 + 6 - 2) | not applied. The 249 of the previous file already leaves those two out: it counts 89 open backlog rows of 91 (`docs/waves/2026-12-18-judge-fresh-state.md:15-16`, `:69`). With B-93 and B-94 the backlog has 93 rows and 91 open, of which 87 are not reached. Both positions are listed for the operator in the pull request |
