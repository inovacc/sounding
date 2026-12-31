# Concepts brief: docs/waves/2026-12-18-judge-fresh-state.md

Written from the registers and the code at acf445e and read-only runs of the installed program on 2026-12-18 (UTC),
then corrected after the stage 5 readers. It says why the rows were grouped this way and what was left out.

## What the rows share

Sounding is the one door for branches, worktrees and copies on this machine. Sessions and the keeper act on what it
answers. Four causes make its answer differ from what is there:

1. **`feature` answers for a kind or a worktree it did not look at.** An unknown `--kind` is reported as a bad name
   (BUG-65). The line about open worktrees gives names and no owner (BUG-136 a, BUG-76). Without `--kind`, the kind is
   chosen from the branches this clone already knows, so one another session just pushed is missed (BUG-152). The
   printed command and the «desde» line do not say where the branch starts (B-90).
2. **A listing answers with the refs of the last fetch and does not say so.** A branch merged and deleted on GitHub
   reads `abierto` (BUG-159), and `janitor --all` lists merged work as ahead (BUG-127 a). The base does not follow the
   remote's default branch when the clone has no local branch of that name (BUG-163). A remote that does not answer
   holds the command with no limit (B-90).
3. **A copy is judged by something other than what its references hold.** `keep --delete` takes an object no reference
   reaches as held (BUG-173). `duplicates` gives 181 copies `desconocido`: 176 for a branch that «no se pudo comparar»,
   5 for an unknown root commit (BUG-95). `repo move` refuses a project with two copies and gives no way to name which
   one moves (BUG-145).
4. **The janitor deletes a branch without keeping its commits** (B-61). Beside it, what was built in November 2026 and
   never shown on real data (BUG-24 to 28, 30 to 33, 35).

## Why these four and not others

- Every wave changes the product (the skill's *Grouping*). Rows that are built and only owe their proof ride in the
  wave whose code they sit beside.
- They are provable on a scratch copy of this repository with a bare origin, with no GitHub write and no session
  registration.
- BUG-173 is the one that can lose work, so it is first in its wave.

## Trade-offs taken

- A listing asks the remote and writes nothing, as `AGENTS.md:91-92` and decision 3 of the 2026-12-12 file say. Its
  cost is one read per repository with a worktree, six at a time. It can say that an answer is old, not always what the
  new one is; the acting command does that.
- The unknown copies are compared with git, not by indexing more history. It gives a verdict and frees no copy: `keep`
  reads the repositories. On 2026-12-18 `keep` said of `B:\platform\dyammarcano\rpm` that `D:\repos` lacks one branch.
- `repo move` with several copies moves the canonical copy that `duplicates` names. `--from <folder>` names another.

## Left out, and why

- The sessions commands (decision 1), rows whose proof writes on GitHub (decision 2), the window (decision 3), speed
  (decision 4), BUG-47 and BUG-34 (decision 5), BUG-153's second part (decision 11).
- BUG-145's first fact did not show on 2026-12-18; it gets a scratch reproduction before anything is changed.

