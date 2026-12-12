<!-- waves head=c05c275 date=2026-12-12 branch=docs/lifecycle-plan -->
# Waves: the life cycle of a branch answers from the remote and the disk

* **Repository:** inovacc/sounding · **Base:** main at ef19700, the commit the registers were read at
* **Status:** draft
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
`janitor`, `sessions`) gets the answer the remote and the disk hold, in a repository whose remote moved since the
last fetch, that lies outside `B:\platform`, or whose pull request is already open, and ends its branch without
typing `git` or `gh`. The operator's order of 2026-12-11 sets the scope: «Ahora usa EGM para refinar y hacer un
plan para atacar todos ellos», said of the findings the sessions sent (BUG-127 to BUG-138, B-55 to B-67).
Checked by: the 21 proofs below, each run from its wave's build; then a `Live:` comment in each merged pull request.

## Rows in this run

| Row | Register | Item | Acceptance parts |
|---|---|---|---|
| BUG-127 (a) | `docs/BUGS.md:149` | 1.1 | `--done` fetches before it judges: a branch merged on the remote is not kept |
| BUG-117 (b) | `docs/BUGS.md:139` | 1.1 | after `--deliver --merge` the count is taken after the merge is fetched |
| BUG-114 | `docs/BUGS.md:122` | 1.1 | counted against the remote's base after a fetch; the line says which base (built; the fetch is what is owed) |
| BUG-91 (b) | `docs/BUGS.md:99` | 1.1 | `--done` decides "the base holds" against `origin/<base>`, never the local base alone |
| BUG-117 (c) | `docs/BUGS.md:139` | 1.2 | `feature <name>` starts from the remote's base, fetched first |
| BUG-84 | `docs/BUGS.md:92` | 1.2 | `--from <branch>` resolves to the remote's branch after a fetch, or says how far the local one is behind; the default base behaves the same |
| BUG-91 (a) | `docs/BUGS.md:99` | 1.2 | `feature` fetches and starts from `origin/<base>`; a local base ahead of its remote is named |
| BUG-64 | `docs/BUGS.md:72` | 1.3 | `--check` sees a branch another session pushed since the last fetch |
| BUG-127 (c) | `docs/BUGS.md:149` | 1.4 | `janitor` is not blind to a local base behind its remote |
| BUG-47 (b) | `docs/BUGS.md:55` | 1.4 | the remote is read again before `--finish` removes a folder |
| BUG-47 (a) | `docs/BUGS.md:55` | 1.5 | a worktree that is not delivered is not removed by `--finish` |
| BUG-135 | `docs/BUGS.md:156` | 2.1 | `--repo <org>/<repo>` is looked up in the index when it is not under the home |
| BUG-90 | `docs/BUGS.md:98` | 2.1 | a repository outside `B:\platform` gets a branch and a worktree through `--repo` (derived: the short form, since a path already works) |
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
| BUG-127 (b) | `docs/BUGS.md:149` | 4.2 | a second `--done`, after the folder is gone, ends the branch |
| BUG-137 | `docs/BUGS.md:158` | 5.1 | `sessions open` and `sessions list` give one session the same name |
| BUG-132 (a) | `docs/BUGS.md:153` | 6.1 | the count of worktrees removed is the number the call removed |
| BUG-132 (b) | `docs/BUGS.md:153` | 6.2 | the tables printed after a sweep do not list what that sweep deleted |
| BUG-138 | `docs/BUGS.md:159` | 6.3 | a checked-out branch is listed as in use, with whether the base or its remote holds it; nothing the base holds is called «ni integradas» |

## Not in this run

Open rows at ef19700: `docs/BUGS.md` 129 + `docs/BACKLOG.md` 64 + issues 1 = 194.
Filed in this branch: 3 (BUG-138, B-68, B-69). 194 + 3 = 197.
In this run 25 · in an undelivered wave of an earlier file 0 · excluded below 3 · not reached 169.
25 + 0 + 3 + 169 = 197.

