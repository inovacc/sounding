# Concepts brief: the waves of 2026-12-22

Written from the reading of `docs/BUGS.md` at 05fde32 and one read-only pass over the code (a seam per row).

## What the operator asked

2026-12-22: «termina todos los bugs». The three earlier files took the rows in the skill's order and stopped at 122
rows not reached. This file takes the bug rows among them and the four rows the last waves filed.

## Causes found

1. **Tests that cannot fail.** Codex's readings of waves 2, 3 and 4 of the last file each ended with a branch of new
   code that no test could break: the job object (BUG-174), the unreadable reflog (BUG-176), the lock and the
   checked-out check of `--archive` (BUG-177). BUG-123 is a test that failed once for a cause nobody caught.
2. **Rows and files nobody reads again.** The index keeps the row of a worktree folder Sounding itself removed
   (BUG-175 b); a moved worktree is called broken though its repository sits beside it (BUG-7); `keep` never reads a
   manifest (BUG-17); `ask` never matches a path (BUG-140).
3. **Ends that do not name the remote's state.** `--finish` removes a folder whose branch has no pull request and
   says nothing (BUG-81); an archived remote is treated as any other (BUG-92).
4. **Built in November, never run on data.** Fourteen rows have a `Changed` note and a test, and no line on data.

## Why grouped this way

By cause, then by file: wave 3 waits for wave 1 because both edit `crates/cli/src/workspace.rs`. Wave 4 is proof
only and touches no code unless a Before shows a defect.

## Trade-offs

- BUG-17 reads only root manifests (decision 6). A workspace member's path dependency is not seen. Cheaper, and the
  row's two examples are root manifests.
- BUG-7 names the repair and does not run it: `git worktree repair` writes in two repositories.
- 3.1 asks GitHub once per repository at `--finish`; a forge that does not answer costs one line, not the finish.
- BUG-175 (c): looking for a file in every commit of the destination would hold fewer copies waiting, at the price
  of a tree walk per commit. Left open: waiting loses nothing.

## Left out

BUG-51 and BUG-63 change what every session's build or git does; they wait for the operator. Rows whose proof writes
on GitHub, opens the window or starts a claude session stay under the decisions of the last file. BUG-16, 72, 74, 93
and the backlog are not reached.
