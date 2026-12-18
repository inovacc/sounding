# Concepts brief: docs/waves/2026-12-18-judge-fresh-state.md

Written before the waves file, from the registers at acf445e, the code at acf445e and read-only runs of the
installed program on 2026-12-18 (UTC). It says why the rows were grouped this way and what was left out.

## What the rows share

Sounding is the one door for branches, worktrees and copies on this machine. Sessions and the keeper act on what it
answers. Four causes make its answer differ from what is there:

1. **`feature` answers for a kind or a worktree it did not look at.** An unknown `--kind` is reported as a bad name
   (BUG-65). The line about open worktrees gives names and no owner, so a session cannot tell whether one is its own
   (BUG-136 a, BUG-76). Without `--kind`, the kind is chosen from the branches this clone already knows
   (`crates/cli/src/lib.rs:1896-1903` calls `kind_for` before any fetch). A branch another session just pushed is
   missed and `feat/<name>` is made beside it (BUG-152, the cause BUG-64 names for `--check`).
2. **A listing judges with the refs of the last fetch.** Since PR #133 every command that acts fetches with
   `--prune` first. `sounding worktrees` without `--finish` (`crates/cli/src/workspace.rs:1759-1771`) and `janitor`
   without an act (`:2167-2171`) do not fetch. A branch merged and deleted on GitHub still reads `abierto` (BUG-159),
   and the janitor lists merged work as ahead (BUG-127 a).
3. **A copy whose branches the index did not read has no verdict.** On 2026-12-18 `sounding duplicates` gives 181
   copies `desconocido`. In every one the reason is a branch that «no se pudo comparar (historia truncada o sin
   indexar)», mostly `copia/*` and `wip/*` branches (BUG-95). `keep --delete` removes only a copy that is redundant,
   so each of those duplicates stays. `repo move` refuses a project with two copies and gives no way to name which
   one moves (BUG-145).
4. **The janitor's answers per repository and per branch.** Built in November 2026 and never shown on real data
   (BUG-24 to 28, 30 to 33, 35). Their proofs run together with the one change the janitor still needs (cause 2).

## Why these four and not others

- Every wave changes the product (the skill's *Grouping*). Rows that are built and only owe their proof ride in the
  wave whose code they sit beside, so their proofs run on the same copy of the repository.
- The rows built for `feature`, `worktrees` and `janitor` (36, 45, 53, 62, 76, 78, 114, 117, 127, 151, 152, 158,
  159, 163, 167, 24 to 33, 35) are provable on a scratch copy of this repository with a bare origin. No GitHub
  write and no session registration is needed.
- BUG-95 is the open row with the most effect on the operator: 181 copies wait on it.

## Trade-offs taken

- A listing that fetches costs a network round trip per repository. `sounding worktrees --all` took 40.8 s on
  2026-12-18 without fetching. The fetch is limited to the repositories the listing judges. `janitor --all`, which
  reads every repository under the home, keeps its refs and says how old they are (decision 8).
- The unknown copies are compared with git, not by indexing more history. The index keeps truncated histories on
  purpose, and the comparison is needed only for the copies it cannot judge.
- `repo move` with several copies moves the canonical copy that `duplicates` names. `--from <folder>` names another.
  It does not move or delete the other copies.

## Left out, and why

- The largest cause, the sessions commands: their proofs register sessions on the operator's claude.ai account
  (decision 1).
- Rows whose proof merges or writes on GitHub (decision 2), rows of the window (decision 3) and speed rows
  (decision 4).
- BUG-47 and BUG-34: the event they guard against falls between two steps inside one call, and no command on real
  data can place it there (decision 5).
- BUG-153's second part, judging in place a folder under the destination: `AGENTS.md:119` says `keep` never does
  (decision 11).
- BUG-145's first fact, copies printed under the wrong project: not reproduced on 2026-12-18. The `dyammarcano/rpm`
  group lists only `rpm` folders, and no `quillia` group exists any more.
