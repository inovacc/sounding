# Sounding feature delivery: Git and GitHub command absorption
<!-- rev:001 (RFC 3339) 2026-11-25T12:22:32Z -->

This note records the Git and GitHub operations used to deliver Sounding's `fix/full-system-loop` worktree. It identifies
which operations Sounding already owns, which still required a shell or `gh`, and the failure that its cleanup path must
handle before the workflow can be trusted for another worktree. It is a proposal for absorption, not a claim that the
proposed commands exist.

## Delivery record

- The feature worktree was committed as `b860d4c` and pushed to `origin/fix/full-system-loop`.
- Sounding's `feature full-system-loop --repo B:\platform\inovacc\sounding --deliver --merge` created and merged PR
  [#8](https://github.com/inovacc/sounding/pull/8). GitHub reported `MERGED` at `2026-11-25T12:16:51Z`; the base
  checkout advanced to merge commit `e31d6e6`.
- During that same command, Windows reported that the worktree directory was in use. The command had already merged the
  PR and its cleanup partially removed the worktree: the `.git` pointer and many tracked files disappeared, while the
  folder and build-time `ui/node_modules` remained. The Git worktree record became prunable. The folder was still
  recoverable from the committed branch and merged commit; no unique uncommitted changes were reported by the linked
  worktree index before cleanup.
- The installed Sounding CLI earlier returned `index schema version 14 is newer than this build supports (13)`. A
  source-built CLI/GUI was used for the index read and app launch. A stale Vite server first rendered a blank window with
  `MessageActions` missing from the served `panel` export; restarting Vite served the current export and the GUI then
  rendered its repository view. This records observed behavior, not human acceptance.
- Release publication has not occurred as part of this delivery record.

## Git commands used

### Read state and compare work

```text
git status --short --branch
git status --porcelain=v1
git diff --stat
git diff --numstat
git diff --name-only
git diff --unified=0 -- <paths>
git diff --cached --check
git diff --cached --stat
git log --oneline --decorate -5
git branch --show-current
git remote -v
git ls-remote origin refs/heads/fix/full-system-loop refs/heads/monorepo
git worktree list --porcelain
```

The porcelain status was also summarized by status code to distinguish tracked deletions from untracked files after the
partial removal. A linked-worktree-specific `--git-dir`/`--work-tree` status then showed 117 tracked paths deleted and
31,816 untracked paths under `ui/node_modules` after the root `.gitignore` had been removed. That state is a cleanup
failure signal; it is not a clean worktree.

### Preserve, commit, and publish a branch

```text
git stash push --include-untracked --message "preserve local Sounding changes before full-system-loop delivery"
git stash list -n 3
git add -A
git diff --cached --check
git diff --cached --stat
git commit -m "feat: complete Sounding workflow and Lumi chat loop"
git push -u origin fix/full-system-loop
```

The stash preserved the dirty base checkout and untracked Code Intelligence plan while Sounding delivered the committed
worktree. It remains a separate recovery item until its contents are reconciled with the merged branch and restored.

### Repair and cleanup attempts

```text
git worktree repair B:\\platform\\worktrees\\inovacc_sounding_full-system-loop
git worktree list --porcelain
```

`git worktree repair` reported that the worktree pointer was broken and also reported a pre-existing incorrect pointer in
the separate `feat/taskfile-project` worktree. A subsequent inspection found the admin-side reverse pointer still named
the exact full-system-loop `.git` location. This repair was needed because the earlier Sounding `--done` failed after it
had already removed that pointer. The Sounding CLI must own the final cleanup; recovery of its metadata must not be
treated as a successful removal.

Sounding commands used for the lifecycle:

```text
sounding.exe feature --help
sounding.exe feature full-system-loop --repo B:\\platform\\inovacc\\sounding --deliver --merge
sounding.exe feature full-system-loop --repo B:\\platform\\inovacc\\sounding --done
```

The final `--done` ran from inside the feature worktree and reported that the folder and branch stayed. The first
delivery call had already merged PR #8, but the process-lock error and partial filesystem state mean the worktree has
not yet been cleanly retired.

## GitHub CLI commands used

```text
gh repo view inovacc/sounding --json nameWithOwner,isPrivate,url,defaultBranchRef
gh pr list --repo inovacc/sounding --head fix/full-system-loop --state all --json number,state,url,mergedAt,headRefName,baseRefName,title
gh workflow list --repo inovacc/sounding
gh workflow list --repo inovacc/monorepo
gh release list --repo inovacc/sounding
gh run list --repo inovacc/sounding
gh api repos/inovacc/monorepo/contents/apps
```

These reads established that `inovacc/sounding` is private, PR #8 is merged, the standalone repository has no release
workflow, the monorepo has a Sounding release workflow, and the monorepo's old `apps/sounding` path is absent. No
release was created from the stale workflow. The exact release workflow and source checkout must be reconciled before
publishing a new artifact.

## Capabilities Sounding should absorb

1. **Worktree delivery preflight:** one report for repository, base, branch, local and remote HEAD, PR state, staged and
   unstaged changes, untracked and ignored paths, active process handles where Windows can report them, and whether the
   base checkout is safe to update. The report must distinguish an app process whose current directory is inside the
   worktree from unrelated processes.
2. **Two-phase cleanup:** do not recursively delete a worktree until the destination can be removed without a partial
   deletion. If Windows holds a handle, leave the folder and its `.git` pointer intact, report the owning process when
   available, and retry only after the lock clears. A failed removal must leave a Git-readable worktree.
3. **Worktree metadata recovery:** add a read-only diagnosis for missing `.git`, broken `gitdir`/`commondir`, prunable
   records, and mismatched reverse pointers. Offer a repair only when both sides identify the same repository, worktree
   name, branch and commit; otherwise stop with the exact paths that disagree.
4. **Git operations already used:** surface the safe read set behind Sounding's UI/CLI (`status`, diff/stat, branch,
   remote, local/remote refs, commit history, worktree list, cached-check summary). Keep raw Git invocation available in
   diagnostics output so a person can reproduce it.
