# Organizar: map a disk, group repeated repositories and consolidate them
<!-- rev:021 (RFC 3339) 2026-12-31T13:14:25Z -->

Specification of Sounding's **Organizar** capability. Status: **specified** (2026-11-01); slice 1 (identity in the index
and `sounding organize duplicates`), slice 2 (`sounding organize plan`, `organize::plan`) and slice 3 (`sounding organize apply`, `organize::apply`)
are built since 2026-11-12; the window (slice 4) is missing. Two operator decisions (2026-11-12) amend the original text:
no underscore-prefixed folder in the destination (R-1, R-2, R-11) and one SQLite file for all metadata (R-12, R-19, R-20).
The slice plan is in [`plans/2026-11-01-organize.md`](plans/2026-11-01-organize.md); the decision that allows writing into
the destination tree is [`adr/0002-organize-writes-only-its-own-destination-tree.md`](adr/0002-organize-writes-only-its-own-destination-tree.md).

The words Sounding prints stay in Spanish, in backticks, because they are the product's output: plan actions (`crear`,
`añadir ramas`, `ya está`, `recuperable`, `omitir`, `conflicto`), classes (`sin_historia`, `historia_incompleta`, …),
release states (`en el destino`, `falta`, …), verdicts (`redundante`, `aporta`, `desconocido`), the branch prefixes
`copia/` and `recuperado/`, and the `wip:` commit message. Each is glossed in English where it first appears.

## 1. What it does for the person

The person has a disk with hundreds of git repositories, many cloned two or three times to make a small change, and
wants to end with **one folder per organization and one repository per project**, without losing any commit or any
uncommitted change left in some copy.

Sounding:

1. **Maps** the disk (or the folders already added) and reads from each repository its `origin`, its HEAD, its
   branches, its stashes and whether it has uncommitted changes.
2. **Groups** the repositories that are the same project and says, for each copy, what it has that the others do not.
3. **Proposes** a tree `<destination>/<org>/<repo>` and, per group, which copy is canonical and which branches each
   other copy will contribute.
4. **Applies** the plan if the person asks: creates the tree, brings into each consolidated repository the branches of
   all its copies (`copia/<path>/<branch>`), turns each copy's uncommitted changes into a commit, and records in
   Sounding's index the report with what is already safe to delete (R-19). **It never deletes, never pushes, never
   writes into the copies.**
5. The person merges the `copia/*` branches with their own tools and deletes the copies by hand.

Measured on `B:\` on 2026-11-01 (`B:\git-inventory-2026-11-01.md`, produced by `B:\.scripts\00-A_scan_git_repos.go` and
`01-A_report_duplicates.go`): 721 repositories, 109 organizations, 60 projects with more than one clone, 149 without
`origin`, 353 with uncommitted changes. The main cause is three copies of the same old laptop (`B:\projects\laptop\`,
`B:\projects\others\Shared Drive_2\laptop\`, `B:\projects\projects\`).

## 2. Vocabulary

| Term | Meaning |
|---|---|
| **Repository** | A folder with `.git` (directory or file) that the index knows. |
| **Project** | The set of repositories that are the same work. Key: normalized `origin`; without `origin`, the id of the first commit of the history (root commit). |
| **Copy** | Each repository of a project. |
| **Canonical** | The copy that becomes the consolidated repository. |
| **Contribution** | What a copy has and the canonical does not: own commits per branch, stashes, uncommitted changes. |
| **Nested** | A repository whose root is inside the working tree of another indexed repository that tracks it (R-3): a submodule, a vendored dependency, a linked worktree. |
| **Destination** | The folder the person chooses for the consolidated tree. The only write zone (ADR-0002). |

## 3. Rules

### 3.1 Project identity

- R-1 Normalized `origin`: lowercase host and owner, no trailing `.git`, no trailing slash, no credentials;
  `ssh://git@host/`, `git@host:` and `https://host/` are treated as equal (`crates/domain/src/origin.rs`,
  `normalize_origin`). Every host is treated like GitHub: the org is the owner (first path segment) and the repo the
  last segment, whether the host is `github.com` or another one (`codeberg.org`, a local Gitea `127.0.0.1:3000`, …). The
  project key keeps the host (`github:inovacc/omni`, `codeberg.org:owner/repo`), so two hosts never merge. The key is
  lowercase, the repo name too (the destination is Windows and case-insensitive); the repo folder keeps the canonical's
  spelling. An `origin` without host and owner (a local path) gives no key and is treated as having no `origin`. There
  is no `_otros` folder.
