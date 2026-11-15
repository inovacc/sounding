# One destination and `sounding repo`

*   **Author:** Dyam Marcano
*   **Status:** Draft
*   **Date:** 2026-11-15

--------------------------------------------------------------------------------

## Overview

`D:\repos` is meant to be the one place that holds every repository the person owns, so that any other copy can be
deleted. Today it is not one shape: next to the organization folders (`D:\repos\<org>\<repo>`) it holds ten
top-level working folders (`_archives`, `_archivos`, `_entrada`, `_ledger`, `_loose-git`, `_mirrors`, `_origen`,
`_otros`, `_sin-origin`, `_staging`) left by an earlier consolidation done with scripts (2026-11-07 to 2026-11-13) and
by today's first intake. This design gives the destination a single shape, empties those folders into it, moves
their records into Sounding's index, and adds `sounding repo` (list, clone, commit, push, new with templates) so that
day-to-day repository work goes through Sounding and the index stays current.

## The Problem

The operator's words (2026-11-15): «No necesito que estén todas sueltas en ese directorio. Puede ser inclusive una base
de datos … si necesitas hacer una carpeta, el nombre tiene que ser en inglés y estar bien separado de los
repositorios». And: «cuando yo dé por CLI … repo list, o repo clone, él haga el clonaje … Cuando hago commit, push,
quiero que Sounding lo haga. Y cuando le dé new, él haga un bootstrap … con algún template».

What is in the ten folders, measured 2026-11-15 with `sounding map` and `sounding states` on the proof index
(`D:\cargo-target\sounding-organize\proof\appdata-full\Sounding\index.sqlite`):

| Folder | Created | Holds | Indexed rows |
|---|---|---|---|
| `_origen` | 11-13 | 39 copies of whole folders (`B-amber_project`, `B-archive`, …, `mirror\orgs\…`) | 1002 (908 with origin, 59 without origin with commits, 35 unborn, 7 unreadable) |
| `_sin-origin` | 11-08 | 286 repositories with no remote | 286 (264 with commits, 22 unborn) |
| `_staging` | 11-07 | 451 entries (`acer-projects-*`, `orgs`, `database.db`, …) | 84 (72 with origin, 12 without, 1 unreadable) |
| `_otros` | 11-09 | repositories of other hosts: `codeberg.org`, `127.0.0.1-3000` | 4 (+1 unreadable) |
| `_loose-git` | 11-12 | 6 bare `.git` folders from `03_Development` | 0 |
| `_mirrors` | 11-11 | 5 bare mirrors (ghidra, codegraph, betterleaks, cloudflared, gate) | 0 |
| `_archivos` | 11-09 | files and code outside any repository: `downloads` 20.8 GB, `gmail-ingestor-data` 6.2 GB, `others`, `acer`, `corporate.7z`, `qr_comm` | 0 |
| `_archives` | 11-07 | one compressed file under `dyammarcano` (14.5 MB) | 0 |
| `_ledger` | 11-07 | the earlier consolidation's records: `consolidation.db`, `consolidation.csv` (3644 lines), `unpack-moved.csv` (85 716), `unpack-analysis.csv` (85 065), `inventories\*`, `INFORME-2026-11-09.md`, `d-keys.json` | 0 |
| `_entrada` | 11-15 | today's intake: `B\lensr` (4 repositories) | 4 |

Only `_entrada` was made by Sounding's code; the other nine are named nowhere in it. A repository under `_origen` or
`_sin-origin` may or may not also be at its `<org>\<repo>`; until Sounding decides, the person cannot tell which copy
is the real one, which is the problem the destination exists to end.

`gh` covers clone, push and new on GitHub, but it knows nothing of the index: a clone with `gh` lands wherever the
terminal is, a second copy of a repository already on disk is made without warning, and the index learns of none of
it until the next scan.

## Goals

*   The top level of the destination holds only organization folders, host folders for repositories not on GitHub,
    and one folder that is Sounding's: `.sounding`. Measured by listing the destination's top level.
*   Each of `_origen`, `_sin-origin`, `_staging`, `_otros`, `_loose-git`, `_mirrors` ends with 0 repositories in the
    index (`sounding states <folder>`) and is removed once empty; every repository it held is at its
    `<org>\<repo>` with its refs, stashes and uncommitted work, or is named with the reason it stays.
*   The records of `_ledger` are rows in the index, readable with a Sounding command, and the folder itself is gone
    from the top level.
