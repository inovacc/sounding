<!-- waves head=833ae43 date=2026-12-22 branch=docs/waves-2026-12-22b -->
# Waves: what the proofs of 2026-12-22 found

* **Repository:** inovacc/sounding · **Base:** main at 24f2b7a, the commit the registers were read at
* **Status:** sealed 2026-12-22
* **Seats:** gate `task check` run by the session inside a turn of Quilate's CLI (`quilate build run`), which also runs each falsification: the quilate session relayed on 2026-12-22 that the operator sends every session to that CLI; the sounding session did not hear it from him, and it is listed for his word · judge Codex 0.179.0 (`codex_plan.md`) · branches Sounding · review EGM stage 5 (`goldfish_review_report.md`)
* **Register reading:** `docs/BUGS.md` at 24f2b7a, rev 153, read by its words as
  `docs/waves/2026-12-22-bugs-not-reached.md:7-13` read it, plus what that file's four waves wrote (PRs #159 to #162):
  each row one of its items took ends with a `Changed` or `Seen` note and `pendiente de confirmación humana`, and four
  rows were filed during it (BUG-178 to BUG-181). `docs/BACKLOG.md` at 24f2b7a, rev 082: one row filed since (B-95);
  its open rows are counted and not read again (the operator's goal of 2026-12-22 names the bugs). No repairs of a
  register in this branch.

## Goal

A delivery made from a worktree counts its branch against the base as its own merge left it, whatever state the base
checkout is in, and a deletion on the remote that fails is one line with git's reason. Uncommitted work that changed
after it was first brought is brought again. A manifest that cannot be read keeps copies waiting and is named, and a
branch configuration that cannot be removed is said. A source found broken brings the branches that are whole.

Checked by: the proof of each item in the ledgers below, run with `S` on the data its wave names. Whether that is what
was wanted is the operator's answer: pendiente de confirmación humana.

## Rows in this run

| Row | Register | Item | Acceptance parts |
|---|---|---|---|
| BUG-178 | BUGS | 1.1, 1.2 | (b) after a merge this command made, the branch is counted against what `origin`'s base holds after that merge, also when the base checkout cannot be fast-forwarded; (a) a deletion on the remote that fails is one line of Sounding's with the reference and git's reason, and a branch that was already gone is said as that |
| BUG-181 | BUGS | 2.1 | uncommitted work that changed after its `wip` branch was written is planned and brought again under a free name; `plan` does not say «ya está» for it, and says it once the newest is brought |
| BUG-179 | BUGS | 3.1 | (e) a root manifest that exists and cannot be read keeps copies waiting, and the line names the manifest; a manifest over 1 MiB is read |
| BUG-177 | BUGS | 3.2 | (b) a branch configuration that cannot be read or removed is said in an `aviso:` line |
| BUG-180 | BUGS | 4.1 | a source whose HEAD does not resolve at scan time, whose objects exist and which has at least one branch that opens, brings its complete branches; the HEAD that did not resolve is named |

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

Parts of rows that stay open and are not taken, each said in its row when its wave lands:

* BUG-178: a delivery without a worktree (`deliver_without_worktree`, `crates/cli/src/workspace.rs:2038-2048`) never
  ends the local branch and waits for a later `--done`; a pull request already open whose base is not the local base
  is merged without comparing the two (`:1934-1942`). The first report (a squash merge on inovacc-core/ai) was not
  reproduced and its cause is a hypothesis; item 1.1 adds the squash case as a test and does not claim that report.
* BUG-181: a copy that was clean when scanned and has work now is not seen by `plan` (it reads the scan); a `wip`
  branch written before this change carries no fingerprint and is brought once more.
* BUG-180: the working tree of a broken source is not brought (it has no repository row for `wip_add`); the other
  unreadable classes stay «aún no se recupera»; a broken source beside a healthy copy of the same project becomes a
  second repository (`<repo>` or `<repo>-N`), since its key is its path; when such a source is repaired and scanned
  healthy its key changes.
* BUG-179 (b) and (a)'s permission case cannot be staged on this machine without changing the access rights of a
  folder; (c) and (d) are as designed; (f) is a cost, and a change for speed waits for a measurement (R7).
* BUG-177 (b): an empty section header may remain in the configuration; (a) cannot be closed while `git switch`
  takes no lock; (d) has no falsifier.
* BUG-175 (a) is speed (R7), (c) keeps a copy waiting, (d) is reftable, (e) needs the window. BUG-174: the helpers
  without a test of their own. BUG-123 and BUG-133 wait for a message only their reporter or a failing run can give.

Not reached (91): BUG-16, BUG-72, BUG-74, and the 88 open rows of `docs/BACKLOG.md` (87 of that file's count and
B-95). BUG-16 and BUG-74 ask for a new command each and BUG-72 for a new source of evidence in the ranking of `new`;
each needs a design before an item can name its proof. None was judged unbuildable.

## Decisions taken by default

| # | Decision | Default taken | Whose it is |
|---|---|---|---|
| 1 | BUG-93, the folders `_sin-origin` and `_origen` in `D:\repos` | not in this run. The code no longer writes them: a repository without `origin` goes to `<dest>\sin-origen\<repo>` (`OWNER_WITHOUT_ORIGIN`, `crates/organize/src/plan.rs:24`). What is left is 86 repositories of the operator in two folders `keep` refuses to judge (`source_allowed`, `crates/organize/src/release.rs:381-395`); letting `keep` judge them, or moving them, acts on his copies | operator's |
| 2 | Who compiles | the session, only inside a Quilate turn (`quilate build run … -- task <name> JOBS={jobs}`, or `quilate build wait` and `release` around several tasks); labelled `self-run through Quilate`. `AGENTS.md:58-59` gives the gate to Codex and `~/.claude/CLAUDE.md` to the quilate session; the CLI form is what the quilate session relayed | operator's, awaiting his word |
| 3 | Proofs that write | on scratch homes and scratch copies only, each with its own index. No pull request is merged and no branch is pushed to GitHub for a proof | session's |
| 4 | 1.1 and 1.2, proofs that need a merge on GitHub | the proof is the test with the forge replaced. The deliveries of this file run from a clean base checkout on `main`, where the build before this wave already prints the branch's end: they are a reading that does not show (b). The state that triggers the defect is owed to the next delivery of a session whose base checkout cannot be fast-forwarded (the specs session, BUG-178's second report) | session's |
| 5 | 2.1, where the newer work goes | a new branch under the first free name of `copia/<slug>/wip`, `wip-1`, …; the older branch is kept and never moved. Considered and not taken: advancing the first branch with a two-parent commit (`AddKind::Advance`, `crates/organize/src/apply.rs:654-681`): `apply`'s sentence «se añaden N refs que le faltan, sin tocar lo demás» (`plan.rs:1472`) stays true only when no reference moves. Each change followed by an `apply` leaves one more branch | session's |
| 6 | 3.1, what a manifest that cannot be read does | a manifest that is not there is nothing, as today. One that exists and gives an I/O error, or has a line over 64 KiB, is «unknown»: it cannot be matched to a folder, so every copy outside its own repository that would go waits, with «no se pudo leer <manifiesto> de <otro>», until that file can be read. Nothing is deleted on a guess; one unreadable manifest holds every deletion, and the line says which | session's |
| 7 | 4.1, which broken sources | only a `BrokenRefs` row (`crates/git/src/lib.rs:218-224`) that passes a probe at plan time: the folder opens with `git::open_repository` and at least one `refs/heads/` or `refs/tags/` reference peels to a commit. Every other unreadable row stays «aún no se recupera» | session's |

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
* **Done-signal:** in a test with the forge replaced, a delivery from a dirty base checkout ends its branch after a merge and after a squash, and a refused deletion on the remote is one line with the reference and the hook's words.
* **Real data:** the tests' repositories staged with git and a bare origin. Live, this wave's own delivery is a reading only (decision 4).
* **Needs the operator:** nothing.
* **Gate:** - · **Judge:** -

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 1.1 | BUG-178 (b) | `deliver` (`crates/cli/src/workspace.rs:1875-1990`) fetches once before the merge (`fetch_origin_warn`, `:1886`). After it, only `update_base` (`:2165-2200`) moves `refs/remotes/origin/<base>`, through `git pull --ff-only` (`:2179-2185`), and it does not pull when there is no local base (`:2173-2178`) or the checkout is dirty or not on the base (`:2190-2198`). `worktree::done` (`:1968`) then counts against the old `origin/<base>` (`against_base`, `crates/project/src/worktree.rs:1105-1120`) and answers «tiene N commits que origin/<base> no tiene: se queda» (`:1644-1648`). Change, in `update_base`, which both `deliver` and `deliver_without_worktree` (`:2042`) call: it always fetches first with the explicit, unforced refspec `refs/heads/<base>:refs/remotes/origin/<base>` (no `--prune`: `origin/<branch>` must stay for the squash case the comment at `:1966-1967` protects), inside `REMOTE_DEADLINE`; then, only when the checkout is clean and on the base, `git merge --ff-only origin/<base>` and the submodule update. A fetch that fails is an `aviso:` line and the rest goes on as today. The texts «checkout base: se salta, …» and «checkout base: no se pudo poner al día: …» (asserted at `:5813-5829`) stay | the existing test `deliver_skips_a_dirty_base_checkout_and_keeps_the_branch` (`workspace.rs:5795-5810`) asserts the defect: it is renamed `a_delivery_from_a_dirty_base_checkout_ends_the_branch_its_merge_put_in_the_base` and its last assertion flipped (the local branch is gone; `loose.txt` and the absence of `login.txt` in the checkout stay). Its failure on today's code is the Before. Added: `…_after_a_squash` with the forge writing a squash commit to the bare origin (`FakeForge`, `:3926-3938`, gets that mode) and the remote branch still there | none that shows (b): decision 4. Reading at this wave's delivery → `rama: fix/deliver-ends-by-its-merge borrada en origin` and no line with «commits que origin/main no tiene: se queda» |
| 1.2 | BUG-178 (a) | `delete_remote_branch` (`crates/cli/src/workspace.rs:2152-2162`) runs `git push origin --delete <branch>` through `git_remote` and `run_within`, which pipes git's stderr (`:1350-1351`) and puts all of it, trimmed, in the error (`:1390`). `{e:#}` at `:2160` therefore prints every line of it: the «error: failed to push some refs to …» of the report is the last of them, inside Sounding's own message. Change, in `delete_remote_branch` only: the text is reduced to one line that names `refs/heads/<branch>` and git's reason, taken in this order: the `remote:` lines, else the first `error:` line that is not «failed to push some refs», else the line with `[rejected]` or `[remote rejected]`. When the deletion fails and `git ls-remote origin refs/heads/<branch>` answers nothing, the branch was already gone (GitHub deletes it on merge when the repository says so): the line is «rama: {branch} ya no estaba en origin» and no failure is said | `a_remote_deletion_that_is_refused_is_one_line_with_the_reference_and_the_reason`: origin a bare folder whose `pre-receive` hook prints a sentence and refuses; the returned text has no line break, holds `refs/heads/<branch>` and the hook's sentence, and does not hold «failed to push some refs». `a_branch_already_gone_from_origin_is_said_as_gone`: the branch deleted on the bare origin before the call | none on real data: test only (decision 4) |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 1.1 | the test at `workspace.rs:5795` of 24f2b7a asserted the defect: the branch kept after a delivery from a dirty base checkout | `crates/cli/src/workspace.rs:5882` `a_delivery_from_a_dirty_base_checkout_ends_the_branch_its_merge_put_in_the_base` and `:5903` `…_ends_the_branch_after_a_squash`; yes: with the fetch of `update_base` (`:2213`) replaced by `git version` both fail (`:5894`, `:5913`) | none that shows (b) (decision 4); the reading at this wave's delivery is in the pull request's `Live:` comment | built: proven by its tests only; the state is owed to a delivery from a base checkout that cannot be fast-forwarded |
| 1.2 | with the reduction of the reason taken out (`:2164`) the refused deletion is several lines that end in «error: failed to push some refs to …», as BUG-178 reported | `:5923` `a_remote_deletion_that_is_refused_is_one_line_with_the_reference_and_the_reason`; yes: fails at `:5948` with that line changed. `:5966` `a_branch_already_gone_from_origin_is_said_as_gone`; yes: fails at `:5970` with the test of an empty answer (`:2161`) negated. `:5978` `git_reason_takes_what_the_remote_said_before_what_git_said`; yes: fails at `:5988` with the exclusion of the generic line (`:2193`) removed; its other three cases were not falsified | none on real data: a `pre-receive` hook on a bare folder in the test | built: proven by its tests only |

