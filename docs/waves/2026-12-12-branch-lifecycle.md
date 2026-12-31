<!-- waves head=83a89dc date=2026-12-12 branch=docs/lifecycle-plan -->
# Waves: the life cycle of a branch answers from the remote and the disk

* **Repository:** inovacc/sounding · **Base:** main at ef19700, the commit the registers were read at
* **Status:** sealed 2026-12-12
* **Seats:** gate `task check` by Codex · judge Codex 0.172.0 · Commander not running · branches Sounding · review EGM stage 5
* **Register reading:** `docs/BUGS.md` has no state column; a row is read by its words. Closed (11): it says
  `Closed`, `not a defect`, `Fixed <date>` or `fixed in this change` and names nothing owed here: BUG-56, 61, 69,
  115, 116, 119, 120, 121, 122, 124, 125. Built, proof owed (7): it says fixed and names something owed: BUG-73,
  75, 76, 77, 78, 103, 114. Its own word `Changed <date>` with no `Open` after it is read as built, proof owed
  (33): BUG-2, 3, 4, 6, 8, 12, 14, 24 to 36, 39, 40, 41, 43, 45, 46, 49, 53, 57, 58, 59, 60, 62. Open (89): every
  other row. `docs/BACKLOG.md`: closed (2) when it says `Done <date>` and leaves nothing: B-10, B-11; `Done by hand`
  is the workaround the row wants replaced, so that row is open; open 64. There is no `docs/ROADMAP.md`. Repairs to
  `docs/BUGS.md` in this branch, each the smallest edit: BUG-13 stood on three lines; one line held BUG-102, BUG-103
  and BUG-104, with an older copy of 103 and a second copy of 104 (the later text of each stays); one line held
  REL-6 and BUG-115; four carriage returns stood where `\r` was written (`D:\repos`, `B:\rust`). The line numbers
  below are this branch's.

## Goal

A session that follows Sounding's own commands (`feature`, `--check`, `--done`, `--deliver`, `worktrees --finish`,
`janitor`, `sessions`) ends its branch without typing `git` or `gh`, in a repository whose remote moved since the
last fetch, that lies outside `B:\platform`, or whose pull request is already open. A command that acts judges
against the remote's state, fetched first. A command that only lists writes nothing and says when its answer is
older than the remote. The operator's order of 2026-12-11 sets the scope: «Ahora usa EGM para refinar y hacer un
plan para atacar todos ellos», said of the findings the sessions sent (BUG-127 to BUG-138, B-55 to B-67).
Checked by: the proofs of the 22 items below, each run from its wave's build; then a `Live:` comment in each
merged pull request.

## Rows in this run

| Row | Register | Item | Acceptance parts |
|---|---|---|---|
| BUG-127 (a) | `docs/BUGS.md:149` | 1.1 | `--done` fetches before it judges: a branch merged on the remote is not kept |
| BUG-117 (b) | `docs/BUGS.md:139` | 1.1 | after `--deliver --merge` the count is taken after the merge is fetched |
| BUG-114 | `docs/BUGS.md:122` | 1.1 | counted against the remote's base after a fetch; the line says which base (built; the fetch is what is owed) |
| BUG-47 (b) | `docs/BUGS.md:55` | 1.1 | the remote is read again before `--finish` removes a folder |
| BUG-47 (a) | `docs/BUGS.md:55` | 1.1 | a worktree that is not delivered is not removed by `--finish` |
| BUG-117 (c) | `docs/BUGS.md:139` | 1.2 | `feature <name>` starts from the remote's base, fetched first |
| BUG-84 | `docs/BUGS.md:92` | 1.2 | `--from <branch>` resolves to the remote's branch after a fetch, or says how far the local one is behind; the default base behaves the same |
| BUG-91 (a) | `docs/BUGS.md:99` | 1.2 | `feature` fetches and starts from `origin/<base>`; a local base ahead of its remote is named |
| BUG-64 | `docs/BUGS.md:72` | 1.3 | `--check` sees a branch another session pushed since the last fetch |
| BUG-127 (c) | `docs/BUGS.md:149` | 1.4 | `janitor` is not blind to a local base behind its remote |
| BUG-91 (b) | `docs/BUGS.md:99` | 1.5 | `--done` decides "the base holds" against `origin/<base>`, never the local base alone |
| BUG-135 | `docs/BUGS.md:156` | 2.1 | `--repo <org>/<repo>` reaches a repository that is not under the home |
| BUG-90 | `docs/BUGS.md:98` | 2.1 | a repository outside `B:\platform` gets a branch and a worktree through `--repo`, by a configured second root |
| BUG-134 | `docs/BUGS.md:155` | 2.2 | the worktree of a repository outside the home goes beside that repository's own home |
| BUG-128 | `docs/BUGS.md:150` | 2.3 | the command `--check` suggests can be pasted into either shell |
| BUG-136 (b) | `docs/BUGS.md:157` | 2.3 | `--check` prints the documented form `<org>/<repo>` |
| BUG-133 | `docs/BUGS.md:154` | 2.4 | a branch cut with `--done` reopens with the short form as it does with the path |
| BUG-88 | `docs/BUGS.md:96` | 2.5 | `feature <name>` for a branch that exists with no worktree checks it out into its folder |
| BUG-130 | `docs/BUGS.md:151` | 3.1 | an ignored folder is rebuildable when the nearest `package.json` above it has a `build` script that names it as output; a test on a nested package |
| BUG-80 | `docs/BUGS.md:88` | 3.2 | a tracked, clean `.scripts/` does not keep the worktree: the analytics step is skipped for it |
| BUG-82 (b) | `docs/BUGS.md:90` | 3.3 | `companion-dist/` and `watchers-dist/` under `lumi/example/browser-host/src-tauri/` do not keep the worktree |
| BUG-82 (a) | `docs/BUGS.md:90` | 3.4 | casement's `dist/`, `src-tauri/gen/` and `src-tauri/watchers-dist/` do not keep the worktree |
| BUG-48 (a) | `docs/BUGS.md:56` | 3.4 | `ui/dist/`, `*.tsbuildinfo` and `crates/app/gen/` do not keep the worktree |
| BUG-77 | `docs/BUGS.md:85` | 3.4 | `node_modules/` beside a `package.json` and `src-tauri/gen/` do not keep a real finished worktree (built; the run on a real worktree is what is owed) |
| BUG-75 | `docs/BUGS.md:83` | 3.5 | `.wrangler/` and the `build/` beside a wrangler config do not keep a real Worker worktree (built; the run on a real folder is what is owed) |
| BUG-131 | `docs/BUGS.md:152` | 4.1 | `--deliver --merge` with an open pull request for the branch reuses it and merges it |
| BUG-86 | `docs/BUGS.md:94` | 4.1 | an open pull request for the branch counts as delivered, and `--done` follows |
| BUG-117 (a) | `docs/BUGS.md:139` | 4.1 | `--deliver --merge` right after `gh pr create` does not fail |
| BUG-127 (b) | `docs/BUGS.md:149` | 4.2 | a second `--done`, typed as the row typed it (no `--kind`), after the folder is gone, ends the branch |
| BUG-137 | `docs/BUGS.md:158` | 5.1 | `sessions open` and `sessions list` give one session the same name |
| BUG-59 | `docs/BUGS.md:67` | 5.2 | a session claude registered under another name is listed as open, with the name claude uses (built; not run since) |
| BUG-132 (a) | `docs/BUGS.md:153` | 6.1 | the count of worktrees removed is the number the call removed |
| BUG-132 (b) | `docs/BUGS.md:153` | 6.2 | the tables printed after a sweep do not list what that sweep deleted |
| BUG-138 | `docs/BUGS.md:159` | 6.3 | a checked-out branch is listed as in use, with whether the base or its remote holds it; nothing the base holds is called «ni integradas» |

