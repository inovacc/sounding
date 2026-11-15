# One destination: emptying the old folders of `D:\repos`

*   **Author:** Dyam Marcano
*   **Status:** Draft, revision 2 (rewritten from the Goldfish review in
    [`2026-11-15-destination-and-repo.review/`](2026-11-15-destination-and-repo.review/consolidated_review_report.md))
*   **Date:** 2026-11-15
*   **Companion:** [`2026-11-15-sounding-repo.md`](2026-11-15-sounding-repo.md) (`sounding repo`, split out of
    revision 1)

--------------------------------------------------------------------------------

## Overview

`D:\repos` is the destination: the one place that holds every repository the operator owns, so that any other copy can
be deleted. Next to its organization folders (`D:\repos\<org>\<repo>`) it still holds ten folders whose names start
with `_`. They are left from a consolidation done with scripts (2026-11-07 to 2026-11-13) and from the first version of
the intake. This design empties them with commands that already exist. The only code change is to the rule for which
folders `move` accepts as a source and which repositories count as holding a source. The operator gets one layout:
organization folders and `.sounding`.

**Terms.** *Sounding* is the application (CLI `sounding`). *Organizar* is its crate `organize`, which plans where each
repository goes (`plan`), writes it there (`apply`) and judges which source copies may be deleted (`keep`, `move`).
*The index* is Sounding's SQLite database of every repository it has read. *Intake* is `sounding intake`, which carries
whole repository folders into `<dest>\.sounding\intake\<drive>\<path>` (built 2026-11-15). *Warden* is the operator's
tool for secrets. *Lumi* is Sounding's assistant; in this design it only proposes, through `sounding move-review`, and
Sounding's own check decides.

## The Problem