* **Gate:** the session through the Quilate CLI, one turn: `task check` exit 0 at 6b5cab8 (673 pass, 1 ignored, 0 fail); later commits change documents only; coverage not measured · **Judge:** Codex, read-only, one reading: `CLEAN`

### Wave 2: `plan` takes a `wip` branch's name as proof that the work was brought

* **Kind:** fix · **Depends on:** nothing · **Branch:** `fix/changed-work-is-brought-again`
* **Done-signal:** on two scratch copies whose untracked file changed after the first `apply`, the second `apply` writes a second branch holding the new content, and the third `plan` says «ya está».
* **Real data:** two copies without `origin` of one repository staged with git under `<scratch>\w2`, one untracked file each (the staging of item 4.7 of the earlier file).
* **Needs the operator:** nothing.
* **Gate:** - · **Judge:** -

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 2.1 | BUG-181 | `wip_add` (`crates/organize/src/plan.rs:1167-1223`) reads only `row.dirty_count > 0` (`:1174`) and returns `None` when the destination already has the branch (`:1214-1215`, the comment at `:1200` cites R-18 «already brought», by name), so `project_item` (`:1461-1479`) answers `Action::Present`. `apply`'s step skips by name too (`refs_exist`, `crates/organize/src/apply.rs:490-496`). The scan already stores a fingerprint of the uncommitted work per row (`dirty_hash`, `crates/git/src/lib.rs:701`, `crates/index/src/lib.rs:438-440`). First step, before any change: read `diff::dirty_hash` and its tests (`crates/git/src/lib.rs:1208-1276`) to confirm it changes when an untracked file's content changes; if it does not, the item is amended. Change: `import_wip_over_head` and `import_wip_without_head` (`apply.rs:1420-1483`) write the row's fingerprint as a trailer of the commit (`Sounding-Dirty-Hash: <hash>`); `wip_add`, when the branch exists, reads that trailer on the tips of this copy's `copia/<slug>/wip` and `wip-<n>` branches in the destination: one of them equals the row's fingerprint → `None`, as today; none does → the add is planned under the first free name (decision 5) and `apply` writes it. `plan` compares two strings and opens no source. R-18's sentence in `docs/ORGANIZE.md` is changed in the same commit to «already brought: a `wip` branch of this copy carries the same fingerprint». A branch without the trailer (written before this change) counts as different: one more bring, never a loss | in `crates/organize/tests/organize_flow.rs`: `uncommitted_work_that_changed_after_its_wip_branch_is_brought_again` (apply, change the untracked file, scan, plan → an add named `…/wip-1`; apply → that branch holds the new content, the first the old; plan again → `Present`); `uncommitted_work_that_did_not_change_is_not_planned_again`; `work_equal_to_the_second_of_two_wip_branches_is_not_planned_again` (the compare is against every `wip` tip of the copy); `a_source_with_incomplete_history_is_not_brought_on_every_apply` (the parentless builder writes the same trailer) | `P apply --dest <scratch>\w2\d`, the file of each copy changed, `P scan`, `P apply --dest <scratch>\w2\d` → the second run prints `paso wip:` for each copy; `git -C <target> show <…/wip-1>:<file>` → the new content; then `P plan --dest <scratch>\w2\d` → `ya está` |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 2.1 | installed build of 24f2b7a, two scratch copies with one untracked file each, applied, one line added to each file, scanned: `plan` → «ya está … (el destino ya tiene todo lo que aportan las fuentes)», `apply` → `Skipped … pasos 0+0` | in `crates/organize/tests/organize_flow.rs`: `:1500` `uncommitted_work_that_changed_after_its_wip_branch_is_brought_again`, `:1535` `work_equal_to_the_second_of_two_wip_branches_is_not_planned_again`, `:1610` `a_wip_branch_without_a_fingerprint_is_brought_once_more`; yes: the three fail with «any wip branch is enough» at `plan.rs:1241`. `:1526` `uncommitted_work_that_did_not_change_is_not_planned_again`; yes: fails with that comparison never true. `:1571` `a_source_with_incomplete_history_is_not_brought_on_every_apply`; yes: fails with the trailer left out of the parentless commit (the `add` passed at `apply.rs:1514`). `:1553` `work_that_changed_between_the_scan_and_the_apply_is_not_taken_as_brought`; yes: fails with the check at `apply.rs:1412` off. `plan.rs:1989` `the_fingerprint_is_read_from_its_trailer_line_and_never_from_the_subject`; yes: fails with the subject not skipped (`:148`) | build of db35ea2 on the same two copies and target: `plan` → «añadir ramas … se añaden 2 refs que le faltan» with `…/wip-1` for each; `apply` → `Done … refs 2 creadas … 2 verificadas`; `wip` still holds the first content and `wip-1` the changed one, with its `Sounding-Dirty-Hash`; scanned again, `plan` → «ya está». Again with the build of 8023021 after one more line in one copy: a third branch `…/wip-2`, then «ya está» | proven |

