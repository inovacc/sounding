<!-- waves head=acf445e date=2026-12-18 branch=docs/waves-2026-12-18 -->
# Waves: Sounding judges what is there now

* **Repository:** inovacc/sounding · **Base:** main at acf445e, the commit the registers were read at
* **Status:** sealed 2026-12-18
* **Seats:** gate `task check` by Codex when its sandbox can run it, else by the session (self-verified, same-model) · judge Codex 0.172.0 (`codex_plan.md`) · branches Sounding · review EGM stage 5
* **Register reading:** `docs/BUGS.md` at acf445e: 169 rows, read by their words as
  `docs/waves/2026-12-17-say-what-is.md:7-19` read them. Closed (11): BUG-56, 61, 69, 115, 116, 119, 120, 121, 122, 124,
  125. Verdict owed (46): that file's 35, plus BUG-15, 22, 87, 109, 118, 141 and 160, whose items read `proven` or
  `already built` in its ledgers, plus BUG-36, 64, 114 and 117, whose lines on real data are already in
  `docs/waves/2026-12-12-branch-lifecycle.md:81` and `:135-138`. Built, proof owed (55): BUG-2, 3, 4, 6, 8, 12, 14, 24
  to 35, 37, 39, 40, 41, 43, 45, 46, 49, 53, 57 to 60, 62, 76, 78, 103, 127, 136, 137, 149, 151, 152, 154 to 159, 161,
  163 to 168, 170. Open (57): every other. BUG-96, 113, 139 and 143 stay open for a part that file left open; BUG-127,
  136, 159 and 163 have an open part and are in the built class. The `REL-` rows are not counted. `docs/BACKLOG.md` at
  acf445e: 91 rows; closed 2 (B-10, B-11), open 89. Issues: #1 open. No `docs/ROADMAP.md`. Repairs made in this branch:
  `AGENTS.md:54-57` and B-68 said the install keeps no previous copy; since ffaffe6 `install:cli` keeps it as
  `sounding.prev.exe` (`Taskfile.yml:61-64`), and no task puts it back. BUG-95 said an unknown verdict makes `keep
  --delete` keep the copy; `keep` never reads that verdict (`crates/organize/src/keep.rs:10-12`).

## Goal

On this machine, Sounding's answers about branches, worktrees and copies are judged against the remote and the disk as
they are when it answers. `feature` names an unknown kind, whose open worktrees are, and a branch another session has
just pushed. `worktrees` and `janitor` ask the remote and say where their answer is older than it, without writing.
`keep --delete` removes a copy only when a reference holds its commits, and `duplicates` gives a copy a verdict from its
commits. The built rows beside that code are shown by their lines on real data.

Checked by: the proof of each item in the ledgers below, run with `S` on the data its wave names. Whether that is what
was wanted is the operator's answer: pendiente de confirmación humana.

## Rows in this run

| Row | Register | Item | Acceptance parts |
|---|---|---|---|
| BUG-65 | `docs/BUGS.md` | 1.1 | (a) an unknown `--kind` is reported as a kind, without the sentence about letters |
| BUG-136 | `docs/BUGS.md` | 1.2 | (a) the line about open worktrees says whose each one is; (b) proven in PR #136, cited in the row |
| BUG-76 | `docs/BUGS.md` | 1.2 | (a) before anything is made, and with `--check`, the line says how many worktrees are open and which: built (12f1694); proof owed |
| BUG-152 | `docs/BUGS.md` | 1.3 | (a) with no `--kind`, the one branch `<k>/<name>`, local or on `origin`, is reopened: built for the branches this clone knows (0abfedd), `origin` itself is not asked (`derived`, read in the seam); (b) several are refused, naming them: built; (c) none makes `feat/<name>`: built |
| B-90 | `docs/BACKLOG.md` | 1.4, 2.1 | (a) a git call to the remote stops after 30 s and says so, with no credential prompt (2.1); (b) the remote base is named by its full reference (2.1); (c) `--check --from X` prints a command that keeps `--from X` (1.4); (d) the «desde» line names the real start point (1.4) |
| BUG-62 | `docs/BUGS.md` | 1.4 | (a) `--kind`; (b) `--check` answers without making anything, exit 1 on a refusal; (c) refused when the base does not exist: built; proof owed. Its "refused when the branch exists" became a reopening (B-39) |
| BUG-45 | `docs/BUGS.md` | 1.4 | (a) a new worktree of a repository with submodules has them checked out, and the answer says so: built; proof owed |
| BUG-53 | `docs/BUGS.md` | 1.5 | (a) a finished worktree that `--finish` keeps for its ignored content does not refuse a new one: built; proof owed |
| BUG-163 | `docs/BUGS.md` | 2.2 | (a) the base follows the remote's default branch: `origin/HEAD` moves (24ae722), but `base_choice` takes it only when a local branch of that name exists: open |
| BUG-159 | `docs/BUGS.md` | 2.3 | (a) a worktree whose branch was merged and deleted on the remote is not shown as plain open work: open for the listing. The refusal in `feature` and `--finish` fetch with prune: built (24ae722). A branch merged by squash: part left open (decision 8) |
| BUG-127 | `docs/BUGS.md` | 2.3 | (a) `--done` fetches before it judges: proven, `docs/waves/2026-12-12-branch-lifecycle.md:134`; the janitor's listing says when its base is behind the remote: built for named repositories (`stale_origin_line`), open for `--all`; (b) proven in PR #138, cited in the row |
| BUG-158 | `docs/BUGS.md` | 2.4 | (a) the listing and `--done` give the same uncommitted count: built (1809d68); proof owed |
| BUG-167 | `docs/BUGS.md` | 2.4 | (a) a file modified only in its line endings is not uncommitted work: built (4a6aced); proof owed |
| BUG-151 | `docs/BUGS.md` | 2.5 | (a) a `.scripts` the repository versions is part of the branch, not archived, and the worktree goes: built (a88af28); proof owed |
| BUG-78 | `docs/BUGS.md` | 2.5 | (a) an empty folder with its record is named apart and not counted open; (b) `--finish` removes both: built (12f1694); proof owed |
| BUG-29 | `docs/BUGS.md` | 2.5 | (a) a record rewritten to name another folder removes nothing there: built; proof owed |
| BUG-173 | `docs/BUGS.md` | 3.1 | (a) `keep` counts a commit as held only when a reference of the destination's repository reaches it; filed in this branch |
| BUG-95 | `docs/BUGS.md` | 3.2 | (a) a `copia/*` branch is counted like any other; (b) `desconocido` names the git error |
| BUG-145 | `docs/BUGS.md` | 3.3 | (a) each group lists only the folders of its project: to be reproduced first; (b) `repo move` takes the canonical copy `duplicates` names, or `--from <folder>`, and says what happens to the others; (c) fixed in PR #102, cited in the row |
| BUG-153 | `docs/BUGS.md` | 3.4 | (a) `intake` refuses, before copying, a folder whose `.git` is a file: built; proof owed; (b) `keep` judging such a folder in place: part left open (decision 11) |
| B-61 | `docs/BACKLOG.md` | 4.1 | (a) `--archive` on the local sweep tags a branch's tip, then deletes the branch; the detection of identical content in another branch: part left open (decision 14) |
| BUG-24 | `docs/BUGS.md` | 4.2 | (a) without `origin/HEAD` the base is `main`, then `master`, before the checked-out branch; (b) with no trunk only the merged branches go, and the answer says so: built; proof owed |
| BUG-25 | `docs/BUGS.md` | 4.3 | (a) a branch git refuses does not stop the sweep, and it is named: built; proof owed |
| BUG-26 | `docs/BUGS.md` | 4.3 | (a) a read-only folder under `.git\refs\heads` or `.git\logs` does not stop the sweep: built; proof owed |
| BUG-27 | `docs/BUGS.md` | 4.3 | (a) a worktree record without `gitdir` is named; (b) the sweep removes it and goes on: built; proof owed |
| BUG-32 | `docs/BUGS.md` | 4.3 | (a) `--sync-main`, `--adopt` and `--rename-master` are refused while a record's `HEAD` cannot be read, naming it: built; proof owed. `--adopt` rests on its test |
| BUG-35 | `docs/BUGS.md` | 4.3 | (a) the same for a record without `gitdir` whose `HEAD` cannot be read, until the sweep removes it: built; proof owed |
| BUG-28 | `docs/BUGS.md` | 4.4 | (a) every branch is in one list, those on their remote and the recent ones included: built; proof owed |
| BUG-31 | `docs/BUGS.md` | 4.4 | (a) `--rename-master` writes the tip of `master` to the log before it renames: built; proof owed |
| BUG-30 | `docs/BUGS.md` | 4.5 | (a) with several repositories, a failed one is named and the next one is still swept: built; proof owed |
| BUG-33 | `docs/BUGS.md` | 4.5 | (a) with one repository, the answer is printed with the failure and with what was already deleted, then the exit code is 1: built; proof owed |