| Row | Class | Why |
|---|---|---|
| #1 | no acceptance | the issue holds three links and states nothing to build; none could be derived |
| BUG-50 | decision owed | nothing to build until the operator gives the number of open worktrees a repository may have (`docs/BUGS.md:58`) |
| BUG-66 | decision owed | the same number, and his word on two worktrees in `B:\platform-worktrees` (`docs/BUGS.md:74`) |
| BUG-136 (a) | part left open | whose a worktree is, written on its record, is a capability nobody claimed exists: a `feat`, for a later run. Its row is counted in this run |
| BUG-82 (c) | part left open | `donors/` and `tmp/`: nothing to build until the operator says whether they may go. Its row is counted in this run |
| BUG-48 (b) | part left open | `tmp/` and `donors/`: the same word. An ignored `.scripts/` is already moved to the main repository and not deleted (`crates/project/src/worktree.rs:684-715`). Its row is counted in this run |

Not reached (169): every other open row. They fill no wave of this run. `git show ef19700:docs/BUGS.md` and
`git show ef19700:docs/BACKLOG.md` hold them.

## Decisions taken by default

| # | Decision | Default taken | Whose it is |
|---|---|---|---|
| 1 | Which rows this file takes | The bug rows of the operator's order (BUG-127 to BUG-138) and every older open row of the same six causes, in the skill's order: the cause with more rows first. Six waves, where the command was asked for five, because those rows sit in six causes. The work that is a `feat` waits for the next run: B-55 to B-67, BUG-81 (`--deliver` with no folder), BUG-136 (a). A cause of seven rows outside the order is not taken: a removal cut in the middle because a process holds the folder (BUG-67, 70, 83, 85, 89 open; BUG-73, 78 built) | The operator |
| 2 | Where the worktree of a repository outside the home goes (BUG-134) | `worktrees` beside its organization folder: `D:\repos\worktrees\<org>_<repo>_<name>` for `D:\repos\<org>\<repo>`. The row says only "beside the repository's own home" | The operator |
| 3 | Who fetches (wave 1) | A command that acts (`feature`, `--done`, `--deliver`, `worktrees --finish`, `janitor --sweep`, `--sync-main`) fetches `origin` first. A command that only lists (`--check`, `worktrees`, `janitor`) asks `git ls-remote` and says when the local copy is behind; it writes nothing. `AGENTS.md:83` forbids a fetch into a repository, so item 1.1 carries the change to the exception at `AGENTS.md:95` | The operator: the rule is his |
| 4 | How item 4.1 is proven | The defect needs a pull request opened seconds before. `Before` is taken on the wave's own pull request at its first push. After the change the same two commands run on the next pull request this session opens for a real change (a row filed while the wave runs). With none before the wave ends, the item stays `built`, and the line is taken in the live check, at the first push of the next wave | The operator |
| 5 | The date in the file's name | 2026-12-12, the UTC date when the rows were collected; the order and the branch are of 2026-12-11 | The session |

## Work Breakdown

### Wave 1: Sounding judges with the refs the last fetch left

