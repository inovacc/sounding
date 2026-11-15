# Consolidated Goldfish Review — destination and `sounding repo`

**Target:** `docs/designs/2026-11-15-destination-and-repo.md`. Stages 5-9 run without checkpoints. 10 reviewers, all completed. Stage reports beside this file.

## Verdict
Not ready. One defect runs through stages 5, 7 and 9 and is a data-loss path; stage 8 says the design should be rewritten around a smaller shape rather than patched.

## Action items

### 🔴 Blocker
| # | Item | Raw findings |
|---|---|---|
| B1 | Holders are canonical repositories only (`<dest>\<org>\<repo>`), never the source, an old folder or `.sounding`; test that a folder under dest with no canonical copy gives 0 deletions | S5 zoom-out 1, catalyst F1; S7 design 1; S9 readiness 1, codebase 2 |
| B2 | Only `.sounding\intake` is a legal source under dest; old folders are carried into intake by rename first (Alternative A adopted); the guard runs before apply, not only in `judge` | S5 catalyst F2; S8 1; S9 readiness 2, codebase 1 |
| B3 | Phases, each buildable and tested; folder runs gated on landed code | S9 readiness 3 |
| B4 | One place and one flow for `repo new` | S5 zoom-out 8; S6 3; S7 design 9; S9 readiness 4 |
| B5 | BUG-19 traced before the design names a fix; BUG-20 measured (the paging fix already exists) | S5 zoom-out 5; S9 codebase 3-4 |

### 🟡 Major
| # | Item | Raw findings |
|---|---|---|
| M1 | Split: cleanup (runbook of existing commands + B1/B2) and `sounding repo` (separate design) | S5 zoom-out 2; S8 4 |
| M2 | Same-drive rename straight to `<org>\<repo>` for single-copy projects, or keep mirror path — decide | S5 zoom-out 3, catalyst F4 |
| M3 | Reversible delete (`.sounding\trash`) or backup before `--delete`; D: as only copy | S5 catalyst F3; S7 design 6 |
| M4 | Keep `consolidation.db` as a file; no provenance table until a question needs it | S5 zoom-out 4, catalyst F7; S8 5; S7 design 7 |
| M5 | Keep ORGANIZE R-1/R-11 (other hosts at `<org>\<repo>`); or amend R-1, R-11, R-12, R-23, §3.7, §7 explicitly | S5 zoom-out 10; S7 design 3, 10, structural 4; S9 both |
| M6 | Templates = GitHub `is_template`; facts at list time; one creation path from the local clone; binary files | S5 zoom-out 6, catalyst F5, F8; S8 3; S9 both |
| M7 | Index refresh when `.git` is newer than `scanned_at`; `repo commit/push` thin wrappers with an ADR | S5 catalyst F6, zoom-out 7; S7 design 2; S8 2 |
| M8 | Bare repositories (`_loose-git`, `_mirrors`): rule or stay with reason | S7 design 4; S9 both |
| M9 | Run time, scoped plan and resume per folder | S7 design 5 |
| M10 | Fix facts: table arithmetic, "Stage C", Goal 3 vs `d-keys.json`, proof index, `<org>` for repositories without origin, translations, definitions | S6; S7 style, structural |

### 🟢 Nit
* `already_here` treats any row under dest as in place (shipped code, `repocmd.rs`); `publish` uses its own git; leftover names in English by content; verification pass conditions; style wording.

## Traceability
Every raw finding is in its stage report: `zoom_out_report.md` (S5), `comprehension_report.md` (S6), `critic_report.md` (S7), `intermediate_zoom_out_report.md` (S8), `implementation_readiness_report.md` (S9).