- R-2 Without `origin`: the key is the root commit (the parentless commit reachable from HEAD; with several, the
  oldest). A repository without `origin` whose root commit is that of a project WITH `origin` joins that project as one
  more copy (it is not a fork case, R-4). If its root commit matches projects with different `origin`s, none is chosen
  and it is reported as *unclassified*. Those that match no project with `origin` are grouped among themselves by root
  commit (key `root:<commit>`). If the history is truncated by the scan limit (`commits_truncated`,
  `crates/index/src/lib.rs`) or the clone is shallow, the repository is not grouped and is reported as *unclassified*.
- R-3 A nested repository never enters a group or the plan. It is listed apart as nested, with its parent. Nested is a
  repository the parent tracks: a submodule, or a copy whose files are in the parent's index. A repository inside
  another's folder that the parent does not track is a project of its own (2026-11-14: `B:\platform` is a repository
  and holds 1552 `<org>\<repo>` clones it does not track). If the parent cannot be read, the repository stays nested. The
  scan also searches inside every repository it finds, with no depth limit by default.
- R-4 Two repositories with different `origin`s but the same root commit are reported as a *possible fork* and are not
  grouped. This applies only to two different `origin`s: a repository without `origin` with that root commit is not a
  fork, it joins the project (R-2).

### 3.2 Each copy's contribution

- R-5 For each local branch of the copy: the commits reachable from it that are not reachable from any branch of the
  canonical. It is computed from the indexed commits (`commits.oid`, `commits.parents`); if either history is
  truncated, the contribution is marked *unknown* and the copy is not considered redundant. With a truncated history,
  the count is a minimum ("at least N own commits") and, with none proven, unknown. The index keeps the commits
  reachable from HEAD: a commit that only a non-HEAD branch of the canonical reaches is not recognized, so the count may
  be too high but never too low, and *redundant* is only said when every branch of the copy is inside the canonical.
- R-6 Uncommitted changes: what `sounding repo status` returns today (`crates/cli/src/lib.rs`), including untracked files
  and excluding ignored ones. A count and a list of paths, plus a **fingerprint** (`dirty_hash`, R-20): the hash of the
  sorted relative paths with the change class and the content hash of each file. It is equal in two copies exactly when
  they have the same changes, on any machine and under any root; null if the tree is clean or could not be read.
- R-7 Stashes: each entry of `refs/stash` with its message and the id of its commit; two stashes are the same when the
  id matches.
- R-8 A copy is **redundant** when its contribution is zero in everything: no branch with own commits, and its HEAD is
  reachable from some branch of the canonical. Uncommitted changes and stashes count as a contribution only if the
  canonical (or a copy already counted) does not have them identical: uncommitted changes are identical when they have
  the same HEAD and the same fingerprint (R-6); a stash, when it has the same id. A copy with uncommitted changes and no
  fingerprint, against a canonical that also has uncommitted changes, is *unknown*, never *redundant*.

### 3.3 Choosing the canonical

- R-9 The canonical is the copy whose branches reach the largest number of the group's commits; on a tie, the one with
  the most recent HEAD by committer date; on a further tie, the shortest path.
- R-10 The person can set another canonical in the plan before applying.

### 3.4 Destination tree

- R-11 `<destination>/<org>/<repo>`, with `org` the owner in `origin` and `repo` its name (R-1: also for another host).
  Without `origin` (after grouping by root commit, R-2): `<destination>/<owner>/<folder-name>`, with `<owner>` the
  person's account, which comes in through a plan option: the operator chose their account `cuenta-propia` for these
  (2026-11-12) and the code does not hard-code it. The index records them as having no remote (`origin` null). The
  destination has no underscore-prefixed folders. Name collision: suffix `-2`, `-3`.
