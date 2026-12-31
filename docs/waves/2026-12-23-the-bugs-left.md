<!-- waves head=95904bc date=2026-12-23 branch=docs/waves-2026-12-23 -->
# Waves: the bugs left open on 2026-12-23

* **Repository:** inovacc/sounding · **Base:** main at 95904bc, the commit the registers were read at
* **Status:** sealed 2026-12-23
* **Seats:** gate `task check` run by the session inside a turn of Quilate's CLI · judge Codex (`codex_plan.md`) · branches Sounding · review EGM stage 5 (`goldfish_review_report.md`)
* **Register reading:** `docs/BUGS.md` rev 164 read by its words as `docs/waves/2026-12-22-what-the-proofs-found.md`
  reads it: a row with a `Changed` note that ends in `pendiente de confirmación humana` waits for the operator's
  verdict and has no work left for a session, unless its note names a part still open. `docs/BACKLOG.md` rev 083: its
  open rows are counted and not read again (the operator's goal of 2026-12-22 names the bugs). No repair of a register
  in this branch.

## Goal

A repository whose older history is missing, or whose references are a reftable, is in the index like any other, and no
copy is let go against a home whose history is cut without a mark. A delivery made without a folder ends its local
branch and never merges a pull request into a base other than the one it says. `new` puts a platform domain in the
organization that holds the platform's domains. The lines two or more repositories share can be asked for by name. On a
machine where Sounding came from its installer, a new terminal finds it.

Checked by: the proof of each item in the ledgers below. Whether that is what was wanted is the operator's answer:
pendiente de confirmación humana.

## Rows in this run

| Row | Register | Item | Acceptance parts |
|---|---|---|---|
| BUG-188 (a) | BUGS | 1.1, 1.3 | `scan` indexes a repository whose history is cut without a mark and says at how many points it is cut; `keep` and `release` hold a copy that has what comes before the cut |
| BUG-188 (b) | BUGS | 1.2 | `scan` indexes a repository whose references are a reftable |
| BUG-178 | BUGS | 2.1, 2.2 | a delivery without a folder ends the local branch of that name when the base holds it; an open pull request whose base is not the local base is refused before the merge, with both names |
| BUG-72 | BUGS | 3.1 | `new` for a platform domain ranks `inovacc-core` first |
| BUG-74 | BUGS | 4.1 | for a named set of repositories: the lines only each one holds, the lines common to each pair and to all |
| BUG-16 | BUGS | 4.2 | a folder or a disk is described: what each entry holds, its size, code without a `.git`, bundles, archives (proof only: `map` prints it today) |
| BUG-186 | BUGS | 5.1, 5.2, 5.3, 5.4 | after the installer, a new terminal finds `sounding` and waits for it; the uninstaller takes its folder off the PATH; the window offers the plugin when a host is there without it |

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
The one open GitHub issue, #1 «orchestration aproach», states no acceptance and is not counted above. The repository has no `docs/ROADMAP.md`.

Parts left open of rows in this run:

* BUG-188 (a), the act that brings the missing history from `origin`: decision owed. `AGENTS.md:91-92` says that no code
  path may write to or fetch into a repository the app analyses, and each exception to it carries the operator's word.
  Decision 1 has what was seen and the form proposed. Until his word, nothing is built.
* BUG-178: the first report (a squash merge on inovacc-core/ai) was not reproduced; its cause stays a hypothesis.
* BUG-188 (b): what opens a repository with libgit2 elsewhere (the window's file views) still answers that it cannot
  open a reftable one. Item 1.2 makes it visible to what reads the index, not writable.

## Decisions taken by default

| # | Decision | Default taken | Whose it is |
|---|---|---|---|
| 1 | Whether Sounding may bring the missing history into the 33 cut repositories under `D:\repos` | not built. Proposed form, if he says yes: a command that only reports without `--apply`; with it, only under the destination; `git fetch --refetch origin` with `--refmap=`, `--no-tags`, `--no-prune`, `--no-recurse-submodules` and automatic maintenance off, so that no reference moves; the parents read again afterwards; the boundary written to `.git\shallow` only when origin answered, or no longer exists, and a commit still has every parent missing. Seen on scratch copies of `pi-hole\tre`: `--refetch` alone ends with the whole log | operator's |
| 2 | 3.1, how an organization is known | by the words most of its projects use about themselves, read from their READMEs as today; no list of organizations in the code or in a file | session's |
| 3 | 4.1, which lines count | lines with at least one letter or digit, trailing blanks removed, from the text files of the commit the index holds. The files `synergy` already leaves out stay out, and so do lock files (`Cargo.lock`, `package-lock.json`, `pnpm-lock.yaml`, `yarn.lock`, `go.sum`), which are counted on a line of their own. A multiset: a line three times here and twice there is two in common | session's |
| 4 | 5.x reaches other machines | only with a release, which is the operator's act; the wave ends with the installer built and run in a virtual machine | operator's |

## Work Breakdown

`S` is the console program the wave's worktree builds (`task build:cli` inside a Quilate turn), copied to
`<scratch>\w<k>\S.exe`; `<scratch>` is `C:\Users\dyamm\AppData\Local\Temp\claude\s\869848204540\scratchpad`. `DB` is
`--db <scratch>\w<k>\index.sqlite`. An expected line is matched as a substring. Every proof that writes runs on scratch
copies with an index of its own; a copy of the live index is read, never the live one.

| Wave | Cause | Kind | Items | Depends on |
|---|---|---|---|---|
| 1 | a repository libgit2 cannot walk whole is kept out of the index | fix | 3 | - |
| 2 | a delivery without a folder trusts what it did not read | fix | 2 | - |
| 3 | `new` reads each project of an organization and never the organization | fix | 1 | - |
| 4 | a question about lines or about a folder has no command | feat | 2 | - |
| 5 | the installer leaves a program no terminal finds | feat | 4 | - |

### Wave 1: a repository libgit2 cannot walk whole is kept out of the index

* **Kind:** fix · **Depends on:** nothing · **Branch:** `fix/index-incomplete-history`
* **Done-signal:** a scratch copy of `pi-hole\tre` and one of `london-bridge\operation`, both `broken_refs` today, are indexed by `scan`; and `release` holds a full copy whose home is cut below its tip without a mark.
* **Real data:** under `<scratch>\w1`, `robocopy` copies of `D:\repos\pi-hole\tre` (one missing parent, no `.git\shallow`) and of `D:\repos\london-bridge\operation` (reftable); for 1.3, the scratch clones of BUG-189 with the home's `.git\shallow` taken away.
* **Needs the operator:** nothing for the wave. Decision 1 is his.
* **Gate:** `task check` run by the session at d87977d: exit 0, 738 passed, 0 failed, 1 ignored; only documents changed after it · **Judge:** Codex, read only, three calls: the first judged an old version of the ledger and is not counted; the second, at e869be7, no finding; the third, on d87977d alone, two findings of one cause, not critical: BUG-198, item 2.3

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 1.1 | BUG-188 (a) | `read_commits` (`crates/git/src/lib.rs:778-800`) walks with libgit2's `revwalk`, which fails at the first parent that is not there, so `snapshot` (`:655`) fails and `diagnose` (`:129`) records `broken_refs`. Change: when the walk fails with `NotFound`, the commits are read by a walk of its own from HEAD by committer time; a parent that is not there is counted and not followed, and the answer is `truncated`. `RepoSnapshot` gains `cut_points`; `root_commit` (`:738`) is then `None`, as for a shallow clone, so two cut copies are never called one project by their edge. `scan` prints beside the repository «su historia se corta en N puntos: falta la anterior»: how many commits are missing cannot be known. A HEAD commit that is itself missing fails as today. `save_snapshot` already deletes the unreadable row (`crates/index/src/lib.rs:1105`). `commits_truncated` is read to group copies at `crates/organize/src/group.rs:239` and `:263`: read first | `crates/git`: a repository of three commits whose first object file is removed gives two commits, `cut_points` 1, no `root_commit`; the same with HEAD's own object removed fails | `S DB scan <w1>\tre` → `1 indexed, 0 unreadable` and `su historia se corta en 1 punto` |
| 1.2 | BUG-188 (b) | `open` (`crates/git/src/lib.rs:359`) fails on `extensions.refstorage = reftable`. The reader is in `crates/organize/src/reftable.rs` (`open`, `:24`; `refs`, `:45`), which `crates/git` cannot call: `organize` depends on `git`. Change: those two functions move to `crates/git` and `organize` uses them from there; `snapshot` falls back to them. New code over the `github` crate, on which `crates/git` already depends: HEAD, each commit's author, dates and subject, the files of HEAD's tree. `origin` is read from the configuration as for any other. What cannot be read is unknown, never zero: `dirty_count` is `None` already; the stashes are a plain list (`crates/domain/src/lib.rs:112`, `:176`), so their count becomes able to be unknown, and what judges a copy by it holds the copy | `crates/git`: a repository made with `git init --ref-format=reftable`, an `origin` and two commits gives its HEAD, branch, files, `origin` and both commits, and unknown for changes and stashes. `crates/organize`: `keep` does not let it go | `S DB scan <w1>\operation` → `1 indexed, 0 unreadable`; then `S DB keep <w1>\operation --dest <an empty scratch home>` → not `[se va]`, with the reason |
| 1.3 | BUG-188 (a) | the plan's walk keeps what it reached before a break (`reachable_from`, `crates/organize/src/plan.rs:1073-1092`), and `release` asks `cut_line` only when the home is shallow or partial (`crates/organize/src/release.rs:255-261`, `:287`). A home cut below its tip without a mark is neither: by reading, `release` calls the copy held though the copy has the earlier history. `keep` waits already, because `Reached::of` fails (`crates/organize/src/reach.rs:62-64`). Today such a home is out of the index; item 1.1 brings it in, so this lands with it and before it in the branch. Change: `cut_line` also takes the points where the home's history stops unmarked, found by the function of 1.1 from every reference, and treats each as a boundary | `crates/organize`: `release` with a home of four commits cut two below the tip, without a mark, and a full copy: not held, with the line of BUG-189; the same home whole: held | on the scratch clones: `S DB release …` and `S DB keep …` → both `tiene la historia recortada y le falta la anterior` |
| 1.4 | BUG-192 | added by amendment. A source whose HEAD is detached at a commit none of its branches and tags reaches gives one more ref to the target, `copia/<slug>/head`, as its stashes give `copia/<slug>/stash-<n>`: for a new target and for an existing one, for the canonical copy and for the others. When the target already reaches the commit nothing is added; a ref of that name at another commit is left alone and the next free name is taken. `release` then names it as missing until it is there | `crates/organize`: `apply` of a source with one commit only on HEAD → the target has it under `copia/<slug>/head`, a second plan adds nothing and `release` lets the copy go; before the `apply`, over a target that lacks it, `release` does not; HEAD detached at a commit of a branch adds nothing | `S DB apply` on the scratch source of the row → `git cat-file -t` of the commit in the target answers `commit`; then `release` → `se puede liberar` |
| 1.5 | BUG-193, BUG-194 (a), BUG-195 (a) | added by amendment. For all of it: `release` calls a repository held only after the check `keep` makes with git (every branch, tag, stash and HEAD of the copy, looked for in the target) finds everything, and names what is missing. (a) the canonical copy's stashes are planned like the other copies', `copia/<slug>/stash-<n>`, for a new target and an existing one; a repository in its place gets none. (b) `judge` calls a linked worktree missing when its HEAD is detached at a commit no reference of its main repository reaches, and says so | `crates/organize`: `apply` of a source with a stash → the target has it, a second plan adds nothing, `release` lets it go; over a target that lacks it, `release` does not; a linked worktree with a commit only on its detached HEAD is not releasable, one at a commit of a branch is; a commit only a tag reaches, over a target that lacks it, is not releasable and `v1` is named | on the scratch sources of the row: `git cat-file -t` of the stash in the target → `commit`; `S DB release` of the worktree's folder → `no se puede liberar` |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 1.1 | installed 27c6a66 (same code in these crates): `skip … tre  broken_refs  objects exist but HEAD, or the history under it, cannot be read`; `0 indexed, 1 unreadable` | `crates/git/src/lib.rs:1237`, `:1262`, `:1298`, `crates/cli/src/lib.rs:3713`; no: the defect was seen on the installed program | program built from 8b06966, `tre`: `su historia se corta en 1 punto: falta la anterior`; `1 indexed, 0 unreadable` | proven |
| 1.2 | the same line for `operation`; `0 indexed, 1 unreadable` | `crates/git/src/reftable.rs:392`, `:469`, `:484`, `crates/organize/tests/keep_flow.rs:1460`, `crates/organize/tests/organize_flow.rs:3246`; no | program built from 8b06966, `operation`: `1 indexed, 0 unreadable`; `keep` over an empty home → `[espera] no se pudo abrir: … unsupported extension name extensions.refstorage` | proven |
| 1.3 | home `git clone --depth 2` of the copy with `.git\shallow` taken away: `release` → `se puede liberar`, `en el destino: 1`; `keep` → `[espera] … no tiene: main` | `crates/organize/tests/organize_flow.rs:2868`, `:2903`, `crates/organize/tests/keep_flow.rs:1372`; no | program built from 8b06966, `release` → `[falta] … tiene la historia recortada y le falta la anterior, que esta copia tiene: git fetch --refetch origin allí la trae de su origin`; `keep` → `[espera] … no tiene: main; … tiene la historia recortada y le falta la anterior …`. The command named, run on a second scratch copy of `tre`: `git rev-list --count HEAD` failed before and answers 182 after | proven |
| 1.4 | installed 27c6a66: `apply` → `refs 1 creadas`; the commit in the target → `Not a valid object name`; `release` → `se puede liberar` | `crates/organize/tests/organize_flow.rs:3049`, `:3072`, `:3083`, `:3107`, `:3136`, `:3174`, `:3207`; no | program built from 8b06966, `apply` → `refs 2 creadas`; `git cat-file -t` of the commit in the target → `commit`, on `copia/<slug>/head`; `release` → `se puede liberar` | proven |
| 1.5 | installed 27c6a66: (a) the stash in the target → `could not get object info`, `release` → `se puede liberar`; (b) `release` → `se puede liberar`, `en el destino: 2` | `crates/organize/tests/organize_flow.rs:3303`, `:3314`, `:3336`, `:3373`, `:3400`, `:3415`, `:3425`, `:3481`, `:3507`, `:3535`; no | program built from 8b06966, (a) the stash in the target → `commit`, on `copia/<slug>/stash-0`, `release` → `se puede liberar`; with that branch taken from the target, `release` → `[falta] copia/<slug>/stash-0 (stash)`; (b) the worktree → `[falta] worktree enlazado con la HEAD suelta en 0ee5a2a1e4, que ninguna rama tiene`; BUG-194 (a) → `[falta] … no tiene: v1`; BUG-195 (a) → `[falta] … no tiene su trabajo sin commit: despues.txt, unico.txt`; BUG-197, built from d87977d: the main repository → `[falta] tiene worktrees fuera de su carpeta: …`; asked with the worktree under the same folder → `se puede liberar`. Every line of 1.1 to 1.5 was read again with that build | proven |

### Wave 2: a delivery without a folder trusts what it did not read

* **Kind:** fix · **Depends on:** nothing · **Branch:** `fix/deliver-without-folder`
* **Done-signal:** in tests with the forge replaced, a delivery without a folder leaves no local branch the base holds, and a pull request into another base is refused before any merge.
* **Real data:** the tests' repositories, staged with git and a bare origin (no pull request is merged on GitHub for a proof). This wave's own delivery is made without its folder, which shows 2.1 on GitHub.
* **Needs the operator:** nothing.
* **Gate:** `task check` run by the session at b55c2cb, through Quilate: exit 0, 758 passed, 0 failed, 1 ignored; only this document changed after it · **Judge:** Codex, read only, at 47b4e12: no finding; `CLEAN: Wave 2 items 2.1–2.18 checked against origin/main...HEAD, their ledger entries, named tests, and registers`

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 2.1 | BUG-178 | `deliver_without_worktree` (`crates/cli/src/workspace.rs:1995`) merges, updates the base and deletes the remote branch, and never looks at the local branch of that name. Seen on 2026-12-23, after PR #168 was delivered this way: nothing is said of the local branch `fix/npm-check-updates`, and it is still there. `done_branch_only` (`crates/project/src/worktree.rs:1658-1731`) already judges a branch with no folder, by commits and by content. `worktree::done` itself is not called: it takes the first folder that ends in the name (`:1574-1581`), which can be a worktree of another kind. Change: the part of `done_branch_only` after the name is resolved becomes a function over the exact branch `<kind>/<name>`; both callers use it, and a branch checked out anywhere is kept (`checked_out`, `crates/project/src/janitor.rs:115`). It is called between `update_base` and `delete_remote_branch` (`workspace.rs:2042-2043`). After the merge every refusal is a line and never an error, so the rest of the delivery goes on; no local branch is no line | in `workspace.rs`: a merged branch with no folder is gone locally; one with a commit that was not pushed stays and is named; one checked out in the main folder stays, is named, and the remote branch is still deleted; a folder of the same name and another kind stays as it was | this wave's own delivery, made with `S` → `rama fix/deliver-without-folder borrada`. The branches that stay (a commit not pushed, checked out elsewhere) are shown by the tests only |
| 2.2 | BUG-178 | the query of `open_prs` (`crates/cli/src/workspace.rs:973`) does not ask for the base, and `OpenPr` (`:774`) has none. Both deliveries (`:1875`, `:1995`) then merge the open pull request and count the branch against the local base. Change: the query asks for `baseRefName` and `OpenPr` carries it; when it is not the local base, nothing is merged and the error is worded as `land` words it, «apunta a X, no a Y» (`:899-900`). Without `--merge` the line that names the pull request says its base | in `workspace.rs`, for both paths: a pull request into `release` with the local base `main` → the error, the forge's merge never called, folder and branches as they were | the test is the proof: no pull request into another base is made on GitHub for it → `apunta a release, no a main`. With no other-base pull request, the item is `built` and not `proven` on GitHub, and the ledger says so |
| 2.3 | BUG-198 | added by amendment, and built first: the command that deletes is in it. `reachable_tips` (`crates/organize/src/keep.rs`), which `keep` and `release` both ask, gives the branches, tags, stashes and HEAD of a copy. Change: for a repository that is not itself a linked worktree it also gives the commit of the `HEAD` file of every folder of `<common git folder>/worktrees`, named `HEAD del worktree <name>`: a `HEAD` on a branch adds nothing, a commit that is no longer in the repository adds nothing, a record that cannot be read is an error, and both callers hold the copy on it already. `worktrees_outside` answers its errors instead of an empty list; `keep` waits and `release` says `desconocido` | `crates/organize`: `keep` and `release` over a target that lacks the commit of a worktree whose folder was moved: held, with `HEAD del worktree wt`; the same once a branch of the target has it: goes; a moved worktree on a branch: goes; a record without `commondir`: held; a record whose `HEAD` cannot be read: held | on the scratch repository of the row: `S DB keep` → `[espera] … no tiene: HEAD del worktree wt`, `S DB release` → not `se puede liberar`, the same words |
| 2.4 | BUG-199 | added by amendment. `find_feature` (`crates/cli/src/workspace.rs`) gives only the worktree whose branch is `<kind>/<name>` | in `workspace.rs`: one folder of another kind is not found; the delivery of `feat/login` with a folder `docs/login` leaves that folder and branch | the tests are the proof: no merge is made on GitHub for it |
| 2.5 | BUG-200 | added by amendment. One function, `named` (`crates/project/src/worktree.rs`), answers which worktree a name means, for `--done`, `remove-worktree` and what the latter reads before: the whole name first, else the only one that answers, else an error that lists them. `matches_name` refuses the end of a longer name. The delivery ends the folder it delivered by its whole name | `crates/project`: two folders of one name, none ended, and the whole name ends that one; `token` does not end `sso-token`. `crates/cli`: the delivery of `feat/login` beside a folder of `docs/login` listed first | on a scratch repository with `docs/login` and `fix/login` open: `S feature login --repo <scratch> --done` → `hay varios worktrees «login»`, both folders there |
| 2.6 | BUG-201 | added by amendment. `locate` (`crates/cli/src/workspace.rs`) compares the origin of a row before it asks the disk about its folder | none new: the answer does not change, and the tests of `locate` hold it | `S feature <name> --repo <scratch repository> --done` against the live index: its other operations and its time, beside the installed program's |
| 2.7 | BUG-202 | added by amendment. `--check` of `feature` conflicts with `--done` in the parser (`crates/cli/src/lib.rs`) | `crates/cli`: the pair is refused, each alone is taken | on a scratch repository: `S feature login --done --check` → refused, the folder there |
| 2.8 | BUG-203 | added by amendment. The slash form begins only at the first argument that is not `--db` (`slash_start`, `crates/cli/src/lib.rs`) | `crates/cli`: `search /api`, `ask /login` and `--db /x repos` pass as given; `/repos` is found after `--db x` and `--db=x` | `S --db <live index copy> search /api` → results or none, no `comando slash desconocido` |
| 2.9 | BUG-204 | added by amendment. `range_diff` finds a commit by the start of its id (`crates/git/src/diff.rs`) | `crates/git`: ten characters give the same commit; an empty id is refused | on a scratch repository: `S diff <repo> <the id S log prints>` → its files |
| 2.10 | BUG-205 | added by amendment. `resolve_repo_name` takes the whole path first (`crates/cli/src/lib.rs`) | `crates/cli`: two repositories of one folder name: the name is refused, each path is found | on a scratch index: `S rescan --repo <whole path>` → `ok` for that repository |
| 2.11 | BUG-206 | added by amendment. `search_lines` (`crates/cli/src/lib.rs`) | `crates/cli`: a repository found by its name; 51 files give 50 and the notice | `S search <a repository's name>` → a line `repo    <folder>` |
| 2.12 | BUG-207 | added by amendment. `db_typed` (`crates/cli/src/lib.rs`) | `crates/cli`: from the environment, typed, neither | `SOUNDING_DB=<x> S app install --from <no file>` → the answer about the file, not about `--db` |
| 2.13 | BUG-208 | added by amendment. the parser, `check_fate_with_delete`, `unused_with` (`crates/cli/src/lib.rs`) | `crates/cli`: each pair refused, each alone taken; the notice | `S janitor --remote --sweep` → refused; `S keep <scratch> --dest <scratch home> --delete --fate espera` → refused, nothing deleted |
| 2.14 | BUG-209 | added by amendment. `remote::apply` gives its count of errors (`crates/cli/src/remote.rs`) | none: the function asks GitHub | `S janitor --remote --apply --repo <a repository that does not exist>` → its error, exit 1 |
| 2.15 | BUG-210 | added by amendment. `may_create`, `unpublished` (`crates/cli/src/newproject.rs`) | `crates/cli`: no terminal and no `--yes` is refused | in a scratch home, no terminal: `S new x … --no-github` → refused, no folder; with `--yes` → made |
| 2.16 | BUG-211 | added by amendment. the skill's text (`crates/aihost/src/assets.rs`) | none: text | `S projects <org> --json` answers; the text read |
| 2.17 | BUG-213 | added by amendment. `remove_checkout`, `delete_ended` (`crates/project/src/worktree.rs`), `locked_by_other` (`crates/project/src/janitor.rs`) | `crates/project`: a locked worktree stays whole; Sounding's own lock does not hold it; the branch's tip is in the log | scratch repository, worktree locked: `S feature locked --repo <scratch> --done` → `está bloqueado (agente en marcha): el worktree se queda`, folder there |
| 2.18 | BUG-214 | added by amendment. `conflicts_with` on the pairs (`crates/cli/src/lib.rs`) | `crates/cli`: each pair refused, each alone taken | `S janitor --all --repo <x>` → refused by the parser, exit 2 |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 2.1 | - | `crates/cli/src/workspace.rs:4999`, `:5029`, `:5050`, `:5083`; the squash case of `:4999` seen failing at caaca15 (BUG-212), the rest not seen failing: the wave had one compile turn for its code | owed: this wave's own delivery, after this file is merged; its line goes in the pull request's `Live:` comment | built |
| 2.2 | - | `crates/cli/src/workspace.rs:5135`; not seen failing: the wave had one compile turn for its code | none on GitHub, as the item says | built |
| 2.3 | built from d87977d: `keep` → `[se va] sin cambios, sin stashes; su commit reciente ya está en el destino; 1 refs en el destino`; `release` → `se puede liberar`; the commit in the target → `could not get object info` | `crates/organize/tests/organize_flow.rs:3622`, `:3642`, `:3648`, `:3655`; not seen failing: the wave had one compile turn for its code | `keep` → `[se queda] …/dest no tiene: HEAD del worktree wt; commit propio hace 0 días`; `release` → `no se puede liberar`, `[falta] … no tiene: HEAD del worktree wt`. The word is `se queda` and not the `espera` the item wrote: the commit is recent; the same with the worktree's folder gone | proven |
| 2.4 | the test held it: `find_feature(&only, "other", "feat")` gave `fix/other` | `crates/cli/src/workspace.rs:5108`; the old test that held the wrong answer was corrected | none on GitHub, as the item says | built |
| 2.5 | installed 9926569, scratch repository with `docs/login`, `fix/login`, `feat/sso-token`: `feature login --done` `o_app_login: carpeta quitada, rama docs/login borrada`; `feature token --done`: `o_app_sso-token: carpeta quitada, rama feat/sso-token borrada` | `crates/project/src/worktree.rs:2001`; not seen failing: the wave had one compile turn for its code | `error: hay varios worktrees «login»: o_app_docs-login, o_app_login; ninguno se tocó: usa el nombre entero de la carpeta`, exit 1, both folders and branches there; then `feature o_app_login --done` → `o_app_login: carpeta quitada, rama fix/login borrada`, and `docs/login` there | proven |
| 2.6 | installed 9926569, those two commands: 6 min 44 s between them; the first at 17,058 other operations, 30 a second | none, as the item says | `feature o_app_login --repo <scratch> --done` against the live index: 50 s, the folder and the branch gone. Its count of other operations was not read | proven |
| 2.7 | installed 9926569: `o_app_x_login: carpeta quitada, rama fix/login borrada` | `crates/cli/src/lib.rs:3589`; not seen failing: the wave had one compile turn for its code | `error: the argument '--done' cannot be used with '--check'`, exit 2, the folder there | proven |
| 2.8 | installed 9926569: `error: comando slash desconocido: /api`, exit 1 | `crates/cli/src/lib.rs:3457`; not seen failing: the wave had one compile turn for its code | `search /api` → no line, exit 0, and no `comando slash desconocido`; on the scratch index, not on a copy of the live one | proven |
| 2.9 | installed 9926569: `object not found - no match for id (137fbbe345000…)`, exit 1 | the ten-character case in `crates/git/src/diff.rs`; not seen failing: the wave had one compile turn for its code | `diff app 137fbbe345` → `Added a.txt +1 -0`, exit 0 | proven |
| 2.10 | installed 9926569: `0 repositorios coinciden con «…/p200/app»; usa la ruta completa para identificar uno` | `crates/cli/src/lib.rs:3483`; not seen failing: the wave had one compile turn for its code | `rescan --repo <whole path>` → `[1/1] ok … commits=1 files=1`, exit 0 | proven |
| 2.11 | installed 9926569: `search app`, with a repository `app`: nothing, exit 0 | `crates/cli/src/lib.rs:3505`; not seen failing: the wave had one compile turn for its code | `search app` → `repo    <the folder of app>` | proven |
| 2.12 | installed 9926569: `--db does not apply`, with no `--db` typed | `crates/cli/src/lib.rs:3533`; not seen failing: the wave had one compile turn for its code | `error: the setup path must be an existing .exe file: …/nohay.exe` | proven |
| 2.13 | read in the code | `crates/cli/src/lib.rs:3543`; not seen failing: the wave had one compile turn for its code | installed 9926569: `janitor --remote --sweep` runs, `--sweep` ignored. Now: `error: the argument '--remote' cannot be used with '--sweep'`, exit 2; `keep … --delete --fate espera` → `usa uno de los dos (…); no se tocó nada`, exit 1, the repository there | proven |
| 2.14 | read in the code | none, as the item says | installed 9926569: `errores 1` and exit 0. Now: `error: 1 errores; cada uno está en su repositorio`, exit 1 | proven |
| 2.15 | read in the code | `crates/cli/src/newproject.rs:500`; not seen failing: the wave had one compile turn for its code | installed 9926569: `creado …/prueba-y`. Now: `error: no hay una terminal para preguntar si lo creo: añade --yes; no se creó nada`, exit 1, no folder; with `--yes` → `creado …` | proven |
| 2.16 | read in the code | none: text | `projects o --json` → the organization `o` with `prueba-x`; the text read at `crates/aihost/src/assets.rs:21-22` | proven |
| 2.17 | installed 9926569: folder gone, `error: not pruning locked working tree`, exit 1 | `crates/project/src/worktree.rs:2318`; not seen failing: the wave had one compile turn for its code | `o_app_locked: carpeta se queda, rama se queda`, `está bloqueado (agente en marcha): el worktree se queda`, both there | proven |
| 2.18 | read in the code | `crates/cli/src/lib.rs:3576`; not seen failing: the wave had one compile turn for its code | installed 9926569: the pair is taken (it goes on to ask for the projects folder). Now: `error: the argument '--all' cannot be used with '--repo <REPO>'`, exit 2 | proven |

### Wave 3: `new` reads each project of an organization and never the organization

* **Kind:** fix · **Depends on:** nothing · **Branch:** `fix/new-knows-the-organization`
* **Done-signal:** the dry run below puts `inovacc-core` first, and says why in words a person can check.
* **Real data:** the live home `B:\platform`, read only (`--dry-run` creates nothing).
* **Needs the operator:** nothing.
* **Gate:** `task check JOBS=2` at 3489d60, through Quilate: exit 0; 767 passed, 0 failed, 1 ignored · **Judge:** Codex, a0e86fc CLEAN; at 3489d60 two IMPORTANT, contested with what the live home shows (pull request #175)

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 3.1 | BUG-72 | `suggest` (`crates/project/src/catalog.rs:199`) scores an organization by its three projects most like the brief and by the share built with the same stack. `inovacc-shared` wins on the stack (26 of 29 in Rust, against 13 of 22) and on one project named `platform`. What tells the two apart is not read: about ten of the 22 projects of `inovacc-core` describe themselves with «domain» and «platform», and few elsewhere do. Change: a third term. For each word of the brief, its advantage in an organization is the share of its projects that use the word less the share among all the projects of the others, never below zero. The term is the advantage of the second-best word, with weight 1, the weight the best project has today: one word in common gives nothing. An organization of fewer than four projects gets none. The reason is printed: «N de M proyectos dicen «domain»» | in `catalog.rs`: an organization of ten whose projects say «domain of the platform» wins over one with more of the same stack and one project named `platform`; an organization of two projects gains nothing by it; `a_large_organization_does_not_win_by_size` (`:361`) and the other test of today (`:413`) keep their answers | (i) `S new connect --kind service --stack rust --about "platform domain that connects external services" --why "the platform needs one place for the connections" --dry-run --yes` → `1. inovacc-core` and `proyectos dicen «domain»` or `«platform»` on that line; today `1. inovacc-shared`. (ii) `S new contracts --kind service --stack rust --about "the contracts domain of the platform: agreements and their versions" --why "agreements live in mail today" --dry-run --yes` → `1. inovacc-core`, as today. (iii) `S new retry --kind library --stack rust --about "retries with backoff shared by every client" --why "each product wrote its own" --dry-run --yes` → `1. inovacc-shared`, as today. If (i) does not hold with weight 1, the scores are read before the weight is touched, and the change is an amendment |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 3.1 | installed 8902fe4: `connect` → `1. inovacc-shared … 26 de 29 proyectos en rust` | `crates/project/src/catalog.rs`, `the_words_an_organization_says_of_itself_beat_a_stack_and_one_name`: with the term at zero, 4 pass and it fails; `an_organization_of_fewer_than_four_projects_has_no_words_of_its_own`, not seen failing | program built from 3489d60, live home: `connect` → `1. inovacc-core … 17 de 22 proyectos dicen «platform» y 12 «domain»`; `contracts` → `1. inovacc-core`; `retry` → `1. inovacc-shared` | proven |

### Wave 4: a question about lines or about a folder has no command

* **Kind:** feat · **Depends on:** nothing · **Branch:** `feat/synergy-between`
* **Done-signal:** one command answers the operator's question of 2026-11-20 about docket, lumi-browser and vagaluz.
* **Real data:** a copy of the live index, and the three repositories under `B:\platform\inovacc`, read only.
* **Needs the operator:** nothing.
* **Gate:** `task check JOBS=2` at e3efb68, through Quilate: exit 0; 773 passed, 0 failed, 1 ignored · **Judge:** Codex at e3efb68: CLEAN

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 4.1 | BUG-74 | `synergy` (`crates/cli/src/lib.rs:348`, `crates/synergy/src/lib.rs:200`) compares whole files by the id of their contents, so two files that share most lines share nothing. Change: `sounding synergy --between <repo> <repo> [<repo>…]`. Names are resolved by `resolve_repo_known` (`crates/cli/src/workspace.rs:122`), which looks under the home first and lists the candidates, then the index row of that folder; one with no row is refused by name. The files are those the index holds for each HEAD, without `boilerplate` (`crates/synergy/src/lib.rs:32`) and without lock files (decision 3); their text is read by `git::read_texts` (`crates/git/src/search.rs:299`), which opens the repository once and separates text, skipped and gone. The command line reads; `crates/synergy` only counts, with 64-bit hashes and not text. Printed: per repository its lines and those no other holds; per pair and for all, the lines in common; the lock files' lines apart; how many files were left out and why. `--json` gives the same | in `crates/synergy`: three small sets with known counts, a line repeated in one and not in the other, a set compared with itself (nothing of its own); in `crates/cli`: an unknown name, and a lock file that does not reach the pair's count | `S --db <copy of the live index> synergy --between docket lumi-browser vagaluz`. The pair docket and lumi-browser is checked against a count made apart: for one file both hold under the same path and with different contents, the common lines `git diff --no-index --numstat` gives. Expected for the pair: between 9,000 and 40,000 (the reporter counted 18,384 over three folders, by another method); outside it, the difference is explained before the item is called proven. The other two pairs, the lines common to the three and each one.s own are printed, and must add up: for each repository, its own lines and the lines it shares with at least one other make its total |
| 4.2 | BUG-16 | none: `map` lists each entry with its size, repositories, loose code, bundles and archives | none | `sounding map "B:\to review repos"` printed 8 entries on 2026-12-23, in 4 min 17 s. The row's own case is `B:\` whole: `sounding map B:\` → a line for `others` and one for `ai-job-search-BACKUP-20260806-185037.bundle`. `B:\picture_describer` is no longer on the disk (`ls`, 2026-12-23), so its case, code without a `.git`, is read on another entry of the same output. It is slow and reads only: run once, in the background |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 4.1 | installed eb4f411: `synergy` has no way to name repositories | `crates/synergy/src/lines.rs`, `three_sets_are_counted_alone_by_pair_and_together`: seen failing with the count broken on purpose, 7 pass; the other three there and the two of `crates/cli/src/between.rs`, not seen failing | program built from e3efb68, the live index itself, which the command only reads: docket 50413 lines = 22859 its own + 27554 also in another; lumi-browser 57984 = 35408 + 22576; vagaluz 125375 = 92793 + 32582; docket and lumi-browser 16797, docket and vagaluz 26803, lumi-browser and vagaluz 21825, the three 16046. `crates/browser/src/site.rs` of docket and lumi-browser alone: 14 in common, and `git diff --no-index --numstat` leaves 14 (307 less 293, 235 less 221) | proven |
| 4.2 | - | none, as the item says | installed 9926569, `sounding map 'B:\'`, 2026-12-24, 11:34 to 12:45 UTC: exit 0, 44 entries, 559.9 GB; `13.9 GB` for `others`; `2.0 MB … ai-job-search-BACKUP-20260806-185037.bundle`; code without a `.git`: `cargo-target` and `enderred` as `código sin repositorio` | proven |

### Wave 5: the installer leaves a program no terminal finds

* **Kind:** feat · **Depends on:** nothing · **Branch:** `feat/installer-path`
* **Done-signal:** in a virtual machine, after the installer, a new PowerShell runs `sounding path`, waits for it and has its output and exit code; after the uninstaller, the user's PATH is what it was.
* **Real data:** the installer the wave builds (`task package`), run in a Planchet virtual machine; the tests write to a scratch registry key and never to the user's PATH.
* **Needs the operator:** nothing for the wave. A release, for any other machine to get it.
* **Gate:** `task check` at fcb66b2, through Quilate: exit 0; 783 passed, 0 failed, 1 ignored; only documents changed after it · **Judge:** Codex, read only: at 77fbd90 one IMPORTANT, kept with its reason (pull request #177); at fcb66b2 one MINOR, kept

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 5.1 | BUG-186 | the installed program is the window's, which a terminal does not wait for and which cannot ask questions (`crates/cli/Cargo.toml:11-13`, `AGENTS.md:27`), and both programs are named `sounding.exe`. Change: `task package` (`Taskfile.yml:117`) also builds `sounding-cli`, and `bundle` (`crates/app/tauri.conf.json`) installs it as `<install>\bin\sounding.exe`. It finds the window through `window.path`, as the one in `~\.local\bin` does | none in the repository: the installer is the test | in the machine: `<install>\bin\sounding.exe worktrees; $LASTEXITCODE` in PowerShell → its output, then the code. That a new terminal finds it by name is the proof of 5.3 |
| 5.2 | BUG-186 | a new command, `sounding path [--add \| --remove]`: whether `<install>\bin` is in the user's `Path` (`HKCU\Environment`) and which `sounding` a new terminal finds first. `--add` appends it; `--remove` takes out that entry only. The value keeps its type (`REG_EXPAND_SZ` or `REG_SZ`) and its other entries byte for byte; entries are compared without case and without a last slash; nothing is written when nothing changes or when the value cannot be read; open programs are told afterwards (`WM_SETTINGCHANGE`). `unsafe` is denied outside the list at `AGENTS.md:9`: the registry is read and written with `windows-registry`, which `shared/net/Cargo.toml:20` already uses, and the notice joins that list if it needs it | over a scratch key: added once when asked twice; `REG_EXPAND_SZ` with `%USERPROFILE%` kept; an absent value; a value over 2048 characters; removal of an entry in the middle; an unreadable value writes nothing | in the machine: `sounding path` → `está en el PATH` |
| 5.3 | BUG-186 | `bundle` has no `installerHooks`. Change: hooks that run `bin\sounding.exe path --add` after an install and `path --remove` before an uninstall. The order the updater runs them in is read in tauri's template first: an update must end with the folder on the PATH | none in the repository: the installer is the test | in the machine: install → a new PowerShell runs `sounding path`; install again over it → one entry; uninstall → the PATH as before |
| 5.4 | BUG-186 | `plugin status` already says when a host is there without the plugin (BUG-185). Change: the window says it once, with one button that runs what `plugin install` runs, and a way to say no that is kept | in `crates/app` and `ui`: the notice shows for a host without the plugin, not for one with it, and not after a no | in the machine, by Motus: the notice, the button, then `plugin status` → the plugin named; on a second clean machine state, the no, the window opened again → no notice |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 5.1 | - | the installer of fcb66b2 carries `bin\sounding.exe`, same sha256 as the program built | Planchet, 2026-12-31: from a terminal, `sounding worktrees` prints its error and the code is 1; console program | proven |
| 5.2 | - | the tests of `crates/cli/src/user_path.rs`, in the gate | Planchet, 2026-12-31: the entry added once by two installs, `ExpandString` and the other entry kept, removed by the uninstall | proven |
| 5.3 | - | none in the repository | Planchet, 2026-12-31: a new terminal answers `sounding path` with the installed program; the PATH after the uninstall equals the one before | proven |
| 5.4 | - | - | not in pull request #177 | open |

## Amendments

| Date | What changed | Why |
|---|---|---|
| 2026-12-23 | 1.4 added to wave 1 | BUG-192, a live defect found while the wave ran: `release` calls free a copy that holds the only copy of a commit |
| 2026-12-23 | 1.3 asks for the unmarked cut in a function of its own beside `cut_line`, called by `release` only | `keep` waits already, and judges many copies against one home: the walk would be paid once per copy for nothing |
| 2026-12-23 | 1.5 added to wave 1 | BUG-193, live defects of the same family, found in the sibling sweep of 1.4 |
| 2026-12-23 | a reftable copy is left out of the plan as a source, with its reason | item 1.2 brings it into the index, and `apply` cannot open it: its whole project would fail, where before it was set aside |
| 2026-12-23 | 1.5 takes BUG-194 (a): `release` makes the check of `keep` | four cases of one cause in one evening: `release` trusts the plan. BUG-194 (b) stays open: how a tag's commit is named in an existing target is not decided |
| 2026-12-23 | 1.5 takes BUG-195 (a) | the same check: a copy with no commit has files and no reference to look for. (b) stays open |
| 2026-12-24 | proof 4.2: `sounding map B:\` was started once on 2026-12-23 22:48 with the installed 51781a4 and stopped by the session at 00:21, with no output yet | the machine was at 100 % of its processor (a Microsoft Defender scan) and the read of the whole disk added to it; it is run again when the machine is free |
| 2026-12-24 | `keep` asks for the unmarked cut too, only for a home it could not walk and when something is missing | its proof answered `no tiene: main`, which names a branch the home has; the item asks for the line of BUG-189 in both |
| 2026-12-24 | `plan` says «le falta parte de su historia: las ramas cortadas no se traen» for a new target whose source is cut | item 1.1 takes such a source off the path of BUG-180, which said it: the test `a_source_whose_head_resolves_but_lost_older_history_is_not_said_to_have_a_broken_head` failed on the first run of the wave. The line that test asks for stays; only its premise, that the source is unreadable, changed |
| 2026-12-24 | BUG-196 filed, not in this wave | the index of words does not read a reftable repository; nothing is lost by it |
| 2026-12-24 | 1.5 takes BUG-197 | `release` calls free the main repository of a worktree that lies elsewhere and may hold a commit of its own; found by the session while it read the wave after Codex. |
| 2026-12-24 | 2.3 added to wave 2 | BUG-198, found by Codex on the last commit of wave 1; `keep` had it before the wave |
| 2026-12-24 | 2.3 widened and built first | the reproduction showed more than the reading: with the folder of a worktree moved, `keep` lets the repository go with the only copy of its commit |
| 2026-12-24 | 2.4 added to wave 2 | BUG-199: the same delivery, merging a branch that was not asked for |
| 2026-12-24 | 2.5 added to wave 2 | BUG-200: found by Codex in the last step of the delivery this wave changes |
| 2026-12-24 | 2.6 added to wave 2 | BUG-201: met while 2.5 was reproduced; two lines in a file this wave changes |
| 2026-12-24 | 2.7 and 2.8 added to wave 2 | BUG-202 and BUG-203, found by the command-line audit before the wave was compiled; 2.7 deletes when it was asked not to |
| 2026-12-24 | 2.9 and 2.10 added to wave 2 | BUG-204 and BUG-205, seen with the installed program during the same audit, the wave still waiting for its compile turn |
| 2026-12-24 | BUG-212 joins item 2.1 | the first run of the gate (caaca15, exit 201: 1 test of `cli` fails, 333 pass) showed that a squashed branch pushed without `-u` was kept with a false line |
| 2026-12-24 | 2.11 to 2.16 added | BUG-206 to BUG-211, from the same audit, written while the second run of the gate waits for its turn |
| 2026-12-24 | 2.17 added | BUG-213, found while comparing the ways to remove a worktree for `/project:taxonomy:apply`; it deletes a folder in use, so it does not wait |
| 2026-12-24 | 2.18 added | BUG-214, same reading: a sweep of one repository would sweep them all |
| 2026-12-24 | `map` measured, because it asks the same check as `release`: a scratch copy of `terraform` (34985 commits) against `D:\repos`, three times each, alternated: 16.2, 4.0 and 3.3 s with the wave, 2.6, 2.8 and 3.5 s with the installed 51781a4 | the check walks the target's history once per repository outside its place; the machine was loaded, and the first run read a cold disk |
| 2026-12-24 | 3.1: five words added to the ones that say nothing («one», «its», «own», «each», «every») | the first build gave them as reasons («6 de 29 proyectos dicen «one»»); on the live home their removal takes away two likenesses made only of them and of «place», and no other |
