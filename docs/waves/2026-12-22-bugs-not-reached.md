<!-- waves head=05fde32 date=2026-12-22 branch=docs/waves-2026-12-22 -->
# Waves: the bug rows no wave had reached

* **Repository:** inovacc/sounding · **Base:** main at 05fde32, the commit the registers were read at
* **Status:** draft
* **Seats:** gate `task check` by Quilate (`~/.claude/CLAUDE.md`, "Quilate alone compiles, tests, measures and covers code", 2026-12-18), which also falsifies each new test · judge Codex 0.179.0 · branches Sounding · review EGM stage 5
* **Register reading:** `docs/BUGS.md` at 05fde32, rev 145, read by its words as
  `docs/waves/2026-12-18-judge-fresh-state.md:7-19` read it, plus what that file's four waves wrote: each row one of
  its items took now ends with a `Changed` or `Seen` note and `pendiente de confirmación humana` (PRs #153, #155, #156,
  #157), and four rows were filed after it (BUG-174 to BUG-177). `docs/BACKLOG.md` at 05fde32, rev 081: its 85 rows
  that file did not reach are not read again in this run (the operator's goal of 2026-12-22 names the bugs). Issues:
  #1 open. Dependabot: alert 1 (glib), accepted in `docs/ISSUES.md` as I-18. No repairs of a register in this branch.

## Goal

The bug rows that no wave had reached are either shown by their lines on real data or changed and then shown. The
tests the last two waves left unable to fail can fail. The index stops naming worktree folders that are gone, and a
linked worktree that moved with its repository is named as that. `keep` holds a copy another repository builds from
by path. `worktrees` says which branches it leaves with no pull request and which repository has an archived remote.
The Organizar rows built in November are run on sources staged with git.

Checked by: the proof of each item in the ledgers below, run with `S` on the data its wave names. Whether that is what
was wanted is the operator's answer: pendiente de confirmación humana.

## Rows in this run

| Row | Register | Item | Acceptance parts |
|---|---|---|---|
| BUG-174 | BUGS | 1.1 | a test that fails when the job object does not end a process that lost its parent; a direct test of `moved_line` and of `remote_lines` |
| BUG-176 | BUGS | 1.2 | a copy whose stash reflog cannot be read waits and is not removed, with a test for that branch |
| BUG-177 | BUGS | 1.3 | (a) the checked-out check is read under the locks; (c) what happens to the branch's reflog is tested and stated; (e) without `--archive` a branch that moved is not deleted; (d) the row says why the lock test has no falsifier |
| BUG-123 | BUGS | 1.4 | the failure's message is caught, or five whole runs pass and the row says so |
| BUG-175 | BUGS | 2.1 | (b) a worktree that ends leaves no index row, and a folder that is gone is never a canonical copy |
| BUG-7 | BUGS | 2.2 | a linked worktree whose repository moved with it is named as that, with the command that repairs it |
| BUG-17 | BUGS | 2.3 | a copy another indexed repository reaches by path waits, and the line names the manifest |
| BUG-140 | BUGS | 2.4 | a term that is a file name matches the files of that name first |
| BUG-81 | BUGS | 3.1 | `worktrees --finish` names each branch it leaves with no pull request |
| BUG-92 | BUGS | 3.2 | `worktrees` and `feature --check` say that a repository's remote is archived |
| BUG-2, 3, 4, 8, 14 | BUGS | 4.1 | each built row shows its line on a source staged with git |
| BUG-12, 19 | BUGS | 4.2 | each built row shows its line on a source staged with git |
| BUG-46, 49 | BUGS | 4.3 | a change inside a submodule keeps a pushed worktree; `--finish` prints the aligned form |
| BUG-57, 164, 165, 166, 168 | BUGS | 4.4 | each built row shows its line |

24 rows.

## Not in this run

Open rows at acf445e were 249 (`docs/waves/2026-12-18-judge-fresh-state.md:69-72`). Filed since: 4 (BUG-174 to
BUG-177). 249 + 4 = 253.
In this run 24 · in an undelivered wave of an earlier file 0 · excluded below 140 · not reached 89.
24 + 0 + 140 + 89 = 253.

| Row | Class | Why |
|---|---|---|
| the 96 rows of `docs/waves/2026-12-18-judge-fresh-state.md:74-93` | as that table classes them | unchanged at 05fde32 |
| the 31 rows that file took (its "Rows in this run") | verdict owed | each cites its item and its pull request (#153, #155, #156, #157); the open parts they name are BUG-174 to BUG-177, taken here |
| BUG-149, 154, 155, 156, 157, 161 | decision | their proofs merge a pull request or delete a branch on GitHub (decision 2 of that file) |
| BUG-6 | decision | its proof needs the window (decision 3 of that file) |
| BUG-40 | decision | its proof lists the operator's live claude sessions (decision 1 of that file) |
| BUG-103, BUG-170 | decision | decision 1 below: their proofs clone an organization from GitHub and need GitHub to answer 502 or a fork whose upstream fails |
| BUG-52 | checkoff | the conduct of a session on 2026-11-19; its last sentence points at BUG-39, classed in that file |
| BUG-51 | decision | decision 2 below |
| BUG-63 | decision | decision 3 below |
| BUG-175 (a), (c), (d), (e) | part left open | (a) is speed and waits for a measurement (R7); (c) keeps a copy waiting, which loses nothing; (d) reftable; (e) needs the window. The row stays open for them |
| BUG-81, its second part | part left open | `--deliver` opening a pull request from a pushed branch with no folder writes on GitHub |
| BUG-92, its second part | part left open | moving the unpushed commits to the repository that took over is a push |

Not reached (89): BUG-16, BUG-72, BUG-74, BUG-93, and the 85 rows of `docs/BACKLOG.md`. BUG-16 and BUG-74 ask for a
new command each, BUG-93 for a change of where the destination puts a repository without `origin`; none was judged
unbuildable.

## Decisions taken by default

| # | Decision | Default taken | Whose it is |
|---|---|---|---|
| 1 | Rows whose proof needs GitHub to fail | not in this run: BUG-103 and BUG-170 are built and their tests stand; no proof is staged against GitHub | session's |
| 2 | BUG-51, the shared `github` crate as a submodule | not in this run: the checkout `B:\platform\inovacc-shared\github` holds another session's uncommitted files (the row's note of 2026-12-12), and the change moves what every build of this workspace compiles | operator's |
| 3 | BUG-63, a hook that refuses a branch made by hand | not in this run: the row says «not designed», and a hook installed in every repository under `B:\platform` changes what git does for every session | operator's |
| 4 | Who compiles | Quilate runs every build, test, gate and falsification; the session writes code and runs `S` | operator's rule |
| 5 | Proofs that write | on scratch homes and scratch copies only. Read-only proofs may read the live index and GitHub | session's |
| 6 | 2.3, what "reaches by path" reads | `path = "…"` in a `Cargo.toml`, `replace … => <relative>` in a `go.mod`, `"file:…"` in a `package.json`, at the root of each indexed repository only; workspaces and nested manifests are not walked | session's |
| 7 | 3.1 and 3.2 | the two lines are added to what `worktrees` prints; nothing is refused or removed differently because of them, except `feature --check`, which answers `no` for an archived remote | session's |

## Work Breakdown

`S` is the console program the wave's worktree builds: `task build:cli` by Quilate with `CARGO_TARGET_DIR` set to
`C:\cargo-target\sounding-fix`, copied after each build from `C:\cargo-target\sounding-fix\release\sounding-cli.exe` to
`<scratch>\v<k>\S.exe`, where `<scratch>` is `C:\Users\dyamm\AppData\Local\Temp\claude\s\869848204540\scratchpad`. The
installed `sounding` runs the Before of a proof-only item; it is never the After of a changed one. An expected line is
matched as a substring of the program's line.

A proof that writes runs in a scratch home: `git clone --bare B:\platform\inovacc\sounding <scratch>\v<k>\origin.git`,
`git clone <scratch>\v<k>\origin.git <scratch>\v<k>\home\inovacc\sounding`, and `S --db <scratch>\v<k>\index.sqlite
projects --set-home <scratch>\v<k>\home`. `P` is `S --db <scratch>\v<k>\index.sqlite`.

Where an item's expected line quotes words this file could not read in the code, the Before fixes the exact words and
an amendment records them before the change.

| Wave | Cause | Kind | Items | Depends on |
|---|---|---|---|---|
| 1 | tests of the last two waves that cannot fail or are missing | test | 4 | - |
| 2 | the index and `keep` judge folders by rows and files nobody reads again | fix | 4 | - |
| 3 | the end of a branch does not say what the remote would refuse | feat | 2 | wave 1 (same file, `crates/cli/src/workspace.rs`) |
| 4 | Organizar and command rows built with a test and never run on data | test | 4 | - |

### Wave 1: tests of the last two waves that cannot fail or are missing

* **Kind:** test · **Depends on:** nothing · **Branch:** `test/tests-that-can-fail`
* **Done-signal:** each new test fails when Quilate breaks the line it is named after, and on a scratch copy a stash whose reflog cannot be read keeps its copy.
* **Real data:** a scratch home of `inovacc/sounding`; beside it a copy with one stash, made as wave 3 of `docs/waves/2026-12-18-judge-fresh-state.md` made it.
* **Needs the operator:** nothing.
* **Gate:** - · **Judge:** -

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 1.1 | BUG-174 | the test at `crates/cli/src/workspace.rs:4633` keeps `sh` alive with `wait` (`:4645`), so `taskkill /T` (`:1256`) reaches the whole tree and the job object (`Job`, `:1205-1229`) is never what ends it. No production change expected | (a) `a_process_that_lost_its_parent_is_ended_by_the_job`: a child started inside `Job::holding` runs `sh -c "(sleep 4; touch <file>) & exit 0"`; after the parent has exited, `end_tree` is called; six seconds later `<file>` does not exist. With `Job::end` returning false the file appears. (b) `moved_line_names_the_base` and `remote_lines_say_each_fact_once`, on `moved_line` (`:1438`) and `remote_lines` (`:1586`) with a `RemoteFacts` built by hand | scratch clone with `git config core.sshCommand "sleep 300;"` and an ssh origin: `P worktrees --repo inovacc/sounding` → returns within its deadline with `no respondió`, and `tasklist` shows no `sleep.exe` started by it |
| 1.2 | BUG-176 | `stash_oids` (`crates/organize/src/keep.rs:1079`): `repo.reflog("refs/stash")?` (`:1087`) is the error the call site turns into `Fate::Waits` (`:488-495`); no test reaches it | `a_stash_whose_reflog_cannot_be_read_makes_the_copy_wait` in `crates/organize/tests/keep_flow.rs`: `.git\logs\refs\stash` held open with `share_mode(0)` (as `crates/project/src/worktree.rs:2148` holds a file); the fate is `Waits` with «no se pudieron leer sus stashes». Falsified by making the call site ignore the error | the scratch copy with `.git\logs\refs\stash` replaced by a folder of that name: `P keep <copy> --dest <dest> --delete` → the line is not `[se va]` and the folder is there |
| 1.3 | BUG-177 | `crates/project/src/janitor.rs`: `checked_out` is read at `:519`, before the locks of `delete_locked` (`:566-567`); nothing states what happens to `.git\logs\refs\heads\<name>`; without `--archive` the branch goes by name (`:475-479`, `delete_branch` `:429`). Change: (a) `delete_locked` reads `checked_out` again under the locks; (e) the sweep without `--archive` deletes through the same locked comparison of the tip, with no tag; (c) after a deletion the branch's reflog file is removed when it is still there, as `git branch -D` leaves it | `a_branch_checked_out_after_the_first_look_stays` (calls `delete_locked` with the branch checked out in a linked worktree); `a_branch_that_moved_is_not_deleted_without_archive`; `a_deleted_branch_leaves_no_reflog`. (d): no test; the row gets the sentence that libgit2 itself refuses a locked reference, so no line of Sounding is that test's falsifier | scratch home, a branch `feat/rl` with one commit `main` lacks: `P janitor --repo inovacc/sounding --sweep --branch feat/rl --archive` → `archive/feat/rl`, and `.git\logs\refs\heads\feat\rl` does not exist |
| 1.4 | BUG-123 | the test at `crates/project/src/worktree.rs:2138` expects the second `finish` (`:2180`) to remove the folder at once after `drop(hold)`. No change before the message is known | none before the reproduction | Quilate runs `task test -- -p project` five times whole and keeps each output → the failing run's message, or `5 of 5` with that test passing, written in the row |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 1.1 | - | - | - | not started |
| 1.2 | - | - | - | not started |
| 1.3 | - | - | - | not started |
| 1.4 | - | - | - | not started |

### Wave 2: the index and `keep` judge folders by rows and files nobody reads again

* **Kind:** fix · **Depends on:** nothing · **Branch:** `fix/rows-of-gone-folders`
* **Done-signal:** on the live index `duplicates` names no folder that is gone; on scratch folders a moved worktree is named as that, a copy reached by path waits, and a file name asked for comes first.
* **Real data:** the live index, read only (`S duplicates`, `S ask`); a scratch home for what writes; two scratch repositories `A` and `B` made with git.
* **Needs the operator:** nothing.
* **Gate:** - · **Judge:** -

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 2.1 | BUG-175 (b) | index rows are dropped only for a folder being scanned (`prune_gone_under`, `crates/cli/src/lib.rs:864`); `crates/cli/src/workspace.rs` never calls `Index::remove_repository` (`crates/index/src/lib.rs:1642`), so a worktree removed by `--done`, `--deliver` or `--finish` keeps its row; `canonical_index` (`crates/organize/src/group.rs:306`) never asks whether the folder exists. Change: the three ends remove the row of the folder they removed; `duplicates` leaves out a copy whose folder is gone and ends with «N filas del índice son de carpetas que ya no existen: `sounding scan <carpeta>` las quita» | `a_copy_whose_folder_is_gone_is_never_the_canonical_one` (`crates/organize/tests/duplicates_flow.rs`); `a_finished_worktree_leaves_no_index_row` (`crates/cli/src/workspace.rs`) | live index, read only: `S duplicates` → no line with «cannot resolve B:\platform\worktrees\» (3 with the installed build of 05fde32) and the closing line with its count. Scratch home: `P feature x --repo inovacc/sounding --kind docs`, `P scan <home>`, `P feature x --repo inovacc/sounding --kind docs --done`, then `P duplicates` → no row names `…_sounding_x` |
| 2.2 | BUG-7 | `diagnose` (`crates/git/src/lib.rs:129`) records `BrokenGitfile` when the `gitdir:` target is not a folder (`:165-167`) and looks no further. Change: when the old target ends in `.git\worktrees\<name>` and a folder with that same tail exists under an ancestor of the worktree, at the same relative place the old path had, the reason says «worktree enlazado cuyo repositorio se movió con él: `git -C <repositorio> worktree repair <carpeta>`»; nothing is repaired by Sounding | `a_linked_worktree_whose_repository_moved_with_it_is_named_with_its_repair` (`crates/git/src/lib.rs`), beside `a_gitfile_into_a_missing_gitdir_is_a_broken_gitfile` (`:1283`), which must still pass for a target that is nowhere | scratch: `git init m`, one commit, `git -C m worktree add ../w`, both under `<scratch>\v2\old`; the folder renamed to `<scratch>\v2\new`; `P scan <scratch>\v2\new` and the listing of unreadable repositories → the line for `w` holds `worktree repair` |
| 2.3 | BUG-17 | the reasons a copy stays are phrases classified by `KINDS` (`crates/organize/src/keep.rs:324-325`) and produced from `:470`; nothing reads a manifest. Change: before a copy is let go, the manifests at the root of every other indexed repository under the same parent or grandparent folder are read (decision 6); a path that resolves to the copy's folder makes it wait with «<otro> la usa por ruta (<manifiesto>)», a new kind in `KINDS` | `a_copy_another_repository_builds_from_by_path_waits` (`crates/organize/tests/keep_flow.rs`), with a `Cargo.toml`, a `go.mod` and a `package.json` case; `a_path_that_leaves_the_copy_alone_does_not_hold_it` | scratch: `A\Cargo.toml` with `b = { path = "../B" }`, `B` a repository whose commits `<dest>\x\B` holds; `P scan`, then `P keep <B> --dest <dest>` → `[espera]` and `la usa por ruta`. With that line removed from `A\Cargo.toml` → `[se va]` |
| 2.4 | BUG-140 | `terms` (`crates/cli/src/ask.rs:229`) already keeps a quoted term and a word with `_` or an inner `.` whole; `search_literals` (`crates/git/src/search.rs:132`) matches file contents only and uses the path for the place (`:228-229`). Change: a term with a dot or an underscore is also matched against the path of each file, and the files whose name is the term come first, under «archivos con ese nombre» | `a_term_that_is_a_file_name_lists_the_files_of_that_name_first` (`crates/git/src/search.rs` or `ask.rs`, where the order is made) | live, read only: `S ask "Taskfile.yml"` → the first block is «archivos con ese nombre» and names `inovacc/sounding` with `Taskfile.yml`; `S ask "build_slots.py"` → that block or «ningún archivo con ese nombre», before any content match |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 2.1 | - | - | - | not started |
| 2.2 | - | - | - | not started |
| 2.3 | - | - | - | not started |
| 2.4 | - | - | - | not started |

### Wave 3: the end of a branch does not say what the remote would refuse

* **Kind:** feat · **Depends on:** wave 1 (same file, `crates/cli/src/workspace.rs`) · **Branch:** `feat/ends-name-the-remote`
* **Done-signal:** `worktrees --finish` names each branch it leaves with no pull request, and `worktrees` says that `inovacc/monorepo` has an archived remote.
* **Real data:** GitHub, read only: `inovacc/monorepo` (archived: `gh repo view inovacc/monorepo --json isArchived` → `true`, 2026-12-22) and `inovacc/sounding`; a scratch home whose clone of `inovacc/sounding` has the GitHub address as `origin`, so that what `--finish` removes is a scratch folder.
* **Needs the operator:** nothing.
* **Gate:** - · **Judge:** -

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 3.1 | BUG-81 | `worktrees_of_many` (`crates/cli/src/workspace.rs:2421`) removes a finished worktree through `janitor::finish` (`:2468`) and never asks the forge; `deliver_without_worktree` (`:1832`) refuses a pushed branch with no pull request (`:1861-1865`). Change: after `--finish`, the open pull requests of each repository are asked once (`Forge::open_prs`, `:936`), and each removed worktree whose branch has none is listed under «sin pull request (N): <rama> → `sounding feature <nombre> --repo <org>/<repo> --kind <k>` la reabre»; a repository whose forge does not answer says so in one line | `finish_names_the_branches_it_leaves_without_a_pull_request` with the fake forge the deliver tests use (`:4385`, `:4409`) | scratch home, clone of `https://github.com/inovacc/sounding`, a worktree for a pushed branch that has no open pull request (picked at the Before from `gh pr list` and `git ls-remote`), clean: `P worktrees --repo inovacc/sounding --finish` → `sin pull request (1): <that branch>` |
| 3.2 | BUG-92 | `isArchived` is read only by `janitor --remote` (`crates/cli/src/remote.rs:54`); `worktrees` and `feature --check` never ask. Change: `Forge` gains `archived(org, repo)`; `worktrees` prints «remoto archivado: no admite push» under the repository's heading, and `feature --check` answers `no` with that reason | `worktrees_marks_a_repository_whose_remote_is_archived` and `check_answers_no_for_an_archived_remote`, with the fake forge | live, read only: `S worktrees --repo inovacc/monorepo` → `remoto archivado`; `S feature x --repo inovacc/monorepo --kind docs --check` → `no` and `archivado`; `S worktrees --repo inovacc/sounding` → no such line |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 3.1 | - | - | - | not started |
| 3.2 | - | - | - | not started |

### Wave 4: Organizar and command rows built with a test and never run on data

* **Kind:** test · **Depends on:** nothing · **Branch:** `test/built-rows-on-data`
* **Done-signal:** each built row of this wave shows its line on a source staged with git in a scratch folder, or is reopened with the line it showed instead.
* **Real data:** scratch sources made with git under `<scratch>\v4\src`, a scratch destination `<scratch>\v4\dest`, and a scratch home. An item whose Before shows another line than the expected one is a defect: it gets its change inside this wave, as an amendment.
* **Needs the operator:** nothing.
* **Gate:** - · **Judge:** -

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 4.1 | BUG-2, BUG-3, BUG-4, BUG-8, BUG-14 | none: built. `windows_refuses` and `set_head` (`crates/organize/src/apply.rs:1035`, `:944`), `pack` and `carry_shallow` (`:728`, `:800`) | none: proof only. The tests at `crates/organize/tests/organize_flow.rs:1267`, `:1219`, `:1169`, `:1312`, `:2081` cover them | five sources: a file named `dir/name.yml ` (trailing space) committed through `git update-index --cacheinfo`; a branch file holding 40 hex digits of no object; two branches, the loose object of one tip deleted; HEAD detached on a commit whose object is deleted; `git clone --depth 1 file:///…`. `P scan <src>`, `P plan --dest <dest>`, `P apply` → each project is applied, none ends failed; the conflicts name the refused file name and each broken branch; the detached source has a branch checked out; `<dest>\…\.git\shallow` exists for the shallow one and a second `P plan` asks nothing more for it |
| 4.2 | BUG-12, BUG-19 | none: built. `dirty_count`, `dirty_hash`, `discover` (`crates/git/src/lib.rs:247`); `wip_add` and `distinct_wip_names` (`crates/organize/src/plan.rs:1167`, `:1230`) | none: proof only. Tests at `crates/organize/tests/organize_flow.rs:1888`, `crates/git/src/lib.rs:1508`, `crates/organize/src/plan.rs:1922`, `:1944` | a copy with a submodule added from a local path (`git -c protocol.file.allow=always submodule add`), a tracked file inside it edited: `P plan` asks no `wip` for the parent, twice. Two copies without `origin` of one repository, both with uncommitted work, the destination already holding `copia/<slug>/wip/<x>`: `P plan` then `P apply` → no «cannot lock ref», and the two `wip` names differ |
| 4.3 | BUG-46, BUG-49 | none: built. `submodule_work`, `uncommitted` (`crates/project/src/worktree.rs:636`, `:725`); `worktrees_of_many` (`crates/cli/src/workspace.rs:2421`, heading `:2563`) | none for BUG-46 beyond `:2391`. BUG-49: no test asserts the `--finish` layout: `finish_prints_one_aligned_block_per_repository` is added, on the text `worktrees_of_many` returns | scratch home with a submodule: a pushed worktree with a file edited inside the submodule → `P worktrees --repo inovacc/sounding --finish` keeps it and says why. Two clones, one finished worktree each and one dirty: `P worktrees --all --finish` → one heading per repository, each worktree once, no `(0 worktrees)` heading |
| 4.4 | BUG-57, BUG-164, BUG-165, BUG-166, BUG-168 | none: built. `real_main` (`crates/cli/src/bin/sounding-cli.rs:35`); `land` (`crates/cli/src/workspace.rs:2140`); `remote_names` (`crates/cli/src/remote.rs:168`); `plan_into_home` (`crates/organize/src/plan.rs:298`) | none: proof only, except BUG-57, which has no test: `with_no_window_known_one_line_and_the_help` is added on the function that builds that answer | `S --db <new file>` with no argument and no `window.path` beside it → one line and the help, exit as the Before shows. Scratch home with one clone without `origin` and one whose `origin` is a file: `P land --all --dry-run` → `se salta` twice, each printed before the next repository is read, and they are not counted as failed. `S janitor --repo <folder with a github.com origin of a repository that does not exist> --remote` → `N repositorios no se pudieron leer` and a non-zero exit; a folder with no `origin` → refused before `gh`. `git init` at the scratch home's root, `P scan`, `P move <clone elsewhere> --dest <home>` → the plan is made, not refused |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 4.1 | - | - | - | not started |
| 4.2 | - | - | - | not started |
| 4.3 | - | - | - | not started |
| 4.4 | - | - | - | not started |

## Amendments

| Date | What changed | Why |
|---|---|---|
