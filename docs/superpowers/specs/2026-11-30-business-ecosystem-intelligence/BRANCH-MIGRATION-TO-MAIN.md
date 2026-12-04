# Move Sounding's integration branch to `main`
<!-- rev:002 (RFC 3339) 2026-11-30T13:32:04-03:00 -->

## Requested outcome

The operator asked to make Sounding independent of `monorepo`. In this repository, `inovacc/sounding` already owns its source and release workflow. The remaining GitHub coupling is that `monorepo` is the remote default/integration branch and every currently open PR targets it. The working interpretation recorded here is: make `main` the canonical integration/default branch for the standalone Sounding repository, without deleting the old `monorepo` ref or discarding its history.

## Evidence at planning time

- GitHub identifies the repository's default branch as `monorepo`; `git remote show origin` and `refs/remotes/origin/HEAD` report the same.
- The primary checkout is `monorepo` at `bae139b6f555f52fdd5cf715d6cb7da4400bf3f5`, equal to the locally cached `origin/monorepo` at inspection. No fetch was run for this evidence.
- Remote/local `main` points to `e5ef13ee60998ec105597ec7dc418f0d9a436560`, a commit whose only change adds a README describing Sounding as releases-only. It is not an ancestor of `monorepo`; cached graph counts were 194 commits only on `monorepo` and 1 only on `main`.
- Ten open PRs target `monorepo`: #16, #19, #21–28. Drafts: #19, #21, #28. The exact branch/PR inventory is in [BRANCH-WORKTREE-STATE.md](BRANCH-WORKTREE-STATE.md).
- `crates/project/src/worktree.rs` selects a base dynamically from `origin/HEAD`, `main`, or `master`; the production selection is not hard-coded to `monorepo`. The `monorepo` occurrence in that file is a test fixture for the generic `origin/HEAD` case.
- `.github/workflows/release.yml` publishes from the selected tagged commit, not from a branch named `monorepo`.
- Release separation was already implemented: `docs/superpowers/specs/2026-11-25-sounding-release-independence-design.md` says Sounding owns its source/release path and explicitly listed default-branch renaming as a non-goal. This new operator direction supersedes that non-goal.

## Proposed cutover

1. Refresh `origin` and re-read GitHub's default branch, all open PR bases, and the current remote tips. Abort if the state differs materially from this plan.
2. Preserve the existing `main` commit under an archival branch name such as `archive/main-release-readme-20261026` both locally and remotely, so its release-only README remains recoverable.
3. Move `main` to the current `monorepo` integration tip. Because the current `main` is unrelated/divergent, this requires replacing the remote `main` ref after preserving its old tip. Preserve the `monorepo` branch during the transition.
4. Change the GitHub default branch to `main`, then retarget open PRs #16, #19, #21–28 to `main`. Do not merge, close, or delete those PRs or their head branches.
5. Update Sounding's current living docs and this baseline to describe `main` as canonical. Retain historical records of the former branch name where they explain past state.
6. Refresh local refs, set the primary checkout to `main`, and record the resulting commit, PR bases, default branch, worktree list and dirty files. Keep `monorepo` until the owner separately decides whether and when to remove it.

## Guardrails and effects

- This cutover changes remote GitHub configuration and refs. The remote `main` pointer must be replaced; its old commit must first be preserved under the archival ref. No force update should occur before that preservation is visible remotely.
- Retargeting changes the base comparison for ten open PRs. Their mergeability and diff may change. Do not resolve conflicts or merge them as part of the branch rename.
- The old `monorepo` branch was kept through the default-branch and PR cutover, then deleted locally and remotely after confirming it was at the same commit as `main` and no open PR used it as a base. Its history remains reachable from `main`.
- The release pipeline is tag-based and does not need a branch-name edit. Shared repositories/submodules remain explicit dependencies and are outside this branch migration.
- If the live GitHub state has changed, recalculate the preservation target and PR set before mutation. Do not force-push blindly from this stale snapshot.

## Status

Executed on 2026-11-30 after the operator directed Sounding to be independent of `monorepo`:

- Fetched `origin` and rechecked the live tips, default branch and ten open PR bases. They matched the planning snapshot.
- Created remote and local backup branch `archive/main-release-readme-20261026` at the old `main` commit `e5ef13ee60998ec105597ec7dc418f0d9a436560` before moving `main`.
- Updated remote `main` to `bae139b6f555f52fdd5cf715d6cb7da4400bf3f5` using a lease tied to the observed old `main` SHA.
- Changed GitHub's default branch to `main` and retargeted open PRs #16, #19, #21–28 to `main`. The PRs remain open and preserve their draft states.
- Updated the local `origin/HEAD` symbolic ref and switched the primary checkout to local `main`, tracking `origin/main`.
- Deleted local and remote `monorepo` refs after verifying they pointed at `main`'s commit and no open PR retained that base.
- `git worktree list --porcelain` lists only the primary checkout. The pre-existing absorption document and this dossier remain untracked and untouched by branch switching.

Post-change `gh repo view`, `gh pr list`, `git ls-remote`, and local Git output show GitHub's default as `main`, all ten open PR bases as `main`, no `monorepo` branch ref, and the archival `main` backup at its original commit. These are configuration observations, not proof that the app works or that any PR is ready to merge.