*   `_archivos` and `_archives` sit under `.sounding\files`, byte for byte.
*   `sounding repo list | clone | commit | push | new` work from any terminal, and each leaves the index current
    for the repositories it touched.
*   `sounding repo new` offers a list of templates, each described by what Sounding read in it (stack, kind, GitHub
    workflows, gates, release life cycle, how it builds), and creates the new repository from the chosen one.

## Non-Goals

*   Turning the code that has no repository (`_archivos\downloads`: 2256 code files) into repositories. That is
    Organizar's `join`, a later design.
*   Lumi as the move expert (BACKLOG B-25): branch reorganization, workstreams, data normalization. This design uses
    what exists (`move-review`, a closed decision per waiting repository) and leaves the expert role to its own
    design.
*   `B:\platform` and `B:\platform-worktrees`. The operator said they stay («se quedan»); whether a «mover» of B:
    includes them is not decided here.
*   Hosts other than github.com for `repo clone` and `repo new`.
*   Other operating systems (Windows first).

## Open Questions

*   **Where `repo new` creates**: today `sounding new` creates at `<home>\<org>\<name>`, the home being
    `B:\platform`. Should a new project go to the destination instead? Kept at the home until the operator says.
*   **`d-keys.json`**: its name suggests keys. Sounding does not read it and does not move it; it goes to Warden by the
    operator's rule for secrets. Until then `_ledger` cannot be removed, only emptied of everything else.
*   **`_staging`'s 367 unindexed entries**: 451 entries, 84 indexed. Which of the other 367 are repositories never
    scanned and which are files is not known until the folder is scanned.
*   **BUG-19** (a `wip` ref name that collides with refs beneath it, seen on `maildrop`) can stop an apply on
    `_sin-origin`, whose copies are the ones with `copia/repos-_sin-origin-*` refs. It is fixed before Stage C below.

## Critical User Journeys (CUJs)

### CUJ 1: The destination is one shape

*   **Given**: the destination `D:\repos` with the ten folders above and the setting `destination = D:\repos`.
*   **When**: the person runs the emptying stages below, folder by folder.
*   **Then**: `D:\repos` lists only organization folders, host folders and `.sounding`; each old folder is gone or
    holds only what is named with a reason; `sounding states` on each old folder gives 0 rows.

### CUJ 2: Clone without making another copy

*   **Given**: a repository on GitHub.
*   **When**: the person runs `sounding repo clone owner/name`.
*   **Then**: if the index holds it on disk, nothing is cloned and Sounding says where it is (and, when no copy is
    under the destination, the `sounding move` that brings it). Otherwise it is cloned to
    `<destination>\<org>\<name>`, with `upstream` for a fork, and indexed.

### CUJ 3: Commit and push through Sounding

*   **Given**: the current folder is a repository with changes.
*   **When**: the person runs `sounding repo commit -m "…"` and then `sounding repo push`.
*   **Then**: git makes the commit and pushes the current branch (setting its upstream when it has none); the index row
    of that repository shows the new HEAD and no uncommitted files.

### CUJ 4: A new project from a template

*   **Given**: at least one template is registered (a repository marked as a template on GitHub, or added with
    `sounding repo template add`).
*   **When**: the person runs `sounding repo new` and picks «Tauri desktop» from the list.
*   **Then**: the list showed, per template, its stack and kind, its workflows and what they run (gates), how it
    releases and how it builds; the new repository exists on GitHub (private by default) and at its local place,
    with the template's files, its name in the declared places, one commit on `main`, and it is indexed.

## Technical Plan (Architecture)

### The shape of the destination

```text
D:\repos\
  <org>\<repo>\              every GitHub repository (org and repo as Organizar names them)
  <host>\<org>\<repo>\       a repository of another host; <host> keeps its dot ("codeberg.org") or,
                             for "host:port", becomes "host-port" ("127.0.0.1-3000")
  .sounding\
    intake\<drive>\<path>\   what is being carried and not yet imported (built 2026-11-15)
    files\<what>\            what is not a repository: archives, data, code outside repositories
```

`.sounding` cannot be an organization: no GitHub account name starts with a dot. A host folder cannot be one either:
account names have no dot. Records (where each repository came from, what was moved, what was refused) are rows in
the index, not folders.

### Emptying the old folders

Every old folder is already on the destination's drive, so a move needs no copy for safety. The stages per folder:

1.  **Scan.** `sounding scan <folder>` so the index holds every repository in it (needed for `_loose-git`,
    `_mirrors` and `_staging`, whose repositories are not all indexed).