- R-12 The destination is refused if it is inside an indexed repository or if a source is inside it. **Amendment
  (2026-11-12):** a destination that already holds repositories (e.g. `D:\repos`, imported earlier by scripts) is
  accepted even if it is not registered: R-23 prevents overwriting anything, and each existing folder is compared with
  the source (§3.8). The destination is registered in the index on apply (R-20).
  **Amendment (2026-11-15, design `docs/designs/2026-11-15-destination-and-repo.md`):** a source inside the destination
  is never accepted (`release::source_allowed`, checked by `plan_into` before anything is planned and again by
  `keep`/`move`); a leftover folder of an older layout is carried first with `sounding organize intake` into the intake, which
  lies beside the destination. Only a repository in its place, exactly `<destination>\<org>\<repo>` with `org` starting
  with a letter or digit (`release::canonical`), holds a source for `keep` and `move`: never the source itself, the
  intake or a leftover folder.
  **Amendment (2026-12-31, BUG-153):** `keep` judges in place, and never with `--delete`, one folder inside the
  destination: a submodule checkout (its `.git` a file that names `<repo>\.git\modules`) that its repository no longer
  tracks. That repository never counts as holding it. A tracked submodule is not judged alone.
  **Amendment (2026-11-15, operator: «no es sano tener esas carpetas en la misma raíz de los repositorios … si mañana
  yo quiero destruir la carpeta repos, ahí me va a llevar lógica de negocio, que no es aceptable»):** the destination
  holds only `<org>\<repo>`. Sounding's work area (`intake`, `files`) lies beside it on the same drive, at
  `<parent>\sounding\<destination name>` (`intake::work_area`; `D:\repos` → `D:\sounding\repos`), so that deleting the
  destination deletes repositories and nothing of Sounding's, and a move into the intake stays a rename. A destination
  that is the root of a drive has no beside and `intake` refuses it.
- R-13 The consolidated repository is born as a local clone of the canonical with **all** its local branches (not only
  HEAD), its tags, and `origin` equal to the canonical's `origin`. No push upstream is configured.

### 3.5 Branches of the copies

- R-14 Each local branch `<branch>` of a non-canonical copy enters as `copia/<slug>/<branch>` (`copia` = copy), where
  `<slug>` is the copy's path relative to the disk root, lowercase, separators and spaces turned into `-`, no characters
  outside `[a-z0-9._-]`, at most 60 characters (e.g. `B:\projects\laptop\projects\omni` →
  `projects-laptop-projects-omni`). **Decided (2026-11-12; the operator did not choose `1`, `2`, `3`): the slug.** It
  keeps where each branch came from and ends in the name of the copy's folder. In an existing destination, a missing
  branch of the canonical enters under its own name; if another history holds that name, as
  `copia/<canonical-slug>/<branch>`.
- R-15 Each stash enters as `copia/<slug>/stash-<n>`, pointing at the stash commit: the stashes of every copy, the
  canonical one too (BUG-193); a repository already in its place gets none.
- R-15a A commit only a detached `HEAD` of a copy reaches enters as `copia/<slug>/head` (or the next free `head-<n>`),
  for the canonical copy too, into a new destination as into an existing one; a repository already in its place gets none
  (BUG-192).
- R-16 If the copy has uncommitted changes, a commit `wip: cambios sin confirmar en <ruta>` ("uncommitted changes in
  <path>") is built. Its tree is the copy's working tree (modified tracked files and untracked files that are not
  ignored), its parent is the copy's HEAD, its author and committer are `Sounding Organizar <organizar@sounding.local>`,
  and its date is the date of application. It enters as `copia/<slug>/wip`. The copy's working tree is read; it is
  never written to, and nothing in it is `git add`-ed.
- R-17 The canonical's branches keep their names. A `copia/<slug>/<branch>` whose target is already reachable from a
  branch of the canonical is created anyway (it is cheap and leaves a record), marked *redundant* in the report.
- R-18 Idempotence: an existing ref with the same target is skipped; one with a different target is not touched and is
  reported. A `wip` branch counts as already brought only when one of that copy's `wip` branches carries the same
  fingerprint (`Sounding-Dirty-Hash`); otherwise the newer work enters under the next free name.
