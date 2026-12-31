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

## Codex (`codex_plan.md`, third run; the first two graded nothing: INCONCLUSIVE)

| Finding | Answer |
|---|---|
| 2.2 ACCEPTANCE: `build`, `dist` missing | applied: both are already in `REGENERABLE` (`crates/organize/src/keep.rs:39-41`), named in the row's acceptance |
| 2.3 ACCEPTANCE: BUG-169's folder case missing | applied: built in `same_bytes` (`keep.rs:680-702`); the krov-rs copy's ignored folders exercise it |
| 1.2 RULE: `allow(unsafe_code)` against `AGENTS.md:9` | applied: 1.2 rewrites `AGENTS.md:9` to list every `allow`, its own included |
| 2.1 PROOF: `[se queda]` with other reasons was accepted | applied: the expected line is `[se va]` |
| 4.1 PROOF: the brought commit is not read | applied: the proof also reads `copia/extract-d7z-herald/wip` at `c2944a7` |
| 4.2 PROOF/ACCEPTANCE: only two executables | applied: the data holds every kind the row names and a file of 168169472 bytes |
| 4.1 ACCEPTANCE: flatten reverses the row's "skip" | contested, and listed for the operator: decision 7 is his; skipping loses commits only those refs hold (`keep.rs:603-621`) |
| 2.1, 4.1 RULE: remote `copia/*` branches against "only the default branch stays on the remote" | ESCALATE, as decision 4 already says; 4.1 writes local branches only |
| 1.x DEPENDENCY: 1.2 to 1.4 build on 1.1 | not changed: items of a wave run in order (skill, `/project:waves:next` §2); 1.4 says "after 1.2" |
| 3.1, 3.2 PROOF: apply's re-check has no real-data proof | not changed: `S apply` recomputes the plan (`crates/cli/src/lib.rs:2480-2483`), so on real data the plan's refusal is what stops it; the re-check is shown by its test, as the items say |
| 3.3 PROOF: `S --db` may not parse | not changed: `--db` is a global flag with `env = "SOUNDING_DB"` (`crates/cli/src/lib.rs:34-36`) |
| CITATION findings (seams describe changes, not existing behaviour) | not changed: a seam names where the change goes (`references/waves-file.md`) |
| MISSING findings (ledgers empty) | not changed: a sealed plan has empty ledgers; `/project:waves:next` fills them |
| 2.1, 2.3, 2.4 PROOF: live read of the installed program | not changed: the proof runs from the wave's build; the installed program's line is the "Today" reference |
| count: issue #1 not listed | not changed: `#1` is the first row of the exclusions table |

For the operator: decision 7 (flatten, against BUG-94's "skip") and decision 4's remote part.