2.  **Move.** `sounding move <folder> --dest D:\repos --delete`: Organizar plans each project into
    `<org>\<repo>` (creating it, or adding to the one there the refs, stashes and uncommitted work it lacks), applies,
    then deletes each source the destination fully holds. Today `move` refuses a folder under the destination
    (`crates/organize/src/keep.rs:188`). The guard changes to refuse only what can collide: the folder is the
    destination, holds it, lies in `.sounding`, or is or contains a target of the plan.
3.  **Review.** For what waits, `sounding move-review <folder> --dest D:\repos` asks Lumi for one closed decision per
    repository; Sounding applies only what its own check lets go.
4.  **Leftovers.** What is not a repository moves by rename to `.sounding\files\<old folder name>\…`; an empty folder
    is removed.

Order: `_loose-git` and `_mirrors` (11 bare repositories, smallest), `_otros` (needs host folders), `_sin-origin`,
`_staging`, `_origen` (largest). Then `_archives` and `_archivos` (rename only), then `_ledger`, then `_entrada`
(rename to `.sounding\intake`).

### Records into the index

New index table `provenance` (one row per fact the old consolidation recorded):
`(id, recorded_at, source_kind, repo_key, source_path, dest_path, kind, result, detail, imported_from)`.
`sounding provenance import <folder>` reads `consolidation.db` (tables `ledger`, `copies`, `archives`,
`archive_roots`, `repos`, `runs`) read-only, and the CSV files beside it, and writes their rows; it skips any file
whose name contains `key`, `secret`, `token` or `password` and lists what it skipped. `sounding provenance <path or
repo>` answers where something came from. After a successful import the folder (minus what was skipped) moves to
`.sounding\files\_ledger`.

### `sounding repo`

```text
sounding repo list [owner]            GitHub's listing + where each repository is on this machine   (built)
sounding repo clone <repo> [--dest]   clone plan from the shared crate, run by github::gitcli,
                                      into <destination>\<org>\<repo>, then indexed                  (built)
sounding repo commit -m <msg> [--all] [--repo <r>]   git commit in the repository, then re-indexed
sounding repo push [--repo <r>]       push the current branch (-u origin <branch> when it has no upstream),
                                      never a force push, then re-indexed
sounding repo template add <repo> | list | remove <name>
sounding repo new [name]              pick a template from a list, then today's `sounding new` questions
```

All git execution is in the shared crate's `gitcli` module (`B:\platform\inovacc-shared\github\src\gitcli.rs`, built
2026-11-15 with `clone`); `commit` and `push` are added there. Sounding never puts a token on a command line; git asks
its credential helper, as for `gh`.

### Templates

A template is a repository. It is registered either because GitHub marks it as a template (`is_template`, read by
`repo list`) or by `sounding repo template add <repo>`. Each registration is a row in a new index table `templates`
`(name, repo_key, root, stack, kind, summary, facts_json, analysed_at)`; the repository stays the source of truth and
the row is what Sounding read in it. The analysis reads the template's local clone (cloned to the destination by
`repo clone` when absent):

*   stack and kind from its manifests (`Cargo.toml` and its dependencies: `tauri`, `eframe`/`egui`, `ratatui`;
    `go.mod`; `package.json`), as `crates/project` already does for `sounding new`;
*   workflows: each `.github/workflows/*.yml`, its triggers (push, pull request, tag pattern) and the commands its
    steps run;
*   gates: the commands among those that check (format, lint, test, audit);
*   life cycle: a workflow triggered by a tag, and the tag pattern; where the version is kept;
*   how it builds: the build commands of its workflows, or of `Taskfile.yml`, or of its `AGENTS.md` command table.