- R-18a A repository already in its place (the source is the target) gets no `wip` branch: its uncommitted work is where
  the person left it (BUG-190).

### 3.6 Application report

- R-19 The application report is a table in Sounding's index (`%LOCALAPPDATA%\Sounding\index.sqlite`), not a file in
  the destination. It holds the journal of each run with its date and scan roots; per project, the canonical and each
  copy with its imported branches and its contribution; the list **"already represented in the destination, safe to
  delete"** (the redundant copies and those that contributed everything with no *unknown* contribution); the nested
  repositories left in place; the possible forks; the unclassified; and the errors. Its code belongs to slice 3.
- R-20 The destination is registered in the index as Sounding's own (an index table: format version, date, roots and,
  per consolidated repository, the canonical and the working-tree hash of each copy whose wip was built, for R-18 and to
  rebuild the wip only if it changed). No marker or report file is written into the destination: one SQLite file holds
  all the metadata (operator, 2026-11-12). Its code belongs to slice 3.

### 3.8 Source classes and plan actions (2026-11-12)

`organize::plan` gives each project an action (`crear` = create, `añadir ramas` = add branches, `ya está` = already
there, `recuperable` = recoverable, `omitir` = skip, `conflicto` = conflict), a class and a reason. Measured on `F:` on
2026-11-12:

| Class | What it is | Action |
|---|---|---|
| `normal` | history, with or without `origin` | `crear` if the destination does not exist: a mirror of the canonical (all its branches and tags, HEAD, `origin` without credentials) plus, from each copy that contributes (not redundant), its branches with own commits, its stashes as `copia/<slug>/stash-<n>` and its uncommitted changes as `copia/<slug>/wip` (R-14 to R-16). Into a destination that exists, a commit that only a tag of a source reaches comes as the branch `copia/<slug>/tag/<tag>`; no tag is written there (BUG-194). The canonical's uncommitted changes are not brought: the canonical never appears as safe to delete |
| `sin_historia` (no history) | a `.git` without objects or empty, or a repository without commits, with files in the tree | `crear` under `<owner>/<folder>` (or `<org>/<repo>` if there is an `origin`): a single initial commit on `main` with the working tree minus `.git` and the `SKIPPED_DIRS` table. Files added or changed in a repository without commits after that come as `copia/<slug>/wip`, only into the destination made from it (BUG-195); a folder with no readable `.git` is brought once |
| `recuperable` | a `.git` with objects and without HEAD, refs or config (`partial_recoverable`) | with at least one commit, an applicable `recuperable`: destination `<owner>/<folder>` (the owner for repositories without `origin`, R-11); `apply` copies **all** the source's objects into the destination (the commits with incomplete history too) and creates a branch `recuperado/<first 12 characters of the commit>` (`recuperado` = recovered) for each tip whose complete history (parents, trees and blobs) is present; HEAD follows the newest complete tip. A tip with incomplete history gets no branch, and the plan names it (`historia incompleta: falta <oid>`, "incomplete history: missing <oid>"). Without any commit, nothing is applied and the plan gives the reason. `broken_refs` is still not recovered |
| `historia_incompleta` (incomplete history) | a source whose mirror an earlier apply refused, after the last scan, because none of its branches or tags has its complete history in the source | `omitir`, with the reason, until the source is scanned again; release reports it as `desconocido` |
| `nada` (nothing) | no history and no files | `omitir` |
| `gitfile_roto`, `worktree_enlazado`, `desconocido` (broken gitfile, linked worktree, unknown) | a gitfile pointing at a missing gitdir (agent worktrees), a linked worktree, an unclassified state | `omitir`, with the reason |

Existing destination (R-23): if the destination folder exists, it is never overwritten. It is opened and compared: for
each branch of the sources, if its commit is already reachable from a local branch of the destination nothing is done;
otherwise it is added as a branch. With no branches to add, `ya está`; with branches, `añadir ramas`; if it cannot be
read, `conflicto`. Without `origin`, an existing folder with the same name is the same project only if it holds the
project's root commit; otherwise the destination takes `-2`, `-3`. A repository without a known root commit (truncated
history) is not grouped and is its own project (`ruta:<root>`).

