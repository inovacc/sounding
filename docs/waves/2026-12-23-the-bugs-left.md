<!-- waves head=95904bc date=2026-12-23 branch=docs/waves-2026-12-23 -->
# Waves: the bugs left open on 2026-12-23

* **Repository:** inovacc/sounding · **Base:** main at 95904bc, the commit the registers were read at
* **Status:** draft, not reviewed
* **Seats:** gate `task check` run by the session inside a turn of Quilate's CLI · judge Codex · branches Sounding · review EGM stage 5
* **Register reading:** `docs/BUGS.md` rev 164 read by its words as `docs/waves/2026-12-22-what-the-proofs-found.md`
  reads it: a row with a `Changed` note that ends in `pendiente de confirmación humana` waits for the operator's
  verdict and has no work left for a session, unless its note names a part still open. `docs/BACKLOG.md` rev 083: its
  open rows are counted and not read again (the operator's goal of 2026-12-22 names the bugs). No repair of a register
  in this branch.

## Goal

A repository whose older history is missing, or whose references are a reftable, is in the index like any other, and one
command brings the missing history from its origin. A delivery made without a folder ends its local branch and never
merges a pull request into a base other than the one it says. `new` puts a platform domain in the organization that
holds the platform's domains. The lines two or more repositories share can be asked for by name. On a machine where
Sounding came from its installer, a new terminal finds it.

Checked by: the proof of each item in the ledgers below. Whether that is what was wanted is the operator's answer:
pendiente de confirmación humana.

## Rows in this run

| Row | Register | Item | Acceptance parts |
|---|---|---|---|
| BUG-188 (a) | BUGS | 1.1, 1.3 | `scan` indexes a repository whose history is cut without a mark and says how many earlier commits are missing; an act brings them from `origin`, or marks the boundary when origin cannot give them |
| BUG-188 (b) | BUGS | 1.2 | `scan` indexes a repository whose references are a reftable |
| BUG-178 | BUGS | 2.1, 2.2 | a delivery without a folder ends the local branch of that name when the base holds it; an open pull request whose base is not the local base is refused before the merge, with both names |
| BUG-72 | BUGS | 3.1 | `new` for a platform domain ranks `inovacc-core` first |
| BUG-74 | BUGS | 4.1 | for a named set of repositories: the lines only each one holds, the lines common to each pair and to all |
| BUG-16 | BUGS | 4.2 | a folder or a disk is described: what each entry holds, its size, code without a `.git`, bundles, archives (proof only: `map` prints it today) |
| BUG-186 | BUGS | 5.1, 5.2, 5.3 | after the installer, a new terminal finds `sounding`; the uninstaller takes its folder off the PATH; the window offers the plugin when a host is there without it |

6 rows.

## Not in this run

Open rows at 24f2b7a were 260 (`docs/waves/2026-12-22-what-the-proofs-found.md`, "Not in this run"). Filed since: 11
(BUG-182 to BUG-191, B-96). 260 + 11 = 271.
In this run 6 · in an undelivered wave of an earlier file 0 · excluded below 176 · not reached 89.
6 + 0 + 176 + 89 = 271.

| Row | Class | Why |
|---|---|---|
| the 164 rows excluded in `docs/waves/2026-12-22-what-the-proofs-found.md` | as that file classes them | unchanged |
| BUG-177, BUG-179, BUG-180, BUG-181 | verdict owed | that file took them (PRs #165 to #167); the parts it leaves open are named in it |
| BUG-182, BUG-183, BUG-184, BUG-185, BUG-187, BUG-189, BUG-190, BUG-191 | verdict owed | each carries its change and its pull request |

Not reached (89): the 88 open rows of `docs/BACKLOG.md` that file counted, and B-96. They are not bugs.

Parts left open of rows in this run:

* BUG-178: the first report (a squash merge on inovacc-core/ai) was not reproduced; its cause stays a hypothesis.
* BUG-188: a repository opened by libgit2's functions elsewhere (`organize`, the window's file views) still answers that
  it cannot open a reftable one. Item 1.2 makes it visible to what reads the index, not writable.

## Decisions taken by default

| # | Decision | Default taken | Whose it is |
|---|---|---|---|
| 1 | 1.3 on the 33 repositories under `D:\repos` | the command only adds objects and remote-tracking references; it moves no branch and touches no working tree. After the merge it runs on one of the 33 first, is read, and then on the rest, with each result in the report | session's; the operator can stop it |
| 2 | 1.3, a commit with one parent there and one missing | `.git/shallow` cuts every parent of a commit it names, so marking it would leave the parent that is there unreachable, and git may prune it. Such a repository is never marked: `git fetch --refetch` is tried, and when it fails the repository is left as it was and said | session's |
| 3 | 3.1, how an organization is known | by the words most of its projects use about themselves, read from their READMEs as today; no list of organizations in the code or in a file | session's |
| 4 | 4.1, which lines count | lines with at least one letter or digit, trailing blanks removed, from the text files of the commit the index holds; the files `synergy` already leaves out stay out. Counted as a multiset: a line three times here and twice there is two in common | session's |
| 5 | 5.x reaches other machines | only with a release, which is the operator's act; the wave ends with the installer built and run in a virtual machine | operator's |

## Work Breakdown

`S` is the console program the wave's worktree builds (`task build:cli` inside a Quilate turn), copied to
`<scratch>\w<k>\S.exe`; `<scratch>` is `C:\Users\dyamm\AppData\Local\Temp\claude\s\869848204540\scratchpad`. An expected
line is matched as a substring. Every proof that writes runs on scratch copies with an index of its own; a copy of the
live index is read, never the live one.

| Wave | Cause | Kind | Items | Depends on |
|---|---|---|---|---|
| 1 | a repository libgit2 cannot walk whole is kept out of the index | fix | 3 | - |
| 2 | a delivery without a folder trusts what it did not read | fix | 2 | - |
| 3 | `new` reads each project of an organization and never the organization | fix | 1 | - |
| 4 | a question about lines or about a folder has no command | feat | 2 | - |
| 5 | the installer leaves a program no terminal finds | feat | 3 | - |

### Wave 1: a repository libgit2 cannot walk whole is kept out of the index

* **Kind:** fix · **Depends on:** nothing · **Branch:** `fix/index-incomplete-history`
* **Done-signal:** a scratch copy of `pi-hole\tre` and one of `london-bridge\operation`, both `broken_refs` today, are indexed by `scan`; `mend` then brings the missing history of the first and `git rev-list --all` answers with exit 0.
* **Real data:** under `<scratch>\w1`, `robocopy` copies of `D:\repos\pi-hole\tre` (one missing parent, no `.git\shallow`) and of `D:\repos\london-bridge\operation` (reftable).
* **Needs the operator:** nothing.
* **Gate:** - · **Judge:** -

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 1.1 | BUG-188 (a) | `read_commits` (`crates/git/src/lib.rs:778-800`) walks with libgit2's `revwalk`, which fails at the first parent that is not there, so `snapshot` (`:655`) fails and `diagnose` (`:129`) records `broken_refs`. Change: when the walk fails with `NotFound`, the commits are read by a walk of its own from HEAD by committer time, a parent that is not there is counted and not followed, and the answer is `truncated`. `RepoSnapshot` gains `missing_parents`; `root_commit` (`:738`) is then `None`, as for a shallow clone, so two cut copies are never called one project by their edge. `scan` prints, beside the repository, «le faltan N commits anteriores: `sounding mend <carpeta>`». A HEAD commit that is itself missing fails as today. `save_snapshot` already deletes the unreadable row (`crates/index/src/lib.rs:1105`). What reads `commits_truncated` to judge a copy is read before the change: `keep` and `release` must hold such a copy as they do today (`crates/organize/src/release.rs:259`, `:287`) | `crates/git`: a repository of three commits whose first object file is removed gives two commits, `missing_parents` 1, no `root_commit`; the same with HEAD's own object removed fails. `crates/organize/tests/keep_flow.rs`: a full copy beside such a home waits | `S scan <w1>\tre` → `1 indexed, 0 unreadable` and `le faltan 1 commits anteriores` |
| 1.2 | BUG-188 (b) | `open` (`crates/git/src/lib.rs:359`) fails on `extensions.refstorage = reftable`. `crates/organize/src/reftable.rs` already opens such a repository and reads its references with the `github` crate, which `crates/git` also depends on (`crates/git/Cargo.toml:14`). Change: `snapshot` falls back to that reader for HEAD, references, commits and the files of HEAD's tree; the working tree's state is `None` (unknown), which the index already keeps as unknown and never as clean | `crates/git`: a repository made with `git init --ref-format=reftable` and two commits gives its HEAD, its branch, its files and both commits, and `dirty_count` `None` | `S scan <w1>\operation` → `1 indexed, 0 unreadable` |
| 1.3 | BUG-188 (a) | a new command, `sounding mend <folder> [--apply]`: every repository under `folder` with a missing parent, reached from any reference and not only from HEAD, with how many and its `origin`. Without `--apply` nothing is written. With it, per repository: a commit all of whose parents are missing is written to `.git\shallow` and `git fetch --unshallow origin` runs; if the fetch fails, the mark stays, which is what the repository truly is. A commit with some parent present takes decision 2's path. Git is run as `git_remote` runs it (`crates/cli/src/workspace.rs:1328`: no prompt, a deadline), with a deadline of its own for a whole history. An existing `.git\shallow` is added to, never replaced. Branches, HEAD, the index and the working tree are not touched | `crates/organize`: with a local bare origin, a repository missing one parent gets its whole history and its branches do not move; with an origin that is gone, it ends marked and `git fsck` accepts it; a merge commit with one parent missing and a dead origin is left byte for byte as it was | `S mend <w1>\tre` → `falta 1`, and `.git\shallow` is not there; `S mend <w1>\tre --apply` → `historia completa`; then `git -C <w1>\tre rev-list --all` exits 0 and `git status --short` prints what it printed before |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 1.1 | - | - | - | - |
| 1.2 | - | - | - | - |
| 1.3 | - | - | - | - |

### Wave 2: a delivery without a folder trusts what it did not read

* **Kind:** fix · **Depends on:** nothing · **Branch:** `fix/deliver-without-folder`
* **Done-signal:** in tests with the forge replaced, a delivery without a folder leaves no local branch the base holds, and a pull request into another base is refused before any merge.
* **Real data:** the tests' repositories, staged with git and a bare origin (no pull request is merged on GitHub for a proof). This wave's own delivery is made without its folder, which shows 2.1 on GitHub.
* **Needs the operator:** nothing.
* **Gate:** - · **Judge:** -

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 2.1 | BUG-178 | `deliver_without_worktree` (`crates/cli/src/workspace.rs:1995`) merges, updates the base and deletes the remote branch, and never looks at the local branch of that name. Seen on 2026-12-23, after PR #168 was delivered this way: nothing is said of the local branch `fix/npm-check-updates`, and it is still there. Change: after `update_base` (`:2205`) and before the remote branch is deleted, the local branch is judged by the checks `worktree::done` (`crates/project/src/worktree.rs:1559`) applies to one, and deleted when the base holds it, by commits or by content; otherwise it stays and one line says why. A branch checked out anywhere is not deleted | in `workspace.rs`: a merged branch with no folder is gone locally; one with a commit that was not pushed stays and is named; one checked out in the main folder stays and is named | this wave's delivery → `rama: fix/deliver-without-folder borrada, ya está en main` |
| 2.2 | BUG-178 | `PrInfo` (`crates/cli/src/workspace.rs:767`) has no base, and the query of `open_prs` (`:973`) does not ask for it. Both deliveries (`:1875`, `:1995`) then merge the open pull request and count the branch against the local base. Change: the query asks for `baseRefName`, and `PrInfo` carries it; when it is not the local base, nothing is merged and the error names both. Without `--merge` the line that names the pull request says its base | in `workspace.rs`, for both paths: a pull request into `release` with the local base `main` → an error with both names, the forge's merge never called, folder and branches as they were | the test is the proof (decision: no pull request into another base is made on GitHub for it) → `el pull request va a release y la base aquí es main` |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 2.1 | - | - | - | - |
| 2.2 | - | - | - | - |

### Wave 3: `new` reads each project of an organization and never the organization

* **Kind:** fix · **Depends on:** nothing · **Branch:** `fix/new-knows-the-organization`
* **Done-signal:** the dry run below puts `inovacc-core` first, and says why in words a person can check.
* **Real data:** the live home `B:\platform`, read only (`--dry-run` creates nothing).
* **Needs the operator:** nothing.
* **Gate:** - · **Judge:** -

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 3.1 | BUG-72 | `suggest` (`crates/project/src/catalog.rs:199`) scores an organization by its three projects most like the brief and by the share built with the same stack. `inovacc-shared` wins on the stack (26 of 29 in Rust, against 13 of 22) and on one project named `platform`. What tells the two apart is not read: at least ten of the 22 projects of `inovacc-core` describe themselves with «domain» and «platform», and few elsewhere do. Change: a third term, over the words of the brief: the share of the organization's projects that use the word, less the share in the other organizations together, never below zero; the best two words count. An organization of fewer than four projects gets none of it. The reason is printed: «N de M proyectos dicen «domain»» | in `catalog.rs`: an organization of ten whose projects say «domain of the platform» wins over one with more of the same stack and one project named `platform`; an organization of two projects gains nothing by it; the two tests of today (`:385`, `:413`) keep their answers | `S new connect --kind service --stack rust --about "platform domain that connects external services" --why "the platform needs one place for the connections" --dry-run --yes` → `1. inovacc-core`; today: `1. inovacc-shared       se parece a platform, vault, net; 26 de 29 proyectos en rust`. Read too, and expected unchanged in its first place: `S new retry --kind library --stack rust --about "retries with backoff shared by every client" --why "each product wrote its own" --dry-run --yes` |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 3.1 | - | - | - | - |

### Wave 4: a question about lines or about a folder has no command

* **Kind:** feat · **Depends on:** nothing · **Branch:** `feat/synergy-between`
* **Done-signal:** one command answers the operator's question of 2026-11-20 about docket, lumi-browser and vagaluz.
* **Real data:** a copy of the live index, and the three repositories under `B:\platform\inovacc`, read only.
* **Needs the operator:** nothing.
* **Gate:** - · **Judge:** -

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 4.1 | BUG-74 | `synergy` (`crates/cli/src/lib.rs:348`, `crates/synergy/src/lib.rs:200`) compares whole files by the id of their contents, so two files that share most lines share nothing. Change: `sounding synergy --between <repo> <repo> [<repo>…]`. The files are those the index holds for each repository's HEAD, without `boilerplate` (`crates/synergy/src/lib.rs:32`), their text read by blob (`git::blob_text`, `crates/git/src/lib.rs:449`); lines as decision 4 says. Printed: per repository its lines and those no other holds; per pair and for all, the lines in common; how many files were left out for not being text or for their size. `--json` gives the same. A name that is not in the index, or that two repositories have, is refused with the candidates. Lines are kept as 64-bit hashes with counts, not as text | in `crates/synergy`: three small sets with known counts, a line repeated in one and not in the other, a set compared with itself (nothing of its own); in `crates/cli`: an unknown name and an ambiguous one | `S synergy --between docket lumi-browser vagaluz` → one line per pair with a count above zero for docket and lumi-browser, where today's report has no such pair. The counts are not expected to equal the reporter's, which came from `git diff --no-index -M` over three folders |
| 4.2 | BUG-16 | none: `map` lists each entry with its size, repositories, loose code, bundles and archives | none | `sounding map "B:\to review repos"` printed 8 entries on 2026-12-23, in 4 min 17 s. The row's own case is `B:\` whole: `sounding map B:\` → names `picture_describer`, `others` and the `.bundle` file, or says they are gone. It is slow and reads only: run once, in the background |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 4.1 | - | - | - | - |
| 4.2 | - | - | - | - |

### Wave 5: the installer leaves a program no terminal finds

* **Kind:** feat · **Depends on:** nothing · **Branch:** `feat/installer-path`
* **Done-signal:** in a virtual machine, after the installer, a new PowerShell answers `sounding path`; after the uninstaller, the user's PATH is what it was.
* **Real data:** the installer the wave builds (`task package`), run in a Planchet virtual machine; the tests write to a scratch registry key and never to the user's PATH.
* **Needs the operator:** nothing for the wave. A release, for any other machine to get it.
* **Gate:** - · **Judge:** -

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 5.1 | BUG-186 | a new command, `sounding path [--add \| --remove]`: whether the program's own folder is in the user's `Path` (`HKCU\Environment`) and which `sounding` a new terminal finds first. `--add` appends it; `--remove` takes out that entry only. The value keeps its type (`REG_EXPAND_SZ` or `REG_SZ`) and its other entries byte for byte; entries are compared without case and without a last slash; nothing is written when nothing changes or when the value cannot be read; `WM_SETTINGCHANGE` afterwards. First step, before any change: whether a terminal waits for the installed program, which is a window program (`crates/app/src/main.rs:6`, `:1946-1956`), and whether the console one has to be packed beside it | over a scratch key: added once when asked twice; `REG_EXPAND_SZ` with `%USERPROFILE%` kept; an absent value; a value over 2048 characters; removal of an entry in the middle; an unreadable value writes nothing | in the machine: `sounding path` → `está en el PATH` |
| 5.2 | BUG-186 | `bundle` in `crates/app/tauri.conf.json` has no `installerHooks`. Change: hooks that run `sounding.exe path --add` after an install and `path --remove` before an uninstall. The order the updater runs them in is read in tauri's template first: an update must end with the folder on the PATH | none in the repository: the installer is the test | in the machine: install → a new PowerShell runs `sounding path`; install again over it → one entry; uninstall → the PATH as before |
| 5.3 | BUG-186 | `plugin status` already says when a host is there without the plugin (BUG-185). Change: the window says it once, with one button that runs what `plugin install` runs, and a way to say no that is kept | in `crates/app` and `ui`: the notice shows for a host without the plugin, not for one with it, and not after a no | in the machine, by Motus: the notice, the button, then `plugin status` → the plugin named |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 5.1 | - | - | - | - |
| 5.2 | - | - | - | - |
| 5.3 | - | - | - | - |

## Amendments

| Date | What changed | Why |
|---|---|---|
