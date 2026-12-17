<!-- waves head=6e7a5ca date=2026-12-17 branch=docs/waves-2026-12-17b -->
# Waves: Sounding's answers match the disk and the remote

* **Repository:** inovacc/sounding · **Base:** main at 6e7a5ca, the commit the registers were read at
* **Status:** draft
* **Seats:** gate `task check` by Codex · judge Codex 0.172.0 · branches Sounding · review EGM stage 5
* **Register reading:** `docs/BUGS.md` at 6e7a5ca: 168 rows, no state column, read by their words as
  `docs/waves/2026-12-17-waves.md` read them, with one refinement: a row whose own words record its fix proven in a
  merged wave of a sealed waves file (it cites `(PR #N, wave k item x)` and that item's ledger `State` reads `proven`
  or `already built`) is **verdict owed**, excluded below. Closed (11): BUG-56, 61, 69, 115, 116, 119, 120, 121, 122,
  124, 125. Verdict owed (35): BUG-9, 48, 67, 68, 70, 73, 75, 77, 80, 82, 83, 85, 86, 88, 89, 90, 94, 97, 98, 99,
  100, 111, 112, 128, 130, 131, 132, 134, 135, 138, 146, 148, 150, 162, 169. Built, proof owed (59): BUG-2, 3, 4, 6,
  8, 12, 14, 24 to 37, 39, 40, 41, 43, 45, 46, 49, 53, 57 to 60, 62, 76, 78, 103, 114, 117, 127, 136, 137, 149, 151,
  152, 154 to 159, 161, 163 to 168, 170. Open (63): every other. A row with a part whose item is only `built` or
  `waiting`, or still open, keeps its earlier class: BUG-117 (a) and BUG-127 (b) cite items proven or already built,
  their other parts are `built` in wave 1 of `docs/waves/2026-12-12-branch-lifecycle.md`; BUG-133's item is `waiting`;
  BUG-136 (a) is open; BUG-137's item is `built`. The `REL-` rows (`docs/BUGS.md:131-136`) are not counted.
  `docs/BACKLOG.md` at 6e7a5ca: 85 rows; closed 2 (B-10, B-11), open 83; crystallization debt (class 3): B-42, 44,
  45, 46, 48, 50, 51, 56, 58, 59, 60, 62, 66, 71, 73, 75, 76. Issues: #1 open. No `docs/ROADMAP.md`. Filed in this
  branch after the reading: BUG-172 (92e95e0, open).

## Goal

On this machine, the console program built from these four waves ends a branch the base holds by content (a squash,
a rewritten base) when its remote holds its tip, names what stands in the way of a checkout (a base apart from its
remote, a folder or a submodule another Windows account owns), says on stderr where `scan`, `plan` and `states` are,
and drops from the index the rows of repositories that are gone, each shown by the line its proof expects on real
data.

Checked by: the proof of each item in the ledgers below, run with `S` on the data its wave names. Whether that is what
was wanted is the operator's answer: pendiente de confirmación humana.

## Rows in this run