The operator, 2026-11-15: «No necesito que estén todas sueltas en ese directorio … si necesitas hacer una carpeta, el
nombre tiene que ser en inglés y estar bien separado de los repositorios» (*"I don't need them all loose in that
folder … if you need a folder, its name must be in English and well separated from the repositories"*).

Measured 2026-11-15 on a copy of the index made from a full scan
(`D:\cargo-target\sounding-organize\proof\appdata-full\Sounding\index.sqlite`), with `sounding states` and `sounding
map`. A row is an indexed repository; folders git could not read are counted apart. Step 1 of the runbook scans each
folder into the index the CLI uses, and its counts replace these.

| Folder | Holds | Indexed repositories | Unreadable |
|---|---|---|---|
| `_origen` | 39 copies of whole folders (`B-amber_project`, `B-archive`, …, `mirror\orgs\…`) | 1002: 908 with origin, 59 without origin with commits, 35 without commits | 7 |
| `_sin-origin` | repositories with no remote | 286: 264 with commits, 22 without | 0 |
| `_staging` | 451 top-level entries (`acer-projects-*`, `orgs`, `database.db`, …) | 84: 72 with origin, 12 without | 1 |
| `_otros` | repositories of `codeberg.org` and `127.0.0.1:3000` | 4 | 1 |
| `_entrada` | the first intake version's output: `B\lensr` | 4 | 0 |
| `_loose-git` | 6 bare repositories from `03_Development` | 0 (not scanned) | — |
| `_mirrors` | 5 bare mirrors (ghidra, codegraph, betterleaks, cloudflared, gate) | 0 (not scanned) | — |
| `_archivos` | files outside any repository: `downloads` 20.8 GB, `gmail-ingestor-data` 6.2 GB, `others`, `acer`, `corporate.7z`, `qr_comm` | 0 | — |
| `_archives` | one compressed file under `dyammarcano` (14.5 MB) | 0 | — |
| `_ledger` | the scripts' records: `consolidation.db`, four CSV files (`consolidation`, `unpack-moved`, `unpack-analysis`, `mapa-borrado-archivos`), `inventories\*`, `INFORME-2026-11-09.md`, `d-keys.json` | 0 | — |

A repository under `_origen` or `_sin-origin` may or may not also be at its `<org>\<repo>`. Until Organizar judges it,
the operator cannot tell which copy is the real one.

Two facts of the code block the obvious route (`sounding move D:\repos\_origen --dest D:\repos --delete`):

*   `move` runs the plan and `apply` before any check. The only overlap guard is in `judge`
    (`crates/organize/src/keep.rs:188`), which runs after `apply` has written (`crates/cli/src/lib.rs:1222-1273`).
*   `judge` counts every indexed row under the destination as a possible holder (`keep.rs:209`). `candidates`
    (`keep.rs:595-617`) adds any of them with the same origin or root commit. A source under the destination
    would hold itself, and a copy in `_origen` would be "held" by its twin in `_sin-origin`. With `--delete`, both
    would be deleted without either reaching `<org>\<repo>`.

## Goals

*   The top level of `D:\repos` holds only organization folders and `.sounding`, with one named exception: `_ledger`
    holding only `d-keys.json` until Warden takes it. Measured by listing the top level.
*   `sounding states D:\repos\<old folder>` gives 0 rows for every old folder. Every repository it held is at its
    `<org>\<repo>`, with its refs, stashes and uncommitted work. Otherwise it waits in `.sounding\intake`, and
    `sounding keep <its folder> --dest D:\repos` names the reason.
*   What is not a repository sits under `.sounding\files\<English name>`, renamed, not copied.
*   No source is deleted unless a repository at `<dest>\<org>\<repo>` holds every object it reaches and its
    uncommitted files.

## Non-Goals

*   Host folders (`<dest>\<host>\<org>\<repo>`). `docs/ORGANIZE.md` R-1 and R-11 stay: a repository of another host
    goes to `<dest>\<org>\<repo>`, with the host kept in its key and the `-2` suffix on a name collision.
*   A `provenance` table. The scripts' ledger is a closed record and stays a file. Every move made by this design is
    recorded in `organize_journal` and in each `copia/<slug>` ref (ORGANIZE §3.8, R-14).
*   Turning code outside repositories (`_archivos\downloads`) into repositories (Organizar's `join`, later).
*   Lumi as the move expert (BACKLOG B-25).
*   `B:\platform` and `B:\platform-worktrees`: the operator said they stay («se quedan»).
*   A backup of `D:`. Every copy this design deletes is on `D:` too, so deleting it does not change what a loss of the
    drive would cost. That exposure exists today and is named under Risks.

## Open Questions

*   **BUG-19** (`docs/BUGS.md`): an apply into `D:\repos\dyammarcano\maildrop` failed on a `wip` ref name with refs
    beneath it. The code path that chose the name is not traced. Phase 2 reproduces it as a failing test from that
    target's refs, read-only. `_sin-origin` is not moved before Phase 2 lands.
*   **The bare repositories** of `_loose-git` and `_mirrors`. ORGANIZE §7 puts bare repositories out of Organizar's
    scope, but the plan names them (`group.rs:324`) and `apply` handles a bare target (`apply.rs:1271`). The dry run
    of step 3 shows whether the plan gives them an action. If it does, they move like any other. If it does not,
    they stay in `.sounding\intake`, named, and §7 is unchanged.

## Critical User Journeys (CUJs)

### CUJ 1: An old folder is emptied

*   **Given**: `D:\repos\_otros` with 4 indexed repositories, the setting `destination = D:\repos`, Phase 1 landed.
*   **When**: the operator runs the runbook steps 1-5 on it.
*   **Then**: `sounding states D:\repos\_otros` gives 0 rows. Each repository is at `D:\repos\<org>\<repo>`, or
    waits under `D:\repos\.sounding\intake\D\repos\_otros\…` with its reason. The folder is gone.

### CUJ 2: A copy elsewhere under the destination does not count

*   **Given**: two identical copies of a repository, one in `.sounding\intake\D\repos\_origen\x` and one in
    `D:\repos\_sin-origin\x`, and nothing at its `<org>\<repo>`.
*   **When**: `sounding move D:\repos\.sounding\intake\D\repos\_origen --dest D:\repos --delete`.
*   **Then**: the plan brings `x` to `<org>\<repo>`. The intake copy is deleted only after that copy holds it. The
    `_sin-origin` copy never counts as holding it.

### CUJ 3: `repo clone` sees an old-folder copy as out of place

*   **Given**: the only copy of `acme/tool` is in `D:\repos\_origen\…`.
*   **When**: `sounding repo clone acme/tool`.
*   **Then**: nothing is cloned. Sounding says where the copy is and names the `sounding move` that brings it
    (BUG-21).

## Technical Plan (Architecture)

### The layout

```text
D:\repos\
  <org>\<repo>\             every repository (ORGANIZE R-11; without origin: <owner without origin>\<folder>)
  .sounding\
    intake\<drive>\<path>\  carried and not yet imported, or waiting with a reason
    files\<name>\           what is not a repository
```

No GitHub account name starts with `.` or `_`. GitHub allows only letters, digits and inner hyphens, so `.sounding`
and the old folders can never be organizations.

### One rule: the canonical place

New in `crates/organize/src/release.rs`, beside `under`:

```rust
/// `root` is a repository in its place: exactly `<dest>\<org>\<repo>`, `org` starting with a letter or digit.
pub fn canonical(root: &str, dest: &str) -> bool
/// A folder `move`, `keep` and `move-review` may judge against `dest`: outside it, or inside `<dest>\.sounding\intake`.
pub fn source_allowed(folder: &Path, dest: &Path) -> Result<(), String>
```

It applies in four places:

1.  **Holders.** `judge` filters `held` with `canonical(&r.root, &dest_s)` instead of `under` (`keep.rs:209`).
    `candidates` then sees only canonical rows. Its first two candidates (`dest\org\repo` and `dest\owner\name`) are
    canonical by construction. The re-check before deletion goes through the same `judge`, so it inherits the rule.
    A source can no longer hold itself: a judged folder is never at `<dest>\<org>\<repo>`, because
    `source_allowed` refuses that.
2.  **The guard before writing.** `plan_into` (`plan.rs:256`) sets `plan.refused` from `source_allowed`. `Cmd::Move`
    already bails on `refused` before `apply_part`, so nothing is written for a refused folder.
3.  **The guard in `judge`.** The overlap check at `keep.rs:188` becomes `source_allowed`. `keep` and
    `move-review` (`crates/app/src/move_review.rs:69`) call `moving_out`, so they get it without an edit.
4.  **`repo clone`.** `repocmd::already_here` (`repocmd.rs:150`) uses `canonical` in place of `starts_with`
    (BUG-21).

`source_allowed` still refuses the destination itself, a folder that holds it, and anything in `.sounding` outside
`intake`. Old folders are therefore never judged in place: they are carried into the intake first, which on the same
drive is a rename (`intake.rs:7-8`), and intake already accepts a folder under the destination (`intake.rs:119-121`).

### A `wip` name already present

`wip_add` (`plan.rs:997-1017`) picks the first free `copia/<slug>/wip[-n]`. When that name exists, it returns
`None`, and the uncommitted work is not planned. This is ORGANIZE R-18 (an existing ref is skipped). The wip commit is
built only at apply time, so the plan has no commit to compare. Nothing is lost by the skip: when the source's work
changed since, `keep` finds uncommitted content the destination lacks and the source waits. No change (found while
building Phase 1).

### The runbook

Per folder, in this order: `_otros`, `_entrada`, `_loose-git`, `_mirrors`, `_staging`, `_origen`, and
`_sin-origin` after Phase 2. `F` is the folder.

1.  `sounding scan D:\repos\F`. Pass: `sounding states D:\repos\F` lists every repository `sounding map
    D:\repos\F` finds.
2.  `sounding intake D:\repos\F --dest D:\repos --delete`. Each repository folder is renamed to
    `D:\repos\.sounding\intake\D\repos\F\…` and re-indexed there, and its old row is removed (`lib.rs:1179-1193`).
    Pass: `sounding states D:\repos\F` gives 0 rows.
3.  `sounding move D:\repos\.sounding\intake\D\repos\F --dest D:\repos`, without `--delete`. This applies and prints
    each verdict, and deletes nothing. The operator reads the `espera` (waiting) reasons.
4.  The same command with `--delete`. `apply` skips what is already done (R-18), and each `se va` (goes) source is
    deleted after its re-check. For what still waits: `sounding move-review` (Lumi proposes, the check decides).
5.  What is left in `D:\repos\F` is not a repository (0 rows). It is renamed with `Move-Item` to
    `D:\repos\.sounding\files\<name>`: `_staging` → `staging-2026-11-07`, `_origen` → `copies-2026-11-13`. An empty
    folder is removed.

Then, by rename only: `_archivos` → `.sounding\files\loose-files`, `_archives` → `.sounding\files\archives`. Last,
`d-keys.json` goes to Warden (the operator's act), and then `_ledger` → `.sounding\files\ledger-2026-11`.

### Data flow

```text
D:\repos\F ──intake (rename)──▶ .sounding\intake\D\repos\F ──plan_into──▶ apply ──▶ <dest>\<org>\<repo>
                                                                └──▶ moving_out: holders = canonical rows only
                                                                      └──▶ --delete: source removed after re-check
```

## Alternatives Considered

### Alternative A: Allow any folder under the destination as a source (revision 1)

*   **Pros**: no intake step per folder.
*   **Cons**: telling a holder from a source then needs a classifier of the old folder names, which the code never
    mentions. Until every old folder is gone, a twin in another old folder holds a source.
*   **Reason for Rejection**: the intake route needs one prefix test and costs one same-drive rename per repository.

### Alternative B: Hide the old folders under `.sounding` as they are

*   **Pros**: one rename per folder.
*   **Cons**: the duplicates stay, and which copy is real stays unknown.
*   **Reason for Rejection**: it does not meet the second goal.

### Alternative C: Import the ledger into an index table

*   **Pros**: one query answers where an old copy came from.
*   **Cons**: a schema, an importer, credential stripping on URL columns, and an idempotence key, all for a closed
    record. The journal already covers every move from now on.
*   **Reason for Rejection**: no question the operator has asked needs it. If one does, the file is still there.

### Alternative D: Host folders for repositories of other hosts

*   **Pros**: no name collision between owners of different hosts.
*   **Cons**: it amends ORGANIZE R-1 and R-11 and needs plan code at `plan.rs:1131/1294/1387` and `keep.rs:602`,
    for 4 repositories.
*   **Reason for Rejection**: the `-2` suffix already handles a collision.

--------------------------------------------------------------------------------

## Non-Functional Requirements

*   **Data loss.** A deletion needs a canonical holder of every object the source's refs, stashes and HEAD reach,
    and of its uncommitted files. Organizar's existing holds also apply: a source with ignored files that are not
    regenerable waits (`keep.rs:474`), and so does one with a repository inside it that the index does not hold.
    Each check runs again just before the deletion. Renames on one volume change directory entries only.
*   **Secrets.** Sounding opens, reads and moves no file of `_ledger`. `d-keys.json` goes to Warden by the
    operator.
*   **Run time.** `move` computes the whole plan and then scopes it (`plan_into` → `scoped`). BUG-13 measured
    about 34 minutes for a whole plan, and BUG-1 about 26 minutes for an apply. Each folder therefore costs about
    an hour for steps 3-4, run once each. One folder runs at a time. A run that stops is run again: `apply` skips
    the steps already done and `judge` reads the disk afresh.
*   **Rollback.** A rename is undone by renaming back. A deleted source is gone, and only the copy at
    `<org>\<repo>` remains. Step 3 exists so the operator reads every verdict before step 4 deletes.

## Risks

*   **Losing the `D:` drive.** After this design, 345 repositories without a remote (286 + 59) exist only on `D:`.
    They did before as well: the copies deleted here are on `D:` too. A second copy elsewhere (bundles or a backup)
    is a separate decision.
*   **A twin outside the destination.** A copy on another drive is never a holder, because holders are canonical
    rows only. Such a copy is left in place.

--------------------------------------------------------------------------------

## Detailed Implementation Plan

Already built (2026-11-15): intake into `.sounding\intake` with same-drive rename (`1c92d83`); `repo list` and
`repo clone` with the setting `destination` (`0226e27`).

### Phase 1: the canonical place

One commit. The tree builds and its tests pass at the end.

| File | Change |
|---|---|
| `crates/organize/src/release.rs` | `canonical`, `source_allowed`, with unit tests: `<d>\acme\tool` yes; `<d>\_origen\x\y`, `<d>\.sounding\intake\D\x`, `<d>\acme\tool\sub` no; `source_allowed` refuses `<d>`, a parent of `<d>`, `<d>\_origen`, `<d>\.sounding\files\x`, and accepts `<d>\.sounding\intake\D\x` and a folder on another drive |
| `crates/organize/src/keep.rs` | `held` by `canonical`; the overlap guard → `source_allowed` |
| `crates/organize/src/plan.rs` | `plan_into` sets `refused` from `source_allowed` |
| `crates/organize/tests/keep_flow.rs` | CUJ 2 as a test: two identical copies, under `<d>\.sounding\intake\D\_x` and `<d>\_y`, nothing canonical; `moving_out(…, delete=true)` deletes nothing and both stay `espera`. It must fail on today's code |
| `crates/organize/tests/intake_flow.rs` | after intake of `<d>\_x`, `move` on the intake brings the repository to `<d>\<org>\<repo>`, and a second run with `delete` removes the intake copy |
| `crates/cli/src/repocmd.rs` | `already_here` by `canonical`; the existing test gains a copy at `<d>\_origen\…`, which must name the `move` |
| `docs/ORGANIZE.md` | R-12 amendment: a source inside the destination is accepted only under `.sounding\intake`; holders are canonical rows; rev bump |
| `AGENTS.md` | `keep --delete` boundary: "it never writes under the destination" becomes "under the destination it deletes only sources in `.sounding\intake`"; rev bump |
| `docs/BUGS.md` | BUG-21 closed with its test |

### Phase 2: BUG-19

A failing test built from the ref names of `D:\repos\dyammarcano\maildrop` (read with `sounding refs`), then the fix
at the path it shows, in `crates/organize/src/plan.rs`. Done when the test fails before the fix and passes after.
`_sin-origin` waits for this phase.

Built 2026-11-15. The reflog shows one item that wrote `…/wip/acer-projects-maildrop` and `…/wip-1` in the same
second and then planned `…/wip`. Each source's `wip` name was chosen against that source's own adds only. Two
changes:

*   `wip_add` now also avoids fallback names and equal names.
*   `distinct_wip_names` checks every `wip` of an item, once the item's adds are complete, against all of the item's
    names and the target's refs. It runs in `project_item` and in `join`.

Which path planned the second `wip` is not traced. The item-level check covers every path.

### Phase 3: the runbook

The operator's data, one folder per run, in the order above. Each step's pass condition is the gate for the next
step. No code.

### Verification Plan

*   **Build and tests**, after taking a build slot (`~/.claude/tools/build_slots.py`), with
    `CARGO_TARGET_DIR=D:\cargo-target\sounding-shard`:
    *   `cargo fmt --all --check`
    *   `cargo clippy --workspace --all-targets --offline -- -D warnings`
    *   `cargo test --workspace --offline`
*   **Falsification**: each new test must fail with its change reverted.
*   **Real data** (Phase 3): each step's pass condition, read from `sounding states` and `sounding move`'s output;
    the top-level listing of `D:\repos` at the end, which must show organization folders, `.sounding`, and `_ledger`
    until Warden takes `d-keys.json`.

<!-- Provenance: drafted via EGM, revision 2 after the Goldfish review. -->
