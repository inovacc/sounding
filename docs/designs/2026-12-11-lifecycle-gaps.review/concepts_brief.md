# Sounding closes the lifecycle gaps the sessions reported

* **Author:** Dyam Marcano
* **Date:** 2026-12-11

## Overview

On 2026-12-11 the operator made Sounding the one owner of the life cycle of repositories, branches, pull requests
and releases, and told every session to send its pains to the `sounding` session. Nine live sessions answered. Their
answers, with the reports of 2026-12-10, are 9 bug rows (BUG-127, BUG-130 to BUG-137) and 16 backlog rows (B-39,
B-50, B-53 to B-67) in `docs/BUGS.md` and `docs/BACKLOG.md`. The goal the operator set is to close all of them.

The people served are the sessions that work in repositories on this machine (casement, warden, platform, motus,
specs, trazo, aqg, planchet, marina, and the `sounding` session itself). Today each of them runs `git` and `gh` by
hand for the same steps, in the same order, in every feature.

## Analysis

The rows are not 25 separate problems. They come from five causes:

1. **Sounding never asks the remote.** No command fetches. `--done` and `janitor` judge a branch against whatever
   `origin/<base>` was at the last fetch someone else did. Three sessions hit it in a week (BUG-127 three times,
   B-59).
2. **Sounding only knows repositories under the home folder.** `resolve_repo` joins `<home>\<org>\<repo>` and
   stops; the worktree root is always `<home>\worktrees`. A repository in `D:\repos` or `D:\Projects` has no door
   (BUG-133, BUG-134, BUG-135, B-65).
3. **Sounding stops at the branch.** It creates the branch and ends it, and leaves everything between to `git` and
   `gh`: the commit and push of a slice, the draft pull request, its description, marking it ready, its checks, the
   merge, the base brought up to date (B-39, B-58, B-59, B-67, BUG-131).
4. **Ends that are not "merged" have no command.** A dropped pull request, a branch whose history cannot be pushed,
   a local branch worth archiving, three named remote branches, a file git ignores (B-54, B-55, B-61, B-63,
   BUG-130).
5. **Around the branch.** Giving a remote to a local repository, making and fetching a release, reading a stack of
   branches, finding a project by what it does, and the instrument that would measure all of this (B-50, B-53,
   B-56, B-57, B-60, B-62, B-64, B-66).

Four smaller defects are wrong output, not missing capability: BUG-132 (a count and a table), BUG-136 (a warning
that cannot name an owner), BUG-137 (two names for one session), BUG-128 (a printed path a POSIX shell breaks).

The trade-off the plan has to face: each new command is a place where Sounding can act on the remote, and the
operator's rules forbid some acts without his word (a merge without review, a tag that publishes, a delete of
commits the base does not hold). A command that does six steps in one call must stop at exactly those acts.

## Goals vs. Non-Goals

* **In-Scope Goals:** every row named above is closed, each with evidence on a real repository; a session can take
  a change from first commit to merged, or to dropped, with Sounding's commands only; the `git`/`gh` passthrough
  shims run and show which calls still bypass Sounding.
* **Out-of-Scope Non-Goals:** the string index's own debt (B-52); the window's interface for these commands; other
  operating systems; replacing `git` inside a worktree for reading (`git status`, `git diff`, `git log` stay); the
  decisions that are the operator's (the 56 uncommitted files in the `specs` checkout, the 18 in `inovacc-core/ai`).

## Alternatives Weighed

* **Fix each row on its own, in report order.** Rejected by author: twelve rows touch the same two functions
  (`resolve_repo`, `deliver`); fixing them one by one rewrites those functions twelve times.
* **Wrap `gh` and `git` with thin aliases (`sounding pr` calls `gh pr`).** Rejected by author: it moves the typing
  and keeps the logic in the session (which pull request, which base, when to stop). The rows ask for the decision
  to live in Sounding.
* **Finish the shims first and let the log pick the order.** Rejected by author: the sessions' reports already rank
  the calls, and a shim that replaces `git.exe` for every session is the riskiest change of the set. It goes in
  after the commands exist, to measure what is left.
* **A daemon that watches repositories and acts.** Rejected by author: nothing in the rows needs an act nobody
  asked for; the rules require a session to state each end.

## Key Decisions & Staging for Next Steps

* The work is ordered by cause, in waves; each wave ends installed and proven on a real repository before the next
  starts.
* Wave 1 is the remote and repository resolution, because every later command depends on both.
* Acts that publish, merge or delete commits keep their existing guard and get no shortcut.
* The shims are the last wave and need the operator's word before they replace `git.exe` and `gh.exe`.