* **Kind:** fix · **Depends on:** none · **Branch:** `fix/fetch-before-judging`
* **Done-signal:** in a repository whose remote moved since the last fetch, `feature`, `--check`, `--done`, `worktrees --finish` and `janitor` answer from the remote's state; checked by the five proofs on a scratch home.
* **Real data:** a scratch home `S` under the session's scratch directory, made with `git clone --bare https://github.com/inovacc/sounding S\origin\sounding.git`, `git clone S\origin\sounding.git S\home\inovacc\sounding`, `git clone S\origin\sounding.git S\other` and `task run:cli -- --db S\index.sqlite projects --set-home S\home`. `P` stands for `task run:cli -- --db S\index.sqlite`. "The remote moves" is a commit or a merge pushed to `S\origin\sounding.git` from `S\other` with `git`, with no fetch in `S\home\inovacc\sounding`. Each proof starts from a branch of its own. No item reads live data; nothing is written outside this machine.
* **Needs the operator:** nothing
* **Gate:** - · **Judge:** -

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 1.1 | BUG-127 (a), BUG-117 (b), BUG-114, BUG-91 (b) | `crates/cli/src/workspace.rs:85-86` (the `--done` path) and `:512-521` (the pull that `--deliver --merge` skips) fetch `origin <base>` through `git_in` (`:329`) before `worktree::done` (`crates/project/src/worktree.rs:1118`) decides at `:1169-1179`. Today the one fetch in `crates/` is the pull of `--deliver --merge` (`workspace.rs:505`), and `worktree.rs:1174-1178` prints «… commits que origin/<base> no tiene: se queda» from the stale ref. `AGENTS.md:95-99` gains the fetch as part of the third exception | the merge reaches `origin` after the last fetch: `--done` deletes the branch | `P feature fetch-a --repo inovacc/sounding --kind docs`; one commit in the worktree, pushed; the remote moves (that branch merged into `main`); `P feature fetch-a --repo inovacc/sounding --done` → `… carpeta quitada, rama docs/fetch-a borrada` |
| 1.2 | BUG-117 (c), BUG-84, BUG-91 (a) | `workspace.rs:124-128`: `feature` fetches `origin <base>` (with `--from <branch>`, that branch) before `worktree::start_kind` (`worktree.rs:403`). `:453-460` starts a `--from` branch at `origin/<branch>` when the remote has it (today `--from` is taken as the local branch stands). One line says how far the local base is behind or ahead of its remote | a base that moved on `origin` after the last fetch: the new branch starts at the remote's tip, with and without `--from`; a local base ahead of its remote is named and is not the start | the remote moves (one commit on `main`); `P feature fetch-b --repo inovacc/sounding --kind docs --from main`, then `git -C S\home\worktrees\inovacc_sounding_fetch-b rev-parse HEAD` and `git -C S\origin\sounding.git rev-parse main` → the same commit id twice |
| 1.3 | BUG-64 | `workspace.rs:97-99`: `--check` asks `git ls-remote --heads origin <kind>/<name>`, a read that writes nothing, and `worktree::consult` (`worktree.rs:351-397`; `reopen_tip`, `:296`) takes a branch the remote holds as one that exists. The call that creates fetches that branch before `start_kind` | a branch pushed to `origin` by another clone and never fetched: `--check` says it exists and would be reopened, and makes nothing | `git -C S\other push origin HEAD:refs/heads/docs/fetch-c`; `P feature fetch-c --repo inovacc/sounding --kind docs --check` → `sí  docs/fetch-c  existe: se reabre en …` |
| 1.4 | BUG-127 (c), BUG-47 (b) | The commands that act fetch `origin` first: `janitor::sweep` (`crates/project/src/janitor.rs:474`), `sweep_named` (`:1317`), `sync_main` (`:813`), `finish` (`:1076`), `finish_named` (`:1134`), called from `workspace.rs:885`. The listing (`janitor::inspect`, `janitor.rs:238`; `workspace.rs:965`) compares the local `origin/<base>` with `git ls-remote origin refs/heads/<base>` and prints `aviso: origin/<base> de esta copia no es la punta del remoto` when they differ | a base that moved on `origin`: the listing prints the notice; a sweep after it deletes the branch the remote's base holds | `P feature fetch-d --repo inovacc/sounding --kind docs`, one commit pushed, `P feature fetch-d --repo inovacc/sounding --done` (the branch stays); the remote moves (that branch merged into `main`); `P janitor --repo inovacc/sounding` → `aviso: origin/main de esta copia no es la punta del remoto`; then `P janitor --repo inovacc/sounding --sweep` → `… 1 ramas borradas (1 ya en la base, …` |
| 1.5 | BUG-47 (a) | proof only: since BUG-122 a worktree is finished only when the base holds its branch, so `finish` (`janitor.rs:1076`) leaves a pushed branch the base does not hold | - | `P feature fetch-e --repo inovacc/sounding --kind docs`, one commit pushed; `P worktrees --repo inovacc/sounding --finish`, then `P worktrees --repo inovacc/sounding` → `… docs/fetch-e … abierto …` |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 1.1 | - | - | - | open |
| 1.2 | - | - | - | open |
| 1.3 | - | - | - | open |
| 1.4 | - | - | - | open |
| 1.5 | - | - | - | open |

**Amendments to wave 1**

| Date | What changed | Why |
|---|---|---|

### Wave 2: `--repo` knows one home, and `--check` prints a form one shell breaks

