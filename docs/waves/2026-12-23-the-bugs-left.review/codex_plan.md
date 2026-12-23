[ACCEPTANCE] 1.1/1.3: BUG-188(a) includes `keep` and `release` holding a copy that has the history before the cut, but the real-data proof only exercises `release`; there is no `keep` proof (docs/waves/2026-12-23-the-bugs-left.md:28,98).

[PROOF] 1.2: the real-data proof only runs `scan`; the row’s acceptance also requires a reftable repository to be indexed, which this checks, but it does not establish the item’s stated `keep` behavior for unknown changes and stashes (docs/waves/2026-12-23-the-bugs-left.md:97).

[ACCEPTANCE] 2.1: BUG-178 requires deleting the local branch when the base holds it. The proof checks only the wave’s own delivery, and does not establish that the base holds the branch or that cleanup preserves branches with unpushed commits or checked-out worktrees (docs/waves/2026-12-23-the-bugs-left.md:30,118).

[PROOF] 2.2: the proof cell says the test is the proof, while the rubric requires real-data proof; it also says no other-base pull request will be made on GitHub. The proposed test can establish the forge call is skipped, but the real-data proof as written does not run (docs/waves/2026-12-23-the-bugs-left.md:119).

[PROOF] 3.1: the command’s first expected result distinguishes the change from today, but the other two are expected to remain unchanged and the proof does not require the explanation text promised by the done-signal (docs/waves/2026-12-23-the-bugs-left.md:131,138).

[PROOF] 4.1: the real-data proof checks one pair against a broad range, not the named set’s per-repository unique lines, each pair’s common lines, or the all-repositories common lines required by BUG-74 (docs/waves/2026-12-23-the-bugs-left.md:32,156).

[PROOF] 5.1: the proof runs the installed executable by absolute path, so it does not show that a new terminal finds `sounding` through PATH as BUG-186 requires (docs/waves/2026-12-23-the-bugs-left.md:34,176).

[PROOF] 5.4: the proof checks the notice and resulting plugin status, but does not establish that choosing “no” is remembered; that is an acceptance part of the item’s own change description (docs/waves/2026-12-23-the-bugs-left.md:179).

[MISSING] all: the plan names no `docs/ROADMAP.md` and it is absent in this worktree, so the requested register count cannot be checked against roadmap rows. The supplied `ISSUES=1: orchestration aproach` is not mapped to a wave or listed under “Not in this run”; the section’s arithmetic is stated but cannot be reconciled from the counted register rows here (docs/waves/2026-12-23-the-bugs-left.md:38-51).

CLEAN: the five-wave breakdown covers the six rows listed as in this run, and the plan records the operator-owned decisions and the intentionally partial BUG-188 acceptance (docs/waves/2026-12-23-the-bugs-left.md:24-36,53-69).