## Not in this run

Open rows at acf445e: `docs/BUGS.md` 158 + `docs/BACKLOG.md` 89 + issues 1 = 248.
Filed in this branch: 1 (BUG-173). 248 + 1 = 249.
In this run 31 · in an undelivered wave of an earlier file 0 · excluded below 96 · not reached 122.
31 + 0 + 96 + 122 = 249.

| Row | Class | Why |
|---|---|---|
| BUG-15, 22, 87, 109, 118, 141, 160 | verdict owed | each row cites its item of `docs/waves/2026-12-17-say-what-is.md` (PRs #148 to #151) |
| BUG-9, 67, 68, 70, 73, 83, 85, 89, 94, 97, 98, 99, 100, 111, 112, 146, 148, 150, 169 | verdict owed | each row cites its item of `docs/waves/2026-12-17-waves.md` (PRs #143 to #146) |
| BUG-48, 75, 77, 80, 82, 86, 88, 90, 128, 130, 131, 132, 134, 135, 138, 162 | verdict owed | each row cites its item of `docs/waves/2026-12-12-branch-lifecycle.md` (PRs #136 to #138, #140) |
| BUG-36, 64, 114, 117 | verdict owed | their lines on real data are in `docs/waves/2026-12-12-branch-lifecycle.md:81`, `:136`, `:138` and `:135` |
| B-75 | verdict owed | built in `fix/deliver-remote`, as its row says |
| BUG-10, BUG-50, BUG-66, BUG-171 | decision owed | each row waits for the operator's number or word, unchanged at acf445e |
| B-8 | decision owed | done 2026-10-28; what is left waits for the operator's answers on Q-14.1 to Q-14.5 |
| BUG-133 | not reproduced | item 2.4 of `docs/waves/2026-12-12-branch-lifecycle.md` reads `waiting` |
| BUG-84, BUG-91, BUG-101, BUG-11, BUG-108 | checkoff | built, with the evidence `docs/waves/2026-12-17-say-what-is.md:62-65` cites; the rows still say Open |
| BUG-71 | checkoff | the conduct of one session on 2026-11-20, not Sounding's code; nothing to build |
| #1 | no acceptance | three links, nothing to check |
| BUG-38, 42, 44, 54, 55, 79, 147 (open); BUG-37, 39, 41, 43, 58, 59, 60, 137 (built) | decision | decision 1: their proofs open a session that registers on the operator's claude.ai account |
| BUG-126, 142, 144, 172; BUG-139 (c) and BUG-143 (a, b), the open parts | decision | decision 2: their proofs write on GitHub |
| BUG-1, 102, 104, 105, 106, 107, 110; BUG-113 (its open parts) | decision | decision 3: their proofs need the window; BUG-113 (b) is also speed (decision 4) |
| BUG-13, 20, 23 | decision | decision 4: speed waits for a measurement |
| BUG-5 | decision | decision 12: the folders another Windows account owns are in the operator's workspace, where a proof may not write |
| BUG-96 (c) | part left open | the walk that stalls is in inovacc-shared/github (decision 11 of `docs/waves/2026-12-17-say-what-is.md`) |
| BUG-47, BUG-34 | decision | decision 5: the event falls between two steps inside one call |

Not reached (122): 14 open rows (BUG-7, 16, 17, 19, 51, 52, 63, 72, 74, 81, 92, 93, 123, 140), 23 built rows whose
proof is owed (BUG-2, 3, 4, 6, 8, 12, 14, 40, 46, 49, 57, 103, 149, 154 to 157, 161, 164, 165, 166, 168, 170) and 85
backlog rows. They come after this run in the skill's order; none was judged unbuildable. `git show
acf445e:docs/BUGS.md` and `git show acf445e:docs/BACKLOG.md` hold them.

## Decisions taken by default

| # | Decision | Default taken | Whose it is |
|---|---|---|---|
| 1 | The sessions rows | not in this run: every proof of `sessions open` starts claude with `--remote-control <name>`, which registers a session on the operator's claude.ai account (decision 1 of `docs/waves/2026-12-17-say-what-is.md`) | operator's |
| 2 | Rows whose proof writes on GitHub | not in this run. Item 3.3 proves `repo move` with `--dry-run`, which returns before GitHub is asked (`crates/cli/src/repocmd.rs:652`); the transfer itself is not run | session's |
| 3 | The window | not in this run: its proofs need Motus and the window, and `S` is the console program. Item 3.2 changes what the window's report calls; that call has its proof owed | session's |
| 4 | Speed | BUG-13, BUG-20, BUG-23 and BUG-113 (b) wait for a measurement first (`~/.claude/docs/RUST_RULES.md` R7) | session's; R7 is the operator's |
| 5 | BUG-47 (b) (a commit between the listing and the removal) and BUG-34 (a file written after the second check) | not in this run: no command on real data can place the event inside one call; a test could, with a seam added for it | operator's: whether a test with a seam is enough evidence for these two |
| 6 | BUG-136 (a): whose a worktree is | the owner its workstream was opened with (`--owner`, else `SOUNDING_OWNER`, else the Windows user). With no open workstream: «sin dueño registrado». Sounding does not work out which session is asking, so a worktree opened without `--owner` names the Windows user | session's |
| 7 | BUG-152: asking the remote for the kind | `--check` asks origin once, for the seven full names `refs/heads/<kind>/<name>`, compares them exactly, and uses that one answer for the kind and for whether the branch is there. A creation chooses the kind after the fetch it already makes. `--done` and `--deliver` take the kind of the worktree that answers to the name, so another session's branch on origin never changes them | session's |
| 8 | BUG-159, BUG-127 (a): what a listing does about the remote | it asks (`git ls-remote --symref`) and writes nothing: decision 3 of `docs/waves/2026-12-12-branch-lifecycle.md:97` and `AGENTS.md:91-92` stand. The listing marks a branch gone from origin and a base that moved, and names the command that fetches and decides. A worktree reads `terminado` only when the objects already here show it. "Merged" stays ancestry (decision 8 of `docs/waves/2026-12-17-say-what-is.md`), so a squash merge still reads open | operator's: he may prefer that a listing fetches, which needs an exception in `AGENTS.md` |
| 9 | BUG-95: how a copy the index cannot judge is compared | with git: the commits reachable from the copy's branch that no reference of the canonical copy reaches, inside `organize::duplicates`, so every caller gets it. Counts the index does give stay as they are and can be too high (`crates/organize/src/group.rs:44-46`). `sounding plan` groups by itself and keeps its answer. It frees no copy by itself: `keep` reads the repositories, not this verdict | session's |
| 10 | BUG-145: which copy `repo move` moves | the canonical copy `duplicates` names; `--from <folder>` names another of the project's copies. The others are not moved or deleted; the answer prints, for each, the `git remote set-url` command its `origin` needs | session's, from the row's own words |
| 11 | BUG-153 (b): `keep` judging in place a leftover submodule checkout under the destination | part left open: `AGENTS.md:119` says `keep --delete` never judges a source under the destination | operator's |
| 12 | BUG-5 | not in this run, as decision 10 of `docs/waves/2026-12-17-say-what-is.md` | session's |
| 13 | BUG-173: what holds a commit | any reference, stash or `HEAD` of a destination repository, remote-tracking references included. A copy that read «se va» only because of unreachable objects reads «espera» from now on | session's: it only makes `keep --delete` remove less |
| 14 | B-61: the second half | part left open: finding that a branch's content is, file by file, in another branch is a search of its own | session's |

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
<scratch>\w<k>\index.sqlite projects --set-home <scratch>\w<k>\home`. `P` is `S --db <scratch>\w<k>\index.sqlite`.
"Pushed" means `git push -u origin <branch>`. "Merged elsewhere" means: in `other`, `git fetch origin`, `git merge
--ff-only origin/<branch>` on `main`, `git push origin main`, with no fetch in the home clone. A new worktree in the
scratch home brings its submodules from GitHub, which is a read. `<wt>` is the folder of the feature the proof names.
Every feature of a proof is created before the remote moves, since a finished worktree refuses a new one. Nothing is
written outside `<scratch>` unless a wave says so.

### Wave 1: `feature` answers for a kind or a worktree it did not look at

* **Kind:** fix · **Depends on:** none · **Branch:** `fix/feature-names-and-owners`
* **Done-signal:** an unknown kind is named as a kind; the line about open worktrees names each one's owner; without `--kind`, a branch another session just pushed is found, and `--done` is not changed by it; the printed command and the «desde» line say where the branch really starts.
* **Real data:** live and read-only for 1.1, 1.2, the live line of 1.3 and the `--check` lines of 1.4. A scratch home for the rest. For 1.2's second line, an index made with `S --db <scratch>\w1\noreg.sqlite projects --set-home B:\platform`, which holds no workstream.
* **Needs the operator:** nothing.
* **Gate:** Quilate: `task check` exit 0 at 22b521d (fmt:check, clippy `-D warnings`, `cargo test --workspace`: 599 announced, 598 pass, 1 ignored, 0 fail), 2026-12-22; the commits after it change documents only · **Judge:** Codex, read-only, 2026-12-22: `CLEAN`

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 1.1 | BUG-65 | `consult_with_remote` answers an unknown kind with `ProjectError::BadName` (`crates/project/src/worktree.rs:426-429`), whose sentence is about names. Change: `ProjectError::WorktreeRule`, which `kind_for` already uses (`:318`), with «el tipo «<kind>» no vale: es uno de feat, fix, chore, docs, refactor, test, perf», built from `KINDS` (`:296`) | in `worktree.rs`: an unknown kind gives that sentence and no branch; every kind of `KINDS` still passes | `S feature x --repo inovacc/sounding --kind wip --check` → `el tipo «wip» no vale: es uno de feat, fix, chore, docs, refactor, test, perf`, exit 1. `today:` «error: el nombre «wip (el tipo es uno de: …)» no vale: solo minúsculas, dígitos y «-», …», exit 1 |
| 1.2 | BUG-136 (a), BUG-76 | the line is built from names only: `open_names` and `open_notice` (`crates/project/src/worktree.rs:254-282`), called at `crates/cli/src/workspace.rs:264` and `:319`. Change: each open worktree carries its branch, and the caller writes after its name the owner of that branch's open workstream (`Index::open_workstreams`, `crates/index/src/lib.rs:1197`), or «sin dueño registrado» (decision 6) | in `workspace.rs`: with two open worktrees, one with a workstream and one without, the line names the owner of the first and «sin dueño registrado» for the second; with none open there is no line | while this wave's worktree is open (made with `--owner sounding`): `S feature x --repo inovacc/sounding --kind docs --check` → `inovacc_sounding_feature-names-and-owners (sounding)`; the same call with `--db <scratch>\w1\noreg.sqlite` → `inovacc_sounding_feature-names-and-owners (sin dueño registrado)`. `today:` the line gives names only |
| 1.3 | BUG-152 | `crates/cli/src/lib.rs:1896-1903` calls `kind_for` (`crates/project/src/worktree.rs:304-326`) before any fetch, for `--done` and `--deliver` too, and `check_verdict` asks `git ls-remote --heads origin <kind>/<name>` (`crates/cli/src/workspace.rs:453-475`), a pattern git matches against the end of a name, so `copia/a/fix/x` answers for `fix/x`. Change: decision 7. The kind is chosen inside `feature` and `deliver`, not before them | in `workspace.rs`: `fix/kin-a` pushed to origin after the clone's last fetch is answered by `--check` with no `--kind`; with only `copia/a/fix/kin-d` on origin, `fix/kin-d` is not said to exist; with `fix/kin-c` open here and `docs/kin-c` on origin, `--done` ends `fix/kin-c`; with origin unreachable `--check` answers from this clone and says so on stderr | `fix/kin-a` pushed from `other`; `P feature kin-a --repo inovacc/sounding --check` → `sí  fix/kin-a  existe: se reabre en`. `fix/kin-b` and `docs/kin-b` pushed from `other`; `P feature kin-b --repo inovacc/sounding --check` → `hay varias ramas «kin-b»: fix/kin-b, docs/kin-b; elige una con --kind`. Feature `kin-c` (`fix`) open with no commit of its own and `docs/kin-c` pushed from `other`; `P feature kin-c --repo inovacc/sounding --done` → `inovacc_sounding_kin-c: carpeta quitada`. Live: `S feature remote-base --repo inovacc/sounding --check` → `sí  fix/remote-base  existe: se reabre en` (`today:` the same line) |
| 1.4 | B-90 (c, d), BUG-62, BUG-45 | the command `--check` prints drops `--from` (`crates/cli/src/workspace.rs:271-285`), and «desde» prints the base's name, not where the branch starts (`:331-336`). Change: the printed command keeps `--from X`; «desde» names what the branch started from, `origin/<base>` when that was it (`base_ref`, `crates/project/src/worktree.rs:117-124`), in `--check` and in a creation. BUG-62 and BUG-45: none, built | in `workspace.rs`: `--check --from X` prints a command with `--from X`; with an `origin/<base>`, both answers say `desde origin/<base>`; with no remote, `desde <base>` | `S feature x --repo inovacc/sounding --kind docs --check` → `sí  docs/x  en B:\platform\worktrees\inovacc_sounding_x  desde origin/main`; with `--from fix/remote-base` → a command holding `--from fix/remote-base`; with `--from no-such-branch` → `no  docs/x: la base no-such-branch no existe en este repositorio`, exit 1 (`today:` `desde main`, no `--from`, and the same refusal). Scratch: `P feature sub-a --repo inovacc/sounding --kind fix --estimate 1h --owner sounding` → `submódulos traídos`, and `<wt>\shared\gate` is not empty |
| 1.5 | BUG-53 | none: built. `refusal` leaves out of its count a finished worktree that `--finish` keeps (`crates/project/src/worktree.rs:215-238`, `keep_reason`) | none: proof only | feature `hld-a`, one commit, pushed, with a file `docs\.project\nota.txt`, which `.gitignore` ignores; merged elsewhere; `P worktrees --finish --repo inovacc/sounding` → `archivos que git ignora y ningún build rehace`; `P feature hld-b --repo inovacc/sounding --kind fix --check` → `sí  fix/hld-b  en` |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 1.1 | `error: el nombre «wip (el tipo es uno de: feat, fix, chore, docs, refactor, test, perf)» no vale: solo minúsculas, dígitos y «-», …`, exit 1 (2026-12-18, build of 5392785) | `crates/project/src/worktree.rs:2840`, yes | `error: el tipo «wip» no vale: es uno de feat, fix, chore, docs, refactor, test, perf`, exit 1 (2026-12-22, build of 9ebc7d4, live) | proven |
| 1.2 | `aviso: este repositorio ya tiene 1 abiertos: inovacc_sounding_feature-names-and-owners. La regla es …`, with both indexes: no owner | `crates/cli/src/workspace.rs:3339`, yes | `… ya tiene 2 abiertos: inovacc_sounding_feature-names-and-owners (sounding), inovacc_sounding_session-conversation-id (dyamm). La regla es …`; with the `noreg` index: `inovacc_sounding_feature-names-and-owners (sin dueño registrado), …` (live) | proven |
| 1.3 | `sí  feat/kin-a  en …`, `sí  feat/kin-b  en …`, exit 0 both; `feature kin-c --done` → `error: hay varias ramas «kin-c»: fix/kin-c, docs/kin-c; elige una con --kind`, exit 1. Live: `sí  fix/remote-base  existe: se reabre en …` | `crates/cli/src/workspace.rs:3364`, `:3389`, `:3425`, yes; `:3453` (deliver) added with the change; `:3487` a guard, passing before | `sí  fix/kin-a  existe: se reabre en …`, no ref written; `error: hay varias ramas «kin-b»: fix/kin-b, docs/kin-b; elige una con --kind`, exit 1; with only `copia/a/fix/kin-d` on origin, `sí  fix/kin-d  en …  desde origin/main`; `inovacc_sounding_kin-c: carpeta quitada, rama fix/kin-c borrada`, exit 0. Live: `sí  fix/remote-base  existe: se reabre en …` | proven |
| 1.4 | `sí  docs/x  en …  desde main`; with `--from fix/remote-base`, `créala con: sounding feature x --repo inovacc/sounding --kind docs --estimate <duración>`: no `--from`. BUG-62: `no  docs/x: la base no-such-branch no existe en este repositorio`, exit 1. BUG-45: `submódulos traídos`, `shared/gate` holds `Cargo.toml` | `crates/cli/src/workspace.rs:3501`, `:3513`, yes | `sí  docs/x  en B:\platform\worktrees\inovacc_sounding_x  desde origin/main`; with `--from fix/remote-base`: `desde origin/fix/remote-base` and `créala con: sounding feature x --repo inovacc/sounding --kind docs --from fix/remote-base --estimate <duración>`; a creation on scratch: `feature  fix/kin-c  en …  desde origin/main`, `submódulos traídos`; `no  docs/x: la base no-such-branch no existe en este repositorio`, exit 1 | proven (B-90 c, d); BUG-62 and BUG-45 already built |
| 1.5 | `se queda     inovacc_sounding_hld-a  …  archivos que git ignora y ningún build rehace (docs/.project/)`, then `sí  fix/hld-b  en …`, exit 0 | - | the Before shows the expected lines | already built |

**Amendments to wave 1**

| Date | What changed | Why |
|---|---|---|
| 2026-12-18 | the index with no workstream of 1.2 is `<scratch>\w1\noreg\i.sqlite`, in a folder of its own | the projects folder is kept beside the index, so two indexes in one folder share it: the first run answered for the scratch home |
| 2026-12-22 | the scratch proofs of 1.3 and 1.4 ran on a new scratch home, `<scratch>\w1b` (a bare clone of the base checkout as origin, a home clone, a second clone, its own index), with `kin-d` added for the longer-name case; the compiles and test runs are Quilate's, not the session's | the scratch home of 2026-12-18 had lost git objects to the temporary folder's cleanup (`fatal: missing object …`), so its answers proved nothing; the operator's rule of 2026-12-18 gives every compile and test run to Quilate |
| 2026-12-22 | 1.3 gains a test of `--deliver` (`deliver_without_a_kind_takes_the_kind_of_the_worktree_of_that_name`), written with the change and not seen failing | decision 7 moves the kind of `--deliver` into `deliver`; the wave's block named no test for it |

### Wave 2: a listing answers with the refs of the last fetch and does not say so

* **Kind:** fix · **Depends on:** wave 1 (same file, `crates/cli/src/workspace.rs`) · **Branch:** `fix/listings-ask-the-remote`
* **Done-signal:** on a scratch copy whose remote moved with no fetch in the clone, `sounding worktrees` and `janitor --all` say which answers are older than the remote and name the command that fetches, and the clone's references stay as they were; a remote that never answers stops after 30 s; the base is the remote's default branch with or without a local branch of that name; the end of a worktree follows what its folder holds.
* **Real data:** scratch homes of `inovacc/sounding`, made afresh for each item's Before and After; the live home, read-only, for the time of 2.3.
* **Needs the operator:** nothing. Decision 8 is his to change.
* **Gate:** Quilate: `task check` exit 0 at 1f52d55 (fmt:check, clippy, the workspace's tests: 614 announced, 613 pass, 1 ignored, 0 fail), 2026-12-22; the commits after it change documents only · **Judge:** Codex, read-only, 2026-12-22: `CLEAN` for the diff, the items, the ledger and the job object (no handle leak or double close); one `UNEVIDENCED` on 2.1, the deadline test that does not isolate the job object, which is BUG-174. Its first reading the same day, at 0fb97c5, named the one-repository `--json` a defect: answered by the amendment

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 2.1 | B-90 (a, b) | `git_in` runs git with no deadline and no prompt guard (`crates/cli/src/workspace.rs:1007-1020`). Change: the calls that reach a remote set `GIT_TERMINAL_PROMPT=0` and `GCM_INTERACTIVE=never`, stop after 30 s, end git and the processes it started, and say it; the wait does not depend on the child closing its pipes. `base_ref` resolves `refs/remotes/origin/<base>` in full (`crates/project/src/worktree.rs:117-124` and its readers). The branch of pull request #72 is read for both first | in `workspace.rs`: a remote that never answers gives the line within the deadline (the deadline a parameter, short in the test) and no child process is left; in `worktree.rs`: a tag named `origin/main` does not stand in for the branch | home clone with `core.sshCommand` set to `sleep 300;` and `origin` set to `ssh://nadie/x.git`; `P feature slo-a --repo inovacc/sounding --kind fix --estimate 1h --owner sounding` → `no se pudo traer origin` with `30 s` in the line, after about 30 s, and the feature is made from what the clone has. Before: no answer after 60 s (the session ends its own process) |
| 2.2 | BUG-163 | `base_choice` takes the name in `origin/HEAD` only when a local branch has it (`crates/project/src/worktree.rs:83-90`), so a clone without it keeps the old base. Change: the name is taken when the local branch or `refs/remotes/origin/<name>` exists, and the check of the base in `consult_with_remote` (`:449`) goes through `base_ref`. Every reader of `base_branch` and `base_choice` that needs a local branch (`janitor.rs:244`, `:1368`; `workspace.rs:495`, `:1077`, `:1229`, `:1344`, `:1778`) is read, and says so when there is none | in `worktree.rs`: a clone whose `origin/HEAD` names a branch with no local branch has that base, a creation starts from it, and `--done` judges against it | in `<scratch>\w2\origin.git`, `git branch trunk main` and `git symbolic-ref HEAD refs/heads/trunk`; `P feature trk-a --repo inovacc/sounding --kind fix --estimate 1h --owner sounding` (it fetches) → `desde origin/trunk`; `P worktrees --repo inovacc/sounding` → `(base trunk)` |
| 2.3 | BUG-159, BUG-127 (a) | `worktrees` lists with no word about the remote (`crates/cli/src/workspace.rs:1759-1771`, `:1854-1900`); `janitor` warns for named repositories only (`stale_origin_line`, `:1086-1111`, `:2380`). Change (decision 8): one `git ls-remote --symref origin` per repository with a worktree gives its default branch, the tip of its base and the branches it still has. A worktree whose branch was on origin and is not any more is marked «su rama ya no está en origin», and, when what is here cannot show it merged, «sounding worktrees --finish --repo <r> lo trae y lo decide». A base that moved gets the line `stale_origin_line` gives, and a remote that does not answer says so. `--all` asks in a pool of six, as the scan reads (`crates/cli/src/lib.rs:1027`), and only repositories with a worktree record. `janitor --all` does it for the repositories it prints. `--json` gains one field per repository for the same facts. The line that asks for a push says `git push -u origin` (`:1238`) | in `workspace.rs`: after a merge and a deletion on origin with no fetch, both forms of `worktrees` mark the row and `git for-each-ref` is the same before and after; with origin unreachable the rows are listed and marked; `janitor --all` gives the `aviso` line; `--json` has the field | features `gon-a` and `gon-b`, one commit each, pushed; `gon-a` merged elsewhere and deleted on origin; `P worktrees --repo inovacc/sounding` → the row of `gon-a` holds `su rama ya no está en origin`, the row of `gon-b` does not, and `aviso: origin/main de esta copia no es la punta del remoto`; `P worktrees --all` → the same mark; `P janitor --all` → the same `aviso`; `git for-each-ref` of the home clone is the same before and after the three. Then `P worktrees --finish --repo inovacc/sounding` → the folder of `gon-a` is gone. Live: the time of `S worktrees --all` beside the installed program's (`today:` 40.8 s) |
| 2.4 | BUG-158, BUG-167 | none: built. One count, `dirty_count` (`crates/project/src/worktree.rs:602-652`), that leaves out a file whose only difference is its line endings (`:631-650`) | none: proof only. The existing test `a_file_modified_only_in_its_line_endings_is_not_uncommitted_work` covers the second part | feature `cnt-a` with `README.md` edited and `nuevo.txt` added: `P worktrees --repo inovacc/sounding` → `2 sin commit`; `P feature cnt-a --repo inovacc/sounding --done` → `tiene 2 archivos sin commit: el worktree se queda`. For BUG-167: `other` commits `le/.gitattributes` holding `* -text` with LF and pushes; `git config core.autocrlf true` in the home clone; feature `le-a`, where `git status --short` shows ` M le/.gitattributes`; `P worktrees --repo inovacc/sounding` → its row reads `limpio`; `P feature le-a --repo inovacc/sounding --done` → `carpeta quitada` |
| 2.5 | BUG-151, BUG-78, BUG-29 | none: built. A `.scripts` the repository versions is not archived (`crates/project/src/worktree.rs:918-935`); a folder with no file is a leftover (`:153`, `crates/cli/src/workspace.rs:1787`, `:1907`); a folder that is not this record's worktree stays (`foreign_checkout`, `worktree.rs:1271`) | none: proof only. The existing tests `finish_and_the_janitor_sweep_remove_an_empty_leftover_and_its_record` and `a_worktree_record_rewritten_to_name_another_folder_removes_nothing_there` cover the last two | `other` commits `.scripts/00-A_gates.ps1` (forced past the ignore rule) and pushes; feature `scr-a`; `P feature scr-a --repo inovacc/sounding --done` → `carpeta quitada`, and there is no `.scripts\analytics\inovacc_sounding_scr-a` in the home clone. Feature `lft-a`, its folder emptied and kept: `P worktrees --repo inovacc/sounding` → `carpeta vacía`; `P worktrees --finish --repo inovacc/sounding` → `resto vacío: carpeta y registro quitados`. Feature `frn-a`, its record's `gitdir` file rewritten to `<scratch>\w2\foreign\.git` (a clean clone): `P feature frn-a --repo inovacc/sounding --done` → `no es un worktree enlazado, se queda`, and `<scratch>\w2\foreign` keeps its files |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 2.1 | home clone with `core.sshCommand` `sleep 300;` and origin `ssh://nadie/x.git`: `feature slo-a …` gave no line in 60 s; the session ended its own process (exit 124 after 62 s) (2026-12-22, installed build of ece31c0) | `crates/cli/src/workspace.rs:4525`; yes (Quilate at a3c3ff2: «el plazo era de 2 s y la llamada tardó 7.63 s»). `crates/project/src/worktree.rs:3500`, `:3512`; yes («fix/one started at the tag origin/main», «… was measured against the tag»). The deadline test does not tell the job object from `taskkill`: Quilate made `Job::end` return false at 1f52d55 and the test still passed | build of 1f52d55 (SHA-256 A29FADE2…), same scratch home: `aviso: no se pudo traer origin: git fetch --prune origin: sin respuesta en 30 s, se detuvo`, then `feature  fix/slo-b  en …  desde origin/main` (64 s in all); `sleep.exe 300` processes alive: 0 before, 0 after. With the build of 0fb97c5 (`taskkill /T` only) the same run left one `sleep.exe 300` alive with no parent. Listing with that origin: `aviso: origin no contestó: el listado es de lo último que se trajo` and both rows, 42 s. (b): a tag `origin/main` at `0f74bf2` in a scratch home; `feature  fix/tag-a  …  desde origin/main` and the branch is at `501b2c3`, the remote branch; its row reads `ya en la base` | proven |
| 2.2 | with `origin/HEAD` → `refs/remotes/origin/trunk` after the fetch: `feature  fix/trk-a  en …  desde origin/main`; `worktrees` → `(base main)` | `crates/project/src/worktree.rs:3551`, `:3563`, `:3579`; yes (Quilate at a3c3ff2: «the old local base was kept», «fix/trk-a started at the local main», «judged against the local main») | build of 0fb97c5 (SHA-256 41A35202…), fresh scratch home, origin's HEAD on `trunk`, no local `trunk`: `feature  fix/trk-a  en …\inovacc_sounding_trk-a  desde origin/trunk`; `worktrees` → `(base trunk)` and `fix/trk-a  abierto  limpio  ya en la base`; `--done` → `inovacc_sounding_trk-a: carpeta quitada, rama fix/trk-a borrada` | proven |
| 2.3 | `gon-a` merged and deleted on origin, no fetch here: both rows `abierto      limpio           1 commits por delante`, no mark, no `aviso`, in `worktrees --repo`, `worktrees --all` and `janitor --all`; `git for-each-ref` the same before and after. Live: `worktrees --all` took 41 s | `crates/cli/src/workspace.rs:4650`, `:4673`, `:4691`, `:4708`, `:4733`, `:4824`; yes (Quilate at a3c3ff2: the six failed, among them «no se dice que origin no contestó», «el JSON no tiene el campo remote», «falta `git push origin feat/login`») | build of 0fb97c5, fresh scratch home, `gon-a` merged and deleted on origin, no fetch. `worktrees --repo`: `aviso: origin/main de esta copia no es la punta del remoto`, `inovacc_sounding_gon-a  fix/gon-a  abierto  limpio  1 commits por delante, su rama ya no está en origin`, the row of `gon-b` without it, and `sounding worktrees --finish --repo inovacc/sounding lo trae y lo decide`. `worktrees --all`: the same `aviso` and `abierto  inovacc_sounding_gon-a  fix/gon-a  su rama ya no está en origin`. `janitor --all`: the same `aviso`. `worktrees --all --json`: `"remote": [{"answered": true, "base_moved": true, "default": "main", "gone": ["fix/gon-a"], …}]`. `git for-each-ref` the same before and after the four. Then `worktrees --finish`: `quitado  inovacc_sounding_gon-a  fix/gon-a`, `quitados: 1`. Live, read-only: `worktrees --all` took 38 s (installed program: 41 s) and marked `hubblr-absorb` and `inovacc-core_billing_url-advisory` as gone from origin. Not run on real data: origin unreachable in a listing (its test only) | proven; the unreachable-origin part built, by its test |
| 2.4 | `inovacc_sounding_cnt-a  fix/cnt-a  abierto  2 sin commit`, then `… tiene 2 archivos sin commit: el worktree se queda`. BUG-167: the setup gave no modified file (`git status --short` empty), so its line was not seen; `le-a` read `limpio` and `--done` said `carpeta quitada, rama fix/le-a borrada` | - | BUG-158: the Before shows the expected lines. BUG-167: not shown on real data, see the amendment | BUG-158 already built; BUG-167 built (its existing test), not proven |
| 2.5 | `inovacc_sounding_scr-a: carpeta quitada, rama fix/scr-a borrada`, no `.scripts\analytics` in the home clone; `inovacc_sounding_lft-a  -  resto vacío  carpeta vacía`, then `quitado  inovacc_sounding_lft-a  (resto vacío: carpeta y registro quitados)`; `…\foreign no es un worktree enlazado, se queda`, and `foreign` keeps its 16 entries | - | the Before shows the expected lines | already built |

**Amendments to wave 2**

| Date | What changed | Why |
|---|---|---|
| 2026-12-22 | BUG-167's proof of 2.4 is not run as written: it stays covered by its existing test only | with `* -text` in `le/.gitattributes` and `core.autocrlf true`, git reported no modified file in the new worktree, so the state the proof needs did not appear |
| 2026-12-22 | 2.3: the new `remote` field is in `worktrees --all --json` only (`--all --repo <r> --json` gives it for one repository); `worktrees --repo <r> --json` keeps its bare array and does not ask the remote | that form prints an array, so a field per repository would change its shape for whoever reads it (the deprecation rule of `~/.claude/CLAUDE.md`); Codex named it a defect on 2026-12-22, and the shape of that form stays the operator's decision |
| 2026-12-22 | 2.1: at the deadline the processes git started are ended through a Windows job object (`Job`, `crates/cli/src/workspace.rs`), with `taskkill /T /F` only as the fallback; three `#[allow(unsafe_code)]` items, as the repository does elsewhere | the first proof on a scratch home, with the build of 0fb97c5, left `sleep.exe 300` alive with no parent: `taskkill /T` follows parent ids and did not reach it |
| 2026-12-22 | 2.1's deadline test cannot fail for the job object (falsified by Quilate: it passes with `Job::end` disabled); the real run above is what shows it. Filed as a row in `docs/BUGS.md` | in the test the process tree is still whole at the deadline, so `taskkill` reaches it too |
| 2026-12-22 | 2.3 adds a line the block did not name, «aviso: la rama por defecto de origin es X y la base de esta copia es Y», and a `default` key in the JSON entry | the answer of `ls-remote --symref` carries the default branch; not seen on real data in this wave |
| 2026-12-22 | the Before of every item ran with the installed build of ece31c0 (main after wave 1), on one scratch home per item under `<scratch>\w2\{a,b,c,d}`; compiles and test runs are Quilate's | the wave's worktree starts at that commit, and the operator's rule of 2026-12-18 gives every compile to Quilate |

### Wave 3: a copy is judged by something other than what its references hold

* **Kind:** fix · **Depends on:** wave 1 (same file, `crates/cli/src/lib.rs`) · **Branch:** `fix/copies-judged-by-commits`
* **Done-signal:** `sounding keep` does not let go of a copy whose commits no reference of the destination reaches; on the live index, read-only, `sounding duplicates` gives a verdict to each copy whose commits git can read; `sounding repo move <org>/<repo> --dry-run` of a project with two copies names the copy it would move and the ones it would not.
* **Real data:** the live index and repositories, read-only, for 3.2 and 3.3. Scratch repositories for 3.1, the three cases of 3.2, 3.3's first fact and 3.4.
* **Needs the operator:** nothing. No copy of his is deleted: `keep` runs with `--delete` on scratch folders only.
* **Gate:** - · **Judge:** -

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 3.1 | BUG-173 | `keep` takes a tip as held when the object exists in a destination repository (`has_object`, `crates/organize/src/keep.rs:1114-1115`, used at `:626` and `:646`), reachable or not. An object no reference reaches goes at git's next clean-up, after the copy is gone. Change (decision 13): a commit counts when a reference, a stash or `HEAD` of the holder reaches it; what each holder reaches is read once per holder, in one helper that 3.2 uses too. A tag's own object and a file's content count as held when the tag, or a reached commit, holds them | in `keep.rs`: a holder with the commit and no reference to it → «espera», naming the branch, and `--delete` leaves the folder; a holder whose other branch reaches it → «se va» | `<scratch>\w3\dest\o\r` cloned from `<scratch>\w3\src\r`, with the branch `feat/solo` of the copy fetched and then its reference and reflog removed in `dest` (`git cat-file -e` still finds the commit); every commit dated 200 days back; `P keep <scratch>\w3\src --dest <scratch>\w3\dest --delete` → `no tiene: feat/solo`, and the folder is there. Before: «se va» and the folder deleted |
| 3.2 | BUG-95 | `own_commits` (`crates/organize/src/group.rs:549`) gives no count when the canonical history is incomplete or the branch's tip was not indexed, and the copy reads `desconocido` (`:455-462`). Change (decision 9): inside `organize::duplicates` (`crates/organize/src/lib.rs:66`), such a branch is counted with git through 3.1's helper, reftable repositories included (`crates/organize/src/reftable.rs:67-78`); git's error goes in the reason. The window's command reads the rows, releases the index, and compares off the main thread, as `organize_plan` does (`crates/app/src/main.rs:856-863`, `:887-898`) | in `crates/organize`: a branch the index cannot judge with two commits the canonical lacks → `aporta`, 2; one whose commits the canonical holds under another branch → `redundante`; a repository git cannot read → `desconocido` with git's error | `S duplicates` → the line of `B:\platform\dyammarcano\rpm` reads `aporta` (`today:` `desconocido`, and `sounding keep` says `D:\repos no tiene: copia/repos-_origen-github-rpm/wip`); no line holds «historia truncada o sin indexar»; `desconocido` falls from 181 to the copies whose reason is another one (`today:` 5, «commit raíz desconocido») or git's error. The time, before and after (`today:` 28.4 s). Scratch: three clones of one project scanned into `<scratch>\w3\index.sqlite`, then given branches the index did not read: one with two commits the canonical lacks, one whose commits the canonical holds under another branch, one whose objects were removed so git cannot read it; `P duplicates` → `aporta`, `redundante` and `desconocido` with git's error, in that order |
| 3.3 | BUG-145 | `move_repo` refuses a project with more than one copy and names no way on (`crates/cli/src/repocmd.rs:604-610`). Change (decision 10), with the canonical taken from this project's rows only. `blocked` counts uncommitted files with libgit2 (`:511-524`), the count BUG-158 replaced elsewhere: it uses `worktree::uncommitted`. The first fact is reproduced first, or recorded as not reproduced | in `repocmd.rs`, with its fake transfer: two copies → the canonical one is moved and the other is named with its command; `--from` takes the other; a `--from` that is not one of the project's copies is refused before anything | `S repo move dyammarcano/rpm --to inovacc --dry-run` → `carpeta: D:\repos\dyammarcano\rpm ->` and a line with `git -C B:\platform\dyammarcano\rpm remote set-url origin`. `today:` «error: dyammarcano/rpm está más de una vez: …», exit 1. First fact, scratch: two clones of one project scanned, `git remote set-url origin` to another project in one, `P duplicates` → what it prints is recorded, and a group holding a folder of another project is the defect |
| 3.4 | BUG-153 (a) | none: built. `intake` stops before copying when the folder's `.git` is a file (`crates/organize/src/intake.rs:188-198`) | none: proof only | `<scratch>\w3\gf` with one file and a `.git` file holding `gitdir: ../../.git/modules/shared/x`; `P intake <scratch>\w3\gf --dest <scratch>\w3\dest --delete` → `su .git es un archivo`, and `<scratch>\w3\gf` keeps both files |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 3.1 | scratch `dest\o\r` holds the commit of `feat/solo` (`git cat-file -e` finds it) with no reference to it; `P keep <scratch>\w3\src --dest <scratch>\w3\dest` → `…\src\r [se va] sin cambios, sin stashes y sin commit propio en 90 días; 2 refs en el destino` (build of 1f52d55, the code of main after wave 2; run without `--delete`) | - | - | reproduced |
| 3.2 | live, read-only: `duplicates` in 26 s; 181 lines `desconocido`; 223 lines hold «historia truncada o sin indexar»; `copia  B:\platform\dyammarcano\rpm  21457de886  desconocido  (la rama copia/repos-_origen-github-rpm/wip no se pudo comparar (historia truncada o sin indexar))` | - | - | reproduced |
| 3.3 | live, read-only: `repo move dyammarcano/rpm --to inovacc --dry-run` → `error: dyammarcano/rpm está más de una vez: B:\platform\dyammarcano\rpm, D:\repos\dyammarcano\rpm`, exit 1 | - | - | reproduced |
| 3.4 | `…\w3\gf [se queda] 0 archivos, 0 B -> …; su .git es un archivo (gitdir: ../../.git/modules/shared/x): es el checkout de un submódulo o un worktree y su historia está en otro sitio; no se lleva`, and `gf` keeps `.git` and `one.txt` | - | the Before shows the expected line | already built |

**Amendments to wave 3**

| Date | What changed | Why |
|---|---|---|

### Wave 4: the janitor deletes a branch without keeping its commits

* **Kind:** feat · **Depends on:** wave 2 (same files, `crates/cli/src/workspace.rs` and `crates/project/src/worktree.rs`) · **Branch:** `feat/janitor-archive`
* **Done-signal:** on scratch copies, `janitor --sweep --archive` leaves a tag at the tip of each branch it deletes whose commits the base lacks; and the built rows of the janitor show their lines: its base without a trunk, its broken records, its lists and its log, and each repository it could not sweep.
* **Real data:** scratch homes of `inovacc/sounding`, made afresh for each item's Before and After, and beside it in the same home small repositories made with git: `nohead` (no remote; `main` with one commit, `feat/x` checked out at it, `feat/z` at it), `notrunk` (no remote; `trunk-x` checked out with one commit, `feat/y` one commit ahead, `feat/z` at `trunk-x`), `oldmaster` (its own bare origin; `master` with two commits, `feat/p` one commit ahead and pushed, `feat/q` one commit ahead and not pushed) and `empty` (one commit on `x`, `y` at it, `HEAD` on a `main` with no commit, and a folder `.git\worktrees\ghost` with no `gitdir`).
* **Needs the operator:** nothing.
* **Gate:** - · **Judge:** -

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 4.1 | B-61 | the local sweep deletes a branch and its commits stay only in git's unreachable objects and a log line (`crates/project/src/janitor.rs:423-442`, `:482`); the remote janitor keeps a tag `archive/<name>` first (`crates/cli/src/remote.rs:316-334`). Change: `--archive`, with `--sweep`, writes `refs/tags/archive/<branch>` at the tip and checks it before it deletes a branch the base lacks; a tag of that name on another commit leaves the branch and names it. Without `--archive`, as today | in `janitor.rs`: a named branch with a commit of its own → the tag at its tip and the branch gone; a tag already there on another commit → the branch stays, named; a merged branch gets no tag; `--archive` without `--sweep` is refused | home clone with `feat/arc-a`, one commit, not pushed; `P janitor --repo inovacc/sounding --sweep --branch feat/arc-a --archive` → `archive/feat/arc-a`, `git rev-parse archive/feat/arc-a` gives the old tip, and the branch is gone. Before: the flag is refused as unknown |
| 4.2 | BUG-24 | none: built. `base_choice` (`crates/project/src/worktree.rs:83-103`) and the sweep without a trunk (`crates/project/src/janitor.rs:389`, `:563-565`) | none: proof only. The existing tests `the_base_is_main_then_master_before_the_checked_out_branch_without_origin_head` and `without_a_trunk_only_the_merged_branches_go_and_the_skip_is_said` cover both parts | `P janitor --repo inovacc/nohead` → `base main`, `feat/z` under `ya en la base`, `feat/x` under `en uso por un worktree`; `P janitor --repo inovacc/notrunk --sweep --stale --stale-days 0` → `sin rama troncal (origin/HEAD, main o master): solo las integradas`, `feat/z` gone, `feat/y` and `trunk-x` there |
| 4.3 | BUG-25, BUG-26, BUG-27, BUG-32, BUG-35 | none: built. The sweep clears read-only folders and goes on after a refused branch (`clear_readonly`, `delete_branch`, `crates/project/src/janitor.rs:394`, `:423`); records without `gitdir` are named and removed first (`:61`, `crates/cli/src/workspace.rs:2037`); the three acts are refused while a record's `HEAD` cannot be read (`unreadable_refusal`, `janitor.rs:178`) | none: proof only. The existing tests `a_read_only_directory_under_refs_does_not_stop_the_sweep`, `a_worktree_record_without_gitdir_is_named_and_removed_and_the_sweep_goes_on` and `a_record_without_gitdir_or_a_readable_head_stops_the_three_acts_until_the_sweep_removes_it` cover them | `other` pushes one commit to `main`. In the home clone: `fix/ro-a`, `fix/ro-b`, `docs/lk-a` and `docs/lk-b` at `main`; `attrib +R` on `.git\refs\heads\fix` and `.git\logs\refs\heads\fix`; an empty file `.git\refs\heads\docs\lk-a.lock`; a folder `.git\worktrees\ghost` with an empty `HEAD` and no `gitdir`. `P janitor --repo inovacc/sounding` → `registros de worktree sin gitdir (1): ghost`; with `--sync-main` → `el registro de worktree ghost no tiene gitdir ni un HEAD legible`; with `--sweep` → `docs/lk-a` named as not deleted, the other three and `ghost` gone, exit 0. Then a feature's record with its `gitdir` kept and its `HEAD` emptied: `--sync-main` → `no se puede leer: no se sabe qué rama tiene`, and a sweep deletes no branch. On `oldmaster` with a `ghost`: `--rename-master` is refused naming it |
| 4.4 | BUG-28, BUG-31 | none: built. Every branch is in one list (`crates/cli/src/workspace.rs:2017-2021`); `rename_master` writes the log line first (`crates/project/src/janitor.rs:665`) | none: proof only. The existing tests `inspect_names_pushed_and_recent_branches_and_keeps_the_other_lists` and `rename_master_logs_the_tip_of_master_first_and_does_not_rename_when_the_line_cannot_be_written` cover them | `P janitor --repo inovacc/oldmaster` → `feat/p` under `respaldadas en su remoto, se recrean desde él` and `feat/q` under `recientes, ni integradas ni respaldadas`; `P janitor --repo inovacc/oldmaster --rename-master` → `main` at the old tip of `master`, and the last line of its `.git\sounding-janitor.log` holds that tip, `rename` and `master->main` |
| 4.5 | BUG-30, BUG-33 | none: built. A repository whose sweep fails is recorded under its name and the next one goes on; with one repository the answer is printed and the exit code is 1 (`crates/cli/src/workspace.rs:2118-2280`). `sweep` runs only when there is something to sweep (`:2265-2272`): the `ghost` record of `empty` is that | none: proof only. The existing tests `with_several_repositories_a_failed_sweep_is_named_and_the_next_one_is_still_swept` and `with_one_repository_a_failed_sweep_reports_what_was_already_done_and_fails_the_call` cover them | home clone with `docs/mrg-a` at `main`; `P janitor --repo inovacc/empty --repo inovacc/sounding --sweep` → `la rama base no se puede leer` on a line with `inovacc\empty`, `docs/mrg-a` deleted, exit 0; `P janitor --repo inovacc/empty --sweep --branch y` → `y` shown as deleted beside the same failure, exit 1 |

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

