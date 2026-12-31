# Goldfish Annotated Review Report

**Target:** `docs/waves/2026-12-12-branch-lifecycle.md` (full file, at `997149b`)

Findings are those of `zoom_out_report.md`. Each cited line was read before it was classed. Every PROPOSE FIX is
applied in the file; the operator's standing rule answers the approval gate.

## Prioritized Findings & AI Suggestions

| Finding | Severity | Suggestion | Justification and edit |
|---|---|---|---|
| Z-1, C-1 (1.4) | Blocker | PROPOSE FIX | Read: `janitor.rs:241-244`, `:280-286`, `:482-486` take the local base's tip. Item 1.4 now makes `inspect` and `sweep` read `worktree::base_ref`; decision 4 states what changes for every sweep |
| Z-2, C-1 (1.1) | Major | PROPOSE FIX | Read: `worktree.rs:799-803`, `:814`. New item 1.5 (BUG-91 (b)) with its own test and proof; decision 4 names the reversal of BUG-115's sentence. The old proof-only 1.5 (BUG-47 (a)) is a second proof of 1.1 |
| Z-3 | Major | PROPOSE FIX | Read: callers at `workspace.rs:670`, `:955`, `:985`, `:1001`, `:1014`, `lib.rs:2044`, `app/src/main.rs:753`. Item 1.1 is one helper beside `git_in`, called at the entry of each acting command; the window is not changed; B-19 is cited |
| C-2 | Major | PROPOSE FIX | The goal no longer promises that listings answer from the remote: they say when they are behind. `remove_worktrees` (`:985`) is in 1.1's list; `sweep_named` is not, as it judges nothing against the base. The store with alternates is not taken: it adds a second copy of the refs to keep right |
| C-3 | Major | PROPOSE FIX | Read: `intake.rs:10-15`, `:36-39`, `AGENTS.md:106-109`. Decision 2 and item 2.2 use the work area beside the destination; 2.2's expected line changed |
| C-4 | Major | PROPOSE FIX | Read: `organize/src/lib.rs:75-83`. Item 2.1 tries the ranked roots first, then the index with a unique hit. `sounding setting destination` answered `D:\repos` |
| Z-4 | Major | PROPOSE FIX | A scratch home is made afresh for every run; said once at the head of the Work Breakdown |
| Z-5 | Major | PROPOSE FIX | Read: `workspace.rs:993-996`, `:998-1027`. Item 6.2's seam and proof rewritten (one unpushed commit each; without the change the heading counts 3) |
| Z-6, C-5 | Major | PROPOSE FIX | Read: `pr.rs:853-882`, `:945`, `:970`; `git grep` at the pinned commit `14509fc` finds `pr_resolve`, `pr_get` and `pr_view`. Item 4.1 uses that read; no change in the shared crate |
| Z-7 | Major | PROPOSE FIX | Read: `Taskfile.yml:68-73`. The proof runs the wave's built program by its path |
| C-6 | Major | PROPOSE FIX | Decision 5 and the proof assert `gh search prs … --json number` → `[]` first (the command answered `[{"number":90}]` today for this branch, so its flags exist). The product-side cue on «already exists» is not added: reading the repository's connection every time covers it |
| Z-8, C-7 | Major | PROPOSE FIX | Read: `lib.rs:151-152`, `workspace.rs:371-399`. Item 4.2 uses `find_feature`'s rule and its proof types no `--kind`. The wave keeps both items and says they are two seams on one path; item 4.2 is kept because the row asks that the typed command ends the branch |
| Z-9 | Major | PROPOSE FIX | BUG-59 is item 5.2; BUG-36 is a `checkoff` with today's line; BUG-109 and BUG-118 are `deferred` with their reason. Counts redone: 26 + 0 + 6 + 165 = 197 |
| Z-10, C-9 | Major / Nit | PROPOSE FIX | Read: `sessions.rs:385-392`, `:438-447`, `:470-475`, `:908-910`. Item 5.1 names `registered_since`, drops `:910`, and its proof opens a session in a folder that holds a live one |
| Z-11 | Major | ESCALATE | The decisions are the operator's; the file takes defaults and says so in its table, as the skill provides, and the operator's rule limits questions to destructive acts (`~/.claude/CLAUDE.md`, *Only destructive questions*; the reader was not given that file). D2 now keeps the code's rule outside the destination. D3 and D4 change what acting commands do for every session: they are listed first under "Waiting on you" |
| Z-12 | Major | PROPOSE FIX | Item 3.4 has a second proof on a scratch home of `inovacc/sounding` (`ui/package.json` has `"build": "tsc -b && vite build"`; `crates/app/gen` exists in the base checkout) |
| C-8 | Major | PROPOSE FIX | Item 3.1 counts the folder under the tool's output key only, with a negative test for an input. Removing `SOUNDING_BUILD_OUTPUTS` is not taken: no row asks it |
| Z-13 | Nit | PROPOSE FIX | Wave 4 depends on wave 3 too; 1.2 says `--from origin/<branch>` is taken as given |
| Z-14 | Nit | PROPOSE FIX | Item 2.4 cites `:19-22` and says what happens when the `Before` already shows the line |
| C-10 | Nit | DECLINE | The edges follow the skill's same-file rule |

## Codex on the plan (`codex_plan.md`, Codex 0.172.0, read-only, on `83a89dc`)

Five findings and one `CLEAN` line. The answer does not say that the rows were counted or that each `file:line`
was opened; those two questions of the prompt stay unanswered by Codex.

| Finding | Answer |
|---|---|
| `[DEPENDENCY] 1.1`: `--finish` depends on wave 3's cleanup | Not applied. Proof (2) of 1.1 expects the worktree to stay; nothing is removed, so no cleanup of wave 3 is used. The merged worktree of the test holds no build output |
| `[DEPENDENCY] 1.2`: depends on the fetch of 1.1 | Applied: item 1.2 says it uses the helper of 1.1. Both are in one wave and one branch |
| `[DEPENDENCY] 1.5`: depends on the fetch | Not applied. The proof of 1.5 moves only the local base; `origin/main` is the one the clone already has. Items of one wave are delivered together |
| `[PROOF] 4.1`: `gh` by hand is forbidden | Applied as a sentence: `AGENTS.md:77-81` forbids inventory and cleaning by hand; the draft pull request at the first push is the act the operator's rule orders until B-39, and `gh search prs` reads |
| `[PROOF] 5.1`: inputs not specified | Applied: the wave says how the two sessions are found with `sounding sessions list`, and that the proof waits when there is none |

## Escalated

- Z-11: decisions 2, 3 and 4 of the file (where a worktree outside the home goes; which commands fetch, with the change to `AGENTS.md:95-99`; "merged" against the remote's base).