* **Gate:** the session through the Quilate CLI: `task check` exit 0 at 8023021 (680 pass, 1 ignored, 0 fail); later commits change documents only; coverage not measured · **Judge:** Codex, read-only: first reading one defect (closed at 8023021) and one accepted growth; second reading `CLEAN`

### Wave 3: a read that fails is taken as «nothing there»

* **Kind:** fix · **Depends on:** nothing · **Branch:** `fix/failed-reads-are-said`
* **Done-signal:** a copy waits because another repository's manifest cannot be read, with the manifest in its line, and an archived deletion whose configuration cannot be removed says so in an `aviso:` line.
* **Real data:** a scratch home under `<scratch>\w3` with a second indexed repository whose root `Cargo.toml` is a folder, and a scratch copy that would otherwise go; a scratch home with a branch `feat/cfg` level with `main` that has `branch.feat/cfg.remote` set.
* **Needs the operator:** nothing.
* **Gate:** - · **Judge:** -

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 3.1 | BUG-179 (e) | `crates/organize/src/bypath.rs`: a root manifest over `MANIFEST_MAX` (`:13`, checked at `:31`) is skipped, and one that `read_to_string` cannot read (`:34-36`, a non-UTF-8 file included) is skipped too; both name no path and the copy can go. `used_by_path` (`crates/organize/src/keep.rs:772-785`) reads the manifests of every indexed repository. Change (decision 6): `Cargo.toml` and `go.mod` are read by lines and `package.json` in chunks, bytes decoded lossily, with no limit on the file and 64 KiB on a line (`cargo_paths` and `go_paths` are already line scans, `:90`, `:171`); a file that is not there is nothing; an I/O error or a line over the cap is «unknown», and `keep` makes every copy outside that repository that would go wait with «no se pudo leer <manifiesto> de <otro>», of the kind `no se pudo` | in `crates/organize/tests/keep_flow.rs`: `a_manifest_that_cannot_be_read_keeps_the_copy_waiting` (a folder named `Cargo.toml` in another indexed repository; the copy it could not have named waits too, which is decision 6's reach); `a_manifest_over_one_mebibyte_is_read` (a path in its last line holds the copy, as «la usa por ruta»); `a_repository_without_manifests_holds_nothing`. In `bypath.rs`: a line of exactly 64 KiB is read and one byte more is unknown (R5); a non-UTF-8 manifest whose path is ASCII is read | `P keep <copy> --dest <home> --delete` → a line that starts with `[espera]` and holds `no se pudo leer` and `Cargo.toml`; the copy's folder is there |
| 3.2 | BUG-177 (b) | `forget_branch_config` (`crates/project/src/janitor.rs:653-675`) returns in silence when the local configuration cannot be opened (`:654-659`), skips an `entries` failure (`:662`) and discards `remove_multivar` errors (`:674`); the caller (`:584-586`) answers `Ok(Some(tag))`. Change: it returns what it could not do in each of the three places, and both callers of `archive_then_delete` (`sweep`, `:857`, and `sweep_named`, `:1658`) print «aviso: la configuración de <rama> no se pudo quitar: <motivo>» after the deletion's own line; the deletion still counts | `a_configuration_that_cannot_be_removed_is_said` in `crates/project/src/janitor.rs`: the branch has `branch.<name>.remote` set and `.git/config.lock` exists when it is deleted with `--archive`; the branch is gone, the tag is there, and the returned notes hold the line. The two earlier returns (`:654-659`, `:662`) are reached by a test only if a repository whose configuration cannot be opened still opens; if not, the ledger says so | scratch home, `feat/cfg` level with `main`, `git config branch.feat/cfg.remote origin`, a file `.git\config.lock` made by hand: `P janitor --repo inovacc/sounding --sweep --branch feat/cfg --archive` → `aviso: la configuración de feat/cfg no se pudo quitar` |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 3.0 | installed build of 988b9cdd: the help of every command holds three lines with a drive path; in the code, the skill text, the error of a home not set and the window's fixed `D:\\repos` | `ui/test/canonicalRepo.test.ts:8`, `:13`, `:18`, `:26`, `:32`, `:37`; yes: six changes to `ui/src/canonicalRepo.ts`, one at a time, each fail the test written for it. The texts of the help, the skill and the error have no test | build of 3587baf: the help of every command holds no line with a drive path (0; before 3). The window was not opened: its list is read in the tests only | proven in the help; built in the window |
| 3.1 | two clones of a real repository without commits for two years, one in the scratch home, the other to be judged, and a second indexed repository whose `Cargo.toml` is a folder: `keep <copy> --dest <home>` → `[se va] sin cambios, sin stashes y sin commit propio en 90 días; 1 refs en el destino` | in `crates/organize/tests/keep_flow.rs`: `:849` `a_manifest_that_cannot_be_read_keeps_the_copy_waiting`, `:884` `a_manifest_over_one_mebibyte_is_read`, `:912` `a_repository_without_manifests_holds_nothing`, `:669` `every_reason_keep_writes_has_a_kind`. In `crates/organize/src/bypath.rs`: `:323` `a_line_of_the_cap_is_read_and_one_byte_more_is_unknown`, `:366` `a_package_string_over_the_cap_is_unknown_only_when_it_is_a_path`, `:335` `a_manifest_that_is_not_utf8_is_read`. Yes: each fails with its own part of the change taken out; the last one did not at first (its byte was in another line than the path), and was corrected | the same copy with `--delete` → `[espera] no se pudo leer Cargo.toml de …\w3\home\inovacc\user`, kind `ilegible`, and its folder is there; with that manifest readable and naming the copy → `[espera] …\user la usa por ruta (Cargo.toml)`; with one that names nothing → `[borrado]`, and its folder is gone. A copy with a commit of its own of today shows both reasons under `[se queda]` (BUG-148's rule) | proven |
| 3.2 | a branch with a commit of its own, `branch.feat/cfg3.remote` set and `.git/config.lock` there: `janitor --repo <repo> --sweep --branch feat/cfg3 --archive` → branch deleted, tag `archive/feat/cfg3`, the configuration still there, nothing said | `crates/project/src/janitor.rs:3084` `a_configuration_that_cannot_be_removed_is_said`; yes: fails with the error dropped. The two earlier returns (the configuration cannot be opened, its entries cannot be listed) are reached by no test | the same with `feat/cfg4` → `aviso: la configuración de feat/cfg4 no se pudo quitar: failed to lock file '…/.git/config.lock' for writing: …` after the deletion's line; the branch is gone, the tag is there | proven |
| 3.3 | scratch index: `sessions open --all --dry-run` → `… pwsh -NoLogo -NoExit -Command claude --remote-control draw Lee docs/DRAW.md y trabaja` | `crates/cli/src/sessions.rs:1146` `an_argument_with_spaces_reaches_the_harness_as_one_in_both_shells`; yes: fails with only the empty argument quoted | → `… -Command claude --remote-control draw 'Lee docs/DRAW.md y trabaja'`; given to `pwsh -Command Write-Output`, the first form prints four lines and the second one. No tab was opened | proven |
| 3.4 | no task ran `ui/test/*.test.ts`, and one test failed (`ui/test/lumiCommands.test.ts:21`) | `ui/test/lumiCommands.test.ts:21`, its expected list with `/links` and `/doctor`; yes: it failed before the list was corrected. The task itself (`ui:test` in `Taskfile.yml`) has no test | `task ui:test` → exit 0, 29 pass | proven |
| 3.5 | an empty user folder: `plugin status` → `Claude Code: presente  <folder>  instalada -  (este Sounding 0.1.9)`, the folder does not exist | `crates/cli/src/plugin.rs:219` `a_host_without_the_plugin_is_not_said_to_have_it`; yes: fails with the old line | → `Claude Code: sin el plugin de Sounding; se instala con: sounding plugin install --host claude` and `Codex: no está en este equipo`; on this machine → `Claude Code: plugin de Sounding 0.1.0 en <folder>  (este Sounding 0.1.9)` | proven |

* **Gate:** the session through the Quilate CLI: `task check` exit 0 at c27dc27 (689 pass, 1 ignored, 0 fail); the test of 3.1 that reads a manifest with a byte that is not UTF-8 fails with the reading changed (`crates/organize/src/bypath.rs:353`, exit 201); later commits change documents only; coverage not measured · **Judge:** Codex, read-only: no defect; without evidence it names the window of 3.0 (not opened) and the test line of 3.4 (written since)

### Wave 4: a source found broken never reaches the code that brings whole branches

* **Kind:** fix · **Depends on:** wave 2 · **Branch:** `fix/broken-source-brings-whole-branches`
* **Done-signal:** a scratch source whose HEAD is detached on a deleted commit, scanned in that state, is applied; its whole branches are in the target and a line names the HEAD that did not resolve.
* **Real data:** under `<scratch>\w4`, a repository staged with git: `main` with two commits, `side` on the first, HEAD detached on a third commit whose object file is deleted before the scan; beside it a second source with HEAD on a missing object and no branch at all.
* **Needs the operator:** nothing.
* **Gate:** - · **Judge:** -

| Item | Row | Change (seam) | Test to add | Proof on real data → line expected |
|---|---|---|---|---|
| 4.1 | BUG-180 | `git::diagnose` (`crates/git/src/lib.rs:129`) answers `BrokenRefs` for any folder that has objects, HEAD and configuration and whose snapshot fails (`:218-224`): it is a catch-all, not only an unresolvable HEAD. It is stored as an unreadable row (`crates/cli/src/lib.rs:1153-1156`). `plan` turns it into a `left_out` item (`crates/organize/src/plan.rs:606-622`, `:715`) with no target, which `apply` cannot write (`item()` needs a target, `crates/organize/src/apply.rs:433`). `recoverable_item` (`plan.rs:1502-1556`) already gives an unreadable row a key `ruta:<root>`, the owner without origin, its folder name and a target from the namer, and `apply` runs `create` then `recover` for such an item (`apply.rs:459-465`, `:537`); `recover` does not bring branch by branch. `mirror` (`apply.rs:865-937`) does: one pack for all references, else one per reference, naming each that fails (`:904-906`); it lists only `refs/heads/` and `refs/tags/` (`:700`) and sets HEAD to the first whole branch without a word (`:953-970`). First step, before any change: `recover` is read, to say what it brings today for the other classes. Change (decision 7): at plan time a `BrokenRefs` row is probed; when it passes, the item is made by `recoverable_item` with the action `crear`, and `apply` runs `mirror` for it instead of `recover`. Three things `mirror` does not do today are added for this path: a source that does not open after `create` made the target removes that empty target; a source with no reference that came does the same (today the removal needs `incomplete > 0`, `:914`); and when the source's HEAD does not resolve, a `conflicto:` line says «HEAD de <fuente> no resuelve: el destino queda en <rama>». The working tree is not brought, and `apply` says so in one line («el árbol de trabajo de <fuente> no se trae») | in `crates/organize/tests/organize_flow.rs`: `a_source_found_broken_brings_its_complete_branches_and_names_its_head` (HEAD detached on a missing object before the scan; the target has `main` and `side`; a conflict names HEAD); `a_source_found_broken_with_a_broken_branch_names_it_too`; `a_source_found_broken_with_no_reference_is_not_planned_as_new` (the probe: the plan line still says «aún no se recupera», no target is made); `a_source_that_stops_opening_between_plan_and_apply_leaves_no_target`; the plan line of another unreadable class is unchanged | `P scan <scratch>\w4\src`, `P plan --dest <scratch>\w4\d` → a line that starts with `crear` for the first source and one with `aún no se recupera` for the second; `P apply --dest <scratch>\w4\d` → `Done`, `conflicto: HEAD de` and `no se trae`; `git -C <target> branch --format=%(refname:short)` → `main` and `side`; no folder for the second source under `<scratch>\w4\d` |

**Ledger**

| Item | Before | Test (seen failing) | Proof | State |
|---|---|---|---|---|
| 4.1 | build of f0abda0's predecessor 8a4fde24, two sources scanned already broken: `scan` → `skip … broken_refs … HEAD does not resolve`; `plan` → `recuperable … aún no se recupera` for both; `apply` → `Skipped` for both, nothing written | in `crates/organize/tests/organize_flow.rs`: `:1783`, `:1839`, `:1938`, `:1957`, `:1997`, `:2026`, `:2745`, `:2766`, `:2784`; yes: each fails with its own part of the change taken out. `:1904` (a source with no reference) passes with and without the change: it guards | build of 3305a50 on the same two: `crear …\sin-origen\s1 … (HEAD no resuelve; se traen sus ramas y etiquetas completas)`; `apply` → `Done … refs 2 creadas … 2 verificadas`, `conflicto: HEAD de …\s1 no resuelve: el destino queda en main`, `el árbol de trabajo de …\s1 no se trae`; the target has `main` and `side`; the source with no branch → `Skipped`, no folder. On a copy of the live index, read only: the 23 broken repositories of `D:\repos\pi-hole`, `obra\superpowers` and `Azure\azure-sdk-for-go` stay `recuperable`, none is `crear` | proven |
| 4.2 | installed build, in the folder that holds `copy` and `home`: `keep copy --dest home` → no repository | `crates/cli/src/lib.rs:3235`; yes: fails with the path left as typed. `:3251` and `:3265` guard the absolute and the empty folder | `keep`, `plan`, `states`, `map` and `release` with the relative folder and with the absolute one: 0 lines differ. On new scratch clones, with relative folders: `apply --dest home` → `Done github:me/tool-a … refs 1 creadas`; `move src-m --dest home` → the repository is in `home\me`; `intake src-i --dest home` → `[copiado] 86 archivos`; `join home/me/tool-j src-j/tool-j --apply` → the branch of the copy is in the home | proven |
| 4.3 | installed build, a home that is a `--depth 1` clone and a full copy: `keep` → `[se va] … 1 refs en el destino`; the same with a home cloned with `--filter` | `crates/organize/tests/keep_flow.rs:1322`, `:1359`; `organize_flow.rs:2827`; yes: each fails with its check off | `keep --delete` → `[espera] …\home\benawad\auth tiene la historia recortada y le falta la anterior, que esta copia tiene: …`, the copy's folder is there; the `--filter` clone → `[espera] … es un clon parcial: …` (its server ignored the filter: only the mark of a partial clone was proven, not missing files) | proven |
| 4.4 | installed build, one repository in its place with an untracked file: `plan` → `añadir ramas …\home\me\tool <- …\home\me\tool`; the build of ac34d13 applied it: a branch `copia/…/wip` in that repository | `crates/organize/tests/organize_flow.rs:2854`; not seen failing as a test: the defect was seen in the commands of `Before` | `ya está …`; on a copy of the live index `Azure\azure-sdk-for-java` goes from `añadir ramas 1` to `ya está 1`, and the 14 under `london-bridge`, which are of other copies, stay | proven |

* **Gate:** the session through the Quilate CLI: `task check` exit 0 at 3305a50 (706 pass, 1 ignored, 0 fail); later commits change documents only; coverage not measured · **Judge:** Codex, read-only: three readings of the code (a partial clone in the destination, a junction, and a plan that did not count the references left out: closed) and one of the wave (4.2 without a real run of the four commands that write: run since)

## Amendments

| Date | What changed | Why |
|---|---|---|
| 2026-12-22 | 1.1: `update_base` has a third caller, `land_one`: with a dirty base checkout `land` now reads `origin/<base>` again after its merges, so the sweep that follows judges against it | found by the change; the sweep still deletes only what the base holds |
| 2026-12-22 | 1.1: when the fetch fails and the checkout is clean, nothing is merged from an `origin/<base>` that may be old: «checkout base: no se pudo poner al día: no se pudo traer origin» after the `aviso:` line; no test makes that fetch fail | a base that could not be read again may be the one before the merge |
| 2026-12-22 | 3.2: the staging is a branch with a commit of its own, not one level with `main`; `Before` with the installed build of 24f2b7a: branch gone, tag `archive/feat/cfg2` written, `branch.feat/cfg2.remote` still set, nothing said | a branch the base holds is not archived, and its plain deletion already fails on the locked configuration and says so |
| 2026-12-22 | 1.1: the reading at the deliveries does show (b): wave 1 is delivered by the build installed before it from a base checkout with one untracked file, and wave 2 by the build of wave 1 from the same state; the file is removed afterwards | decision 4 took the state as one that could not be staged; an untracked file made for it stages it, on pull requests that are merged anyway |
| 2026-12-22 | 2.1: the first step is answered: `dirty_hash` (`crates/git/src/diff.rs:188`) hashes the kind, the paths and the content of every change, untracked files included. R-20 already asked to rebuild the `wip` only if it changed | read before any change |
| 2026-12-22 | 2.1: `apply` reads the fingerprint again after making the tree and writes no trailer when it is no longer the one of the plan; `git::dirty_hash` is public for it | without it, work that changes between the scan and the apply and then goes back would be taken as brought while the branch holds the other content |
| 2026-12-22 | 2.1, reach beyond the item: `release` reads the plan, so a copy whose work changed after its `wip` branch, or whose branch has no trailer, is no longer «everything held» until it is brought again; a change only in files the wip commit leaves out (build output, over 100 MB) brings one more branch with the same tree; with an unknown fingerprint and a `wip` branch there, nothing is brought and a note says it could not be compared | the comparison is by fingerprint, not by tree |
| 2026-12-22 | wave 3 gains item 3.0, BUG-182, before 3.1 and 3.2: the help, the installed skill and the error name no drive, and the window takes the canonical folder from the setting `destination` | a live defect found by a person on another machine goes first |
| 2026-12-23 | 2.1, after Codex: a fingerprint that cannot be read again after the tree is made is not written either; its next scan reads none, and the plan then says the work could not be compared | first form kept the plan's, which could name work the commit does not hold |
| 2026-12-23 | 2.1: every distinct change brought leaves one more `wip-<n>`; nothing prunes them (Codex, not critical) | the older work is never overwritten; the branches are the record, and only the person removes them |
| 2026-12-23 | wave 3 gains items 3.3 (BUG-183: an argument with spaces is one word for PowerShell) and 3.4 (BUG-184: a task `ui:test` runs the window's tests, and the list that failed is brought up to date) | 3.3: reported by another session with its steps, one function; 3.4: found when 3.0's tests were run |
| 2026-12-23 | 3.0: the canonical copy in the window follows both saved folders, as `repository_folders` says (`crates/app/src/main.rs:161`): one under the folder of the repositories in use goes before one under the folder of every repository; a folder `worktrees` directly under either is never canonical | the window knew only one fixed folder; without the exclusion every open feature would be listed as a project |
| 2026-12-23 | 3.1: a repository whose folder cannot be asked about at all (not «not found») has its three manifests named as unread, and every copy that would go waits | decision 6's reach; the line names the repository |
| 2026-12-23 | wave 3 gains item 3.5 (BUG-185: `plugin status` says apart whether the host is there and whether the plugin is) | reported by another session with its steps; one line of output |
| 2026-12-23 | 3.1: the copy of the proof is a clone of a repository without commits for two years, not the copy of this repository | a commit of its own of the last 90 days turns every wait into «se queda», with both reasons (BUG-148) |
| 2026-12-23 | wave 4 gains item 4.2 (BUG-187): a relative folder given to a command that compares it with the index (`keep`, `release`, `plan`, `apply`, `move`, `intake`, `join`, `states`, `map`) is made absolute when it is read; one already absolute stays as typed, since the journal keeps the destination by its text | found by the proof of 3.1; one function at the command line, the same commands wave 4 changes |
| 2026-12-23 | 4.1: a broken repository that already lies in the destination, or in the place of an organization of the person, is not planned as new; it stays `recuperable` without a target | on the live index 36 of the 45 broken sources are in their place under `D:\repos`: the first form would have made a second copy of each under `sin-origen`. What they need is BUG-188 |
| 2026-12-23 | 4.1: a linked worktree is never planned as new, and a source that also has a row of its own is brought by that row's item | its references are the main repository's; the same folder would be planned twice |
| 2026-12-23 | 4.1: `release` and `map` answer «falta» for a recoverable source whose target is there while it has a working tree, a stash or a reference the target lacks | «ya está» was read as «nothing to lose», and the working tree is not brought |
| 2026-12-23 | 4.1, after Codex: when the target holds only part of the source's references, the plan says how many are missing and that they are not brought | asking for all of them would make another `<name>-2` on every plan (BUG-10) |
| 2026-12-23 | wave 4 gains item 4.3 (BUG-189): a destination with its history cut does not hold a copy that has the history before the cut; `keep`, `release` and `map` say so | a live defect that could delete commits goes first; found while reading what BUG-188 needs, in the same functions 4.1 changes |
| 2026-12-23 | wave 4 gains item 4.4 (BUG-190): a repository in its place is not planned a branch of its own uncommitted work | an `apply` to `D:\repos` would write such a branch in the person's own repositories; found while proving 4.1 on the live index, in the function wave 2 changed |
