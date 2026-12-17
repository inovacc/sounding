# Zoom-out report: waves 2026-12-17 (EGM stage 5)

Two fresh, read-only readers (model opus) read the draft at `55adb02`, `concepts_brief.md`, the registers,
`AGENTS.md`, the earlier waves file and the cited code. Neither ran a command. Their findings, condensed; the
classification of each is in `goldfish_review_report.md`.

## egm-zoom-out (1 CRITICAL, 11 MAJOR, 6 MINOR)

- Z1 CRITICAL, 1.1: `remove_checkout` runs `preserve_analytics_and_clean_build_outputs`
  (`crates/project/src/worktree.rs:1218`) before `delete_folder` (`:1219`): it moves `.scripts` and deletes
  `crates/app/gen`, `ui/dist`, `ui/tsconfig.tsbuildinfo` (`:939-995`) before the rename proves the folder can go;
  `Held` then says «no se borró nada» falsely; a holder inside `.scripts` or `ui/dist` gives `Io`, not `Held`. The
  proof's fresh worktree has none of these, so it cannot see it. Make 1.1 a change: rename first.
- Z2 MAJOR, wave 1 data and every writing proof: a finished `held-b` refuses new worktrees (`worktree.rs:206-218`);
  1.1 consumes `held-a`; Before runs of 3.1, 3.2 and 4.2 leave their result for the After. Every writing proof
  runs on data made afresh.
- Z3 MAJOR, 1.4 against 1.5: decision 3 makes `--finish` skip an in-use worktree in silence
  (`janitor.rs:1133-1134`), what BUG-146 removed; without decision 3, 1.4 needs no change of its own.
- Z4 MAJOR, 1.5: BUG-68's shape already reads «abierto» since BUG-122; decision 3 puts a process scan into
  `Feature::finished`; the row names claude's registry as its source; the listing seam is `:1714-1725`, not `:1832`.
- Z5 MAJOR: BUG-73, BUG-169 and BUG-146 are proven by items of this file and are left as not reached.
- Z6 MAJOR, 2.1: the file rewrote BUG-99's acceptance (per file, any repository) where the row states a whole-tree
  rule in the home.
- Z7 MAJOR, 2.1: a second definition beside the move's per-blob check (`keep.rs:622-633`).
- Z8 MAJOR, 3.3: the note sends the user to `sounding scan`, which fails there (BUG-160 b); `Plan` has no plan-level
  notes; `S apply` prints none.
- Z9 MAJOR, 3.1/3.2: `git_tree_holding` (`crates/app/src/main.rs:294-310`) already exists; `S apply` never prints a
  skipped item's reason (`crates/cli/src/lib.rs:2500-2518`); read with `S plan`.
- Z10 MAJOR, 4.2: the reproduction cannot reproduce (ignored `/bin/` is not dirty); the change narrows and widens
  the row; the step's detail is never printed (`lib.rs:2261-2264`); reuse `keep::regenerable`.
- Z11 MAJOR, 2.2: compiling `hacks\java6-messaging\src` alone writes no `.class` (it imports
  `java\src\main\java`); `java6-classes`/`java8-classes` are ignored only under `hacks\java6-messaging`; `cargo
  check` bare breaks R3.
- Z12 MAJOR, decision 1: the `deferred` class needs the operator's word; BUG-42's reason is wrong (codex gets no
  `--remote-control`); the standing go is at `AGENTS.md:69-73`.
- Z13 MINOR, 4.1: "skip every" leaves keep waiting for commits only those refs hold; drop `join (:1527)` from the
  seam.
- Z14 MINOR: REL rows not counted; BUG-122 and BUG-146 read unevenly; B-68 is half met; BUG-10 is a decision owed.
- Z15 MINOR: BUG-67, 70, 83, 85, 68 state no Wanted and are not marked `derived`.
- Z16 MINOR: `mklink` and `Move-Item` need their folders made first; the shared `S` can be replaced by another
  wave's build; `sysinfo` named without a cached version.
- Z17 MINOR: decision 2's search misses claude's registry `cwd` and `tasklist`; use `repo_arg`; give 1.3's lines.
- Z18 MINOR: `done_lines` prints the full worktree name; say expected lines are substrings.

## egm-inventive-catalyst (1 CRITICAL, 10 MAJOR, 4 MINOR)

- C1 CRITICAL, 1.4/1.5: as Z3; transform: keep `finished()` pure, report in-use as a refusal with the lock.
- C2 MAJOR, 1.2: as Z1; transform: rename aside, then preserve/clean from the aside path, rename back on failure.
- C3 MAJOR, 1.1: a kept `--done` closes the workstream anyway (`crates/cli/src/workspace.rs:244-249`); close it
  only when the folder or branch-only case ended. 1.1 cites the wrong test.
- C4 MAJOR: proofs share state (as Z2); create `held-c` before `held-b` is pushed.
- C5 MAJOR, 1.5: the rename already protects; take the label from Sounding's own records, not a process scan.
- C6 MAJOR, decision 2: sysinfo misses holders of files, elevated and other users' processes; windows-sys can
  list the processes holding the folder (`FileProcessIdsUsingFileInformation`); the most common holder is the
  caller's own terminal, which Sounding inherits; there are six `allow(unsafe_code)` while `AGENTS.md:9` says one.
- C7 MAJOR, decision 4: the per-file deletion clause tests nothing; reuse join's writer to build the tree and
  compare one tree id.
- C8 MAJOR, decision 4: the remote clause works against "only the default branch stays on the remote"
  (`AGENTS.md:76-78`); it is the operator's.
- C9 MAJOR, waves 2 and 4: three build-output lists; widening keep by name decides BUG-171; 4.2 must not break the
  move's check; a file over 100 MB is not build output.
- C10 MAJOR, 4.1: skipping `copia/` drops the commits nesting carries; flatten instead (the operator's).
- C11 MAJOR, 4.2: the reproduction can only confirm the guess; read omni's own `wip` branches first.
- C12 MINOR, 3.1/3.2: one path walk covers both and the window.
- C13 MINOR, 2.2: check `git status` and `git check-ignore` before the proof.
- C14 MINOR, 4.1: the proof shows part a only; run two `--apply` rounds.
- C15 MINOR, 3.3: a stat predicate is enough; the note's advice does not help (BUG-160).
