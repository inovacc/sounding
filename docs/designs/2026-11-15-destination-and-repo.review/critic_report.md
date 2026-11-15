# Goldfish Review Report — Stage 7 (Critic)

**Target:** `docs/designs/2026-11-15-destination-and-repo.md` (FeatureRange 1-278)

| Reviewer | Status |
| --- | --- |
| `egm-design` | completed (1 Blocker, 10 Major, 4 Nit) |
| `egm-structural` | completed (5 Major, 7 Nit) |
| `egm-style` | completed (7 Major, 11 Nit) |

## Blocker
* **Self-holding source** (design 1; same as stage 5): `keep.rs:209` holders = every row under dest; `candidates` (`keep.rs:595-616`) never excludes the source; relaxing `keep.rs:188` lets `_origen\x` hold itself or be held by `_sin-origin\x` and be deleted without reaching `<org>\<repo>`. Holders must be `<dest>\<org>\<repo>` (or host form) only; test: a folder under dest with no `<org>\<repo>` gives 0 `Goes`.

## Major
* **commit/push write existing repositories** without ADR (B-18), scope (indexed only? `--repo` form) or Lumi/MCP gate (design 2).
* **Host folders contradict ORGANIZE R-1/R-11** ("There is no `_otros` folder"); amendment, plan change and test not listed (design 3, structural 4).
* **Bare repositories** out of scope per ORGANIZE §7; mirrors (ghidra…) would become large checkouts; sizes not given (design 4).
* **Run time and resume** of `move` over 1002/286/84 rows not estimated; BUG-13 ~34 min plans, BUG-1 ~26 min applies; scoped plan and resume not stated (design 5, structural 12).
* **D: as the only copy** of 286+59 repositories without remote: no risk/mitigation (backup, bundles, delete off until a backup) (design 6).
* **Provenance**: credentials in URL columns copied raw; no idempotency key; no link to current rows (design 7). No CUJ for provenance (structural 5).
* **Alternatives**: rationales are operator quotes, not trade-offs (D, C); missing alternatives: `gh` wrapper + re-index, staging out of dest, ATTACH/keep `consolidation.db` (design 8, structural 3).
* **`repo new` location** home vs destination; GitHub generate gives two commits; CUJ 4 depends on a manifest no template has (design 9).
* **ORGANIZE R-12/R-23/§3.7** not amended though sources inside dest are deleted (design 10).
* **Goal 3 vs `d-keys.json`** (design 11, structural 2, style 4).
* **"Stage C"** does not exist (structural 1, style 2, design 12).
* **Table arithmetic** `_origen` 1009≠1002, `_staging` 85≠84, `_otros` "+1" (style 1); "367 unindexed entries" unsupported (style 3).
* **"named with the reason it stays"** has no record or command (style 5).
* **Performance NFR** has no target; BUG-20 state unclear (style 6).
* **Spanish quotes without translation** (style 7).

## Nits
* Leftover names keep Spanish/underscore; MAX_PATH growth (design 13).
* Data-loss NFR omits the ignored-files hold (`keep.rs:474`) (design 14).
* Template re-analysis trigger; clone side effect; push with stdin null needs a non-terminal credential helper (`gitcli.rs:27`) (design 15).
* Terms: person/operator/author; "one shape"; Organizar, Lumi, Warden, `plan_into`, `moving_out`, `store_read` undefined; diagram uses code names (style 8-10).
* Open Questions hold decisions/dependencies (style 11, structural 8).
* "Renames move bytes" is inaccurate; "needs no copy for safety" overreaches (style 12).
* Secret filter wording; "any terminal"; "declared places"; number formats; "Rejected by author" prefix; incomplete sentence (style 13-18).
* No rev tag (structural 6, design docs may be exempt); Problem lacks solution pointer; Future Improvements repeat Non-Goals; `(built)` markers inconsistent; INFORME path goes stale (structural 6-11).
