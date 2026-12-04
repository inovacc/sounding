# Branch and worktree starting point
<!-- rev:003 (RFC 3339) 2026-11-30T13:32:04-03:00 -->

## Current state after branch cutover

On 2026-11-30, at the operator's direction, the repository's canonical branch was changed from `monorepo` to `main`. The exact migration and evidence are in [BRANCH-MIGRATION-TO-MAIN.md](BRANCH-MIGRATION-TO-MAIN.md).

| Item | Current state |
|---|---|
| Primary checkout | `B:\platform\inovacc\sounding` on `main` |
| Local and remote `main` | `bae139b6f555f52fdd5cf715d6cb7da4400bf3f5` |
| GitHub default branch | `main` |
| `origin/HEAD` | `origin/main` |
| `monorepo` | Local and remote branch refs deleted after cutover; commit remains reachable from `main` |
| Previous `main` tip | Preserved at `archive/main-release-readme-20261026` locally and remotely (`e5ef13ee60998ec105597ec7dc418f0d9a436560`) |
| Open PRs #16, #19, #21–28 | Retargeted to `main`, remain open |
| Git worktrees | Primary checkout only |

The snapshot below records the starting state immediately before migration. It is retained as history and is not the current default-branch state.

## Snapshot

This is a local GitHub/working-tree observation made on 2026-11-30. No `git fetch` was run before collecting it, so `origin/*` and the GitHub PR list may have moved since their last local refresh or this observation. The GitHub PR list itself was queried live with `gh pr list --repo inovacc/sounding --state all`.

| Item | State after consolidation |
|---|---|
| Primary checkout | `B:\platform\inovacc\sounding` |
| Starting branch | `monorepo`, tracking `origin/monorepo` |
| Starting commit | `bae139b6f555f52fdd5cf715d6cb7da4400bf3f5` |
| `monorepo` vs cached `origin/monorepo` | Equal at observation; remote tracking ref was not refreshed |
| Git worktrees | One: primary checkout only |
| Sounding worktree catalog | Zero records after `sounding worktrees --repo inovacc/sounding --finish` |
| Tracked/staged primary-checkout changes | None at the initial baseline; documentation in this dossier is now modified/untracked work |
| Pre-existing untracked user document | `docs/absorption/2026-11-25-git-github-command-absorption.md`, preserved |
| Remote mutation | None; no push, PR merge/close, or remote branch delete |
| Branch rewrite | None; no reset, rebase, cherry-pick, or merge performed |

The cleanup command reported `quitados: 1`, `se quedan con motivo: 0`, and zero remaining worktree records. `git worktree list --porcelain` subsequently listed only the primary checkout. Sounding's `worktrees --help` states `--finish` removes finished worktrees and records without folders, leaves open ones alone, and keeps their branches. The removed worktree was `B:\platform\worktrees\inovacc_sounding_prompt-new`, on `feat/prompt-new` at `53de0d198769f5c905f3c398ba69db1c1993455c`. Its branch remains local and remote-tracking, and PR #28 remains open/draft. The earlier catalog/Git discrepancy's cause is unknown.

## Local branch disposition

`ahead/behind` below was measured against the locally cached `origin/monorepo` ref, not a freshly fetched remote. PR status was read from GitHub at the observation time.

| Local branch | Local tip | Cached relation to `origin/monorepo` | GitHub disposition | Starting-point action |
|---|---|---:|---|---|
| `monorepo` | `bae139b` | equal | PR #20 was merged into this branch | Keep as sole checkout branch |
| `docs/copies-gaps` | `2a09b7f` | ahead 1 / behind 0 | PR #25 open | Preserve; do not merge/delete |
| `docs/dup-findings` | `04f20a8` | ahead 1 / behind 0 | PR #23 open | Preserve; do not merge/delete |
| `docs/join-binaries` | `16e5f23` | ahead 1 / behind 0 | PR #27 open | Preserve; do not merge/delete |
| `docs/keep-carried` | `b965cd1` | ahead 1 / behind 0 | PR #26 open | Preserve; do not merge/delete |
| `docs/merge-handoff` | `b59a60e` | ahead 1 / behind 0 | PR #22 open | Preserve; do not merge/delete |
| `docs/work-area-name` | `73a49aa` | ahead 1 / behind 0 | PR #24 open | Preserve; do not merge/delete |
| `feat/prompt-new` | `53de0d1` | ahead 3 / behind 0 | PR #28 open, draft | Preserve; its worktree was removed, branch retained |
| `feat/taskfile-project` | `e546553` | ahead 2 / behind 28 | PR #19 open, draft | Preserve divergent work; do not merge/delete |
| `fix/reopen` | `ff43c6f` | ahead 1 / behind 15 | PR #16 open | Preserve divergent work; do not merge/delete |
| `fix/session-env` | `6cee0ca` | ahead 1 / behind 0 | PR #21 open, draft | Preserve; do not merge/delete |
| `main` | `e5ef13e` | no upstream; 194 commits behind cached `origin/monorepo`, one ahead | No PR matched this local head in the queried list; commit subject says `docs: releases only` | Preserve historical/release ref; do not merge/delete |

The six `docs/*` branches are still separate PRs even though each is one commit ahead of the integration ref. They represent distinct open changes, not disposable duplicate refs. Branches with large behind counts require an owner/PR decision before any integration. No local branch was deleted in this consolidation.

## Remote PRs and next decisions

Open PRs associated with local branches at observation: #16, #19, #21–28. All target `monorepo`; #19, #21 and #28 are drafts. Their titles, heads and states are recorded above. PRs #17, #18 and #20 were merged on 2026-11-27; their source branches are not among the local branches listed above. The query also returned historical closed PRs #3–5, #7–15 and merged PRs #2, #6, #8–14; they do not imply that a corresponding local ref should be deleted.

Before additional consolidation, refresh remote tracking refs and ask the owner to choose which open PRs are to be merged, closed, or kept. The current local evidence does not authorize resolving the contents or ownership of those changes. After a PR is merged or explicitly abandoned, its local branch can be considered separately; remote branch deletion is a separate action.

## Commands and evidence scope

- `git status --short --branch` initially showed `monorepo...origin/monorepo` and the preserved untracked absorption document; no tracked/staged diff.
- `git worktree list --porcelain` after cleanup showed only the main checkout at `bae139b6f555f52fdd5cf715d6cb7da4400bf3f5`.
- `git branch -vv` supplied local tips and upstream tracking names.
- Cached ahead/behind counts were gathered relative to `origin/monorepo` before this cleanup; no fetch was performed.
- `gh pr list --repo inovacc/sounding --state all --limit 100 --json number,title,headRefName,baseRefName,state,isDraft,mergedAt,url` supplied the PR states. This record omits URLs because branch and PR numbers identify the decisions needed.
- `sounding worktrees --help` supplied the documented `--finish` behavior; the actual command output reported one removed entry and zero remaining entries.

These observations establish a reproducible local starting branch and a single Git worktree. They do not establish that the app is correct, that remote refs remain current, or that any open PR is ready to merge.