* **Kind:** fix · **Depends on:** wave 1 (`crates/cli/src/workspace.rs`) · **Branch:** `fix/repo-outside-home`
* **Done-signal:** `--repo dyammarcano/autonomous-quality-guardian-mcp` reaches the repository at `D:\repos`, its worktree is offered under `D:\repos\worktrees`, and the command `--check` prints is the one the documents give; checked by the five proofs.
* **Real data:** items 2.1, 2.2 and 2.3 only read: they run on the live repositories and the live index with `task run:cli -- <arguments>`. The index must hold `D:\repos\dyammarcano\autonomous-quality-guardian-mcp` first (`sounding repos` does not list it on 2026-12-12): `sounding scan D:\repos\dyammarcano\autonomous-quality-guardian-mcp` with the installed product, the indexing that repository is owed anyway. Items 2.4 and 2.5 write: the scratch home `S` and `P` of wave 1, made again with the same commands. Nothing is written outside this machine.
* **Needs the operator:** nothing; decision 2 stands until he says otherwise
* **Gate:** - · **Judge:** -

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 2.1 | BUG-135, BUG-90 | `workspace.rs:15-51` `resolve_repo`: when `<home>\<org>\<repo>` is not a folder (`:26-31`), the index is asked for the repository whose folder ends in `<org>\<repo>` or whose `origin` is `<org>/<repo>`. `repo clone` already matches a repository this way, privately (`crates/cli/src/repocmd.rs:41` `local_roots`, `:54` `key_of`; `crates/index/src/lib.rs:377` `root`, `:387` `origin_key`); that match is shared, not written again. One hit is the repository; several are listed and none is chosen; none keeps today's error | the short form of an indexed repository outside the home resolves; two hits are listed; a name in neither place keeps the error | `task run:cli -- worktrees --repo dyammarcano/autonomous-quality-guardian-mcp` → first line `D:/repos/dyammarcano/autonomous-quality-guardian-mcp/  (base main)`. today: `error: no existe B:\platform\dyammarcano\autonomous-quality-guardian-mcp` |
| 2.2 | BUG-134 | `workspace.rs:89-95`: the worktrees root is `<home>\worktrees` (`worktree.rs:15`) only for a repository under the home. For any other it is `worktrees` beside its organization folder (decision 2) | a repository outside the home gets its folder under its own root; one under the home is unchanged | `task run:cli -- feature x --repo D:\repos\dyammarcano\autonomous-quality-guardian-mcp --kind docs --check` → `sí  docs/x  en D:\repos\worktrees\dyammarcano_autonomous-quality-guardian-mcp_x  desde main`. today: `sí  docs/x  en B:\platform\worktrees\dyammarcano_autonomous-quality-guardian-mcp_x  desde main` |
| 2.3 | BUG-128, BUG-136 (b) | `workspace.rs:104-116`: the command `--check` prints names the repository as `<org>/<repo>` when that form resolves to it, else its path with forward slashes inside double quotes. Today it prints `path.display()` | both forms; the printed `--repo` value resolves back to the same folder | `task run:cli -- feature x --repo inovacc/sounding --kind docs --check` → last line `    créala con: sounding feature x --repo inovacc/sounding --kind docs`. today: `    créala con: sounding feature x --repo B:\platform\inovacc\sounding --kind docs` |
| 2.4 | BUG-133 | reproduce, then fix. Both forms reach the same folder (`resolve_repo`, `:26-29`) before `worktree::consult` (`worktree.rs:351-397`) decides the reopen, and the failed call's output was not sent: the cause is not known | the reproduction, as a test | `P feature reopen-a --repo inovacc/sounding --kind feat`, one commit pushed, `P feature reopen-a --repo inovacc/sounding --done`, then `P feature reopen-a --repo inovacc/sounding --kind feat` → `feature  feat/reopen-a  reabierta en …` |
| 2.5 | BUG-88 | proof only: `consult` answers `reopen` for a branch that exists here or on the remote and has no worktree (`worktree.rs:372-373`, since BUG-119) | - | the steps of 2.4 with the name `reopen-b` and `--repo S\home\inovacc\sounding` in the last call → `feature  feat/reopen-b  reabierta en …` |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 2.1 | - | - | - | open |
| 2.2 | - | - | - | open |
| 2.3 | - | - | - | open |
| 2.4 | - | - | - | open |
| 2.5 | - | - | - | open |

**Amendments to wave 2**

| Date | What changed | Why |
|---|---|---|

### Wave 3: a finished worktree is kept for output a build makes again

