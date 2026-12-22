<!-- waves head=712135b date=2026-12-22 branch=docs/waves-2026-12-22b -->
# Waves: what the proofs of 2026-12-22 found

* **Repository:** inovacc/sounding · **Base:** main at 24f2b7a, the commit the registers were read at
* **Status:** draft, not reviewed
* **Seats:** gate `task check` run by the session inside a turn of Quilate's CLI (`quilate build run`; the rule relayed by the quilate session on 2026-12-22 sends every session to that CLI), which also runs each falsification · judge Codex 0.179.0 · branches Sounding · review EGM stage 5
* **Register reading:** `docs/BUGS.md` at 24f2b7a, rev 153, read by its words as
  `docs/waves/2026-12-22-bugs-not-reached.md:7-13` read it, plus what that file's four waves wrote (PRs #159 to #162):
  each row one of its items took ends with a `Changed` or `Seen` note and `pendiente de confirmación humana`, and four
  rows were filed during it (BUG-178 to BUG-181). `docs/BACKLOG.md` at 24f2b7a, rev 082: one row filed since (B-95);
  its open rows are counted and not read again (the operator's goal of 2026-12-22 names the bugs). No repairs of a
  register in this branch.

## Goal

A delivery ends the branch its own merge put in the base, whatever state the base checkout is in, and a push that
fails at that point is named. Uncommitted work that changed after it was first brought is brought again. A manifest
that cannot be read keeps the copy it may name, and a branch configuration that cannot be removed is said. A source
found broken brings the branches that are whole.

Checked by: the proof of each item in the ledgers below, run with `S` on the data its wave names. Whether that is what
was wanted is the operator's answer: pendiente de confirmación humana.

## Rows in this run

| Row | Register | Item | Acceptance parts |
|---|---|---|---|
| BUG-178 | BUGS | 1.1, 1.2 | (b) after a merge this command made, the branch is ended by what the base holds after that merge, also when the base checkout cannot be fast-forwarded; (a) a push that fails is named: which reference, git's reason, in Sounding's own line |
| BUG-181 | BUGS | 2.1 | uncommitted work that changed after its `wip` branch was written is planned and brought again under a free name; `plan` does not say «ya está» for it |
| BUG-179 | BUGS | 3.1 | (e) a root manifest that cannot be read or is over the limit keeps the copy waiting, and the line names the manifest |
| BUG-177 | BUGS | 3.2 | (b) a branch configuration that cannot be read or removed is said in an `aviso:` line |
| BUG-180 | BUGS | 4.1 | a source whose HEAD does not resolve at scan time and whose objects exist brings its complete branches; the broken one is named |

5 rows.

## Not in this run

Open rows at 05fde32 were 255 (`docs/waves/2026-12-22-bugs-not-reached.md:52-55`). Filed since: 5 (BUG-178 to
BUG-181, B-95). 255 + 5 = 260.
In this run 5 · in an undelivered wave of an earlier file 0 · excluded below 164 · not reached 91.
5 + 0 + 164 + 91 = 260.

| Row | Class | Why |
|---|---|---|
| the 140 rows excluded in `docs/waves/2026-12-22-bugs-not-reached.md:57-64` | as that table classes them | unchanged at 24f2b7a |
| 23 of the 24 rows that file took (all but BUG-177) | verdict owed | each cites its item and its pull request (#159 to #162) |
| BUG-93 | decision | decision 1 below |

Parts of rows that stay open and are not taken, each already said in its row: BUG-179 (b) and (a)'s permission case
cannot be staged on this machine without changing the access rights of a folder; (c) and (d) are as designed; (f) is a
cost, and a change for speed waits for a measurement (R7). BUG-175 (a) is speed (R7), (c) keeps a copy waiting, (d) is
reftable, (e) needs the window. BUG-177 (a) cannot be closed while `git switch` takes no lock; (d) has no falsifier.
BUG-174: the helpers without a test of their own. BUG-123 and BUG-133 wait for a message only their reporter or a
failing run can give.

Not reached (91): BUG-16, BUG-72, BUG-74, and the 88 open rows of `docs/BACKLOG.md` (87 of that file's count and
B-95). BUG-16 and BUG-74 ask for a new command each and BUG-72 for a new source of evidence in the ranking of `new`;
each needs a design before an item can name its proof. None was judged unbuildable.

## Decisions taken by default

| # | Decision | Default taken | Whose it is |
|---|---|---|---|
| 1 | BUG-93, the folders `_sin-origin` and `_origen` in `D:\repos` | not in this run. The code no longer writes them: a repository without `origin` goes to `<dest>\sin-origen\<repo>` (`OWNER_WITHOUT_ORIGIN`, `crates/organize/src/plan.rs:24`). What is left is 86 repositories of the operator in two folders `keep` refuses to judge (`source_allowed`, `crates/organize/src/release.rs:381-395`); letting `keep` judge them, or moving them, acts on his copies | operator's |
| 2 | Who compiles | the session, only inside a Quilate turn (`quilate build run … -- task <name> JOBS={jobs}`, or `quilate build wait` and `release` around several tasks); labelled `self-run through Quilate` | operator's rule, as relayed |
| 3 | Proofs that write | on scratch homes and scratch copies only, each with its own index. No pull request is merged and no branch is pushed to GitHub for a proof | session's |
| 4 | 1.1 and 1.2, proofs that need a merge on GitHub | the proof is the test with the forge replaced, plus one live reading at this file's own deliveries (`--deliver --merge` from the base checkout prints the branch's end). The case of a base checkout that cannot be fast-forwarded is not staged on GitHub; it is owed to the next delivery of a session whose base checkout is in that state (the specs session, BUG-178's second report) | session's |
| 5 | 2.1, the name of the second branch | the first free of `copia/<slug>/wip`, `wip-1`, … as `wip_add` already picks for a name that is taken by another copy; the older branch is kept | session's |
| 6 | 3.1, what an unreadable manifest does | the copy waits (nothing is deleted on a guess); the line is «no se pudo leer <manifiesto> de <otro>», of the kind `no se pudo` | session's |
| 7 | 4.1, which broken sources | only `BrokenRefs` (objects, HEAD and config exist; `crates/git/src/lib.rs:218-224`). The other unreadable classes stay «aún no se recupera» | session's |

## Work Breakdown

`S` is the console program the wave's worktree builds: `task build:cli` inside a Quilate turn with `CARGO_TARGET_DIR`
set to `C:\cargo-target\sounding-fix`, copied from `C:\cargo-target\sounding-fix\release\sounding-cli.exe` to
`<scratch>\w<k>\S.exe`, where `<scratch>` is `C:\Users\dyamm\AppData\Local\Temp\claude\s\869848204540\scratchpad`. An
expected line is matched as a substring of the program's line. `P` is `S --db <scratch>\w<k>\index.sqlite`. A scratch
home is made as `docs/waves/2026-12-22-bugs-not-reached.md:92-95` makes it.

| Wave | Cause | Kind | Items | Depends on |
|---|---|---|---|---|
| 1 | a delivery reads the base before its own merge reached it | fix | 2 | - |
| 2 | `plan` takes a `wip` branch's name as proof that the work was brought | fix | 1 | - |
| 3 | a read that fails is taken as «nothing there» | fix | 2 | - |
| 4 | a source found broken never reaches the code that brings whole branches | fix | 1 | wave 2 (both edit `crates/organize/src/plan.rs` and `apply.rs`) |

### Wave 1: a delivery reads the base before its own merge reached it

* **Kind:** fix · **Depends on:** nothing · **Branch:** `fix/deliver-ends-by-its-merge`
* **Done-signal:** after a merge made by `--deliver --merge`, the branch is ended although the base checkout could not be fast-forwarded, and a failed deletion on the remote is one line of Sounding's naming the reference and git's reason.
* **Real data:** the tests' repositories staged with git and a forge replaced in the test; live, this wave's own delivery from `B:\platform\inovacc\sounding`.
* **Needs the operator:** nothing.
* **Gate:** - · **Judge:** -

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 1.1 | BUG-178 (b) | `deliver` (`crates/cli/src/workspace.rs:1875-1990`): `fetch_origin_warn` runs once before the merge (`:1886`); after the merge only `update_base` (`:1964`, body `:2165-2200`) moves `origin/<base>`, through `git pull --ff-only`, and it skips when the base checkout is dirty, is not on the base or has no local base (`:2173-2185`). `worktree::done` (`:1968`) then counts against the stale `refs/remotes/origin/<base>` (`against_base`, `crates/project/src/worktree.rs:1105-1120`) and answers «tiene N commits que origin/<base> no tiene: se queda» (`:1644-1648`). Change: after a merge that answered, `origin`'s base is fetched (`git fetch origin <base>`, inside the deadline the other remote reads use) before `done`, whether or not `update_base` pulled; a fetch that fails is an `aviso:` line and the branch is judged as today. The test at `workspace.rs:5795` (a dirty base keeps the branch) is read first: what it asserts about the base checkout stays, what it asserts about the branch changes with this item | `a_delivery_from_a_dirty_base_checkout_ends_the_branch_its_merge_put_in_the_base` in `crates/cli/src/workspace.rs`: forge replaced, origin a bare folder that receives the merge when the forge merges, the base checkout with one modified tracked file; after `deliver` the local branch is gone and the base checkout's file is untouched | read-only on what the command prints at this wave's own delivery (`sounding feature deliver-ends-by-its-merge --repo inovacc/sounding --kind fix --deliver --merge`, run by the build installed before this wave: the Before) and at wave 2's delivery (the build of this wave) → `rama fix/… borrada` and no line «se queda» |
| 1.2 | BUG-178 (a) | `delete_remote_branch` (`crates/cli/src/workspace.rs:2152-2162`) runs `git push origin --delete <branch>` with git's stderr inherited, so git's «error: failed to push some refs to …» reaches the terminal bare, beside Sounding's «rama: {branch} se queda en origin, no se pudo borrar: {e:#}» (`:2160`). Change: git's stderr is captured and its last line that starts with `error:` or `!` goes inside Sounding's one line, which names `refs/heads/<branch>`; nothing of git's is printed bare | `a_remote_deletion_that_fails_is_one_line_with_the_reference_and_gits_reason`: origin a bare folder whose `pre-receive` hook refuses a deletion; the returned text is one line, holds `refs/heads/<branch>` and the hook's words, and the captured stderr is not printed | scratch home whose bare origin has that hook; the function is reached through the test only (decision 4) → the test's line, quoted |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 1.1 | - | - | - | not started |
| 1.2 | - | - | - | not started |

* **Gate:** - · **Judge:** -

### Wave 2: `plan` takes a `wip` branch's name as proof that the work was brought

* **Kind:** fix · **Depends on:** nothing · **Branch:** `fix/changed-work-is-brought-again`
* **Done-signal:** on two scratch copies whose untracked file changed after the first `apply`, the second `apply` writes a second branch holding the new content, and the third `plan` says «ya está».
* **Real data:** two copies without `origin` of one repository staged with git under `<scratch>\w2`, one untracked file each (the staging of item 4.7 of the earlier file).
* **Needs the operator:** nothing.
* **Gate:** - · **Judge:** -

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 2.1 | BUG-181 | `wip_add` (`crates/organize/src/plan.rs:1167-1223`) reads only `row.dirty_count > 0` (`:1174`) and returns `None` when the destination already has the branch (`:1214-1215`), so `project_item` (`:1461-1479`) finds nothing to add and answers `Action::Present` with «el destino ya tiene todo lo que aportan las fuentes». `apply`'s step skips by name too (`refs_exist`, `crates/organize/src/apply.rs:490-496`). The only comparison of trees is `work_held_as_commit` (`crates/organize/src/keep.rs:922-982`). Change: when the branch exists and the copy has uncommitted work, the tree of that work (`wip_tree_report`, `apply.rs:1802`) is compared with the tree of the existing branch; equal → as today; different → the add is planned under the first free name (decision 5) and `apply` writes it. A copy whose tree cannot be read is planned as today and the reason says so | `uncommitted_work_that_changed_after_its_wip_branch_is_brought_again` in `crates/organize/tests/organize_flow.rs`: apply, change the untracked file, scan, plan → an add named `…/wip-1`; apply → that branch holds the new content and the first branch the old; plan again → `Present`. And `uncommitted_work_that_did_not_change_is_not_planned_again` for the equal case | `P apply --dest <scratch>\w2\d` twice with the file changed and scanned in between → second run prints `paso wip:` for each copy; `git -C <target> show <…/wip-1>:<file>` → the new content; third `P plan` → `ya está` |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 2.1 | - | - | - | not started |

* **Gate:** - · **Judge:** -

### Wave 3: a read that fails is taken as «nothing there»

* **Kind:** fix · **Depends on:** nothing · **Branch:** `fix/failed-reads-are-said`
* **Done-signal:** a copy named by path in a manifest over the limit waits with the manifest in its line, and an archived deletion whose configuration cannot be removed says so in an `aviso:` line.
* **Real data:** a scratch home under `<scratch>\w3` with a second repository whose root `Cargo.toml` is over 1 MiB and names a scratch copy by path; a scratch home with a branch `feat/cfg` that has `branch.feat/cfg.*` entries.
* **Needs the operator:** nothing.
* **Gate:** - · **Judge:** -

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 3.1 | BUG-179 (e) | `crates/organize/src/bypath.rs`: a root manifest over `MANIFEST_MAX` (`:13`) or one that cannot be read is skipped in silence (`:31`), so it names no path and the copy can go. The size is read before the file, not bounded by the read. Change: the read is bounded by the limit (`take`), and a manifest that is over it or cannot be read answers «unknown»; `keep` makes the copy wait with «no se pudo leer <manifiesto> de <otro>» (decision 6), only when that other repository is not the copy itself | `a_manifest_over_the_limit_keeps_the_copy_waiting` and `a_manifest_that_cannot_be_read_keeps_the_copy_waiting` (a folder named `Cargo.toml`) in `crates/organize/tests/keep_flow.rs`; in `bypath.rs`, the limit's edge: a manifest of exactly `MANIFEST_MAX` bytes is read, one byte more is unknown (R5) | `P keep <copy> --dest <home> --delete` → a line that starts with `[espera]` or `[se queda]` and holds `no se pudo leer` and `Cargo.toml`; the copy's folder is there |
| 3.2 | BUG-177 (b) | `forget_branch_config` (`crates/project/src/janitor.rs:653-675`) returns in silence when the local configuration cannot be opened (`:654-659`), skips an `entries` failure (`:662`) and discards `remove_multivar` errors (`:673`); the caller (`:584-586`) answers `Ok(Some(tag))`. Change: it returns what it could not do, and the sweep prints «aviso: la configuración de <rama> no se pudo quitar: <motivo>» after the deletion's own line; the deletion still counts | `a_configuration_that_cannot_be_removed_is_said` in `crates/project/src/janitor.rs`: `.git/config.lock` present when the branch is deleted with `--archive`; the branch is gone, the tag is there, and the returned notes hold the line | scratch home, `feat/cfg` with one commit and `git config branch.feat/cfg.remote origin`, a file `.git\config.lock` made by hand: `P janitor --repo inovacc/sounding --sweep --branch feat/cfg --archive` → `aviso: la configuración de feat/cfg no se pudo quitar` |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 3.1 | - | - | - | not started |
| 3.2 | - | - | - | not started |

* **Gate:** - · **Judge:** -

### Wave 4: a source found broken never reaches the code that brings whole branches

* **Kind:** fix · **Depends on:** wave 2 · **Branch:** `fix/broken-source-brings-whole-branches`
* **Done-signal:** a scratch source whose HEAD is detached on a deleted commit, scanned in that state, is applied and its whole branches are in the target, with the broken reference named.
* **Real data:** under `<scratch>\w4`, a repository staged with git: `main` with two commits, `side` on the first, HEAD detached on a third commit whose object file is deleted before the scan.
* **Needs the operator:** nothing.
* **Gate:** - · **Judge:** -

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 4.1 | BUG-180 | `git::diagnose` (`crates/git/src/lib.rs:129`, `:218-224`) classes the folder `BrokenRefs`; it is stored as an unreadable row with no repository row (`crates/cli/src/lib.rs:1153-1156`, `Index::record_unreadable`, `crates/index/src/lib.rs:1262`). `plan` makes it a `left_out` item of `Class::Recoverable` with no target (`crates/organize/src/plan.rs:609-622`) and `apply` returns early for that class (`crates/organize/src/apply.rs:467-468`). `mirror` (`apply.rs:865-930`) already brings one pack per reference when the whole pack fails and names the reference that fails (`:904-906`); it reads the references live (`mirror_refs`, `:868`). First step, before any change: whether `git::open_repository` opens such a folder and `mirror_refs` lists its branches; if not, the item is amended to say what it needs instead. Change (decision 7): a `BrokenRefs` row with objects is planned as a new repository, key `ruta:<root>`, target from the namer under the owner without origin or its `origin`'s owner when the configuration gives one, and `apply` runs `mirror` for it; the target's HEAD is the first branch that came, as item 4.4 of the earlier file showed for a source broken after the scan. A source from which nothing came leaves no target (`NO_COMPLETE_HISTORY`, `:914-925`) | `a_source_found_broken_brings_its_complete_branches_and_names_what_did_not_come` in `crates/organize/tests/organize_flow.rs` (HEAD detached on a missing object before the scan; target has `main` and `side`; a conflict names HEAD or the missing object); `a_source_found_broken_with_no_whole_branch_leaves_no_target`; the plan line of a `BrokenRefs` row no longer says «aún no se recupera», and that of another unreadable class still does | `P scan <scratch>\w4\src`, `P plan --dest <scratch>\w4\d` → a line that starts with `crear` for the source; `P apply --dest <scratch>\w4\d` → `Done` and a `conflicto:` line; `git -C <target> branch --format=%(refname:short)` → `main` and `side` |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 4.1 | - | - | - | not started |

* **Gate:** - · **Judge:** -

## Amendments

| Date | What changed | Why |
|---|---|---|
