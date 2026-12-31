# Zoom out report: docs/waves/2026-12-18-judge-fresh-state.md

EGM stage 5, the file at e25bfea. Two fresh read-only readers; neither ran a program. Their findings in one line each;
how each was resolved is in `goldfish_review_report.md`.

## Reader 1: egm-inventive-catalyst (12 findings)

| # | Severity | Finding |
|---|---|---|
| C-1 | HIGH | a listing that fetches breaks `AGENTS.md:91-92` and reverses decision 3 of the 2026-12-12 file |
| C-2 | HIGH | `keep --delete` never reads the verdict of `duplicates`, and takes an unreachable object as held |
| C-3 | HIGH | after a fetch, BUG-159's own case (a squash merge) still reads `abierto`; a branch pushed without `-u` too |
| C-4 | HIGH | `(base trunk)` cannot print: `base_choice` needs a local branch |
| C-5 | HIGH | the comparison of 3.1 would run under the window's index lock and in three callers |
| C-6 | MEDIUM | proofs of 1.2, 1.5, 2.1, 4.2, 4.3, 4.4 and 4.5 cannot print their line as set up |
| C-7 | MEDIUM | the fetch is serial, has no deadline, and its failure is not in `--json` |
| C-8 | MEDIUM | the asking session could be known from claude's registry |
| C-9 | MEDIUM | the kind is chosen before `--done` and `--deliver`, which would be changed by another session's branch |
| C-10 | MEDIUM | `ls-remote <kind>/<name>` matches the end of a name |
| C-11 | MEDIUM | the age line of `janitor --all` gives nothing to act on |
| C-12 | MEDIUM | `repo move` moves the stored copy and leaves the one in use with the old `origin` |

## Reader 2: egm-zoom-out (15 findings)

| # | Severity | Finding |
|---|---|---|
| Z-1 | HIGH | same as C-1 |
| Z-2 | HIGH | B-90, about the lines waves 1 and 2 edit, is left out |
| Z-3 | HIGH | same as C-4 |
| Z-4 | HIGH | an empty repository has nothing to sweep, so 4.5 gives no error |
| Z-5 | HIGH | `--sync-main` returns before the refusal when nothing moves; BUG-25's refused branch is never produced |
| Z-6 | HIGH | the reason given for wave 3 is not what the code does |
| Z-7 | MEDIUM | the comparison belongs in `organize::duplicates`, where reftable is already read |
| Z-8 | MEDIUM | setups of 2.1, 1.5, 4.4 and 1.2 |
| Z-9 | MEDIUM | 1.5 proves the held folder, not BUG-53's ignored content |
| Z-10 | MEDIUM | 4.1 and 4.2 expect branches in the wrong list |
| Z-11 | MEDIUM | the kind belongs inside `feature`; `WorktreeRule` is enough for 1.1 |
| Z-12 | MEDIUM | the janitor already asks the remote (`stale_origin_line`) |
| Z-13 | MEDIUM | 3.2's dry run can stop at later checks; the first fact cannot show in today's output |
| Z-14 | MEDIUM | wave 4 has no change of its own beyond one condition; open rows not reached have no reason |
| Z-15 | MEDIUM | five parts called "proof owed" already have their lines; backlog rows marked done are counted open |
