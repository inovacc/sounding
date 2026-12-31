# Zoom out report: waves 2026-12-12, branch life cycle (EGM stage 5)

Two fresh readers, read-only, model opus, read the file at `997149b`. Their findings, condensed; ids, severities,
evidence and proposed changes are theirs. `pr.rs` is `B:\platform\inovacc-shared\github\src\pr.rs`.

## `egm-zoom-out`

- **Z-1 · BLOCKER · 1.4.** The janitor decides "merged" against the tip of the local base (`janitor.rs:241-244`, `:280-286`, `:482-486`); a fetch never moves it, so `1 ramas borradas (1 ya en la base` cannot appear. Change: measure against `worktree::base_ref` (`worktree.rs:98-105`), stated as a change to what every sweep deletes, or reuse `--sync-main`.
- **Z-2 · MAJOR · 1.1.** `against_base` counts a branch as merged when the local base holds it (`worktree.rs:799-803`, `:814`), so BUG-91 (b) survives the fetch; it reaches every caller of `list`. Change: its own item and test; make room by turning 1.5 into a checkoff.
- **Z-3 · MAJOR · 1.4, decision 3.** Callers named wrongly: `finish` is called at `workspace.rs:670`, `finish_named` at `lib.rs:2044` and by the window (`crates/app/src/main.rs:753`). A fetch inside project functions makes the window fetch. The rule "git logic in the shared crate" (`docs/BACKLOG.md:21`, `:25`) is not cited. Change: one helper at the CLI entry of each acting command.
- **Z-4 · MAJOR · real data of waves 1, 2, 6.** Before and After use one scratch home and each run leaves state (`worktree.rs:325-333`, `:378-381`; `MAX_OPEN` 3 at `:21`). Change: make `S` afresh before every run.
- **Z-5 · MAJOR · 6.2.** The proof cannot fail: `jan-c` and `jan-d` have no commits, and the tables are already read again after the worktree removal (`workspace.rs:993-996`); they miss only the deletions after it (`:998-1027`). Change: one unpushed commit each; read again after `:1027`.
- **Z-6 · MAJOR · 4.1.** A change in another repository planned from a lead; a public read without search exists: `pr_resolve` with `PrSelector::Branch`, `pr_get`, `pr_view` (`pr.rs:853-882`, `:945`, `:970`). Change: reproduce first, then call that read.
- **Z-7 · MAJOR · 4.1 proof.** `task run:cli` inside the other worktree builds that worktree's sources (`Taskfile.yml:68-73`). Change: run the wave's built program by its path.
- **Z-8 · MAJOR · 4.2.** Wave 4 joins two causes; 4.2 duplicates `janitor --sweep`; `--kind` defaults to `feat` (`lib.rs:151`) and the row's second `--done` gave no kind. Change: drop 4.2, or match `*/<name>` as `find_feature` does (`workspace.rs:371-399`).
- **Z-9 · MAJOR · rows.** BUG-59 (`docs/BUGS.md:67`), BUG-36 (`:44`), BUG-109 (`:117`), BUG-118 (`:140`) sit on the file's seams and are in neither table. Change: BUG-59 as item 5.2, BUG-36 a checkoff, the other two excluded with a reason; redo the counts.
- **Z-10 · MAJOR · 5.1 proof.** The lead needs two registry records in one folder (`sessions.rs:385-392`, `:438-447`); `:910` is a test. Change: open a saved session whose folder holds a live session; add `registered_since` to the seam.
- **Z-11 · MAJOR · decisions 1-3.** They were the operator's before sealing: D3 amends his rule (`AGENTS.md:83`) for commands the exception does not name; D2 has a rule in the code already (`workspace.rs:91-94`); D1 defers B-55 to B-67. Change: ask the operator.
- **Z-12 · MAJOR · 3.4.** `ui/dist/` and `crates/app/gen/` are Sounding's shapes (`worktree.rs:643`); a casement proof cannot close BUG-48 (a). Change: prove on a Sounding scratch worktree.
- **Z-13 · NIT · depends on.** Waves 3 and 4 both change `worktree.rs` with no edge; 1.2 should say `--from origin/<branch>` keeps working.
- **Z-14 · NIT · 2.4.** `resolve_repo` `:19-21` first tries the short form as a path; the Before may already show the line. Change: say what happens when it does not reproduce.
- **Not checked:** nothing was run; whether `pr_view` exists at the pinned commit; the live worktree counts; the trees of casement, billing, connect, specs.

## `egm-inventive-catalyst`

- **C-1 · BLOCKER · 1.1, 1.4.** As Z-1 and Z-2. Transform: one rule, `base_ref`, in `inspect`, `sweep` and `against_base`. Cost: it reverses "merged still counts the local base too" of BUG-115 (`docs/BUGS.md:137`); the item must say so.
- **C-2 · MAJOR · wave 1, decision 3.** The goal promises listings from the remote's state; decision 3 gives stale refs and a notice. `sweep_named` judges nothing against the base (`janitor.rs:1317-1380`); `remove_worktrees` (`workspace.rs:985`) is missing from the fetch list; the `worktrees` listing has no item. Transform: a store owned by Sounding with alternates, or the rule change also covers listings.
- **C-3 · MAJOR · decision 2, 2.2.** `D:\repos\worktrees` puts working folders inside the destination, which holds only `<org>\<repo>` (`crates/organize/src/intake.rs:10-15`, `AGENTS.md:106-109`). Transform: `organize::work_area(dest).join("worktrees")` (`intake.rs:36-39`); elsewhere beside the repository (`workspace.rs:91-94`).
- **C-4 · MAJOR · 2.1.** Two matches can disagree; the proof's repository has `origin` `dyammarcano/quilate`; the origin match returns every copy (`repocmd.rs:41-51`). Transform: first `<root>\<org>\<repo>` over `organize::preferred_folders` (`crates/organize/src/lib.rs:75-83`), then the index, a unique hit only.
- **C-5 · MAJOR · 4.1.** As Z-6. Cost: with no open pull request `pr_resolve` reads every state; `Ambiguous` (`pr.rs:873-878`) must read as "none open".
- **C-6 · MAJOR · decision 4.** If search caught up, the Before shows the expected line and the skill makes 4.1 `already built`. Transform: the proof asserts `gh search prs --repo … --head <branch> --state open --json number` → `[]` just before; in the product, «already exists» becomes the cue to read the connection.
- **C-7 · MAJOR · 4.2.** As Z-8: reuse `find_feature`'s rule; the proof runs without `--kind`.
- **C-8 · MAJOR · 3.1.** "A path under `dist/`" is also met by inputs (`esbuild vendor/x.js --outdir=dist`). Transform: the folder under the tool's output key (`--outdir`, `-o`, last path); a negative test for an input; `SOUNDING_BUILD_OUTPUTS` (`worktree.rs:643`) could then go.
- **C-9 · NIT · 5.1.** As Z-10.
- **C-10 · NIT · dependencies.** The chain comes from the same-file rule; the only edge of use is 4.2 → 1.1.
- **Not checked:** no shell; the live `destination` setting; GitHub search's lag and `gh search prs`; every proof.