* **Kind:** fix · **Depends on:** wave 1 (`crates/project/src/worktree.rs`) · **Branch:** `fix/rebuildable-outputs`
* **Done-signal:** `--done` removes a clean, pushed worktree that holds only what its own packages' builds write, in the repositories the rows name; checked by the five proofs.
* **Real data:** one scratch home per repository, made as in wave 1 from the GitHub remote of `inovacc-shared/specs`, `inovacc-core/billing`, `inovacc/casement` and `inovacc-core/connect`; `P` as in wave 1. The outputs are made by each package's own build, typed directly. For specs, on the branch `feat/harness-learning` (its pull request 58 holds the nested packages; `main` does not): `npm ci` and `npm run build` in `lumi/core/web/page`, `lumi/core/web/panel` and `lumi/core/web/tokens` (each has a `package-lock.json`), and `pnpm install --frozen-lockfile`, `pnpm build` and `pnpm build:watchers` in `lumi/example/browser-host` (it has a `pnpm-lock.yaml`). For casement: `pnpm install --frozen-lockfile`, `pnpm build` and `pnpm build:watchers`, and `src-tauri/gen` copied from `B:\platform\inovacc\casement\src-tauri\gen`, where `tauri-build` wrote it. For connect: `npx wrangler dev` in `workers/core`, started and stopped once it answers; it runs the build command of `workers/core/wrangler.jsonc` (`worker-build --release`, a compile: the memory verdict and a build slot come first) and writes `workers/core/build/` and `workers/core/.wrangler/`. `inovacc-core/billing` tracks `.scripts/00-A_gates_ledger.ps1` and `.scripts/01-A_gates_ledger_rerun.ps1` on `main` and does not ignore the folder. Nothing is written outside this machine.
* **Needs the operator:** nothing for the items; his word on `tmp/` and `donors/` is the part left open
* **Gate:** - · **Judge:** -

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 3.1 | BUG-130 | `worktree.rs:567-588` `rebuildable`: beside the shapes it knows, an ignored folder is rebuildable when the nearest `package.json` above it has a `build` script that names the folder as its output (`--outdir=dist`, a path under `dist/`) | a nested package with `esbuild … --outdir=dist` and one with `sass … dist/x.css`; a `dist/` whose `package.json` names it in no `build` script stays work | `P feature dist-a --repo inovacc-shared/specs --kind docs --from origin/feat/harness-learning`; the three builds of `lumi/core/web`; `P feature dist-a --repo inovacc-shared/specs --done` → `… carpeta quitada, …` |
| 3.2 | BUG-80 | `worktree.rs:697-708`: a `.scripts` folder that git does not ignore is not analytics, so the step is skipped for it. What is uncommitted inside it is already counted with the other uncommitted files | a tracked, clean `.scripts/`: `--done` removes the worktree; an untracked file inside it keeps it | `P feature scripts-a --repo inovacc-core/billing --kind docs`, then `P feature scripts-a --repo inovacc-core/billing --done` → `… carpeta quitada, rama docs/scripts-a borrada` |
| 3.3 | BUG-82 (b) | reproduce, then fix. `watchers-dist` is named on the `outDir` line of `vite.watchers.config.ts` there, which `vite_out_dir` (`worktree.rs:612-626`) reads; nothing read so far names `companion-dist` | the reproduction, as a test | `P feature dist-b --repo inovacc-shared/specs --kind docs --from origin/feat/harness-learning`; the builds of `lumi/example/browser-host`; `P feature dist-b --repo inovacc-shared/specs --done` → `… carpeta quitada, …` |
| 3.4 | BUG-82 (a), BUG-48 (a), BUG-77 | proof only: `rebuildable` (`worktree.rs:567-588`) and `known_ignored_output` (`:645-652`) name `node_modules` beside a `package.json`, `src-tauri/gen`, `dist` beside a Vite config, a Vite `outDir`, `ui/dist`, `ui/tsconfig.tsbuildinfo` and `crates/app/gen`. A `*.tsbuildinfo` outside `ui/` is not named: if the proof keeps the worktree for one, the item becomes a fix, by amendment | - | `P feature dist-c --repo inovacc/casement --kind docs`; casement's builds and the copy of `src-tauri/gen`; `P feature dist-c --repo inovacc/casement --done` → `… carpeta quitada, rama docs/dist-c borrada` |
| 3.5 | BUG-75 | proof only: `rebuildable` (`worktree.rs:567-588`) names `.wrangler` anywhere and `build` beside a `wrangler.jsonc`, `wrangler.json` or `wrangler.toml`. If `wrangler dev` does not start in the copy, the item is amended: `worker-build --release` alone makes `build/`, and `.wrangler/` stays without a proof | - | `P feature dist-d --repo inovacc-core/connect --kind docs`; the run of `wrangler dev` in `workers/core`; `P feature dist-d --repo inovacc-core/connect --done` → `… carpeta quitada, rama docs/dist-d borrada` |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 3.1 | - | - | - | open |
| 3.2 | - | - | - | open |
| 3.3 | - | - | - | open |
| 3.4 | - | - | - | open |
| 3.5 | - | - | - | open |