The plan reads the apply journal: a `wip` that an apply found to have no real changes over HEAD, and the refs that an
apply could not bring because their history is incomplete in the source (`unbringable`), are not planned again until
the copy is scanned again; release reports such a repository as `desconocido`.

Reftable destination (2026-11-12): libgit2 does not open a destination whose refs are stored with
`extensions.refstorage = reftable`. `plan` detects it explicitly (libgit2 fails and the `github` crate opens it as
reftable; any other failure stays `conflicto` with libgit2's message) and reads it with the crate: the branches and ref
names with its `RefStore`, `has_commit` with its `odb`, and `represented` with its `commit_reach` (`in_merge_bases`).
The plan logic is the same as with libgit2 (`DestRepo` with two readers). `apply` (`añadir ramas`) uses the crate to copy
into the destination's object store the objects reachable from each branch tip that the destination lacks (it stops at
what it already has), creates each `refs/heads/copia/...` with `Repository::create_ref` (create only: if the ref already
exists at the same commit it counts as "already there"; at another commit it is not touched) and reads it back. Limits:
the crate writes no reflog (`git reflog` shows no record of the added branch; the repository stays readable and
`git fsck` is clean), it does not move or delete refs, and uncommitted work (`wip`) is not brought into a
reftable destination (the plan notes it). Each `apply` adds one table to the repository (`tables.list`); git compacts it
on its next write.

Apply writes each project in steps (`init`, `mirror`, `head`, `origin`, `refs:<source>`, `wip:<source>`, or `snapshot`
and `checkout`). Each step is recorded in the index's `organize_journal` table before it runs (`started`) and after it
(`done` or `failed`); apply verifies the refs it wrote against the source's, and a new run skips the done steps whose
result is still in the destination. A failure stops only that project. A ref that exists with another target is not
touched and is reported as a conflict.

### 3.9 Releasing a source folder (2026-11-14)

Operator, 2026-11-14 (translated): deciding whether a source folder can be deleted "has to be logic of Sounding itself".
`organize::release(index, plan, folder)` answers, without deleting anything, whether deleting the folder would lose
something:

- Each repository under the folder (from the plan, the index and the unreadable folders) gets a state:
  `en el destino` (in the destination: the plan gives it `ya está`, or in `añadir ramas` no ref left to add comes from
  it), `falta` (missing: `crear`, `conflicto`, `recuperable` with a destination, or refs of its own that the plan still
  has to write, named), `nada que guardar` (nothing to keep: class `nada`) or `desconocido` (unknown: unreadable,
  outside the plan, or with refs an apply could not bring). A linked worktree is `en el destino` if it has no
  uncommitted changes (its branches live in the main repository) and `falta` if it has them: Organizar does not bring
  them.
- A walk of the folder names the folders with `.git` that the index does not have (bare repositories included) and
  counts the files outside every repository (with a sample of paths).
- For each repository, the entries git ignores are named (build output, `.env`): no repository keeps them, so deleting
  the folder loses them. They do not block the verdict; they are shown so the person can decide.

`releasable` is true only if every repository is `en el destino` or `nada que guardar`, and there are no `.git` folders
outside the index, no files outside repositories and no unreadable folders. Deleting remains the person's decision
(R-23).

### 3.10 Joining copies into an existing repository (2026-11-14)

Operator, 2026-11-14 (translated): "bring everything here: B:\platform\inovacc\lensr". Copies of one project that the
grouping keeps apart (another `origin`, another root commit) are joined by the person's decision:
`organize::join(index, destination, sources)` makes a one-item `añadir ramas` plan that brings from each source its
local branches as `copia/<slug>/<branch>`, its stashes and its uncommitted work, under the same rules as a project copy
(3.5). What the destination already has is not brought, its branches are not touched, and no tag is written (a commit only a tag reaches comes as `copia/<slug>/tag/<tag>`). A
source outside the index, or a destination that does not open, refuses the plan. `apply` writes it like any
`añadir ramas`: only into the destination. CLI: `sounding organize join <destination> <source>... [--apply] [--json]`.

### 3.7 What it never does

