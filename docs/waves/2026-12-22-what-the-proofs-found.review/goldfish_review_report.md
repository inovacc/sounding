# Goldfish review: what the proofs of 2026-12-22 found

Stage 5, 2026-12-22. Two fresh read-only readers on opus, with the file, the brief, the registers, `AGENTS.md` and
the repository: `egm:egm-zoom-out` (Z, 14 findings) and `egm:egm-inventive-catalyst` (C, 14 findings). The zoom-out
reader said it could not open its own standard file and worked from its audit vectors. Each claim about the code was
read at the line cited before it was classed: `crates/cli/src/workspace.rs:1346-1391`, `:2152-2200`, `:3926-3938`,
`:5795-5810`; `crates/organize/src/apply.rs:696-702`, `:876-926`; `crates/organize/src/plan.rs:1502-1510`;
`crates/organize/src/keep.rs:772-786`; `dirty_hash` in `crates/git/src/lib.rs:701` and `crates/index/src/lib.rs:438-440`.

| # | Finding | Class | What was done |
|---|---|---|---|
| Z1, C1 | 1.2: git's stderr is piped, not inherited; the «bare» line is inside Sounding's own message; the assertion could not fail | PROPOSE FIX | seam restated; the change is the reduction to one line |
| Z2, C1 | 1.2: «last line starting with error: or !» picks the generic line, not the hook's words | PROPOSE FIX | order of preference written: `remote:` lines, first `error:` that is not the generic one, the `[rejected]` line |
| C1 | 1.2: a branch already gone from origin is not a failure | PROPOSE FIX | `ls-remote` on failure; «ya no estaba en origin»; a test for it |
| Z6, C7 | 1.1: the live reading prints the same line before and after | PROPOSE FIX | decision 4 and the proof cell say the reading does not show (b); the match is «commits que origin/main no tiene: se queda» |
| Z8 | 1.1: the test to add already exists and asserts the defect | PROPOSE FIX | the existing test is renamed and its assertion flipped |
| C5 | 1.1: the fake forge fast-forwards; the squash case is not covered | PROPOSE FIX | a squash test added; the first report's cause said to be a hypothesis |
| C6 | 1.1: a second fetch patches a coupling; fetch in `update_base` with an explicit refspec and no prune | PROPOSE FIX | the change moved into `update_base`, with both constraints |
| C14 | 1.1: `deliver_without_worktree` and a pull request with another base are outside the change | PROPOSE FIX | Goal narrowed; both listed under the parts that stay open |
| Z7, C4a | 2.1: comparing with one branch never converges after `wip-1` | PROPOSE FIX | the compare is against every `wip` tip of the copy; a test for it |
| C3 | 2.1: comparing trees in `plan` writes objects or reads every dirty source; the scan already has `dirty_hash` | PROPOSE FIX | the fingerprint is written as a commit trailer and `plan` compares two strings; first step confirms what the fingerprint covers |
| Z9 | 2.1: cost and reuse | PROPOSE FIX | resolved by C3: `plan` opens no source |
| C4b | 2.1: the parentless builder gives another tree | PROPOSE FIX | resolved by C3; a test for incomplete history |
| C4c | 2.1: R-18 is changed without being named | PROPOSE FIX | the item names it and changes its sentence in the same commit |
| C2 | 2.1: advance the first branch with a two-parent commit instead of a second branch | DECLINE | decision 5 records it: `apply` adds references and never moves one, and its sentence to the user says so; one more branch per changed bring is the stated cost |
| Z4, C11 | 3.1: «unknown» holds every copy, not the one named; non-UTF-8 fails the read; a missing file must stay nothing | PROPOSE FIX | decision 6 states the reach; lines and chunks read lossily with no file limit; missing is nothing; tests for each |
| Z13 | 3.1: the proof accepted `[espera]` or `[se queda]` | PROPOSE FIX | `[espera]` only |
| Z12, C13 | 3.2: the test set no `branch.<name>.*` key; two callers; the staging branch must be in the base; the empty header | PROPOSE FIX | key set, both callers named, branch level with `main`, the header listed as open |
| C13 | 3.2: let the sweep remove sections of branches that no longer exist | DECLINE | it would touch sections left by deletions the sweep did not make; the row asks for the failure to be said |
| Z3, C8 | 4.1: on the staged data `mirror` gives no `conflicto:` line | PROPOSE FIX | the HEAD line is part of the change |
| Z5, C9 | 4.1: `recoverable_item` already exists; `BrokenRefs` is a catch-all; two paths leave an empty target | PROPOSE FIX | the template named; a probe at plan time (decision 7); both empty-target paths closed, with tests |
| Z10, C9 | 4.1: `apply.rs:467-468` is not what stops the row | PROPOSE FIX | cited as `item()` at `:433` and the `create` → `recover` path at `:459-465` |
| C10 | 4.1: the working tree of the broken source is not brought | PROPOSE FIX (stated) | not built in this item; `apply` says it in one line and the file lists it as open |
| C12 | 4.1: a path key makes a second repository beside a healthy copy | PROPOSE FIX (stated) | «origin's owner» dropped; the limit and the key change on repair listed as open |
| Z11 | other cited lines (`:2190-2198`, janitor `:674`, bypath `:34-36`, `mirror` to `:937`) | PROPOSE FIX | corrected |
| Z13 | 2.1's third command lacked `--dest`; 1.2's proof was the test again | PROPOSE FIX | corrected; 1.2 says «none on real data» |
| Z14 | Seats and decision 2: the compile rule is relayed, not heard | ESCALATE | marked «awaiting his word» in the Seats line and decision 2 |

No CONTEST. One ESCALATE, for the operator: who compiles (the quilate session, as `~/.claude/CLAUDE.md` says, or
each session through Quilate's CLI, as the quilate session relayed on 2026-12-22).
