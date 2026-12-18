<!-- waves head=acf445e date=2026-12-18 branch=docs/waves-2026-12-18 -->
# Waves: Sounding judges what is there now

* **Repository:** inovacc/sounding · **Base:** main at acf445e, the commit the registers were read at
* **Status:** draft
* **Seats:** gate `task check` by Codex when its sandbox can run it, else by the session (self-verified, same-model) · judge Codex 0.172.0 (`codex_plan.md`) · branches Sounding · review EGM stage 5
* **Register reading:** `docs/BUGS.md` at acf445e: 169 rows, read by their words as
  `docs/waves/2026-12-17-say-what-is.md:7-19` read them. Closed (11): BUG-56, 61, 69, 115, 116, 119, 120, 121, 122, 124,
  125. Verdict owed (42): that file's 35, plus BUG-15, 22, 87, 109, 118, 141 and 160, whose items read `proven` or
  `already built` in its ledgers. Built, proof owed (59): BUG-2, 3, 4, 6, 8, 12, 14, 24 to 37, 39, 40, 41, 43, 45, 46,
  49, 53, 57 to 60, 62, 76, 78, 103, 114, 117, 127, 136, 137, 149, 151, 152, 154 to 159, 161, 163 to 168, 170. Open
  (57): every other. BUG-96, 113, 139 and 143 stay open for a part that file left open; BUG-136 (a) is open and its
  row is in the built class. The `REL-` rows are not counted. `docs/BACKLOG.md` at acf445e: 91 rows; closed 2 (B-10,
  B-11), open 89. Issues: #1 open. No `docs/ROADMAP.md`. Repairs made in this branch: `AGENTS.md:54-57` and B-68
  said the install keeps no previous copy; since ffaffe6 `install:cli` keeps it as `sounding.prev.exe`
  (`Taskfile.yml:61-64`), and no task puts it back.

## Goal

On this machine, Sounding's answers about branches, worktrees and copies are judged against the remote and the disk as
they are when it answers. `feature` names an unknown kind, whose open worktrees are, and a branch another session has
just pushed. `worktrees` and `janitor` read the remote before they say what is merged. `duplicates` judges a copy by
its commits when the index did not read them. The built rows beside that code are shown by their lines on real data.

Checked by: the proof of each item in the ledgers below, run with `S` on the data its wave names. Whether that is what
was wanted is the operator's answer: pendiente de confirmación humana.

## Rows in this run