**Amendments to wave 3**

| Date | What changed | Why |
|---|---|---|

### Wave 4: `--deliver` does not see the pull request that is open, and `--done` needs a folder that is gone

* **Kind:** fix · **Depends on:** wave 2 (`crates/cli/src/workspace.rs`); wave 1 (item 4.2 needs its fetch) · **Branch:** `fix/deliver-existing-pr`
* **Done-signal:** `--deliver` run seconds after `gh pr create` names the open pull request and opens none, and a second `--done` ends a branch whose folder is gone; checked by the two proofs.
* **Real data:** item 4.1 reads GitHub and, where the defect shows, asks it for a pull request that GitHub refuses. The pull requests it reads are real ones: this wave's own, and the next one this session opens (decision 4). The profile's standing go covers pull requests of this repository (`AGENTS.md`, `DLV-1 profile`, 5). The command runs inside the worktree it would remove, so the folder stays: Windows refuses to rename a folder a process stands in, and `worktree::done` then keeps it (`worktree.rs:1163-1166`). Seen 2026-12-12 with the installed product, inside this file's worktree, on its pull request 90, opened two hours before: `sounding feature lifecycle-plan --repo inovacc/sounding --kind docs --deliver` printed `pull request: ya hay uno abierto, https://github.com/inovacc/sounding/pull/90`, then `worktree: inovacc_sounding_lifecycle-plan: carpeta se queda, rama se queda` and «la tiene en uso otro proceso … no se borró nada». A pull request two hours old is found; the rows report one made seconds before. Item 4.2 writes: the scratch home `S` and `P` of wave 1.
* **Needs the operator:** nothing. The checkout `B:\platform\inovacc-shared\github` held 22 uncommitted files of another session on 2026-12-12 (`docs/BUGS.md` BUG-51); item 4.1 builds against the worktree of its own branch in that repository, passed to cargo with `CARGO_ARGS`, until that branch is merged and the checkout is clean on it.
* **Gate:** - · **Judge:** -

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 4.1 | BUG-131, BUG-86, BUG-117 (a) | reproduce, then fix. A lead read in the code, not yet seen to be the cause: `GithubForge::open_prs` (`workspace.rs:263-285`) lists through GitHub's search (`inovacc-shared/github`, `src/pr.rs:790` `pr_query`, `:839` `search_prs`), whose index can lack a pull request opened seconds before; `deliver` then opens one (`workspace.rs:470-481`) and GitHub answers «already exists». The crate reads a branch's pull requests without search, privately (`src/pr.rs:886` `prs_for_branch`). A seam in another repository: the public read of the open pull requests of a head branch is that repository's own branch and pull request, delivered first; here, the call in `open_prs` and the pinned commit at `.github/workflows/release.yml:56` | in the shared crate, the decode of that read: number, address, owner of the head, fork or not. Here `deliver_opens_a_pull_request_or_reuses_the_open_one` (`workspace.rs:1531`) goes on passing | `gh pr create --draft` for a branch pushed seconds before, then at once, inside that branch's worktree, `task run:cli -- feature <name> --repo inovacc/sounding --kind <kind> --deliver` → first line `pull request: ya hay uno abierto, https://github.com/inovacc/sounding/pull/<number>` |
| 4.2 | BUG-127 (b) | `worktree.rs:1119-1124`: when no worktree answers to the name, `done` ends the local branch `<kind>/<name>` (the kind as `--kind` gives it, `workspace.rs:85-86`): deleted when the base holds it, kept with today's line when it does not. Today it stops at «no hay un worktree «<name>»» | a branch whose folder an earlier `--done` removed and whose merge came later: the second `--done` deletes it; one the base does not hold stays | `P feature gone-a --repo inovacc/sounding --kind docs`, one commit pushed, `P feature gone-a --repo inovacc/sounding --done`; the remote moves (that branch merged into `main`); `P feature gone-a --repo inovacc/sounding --kind docs --done` → `… rama docs/gone-a borrada` |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 4.1 | - | - | - | open |
| 4.2 | - | - | - | open |