| Row | Register | Item | Acceptance parts |
|---|---|---|---|
| BUG-109 | `docs/BUGS.md:117` | 1.1 | (a) a branch whose change the base holds by content (a squash: "no diff between the branch and the base for the paths it changed") counts as merged, and `--done` ends it instead of «tiene 2 commits que main no tiene: se queda». The sentence's other route, "when its pull request is merged", is not taken (decision 6) |
| BUG-139 | `docs/BUGS.md:160` | 1.1 | (a) the method read from the repository's settings: checkoff, `project::remote::merge_method` (`crates/project/src/remote.rs:192-201`) used at `crates/cli/src/workspace.rs:906-949` (d324de3, PR #115, BUG-154); (b) the line says which method: checkoff, «fusión: … fusionado ({method})» (`workspace.rs:1221`, `:1294`, 019eec5); (c) after a squash the branch counts as merged: item 1.1 |
| BUG-118 | `docs/BUGS.md:140` | 1.2 | (a) `--done` tells a rewritten `origin/<base>` apart and says so; (b) a branch whose content the rewritten base holds is not reported as commits the base lacks; (c) the old history is never pulled or merged back: `--done` leaves the local base and the base checkout as they were |
| BUG-141 | `docs/BUGS.md:162` | 2.1 | (a) `worktrees` and `janitor` name a base checkout that stands ahead of or behind its remote (`derived`); (b) with its count of uncommitted paths (`derived`). Moving those paths to a branch and setting `main` back stay the operator's acts, as the row says |
| BUG-143 | `docs/BUGS.md:164` | 2.2 | (a) the check agrees with git: checkoff, `update_base` (`crates/cli/src/workspace.rs:1313-1314`) counts with `worktree::uncommitted`, that is `git status --porcelain=v1 --untracked-files=all --ignore-submodules=all` (`crates/project/src/worktree.rs:583-639`, 1809d68); (b) a submodule that cannot be opened is named on a line of its own and not reported as uncommitted work: item 2.2 |
| BUG-87 | `docs/BUGS.md:95` | 2.3 | (a) a `--repo` folder another Windows account owns is named, with that its owner is another account (`derived`); (b) the answer says what to do (`derived`, decision 9) |
| BUG-96 | `docs/BUGS.md:104` | 3.1 | (a) progress on stderr; (b) the walk names the path it is blocked on; (c) the stall on `D:\extract-d7z` reproduced, then its cause addressed (reproduce, then fix) |
| BUG-113 | `docs/BUGS.md:121` | 3.2 | (a) progress while planning: projects planned of total; (b) the cause of the waiting found before any change for speed: part left open (decision 4) |
| BUG-22 | `docs/BUGS.md:30` | 3.3 | (a) `states` refuses a missing folder as `scan` does, «cannot resolve» (`derived` from the row's question); (b) the run past 120 s reproduced, or recorded as not reproduced (reproduce, then fix) |
| BUG-15 | `docs/BUGS.md:25` | 4.1 | (a) a scan drops the index rows under its folder whose repository is gone (`derived`) |
| BUG-160 | `docs/BUGS.md:186` | 4.1, 4.2 | (a) a copied-but-not-deleted intake drops the source's row too (4.2); (b) a scan of a root with no repository prunes the rows under it (4.1) |

## Not in this run

Open rows at 6e7a5ca: `docs/BUGS.md` 157 + `docs/BACKLOG.md` 83 + issues 1 = 241.
Filed in this branch: 7 (BUG-172; B-87 to B-92, the work only stalled pull requests #33, #70, #71, #72, #75 and #76 hold). 241 + 7 = 248.
In this run 11 · in an undelivered wave of an earlier file 0 · excluded below 47 · not reached 190.
11 + 0 + 47 + 190 = 248.

| Row | Class | Why |
|---|---|---|
| BUG-9, 67, 68, 70, 73, 83, 85, 89, 94, 97, 98, 99, 100, 111, 112, 146, 148, 150, 169 | verdict owed | each row cites its item of `docs/waves/2026-12-17-waves.md` (PRs #143 to #146), and each of those items reads `proven` or `already built` in that file's ledger; the operator's verdict is owed. BUG-68's label «en uso» is the operator's (that file's decision 3) |
| BUG-48, 75, 77, 80, 82, 86, 88, 90, 128, 130, 131, 132, 134, 135, 138, 162 | verdict owed | each row cites its item of `docs/waves/2026-12-12-branch-lifecycle.md` (PRs #136 to #138, #140), `proven` or `already built` there. BUG-48 (b) and BUG-82 (c) (`tmp/`, `donors/`) still wait for the operator's word. BUG-162 names PR #136 and "wave 2 item 2.1" without the file: read as item 2.1 of that file, whose amendment of wave 2 says so |
| BUG-10, BUG-50, BUG-66, BUG-171 | decision owed | each row waits for the operator's number or word, unchanged at 6e7a5ca |
| BUG-133 | not reproduced | item 2.4 of `docs/waves/2026-12-12-branch-lifecycle.md` reads `waiting` |
| BUG-84, BUG-91 | checkoff | built in e1a64d6 and 32af04c (2026-12-12 wave 1 items 1.2, 1.5), both reachable from origin/main; the rows still say Open |
| BUG-101 | checkoff | built in 4834c36 (`crates/cli/src/sessions.rs:613-662`), reachable from origin/main |
| BUG-11 | checkoff | tests `every_window_command_is_mapped` (`crates/app/src/selfcheck.rs:2079`) and `every_lumi_tool_is_mapped` (`:2163`) |
| BUG-108 | checkoff | test `every_command_line_subcommand_is_mapped` (`crates/app/src/selfcheck.rs:2174`) |
| B-68 | part left open | `install:cli` keeps `sounding.prev.exe` (`Taskfile.yml:61-64`); no task puts it back |
| #1 | no acceptance | three links, nothing to check |

Not reached (190): every other open row: 42 open `BUG-` rows, the 59 built rows whose proof is owed, BUG-172 (filed in
this branch, 92e95e0; its proof needs `--deliver --merge`, decision 2) and 88 backlog rows. Decisions 1 to 4 and 10
say why the larger causes wait. B-87 to B-92 (filed in this branch) are demand (class 4). `git show 6e7a5ca:docs/BUGS.md` and `git show 6e7a5ca:docs/BACKLOG.md` hold them.

## Decisions taken by default

| # | Decision | Default taken | Whose it is |
|---|---|---|---|
| 1 | The sessions cause (`crates/cli/src/sessions.rs`: BUG-38, 42, 44, 54, 55, 79, 147 open; 37, 39, 41, 58, 59, 60, 137 built), the largest | not reached: every proof of `sessions open` starts claude with `--remote-control <name>` (`crates/cli/src/sessions.rs:313`), which registers a session on the operator's claude.ai account. Decision 1 of `docs/waves/2026-12-17-waves.md` stands | operator's: the standing go (`AGENTS.md:69-73`) covers pull requests, merges and local installs only |
| 2 | Rows whose proof needs a write on GitHub | not in this run: BUG-126 and BUG-142 (`janitor --remote --apply` acts on GitHub and has no listing-only mode, `crates/cli/src/lib.rs:303-311`, `:1947-1954`); BUG-172 (`--deliver --merge` merges, then judges, `crates/cli/src/workspace.rs:1214-1225`); BUG-144, whose part (a) is BUG-166's change (PR #129, built) and whose part (b) sits in the same `--remote` handling (`lib.rs:1947-1958`). BUG-139 (a), (b) and BUG-143 (a) are checked off inside their rows | session's, from the calling session's rule for this run: no GitHub writes, no claude.ai registration |
| 3 | The window and Lumi | not reached: BUG-1 (the count in the window), 102, 104, 105, 106, 107, 110; their proofs need the window driven by Motus, and `S` is the console program | session's |
| 4 | Speed | BUG-13 (a, b), BUG-20, BUG-23 and BUG-113 (b) wait for a measurement first (`~/.claude/docs/RUST_RULES.md` R7); progress lines are not a speed change. BUG-13 (c), planning only the projects with a copy under a folder, is `--under` (`crates/organize/src/plan.rs:199-202`, 77a3a58) | session's; R7 is the operator's rule |
| 5 | BUG-109: when `--done` deletes a branch the base holds by content | only when `origin/<branch>` holds its tip; with the remote branch gone it stays, with a line saying its content is in the base. `AGENTS.md:103-107` ("Nothing either removes is held nowhere else") stays as written: deleting such a branch after logging its tip would change that rule | operator's |
| 6 | BUG-109's other route, "when its pull request is merged" | not taken: the content route covers a squash with no GitHub read inside `--done`, and proving the pull-request route needs a merged pull request | session's |
| 7 | A branch that changes no path (only empty commits, such as the done-signal commit a feature starts with) | judged by ancestry only, as today; never "merged by content" | session's |
| 8 | The janitor's merged class (`crates/project/src/janitor.rs:282-288`, `:600`) | stays ancestry-only in this run: no row asks for it, and `--sweep` deletes many branches in one call | operator's |
| 9 | BUG-87: what the answer tells the person to do | it names the operator's two ways, `git config --global --add safe.directory <folder>` or taking ownership of the folder; Sounding changes neither ownership nor git configuration | operator's: BUG-143's row says the ownership "is the operator's to fix" |
| 10 | BUG-5 (Organizar: a destination under a folder another account owns), same cause as wave 2 | not reached: on this machine the folders another account owns (`S-1-5-21-1848885711-…-1001`, `Get-Acl` 2026-12-17: `B:\platform`, `B:\platform\inovacc`, `B:\platform\inovacc-shared\specs`, warden's `crates\safe\upstream`) are under `B:\platform`, the operator's workspace, where a proof may not write | session's |
| 11 | BUG-96: where the folder the walk is in comes from | a callback added to `github::disk::discover` (inovacc-shared/github `src/disk/mod.rs:110-148`), that repository's own pull request, delivered first; the walk is not copied into Sounding (`B:\platform\AGENTS.md`: never copy shared code into a product) | session's |
| 12 | BUG-15, BUG-160 (b): which rows a scan removes | only rows under the scanned root whose folder does not exist, and only when the root itself resolves; a folder that exists and cannot be read keeps its row; a root with none left still answers «no git repository at or under» after the removal | session's |
| 13 | The name of this file | `docs/waves/2026-12-17-say-what-is.md`: what the four causes share is an answer that does not match what is on disk or on the remote | session's |

## Work Breakdown

`S` below is the console program the wave's worktree builds: `task build:cli` with `CARGO_TARGET_DIR` set to
`C:\cargo-target\sounding-fix`, copied after each build from `C:\cargo-target\sounding-fix\release\sounding-cli.exe`
to `<scratch>\w<k>\S.exe`, where `<scratch>` is `C:\Users\dyamm\AppData\Local\Temp\claude\s\869848204540\scratchpad`.
The installed `sounding` is never a proof. Each isolated index is named with `SOUNDING_DB`. A proof that writes runs
on data made afresh, once for the Before and again for the After. An expected line is matched as a substring of the
program's line. A `today:` note is what the installed `sounding` (`~/.local/bin/sounding.exe`) answered to a read-only
command while this file was written: a fact about today, not a proof.

### Wave 1: a branch the base holds by content reads as not merged

* **Kind:** fix · **Depends on:** none · **Branch:** `fix/merged-by-content`
* **Done-signal:** on copies of this repository made afresh, `S feature <name> --done` deletes a branch merged by squash and one whose base was rewritten when `origin` holds each tip, keeps with its line one whose remote branch is gone, and leaves the local `main` where it was.
* **Real data:** `git clone --bare B:\platform\inovacc\sounding <scratch>\w1\remote.git`; `git clone <scratch>\w1\remote.git <scratch>\w1\home\inovacc\sounding`; a second clone `<scratch>\w1\other` of the same bare repository; `SOUNDING_DB=<scratch>\w1\index.sqlite` and `S projects --set-home <scratch>\w1\home`. Each feature is made with `S feature <name> --repo inovacc/sounding --kind docs --estimate 1h --owner sounding`, gets its files committed in its worktree and is pushed with `git push -u origin docs/<name>`; the merges are made in `other` with git and pushed to the bare repository. Nothing leaves `<scratch>\w1`.
* **Needs the operator:** nothing to run; decisions 5 and 8 are his, defaults taken.
* **Gate:** - · **Judge:** -

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 1.1 | BUG-109, BUG-139 (c) | `against_base` (`crates/project/src/worktree.rs:1017-1032`) calls a branch merged only by ancestry against `base_ref` (`:98-105`); `done` (`:1443-1453`) and `done_branch_only` (`:1506-1525`) keep every branch it does not call merged. Change: a branch that changes at least one path since its merge base with `base_ref` also counts as merged when `base_ref` holds, for each such path, the blob the branch tip holds (a path absent in both is equal); a branch of empty commits only is judged as today (decision 7). `done` and `done_branch_only` delete such a branch only when its tip is on `origin/<branch>` (`remote_holds`, `crates/project/src/janitor.rs:206-211`); otherwise it stays with the line «la rama <b> ya está en <base_ref> por contenido (squash) y sus commits no están en otro sitio: se queda» (decision 5). Searched `crates` and `shared` for `patch_id`, `patchid`, `cherry`, `squash`: no check of this kind; `crates/git/src/diff.rs:71` (`range_diff`) lists a range's changes for display only | in `worktree.rs`: a branch squash-merged into `origin/main` by another clone and pushed is deleted by `done`; the same branch with its remote branch deleted stays, with the line; a branch of one empty commit stays, as today | `sq-a` with two files in two commits, pushed; in `other`: `git fetch`, `git merge --squash origin/docs/sq-a`, `git commit -m sq-a`, `git push origin main`; then `S feature sq-a --repo inovacc/sounding --done` → `rama docs/sq-a borrada`. Again with `sq-b`, plus `git -C <scratch>\w1\other push origin --delete docs/sq-b` before the call → `ya está en origin/main por contenido (squash)` |
| 1.2 | BUG-118 | `--done` fetches first (`fetch_origin`, `crates/cli/src/workspace.rs:991-1007`; test `done_fetches_origin_before_judging_a_branch_merged_elsewhere`, `:2948`) and then judges by ancestry, so after a forced update of `origin/<base>` the branch reads «tiene N commits que origin/main no tiene». Change: when the value `refs/remotes/origin/<base>` held before, read from its reflog, is not an ancestor of its current value, `done` adds the line «origin/<base> fue reescrito: su punta anterior <id> ya no está en su historia» to `Done` (`crates/project/src/worktree.rs:1359-1367`, printed by `done_lines`, `crates/cli/src/workspace.rs:488-511`), and item 1.1's check judges the branch by content; nothing pulls, merges or moves the local `main` or the base checkout. Searched `crates` for `reflog`: only `refs/stash` (`crates/organize/src/keep.rs:1058-1062`) | in `worktree.rs`: a clone whose `origin/main` was force-updated to a commit with the tree of the merged branch gets the line, the branch deleted when `origin` holds it, and `refs/heads/main` unchanged | `rw-a` with one file, pushed; in `other`: `git merge --ff-only origin/docs/rw-a`, `git push origin main`; `git -C <scratch>\w1\home\inovacc\sounding fetch origin`; in `other`: `git commit --amend --no-edit --date=2026-12-17T12:00:00`, `git push --force origin main`; then `S feature rw-a --repo inovacc/sounding --done` → `origin/main fue reescrito` and `rama docs/rw-a borrada`; `git -C <scratch>\w1\home\inovacc\sounding rev-parse main` → the id it gave before the call |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 1.1 | - | - | - | open |
| 1.2 | - | - | - | open |

**Amendments to wave 1**

| Date | What changed | Why |
|---|---|---|

### Wave 2: what stands in the way of a checkout is not said

* **Kind:** fix · **Depends on:** wave 1 (`crates/project/src/worktree.rs`, `crates/cli/src/workspace.rs`) · **Branch:** `fix/name-checkout-obstacles`
* **Done-signal:** `S worktrees` and `S janitor` name a base checkout that stands apart from its remote with its uncommitted count; `S status B:\platform\inovacc-core\warden` names `crates/safe/upstream` as unreadable instead of counting `crates/safe`; `S feature x --repo B:\platform --kind docs --check` names the folder and its other owner instead of libgit2's words.
* **Real data:** for 2.1, a scratch home made afresh as in wave 1 (`<scratch>\w2\remote.git`, `<scratch>\w2\home\inovacc\sounding`, `<scratch>\w2\other`, `SOUNDING_DB=<scratch>\w2\index.sqlite`), with `main` one local commit ahead (`git commit --allow-empty -m local` in the home clone), two commits pushed from `other`, `git fetch origin` in the home clone, and one untracked file in it (`Set-Content <home clone>\nota.txt x`). For 2.2 and 2.3, read only: `B:\platform\inovacc-core\warden`, whose `crates\safe\upstream` another account owns, and `B:\platform` (same owner, `S-1-5-21-1848885711-…-1001`, `Get-Acl` 2026-12-17), with `SOUNDING_DB=<scratch>\w2\live.sqlite` and `S projects --set-home B:\platform` written only into that index.
* **Needs the operator:** nothing to run; decision 9 is his, default taken.
* **Gate:** - · **Judge:** -

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 2.1 | BUG-141 | `base_lag_line` (`crates/cli/src/workspace.rs:1012-1033`) is printed only by `feature` when it opens one (`:322-328`); `worktrees` (`:1704`, totals at `:1895-1899`) and `janitor` (`:2057`, per repository after `render`, `:2310-2313`) say nothing of the base checkout. Change: both print the same `base:` line, and the base checkout's uncommitted count from `worktree::uncommitted` (`crates/project/src/worktree.rs:637-639`) as «checkout base: N archivos sin commit» when N > 0 | in `workspace.rs`: `worktrees` and `janitor` of a clone whose `main` is 1 ahead of and 2 behind `origin/main`, with 1 untracked file, print both lines; a clean clone equal to its remote prints neither | `S worktrees --repo inovacc/sounding` → `base: main local 1 commits por delante y 2 detrás de origin/main` and `checkout base: 1 archivos sin commit`; `S janitor --repo inovacc/sounding` → the same two lines |
| 2.2 | BUG-143 (b) | `sounding status` reads with libgit2 (`crates/cli/src/lib.rs:2597-2598`, `git::worktree_diff`, `crates/git/src/diff.rs:106`) and counts `crates/safe` as modified because its nested submodule `upstream` belongs to another Windows account; the git count (`crates/project/src/worktree.rs:583-633`, `--ignore-submodules=all`) leaves it out without a word. Change: a submodule git refuses to open for its owner («detected dubious ownership») is named on a line of its own, «no se pudo leer el submódulo <path>: su dueño es otra cuenta de Windows», by `status`, which no longer counts its parent as modified, by item 2.1's base lines, and by `update_base` (`crates/cli/src/workspace.rs:1313-1340`) | in `crates/git`: git's «detected dubious ownership in repository at '<p>'» becomes that line; a submodule whose `.git` cannot be opened (a broken gitfile, since a test cannot change a folder's owner) is named and its parent is not counted | `S status B:\platform\inovacc-core\warden` → `no se pudo leer el submódulo crates/safe/upstream: su dueño es otra cuenta de Windows`, and no line `crates/safe` with counts. today: `1	1	crates/safe` (exit 0) |
| 2.3 | BUG-87 | `main_repository` (`crates/project/src/worktree.rs:27-33`) opens with `Repository::discover`, whose owner check refuses a folder another account owns; libgit2's text goes out unchanged, and every command that resolves a repository through it says the same (`feature`, `worktrees`, `janitor`, `--done`, `--deliver`). Change: an `ErrorCode::Owner` error becomes «<folder> es de otra cuenta de Windows, no de <usuario>: git no la abre. Para usarla: `git config --global --add safe.directory <folder with />`, o tomar la propiedad de la carpeta» (decision 9) | in `worktree.rs`: the message for an `ErrorCode::Owner` error (built with `git2::Error::new`, since a test cannot change a folder's owner) names the folder and both ways | `S feature x --repo B:\platform --kind docs --check` → `B:\platform es de otra cuenta de Windows`. today: «Error: repository path 'B:/platform' is not owned by current user; class=Config (7); code=Owner (-36)» (exit 1) |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 2.1 | - | - | - | open |
| 2.2 | - | - | - | open |
| 2.3 | - | - | - | open |

**Amendments to wave 2**

| Date | What changed | Why |
|---|---|---|

### Wave 3: a long command says nothing while it runs

* **Kind:** fix · **Depends on:** wave 2 (`crates/cli/src/lib.rs`: `Cmd::Status` there; `scan_into`, `Cmd::Plan`, `Cmd::States` here). Item 3.1 also needs a pull request of inovacc-shared/github, delivered first · **Branch:** `fix/long-commands-speak`
* **Done-signal:** `S scan D:\extract-d7z` says on stderr each stage and the folder its walk is in, `S plan` says the projects planned of the total, and `S states` refuses a missing folder, each on an isolated index.
* **Real data:** `D:\extract-d7z` (4 entries on 2026-12-17), read only, scanned into `SOUNDING_DB=<scratch>\w3\d7z.sqlite` made afresh. For 3.2 and 3.3, `SOUNDING_DB=<scratch>\w3\plan.sqlite` filled by `S scan D:\repos\inovacc`, and the plan's destination `<scratch>\w3\dest`, empty. Every Before and After is stopped at 5 minutes, so no run comes near the 20-minute threshold of `AGENTS.md:60`.
* **Needs the operator:** the merge of item 3.1's pull request in inovacc-shared/github: the standing go of `AGENTS.md:69-73` names this repository's pull requests and merges.
* **Gate:** - · **Judge:** -

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 3.1 | BUG-96 | Reproduce, then fix. `scan_into` (`crates/cli/src/lib.rs:857-879`) calls `git::discover` (`crates/git/src/lib.rs:247-252`), which is `github::disk::discover` (inovacc-shared/github `src/disk/mod.rs:110-148`): a walk with no callback, and nothing is printed until the first repository is read (`crates/cli/src/lib.rs:2071-2088`). Change: `scan_into` says on stderr «buscando repositorios en <path>», «<n> repositorios encontrados» and «[i/n] <root>» as each is read (the count `read_many` already hands, `:911-912`); the walk reports each folder it enters through a callback added in inovacc-shared/github (decision 11), and `scan` prints «la búsqueda sigue en <folder> desde hace <s> s» when 10 s pass in one folder. A stall outside the walk (opening the index, reading one repository) is named by the stage line it stops after; what the Before shows decides the rest of the change | in `crates/cli/src/lib.rs`: `scan_into` over a scratch folder with two repositories gives the stage lines in order; in inovacc-shared/github: the callback receives every folder the walk enters | `S scan D:\extract-d7z`, stopped at 5 minutes → stderr `buscando repositorios en D:\extract-d7z` within 1 s, then `repositorios encontrados`, or `la búsqueda sigue en` naming a folder |
| 3.2 | BUG-113 (a) | `plan_with` (`crates/organize/src/plan.rs:366`) plans each project in its loops at `:456` and `:485` and says nothing until it returns; `Cmd::Plan` (`crates/cli/src/lib.rs:2230-2236`) prints only the result. The progress events of `organize::apply` (`crates/organize/src/apply.rs:78-90`) cover applying, not planning. Change: `PlanOptions` (`plan.rs:193-207`) carries a callback called once per project with (planned, total); `plan`, `apply` and `move` print «plan: <planned> de <total> proyectos» on stderr at most once a second, and once at the end | in `plan.rs`: the callback receives (1, N) up to (N, N) for an index of N projects | `S plan --dest <scratch>\w3\dest --json > <scratch>\w3\plan.json` → stderr ends with `plan: <N> de <N> proyectos` and holds earlier counts |
| 3.3 | BUG-22 | Reproduce, then fix. `Cmd::States` (`crates/cli/src/lib.rs:2529-2531`) hands the path's text to `organize::states` (`crates/organize/src/states.rs:56-100`), which filters every index row by prefix and never looks at the disk: a missing folder gets zeros. Change: a folder that does not exist is refused before the index is read, with `scan`'s words for a root it cannot resolve («cannot resolve <path>», `git::GitError::Path`, `crates/git/src/lib.rs:58-63`) | in `crates/cli/src/lib.rs`: `states` of a missing folder fails with «cannot resolve» and reads no row | `S states <scratch>\w3\no-such-folder` → `cannot resolve`, exit 1, in under 5 s. today, real index: «0 indexados, 0 sin poder leer» and every category 0, 14.4 s |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 3.1 | - | - | - | open |
| 3.2 | - | - | - | open |
| 3.3 | - | - | - | open |

**Amendments to wave 3**

| Date | What changed | Why |
|---|---|---|

### Wave 4: the index keeps the rows of repositories that are gone

* **Kind:** fix · **Depends on:** wave 3 (`crates/cli/src/lib.rs`: `scan_into` `:857-879` and `Cmd::Scan` `:2060-2102`) · **Branch:** `fix/prune-gone-repositories`
* **Done-signal:** a scan of a scratch root drops and names the rows of repositories deleted under it, also when none is left, and an intake whose source could not be deleted drops the source's row, so `apply --under` that intake no longer stops on the source.
* **Real data:** made afresh under `<scratch>\w4` with `SOUNDING_DB=<scratch>\w4\index.sqlite`: `git clone B:\platform\inovacc\sounding <scratch>\w4\root\a` and `<scratch>\w4\root\b`, `S scan <scratch>\w4\root`, then `Remove-Item -Recurse -Force <scratch>\w4\root\a` (the scratch copy). For 4.2: `git clone B:\platform\inovacc\sounding <scratch>\w4\src\c`; a holder `Start-Process pwsh -WorkingDirectory <scratch>\w4\src\c -ArgumentList '-NoProfile','-Command','Start-Sleep 900'`, stopped by its id after the proof; `S scan <scratch>\w4\src`; `S intake <scratch>\w4\src\c --dest <scratch>\w4\dest --delete`, whose copy lands under `<scratch>\w4\sounding\dest\intake`.
* **Needs the operator:** nothing.
* **Gate:** - · **Judge:** -

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 4.1 | BUG-15, BUG-160 (b) | `scan_into` (`crates/cli/src/lib.rs:857-879`) adds and updates rows and removes none, apart from a parent taken for a gitdir (`:965-980`); `Cmd::Scan` stops at «no git repository at or under» when the walk finds none (`:2089-2091`). Change: after the walk, the rows under the scanned root whose folder does not exist are removed (`Index::remove_repository`, `crates/index/src/lib.rs:1642`; searched `crates/index` for a removal of unreadable rows: none, one is added beside it), each named on stdout «fuera del índice: <root> (la carpeta ya no está)», before the «no git repository» answer too (decision 12) | in `crates/cli/src/lib.rs`: a scan after one of two repositories was deleted drops its row and keeps the other; a scan of a root left with none drops the rows and still exits 1 with «no git repository» | `S scan <scratch>\w4\root` → `fuera del índice: <scratch>\w4\root\a`; `S repos` lists `<scratch>\w4\root\b` and not `<scratch>\w4\root\a`. Then `Remove-Item -Recurse -Force <scratch>\w4\root\b` and `S scan <scratch>\w4\root` → `fuera del índice: <scratch>\w4\root\b` |
| 4.2 | BUG-160 (a) | `Cmd::Intake` (`crates/cli/src/lib.rs:2333-2372`) indexes the copy where it landed and removes the source's rows only when the outcome is `Moved` (`:2357-2364`); a source that could not be deleted (`Copied`, «copiado», `crates/organize/src/intake.rs:73-75`) keeps its row, and `apply --under` the intake then reads it. Change: with `--delete` and the outcome `Copied`, the source's rows are removed too, with the line «el origen <root> no se pudo borrar y sale del índice: la copia está en <staged>» | in `crates/cli/src/lib.rs`: an intake whose source folder cannot be deleted leaves no row under the source | `S intake <scratch>\w4\src\c --dest <scratch>\w4\dest --delete` → `sale del índice`; `S repos` does not list `<scratch>\w4\src\c`; `S apply --dest <scratch>\w4\dest --under <scratch>\w4\sounding\dest\intake` → no line `is not a git repository` (the row's line) |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 4.1 | - | - | - | open |
| 4.2 | - | - | - | open |

**Amendments to wave 4**

| Date | What changed | Why |
|---|---|---|

## Amendments

| Date | What changed | Why |
|---|---|---|
