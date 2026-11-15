# `sounding repo`: commit, push and new from templates

*   **Author:** Dyam Marcano
*   **Status:** Draft (split out of revision 1 of
    [`2026-11-15-destination-and-repo.md`](2026-11-15-destination-and-repo.md); not reviewed on its own yet)
*   **Date:** 2026-11-15

--------------------------------------------------------------------------------

## Overview

The operator, 2026-11-15: «cuando yo dé por CLI … repo list, o repo clone, él haga el clonaje … Cuando hago commit,
push, quiero que Sounding lo haga. Y cuando le dé new, él haga un bootstrap … con algún template» (*"when I run repo
list or repo clone on the CLI, it does the cloning … when I commit and push, I want Sounding to do it, and on new, a
bootstrap … from some template"*). `repo list` and `repo clone` are built (`crates/cli/src/repocmd.rs`). This design
adds three things:

*   `repo commit` and `repo push`, as thin wrappers;
*   index rows that refresh themselves when a repository changes on disk, whoever changed it;
*   `repo new` from templates that GitHub already marks as templates.

## Goals

*   An index row is current when it is read: a repository whose `.git` changed after `scanned_at` is read again,
    whether the change came from `sounding`, `gh`, plain `git` or an IDE.
*   `sounding repo commit -m <msg>` and `sounding repo push` act on the repository of the current folder, or on
    `--repo <owner/name>` resolved to its canonical place, and leave its row current.
*   `sounding repo new` lists the operator's GitHub templates with what Sounding reads in each, and creates the new
    repository from the chosen one at `<destination>\<org>\<name>`.

## Non-Goals

*   Templates that are not on GitHub, and hosts other than github.com.
*   A `templates` table: GitHub's `is_template` is the registry, and facts are computed when the list is shown.
*   Changing `sounding new` (home-based, `<home>\<org>\<name>`). The assumption is that `repo new` lands in the
    destination, as `repo clone` does, because `D:\repos` is the one source of truth. `sounding new` stays until the
    operator moves it.

## Open Questions

*   **BUG-20**: `repo list --limit 15` took 2 min 9 s. The cause is not known (`docs/BUGS.md`). Measure the GraphQL
    call alone, then `local_roots` over the full index.

## Critical User Journeys (CUJs)

### CUJ 1: Commit and push

*   **Given**: the current folder is `D:\repos\acme\tool` with two changed files.
*   **When**: `sounding repo commit -m "fix"` then `sounding repo push`.
*   **Then**: `git commit` ran on the tracked changes (`-a`), and `git push` pushed the current branch, adding
    `-u origin <branch>` when it has no upstream, never `--force`. `sounding repos` shows the new HEAD and 0
    uncommitted files.

### CUJ 2: The index notices work done outside Sounding

*   **Given**: the same repository, committed with plain `git`.
*   **When**: any Sounding command reads its row (`repos`, `states`, `repo list`, `move`).
*   **Then**: the row shows the new HEAD.

### CUJ 3: A new project from a template

*   **Given**: `acme/tauri-template` has `is_template` set on GitHub.
*   **When**: `sounding repo new` and the operator picks it.
*   **Then**: the list line showed stack, workflows and their triggers, gates, release (tag pattern) and build
    commands. GitHub generated `acme/<name>` (private unless `--public`), and it is cloned to
    `<destination>\acme\<name>` and indexed. When the template has a `.sounding-template.toml`, a second commit
    replaces its tokens and is pushed. Without the file, the repository has the one generated commit.

## Technical Plan (Architecture)

### Fresh rows

`index` gains `Index::fresh(root)`: it compares the newest mtime of `.git\HEAD`, `.git\index`, `.git\packed-refs`
and `.git\refs` (walked) with the row's `scanned_at`, and re-reads the repository when the disk is newer. It is
called where a command reads rows for display or decisions: `repos`, `states`, `repocmd::local_roots`, and `judge`.
The cost is one directory walk of `refs` per row read. For the full-index readers (`states` over 1300 rows), it
runs only with `--fresh`; `judge` already reads the disk.

### `repo commit` and `repo push`

*   **Shared crate** `github::gitcli`:
    *   `commit(dir, message, all) -> Result<String, GitCliError>`, which returns the new HEAD id;
    *   `push(dir) -> Result<(), GitCliError>`, which runs `git push`, or `git push -u origin <branch>` when
        `git rev-parse --abbrev-ref @{u}` fails, and never `--force`.
*   **Refusals** before git runs: nothing to commit, a detached HEAD on push, no `origin`. Hooks, identity and
    non-fast-forward failures are git's own message, returned whole.
*   **Credentials**: stdin is null (`gitcli.rs:27`), so push relies on Git Credential Manager. A terminal prompt
    shows as git's error.
*   **Boundary**: these commands write into existing repositories, so they need an ADR (BACKLOG B-18) and an
    AGENTS.md exception: "write only into the repository named or the current one, only `commit` and `push`, never
    `--force`". They are not exposed to Lumi or MCP.

### `repo new`

1.  **Templates**: `RepoListOptions` filtered on `is_template` (`github/src/repo.rs:140`), across the operator's
    login and organizations.
2.  **Facts**, computed for the list from a shallow read of the template's files through the GitHub contents API:
    *   stack, by the same file presence `crates/project` uses (`catalog.rs:103`, made public);
    *   workflows, from `.github/workflows/*.yml`: triggers, tag pattern, and step commands;
    *   gates: commands starting with `cargo fmt`, `cargo clippy`, `cargo test`, `cargo audit`, `go vet`,
        `golangci-lint`, `go test`, `npm test` or `npx tsc`;
    *   build: commands starting with `cargo build`, `cargo tauri build`, `go build` or `npm run build`.
3.  **Pick** with the shared crate's prompter `select`. The `prompter` feature is turned on in Sounding's `github`
    dependency.
4.  **Create**: `repo_create` with `template` (GitHub's generate-from-template), then `repocmd::clone`. Binary files
    come with the generation.
5.  **Tokens**: `.sounding-template.toml` holds `[[replace]] token = "…", files = ["glob", …]`; the new name
    replaces each token. If any file changed, `gitcli::commit` and `gitcli::push` run.

## Alternatives Considered

### Alternative A: A thin wrapper that runs `gh` and then re-indexes

*   **Pros**: no git code.
*   **Cons**: `gh` has no commit; it needs `gh` installed and signed in apart from Sounding's token.
*   **Reason for Rejection**: once rows refresh themselves, the remaining value is the commit and push themselves,
    which `gitcli` gives in two functions.

### Alternative B: A local `templates` table with an analysis cache

*   **Pros**: the list works offline.
*   **Cons**: a migration, `add`/`remove` commands, and a cache that goes stale when the template changes.
*   **Reason for Rejection**: GitHub already holds the flag, and the list needs the network for generation anyway.

--------------------------------------------------------------------------------

## Detailed Implementation Plan

| Phase | Files | Done when |
|---|---|---|
| 1. BUG-20 measured | none; timings of the GraphQL call and of `local_roots` | the cause is named in `BUGS.md` |
| 2. Fresh rows | `crates/index/src/lib.rs` (`fresh`); callers in `crates/cli/src/lib.rs`, `repocmd.rs` | a test commits with git2 behind the index's back and `fresh` updates HEAD; fails with the call removed |
| 3. Commit and push | `github/src/gitcli.rs`; `crates/cli/src/repocmd.rs`, `lib.rs` (`RepoCmd::{Commit, Push}`); ADR; `AGENTS.md` | tests on a scratch repository with a local bare remote: nothing to commit refused; first push sets the upstream; detached HEAD refused |
| 4. New from templates | `crates/project/src/catalog.rs` (public `stacks_of`); `crates/cli/src/templates.rs`; `repocmd.rs` (`RepoCmd::New`); `crates/cli/Cargo.toml` (`github` feature `prompter`; a YAML reader, chosen in this phase from the shared crate's own) | facts test on a fixture (Tauri files and a tag-triggered workflow); token test; one real `repo new` on the operator's account, read by the operator |

Each phase: take a build slot first, then `cargo fmt --all --check`, `cargo clippy --workspace --all-targets
--offline -- -D warnings` and `cargo test --workspace --offline`, each new test falsified.
