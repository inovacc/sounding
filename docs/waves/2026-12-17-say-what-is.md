<!-- waves head=6e7a5ca date=2026-12-17 branch=docs/waves-2026-12-17b -->
# Waves: Sounding's answers match the disk and the remote

* **Repository:** inovacc/sounding · **Base:** main at 6e7a5ca, the commit the registers were read at
* **Status:** sealed 2026-12-17
* **Seats:** gate `task check` by Codex · judge Codex 0.172.0 (`codex_plan.md`) · branches Sounding · review EGM stage 5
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
a rewritten base) when its remote holds its tip, names a base checkout apart from its remote and what another Windows
account owns, says on stderr which stage `scan` and `plan` are in and what `states` finds for a missing folder, and
drops from the index the rows of folders that no longer hold a repository, each shown by the line its proof expects
on real data.

Checked by: the proof of each item in the ledgers below, run with `S` on the data its wave names. Whether that is what
was wanted is the operator's answer: pendiente de confirmación humana.

## Rows in this run

| Row | Register | Item | Acceptance parts |
|---|---|---|---|
| BUG-109 | `docs/BUGS.md:117` | 1.1 | (a) a branch whose change the base holds by content (a squash: "no diff between the branch and the base for the paths it changed") counts as merged, and `--done` ends it instead of «tiene 2 commits que main no tiene: se queda». The sentence's other route, "when its pull request is merged", is not taken (decision 6) |
| BUG-139 | `docs/BUGS.md:160` | 1.1 | (a) the method read from the repository's settings: checkoff, `project::remote::merge_method` (`crates/project/src/remote.rs:192-201`) used at `crates/cli/src/workspace.rs:906-949` (d324de3, PR #115, BUG-154); (b) the line says which method: checkoff, «fusión: … fusionado ({method})» (`workspace.rs:1221`, `:1294`, 019eec5); (c) after a squash the branch counts as merged: item 1.1 for `--done`; the `--deliver --merge` half gets item 1.1's test only, its proof is a part left open (decision 2) |
| BUG-118 | `docs/BUGS.md:140` | 1.2 | (a) `--done` tells a rewritten `origin/<base>` apart and says so; (b) a branch whose content the rewritten base holds is not reported as commits the base lacks; (c) the old history is never pulled or merged back: checkoff, `--done` only fetches and calls `worktree::done` (`crates/cli/src/workspace.rs:244-256`), nothing there pulls or merges; item 1.2's proof keeps `rev-parse main` as a regression check |
| BUG-141 | `docs/BUGS.md:162` | 1.3 | (a) `worktrees` and `janitor` name a base checkout that stands ahead of or behind its remote (`derived`); (b) with its count of uncommitted paths (`derived`). Moving those paths to a branch and setting `main` back stay the operator's acts, as the row says |
| BUG-143 | `docs/BUGS.md:164` | 2.1 | (a) the check agrees with git: built, `update_base` (`crates/cli/src/workspace.rs:1313-1314`) counts with `worktree::uncommitted`, that is `git status --porcelain=v1 --untracked-files=all --ignore-submodules=all` (`crates/project/src/worktree.rs:583-639`, 1809d68), but no proof on real data runs `update_base`: part left open (decision 2); (b) a submodule that cannot be opened is named on a line of its own and not reported as uncommitted work: item 2.1 for `status`; the line in `update_base` gets a test only, its proof is a part left open (decision 2) |
| BUG-87 | `docs/BUGS.md:95` | 2.2 | (a) a `--repo` folder another Windows account owns is named, with that its owner is another account (`derived`); (b) the answer says what to do (`derived`, decision 9) |
| BUG-96 | `docs/BUGS.md:104` | 3.1 | (a) progress on stderr: item 3.1; (b) the walk names the path it is blocked on: item 3.1 names the stage and the scanned folder; the folder inside the walk is a part left open (decision 11); (c) the stall on `D:\extract-d7z` reproduced, then its cause addressed: item 3.1 reproduces it or records it as not reproduced; the fix of its cause is a part left open (decision 11) |
| BUG-113 | `docs/BUGS.md:121` | 3.2 | (a) progress while planning, projects planned of total: item 3.2 for the console program; the window's «Calculando…» is a part left open (decision 3); (b) the cause of the waiting found before any change for speed: part left open (decision 4) |
| BUG-22 | `docs/BUGS.md:30` | 3.3 | (a) `states` answers a missing folder at once instead of walking the index (`derived` from the row's question; what it answers is decision 14); (b) the run past 120 s reproduced, or recorded as not reproduced (reproduce, then fix) |
| BUG-15 | `docs/BUGS.md:25` | 4.1 | (a) a scan drops the index rows under its folder whose repository is gone (`derived`) |
| BUG-160 | `docs/BUGS.md:186` | 4.1, 4.2 | (a) a copied-but-not-deleted intake drops the source's row too (4.2); (b) a scan of a root with no repository prunes the rows under it, the now-empty folder of the row included (4.1) |

## Not in this run

Open rows at 6e7a5ca: `docs/BUGS.md` 157 + `docs/BACKLOG.md` 83 + issues 1 = 241.
Filed in this branch: 7 (BUG-172; B-87 to B-92, the work only stalled pull requests #33, #70, #71, #72, #75 and #76 hold). 241 + 7 = 248.
In this run 11 · in an undelivered wave of an earlier file 0 · excluded below 46 · not reached 191.
11 + 0 + 46 + 191 = 248.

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
| #1 | no acceptance | three links, nothing to check |
| BUG-139 (c), the `--deliver --merge` half | part left open | its proof merges a pull request on GitHub (decision 2); item 1.1 keeps its test with `FakeForge` (`crates/cli/src/workspace.rs:2834`) |
| BUG-143 (a), its proof; (b), the line in `update_base` | part left open | `update_base` (`crates/cli/src/workspace.rs:1313-1340`) runs only under `--deliver --merge` or `land --apply` (decision 2); item 2.1 keeps its test |
| BUG-96 (b), the folder inside the walk; (c), the fix of the stall's cause | part left open | decision 11: decided by what item 3.1's Before shows; a callback in inovacc-shared/github and the pin at `.github/workflows/release.yml:56` would be a later file's wave |
| BUG-113 (a), the window's «Calculando…»; (b) | part left open | decision 3 (the window is driven only by Motus, `S` is the console program); decision 4 (speed waits for a measurement) |

Not reached (191): every other open row: 42 open `BUG-` rows, the 59 built rows whose proof is owed, BUG-172 (filed in
this branch, 92e95e0; its proof needs `--deliver --merge`, decision 2) and 89 backlog rows. B-68 is among them: its
`install:cli` keeps `sounding.prev.exe` (`Taskfile.yml:61-64`) and no task puts it back, demand no wave here takes.
Decisions 1 to 4 and 10 say why the larger causes wait. B-87 to B-92 (filed in this branch) are demand (class 4).
`git show 6e7a5ca:docs/BUGS.md` and `git show 6e7a5ca:docs/BACKLOG.md` hold them.

## Decisions taken by default

| # | Decision | Default taken | Whose it is |
|---|---|---|---|
| 1 | The sessions cause (`crates/cli/src/sessions.rs`: BUG-38, 42, 44, 54, 55, 79, 147 open; 37, 39, 41, 58, 59, 60, 137 built), the largest | not reached: every proof of `sessions open` starts claude with `--remote-control <name>` (`crates/cli/src/sessions.rs:313`), which registers a session on the operator's claude.ai account. Decision 1 of `docs/waves/2026-12-17-waves.md` stands | operator's: the standing go (`AGENTS.md:69-73`) covers pull requests, merges and local installs only |
| 2 | Rows whose proof needs a write on GitHub | not in this run: BUG-126 and BUG-142 (`janitor --remote --apply` acts on GitHub and has no listing-only mode, `crates/cli/src/lib.rs:303-311`, `:1947-1954`); BUG-172 (`--deliver --merge` merges, then judges, `crates/cli/src/workspace.rs:1214-1225`); BUG-144, whose part (a) is BUG-166's change (PR #129, built) and whose part (b) sits in the same `--remote` handling (`lib.rs:1947-1958`). BUG-139 (a), (b) are checked off inside their row; BUG-143 (a) is built and its proof left open; BUG-139 (c) and BUG-143 (b) leave their `--deliver --merge` half open | session's, from the calling session's rule for this run: no GitHub writes, no claude.ai registration |
| 3 | The window and Lumi | not reached: BUG-1 (the count in the window), 102, 104, 105, 106, 107, 110, and the window's part of BUG-113 (a); their proofs need the window driven by Motus, and `S` is the console program | session's |
| 4 | Speed | BUG-13 (a, b), BUG-20, BUG-23 and BUG-113 (b) wait for a measurement first (`~/.claude/docs/RUST_RULES.md` R7); progress lines are not a speed change. BUG-13 (c), planning only the projects with a copy under a folder, is `--under` (`crates/organize/src/plan.rs:199-202`, 77a3a58) | session's; R7 is the operator's rule |
| 5 | BUG-109: when a branch the base holds by content is deleted | `--done` deletes it only when `origin/<branch>` holds its tip (`Feature::pushed` in `done`, `janitor::on_remote` in `done_branch_only`); otherwise it stays, with a line saying its content is in the base. `--deliver --merge` ends the worktree before it deletes the remote branch (`crates/cli/src/workspace.rs:1223` and `:1225` swap), so `origin/<branch>` still holds the tip when the branch is judged. A plain `--done` after GitHub deleted the branch (`fetch --prune`, `:997-998`; `delete_branch_on_merge`, `docs/BUGS.md:160`) keeps it with its line. Two ways the operator may choose instead: keep the tip under a local `archive/<name>` ref, then delete (as `tag_then_delete` does on GitHub, `crates/cli/src/remote.rs:316-334`; the janitor keeps `archive/` names, `crates/project/src/janitor.rs:1061`); or count `refs/pull/*/head` from `git ls-remote origin` as holding the tip. `AGENTS.md:103-107` ("Nothing either removes is held nowhere else") stays as written | operator's; default taken by the calling session |
| 6 | BUG-109's other route, "when its pull request is merged" | not taken: the content route covers a squash with no GitHub read inside `--done`, and proving the pull-request route needs a merged pull request | session's |
| 7 | A branch that changes no path (only empty commits, such as the done-signal commit a feature starts with) | judged by ancestry only, as today; never "merged by content" | session's |
| 8 | Where the content check is called | only from `done` and `done_branch_only`, when ancestry does not already call the branch merged. `against_base` (`crates/project/src/worktree.rs:1017-1032`) stays ancestry-only, so `Feature.merged` (`:1055-1057`), `finished` and `delivered` (`:150-168`), the janitor's removal and lock (`crates/project/src/janitor.rs:1119-1135`), `--sweep` and `land --apply` read as today, and `list` reads no extra trees per worktree | operator's; default taken by the calling session |
| 9 | BUG-87: what the answer tells the person to do | it names the operator's two ways, `git config --global --add safe.directory <folder>` or taking ownership of the folder; Sounding changes neither ownership nor git configuration | operator's: BUG-143's row says the ownership "is the operator's to fix" |
| 10 | BUG-5 (Organizar: a destination under a folder another account owns), same cause as wave 2 | not reached: on this machine the folders another account owns (`S-1-5-21-1848885711-…-1001`, `Get-Acl` 2026-12-17: `B:\platform`, `B:\platform\inovacc`, `B:\platform\inovacc-shared\specs`, warden's `crates\safe\upstream`) are under `B:\platform`, the operator's workspace, where a proof may not write | session's |
| 11 | BUG-96: how far this file goes | item 3.1 reproduces the stall and says each stage inside Sounding, with a timer line while the walk runs; nothing in inovacc-shared/github changes here. Only when the Before shows the stall inside the walk does a later file add a callback to `github::disk::discover` (inovacc-shared/github `src/disk/mod.rs:110-148`), delivered first in that repository, and move the pin at `.github/workflows/release.yml:56` (`AGENTS.md:60-63`); the walk is not copied into Sounding (`B:\platform\AGENTS.md`) | session's; default taken by the calling session |
| 12 | BUG-15, BUG-160 (b): which rows a scan removes | only rows under the scanned root, and only when the root itself resolves, whose folder does not exist or no longer holds a Git tree (`organize::place::holds_git_tree`, `crates/organize/src/place.rs:23-28`, the test `plan_with` already uses, `crates/organize/src/plan.rs:371-375`); a folder that holds a `.git` and cannot be read keeps its row; a root with none left still answers «no git repository at or under» after the removal. One function does it for `scan`, `intake --delete` and the window's «añadir carpeta»; the window's call is built and tested in item 4.1, its proof on real data owed under decision 3 | session's; default taken by the calling session |
| 13 | The name of this file | `docs/waves/2026-12-17-say-what-is.md`: what the four causes share is an answer that does not match what is on disk or on the remote | session's |
| 14 | BUG-22: what `states` answers for a missing folder | «la carpeta no existe: <path>; <N> filas del índice bajo ella», exit 1, so the rows the index still holds under it are not hidden (`organize::states` filters by prefix, `crates/organize/src/states.rs:88`; BUG-15's rows are such rows). The row's other option, refusing with `scan`'s «cannot resolve» (`crates/git/src/lib.rs:58-63`), says nothing of those rows | operator's: the row asks it (`docs/BUGS.md:30`) |

## Work Breakdown

`S` below is the console program the wave's worktree builds: `task build:cli` with `CARGO_TARGET_DIR` set to
`C:\cargo-target\sounding-fix`, copied after each build from `C:\cargo-target\sounding-fix\release\sounding-cli.exe`
to `<scratch>\w<k>\S.exe`, where `<scratch>` is `C:\Users\dyamm\AppData\Local\Temp\claude\s\869848204540\scratchpad`.
The installed `sounding` is never a proof. Each isolated index is named with `SOUNDING_DB`. A proof that writes runs
on data made afresh, once for the Before and again for the After. An expected line is matched as a substring of the
program's line. A `today:` note is what the installed `sounding` (`~/.local/bin/sounding.exe`) answered to a read-only
command while this file was written: a fact about today, not a proof.

### Wave 1: a branch and its base are read against the remote by ancestry only

* **Kind:** fix · **Depends on:** none · **Branch:** `fix/branch-and-base-against-remote`
* **Done-signal:** on copies of this repository made afresh, `S feature <name> --done` deletes a branch merged by squash and one whose base was rewritten when `origin` holds each tip, keeps with its line one whose remote branch is gone, and leaves the local `main` where it was; `S worktrees` and `S janitor` name a base checkout apart from its remote with its uncommitted count.
* **Real data:** for 1.1 and 1.2, `git clone --bare B:\platform\inovacc\sounding <scratch>\w1\remote.git`; `git clone <scratch>\w1\remote.git <scratch>\w1\home\inovacc\sounding`; a second clone `<scratch>\w1\other` of the same bare repository; `SOUNDING_DB=<scratch>\w1\index.sqlite` and `S projects --set-home <scratch>\w1\home`. Each feature is made with `S feature <name> --repo inovacc/sounding --kind docs --estimate 1h --owner sounding`, gets its files committed in its worktree and is pushed with `git push -u origin docs/<name>`; the merges and the rewrite are made in `other` with git and pushed to the bare repository. For 1.3, the same three clones made afresh under `<scratch>\w1b` (`SOUNDING_DB=<scratch>\w1b\index.sqlite`), with one feature made as above so `janitor` lists the repository, `main` one local commit ahead (`git commit --allow-empty -m local` in the home clone), two commits pushed from `other`, `git fetch origin` in the home clone, and one untracked file in it (`Set-Content <home clone>\nota.txt x`). Nothing leaves `<scratch>\w1` and `<scratch>\w1b`.
* **Needs the operator:** nothing to run; decisions 5 and 8 are his, defaults taken.
* **Gate:** - · **Judge:** -

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 1.1 | BUG-109, BUG-139 (c) | `against_base` (`crates/project/src/worktree.rs:1017-1032`) calls a branch merged only by ancestry against `base_ref` (`:98-105`); `done` (`:1443-1453`) and `done_branch_only` (`:1506-1525`) keep every branch it does not call merged. Change (decisions 5, 7, 8): a new check, called only from `done` and `done_branch_only` when ancestry does not call the branch merged, finds the branch held by content when it changes at least one path since its merge base with `base_ref`, libgit2's in-memory `merge_commits(base, tip)` gives no conflicts, and the merged tree equals the base's tree (a later commit of the base on the same file does not undo it); `against_base` stays as it is. Such a branch is deleted only when `origin/<branch>` holds its tip (`f.pushed` in `done`; `crate::janitor::on_remote`, `crates/project/src/janitor.rs:215-222`, in `done_branch_only`); otherwise it stays with the line «la rama <b> ya está en <base_ref> por contenido (squash) y origin ya no tiene su punta: se queda». `deliver` calls `worktree::done` before `delete_remote_branch` (`crates/cli/src/workspace.rs:1223`, `:1225` swapped). Searched `crates` and `shared` for `patch_id`, `patchid`, `cherry`, `squash`: no check of this kind; `crates/git/src/diff.rs:71` (`range_diff`) lists a range's changes for display only. Two tests already pin the ancestry judgement against `base_ref` that this item keeps: `done_keeps_a_branch_merged_only_into_the_local_base_when_origin_base_exists` (`worktree.rs:2290`: `base_ref` is `origin/main`, so a branch merged only into the local `main` stays, BUG-91 b) and `done_deletes_a_branch_merged_into_the_local_base_when_there_is_no_origin` (`:2368`: with no `origin`, `base_ref` is the local `main`). The content check judges against the same `base_ref` and only for a branch ancestry does not call merged, so both stay unchanged and must still pass; neither is a content check | in `worktree.rs`: a branch squash-merged into `origin/main` by another clone and pushed is deleted by `done`; the same with a later commit of `main` on the same file is still deleted; the same branch with its remote branch deleted stays, with the line; a branch of one empty commit stays, as today. In `workspace.rs`: a `deliver` with `FakeForge` (`:2834`) and the squash already pushed to the scratch remote judges the branch before it deletes `origin/<branch>` | `sq-a` with two files in two commits, pushed; in `other`: `git fetch`, `git merge --squash origin/docs/sq-a`, `git commit -m sq-a`, a further commit to one of the two files, `git push origin main`; then `S feature sq-a --repo inovacc/sounding --done` → `rama docs/sq-a borrada`. Again with `sq-b`, plus `git -C <scratch>\w1\other push origin --delete docs/sq-b` before the call → `ya está en origin/main por contenido (squash)` |
| 1.2 | BUG-118 | `--done` fetches first (`fetch_origin`, `crates/cli/src/workspace.rs:991-1007`, with `--prune`; test `done_fetches_origin_before_judging_a_branch_merged_elsewhere`, `:2948`) and then judges by ancestry, so after a forced update of `origin/<base>` the branch reads «tiene N commits que origin/main no tiene». Change: the `--done` path (`:244-256`) reads `refs/remotes/origin/<base>` before `fetch_origin` and, when that id is not an ancestor of the value after it, prints «origin/<base> fue reescrito: su punta anterior <id> ya no está en su historia» with the `done_lines` (`:488-511`); for part (b), item 1.1's check then takes its ancestor from the earlier id, `merge_base(tip, <earlier id>)`, not from the rewritten base, and runs the merge test against the rewritten one: libgit2's `merge_trees(<ancestor tree>, <tree of the rewritten origin/<base>>, <tip tree>)` gives no conflicts and its tree equals the rewritten `origin/<base>`'s tree, so a branch the rewritten base holds is found held (the earlier id's objects stay in the clone after the fetch); nothing pulls, merges or moves the local `main` or the base checkout | in `workspace.rs`: a clone whose `origin/main` was force-updated to a rewrite that drops a file gets the line, the branch deleted when `origin` holds it, and `refs/heads/main` unchanged | `rw-a` with one file, pushed; in `other`: `git fetch origin`, `git merge --ff-only origin/docs/rw-a`, `git push origin main`; `git -C <scratch>\w1\home\inovacc\sounding fetch origin`; in `other`: `git filter-branch -f --index-filter 'git rm --cached --ignore-unmatch README.md' -- HEAD~3..main`, `git push --force origin main`; then `S feature rw-a --repo inovacc/sounding --done` → `origin/main fue reescrito` and `rama docs/rw-a borrada`; `git -C <scratch>\w1\home\inovacc\sounding rev-parse main` → the id it gave before the call |
| 1.3 | BUG-141 | `base_lag_line` (`crates/cli/src/workspace.rs:1012-1033`) is printed only by `feature` when it opens one (`:322-328`); `worktrees` (`:1704`, totals at `:1895-1899`) and `janitor` (`:2057`, per repository after `render`, `:2310-2313`) say nothing of the base checkout; `janitor --sync-main` words a diverged `main` (`crates/project/src/janitor.rs:844-852`) and a dirty one (`:864-870`) only when it refuses. Change: both print `base_lag_line`'s line, and the base checkout's uncommitted count from `worktree::uncommitted` (`crates/project/src/worktree.rs:637-639`) as «checkout base: N archivos sin commit» when N > 0, for each repository they list. Under `--all`, a repository they skip for having no worktree and no branch (`workspace.rs:1837-1838`, `:2300`) stays skipped, so its base is not read | in `workspace.rs`: `worktrees` and `janitor` of a clone whose `main` is 1 ahead of and 2 behind `origin/main`, with 1 untracked file, print both lines; a clean clone equal to its remote prints neither | `S worktrees --repo inovacc/sounding` → `base: main local 1 commits por delante y 2 detrás de origin/main` and `checkout base: 1 archivos sin commit`; `S janitor --repo inovacc/sounding` → the same two lines |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 1.1 | `S-before` (a2f1dc0 + this branch's empty commit): `sq-a` → «la rama docs/sq-a tiene 2 commits que origin/main no tiene: se queda»; `sq-b` (remote branch deleted) → «la rama docs/sq-b tiene 2 commits que origin/main no tiene: se queda» | `crates/project/src/worktree.rs:2538`, `:2553`, `:2566`, `:2586`; `crates/cli/src/workspace.rs:3496` · yes for `:2553`, `:2566` and `:3496` (`:2538` not seen failing: outside the filter run before the change; `:2586` passes before and after, as specified) | `S` at 7b14add on fresh copies: `sq-a` → «inovacc_sounding_sq-a: carpeta quitada, rama docs/sq-a borrada»; `sq-b` → «la rama docs/sq-b ya está en origin/main por contenido (squash) y origin ya no tiene su punta: se queda» | proven |
| 1.2 | «la rama docs/rw-a tiene 3 commits que origin/main no tiene: se queda»; no line about the rewrite; `rev-parse main` a2f1dc0 before and after | `crates/cli/src/workspace.rs:3524` · yes (failed on the «fue reescrito» assertion) | `S` at 7b14add: «origin/main fue reescrito: su punta anterior 633ac25 ya no está en su historia»; «inovacc_sounding_rw-a: carpeta quitada, rama docs/rw-a borrada»; `rev-parse main` a2f1dc0 before and after | proven |
| 1.3 | `worktrees` → only «inovacc_sounding_lag … abierto limpio ya en la base»; `janitor` → «base main ramas 2 … 2 a tener en cuenta»; neither names `main` 1 ahead and 2 behind (`git status -sb`: «[ahead 1, behind 2]») nor `nota.txt` | `crates/cli/src/workspace.rs:3611` · yes (`worktrees` printed only the header and the worktree row) | `S` at 7b14add, fresh `w1b`: `worktrees` and `janitor` each → «base: main local 1 commits por delante y 2 detrás de origin/main: no se usa como inicio» and «checkout base: 1 archivos sin commit» | proven |

**Amendments to wave 1**

| Date | What changed | Why |
|---|---|---|
| 2026-12-17 | 1.1's check (`held_by_content`, `crates/project/src/worktree.rs:1041`) is `merge_trees(<ancestor seeded with the branch's version of each path it added that the base also holds>, base tree, tip tree)`, no conflicts and a result equal to the base tree, instead of `merge_commits(base, tip)` | `merge_commits` reads a path the branch added and the base later changed as an add/add conflict, so the item's own second test and its `sq-a` proof (a later commit to one of the two files) could not pass. A path the base lacks is not seeded and shows up as a difference. Cost: a branch that adds a file the base already holds with other content reads as held; it is deleted only when `origin` holds its tip, so the tip stays on the remote |

### Wave 2: what another Windows account owns is not named

* **Kind:** fix · **Depends on:** wave 1 (`crates/project/src/worktree.rs`) · **Branch:** `fix/name-other-owner`
* **Done-signal:** `S status B:\platform\inovacc-core\warden` names `crates/safe/upstream` as unreadable instead of counting `crates/safe`, or the Before records that the ownership is not the cause; `S feature x --repo B:\platform --kind docs --check` names the folder and its other owner instead of libgit2's words.
* **Real data:** read only: `B:\platform\inovacc-core\warden`, whose `crates\safe\upstream` another account owns, and `B:\platform` (same owner, `S-1-5-21-1848885711-…-1001`, `Get-Acl` 2026-12-17), with `SOUNDING_DB=<scratch>\w2\live.sqlite` and `S projects --set-home B:\platform` written only into that index.
* **Needs the operator:** nothing to run; decision 9 is his, default taken.
* **Gate:** - · **Judge:** -

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 2.1 | BUG-143 (b) | Reproduce, then fix: the row's ownership cause is "Not falsified" (`docs/BUGS.md:164`). `sounding status` reads with libgit2 (`crates/cli/src/lib.rs:2597-2598`, `git::worktree_diff`, `crates/git/src/diff.rs:106-123`), which never runs git, so git's «detected dubious ownership» never reaches it; `crates/git` turns owner validation off only while it opens a repository (`crates/git/src/lib.rs:26-51`, `:284-298`), and that guard is gone when the diff walks the submodules (`diff.rs:136`). `worktree_diff` also counts every delta, where `dirty_count` drops a submodule at its recorded commit with only its own changes (`carried`, `diff.rs:154`, `:158-167`). First, falsify: hold the owner guard through `worktree_diff` and see whether `crates/safe` stops being counted (the edit reverted after). Change: `worktree_diff` applies `carried` as `dirty_count` does, and each submodule (nested ones too, through `repo.submodules()`) whose open fails with `ErrorCode::Owner` is named by `status` on a line of its own, «no se pudo leer el submódulo <path>: su dueño es otra cuenta de Windows»; `update_base` names it the same way (test only, decision 2) | in `crates/git`: a submodule at its recorded commit with a change of its own inside is not counted by `worktree_diff`; the line built for an `ErrorCode::Owner` error (`git2::Error::new`, since a test cannot change a folder's owner) names the submodule's path | Before: `S status B:\platform\inovacc-core\warden` → `1	1	crates/safe`, and the falsification's result written down. After: `S status B:\platform\inovacc-core\warden` → `no se pudo leer el submódulo crates/safe/upstream: su dueño es otra cuenta de Windows`, and no line `crates/safe` with counts; or, when the falsification shows another cause, the Before records it and the item is reworded in this wave's amendments. today: `1	1	crates/safe` (exit 0) |
| 2.2 | BUG-87 | `main_repository` (`crates/project/src/worktree.rs:27-33`) opens with `Repository::discover`, whose owner check refuses a folder another account owns; libgit2's text goes out unchanged, and every command that resolves a repository through it says the same (`feature`, `worktrees`, `janitor`, `--done`, `--deliver`). Unlike `scan`, which only reads and turns the check off while it opens (`crates/git/src/lib.rs:26-29`, `:275-298`), these commands then run git itself (`git_in`, `crates/cli/src/workspace.rs:973-986`; `crates/project/src/worktree.rs:585-596`), and git refuses such a folder on its own: turning the check off here would only move the refusal into git's words later. Change: an `ErrorCode::Owner` error becomes «<folder> es de otra cuenta de Windows, no de <usuario>: git no la abre. Para usarla: `git config --global --add safe.directory <folder with />`, o tomar la propiedad de la carpeta» (decision 9) | in `worktree.rs`: the message for an `ErrorCode::Owner` error (built with `git2::Error::new`, since a test cannot change a folder's owner) names the folder and both ways | `S feature x --repo B:\platform --kind docs --check` → `B:\platform es de otra cuenta de Windows`. today: «Error: repository path 'B:/platform' is not owned by current user; class=Config (7); code=Owner (-36)» (exit 1) |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 2.1 | - | - | - | open |
| 2.2 | - | - | - | open |

**Amendments to wave 2**

| Date | What changed | Why |
|---|---|---|

### Wave 3: a long command says nothing while it runs

* **Kind:** fix · **Depends on:** wave 2 (`crates/cli/src/lib.rs`: `Cmd::Status` there; `scan_into`, `Cmd::Scan`, `Cmd::Plan`, `Cmd::States` here) · **Branch:** `fix/long-commands-speak`
* **Done-signal:** `S scan D:\extract-d7z` says on stderr each stage it reaches and, while the search runs, how long it has run, ending with the stall reproduced and named or recorded as not reproduced; `S plan` says each stage and the projects planned of the total; `S states` of a missing folder says so at once, each on an isolated index.
* **Real data:** `D:\extract-d7z` (4 entries on 2026-12-17), read only, scanned into `SOUNDING_DB=<scratch>\w3\d7z.sqlite` made afresh. For 3.2 and 3.3, `SOUNDING_DB=<scratch>\w3\plan.sqlite` filled by `S scan D:\repos\inovacc`, and the plan's destination `<scratch>\w3\dest`, empty. Every Before and After is stopped at 5 minutes, so no run comes near the 20-minute threshold of `AGENTS.md:60`.
* **Needs the operator:** nothing to run; decision 14 is his, default taken.
* **Gate:** - · **Judge:** -

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 3.1 | BUG-96 (a), (b) the stage, (c) the reproduction | Reproduce, then fix, inside Sounding only (decision 11). `scan_into` (`crates/cli/src/lib.rs:857-879`) calls `git::discover` (`:864`; `crates/git/src/lib.rs:247-252`, which is `github::disk::discover`, a walk with no callback) and reports each repository through `RepoEvent` (`lib.rs:832-838`), printed by `Cmd::Scan` (`:2071-2088`) only once a repository is read; `sounding new`'s indexer passes a callback that prints nothing (`crates/cli/src/newproject.rs:457`). Change: `RepoEvent` gains the stages, `Searching(<path>)` before `git::discover`, `Found(<n>)` after it, and `Reading(<i>, <n>, <root>)` from the count `read_many` already hands (`:911-912`); `Cmd::Scan` prints them on stderr as «buscando repositorios en <path>», «<n> repositorios encontrados», «[i/n] <root>», and while no `Found` has come a timer prints «la búsqueda sigue en <path> desde hace <s> s» every 10 s: one function in `crates/cli/src/lib.rs` that takes the interval, a writer and a stop signal, started by `Cmd::Scan` at `Searching` and stopped at `Found`. A stall after another stage (opening the index, reading one repository) is named by the last stage line | in `crates/cli/src/lib.rs`: `scan_into` over a scratch folder with two repositories hands `Searching`, `Found(2)`, then two `Reading` events, in that order; the timer, given a 50 ms interval and a stop sent only after 300 ms (a walk that blocks), writes at least one «la búsqueda sigue en» line before the stop and none after it, and writes none when the stop comes before the first interval, so a missing timer fails the test | `S scan D:\extract-d7z`, stopped at 5 minutes → stderr `buscando repositorios en D:\extract-d7z` within 1 s, then one outcome written into the ledger: `repositorios encontrados` (the stall not reproduced: recorded so, part (c)'s fix stays open), or `la búsqueda sigue en D:\extract-d7z` (reproduced inside the walk: decision 11's later wave), or a later stage line followed by nothing (reproduced outside the walk: named by that stage) |
| 3.2 | BUG-113 (a), the console program | `plan_with` (`crates/organize/src/plan.rs:366`) says nothing until it returns, and BUG-113's 830 s were not measured by stage: before its per-project loop (`:485-487`) it checks every row's folder on disk (`exists` and `holds_git_tree`, `:371-375`) and reads histories in `group_min` (`:449-451`); `Cmd::Plan` (`crates/cli/src/lib.rs:2230-2236`) prints only the result. `PlanOptions` derives `Debug, Clone` and is rebuilt at `:378-387`, so it carries no callback; `organize::apply` passes its events as a separate parameter (`crates/organize/src/apply.rs:78-90`). Change: a new `plan_with_progress(index, dest, opts, progress)` that `plan_with` calls with a callback doing nothing; it reports a stage before each step («plan: comprobando <n> carpetas», «plan: leyendo historias», «plan: planificando <total> proyectos») and then (planned, total) once per project; `plan`, `apply` and `move` print «plan: <planned> de <total> proyectos» on stderr at most once a second, and once at the end | in `plan.rs`: the callback receives the three stages in order, then (1, N) up to (N, N) for an index of N projects | `S plan --dest <scratch>\w3\dest --json > <scratch>\w3\plan.json` → stderr's first line `plan: comprobando` within 5 s, and stderr ends with `plan: <N> de <N> proyectos` |
| 3.3 | BUG-22 | Reproduce, then fix. `Cmd::States` (`crates/cli/src/lib.rs:2529-2531`) hands the path's text to `organize::states` (`crates/organize/src/states.rs:56-100`), which filters every index row by prefix (`:88`) and never looks at the disk: a missing folder gets zeros. Change (decision 14): a folder that does not exist is answered before any category is computed, «la carpeta no existe: <path>; <N> filas del índice bajo ella», exit 1, `N` counted with the same prefix test | in `crates/cli/src/lib.rs`: `states` of a missing folder with one index row under it answers that line with `1` and exit 1 | `S states <scratch>\w3\no-such-folder` → `la carpeta no existe`, exit 1, in under 5 s. today, real index: «0 indexados, 0 sin poder leer» and every category 0, 14.4 s |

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

* **Kind:** fix · **Depends on:** wave 3 (`crates/cli/src/lib.rs`: `scan_into` `:857-879`, `RepoEvent` `:832-838` and `Cmd::Scan` `:2060-2102`); also changes `crates/app/src/organize_tools.rs`, which no earlier wave of this file touches · **Branch:** `fix/prune-gone-repositories`
* **Done-signal:** a scan of a scratch root drops and names the rows of folders emptied under it, also when none is left, and an intake whose source folder could not be removed drops the source's row once the folder holds no repository, so `apply --under` that intake no longer stops on the source.
* **Real data:** made afresh under `<scratch>\w4` with `SOUNDING_DB=<scratch>\w4\index.sqlite`: `git clone B:\platform\inovacc\sounding <scratch>\w4\root\a` and `<scratch>\w4\root\b`, `S scan <scratch>\w4\root`, then the contents of `<scratch>\w4\root\a` removed and the folder left in place (`Get-ChildItem -Force <scratch>\w4\root\a | Remove-Item -Recurse -Force`), as BUG-160's folder was. For 4.2: `git clone B:\platform\inovacc\sounding <scratch>\w4\src\c`; a holder `Start-Process pwsh -WorkingDirectory <scratch>\w4\src\c -ArgumentList '-NoProfile','-Command','Start-Sleep 900'`, stopped by its id after the proof; `S scan <scratch>\w4\src`; `S intake <scratch>\w4\src\c --dest <scratch>\w4\dest --delete`, whose copy lands under `<scratch>\w4\sounding\dest\intake`.
* **Needs the operator:** nothing.
* **Gate:** - · **Judge:** -

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 4.1 | BUG-15, BUG-160 (b) | `scan_into` (`crates/cli/src/lib.rs:857-879`) adds and updates rows and removes none, apart from a parent taken for a gitdir (`:965-980`); `Cmd::Scan` stops at «no git repository at or under» when the walk finds none (`:2089-2091`); the window's «añadir carpeta» does not call `scan_into` but `discover_roots`, `read_many` and `store_read` (`crates/app/src/organize_tools.rs:35-68`). Change (decision 12): one public `cli::prune_gone_under(idx, root) -> Vec<String>` removes the rows under `root` (the prefix test of `:2358-2361`) whose folder does not exist or no longer holds a Git tree (`organize::place::holds_git_tree`, `crates/organize/src/place.rs:23-28`), with `Index::remove_repository` (`crates/index/src/lib.rs:1642`), and returns their roots; `scan_into` calls it after the walk and hands each as a new `RepoEvent::Pruned`, printed by `Cmd::Scan` as «fuera del índice: <root> (ya no hay un repositorio en la carpeta)», before the «no git repository» answer too; `add_folder` (`crates/app/src/organize_tools.rs:35-68`) calls it after `read_many` and adds the removed roots to its answer and its activity: built in this item with its test, its proof on real data owed under decision 3 (the window is driven only by Motus; neither BUG-15 nor BUG-160 asks for the window, so no part is left open) | in `crates/cli/src/lib.rs`: a scan after one of two repositories was emptied drops its row and keeps the other; a scan of a root left with none drops the rows and still exits 1 with «no git repository»; a folder whose `.git` is present keeps its row. In `crates/app/src/organize_tools.rs`: `add_folder` on a scratch index and folder whose repository was emptied returns the removed root and leaves no row for it | `S scan <scratch>\w4\root` → `fuera del índice: <scratch>\w4\root\a`; `S repos` lists `<scratch>\w4\root\b` and not `<scratch>\w4\root\a`. Then the contents of `<scratch>\w4\root\b` removed the same way and `S scan <scratch>\w4\root` → `fuera del índice: <scratch>\w4\root\b` and `no git repository` |
| 4.2 | BUG-160 (a) | `Cmd::Intake` (`crates/cli/src/lib.rs:2333-2372`) indexes the copy where it landed and removes the source's rows only when the outcome is `Moved` (`:2357-2364`); a source that could not be removed (`Copied`, «copiado», `crates/organize/src/intake.rs:73-75`) keeps its row, and `apply --under` the intake then reads it. `remove_tree` can fail before or after it reaches `.git` (`intake.rs:312-317`). Change: with `--delete` and the outcome `Copied`, `Cmd::Intake` runs item 4.1's `prune_gone_under` on the source, so its row goes when the folder no longer holds a repository and stays when it still does, each named by 4.1's line | in `crates/cli/src/lib.rs`: an intake whose source folder could not be removed but was emptied leaves no row under the source; one whose `.git` is still there keeps its row | `S intake <scratch>\w4\src\c --dest <scratch>\w4\dest --delete` → `fuera del índice: <scratch>\w4\src\c`; `S repos` does not list `<scratch>\w4\src\c`; `S apply --dest <scratch>\w4\dest --under <scratch>\w4\sounding\dest\intake` → no line `is not a git repository` (the row's line) |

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