## Not in this run

Open rows at ef19700: `docs/BUGS.md` 129 + `docs/BACKLOG.md` 64 + issues 1 = 194.
Filed in this branch: 3 (BUG-138, B-68, B-69). 194 + 3 = 197.
In this run 26 · in an undelivered wave of an earlier file 0 · excluded below 6 · not reached 165.
26 + 0 + 6 + 165 = 197.

| Row | Class | Why |
|---|---|---|
| #1 | no acceptance | the issue holds three links and states nothing to build; none could be derived |
| BUG-50 | decision owed | nothing to build until the operator gives the number of open worktrees a repository may have (`docs/BUGS.md:58`) |
| BUG-66 | decision owed | the same number, and his word on two worktrees in `B:\platform-worktrees` (`docs/BUGS.md:74`) |
| BUG-36 | checkoff | built on 2026-11-19 and seen today on real data: `sounding feature x --repo inovacc/sounding --kind docs --check` printed `sí  docs/x  en B:\platform\worktrees\inovacc_sounding_x  desde main`, the folder the row asks (`docs/BUGS.md:44`). Item 2.2 changes the same lines for repositories outside the home only |
| BUG-109 | deferred | a branch merged by squash: "merged" decided by content, not by ancestry (`docs/BUGS.md:117`). Same function as item 1.5, another cause; it needs a design of its own |
| BUG-118 | deferred | a remote whose history was rewritten: the same decision by content (`docs/BUGS.md:140`) |
| BUG-136 (a) | part left open | whose a worktree is, written on its record, is a capability nobody claimed exists: a `feat`, for a later run. Its row is counted in this run |
| BUG-82 (c) | part left open | `donors/` and `tmp/`: nothing to build until the operator says whether they may go. Its row is counted in this run |
| BUG-48 (b) | part left open | `tmp/` and `donors/`: the same word. An ignored `.scripts/` is already moved to the main repository and not deleted (`crates/project/src/worktree.rs:684-715`). Its row is counted in this run |

Not reached (165): every other open row. They fill no wave of this run. `git show ef19700:docs/BUGS.md` and
`git show ef19700:docs/BACKLOG.md` hold them.

## Decisions taken by default

| # | Decision | Default taken | Whose it is |
|---|---|---|---|
| 1 | Which rows this file takes | The bug rows of the operator's order (BUG-127 to BUG-138) and every older open row of the same six causes, in the skill's order: the cause with more rows first. Six waves, where the command was asked for five, because those rows sit in six causes. The work that is a `feat` waits for the next run: B-55 to B-67, BUG-81 (`--deliver` with no folder), BUG-136 (a). A cause of seven rows outside the order is not taken: a removal cut in the middle because a process holds the folder (BUG-67, 70, 83, 85, 89 open; BUG-73, 78 built) | The operator |
| 2 | Where the worktree of a repository outside the home goes (BUG-134) | Under the destination (`sounding setting destination` answers `D:\repos`): Sounding's work area beside it, `D:\sounding\repos\worktrees\<org>_<repo>_<name>`, because the destination holds only `<org>\<repo>` (operator, 2026-11-15; `AGENTS.md:106-109`, `crates/organize/src/intake.rs:10-15`). Anywhere else: `worktrees` beside the repository's folder, as the code does today (`crates/cli/src/workspace.rs:91-94`) | The operator |
| 3 | Who fetches (wave 1) | A command that acts (`feature`, `--done`, `--deliver`, `worktrees --finish`, `janitor --sweep`, `--sync-main`) fetches `origin` first, at its entry in the console program; the window does not. A command that only lists (`--check`, `worktrees`, `janitor`) asks `git ls-remote` and says when the local copy is behind; it writes nothing. `AGENTS.md:83` forbids a fetch into a repository, and its exception (`AGENTS.md:95-99`) names `feature` and `janitor --sweep` only: item 1.1 carries the change to that exception. Until the operator says otherwise, wave 1 is delivered with it | The operator: the rule is his |
| 4 | "Merged" is decided against the remote's base (items 1.4, 1.5) | Where `origin/<base>` exists, the janitor and `--done` count a branch as merged only when `origin/<base>` holds it. This reverses "merged still counts the local base too" of BUG-115 (`docs/BUGS.md:137`): a branch held only by a local base that is ahead of its remote is kept, and `janitor --sweep` no longer deletes it | The operator |
| 5 | How item 4.1 is proven | The defect needs a pull request the search does not list yet. Each run first asserts that: `gh search prs --repo inovacc/sounding --head <branch> --state open --json number` answers `[]`; a run where it answers the number is void and proves nothing. `Before` is taken on the wave's own pull request at its first push. After the change the same commands run on the next pull request this session opens for a real change. With no valid run before the wave ends, the item stays `built` | The operator |
| 6 | The file's branch and date | Written in `docs/lifecycle-plan`, the one worktree this session already held in the repository, and not in `docs/waves-<date>`. The date in the name is 2026-12-12, the UTC date when the rows were collected | The session |

## Work Breakdown