- R-21 It does not write, fetch into, check out, commit, stash or delete in any indexed repository.
- R-22 It does not push. It does not touch GitHub.
- R-23 It deletes nothing, not even in the destination: an existing destination is completed, never cleaned.

## 4. Surfaces

| Surface | Shape | Slice |
|---|---|---|
| Index | columns `origin`, `origin_key`, `root_commit`, `dirty_count`, `dirty_hash`, `stash_count`, `nested_in` in `repositories` and the table `stashes` (a new migration in `MIGRATIONS`, `crates/index/src/lib.rs`); `dirty_count` and `stash_count` are null until a scan of this version reads them: null is unknown, never zero | 1 |
| Index | tables for the application journal and for the destination registered as Sounding's own (R-19, R-20) | 3 |
| CLI | `sounding organize duplicates [--json]`: groups with copies, contribution and verdict | 1 |
| CLI | `sounding organize --dest <folder> [--root <root>...] [--canonical <project>=<path>] [--json]`: prints the plan, writes nothing | 2 |
| CLI | `sounding organize --dest <folder> --apply`: runs the plan and writes the report | 3 |
| Window | **Organizar** tab: the plan as a table per project, destination and canonical selectors, an **Aplicar** (apply) button whose confirmation repeats what will be written and what is never deleted; progress per repository | 4 |
| MCP | `list_duplicates` (read-only) and `organize_plan` (read-only) for agents and Lumi; `organize_apply` is **not** exposed to agents | 4 |
| CLI | `sounding organize plan --dest <folder> [--under <folder>] [--json]` (read-only) and `sounding organize apply --dest <folder> [--only <org>/<repo>] [--under <folder>]` (writes only under the destination); `--under` keeps the projects with a repository under that folder, each with all its copies (`organize::scoped`, 2026-11-14) | 2, 3 |
| Lumi | `organize_plan(dest)` (read-only) and `organize_apply(dest, only?)` (`Gated`: an active PIN and the person's permission), `crates/app/src/organize_tools.rs` | 2, 3 |
| Lumi | read-only tools `add_folder(path, depth?)` (discovers and indexes with the code of `sounding scan`), `duplicates_report()` and `repository_states(path?)`; `crates/app/src/organize_tools.rs` | 1 |
| Index | the column `linked_worktree` and the table `unreadable_repositories` (a new migration): a folder with `.git` that could not be opened is recorded with its state (`empty`, `partial_recoverable`: history recoverable if there are objects, `broken_refs`, `broken_gitfile`, `broken_lock`) instead of being discarded; `git::diagnose` classifies it | 1 |
| CLI and Lumi | `sounding organize release <folder> --dest <destination> [--json]` and `organize_release(folder, dest)` (read-only): whether the folder can be released and what holds it (3.9) | 9 |
| CLI | `sounding organize map <folder> --dest <destination> [--all] [--json]` (read-only, operator 2026-11-14: "Mapea el disco B"): every repository under the folder, a whole disk too, against the place the plan gives it, counted per top-level folder as `en su sitio` (in its place), `fuera, ya está en su sitio` (elsewhere, its place holds all of it: a leftover copy), `fuera, por traer` (elsewhere, still to bring), `anidado` (nested) or `sin sitio` (no place); `organize::map`, which judges each repository the way release does (3.9) | 9 |
| CLI | `sounding organize states [path] [--json]`: the index's repositories by state (with origin, without origin with commits, without commits, linked worktree) and the unreadable folders by state | 1 |
| Scan | `sounding scan <disk>` has no depth limit by default (`--depth 0`, the default since 2026-11-14, `crates/cli/src/lib.rs`). It skips `$RECYCLE.BIN`, `System Volume Information`, `node_modules`, `target`, `.stversions` and `Trash` (the `SKIPPED_DIRS` table, the only one; a gitfile pointing at a missing gitdir is not skipped: it is recorded as `broken_gitfile` and not imported). It searches inside every repository it finds, its submodules included (`discover`, `crates/git/src/lib.rs`); whether a repository found inside another is nested is decided by the parent's index (`git::tracks`, R-3) | 1 |

## 5. JSON format of `duplicates` and `organize` (the contract for the UI and the agents)

```json
{
  "generated_at": "2026-11-01T04:20:02Z",
  "roots": ["B:\\projects"],
  "projects": [
    {
      "key": "github:inovacc/omni",
      "org": "inovacc",
      "repo": "omni",
      "destination": "B:\\repositorios\\inovacc\\omni",
      "canonical": "B:\\projects\\projects\\omni",
      "copies": [
        {
          "root": "B:\\projects\\laptop\\projects\\omni",
          "slug": "projects-laptop-projects-omni",
          "head": "579a07343c…",
          "branches": [{ "name": "main", "own_commits": 99, "target_ref": "copia/projects-laptop-projects-omni/main" }],
          "stashes": 1,
          "dirty": 1367,
          "verdict": "aporta",
          "reasons": ["99 commits propios en main", "1 stash", "1367 archivos sin confirmar"]
        }
      ]
    }
  ],
  "nested": [{ "root": "B:\\inovacc-core\\warden\\crates", "parent": "B:\\inovacc-core\\warden" }],
  "possible_forks": [],
  "unclassified": [{ "root": "…", "reason": "historia truncada" }]
}
```

`verdict` ∈ `redundante` (redundant) | `aporta` (contributes) | `desconocido` (unknown); `reasons` and `reason` are
product text, in Spanish. In slice 1, `duplicates` has no `roots`, `destination` or `target_ref`, and adds
`canonical_head`, `canonical_dirty` and `canonical_stashes` to the project; `org` is `null` without `origin`; `stashes`,
`dirty` and `own_commits` are `null` when they could not be read or counted. In `organize --apply`, each copy adds
`imported: [refs]`, `skipped: [refs]`, `conflicts: [refs]`.

## 6. Real data for testing (on this machine, 2026-11-01)

| Project | Copies | What must come out |
|---|---|---|
| inovacc/omni | `B:\projects\projects\omni` (HEAD ff86e165, 2026-06-20, 39 local branches), `B:\projects\laptop\projects\omni` and `B:\projects\others\Shared Drive_2\laptop\projects\omni` (HEAD 579a0734, 99 ahead, 1367 dirty, 1 stash) | canonical `projects\projects` if it contains 579a0734; otherwise a contribution of 99 own commits in the two laptop copies, which are identical to each other |
| inovacc/togo | three copies with the same HEAD 89632ae2, 237 ahead of the remote; dirty 1408, 1408 and 60 | no branch with own commits; all three with a wip; the canonical is the one with 60 dirty, by R-9 tie → shortest path |
| cuenta-propia/weaver | `projects\projects\weaver` (branch `chore/next-steps-2026-07-01-b`, 5 local branches) and `Shared Drive_2\laptop\projects\weaver` (main 308 ahead, 1289 dirty) | a real contribution in both; none redundant |
| inovacc/tse-data | `B:\golang\tse-data` and `B:\golang\tse-data-parquet`, same HEAD, different branches | one project, two branches, none redundant because of the dirty files |
| inovacc/crates | 13 copies, 12 nested | only `B:\rust\inovacc-crates` and `B:\inovacc\crates` enter the group; the rest go to `nested` |
| without origin | 149 | grouped by root commit (those sharing it with a project with `origin` join that project, R-2); they go to `<destination>/<owner>/<folder>` (R-11) |

## 7. Out of scope

- Merging the `copia/*` branches into `main`: the person does it.
- Deleting the copies: the person does it with the report's list.
- Moving the destination tree to another disk, or publishing to GitHub.
- Bare repositories, or a `.git` file whose `gitdir` points outside the scanned disk.

## 8. git dependency (recovery)

Reading a folder that has only `objects/` (listing objects and tips, finding the first missing object, copying objects)
lives in the `github` crate (`src/git/partial.rs`, branch `feat/partial-objects`, row P1 of its `PORT-TRACK.md`), not in
Sounding. `crates/organize` uses it through a path dependency (root `Cargo.toml`, `github`) on
`B:\platform\inovacc-shared\github-integ` (the crate's `integ/sounding` branch: `feat/partial-objects` plus reftable ref
reading and creation, rows 10 and 11 of its `PORT-TRACK.md`). The destination's refs and checkout use the existing apply
code.