The list in `repo new` (the shared crate's prompter `select`) shows one line per template: name, stack and kind,
gates, release, build. Creation: when the template is on GitHub, GitHub generates the new repository from it
(`repo_create` with `template`), then `repo clone` brings it to its place; otherwise the template's tracked files are
copied into a new repository. In both cases a file `.sounding-template.toml` in the template, when present, names the
tokens to replace (for example the crate name) and the files they are in; without it nothing is renamed. Then one
commit on `main`, the push, and the index.

### Data flow

```text
old folder ──scan──▶ index ──plan_into──▶ apply (writes only under <dest>\<org>\<repo>)
                                       └─▶ moving_out --delete (deletes a source only when <dest> holds all of it)
                                       └─▶ move-review (Lumi, proposal only)
_ledger ──provenance import──▶ index.provenance
repo clone/commit/push/new ──github crate (API + gitcli)──▶ repository ──store_read──▶ index
```

## Alternatives Considered

### Alternative A: Carry the old folders into `.sounding\intake` first, then import

*   **Pros**: one pipeline for every source, on any drive.
*   **Cons**: for folders already on the destination's drive it is a rename that gains no safety; it makes paths like
    `.sounding\intake\D\repos\_sin-origin\x` and one more step per folder.
*   **Reason for Rejection**: Rejected by author: intake exists to get a repository off a drive at risk quickly and
    whole; these are already on the destination's drive.

### Alternative B: Keep the old folders and hide them under `.sounding`

*   **Pros**: one rename per folder, immediate.
*   **Cons**: the duplicate copies stay; the person still cannot tell which copy is the real one.
*   **Reason for Rejection**: Rejected by author: it moves the problem out of sight without ending it.

### Alternative C: Use `gh` for clone, push and new

*   **Pros**: nothing to build.
*   **Cons**: no index update, no check for a copy already on disk, clones land wherever the terminal is.
*   **Reason for Rejection**: Rejected by author: those three gaps are what the operator asked Sounding to close.

### Alternative D: Templates as folders inside Sounding

*   **Pros**: no repository to keep per template.
*   **Cons**: a template could not have its own CI proving it builds; it would change only with Sounding.
*   **Reason for Rejection**: Rejected by author: the operator described a template as «un repositorio específico de
    alguna tarea».

--------------------------------------------------------------------------------

## Non-Functional Requirements

*   **Data loss**: every deletion in this design is Organizar's existing check (`moving_out`: the destination holds
    every object the source's refs, stashes and HEAD reach, and its uncommitted files, checked again just before the
    deletion). Renames on one drive move bytes, they do not copy them. No step deletes a file that is not a
    repository source, except an empty folder.
*   **Secrets**: `provenance import` reads no file whose name suggests a secret; `d-keys.json` is not read or moved.
    No token on a command line.
*   **Performance**: `repo list` took 2 min 9 s for 15 repositories (BUG-20: the shared crate pages through every
    repository before applying the limit); fixed in the shared crate when there is no client-side filter.
*   **Rollback**: a move is undone only from the destination (the source is gone); `apply` journals each step in the
    index. A rename is undone by renaming back.

--------------------------------------------------------------------------------

### Additional Resources