**Amendments to wave 4**

| Date | What changed | Why |
|---|---|---|

### Wave 5: `sessions open` and `sessions list` give one session two names

* **Kind:** fix · **Depends on:** none · **Branch:** `fix/session-name`
* **Done-signal:** the name `sessions open` prints after «claude la llama» is the one `sessions list` prints for that session; checked by the proof.
* **Real data:** live: `sessions` reads claude's own registry, which cannot be copied. The act opens one saved session in a Windows Terminal tab, and the session closes that tab after the read.
* **Needs the operator:** nothing
* **Gate:** - · **Judge:** -

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 5.1 | BUG-137 | reproduce, then fix. Seam: `crates/cli/src/sessions.rs:385` `opened_as`, `:412` `table`, and the three places that print «claude la llama» (`:419`, `:475`, `:910`). The row gives two names seconds apart for one session; which record each command read is not known | the reproduction, as a test over two registry records in one folder | `task run:cli -- sessions open <a saved session that is closed>`, then `task run:cli -- sessions list` → the name after «claude la llama» is the same in both outputs |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 5.1 | - | - | - | open |

**Amendments to wave 5**

| Date | What changed | Why |
|---|---|---|

### Wave 6: `janitor` counts what it did not do and lists what it has just deleted

* **Kind:** fix · **Depends on:** wave 4 (`crates/cli/src/workspace.rs`); wave 1 (`crates/project/src/janitor.rs`) · **Branch:** `fix/janitor-report`
* **Done-signal:** after `janitor --sweep --worktrees` the count is the number of worktrees the call removed, the tables are those of the repository as the call left it, and a checked-out branch is listed as in use; checked by the three proofs.
* **Real data:** the scratch home `S` and `P` of wave 1. No item reads live data; nothing is written outside this machine.
* **Needs the operator:** nothing
* **Gate:** - · **Judge:** -

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 6.1 | BUG-132 (a) | `workspace.rs:1106-1119`: «worktrees quitados» prints `s.pruned_worktrees.len()` (`janitor.rs:368`), filled only for records whose folder was already gone (`:507`, `:520`, `:536`). The worktrees the same call removed are printed as acts (`workspace.rs:1045-1052`) and not counted. The line counts both | a sweep with `--worktrees` that removes two worktrees reports 2 | `P feature jan-a --repo inovacc/sounding --kind docs`, `P feature jan-b --repo inovacc/sounding --kind docs`; `P janitor --repo inovacc/sounding --sweep --worktrees --branch docs/jan-a --branch docs/jan-b` → `… 2 worktrees quitados` |
| 6.2 | BUG-132 (b) | `workspace.rs:965`: the tables come from `janitor::inspect` run before the acts and are printed after them (`:1098-1101`). After an act the repository is inspected again, and that reading is printed | after a sweep the tables hold no branch the sweep deleted | the steps of 6.1 with the names `jan-c` and `jan-d`, and a third worktree `jan-e` with one commit that is not pushed; the same sweep naming `docs/jan-c` and `docs/jan-d` → `recientes, ni integradas ni respaldadas (1):` followed by `docs/jan-e` alone |
| 6.3 | BUG-138 | `janitor.rs:301-324`: a branch a worktree has checked out (`is_busy`) and that the base holds, or that is whole on its remote, falls through to `recent` (`:322-324`), printed at `workspace.rs:801`. It goes in a list of its own, `en uso por un worktree`, with which of the two holds it | a checked-out branch at the base's tip is listed as in use and as held by the base, and not as recent | `P feature jan-f --repo inovacc/sounding --kind docs` (no commit), `P janitor --repo inovacc/sounding` → `en uso por un worktree (1):` followed by `docs/jan-f` and `ya en la base` |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 6.1 | - | - | - | open |
| 6.2 | - | - | - | open |
| 6.3 | - | - | - | open |

**Amendments to wave 6**

| Date | What changed | Why |
|---|---|---|

## Amendments

| Date | What changed | Why |
|---|---|---|
