# Goldfish review report: waves 2026-12-17

Resolution of `zoom_out_report.md` (EGM stage 5). Each reader's claim about the code was read at the line it
cites before it was classed. Every PROPOSE FIX is applied in `docs/waves/2026-12-17-waves.md` (its Amendments
row of 2026-12-17).

| Finding | Read at | Class | What was done |
|---|---|---|---|
| Z1, C2 | `crates/project/src/worktree.rs:1214-1220` (preserve and clean before `delete_folder`) | PROPOSE FIX | 1.1 is a change: rename first, clean from the renamed folder, rename back on failure; proof puts `.scripts\note.txt` and `ui\dist\index.html` in `held-a` |
| C3 | `crates/cli/src/workspace.rs:244-249` (workstream closed after any `done`) | PROPOSE FIX | 1.1 closes the workstream only when the folder or the branch-only case ended; proof reads `S workstreams` |
| Z2, C4 | `worktree.rs:204-218` (`refusal` while a finished worktree exists) | PROPOSE FIX | one line under Work Breakdown: writing proofs run on data made afresh; wave 1 makes every worktree before `held-b` is finished |
| Z3, C1 | `crates/project/src/janitor.rs:1133-1135` (`if !f.finished() { continue; }`) | PROPOSE FIX | decision 3 dropped from the change; 1.4 is proof only on 1.2's holder; 1.5 merged into it |
| Z4, C5 | `worktree.rs:150-157`; `docs/BUGS.md:76` | PROPOSE FIX | BUG-68 proven by 1.4's `--finish`; its «en uso» label is decision 3, the operator's |
| Z5 | `docs/BUGS.md:81`, `:167`, `:180` | PROPOSE FIX | BUG-73 to 1.1/1.2, BUG-146 to 1.4, BUG-169 to 2.3; count line 19 + 0 + 12 + 210 = 241 |
| Z6, C7 | `docs/BUGS.md:107` | PROPOSE FIX | 2.1 takes the row's whole-tree rule, built as join's writer builds a `wip` |
| Z7 | `crates/organize/src/keep.rs:622-633` | PROPOSE FIX | decision 4 states the move's per-file check stays when the tree does not match |
| C8 | `AGENTS.md:76-78`; `docs/BUGS.md:107` | ESCALATE | the remote part is the row's own words; its clash with the hard rule on remote branches is the operator's (decision 4). Today `c2944a7` is on `origin/copia/extract-d7z-herald/wip` (`git branch -r --contains`), so 2.1's proof can run |
| Z8, C15 | `crates/organize/src/plan.rs:366-372` | PROPOSE FIX | 3.3 widens the existing silent filter with the `git_tree_holding` predicate; no note |
| Z9, C12 | `crates/app/src/main.rs:271-310`; `crates/cli/src/lib.rs:2500-2518` | PROPOSE FIX | decision 6: one path walk in `crates/organize` from the window's helpers; proofs read `S plan`; apply's re-check by test only |
| Z10, C11 | `D:\repos\inovacc\omni` `copia/platform-inovacc-omni/wip` (parent `579a073`, `covgate.exe`, `helplint.exe`; `579a073:.gitignore:3` ignores `*.exe`) | PROPOSE FIX | the read-only pass was run now: the carrier is a `wip` over a head from a copy that had lost its `.gitignore`; 4.2's reproduction rebuilds that shape from the blobs; the change also applies the head's own ignore rules and prints the step's detail |
| C9 | `keep.rs:35-83`, `:968-978`; `docs/BUGS.md:181` | PROPOSE FIX | decision 5 limits new kinds to those beside their marker; jars left to BUG-171 (the operator's); 4.2 reuses `regenerable`; wave 4 depends on wave 2 |
| Z11, C13 | `D:\repos\inovacc\modernlink\.gitignore:6-8`; the imports of `hacks\java6-messaging\src` | PROPOSE FIX | `javac -sourcepath java\src\main\java`, the three folders under `hacks\java6-messaging`, no cargo build, `git status` and `git check-ignore` before |
| Z12 | `crates/cli/src/sessions.rs:305-313`; `AGENTS.md:69-73` | PROPOSE FIX | sessions rows are `not reached` under decision 1 (the operator's), not `deferred`; BUG-42's reason corrected |
| Z13, C10 | `keep.rs:603-621`, `:894-926`; `plan.rs:977-983` | PROPOSE FIX | decision 7 flattens instead of skipping (the operator's); seam is `plan.rs:951-960` only |
| C14 | - | PROPOSE FIX | 4.1's proof runs `join --apply` twice |
| Z14 | `docs/BUGS.md:20`, `:131-136`, `:144`; `docs/BACKLOG.md:74` | PROPOSE FIX | REL rows named and left out of the count with the reason; BUG-122 read as closed; BUG-10 decision owed; B-68 part left open |
| Z15 | the rows | PROPOSE FIX | `derived` on BUG-67, 70, 83, 85, 68 |
| Z16 | - | PROPOSE FIX | `mkdir` added; `S` copied per wave; `sysinfo` 0.34.2 named as the fallback |
| C6, Z17 | `sessions.rs:369-395`, `:412-424`; `AGENTS.md:9` | PROPOSE FIX | decision 2: move Sounding's own working directory out first, then `FileProcessIdsUsingFileInformation` through `windows-sys`, decided by the item's first test; existing mechanisms cited; `AGENTS.md:9` corrected in wave 1 |
| Z18 | `workspace.rs:482-485` | PROPOSE FIX | expected lines are matched as substrings, said once under Work Breakdown |

ESCALATE (for the operator): decision 4's remote part against `AGENTS.md:76-78`.