Every proof that writes starts from a scratch home made afresh for that run, the `Before` run and the run after
the change alike: `S` is a new folder under the session's scratch directory, made with `git clone --bare
https://github.com/<org>/<repo> S\origin\<repo>.git`, `git clone S\origin\<repo>.git S\home\<org>\<repo>`, `git
clone S\origin\<repo>.git S\other` and `task run:cli -- --db S\index.sqlite projects --set-home S\home`. `P`
stands for `task run:cli -- --db S\index.sqlite`. "The remote moves" is a commit or a merge pushed to
`S\origin\<repo>.git` from `S\other` with `git`, with no fetch in `S\home\<org>\<repo>`. Nothing is written
outside this machine unless a wave says so.

### Wave 1: Sounding judges with the refs the last fetch left, and with the local base

* **Kind:** fix · **Depends on:** none · **Branch:** `fix/fetch-before-judging`
* **Done-signal:** in a repository whose remote moved since the last fetch, the commands that act judge against the remote's base and the listings say when they are behind; checked by the six proofs on scratch homes of `inovacc/sounding`.
* **Real data:** scratch homes of `inovacc/sounding`, one per run. No item reads live data.
* **Needs the operator:** nothing; decisions 3 and 4 stand until he says otherwise
* **Gate:** - · **Judge:** -

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 1.0 | BUG-161, BUG-158 | `crates/project/src/worktree.rs:555-562` `dirty_count` counts with `git2::Repository::statuses`; a worktree Sounding just made (git2 `WorktreeAddOptions`, then `git submodule update`) has an index whose stat data git2 does not trust, and with `core.autocrlf=true` it reports every such file as modified, while `git status` refreshes the index and reports none. `dirty_count` counts with git itself, `git -C <dir> status --porcelain=v1 --untracked-files=all --ignore-submodules=all` (one line per path), and `update_base` (`crates/cli/src/workspace.rs:662-667`) uses the same reading instead of its own `statuses`. `submodule_work` keeps its walk, each submodule counted the same way | a fresh worktree of a repository with `core.autocrlf=true` and text files counts 0; an untracked file counts 1; a modified tracked file counts 1 | the steps of proof 1.1 (1) up to the `--done` → not `… tiene <n> archivos sin commit: el worktree se queda` for a tree whose `git status --short` is empty |
| 1.1 | BUG-127 (a), BUG-117 (b), BUG-114, BUG-47 (a), BUG-47 (b) | One helper beside `git_in` (`crates/cli/src/workspace.rs:329`), which already runs `ls-remote` (`:452`) and `pull` (`:505`) for `--deliver`: `git fetch origin`. It is called at the entry of each command that acts: `--done` (`:85-86`), the pull that `--deliver --merge` skips (`:512-521`), `worktrees --finish` (`:670`; `crates/cli/src/lib.rs:2044`), `janitor --sweep` with or without `--worktrees` (`:985`, `:1014`) and `--sync-main` (`:955`). The project crate and the window (`crates/app/src/main.rs:753`) are not changed. A fetch that fails is said and the command goes on with what it has. `AGENTS.md:95-99` names these commands in the third exception. Moving git processes to the shared crate is B-19 (`docs/BACKLOG.md:25`) and is not done here | the merge reaches `origin` after the last fetch: `--done` deletes the branch; `--finish` after the same move removes the merged worktree and leaves a pushed, unmerged one | (1) `P feature fetch-a --repo inovacc/sounding --kind docs`; one commit in the worktree, pushed; the remote moves (that branch merged into `main`); `P feature fetch-a --repo inovacc/sounding --done` → `… carpeta quitada, rama docs/fetch-a borrada`. (2) `P feature fetch-e --repo inovacc/sounding --kind docs`, one commit pushed; `P worktrees --repo inovacc/sounding --finish`, then `P worktrees --repo inovacc/sounding` → `… docs/fetch-e … abierto …` |
| 1.2 | BUG-117 (c), BUG-84, BUG-91 (a) | `workspace.rs:124-128`: `feature` fetches `origin`, with the helper of item 1.1, before `worktree::start_kind` (`crates/project/src/worktree.rs:403`). `:453-460` starts a `--from <branch>` at `origin/<branch>` when the remote has it (today `--from` is taken as the local branch stands); a `--from` that already names a ref, such as `origin/<branch>` or a commit, is taken as given. One line says how far the local base is behind or ahead of its remote | a base that moved on `origin` after the last fetch: the new branch starts at the remote's tip, with and without `--from`; `--from origin/<branch>` is unchanged; a local base ahead of its remote is named and is not the start | the remote moves (one commit on `main`); `P feature fetch-b --repo inovacc/sounding --kind docs --from main`, then `git -C S\home\worktrees\inovacc_sounding_fetch-b rev-parse HEAD` and `git -C S\origin\sounding.git rev-parse main` → the same commit id twice |
| 1.3 | BUG-64 | `workspace.rs:97-99`: `--check` asks `git ls-remote --heads origin <kind>/<name>`, a read that writes nothing, and `worktree::consult` (`worktree.rs:351-397`; `reopen_tip`, `:296`) takes a branch the remote holds as one that exists. The call that creates has fetched (item 1.2) | a branch pushed to `origin` by another clone and never fetched: `--check` says it exists and would be reopened, and makes nothing | `git -C S\other push origin HEAD:refs/heads/docs/fetch-c`; `P feature fetch-c --repo inovacc/sounding --kind docs --check` → `sí  docs/fetch-c  existe: se reabre en …` |
| 1.4 | BUG-127 (c) | The janitor reads the tip of the local base (`crates/project/src/janitor.rs:241-244`, `:280-286`; again in `sweep`, `:482-486`), which no fetch moves. Both read `worktree::base_ref` (`worktree.rs:98`) instead: `origin/<base>` where it exists (decision 4). The listing (`workspace.rs:965`) compares the local `origin/<base>` with `git ls-remote origin refs/heads/<base>` and prints `aviso: origin/<base> de esta copia no es la punta del remoto` when they differ | a local base behind `origin/<base>`: a branch the remote's base holds is listed as held by the base and a sweep deletes it; a branch only the local base holds is not deleted | `P feature fetch-d --repo inovacc/sounding --kind docs`, one commit pushed, `P feature fetch-d --repo inovacc/sounding --done` (the branch stays); the remote moves (that branch merged into `main`); `P janitor --repo inovacc/sounding` → `aviso: origin/main de esta copia no es la punta del remoto`; then `P janitor --repo inovacc/sounding --sweep` → `… 1 ramas borradas (1 ya en la base, …` |
| 1.5 | BUG-91 (b) | `worktree.rs:798-816` `against_base`: `merged` also holds when the local base holds the branch (`local_holds`, `:799-803`, `:814`). Where `origin/<base>` exists that term goes (decision 4). `against_base` feeds `list` (`:825`), so `worktrees`, `--finish`, the new-worktree rule and the window read the same answer | the local base is ahead of its remote and holds the branch, the remote's base does not: `--done` keeps the branch; with no `origin/<base>` the local base decides as today | `P feature fetch-f --repo inovacc/sounding --kind docs`, one commit pushed; `git -C S\home\inovacc\sounding merge docs/fetch-f` (the local `main` only); `P feature fetch-f --repo inovacc/sounding --done` → `… rama se queda` and «tiene 1 commits que origin/main no tiene» |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 1.0 | `inovacc_sounding_fetch-a: carpeta se queda, rama se queda` / `… tiene 298 archivos sin commit: el worktree se queda`, while `git status --short` in that worktree printed nothing; after one `git status`, `worktrees` said `limpio` (b11a, 2026-12-16) | `worktree.rs` `a_fresh_worktree_under_autocrlf_counts_no_uncommitted_files`: **no**, it passed before the change too; it does not reproduce the defect | Intermittent, not fixed by the change: the same steps with the git-CLI count gave `… tiene 324 archivos sin commit` once (a11) and `carpeta quitada` four times (a16-a19); the pre-change binary gave `carpeta quitada` three times (a20-a22). Cause not found | open: change kept (1809d68), defect not reproduced on demand |
| 1.1 | `inovacc_sounding_fetch-a: carpeta quitada, rama se queda` / `la rama docs/fetch-a tiene 1 commits que origin/main no tiene: se queda` (a16-a22, 2026-12-16, seven runs, both binaries) | `crates/cli/src/workspace.rs` `done_fetches_origin_before_judging_a_branch_merged_elsewhere`: yes, exit 101 before the change («la rama feat/login se queda: se juzgó contra un origin/main sin traer») | (1) `inovacc_sounding_fetch-a: carpeta quitada, rama docs/fetch-a borrada` (a30, a31). (2) `inovacc_sounding_fetch-e  docs/fetch-e  abierto  limpio  1 commits por delante` after `--finish` (a32). Only the `--done` path has a test; `--deliver`, `--finish` and `janitor` have the fetch without one | built; pendiente de confirmación humana |
| 1.2 | pre-change binary: worktree HEAD `ba13f7b…`, remote `main` `7a04722…`: two ids (b12old, 2026-12-16) | `crates/cli/src/workspace.rs` `feature_fetches_origin_before_starting_from_the_base`: yes («feat/sin-from no empezó en la punta de origin/main», `:1780`); `worktree.rs` `a_feature_starts_from_the_remote_base_not_from_a_local_base_ahead_of_it` rewritten for the new rule | `base: main local 1 commits detrás de origin/main`; worktree HEAD `7cb9c44…`, remote `main` `7cb9c44…`: the same id twice (b12new). The lag line has no test | built; pendiente de confirmación humana |
| 1.3 | `sí  docs/fetch-c  en …\worktrees\inovacc_sounding_fetch-c  desde main` (pre-change binary, b13old, 2026-12-16) | `crates/cli/src/workspace.rs` `check_sees_a_branch_pushed_by_another_clone_without_fetching`: yes («la rama docs/fetch-c está en origin y --check no la vio», `:1810`) | `sí  docs/fetch-c  existe: se reabre en …\worktrees\inovacc_sounding_fetch-c`; no folder made, no local or `origin/` ref made (b13new) | built; pendiente de confirmación humana |
| 1.4 | `respaldadas en su remoto, se recrean desde él (1): docs/fetch-d … 1 commits por delante`, no `aviso`, and the sweep deletes nothing (b14old, and b14new with item 1.1 in) | `crates/project/src/janitor.rs` `a_branch_held_by_origin_main_but_not_by_a_stale_local_main_is_held_by_the_base_and_swept`: yes (`:1620`, `merged: []`); `a_branch_held_only_by_a_local_main_ahead_of_origin_main_is_kept` and the cli test `janitor_judges_against_origin_main_and_warns_when_the_copy_is_behind_the_remote` not seen failing | `aviso: origin/main de esta copia no es la punta del remoto`; then `--sweep` → `… 1 ramas borradas (1 ya en la base, 0 respaldadas, 0 sin rama remota, 0 viejas, 0 nombradas) (docs/fetch-d)` (b14n2) | built; pendiente de confirmación humana |
| 1.5 | `inovacc_sounding_fetch-f: carpeta quitada, rama docs/fetch-f borrada` with a branch only the local `main` held (b15old, and b15new before this change) | `crates/project/src/worktree.rs` `done_keeps_a_branch_merged_only_into_the_local_base_when_origin_base_exists`: yes (`:1969`, the branch was deleted); `done_deletes_a_branch_merged_into_the_local_base_when_there_is_no_origin` passed before and after | `inovacc_sounding_fetch-f: carpeta quitada, rama se queda` / `la rama docs/fetch-f tiene 1 commits que origin/main no tiene: se queda` (b15n2) | built; pendiente de confirmación humana |
| 1.6 | `inovacc/unravel` #10 and #12 (2026-12-16): merged by `--deliver --merge` with a worktree, the remote branch left | `crates/cli/src/workspace.rs` `deliver_with_merge_deletes_the_remote_branch_and_without_merge_keeps_it`: yes (`:2120`, the output had no «borrada en origin»; a local bare remote and `FakeForge`) | owed: the delivery of this wave's own pull request (#120) with `--deliver --merge`, then `git ls-remote --heads origin fix/fetch-before-judging` | built; pendiente de confirmación humana |

**Amendments to wave 1**

| Date | What changed | Why |
|---|---|---|
| 2026-12-16 | Item 1.0 added (BUG-161, BUG-158) | A live defect that blocks every proof of the wave: the `Before` of proof 1.1 (1) stopped at «298 archivos sin commit» on a worktree git calls clean, so no `--done` of the wave can end a branch. The same defect made `--deliver --merge` skip a clean base checkout in `inovacc-core/warden` (BUG-161) |
| 2026-12-16 | Item 1.6 added (BUG-157) | A live defect on the product path, seen three times on 2026-12-16 (`inovacc/unravel` #10, #12): with a worktree, `--deliver --merge` deletes the local branch and leaves the remote one. Change: `deliver` (`crates/cli/src/workspace.rs:582-598`) deletes the remote branch after the merge as `deliver_without_worktree` (`:651-656`) does. Proof: a feature in a scratch home, pushed, its pull request merged by `--deliver --merge` → `git ls-remote --heads origin <branch>` prints nothing. It needs a real pull request on GitHub, so it runs on a real branch of `inovacc/sounding` that is wanted anyway, or stays `built` |

**Gate:** Codex 0.172.0: `task check exit 0 at e69735a1b8ec1e0eddefd0153ac122861fe24398` (2026-12-16, inside a quilate compile turn).

**Judge:** Codex, same run, no CRITICAL. UNEVIDENCED: 1.0 has no test for an untracked or modified file counting 1; 1.1 has no test on the `--deliver`, `--finish` and `janitor` fetches; 1.2 has no test on the lag line. UNFALSIFIABLE: the rewritten `worktree.rs` test of 1.2, and the no-origin test of 1.5, which passed before and after. OVERCLAIM, cited at the 1.6 row: its proof is owed. Each stays a line in pull request #120; the items stay `built`, pendiente de confirmación humana.

### Wave 2: `--repo` knows one home, and `--check` prints a form one shell breaks

* **Kind:** fix · **Depends on:** wave 1 (`crates/cli/src/workspace.rs`) · **Branch:** `fix/repo-outside-home`
* **Done-signal:** `--repo dyammarcano/autonomous-quality-guardian-mcp` reaches the repository at `D:\repos`, its worktree is offered in Sounding's work area beside `D:\repos`, and the command `--check` prints is the one the documents give; checked by the five proofs.
* **Real data:** items 2.1, 2.2 and 2.3 only read: they run on the live repositories and the live index with `task run:cli -- <arguments>`. `sounding setting destination` answered `destination = D:\repos` on 2026-12-12, and `D:\repos\dyammarcano\autonomous-quality-guardian-mcp` is a repository with one open worktree. Items 2.4 and 2.5 write: scratch homes of `inovacc/sounding`.
* **Needs the operator:** nothing; decision 2 stands until he says otherwise
* **Gate:** `task check` exit 0 at 24c2caf, run by the session (self-verified, same-model) · **Judge:** Codex (read-only, high effort) on the diff and the ledger: CLEAN

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 2.1 | BUG-135, BUG-90 | `workspace.rs:15-51` `resolve_repo`: when `<home>\<org>\<repo>` is not a folder (`:26-31`), the same join is tried over the roots the code already ranks, the workspace and then the destination (`organize::preferred_folders`, `crates/organize/src/lib.rs:75-83`, made public). Only then the index is asked for the repository whose `origin` is `<org>/<repo>` (`crates/cli/src/repocmd.rs:41` `local_roots`, `:54` `key_of`), and it answers only when one folder matches: several are listed and none is chosen. None keeps today's error | the short form of a repository under the destination resolves; one found only by its `origin` resolves; two copies are listed; a name in no place keeps the error | `task run:cli -- worktrees --repo dyammarcano/autonomous-quality-guardian-mcp` → first line `D:/repos/dyammarcano/autonomous-quality-guardian-mcp/  (base main)`. today: `error: no existe B:\platform\dyammarcano\autonomous-quality-guardian-mcp` |
| 2.2 | BUG-134 | `workspace.rs:89-95`: the worktrees root is `<home>\worktrees` (`worktree.rs:15`) only for a repository under the home. For one under the destination it is `organize::work_area(dest).join("worktrees")` (`crates/organize/src/intake.rs:36-39`); for any other, `worktrees` beside the repository's folder, as `:91-94` does today (decision 2) | a repository under the destination gets its folder in the work area; one under the home is unchanged; one in neither keeps today's place | `task run:cli -- feature x --repo D:\repos\dyammarcano\autonomous-quality-guardian-mcp --kind docs --check` → `sí  docs/x  en D:\sounding\repos\worktrees\dyammarcano_autonomous-quality-guardian-mcp_x  desde main`. today: `sí  docs/x  en B:\platform\worktrees\dyammarcano_autonomous-quality-guardian-mcp_x  desde main` |
| 2.3 | BUG-128, BUG-136 (b) | `workspace.rs:104-116`: the command `--check` prints names the repository as `<org>/<repo>` when that form resolves to it, else its path with forward slashes inside double quotes. Today it prints `path.display()` | both forms; the printed `--repo` value resolves back to the same folder | `task run:cli -- feature x --repo inovacc/sounding --kind docs --check` → last line `    créala con: sounding feature x --repo inovacc/sounding --kind docs`. today: `    créala con: sounding feature x --repo B:\platform\inovacc\sounding --kind docs` |
| 2.4 | BUG-133 | reproduce, then fix. The cause is not known: the failed call's output was not sent. `resolve_repo` first takes `--repo` as a path from the current folder (`:19-22`) and only then as `<home>\<org>\<repo>` (`:26-29`); `worktree::consult` (`worktree.rs:351-397`) then decides the reopen. If the `Before` run already prints the expected line, the row is not closed on it: the item is amended to wait for the failed call's output from the session that reported it | the reproduction, as a test | `P feature reopen-a --repo inovacc/sounding --kind feat`, one commit pushed, `P feature reopen-a --repo inovacc/sounding --done`, then `P feature reopen-a --repo inovacc/sounding --kind feat` → `feature  feat/reopen-a  reabierta en …` |
| 2.5 | BUG-88 | proof only: `consult` answers `reopen` for a branch that exists here or on the remote and has no worktree (`worktree.rs:372-373`, since BUG-119) | - | the steps of 2.4 with the name `reopen-b` and `--repo S\home\inovacc\sounding` in the last call → `feature  feat/reopen-b  reabierta en …` |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 2.1 | `error: no existe B:\platform\dyammarcano\autonomous-quality-guardian-mcp` | `workspace.rs` `an_org_repo_resolves_under_the_destination_then_by_its_origin`, yes | `D:/repos/dyammarcano/autonomous-quality-guardian-mcp/  (base main)` | proven |
| 2.2 | `sí  docs/x  en B:\platform\worktrees\dyammarcano_autonomous-quality-guardian-mcp_x  desde main` | `workspace.rs` `a_repository_under_the_destination_gets_its_worktrees_in_the_work_area`, yes | `sí  docs/x  en D:\sounding\repos\worktrees\dyammarcano_autonomous-quality-guardian-mcp_x  desde main` | proven |
| 2.3 | `    créala con: sounding feature x --repo B:\platform\inovacc\sounding --kind docs --estimate <duración>` | `workspace.rs` `the_command_check_prints_names_the_repository_in_a_form_that_resolves_back`, yes | `    créala con: sounding feature x --repo inovacc/sounding --kind docs --estimate <duración>`; with `--estimate 1d`: `… --estimate 1d` and no «estimación: obligatoria» line | proven |
| 2.4 | not run with the base build | - | `feature  feat/reopen-a  reabierta en …\worktrees\inovacc_sounding_reopen-a  (la rama existía; sigue desde su último commit)` (scratch home, bare local origin) | waiting: the failed call's output from the session that reported BUG-133 (the item's own rule: the expected line alone does not close the row) |
| 2.5 | - | - | `feature  feat/reopen-b  reabierta en …\worktrees\inovacc_sounding_reopen-b  (la rama existía; sigue desde su último commit)` (last call with the scratch home's path) | proven |

**Amendments to wave 2**

| Date | What changed | Why |
|---|---|---|
| 2026-12-17 | Proof 2.3 expects `--estimate <duración>` at the end of the printed command, and the given value when `--estimate` was passed; «estimación: obligatoria» only without it | The estimate became obligatory after the wave was sealed; with `--estimate 1d --check` the line still said `<duración>` and «obligatoria» (seen in the Before run) |
| 2026-12-17 | `locate` replaces the hint of PR #132 (BUG-162): an `<org>/<repo>` found only in the index is now used, not only named | Item 2.1 asks for that; the worktree of such a repository goes beside it or to the work area (2.2), never into `B:\platform` |

### Wave 3: a finished worktree is kept for output a build makes again

* **Kind:** fix · **Depends on:** wave 1 (`crates/project/src/worktree.rs`) · **Branch:** `fix/rebuildable-outputs`
* **Done-signal:** `--done` removes a clean, pushed worktree that holds only what its own packages' builds write, in the repositories the rows name; checked by the six proofs.
* **Real data:** one scratch home per repository and per run, from the GitHub remote of `inovacc-shared/specs`, `inovacc-core/billing`, `inovacc/casement`, `inovacc/sounding` and `inovacc-core/connect`. The outputs are made by each package's own build, typed directly. For specs, on the branch `feat/harness-learning` (its pull request 58 holds the nested packages; `main` does not): `npm ci` and `npm run build` in `lumi/core/web/page`, `lumi/core/web/panel` and `lumi/core/web/tokens` (each has a `package-lock.json`), and `pnpm install --frozen-lockfile`, `pnpm build` and `pnpm build:watchers` in `lumi/example/browser-host` (it has a `pnpm-lock.yaml`). For casement: `pnpm install --frozen-lockfile`, `pnpm build` and `pnpm build:watchers`, and `src-tauri/gen` copied from `B:\platform\inovacc\casement\src-tauri\gen`, where `tauri-build` wrote it. For sounding: `npm ci --prefix ui` and `npm run build --prefix ui` (`tsc -b && vite build`), and `crates/app/gen` copied from `B:\platform\inovacc\sounding\crates\app\gen`. For connect: `npx wrangler dev` in `workers/core`, started and stopped once it answers; it runs the build command of `workers/core/wrangler.jsonc` (`worker-build --release`, a compile: the memory verdict and a build slot come first) and writes `workers/core/build/` and `workers/core/.wrangler/`. `inovacc-core/billing` tracks `.scripts/00-A_gates_ledger.ps1` and `.scripts/01-A_gates_ledger_rerun.ps1` on `main` and does not ignore the folder.
* **Needs the operator:** nothing for the items; his word on `tmp/` and `donors/` is the part left open
* **Gate:** `task check` exit 0 at 618d263, run by the session (self-verified, same-model) · **Judge:** Codex (read-only, high effort), four passes: three MAJORs on `build_script_out_dir` fixed (`-o` of any tool, esbuild `-o`/`--outfile`, a sass option value taken as input); the fourth, a folder-level judgement of a file output, is the design of item 3.1 and is BUG-171

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 3.1 | BUG-130 | `worktree.rs:567-588` `rebuildable`: beside the shapes it knows, an ignored folder is rebuildable when the nearest `package.json` above it has a `build` script that names the folder where the tool writes: the value of `--outdir` or `-o`, or the folder of the last path of a `sass <input> <output>` pair. A folder the script names only as an input is work and keeps the worktree | a nested package with `esbuild … --outdir=dist` and one with `sass … dist/x.css`; a `dist/` no `build` script names stays work; a folder named only as an input (`esbuild vendor/x.js --outdir=dist`: `vendor/`) stays work | `P feature dist-a --repo inovacc-shared/specs --kind docs --from origin/feat/harness-learning`; the three builds of `lumi/core/web`; `P feature dist-a --repo inovacc-shared/specs --done` → `… carpeta quitada, …` |
| 3.2 | BUG-80 | `worktree.rs:697-708`: a `.scripts` folder that git does not ignore is not analytics, so the step is skipped for it. What is uncommitted inside it is already counted with the other uncommitted files | a tracked, clean `.scripts/`: `--done` removes the worktree; an untracked file inside it keeps it | `P feature scripts-a --repo inovacc-core/billing --kind docs`, then `P feature scripts-a --repo inovacc-core/billing --done` → `… carpeta quitada, rama docs/scripts-a borrada` |
| 3.3 | BUG-82 (b) | reproduce, then fix. `watchers-dist` is named on the `outDir` line of `vite.watchers.config.ts` there, which `vite_out_dir` (`worktree.rs:612-626`) reads; nothing read so far names `companion-dist`. If the `Before` run already removes the folder, the item becomes its proof, by amendment | the reproduction, as a test | `P feature dist-b --repo inovacc-shared/specs --kind docs --from origin/feat/harness-learning`; the builds of `lumi/example/browser-host`; `P feature dist-b --repo inovacc-shared/specs --done` → `… carpeta quitada, …` |
| 3.4 | BUG-82 (a), BUG-48 (a), BUG-77 | proof only: `rebuildable` (`worktree.rs:567-588`) and `known_ignored_output` (`:645-652`) name `node_modules` beside a `package.json`, `src-tauri/gen`, `dist` beside a Vite config, a Vite `outDir`, and Sounding's own `ui/dist`, `ui/tsconfig.tsbuildinfo` and `crates/app/gen` (`:643`). A `*.tsbuildinfo` outside `ui/` is not named: if a proof keeps the worktree for one, the item becomes a fix, by amendment | - | (1) `P feature dist-c --repo inovacc/casement --kind docs`; casement's builds and the copy of `src-tauri/gen`; `P feature dist-c --repo inovacc/casement --done` → `… carpeta quitada, rama docs/dist-c borrada`. (2) `P feature dist-e --repo inovacc/sounding --kind docs`; the build of `ui` and the copy of `crates/app/gen`; `P feature dist-e --repo inovacc/sounding --done` → `… carpeta quitada, rama docs/dist-e borrada` |
| 3.5 | BUG-75 | proof only: `rebuildable` (`worktree.rs:567-588`) names `.wrangler` anywhere and `build` beside a `wrangler.jsonc`, `wrangler.json` or `wrangler.toml`. If `wrangler dev` does not start in the copy, the item is amended: `worker-build --release` alone makes `build/`, and `.wrangler/` stays without a proof | - | `P feature dist-d --repo inovacc-core/connect --kind docs`; the run of `wrangler dev` in `workers/core`; `P feature dist-d --repo inovacc-core/connect --done` → `… carpeta quitada, rama docs/dist-d borrada` |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 3.1 | installed build: `carpeta se queda, rama se queda` … `tiene archivos que git ignora y ningún build rehace (lumi/core/web/page/dist/, lumi/core/web/panel/dist/, lumi/core/web/tokens/dist/)` | `worktree.rs` `a_folder_the_packages_build_script_writes_is_rebuildable`, yes | wave build: `inovacc-shared_specs_dist-a: carpeta quitada, rama se queda` (the branch holds feat/harness-learning's 369 commits) | proven |
| 3.2 | installed build: `inovacc-core_billing_scripts-a: carpeta quitada, rama docs/scripts-a borrada` | - (the BUG-151 change, `worktree.rs:805-810`) | the Before line | already built |
| 3.3 | installed build after `pnpm build` and `pnpm build:watchers` (dist/, node_modules/, src-tauri/watchers-dist/; no companion-dist was written): `inovacc-shared_specs_dist-b: carpeta quitada, rama se queda` | - | the Before line | already built |
| 3.4 | - | - | (1) casement after `pnpm build`, `pnpm build:watchers` and the copy of `src-tauri/gen`: `inovacc_casement_dist-c: carpeta quitada, rama docs/dist-c borrada`; (2) sounding after `npm run build --prefix ui` and the copy of `crates/app/gen`: `inovacc_sounding_dist-e: carpeta quitada, rama docs/dist-e borrada` (installed build) | proven |
| 3.5 | - | - | after `npx wrangler dev` in `workers/core` answered `Ready on http://127.0.0.1:8799` and was stopped (`build/`, `.wrangler/` written): `inovacc-core_connect_dist-d: carpeta quitada, rama docs/dist-d borrada` (installed build) | proven |

**Amendments to wave 3**

| Date | What changed | Why |
|---|---|---|
| 2026-12-17 | 3.2 and 3.3 are proofs: the Before run already removed the folder | The items' own rule (3.3), and the BUG-151 change for 3.2 |
| 2026-12-17 | The scratch homes are full clones from GitHub, not from `B:\platform` | `B:\platform\inovacc-shared\specs` is owned by another Windows account (git: dubious ownership), and libgit2 cannot read a partial clone |
| 2026-12-17 | `pnpm install --frozen-lockfile` in browser-host exited 1 (`pnpm approve-builds` for dependency scripts); `node_modules` was installed and both builds exited 0 | Recorded, not a defect of Sounding |

### Wave 4: the two commands that end a branch stop at what they do not find

* **Kind:** fix · **Depends on:** wave 2 (`crates/cli/src/workspace.rs`); wave 3 (`crates/project/src/worktree.rs`); wave 1 (item 4.2 uses its fetch) · **Branch:** `fix/deliver-existing-pr`
* **Done-signal:** `--deliver` names the open pull request of its branch when GitHub's search does not list it yet, and a second `--done` ends a branch whose folder is gone; checked by the two proofs. The two items have one path in common, the ending that `--deliver` hands to `done`; they are two seams.
* **Real data:** item 4.1 reads GitHub and, where the defect shows, asks it for a pull request that GitHub refuses. The pull requests it reads are real ones (decision 5): the draft a branch opens at its first push with `gh pr create --draft`, which every wave does until Sounding opens it (B-39); the proof adds one read, `gh search prs`. `AGENTS.md:77-81` keeps inventory and cleaning for Sounding's commands; neither act is one of those. The profile's standing go covers pull requests of this repository (`AGENTS.md`, `DLV-1 profile`, 5). The program run is the wave's own build, called by its path (`<CARGO_TARGET_DIR>\debug\sounding-cli.exe`) from inside the worktree of the pull request's branch: `task run:cli` there would build that branch's sources, and the compile would outlast the window. Run inside the worktree it would remove, the command keeps the folder: Windows refuses to rename a folder a process stands in, and `worktree::done` then keeps it (`worktree.rs:1163-1166`). Seen 2026-12-12 with the installed product, inside this file's worktree, on its pull request 90, opened two hours before: `sounding feature lifecycle-plan --repo inovacc/sounding --kind docs --deliver` printed `pull request: ya hay uno abierto, https://github.com/inovacc/sounding/pull/90`, then `worktree: inovacc_sounding_lifecycle-plan: carpeta se queda, rama se queda` and «la tiene en uso otro proceso … no se borró nada». A pull request two hours old is found; BUG-117 (a) reports one made seconds before, and BUG-86 and BUG-131 give no age. Item 4.2 writes: a scratch home of `inovacc/sounding`.
* **Needs the operator:** nothing. The gate compiles the checkout `B:\platform\inovacc-shared\github`, which held 22 uncommitted files of another session on 2026-12-12 (`docs/BUGS.md` BUG-51); the wave changes nothing there.
* **Gate:** `task check` exit 0 at e0c5c3a, run by the session (self-verified, same-model) · **Judge:** Codex (read-only, high effort), two passes: one MAJOR fixed (a bare branch named like the argument matched); the second (a sole `<x>/<name>` branch matches) is the wave's own rule, and the branch is deleted only when the base holds its tip

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 4.1 | BUG-131, BUG-86, BUG-117 (a) | reproduce, then fix. A lead read in the code, not yet seen to be the cause: `GithubForge::open_prs` (`workspace.rs:263-285`) lists through GitHub's search (`inovacc-shared/github`, `src/pr.rs:790` `pr_query`, `:839` `search_prs`), whose index can lack a pull request opened seconds before; `deliver` then opens one (`workspace.rs:470-481`) and GitHub answers «already exists». If the reproduction shows that cause, `open_prs` reads the branch's pull requests from the repository with the read the shared crate already has, at the pinned commit too: `pr_resolve` with `PrSelector::Branch { name, owner }` (`src/pr.rs:853-882`), then `pr_view` (`:970`) for the state, the address, the fork flag and the head's owner. `NotFound` and a pull request that is not open read as "none open"; `Ambiguous` (`:873-878`) is read one by one. No change in the shared crate. If the reproduction shows another cause, the item is amended with it before any code | `open_prs` over a forge that answers one open, one closed, two of one branch, none; `deliver_opens_a_pull_request_or_reuses_the_open_one` (`workspace.rs:1531`) and the fork test (`:1620`) go on passing | a branch pushed and `gh pr create --draft` for it; `gh search prs --repo inovacc/sounding --head <branch> --state open --json number` → `[]` (else the run is void); at once, inside that branch's worktree, `<CARGO_TARGET_DIR>\debug\sounding-cli.exe feature <name> --repo inovacc/sounding --kind <kind> --deliver` → first line `pull request: ya hay uno abierto, https://github.com/inovacc/sounding/pull/<number>` |
| 4.2 | BUG-127 (b) | `worktree.rs:1119-1124`: when no worktree answers to the name, `done` ends the local branch the name means, by the rule `find_feature` has for worktrees (`workspace.rs:371-399`): `<kind>/<name>`, else the only branch that ends in `/<name>`; two or more are listed and none is ended. The branch is deleted when the base holds it and kept with today's line when it does not. Today the call stops at «no hay un worktree «<name>»». `janitor --sweep` deletes such a branch too (`AGENTS.md:97-98`); the row asks that the command the session typed ends it | a branch whose folder an earlier `--done` removed and whose merge came later: a second `--done` with no `--kind` deletes it; one the base does not hold stays; two branches of that name are listed | `P feature gone-a --repo inovacc/sounding --kind docs`, one commit pushed, `P feature gone-a --repo inovacc/sounding --done`; the remote moves (that branch merged into `main`); `P feature gone-a --repo inovacc/sounding --done` → `… rama docs/gone-a borrada` |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 4.1 | installed build, on this wave's own draft pull request 138 opened seconds before, with `gh search prs --repo inovacc/sounding --head fix/deliver-existing-pr --state open --json number` → `[]`: `pull request: ya hay uno abierto, https://github.com/inovacc/sounding/pull/138` | - (commit 7fdab2a, BUG-149: `open_prs` reads `pullRequests(headRefName:)` of the repository, not the search) | the Before line | already built |
| 4.2 | installed build: first `--done` → `inovacc_sounding_gone-b: carpeta quitada, rama se queda`; after the remote merge, second `--done` → `error: no hay un worktree «gone-b»` | `worktree.rs` `a_second_done_ends_the_branch_whose_folder_an_earlier_done_removed`, yes (:2178) | wave build: `gone-c: sin carpeta (la quitó un --done anterior), rama docs/gone-c borrada` (scratch home, bare local origin) | proven |

**Amendments to wave 4**

| Date | What changed | Why |
|---|---|---|
| 2026-12-17 | 4.1 is a proof: the Before run found the pull request search did not list | Commit 7fdab2a (BUG-149) had already made `open_prs` read the repository's pull requests by branch |
| 2026-12-17 | The line of a second `--done` says `sin carpeta (la quitó un --done anterior)` instead of `carpeta se queda` | With no folder left, «se queda» named a folder that is not there |

### Wave 5: `sessions open` and `sessions list` give one session two names

* **Kind:** fix · **Depends on:** none · **Branch:** `fix/session-name`
* **Done-signal:** the name `sessions open` prints after «claude la llama» is the one `sessions list` prints for that session; checked by the two proofs.
* **Real data:** live: `sessions` reads claude's own registry, which cannot be copied. The act of 5.1 opens one saved session in a Windows Terminal tab, in a folder where another claude session is already live, and the session closes that tab after the read. The inputs are read first with the installed `sounding sessions list`: it prints each saved session with its folder and whether it is open; the session to open is a closed one whose folder is that of a line that says `abierta`. With none at that moment, the proof waits for one. Item 5.2 only reads.
* **Needs the operator:** nothing
* **Gate:** `task check` exit 0 at f881e9a, run by the session (self-verified, same-model) · **Judge:** Codex (read-only, high effort), two passes: one MAJOR fixed (one live session counted for two saved sessions sharing a folder); one MINOR left in the pull request (`open` reloads and stores the whole saved list, the same read-modify-write `note_open` already does)

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 5.1 | BUG-137 | reproduce, then fix. A lead read in the code: the two commands choose by different rules. `sessions open` takes the name from `registered_since` (`crates/cli/src/sessions.rs:438-447`, printed at `:470-475`), which looks only at processes that were not there before the tab; `sessions list` takes it from `opened_as` (`:385-392`, printed by `table`, `:412`, `:419`), which looks at every open session and, with no match by name, takes the first one in the folder. With two sessions in one folder they can differ. If the reproduction shows that cause, one function decides for both | two registry records in one folder, one older than the tab: `open` and `list` print the same name | `task run:cli -- sessions open <a saved session whose folder holds a live claude session>`, then `task run:cli -- sessions list` → the name after «claude la llama» is the same in both outputs |
| 5.2 | BUG-59 | proof only: a registry session is the saved one by its name or else by its folder (`opened_as`, `sessions.rs:385-392`), and the list says the name claude uses (`:419`). It shares the seam of 5.1 and is run from the same build | - | `task run:cli -- sessions list`, with a saved session open that claude registered under another name → its line says `abierta` and `claude la llama <that name>`. With no such session live at that moment, the proof waits for one |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 5.1 | installed `sounding sessions list` at 2026-12-17 13:55: no closed saved session shares its folder with a live one, so the reproduction is the test: `list` took the first live session in the folder, `open` the new one | `sessions.rs` `open_and_list_name_one_session_alike_when_two_share_its_folder`, yes (:1138) | waiting: a closed saved session whose folder holds a live claude session (none at 13:55) | built |
| 5.2 | installed `sounding sessions list` at 2026-12-17 13:55: no line says `claude la llama` (every open saved session is registered under its own name) | - | waiting: a saved session open under another name (none at 13:55) | waiting |

**Amendments to wave 5**

| Date | What changed | Why |
|---|---|---|
| 2026-12-17 | One function, `match_live`, decides for `list` and `open`: the live session under the saved name, else one in its folder whose name is not another saved session's | The cause the wave read in the code: with two sessions in one folder `list` took the first, `open` the new one |
| 2026-12-17 | `sessions open` records the process claude registered (`opened_pid`), and `match_live` reads it first; a live session in a folder two saved sessions share, with no record and no name of theirs, goes to neither (Codex review of #139) | One live session counted for both saved sessions, and `open` of the other skipped it as already open |

### Wave 6: `janitor` counts what it did not do and lists what it has just deleted

* **Kind:** fix · **Depends on:** wave 4 (`crates/cli/src/workspace.rs`); wave 1 (`crates/project/src/janitor.rs`) · **Branch:** `fix/janitor-report`
* **Done-signal:** after `janitor --sweep --worktrees` the count is the number of worktrees the call removed, the tables are those of the repository as the call left it, and a checked-out branch is listed as in use; checked by the three proofs.
* **Real data:** scratch homes of `inovacc/sounding`, one per run. No item reads live data.
* **Needs the operator:** nothing
* **Gate:** `task check` exit 0 at dd28923, run by the session (self-verified, same-model) · **Judge:** Codex (read-only, high effort), two passes: one MAJOR fixed (a repository unreadable after the sweep vanished from the answer without an error); two MINOR fixed (`--all` now counts the branches in use; a read error is dropped only when the same error was already named)

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 6.1 | BUG-132 (a) | `workspace.rs:1106-1119`: «worktrees quitados» prints `s.pruned_worktrees.len()` (`janitor.rs:368`), filled only for records whose folder was already gone (`:507`, `:520`, `:536`). The worktrees the same call removed are printed as acts (`workspace.rs:1045-1052`) and not counted. The line counts both | a sweep with `--worktrees` that removes two worktrees reports 2 | `P feature jan-a --repo inovacc/sounding --kind docs`, `P feature jan-b --repo inovacc/sounding --kind docs`; `P janitor --repo inovacc/sounding --sweep --worktrees --branch docs/jan-a --branch docs/jan-b` → `… 2 worktrees quitados` |
| 6.2 | BUG-132 (b) | `workspace.rs:993-996` reads the repository again after the worktrees are removed; the branch deletions that follow (`:998-1027`) are not read again, and the tables printed at `:1098-1101` still hold them. The repository is inspected once more after `:1027`, and that reading is printed | after a sweep the tables hold no branch the sweep deleted | three worktrees `jan-c`, `jan-d`, `jan-e`, each with one commit that is not pushed; `P janitor --repo inovacc/sounding --sweep --worktrees --branch docs/jan-c --branch docs/jan-d` → `recientes, ni integradas ni respaldadas (1):` followed by `docs/jan-e` alone. Without the change the heading counts 3 |
| 6.3 | BUG-138 | `janitor.rs:301-324`: a branch a worktree has checked out (`is_busy`) and that the base holds, or that is whole on its remote, falls through to `recent` (`:322-324`), printed at `workspace.rs:801`. It goes in a list of its own, `en uso por un worktree`, with which of the two holds it | a checked-out branch at the base's tip is listed as in use and as held by the base, and not as recent | `P feature jan-f --repo inovacc/sounding --kind docs` (no commit), `P janitor --repo inovacc/sounding` → `en uso por un worktree (1):` followed by `docs/jan-f` and `ya en la base` |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 6.1 | installed build, scratch home: `limpiado …: 2 ramas borradas (… 2 nombradas) (docs/jan-a, docs/jan-b), 0 worktrees quitados` | `workspace.rs` `a_sweep_counts_the_worktrees_it_removed_and_lists_the_repository_as_it_left_it`, yes (:2697) | wave build: `limpiado …: 2 ramas borradas (… 2 nombradas) (docs/jan-a, docs/jan-b), 2 worktrees quitados` | proven |
| 6.2 | installed build: `recientes, ni integradas ni respaldadas (3):` with docs/jan-c, docs/jan-d, docs/jan-e after the sweep deleted jan-c and jan-d | the same test (its tables assertion) | wave build: `recientes, ni integradas ni respaldadas (1):` followed by `docs/jan-e` alone | proven |
| 6.3 | installed build: `docs/jan-f  hace 0 días` under `recientes` | `janitor.rs` `a_checked_out_branch_the_base_holds_is_listed_as_in_use_and_not_as_recent`, yes (:2284) | wave build: `en uso por un worktree (1):` followed by `docs/jan-f  hace 0 días, ya en la base` | proven |

**Amendments to wave 6**

| Date | What changed | Why |
|---|---|---|

## Amendments

| Date | What changed | Why |
|---|---|---|
