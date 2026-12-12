[DEPENDENCY] 1.1: The plan groups `--finish` behavior with fetch/count changes, but `--finish` depends on wave 3’s worktree cleanup seam; no dependency on wave 3 is listed (wave file, item 1.1).

[DEPENDENCY] 1.2: The default base and `--from` behavior depends on the remote-fetch work in wave 1.1, but that dependency is not stated (wave file, item 1.2).

[DEPENDENCY] 1.5: `--done` judging against `origin/<base>` depends on fetching the remote first; item 1.5 has no dependency on the fetch item (wave file, item 1.5).

[PROOF] 4.1: The proof requires `gh pr create` and `gh search`, but the repository’s own-command rule forbids using `gh` by hand for pull-request work (AGENTS.md, Boundaries; wave file, item 4.1).

[PROOF] 5.1: `task run:cli` builds and runs the current source, but the proof requires a saved session and a live Claude session in the same folder. The proof does not specify how to create or identify those inputs (wave file, item 5.1).

[CLEAN] Reviewed all wave items’ orchestration dependencies and real-data proofs against the plan and the stated repository rules.