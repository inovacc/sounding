# Git and GitHub command absorption note
<!-- rev:001 (RFC 3339) 2026-11-25T12:19:00Z -->

## Purpose

Capture the Git/GitHub command practices observed in this AQG relocation and merge-preparation operation. This is an **absorption proposal** for Sounding's command and recovery workflows; it is not a new Sounding policy or a record that AQG branches were merged.

## EGM review

### Elephant — what the operation required

- Preserve the full repository, all linked worktrees, ignored local state, and uncommitted edits while moving from `C:` to the configured `D:\repos` destination.
- Keep one canonical Sounding index and move the existing `aqg` session pointer with the repository.
- Integrate three review branches and one implementation branch only after recording their refs and worktree states.

### Goldfish — failure modes seen

- `B:\platform` was initially inferred from Sounding's project home. Reading the canonical index showed the actual settings: `destination=D:\repos` and `owner_without_origin=dyammarcano`. A first copy to B was removed; the final path is `D:\repos\dyammarcano\autonomous-quality-guardian-mcp`.
- The configured parent directory grants `Authenticated Users` modify access. The new project directory therefore needed a protected DACL for the owner, SYSTEM, and Administrators.
- Git linked-worktree metadata contains path references. A cross-volume copy needs `git worktree repair` and a check of every linked worktree, not just the main checkout.
- The installed Sounding CLI rejects canonical index schema 14 because it supports schema 13. Native `move`, `scan`, and session commands could not run through that executable. A v14-capable CLI was built from a separate, dirty Sounding worktree for inspection; it was not installed.
- A large ignored build cache made the full copy about 11.52 GiB. A timestamp-tolerant Robocopy mirror dry-run reported no remaining differences, and per-worktree HEAD/status outputs matched. This is evidence for this transfer only, not a general byte-level guarantee.
- The Sounding session path was updated with one transaction against the canonical SQLite index because the installed CLI could not open it. No second index was created. Direct SQLite edits should not become the normal Sounding workflow.

## Commands observed in this operation

### Git reads and comparisons

These commands were used to inspect repository state and compare the source and destination:

```text
git status --short --branch
git status --porcelain=v2 --branch
git worktree list --porcelain
git worktree repair --help
git branch -avv
git log --oneline --graph --decorate --all -n 35
git remote -v
git show --stat --oneline <branch>
git diff --stat
git ls-files --others --exclude-standard
git diff --cached --stat
git diff --cached --check
git rev-parse HEAD
git config user.name
git config user.email
```

The status comparison included untracked non-ignored files. It found four linked worktrees; only `feat/first-vertical-slice` had edits. The edits remained unstaged until the later `git add -A` action.

### Git writes observed

```text
git worktree repair <new-worktree-paths>
git add -A
```

`git worktree repair` was run on the copied repository. Git emitted `gitdir incorrect` diagnostics while repairing, then listed all four worktrees under the destination; status worked in each, and the feature worktree retained its 64 changed/untracked status entries. `git remote -v` emitted no remotes for AQG. Treat the repair diagnostic as a condition to report and inspect, not as a success signal.

`git add -A` staged the 64 current changes on `feat/first-vertical-slice`. One trailing blank line was removed from an EGM note and restaged after `git diff --cached --check` reported it. No `git commit`, `git merge`, `git push`, or `gh` command has been run in this operation. The implementation is still staged on its feature branch; `main` is still at `ab74dde`.

### Non-Git transfer and Sounding-index operations

- `robocopy /E /COPY:DAT /DCOPY:DAT` copied the repository and linked-worktree folders to the final destination. A mirror dry-run with `/FFT` returned exit 0; `/FFT` allows the two-second timestamp granularity difference and is not a content hash.
- `sqlite3 -readonly ...` read the canonical index settings, schema version, repository rows, and `aqg` session record.
- One `sqlite3` transaction changed only `settings.sessions[*].dir` for the existing `aqg` entry from the old worktree path to the new one. It reported one changed row and left `PRAGMA user_version` at 14. No AQG repository row existed yet.
- The installed `sounding.exe` returned `index schema version 14 is newer than this build supports (13)`. A separate v14-compatible `sounding-cli` was built with `cargo build --offline --locked` to inspect the index; it was not installed. `sounding repos` through that local binary listed the existing index, but AQG had not yet been scanned into it.

**GitHub CLI (`gh`):** no `gh` command was issued in this operation. AQG has no remote, and no GitHub repository, pull request, push, or release was created. Do not infer authorization for those actions from a local Git merge request.

## Candidate Sounding workflow to absorb

1. **Preflight the canonical settings.** Read `destination`, `owner_without_origin`, current repository root, session path, schema version, and all linked worktrees. Refuse to create or select a second index.
2. **Prefer Sounding's native move/index commands.** Run the supported plan first; use `sounding move` for relocation and `sounding scan`/`rescan` to index the resulting root. If the installed CLI cannot read the canonical schema, stop and identify the required CLI upgrade. Do not silently fall back to a per-project database or bypass the schema guard.
3. **Preserve all Git state.** Treat main checkout and every worktree as separate paths. Record each branch, HEAD, and `git status --porcelain=v1 --untracked-files=all`. Never remove a dirty worktree or run `git clean -fdx`, `git reset --hard`, or `git branch -D` as relocation cleanup.
4. **If a reviewed cross-volume fallback is needed,** copy the complete repository tree, retain a secure destination DACL, repair Git worktree paths, and compare branch HEADs plus porcelain status for every worktree. Do not delete the source until all comparisons complete and the canonical session/index points at the destination. Preserve ignored data unless the operator has explicitly chosen to rebuild it.
5. **Keep integration separate from transfer.** Before merging, enumerate branches and merge bases, identify same-path additions, and preserve each report under a distinct filename. Stage/commit only on its owning branch. Do not push or create a PR unless the operator asks.
6. **Expose recovery facts.** Report the source/destination, worktrees found, changed files retained, DACL choice, index schema, commands that failed, commands not run, and whether Sounding's repository index was actually refreshed.

## Sounding capability gaps this case exposed

- The installed CLI's schema-version mismatch blocks even reads needed for session and repository management. Sounding needs an explicit upgrade/recovery path that keeps the canonical index intact and never creates a local substitute.
- Relocation should update repository roots and stored session directories atomically through the Sounding index API, with stale-source and destination checks.
- A dry-run should enumerate all worktrees, dirty and ignored state, target ACL implications, required copy size, and post-move repair/index steps before mutation.
- The current operation had to stage Git changes before merge, but merge and GitHub/`gh` flows were not executed. These need separate explicit operator actions and must not be silently included in `move`.

## Boundaries

This note records one Windows AQG relocation and merge preparation. It does not establish that every Git command is safe, that Robocopy's timestamp comparison proves byte identity, or that the local Sounding source build is ready for installation. The pending Git merges remain a separate task.