| Row | Register | Item | Acceptance parts |
|---|---|---|---|
| BUG-65 | `docs/BUGS.md:73` | 1.1 | (a) an unknown `--kind` is reported as a kind, without the sentence about letters |
| BUG-136 | `docs/BUGS.md:157` | 1.2 | (a) the line about open worktrees says whose each one is ("a session or owner on the worktree's record"); (b) the printed `--repo` form: proven in PR #136, cited in the row |
| BUG-76 | `docs/BUGS.md:84` | 1.2 | (a) before anything is made, and with `--check`, the line says how many worktrees are open and which: built (12f1694); proof owed |
| BUG-152 | `docs/BUGS.md:172` | 1.3 | (a) with no `--kind`, the one branch `<k>/<name>`, local or on `origin`, is reopened: built for the branches this clone knows (0abfedd); on `origin` itself it is not asked (`derived`, found while reading the seam); (b) several are refused, naming them: built; (c) none makes `feat/<name>`: built |
| BUG-64 | `docs/BUGS.md:72` | 1.3 | (a) `--check` sees a branch another session pushed since the last fetch: built (`git ls-remote` in `check_verdict`, 1feb9c4); proof owed |
| BUG-62 | `docs/BUGS.md:70` | 1.4 | (a) `--kind`; (b) `--check` answers without making anything, exit 1 on a refusal; (c) refused when the base does not exist. Its "refused when the branch exists" became a reopening (B-39) |
| BUG-36 | `docs/BUGS.md:44` | 1.4 | (a) the folder is `<home>\worktrees\<org>_<repo>_<name>` |
| BUG-45 | `docs/BUGS.md:53` | 1.4 | (a) a new worktree of a repository with submodules has them checked out, and the answer says so |
| BUG-53 | `docs/BUGS.md:61` | 1.5 | (a) a finished worktree that `finish` itself keeps does not refuse a new one |
| BUG-159 | `docs/BUGS.md:187` | 2.1 | (a) a worktree whose branch was merged and deleted on the remote reads `terminado` in `sounding worktrees`: open for the listing (no fetch, `crates/cli/src/workspace.rs:1759-1771`); built for `--finish` and `feature` (24ae722) |
| BUG-163 | `docs/BUGS.md:174` | 2.1 | (a) the base follows the remote's default branch after a fetch: built (24ae722); proof owed |
| BUG-127 | `docs/BUGS.md:149` | 2.2, 4.1 | (a) `--done` fetches before it judges: built (PR #138), proof owed (2.2); the janitor's listing "has the same blindness" (4.1); (b) proven in PR #138, cited in the row |
| BUG-117 | `docs/BUGS.md:139` | 2.2 | (a) proven in PR #138, cited in the row; (b) `feature <name>` starts from `origin/<base>` as the remote has it: built (e1a64d6); proof owed |
| BUG-114 | `docs/BUGS.md:122` | 2.3 | (a) the count is against `origin/<base>`, and the line names the base it compared: built; proof owed |
| BUG-158 | `docs/BUGS.md:188` | 2.4 | (a) the listing and `--done` give the same uncommitted count: built (1809d68); proof owed |
| BUG-167 | `docs/BUGS.md:178` | 2.4 | (a) a file modified only in its line endings is not uncommitted work: built (4a6aced); proof owed |
| BUG-151 | `docs/BUGS.md:171` | 2.5 | (a) a `.scripts` the repository versions is part of the branch, not archived, and the worktree goes: built (a88af28); proof owed |
| BUG-78 | `docs/BUGS.md:86` | 2.5 | (a) an empty folder with its record is named apart and not counted open; (b) `--finish` removes the folder and the record: built (12f1694); proof owed |
| BUG-29 | `docs/BUGS.md:37` | 2.5 | (a) a record rewritten to name another folder removes nothing there: built; proof owed |
| BUG-95 | `docs/BUGS.md:103` | 3.1 | (a) a `copia/*` branch is counted like any other; (b) `desconocido` names the git error |
| BUG-145 | `docs/BUGS.md:166` | 3.2 | (a) each group lists only the folders of its project: to be reproduced first; (b) `repo move` takes the canonical copy `duplicates` names, or `--from <folder>`, and says what happens to the others; (c) the third fact is fixed (PR #102), cited in the row |
| BUG-153 | `docs/BUGS.md:173` | 3.3 | (a) `intake` refuses, before copying, a folder whose `.git` is a file: built (`crates/organize/src/intake.rs:188-195`); proof owed; (b) `keep` judging such a folder in place: part left open (decision 11) |
| BUG-24 | `docs/BUGS.md:32` | 4.2 | (a) without `origin/HEAD` the base is `main`, then `master`, before the checked-out branch; (b) with no trunk only the merged branches go, and the answer says so: built; proof owed |
| BUG-25 | `docs/BUGS.md:33` | 4.3 | (a) a branch git refuses does not stop the sweep, and it is named: built; proof owed |
| BUG-26 | `docs/BUGS.md:34` | 4.3 | (a) a read-only folder under `.git\refs\heads` or `.git\logs` does not stop the sweep: built; proof owed |
| BUG-27 | `docs/BUGS.md:35` | 4.3 | (a) a worktree record without `gitdir` is named; (b) the sweep removes it and goes on: built; proof owed |
| BUG-32 | `docs/BUGS.md:40` | 4.3 | (a) `--sync-main`, `--adopt` and `--rename-master` are refused while a worktree record's `HEAD` cannot be read, naming it: built; proof owed |
| BUG-35 | `docs/BUGS.md:43` | 4.3 | (a) the same for a record without `gitdir` whose `HEAD` cannot be read, until the sweep removes it: built; proof owed |
| BUG-28 | `docs/BUGS.md:36` | 4.4 | (a) every branch is in one list, those on their remote and the recent ones included: built; proof owed. The `--all` text and the sweep classes are covered by its tests |
| BUG-31 | `docs/BUGS.md:39` | 4.4 | (a) `--rename-master` writes the tip of `master` to the log before it renames: built; proof owed |
| BUG-30 | `docs/BUGS.md:38` | 4.5 | (a) with several repositories, a failed one is named and the next one is still swept: built; proof owed |
| BUG-33 | `docs/BUGS.md:41` | 4.5 | (a) with one repository, the answer is printed with the failure in it, then the exit code is 1: built; proof owed |

## Not in this run

Open rows at acf445e: `docs/BUGS.md` 158 + `docs/BACKLOG.md` 89 + issues 1 = 248.
Filed in this branch: 0 (none). 248 + 0 = 248.
In this run 32 · in an undelivered wave of an earlier file 0 · excluded below 89 · not reached 127.
32 + 0 + 89 + 127 = 248.

| Row | Class | Why |
|---|---|---|
| BUG-15, 22, 87, 109, 118, 141, 160 | verdict owed | each row cites its item of `docs/waves/2026-12-17-say-what-is.md` (PRs #148 to #151), `proven` or `already built` there; the operator's verdict is owed |
| BUG-9, 67, 68, 70, 73, 83, 85, 89, 94, 97, 98, 99, 100, 111, 112, 146, 148, 150, 169 | verdict owed | each row cites its item of `docs/waves/2026-12-17-waves.md` (PRs #143 to #146), `proven` or `already built` there |
| BUG-48, 75, 77, 80, 82, 86, 88, 90, 128, 130, 131, 132, 134, 135, 138, 162 | verdict owed | each row cites its item of `docs/waves/2026-12-12-branch-lifecycle.md` (PRs #136 to #138, #140), `proven` or `already built` there |
| BUG-10, BUG-50, BUG-66, BUG-171 | decision owed | each row waits for the operator's number or word, unchanged at acf445e |
| BUG-133 | not reproduced | item 2.4 of `docs/waves/2026-12-12-branch-lifecycle.md` reads `waiting` |
| BUG-84, BUG-91, BUG-101, BUG-11, BUG-108 | checkoff | built, with the evidence `docs/waves/2026-12-17-say-what-is.md:62-65` cites; the rows still say Open |
| #1 | no acceptance | three links, nothing to check |
| BUG-38, 42, 44, 54, 55, 79, 147 (open); BUG-37, 39, 41, 43, 58, 59, 60, 137 (built) | decision | decision 1: their proofs open a session that registers on the operator's claude.ai account |
| BUG-126, 142, 144, 172; BUG-139 (c) and BUG-143 (a, b), the open parts | decision | decision 2: their proofs write on GitHub |
| BUG-1, 102, 104, 105, 106, 107, 110; BUG-113 (its open parts) | decision | decision 3: their proofs need the window; BUG-113 (b) is also speed (decision 4) |
| BUG-13, 20, 23 | decision | decision 4: speed waits for a measurement |
| BUG-5 | decision | decision 12: the folders another Windows account owns are in the operator's workspace, where a proof may not write |
| BUG-96 (c) | part left open | the walk that stalls is in inovacc-shared/github (decision 11 of `docs/waves/2026-12-17-say-what-is.md`) |
| BUG-47, BUG-34 | decision | decision 5: the event falls between two steps inside one call |

Not reached (127): 15 open rows (BUG-7, 16, 17, 19, 51, 52, 63, 71, 72, 74, 81, 92, 93, 123, 140), 23 built rows whose
proof is owed (BUG-2, 3, 4, 6, 8, 12, 14, 40, 46, 49, 57, 103, 149, 154 to 157, 161, 164, 165, 166, 168, 170) and 89
backlog rows. `git show acf445e:docs/BUGS.md` and `git show acf445e:docs/BACKLOG.md` hold them.

## Decisions taken by default

| # | Decision | Default taken | Whose it is |
|---|---|---|---|
| 1 | The sessions rows | not in this run: every proof of `sessions open` starts claude with `--remote-control <name>`, which registers a session on the operator's claude.ai account (decision 1 of `docs/waves/2026-12-17-say-what-is.md`) | operator's |
| 2 | Rows whose proof writes on GitHub | not in this run. Item 3.2 proves `repo move` with `--dry-run`, which returns before GitHub is asked (`crates/cli/src/repocmd.rs:652`); the transfer itself is not run. The built delivery rows (BUG-149, 154 to 157, 161) are not reached; a later file can prove them on the delivery of a documentation change that is wanted anyway (`AGENTS.md:64-68`, *Real data*) | session's, under the operator's standing go for this repository's pull requests (`AGENTS.md:69-73`) |
| 3 | The window | not in this run: its proofs need Motus and the window, and `S` is the console program | session's |
| 4 | Speed | BUG-13, BUG-20, BUG-23 and BUG-113 (b) wait for a measurement first (`~/.claude/docs/RUST_RULES.md` R7) | session's; R7 is the operator's |
| 5 | BUG-47 (b) (a commit between the listing and the removal) and BUG-34 (a file written after the second check) | not in this run. Both need an event placed inside one call, and no command on real data can place it there; a test could, with a seam added for it. BUG-47 (a), a deleted remote branch, is answered: every `--finish` fetches with `--prune` first (24ae722, BUG-159), and a worktree goes only when its branch is merged (`Feature::finished`, `crates/project/src/worktree.rs:132-188`) | operator's: whether a test with a seam is enough evidence for these two |
| 6 | BUG-136 (a): whose a worktree is | the owner its workstream was opened with (`--owner`, else `SOUNDING_OWNER`, else `USERNAME`, `crates/cli/src/workspace.rs:212`, `:338`). A worktree with no open workstream reads «sin dueño registrado». Sounding still does not refuse: it cannot know which session is asking | session's |
| 7 | BUG-152: asking the remote for the kind | without `--kind`, `feature` asks `git ls-remote --heads origin` for the branches named `<kind>/<name>` (a read, as `--check` already does) and adds them to what this clone knows. If origin does not answer, it uses what this clone knows and says so on stderr | session's |
| 8 | BUG-159, BUG-127 (a): when a listing reads the remote | `worktrees`, and `worktrees --all` for each repository that holds a worktree, fetch first. `janitor` fetches the repositories it is given. `janitor --all` without an act reads every repository under the home, so it does not fetch and says how old the oldest refs it judged are. On 2026-12-18 `worktrees --all` took 40.8 s without a fetch, for 20 worktrees | operator's: he may want `janitor --all` to fetch too, at the cost of time |
| 9 | BUG-95: how a copy the index cannot judge is compared | with git: the commits reachable from the copy's branch that no ref of the canonical copy reaches. The index keeps its truncated histories as they are. A repository git cannot read keeps `desconocido`, with git's error in the reason | session's |
| 10 | BUG-145: which copy `repo move` moves | the canonical copy `duplicates` names; `--from <folder>` names another of the project's copies. The others are not moved or deleted; the answer names each and that its `origin` keeps the old address until it is changed | session's, from the row's own words |
| 11 | BUG-153 (b): `keep` judging in place a leftover submodule checkout under the destination | part left open: `AGENTS.md:119` says `keep --delete` never judges a source under the destination, and changing that rule is the operator's | operator's |
| 12 | BUG-5 | not in this run, as decision 10 of `docs/waves/2026-12-17-say-what-is.md`: the folders another Windows account owns are under `B:\platform`, the operator's workspace | session's |
| 13 | The name of this file | `2026-12-18-judge-fresh-state`: what the four causes share is an answer judged from something older than what is there | session's |

## Work Breakdown

`S` is the console program the wave's worktree builds: `task build:cli` with `CARGO_TARGET_DIR` set to
`C:\cargo-target\sounding-fix`, copied after each build from `C:\cargo-target\sounding-fix\release\sounding-cli.exe` to
`<scratch>\w<k>\S.exe`, where `<scratch>` is `C:\Users\dyamm\AppData\Local\Temp\claude\s\869848204540\scratchpad`. The
installed `sounding` is never a proof. An expected line is matched as a substring of the program's line. A `today:`
note is what the installed program answered to a read-only command while this file was written: a fact about today,
not a proof.

A proof that writes runs in a scratch home made afresh, once for the Before and again for the After: `git clone --bare
B:\platform\inovacc\sounding <scratch>\w<k>\origin.git`, `git clone <scratch>\w<k>\origin.git
<scratch>\w<k>\home\inovacc\sounding`, `git clone <scratch>\w<k>\origin.git <scratch>\w<k>\other`, and `S --db
<scratch>\w<k>\index.sqlite projects --set-home <scratch>\w<k>\home`. `P` is `S --db <scratch>\w<k>\index.sqlite`. "The
remote moves" means a commit, a merge or a deletion pushed from `other` with git, with no fetch in the home clone. A
new worktree in the scratch home brings its submodules from GitHub, which is a read. `<wt>` is the folder of the
feature the proof names. Nothing is written outside `<scratch>` unless a wave says so.

### Wave 1: `feature` answers for a kind or a worktree it did not look at

* **Kind:** fix · **Depends on:** none · **Branch:** `fix/feature-names-and-owners`
* **Done-signal:** on the live repositories (read-only) and on a scratch copy: an unknown kind is named as a kind; the line about open worktrees names each one's owner; without `--kind`, a branch another session just pushed is found and reopened; and the built rows beside it show their lines.
* **Real data:** live and read-only for 1.1, 1.2, the live line of 1.3 and the two `--check` lines of 1.4. A scratch home for the rest of 1.3, for 1.4's submodules and for 1.5. For 1.2's second line, an index made with `S --db <scratch>\w1\noreg.sqlite projects --set-home B:\platform`, which holds no workstream.
* **Needs the operator:** nothing.
* **Gate:** - · **Judge:** -

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 1.1 | BUG-65 | `consult_with_remote` answers an unknown kind with `ProjectError::BadName` (`crates/project/src/worktree.rs:426-429`, the variant at `crates/project/src/lib.rs:148`), whose sentence is about names. Change: an error of its own for the kind, «el tipo «<kind>» no vale: es uno de feat, fix, chore, docs, refactor, test, perf», built from `KINDS` (`worktree.rs:296`); exit 1 as today. Searched `crates` for another place that builds an error from `KINDS`: only this one | in `worktree.rs`: an unknown kind gives that error and no branch; every kind of `KINDS` still passes | `S feature x --repo inovacc/sounding --kind wip --check` → `error: el tipo «wip» no vale: es uno de feat, fix, chore, docs, refactor, test, perf`, exit 1. `today:` «error: el nombre «wip (el tipo es uno de: feat, fix, chore, docs, refactor, test, perf)» no vale: solo minúsculas, dígitos y «-», sin empezar ni terminar en «-»», exit 1 |
| 1.2 | BUG-136 (a), BUG-76 | the line is built from names only: `open_names` and `open_notice` (`crates/project/src/worktree.rs:254-282`), called for `--check` (`crates/cli/src/workspace.rs:264`) and before a creation (`:319`). Change: each open worktree carries its branch, and the caller writes after its name the owner of that branch's open workstream (`Index::open_workstreams`, `crates/index/src/lib.rs:1197`, with the repository label of `workstream_repo`, `workspace.rs:379-384`), or «sin dueño registrado» (decision 6). The rest of the sentence stays | in `workspace.rs`: with two open worktrees, one with a workstream and one without, the line names the owner of the first and «sin dueño registrado» for the second; with none open there is no line | while this wave's worktree is open (made with `--owner sounding`): `S feature x --repo inovacc/sounding --kind docs --check` → `aviso: este repositorio ya tiene 1 abiertos: inovacc_sounding_feature-names-and-owners (sounding)`; the same call with `--db <scratch>\w1\noreg.sqlite` → `inovacc_sounding_feature-names-and-owners (sin dueño registrado)`. `today:` «aviso: este repositorio ya tiene 1 abiertos: inovacc_sounding_waves-2026-12-18. La regla es un worktree por repositorio y por sesión; …» |
| 1.3 | BUG-152, BUG-64 | without `--kind`, `crates/cli/src/lib.rs:1896-1903` calls `kind_for` (`crates/project/src/worktree.rs:304-326`) on the references this clone holds, before any fetch. A branch another session pushed since the last fetch is missed, and `feat/<name>` is answered beside it. Change: first ask `git ls-remote --heads origin` for `<kind>/<name>` in every kind (decision 7) and give `kind_for` the kinds origin holds; the rest of its rule stays. `--check` with `--kind` already asks origin (`check_verdict`, `crates/cli/src/workspace.rs:453-475`): BUG-64, proof only | in `lib.rs` or `workspace.rs`: in a clone whose origin got `fix/kin-a` after its last fetch, `feature kin-a --check` without `--kind` answers for `fix/kin-a`; with origin unreachable it answers from this clone and says so on stderr | `fix/kin-a` pushed from `other`; `P feature kin-a --repo inovacc/sounding --check` → `sí  fix/kin-a  existe: se reabre en`; the same with `--kind fix` → the same line (BUG-64). `fix/kin-b` and `docs/kin-b` pushed from `other`; `P feature kin-b --repo inovacc/sounding --check` → `hay varias ramas «kin-b»: fix/kin-b, docs/kin-b; elige una con --kind`. Live: `S feature remote-base --repo inovacc/sounding --check` → `sí  fix/remote-base  existe: se reabre en` (pull request #72's branch; `today:` the same line) |
| 1.4 | BUG-62, BUG-36, BUG-45 | none: built. The kinds and the refusals are in `consult_with_remote` (`worktree.rs:415`); the folder is `worktrees_root` (`:15-17`) with the name `<org>_<repo>_<name>`; the submodules are brought by `git submodule update --init --recursive` after the worktree is added (`crates/cli/src/workspace.rs:349-365`) | none: proof only. The existing test `a_feature_gets_its_branch_and_folder_and_done_removes_both_once_merged` covers the folder | `S feature x --repo inovacc/sounding --kind docs --check` → `sí  docs/x  en B:\platform\worktrees\inovacc_sounding_x`; with `--from no-such-branch` → `no  docs/x: la base no-such-branch no existe en este repositorio`, exit 1 (`today:` both lines). Scratch: `P feature sub-a --repo inovacc/sounding --kind fix --estimate 1h --owner sounding` → `submódulos traídos`, and `<wt>\shared\gate` is not empty (`today:` «submódulos traídos» for `inovacc_sounding_waves-2026-12-18`, six submodules) |
| 1.5 | BUG-53 | none: built. A finished worktree that `finish` keeps is locked (`crates/project/src/janitor.rs:1306-1317`), and `refusal` leaves a locked one out of its count (`crates/project/src/worktree.rs:215-238`) | none: proof only | feature `hld-a`, one commit, pushed; `other` fast-forwards `main` to it and pushes; a process the session starts has `<wt>` as its working folder; `P worktrees --finish --repo inovacc/sounding` → `queda bloqueado y ya no impide abrir otro`; `P feature hld-b --repo inovacc/sounding --kind fix --check` → `sí  fix/hld-b  en`; after the process ends, `P worktrees --finish --repo inovacc/sounding` → the folder of `hld-a` is gone |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 1.1 | - | - | - | - |
| 1.2 | - | - | - | - |
| 1.3 | - | - | - | - |
| 1.4 | - | - | - | - |
| 1.5 | - | - | - | - |

**Amendments to wave 1**

| Date | What changed | Why |
|---|---|---|

### Wave 2: a worktree's row is judged with the refs of the last fetch

* **Kind:** fix · **Depends on:** wave 1 (same file, `crates/cli/src/workspace.rs`) · **Branch:** `fix/worktrees-read-the-remote`
* **Done-signal:** on a scratch copy whose remote moved with no fetch in the clone, `sounding worktrees` reads a worktree whose branch was merged and deleted on the remote as `terminado` and names the remote's current default branch as its base; `--done` judges and counts against `origin/<base>`; the row and the end of a worktree follow what its folder holds.
* **Real data:** scratch homes of `inovacc/sounding`, made afresh for each item's Before and After.
* **Needs the operator:** nothing. Decision 8 is his to change.
* **Gate:** - · **Judge:** -

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 2.1 | BUG-159, BUG-163 | `worktrees` of one repository lists without a fetch (`crates/cli/src/workspace.rs:1759-1771`), and `worktrees_of_many` (`:1854`) fetches only with `--finish` (`:1883`). Change: both fetch each repository they judge with the fetch the acting commands use (`fetch_origin`, `:1025`, with `--prune` and `git remote set-head origin --auto`), a warning on stderr when it fails; a repository with no worktree is still skipped under `--all`. `--json` output does not change | in `workspace.rs`: in a clone whose origin merged and deleted a branch after its last fetch, `worktrees` and `worktrees --all` read that worktree as `terminado`; with origin unreachable the listing answers and warns | feature `gon-a`, one commit, pushed; `other` fast-forwards `main` to it, pushes, and deletes `fix/gon-a` on origin; `P worktrees --repo inovacc/sounding` → its row reads `terminado`. Feature `gon-b`, the same moves; `P worktrees --all` → its row reads `terminado`. Then in `<scratch>\w2\origin.git`: `git branch trunk main` and `git symbolic-ref HEAD refs/heads/trunk`; `P worktrees --repo inovacc/sounding` → `(base trunk)` |
| 2.2 | BUG-127 (a), BUG-117 (b) | none: built. `--done` fetches before it judges (`done_said`, `crates/cli/src/workspace.rs:487-497`), and a creation fetches before it starts (`:311`) | none: proof only. The existing test `done_fetches_origin_before_judging_a_branch_merged_elsewhere` covers `--done` | feature `stl-a`, one commit, pushed; `other` fast-forwards `main` to it and pushes; `P feature stl-a --repo inovacc/sounding --done` → `carpeta quitada, rama fix/stl-a borrada` (the row's old answer: «tiene N commits que origin/main no tiene: se queda»). `other` pushes one more commit to `main`; `P feature fre-a --repo inovacc/sounding --kind fix --estimate 1h --owner sounding`; `git -C <wt> rev-parse HEAD` → that commit's id |
| 2.3 | BUG-114 | none: built. The count and its base come from `base_ref` (`crates/project/src/worktree.rs:117-123`), used in `done` (`:1576`, `:1656`) | none: proof only. The existing test `done_keeps_a_branch_merged_only_into_the_local_base_when_origin_base_exists` covers the base it names | `other` pushes three commits to `main`; `git fetch origin` in the home clone, whose local `main` stays three behind; feature `cnt-b` with two commits, not pushed; `P feature cnt-b --repo inovacc/sounding --done` → `la rama fix/cnt-b tiene 2 commits que origin/main no tiene: se queda` |
| 2.4 | BUG-158, BUG-167 | none: built. One count, `git status --porcelain=v1 --untracked-files=all` (`dirty_count`, `crates/project/src/worktree.rs:602-652`), that leaves out a file whose only difference is its line endings (`:631-650`) | none: proof only. The existing test `a_file_modified_only_in_its_line_endings_is_not_uncommitted_work` covers the second part | feature `cnt-a` with `README.md` edited and `nuevo.txt` added: `P worktrees --repo inovacc/sounding` → `2 sin commit`; `P feature cnt-a --repo inovacc/sounding --done` → `tiene 2 archivos sin commit: el worktree se queda`. For BUG-167: `other` commits `le/.gitattributes` holding `* -text` with LF and pushes; `git config core.autocrlf true` in the home clone; feature `le-a`, where `git status --short` shows ` M le/.gitattributes`; `P worktrees --repo inovacc/sounding` → its row reads `limpio`; `P feature le-a --repo inovacc/sounding --done` → `carpeta quitada` |
| 2.5 | BUG-151, BUG-78, BUG-29 | none: built. The end of a worktree reads what its folder holds: a `.scripts` the repository versions is not archived (`crates/project/src/worktree.rs:918-935`); a folder with no file is a leftover (`:153`, `crates/cli/src/workspace.rs:1787`, `:1907`); a folder that is not this record's worktree stays (`foreign_checkout`, `worktree.rs:1271`) | none: proof only. The existing tests `finish_and_the_janitor_sweep_remove_an_empty_leftover_and_its_record` and `a_worktree_record_rewritten_to_name_another_folder_removes_nothing_there` cover the last two | `other` commits `.scripts/00-A_gates.ps1` (forced past the ignore rule) and pushes; feature `scr-a`; `P feature scr-a --repo inovacc/sounding --done` → `carpeta quitada`, and there is no `<scratch>\w2\home\inovacc\sounding\.scripts\analytics\inovacc_sounding_scr-a`. Feature `lft-a`, its folder emptied and kept: `P worktrees --repo inovacc/sounding` → `carpeta vacía`; `P worktrees --finish --repo inovacc/sounding` → `resto vacío: carpeta y registro quitados`. Feature `frn-a`, its record's `gitdir` file rewritten to `<scratch>\w2\foreign\.git` (a clean clone): `P feature frn-a --repo inovacc/sounding --done` → `no es un worktree enlazado, se queda`, and `<scratch>\w2\foreign` keeps its files |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 2.1 | - | - | - | - |
| 2.2 | - | - | - | - |
| 2.3 | - | - | - | - |
| 2.4 | - | - | - | - |
| 2.5 | - | - | - | - |

**Amendments to wave 2**

| Date | What changed | Why |
|---|---|---|

### Wave 3: a project with several copies is judged by what the index read of it

* **Kind:** fix · **Depends on:** wave 1 (same file, `crates/cli/src/lib.rs`) · **Branch:** `fix/copies-judged-by-commits`
* **Done-signal:** on the live index, read-only, `sounding duplicates` gives every copy a verdict from its commits, and each copy left `desconocido` names git's error; `sounding repo move <org>/<repo> --dry-run` of a project with two copies names the copy it would move and the ones it would not.
* **Real data:** the live index, read-only, for 3.1 and 3.2. A scratch folder and destination for 3.3.
* **Needs the operator:** nothing. `repo move` is proven with `--dry-run` only; its transfer on GitHub is not run (decision 2).
* **Gate:** - · **Judge:** -

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 3.1 | BUG-95 | `own_commits` (`crates/organize/src/group.rs:549`) gives no count when the canonical history is incomplete or the branch's tip was not indexed, and `copy` then writes «no se pudo comparar (historia truncada o sin indexar)» and the verdict `desconocido` (`group.rs:455-462`). Change: for such a branch the caller compares with git (decision 9): the commits reachable from the branch in the copy that no reference of the canonical copy reaches. A new read in `crates/git`, with the canonical's reachable commits read once per canonical copy; git's error goes into the reason. The callers pass it: `duplicates_output` (`crates/cli/src/lib.rs:1145`), `crates/app/src/organize_tools.rs:103` and `crates/app/src/main.rs:857`. Searched `crates/git` for a count of commits between two repositories: `crates/git/src/diff.rs` compares ranges inside one | in `crates/git`: a branch with two commits the other repository lacks → 2; a branch whose commits the other holds under another branch → 0; a copy git cannot read → an error that names why. In `crates/organize`: a branch the index cannot judge takes the count it is given, and an error reads `desconocido` with that error in the reason | `S duplicates` → no line holds «historia truncada o sin indexar»; each line that still reads `desconocido` names git's error; and the copy of `dyammarcano/rpm` at `B:\platform\dyammarcano\rpm` reads `redundante` or `aporta`. `today:` 181 copies `desconocido`, all for «no se pudo comparar (historia truncada o sin indexar)» |
| 3.2 | BUG-145 | `move_repo` refuses a project with more than one copy (`crates/cli/src/repocmd.rs:604-610`) and names no way on. Change (decision 10): with several copies, the one to move is the canonical copy `duplicates` names for the project (organize's grouping), or the folder of `--from`, which must be one of them; the answer, the `--dry-run` text included, names each other copy and that its `origin` keeps the old address; with one copy, as today. The first fact is reproduced first, or recorded as not reproduced | in `repocmd.rs`, with its fake transfer: two copies → the canonical one is moved and the other is named; `--from` takes the other; a `--from` that is not one of the project's copies is refused before anything | `S repo move dyammarcano/rpm --to inovacc --dry-run` → `carpeta: D:\repos\dyammarcano\rpm ->` and a line that names `B:\platform\dyammarcano\rpm`. `today:` «error: dyammarcano/rpm está más de una vez: B:\platform\dyammarcano\rpm, D:\repos\dyammarcano\rpm», exit 1. First fact, `today:` the group `dyammarcano/rpm` in `sounding duplicates` lists only `rpm` folders, and no `quillia` group exists |
| 3.3 | BUG-153 (a) | none: built. `intake` stops before copying when the folder's `.git` is a file (`crates/organize/src/intake.rs:188-195`) | none: proof only | `<scratch>\w3\gf` with one file and a `.git` file holding `gitdir: ../../.git/modules/shared/x`; `P intake <scratch>\w3\gf --dest <scratch>\w3\dest --delete` → `su .git es un archivo`, and `<scratch>\w3\gf` keeps both files |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 3.1 | - | - | - | - |
| 3.2 | - | - | - | - |
| 3.3 | - | - | - | - |

**Amendments to wave 3**

| Date | What changed | Why |
|---|---|---|

### Wave 4: the janitor's listing judges with the refs of the last fetch

* **Kind:** fix · **Depends on:** wave 2 (same file, `crates/cli/src/workspace.rs`, and its fetch before a listing) · **Branch:** `fix/janitor-reads-the-remote`
* **Done-signal:** on scratch copies, `sounding janitor --repo <r>` lists a branch merged on the remote under «ya en la base» with no earlier fetch; `janitor --all` says how old the refs it judged with are; and the built rows of the janitor show their lines: its base without a trunk, its broken records, its lists and its log, and each repository it could not sweep.
* **Real data:** scratch homes of `inovacc/sounding`, made afresh for each item's Before and After, and beside it in the same home small repositories made with `git init`: `nohead` (branch `main` with one commit, `feat/x` checked out at that commit, no remote), `notrunk` (branch `trunk-x` with one commit, `wip/y` one commit ahead, no remote), `oldmaster` (its own bare origin; `master` with two commits, `feat/p` one commit ahead and pushed, `feat/q` one commit ahead and not pushed) and `empty` (`git init` with no commit).
* **Needs the operator:** nothing. Decision 8 is his to change.
* **Gate:** - · **Judge:** -

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 4.1 | BUG-127 (a), the janitor's half | `janitor` fetches only with an act, `--sweep` or `--sync-main` (`crates/cli/src/workspace.rs:2167-2171`), so its lists come from the refs of the last fetch. Change (decision 8): it fetches each repository it is given (`--repo`, or the current folder) before it lists; under `--all` without an act it does not, and one line says how old the oldest refs among the repositories it read are, from the time of their last fetch. Searched `crates` for a read of `FETCH_HEAD`: none | in `workspace.rs`: a branch merged on origin after the clone's last fetch is listed under «ya en la base»; `--all` without an act prints the line with the age; with an act it fetches, as today | home clone with `docs/jan-a`, one commit, pushed; `other` fast-forwards `main` to it and pushes; `P janitor --repo inovacc/sounding` → `docs/jan-a` under `ya en la base`; `P janitor --all` → the line with the age of the refs |
| 4.2 | BUG-24 | none: built. `base_choice` (`crates/project/src/worktree.rs:83-103`) and the sweep without a trunk (`crates/project/src/janitor.rs:389`, `:563-565`) | none: proof only. The existing tests `the_base_is_main_then_master_before_the_checked_out_branch_without_origin_head` and `without_a_trunk_only_the_merged_branches_go_and_the_skip_is_said` cover both parts | `P janitor --repo inovacc/nohead` → `base main`, with `feat/x` under `ya en la base`; `P janitor --repo inovacc/notrunk --sweep --stale --stale-days 0` → `sin rama troncal (origin/HEAD, main o master): solo las integradas`, and `git -C <scratch>\w4\home\inovacc\notrunk rev-parse --verify wip/y` still answers |
| 4.3 | BUG-25, BUG-26, BUG-27, BUG-32, BUG-35 | none: built. The sweep clears read-only folders under the references and records and goes on after a refused branch (`clear_readonly`, `delete_branch`, `crates/project/src/janitor.rs:394`, `:423`); records without `gitdir` are named and removed first (`:61`, `crates/cli/src/workspace.rs:2037`); the three acts are refused while a record's `HEAD` cannot be read (`unreadable_refusal`, `janitor.rs:178`) | none: proof only. The existing tests `a_read_only_directory_under_refs_does_not_stop_the_sweep`, `a_worktree_record_without_gitdir_is_named_and_removed_and_the_sweep_goes_on` and `a_record_without_gitdir_or_a_readable_head_stops_the_three_acts_until_the_sweep_removes_it` cover them | in the home clone: `fix/ro-a` and `fix/ro-b` made at `main`, `attrib +R` on `.git\refs\heads\fix` and `.git\logs\refs\heads\fix`, and a folder `.git\worktrees\ghost` with an empty `HEAD` and no `gitdir`; `P janitor --repo inovacc/sounding` → `registros de worktree sin gitdir (1): ghost`; `P janitor --repo inovacc/sounding --sync-main` → `el registro de worktree ghost no tiene gitdir ni un HEAD legible`; `P janitor --repo inovacc/sounding --sweep` → `fix/ro-a` and `fix/ro-b` deleted, `ghost` gone, exit 0. Then a feature's record with its `gitdir` kept and its `HEAD` emptied: `--sync-main` → `no se puede leer: no se sabe qué rama tiene`, and a sweep deletes no branch |
| 4.4 | BUG-28, BUG-31 | none: built. Every branch is in one list (`crates/cli/src/workspace.rs:2017-2021`); `rename_master` writes the log line first (`crates/project/src/janitor.rs:665`) | none: proof only. The existing tests `inspect_names_pushed_and_recent_branches_and_keeps_the_other_lists` and `rename_master_logs_the_tip_of_master_first_and_does_not_rename_when_the_line_cannot_be_written` cover them | `P janitor --repo inovacc/oldmaster` → `feat/p` under `respaldadas en su remoto, se recrean desde él` and `feat/q` under `recientes, ni integradas ni respaldadas`; `P janitor --repo inovacc/oldmaster --rename-master` → `main` at the old tip of `master`, and the last line of `<scratch>\w4\home\inovacc\oldmaster\.git\sounding-janitor.log` holds that tip, `rename` and `master->main` |
| 4.5 | BUG-30, BUG-33 | none: built. A repository whose sweep fails is recorded under its name and the next one goes on; with one repository the answer is printed and the exit code is 1 (`crates/cli/src/workspace.rs:2118-2280`) | none: proof only. The existing tests `with_several_repositories_a_failed_sweep_is_named_and_the_next_one_is_still_swept` and `with_one_repository_a_failed_sweep_reports_what_was_already_done_and_fails_the_call` cover them | home clone with `docs/mrg-a` at `main`; `P janitor --repo inovacc/empty --repo inovacc/sounding --sweep` → `inovacc/empty` named with its error, `docs/mrg-a` deleted, exit 0; `P janitor --repo inovacc/empty --sweep --json` → its `errors` names `inovacc/empty`, exit 1 |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 4.1 | - | - | - | - |
| 4.2 | - | - | - | - |
| 4.3 | - | - | - | - |
| 4.4 | - | - | - | - |
| 4.5 | - | - | - | - |

**Amendments to wave 4**

| Date | What changed | Why |
|---|---|---|

## Amendments

| Date | What changed | Why |
|---|---|---|