5. **GitHub delivery:** expose repository visibility/default branch, remote branch existence, PR lookup by exact head,
   create/reuse PR, merge result, and release/workflow inventory through the existing authenticated platform client.
   `feature --deliver` already owns PR reuse/create and merge; the remaining shell operations are branch push and
   release/workflow inspection. Make clear which step changed GitHub state and retain the PR URL/number.
6. **Release preflight:** show the exact source repository/ref, workflow file and workflow state, version/tag agreement,
   artifact destinations, required signing secrets by name only, and whether publication is enabled. Refuse to dispatch
   a workflow whose checked-out source path is absent or whose release version is hard-coded to a different version.
7. **Recovery ledger:** record every completed step and every failure independently: branch commit, push, PR create,
   PR merge, base update, index refresh, worktree directory removal, local branch removal, and release artifact upload.
   A merged PR must not cause the UI to report cleanup or release completion.

## Acceptance cases

- A Windows handle on a file in a worktree causes a no-mutation refusal; it must not leave a half-deleted tree or a
  prunable Git record.
- A clean merged worktree can be removed from a separate base checkout; the feature branch is deleted only when the
  base contains its tip.
- A dirty base checkout is retained while the remote PR merge is reported; after the operator restores or commits those
  changes, Sounding can update the base, refresh its index and finish the worktree.
- A missing `.git` pointer is diagnosed without deleting files. A repair is offered only when the reverse pointer is
  exact and the commit/branch match the repository record.
- A release preflight does not dispatch when the chosen workflow checks out a path that no longer exists or when its
  declared version disagrees with the tag.

## Boundaries and current state

This note does not claim that Sounding has absorbed the listed operations. The GUI launch and session-list output were
observed after rebuilding from the worktree source, but Motus was unavailable (`Transport closed`), and the human has
not accepted the UI. PR #8 is merged; worktree removal, reconciliation of the preserved stash, release workflow repair,
artifact generation and publication remain separate open steps.