*   [`AGENTS.md`](../../AGENTS.md) (boundaries: what may write to a repository)
*   [`docs/ORGANIZE.md`](../ORGANIZE.md) (Organizar)
*   [`docs/BACKLOG.md`](../BACKLOG.md) B-24, B-25, B-26; [`docs/BUGS.md`](../BUGS.md) BUG-19, BUG-20
*   `D:\repos\_ledger\INFORME-2026-11-09.md` (the earlier consolidation's report)

### Future Improvements

*   **Lumi as the move expert** (B-25): branches merged or reorganized, workstreams, data outside git.
*   **Code outside repositories** in `.sounding\files` turned into repositories by Organizar.

--------------------------------------------------------------------------------

## Detailed Implementation Plan

Already built and pushed (2026-11-15): `.sounding\intake` and same-drive rename (Sounding `1c92d83`);
`github::gitcli::clone` (shared crate `5664af9`); `sounding repo list` and `repo clone`, setting `destination`
(Sounding `0226e27`).

### Target Files to Create/Modify

#### 1. `crates/organize/src/keep.rs` (Modify)

*   **Type / Scope**: Rust library, Organizar.
*   **Proposed Changes**: the overlap guard of `judge` (line 188) refuses a folder that is the destination, holds
    it, or lies in `<dest>\.sounding`; a folder under the destination is allowed. Before deleting, a source that is
    a target of the plan is never deleted.

#### 2. `crates/organize/src/plan.rs` (Modify)

*   **Type / Scope**: Rust library, Organizar.
*   **Proposed Changes**: `plan_into` refuses an item whose target lies under `folder` (or `folder` under it).
    Target naming for a key whose host is not `github` becomes `<dest>\<host folder>\<org>\<repo>` (`host:port` →
    `host-port`). BUG-19: trace where the `wip` name that ignores refs beneath it is chosen, and make every ref name
    the plan adds pass the same collision check as `wip_add`.

#### 3. `crates/organize/tests/keep_flow.rs` (Modify)

*   **Type / Scope**: integration tests.
*   **Proposed Changes**: a folder under the destination is moved into `<org>\<repo>` and deleted; the destination
    itself, `.sounding` and an organization folder that holds targets are refused; a repository of `codeberg.org`
    lands at `<dest>\codeberg.org\<org>\<repo>`; the BUG-19 shape (refs `x/wip-1` and `x/wip/y` in the target) plans
    a free name.

#### 4. `crates/index/src/lib.rs` (Modify)

*   **Type / Scope**: SQLite index.
*   **Proposed Changes**: migrations for `provenance` and `templates` (columns above); `add_provenance(rows)`,
    `provenance_of(path or key)`, `set_template`, `templates()`, `remove_template`.

#### 5. `crates/cli/src/provenance.rs` (Create)

*   **Type / Scope**: CLI module.
*   **Proposed Changes**: `import(idx, folder)`: opens `consolidation.db` read-only, maps each table's rows to
    `provenance` rows (`ledger` → kind and result as written; `copies` → source path, repo key, dest; `archives` and
    `archive_roots` → archive facts; `repos` → dest and state; `runs` → run facts); reads `consolidation.csv`,
    `unpack-moved.csv`, `unpack-analysis.csv`, `mapa-borrado-archivos.csv` by their header; skips secret-named files;
    returns counts per source. `show(idx, query)`.

#### 6. `crates/cli/src/repocmd.rs` (Modify)

*   **Type / Scope**: CLI module.
*   **Proposed Changes**: `commit(idx, repo, message, all)` and `push(idx, repo)` through `github::gitcli`, then
    `store_read`; `template_add/list/remove`; `new` = pick a template, then the existing `newproject` flow with the
    template's files instead of the built-in skeleton.

#### 7. `crates/cli/src/templates.rs` (Create)

*   **Type / Scope**: CLI module.
*   **Proposed Changes**: `analyse(root) -> TemplateFacts { stack, kind, workflows: [{file, triggers, commands}],
    gates, release: Option<{workflow, tag_pattern}>, build, summary }` from manifests, workflow YAML (the shared
    crate already depends on `yaml_serde`; Sounding adds a YAML reader), `Taskfile.yml` and the `AGENTS.md` command
    table; `apply_tokens(dir, spec)` from `.sounding-template.toml`.

#### 8. `crates/cli/src/lib.rs` (Modify)

*   **Type / Scope**: CLI.
*   **Proposed Changes**: `RepoCmd::{Commit, Push, Template, New}`; `Cmd::Provenance { import | show }`.

#### 9. `crates/cli/src/newproject.rs` (Modify)

*   **Type / Scope**: CLI module.
*   **Proposed Changes**: accept the files of a chosen template in place of `project::bootstrap::files`; publish via
    GitHub's generate when the template is on GitHub.

#### 10. `B:\platform\inovacc-shared\github\src\gitcli.rs` (Modify, shared crate)

*   **Type / Scope**: shared Rust library.
*   **Proposed Changes**: `commit(dir, message, all)`, `push(dir, remote, branch, set_upstream)`; never `--force`.

#### 11. `B:\platform\inovacc-shared\github\src\repo.rs` (Modify, shared crate)

*   **Type / Scope**: shared Rust library.
*   **Proposed Changes**: BUG-20: `repo_list` stops paging once `limit` matches are read when no client-side filter
    (language, topic, internal visibility) is set.

#### 12. `AGENTS.md`, `docs/ORGANIZE.md`, `docs/BACKLOG.md`, `docs/BUGS.md` (Modify)

*   **Type / Scope**: documentation.
*   **Proposed Changes**: the boundaries for `repo commit`, `repo push`, `repo new` (each writes only into the
    repository named or the new one); the destination's shape; B-24 and B-26 updated as parts land; BUG-19 and
    BUG-20 closed with their tests.

### Verification Plan

*   **Compilation/Build**: `cargo build --release -p cli --bin sounding-cli` (target outside the tree, build slot
    taken first).
*   **Unit Tests**: `cargo test -p organize`, `-p index`, `-p cli`; each new test fails when the change it covers is
    reverted.
*   **Static Analysis & Linting**: `cargo clippy --workspace --all-targets -- -D warnings`.
*   **E2E/Integration**: on the real destination, per folder: `sounding states <folder>` before and after; the
    destination's top-level listing; `sounding provenance import D:\repos\_ledger` row counts against the source
    tables' counts; `sounding repo commit` / `push` on a scratch repository of the person's; `sounding repo new` with
    one registered template, its new repository's CI run on GitHub.

--------------------------------------------------------------------------------

<!-- Provenance: Indicates initial structural drafting via EGM. -->

*Drafted with EGM*
