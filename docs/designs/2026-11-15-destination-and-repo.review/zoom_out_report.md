# Goldfish Review Report — Stage 5 (Initial Zoom Out)

**Target:** `docs/designs/2026-11-15-destination-and-repo.md` (lines 1-385)

## Reviewer Status

| Reviewer | Status |
| --- | --- |
| `egm-zoom-out` | completed |
| `egm-inventive-catalyst` | completed |

## Prioritized Findings

### Self-holding source under the destination — Severity: Blocker
* **Lens:** zoom-out (Blocker), inventive-catalyst (Major, F1)
* **Scope:** Emptying step 2; Impl item 1; NFR Data loss
* **Description:** `keep.rs:209` takes every row under `dest` as a holder and `candidates` (`keep.rs:607-612`) never excludes the row's own root. With the guard relaxed, `D:\repos\_sin-origin\x` holds itself and is deleted even when its apply failed (BUG-19); sibling copies in `_origen`/`_staging`/intake hold each other.
* **Recommendation:** one zone classifier (canonical `<org>\<repo>` / intake / files / legacy); holders are canonical rows only; guards and `already_here` use it.

### Intake has no way out — Major (catalyst F2)
* `move` refuses `.sounding\intake` (today's and the proposed guard). Intake must be a legal source zone; files never a source or holder.

### Same-drive rename straight to `<org>\<repo>` for single-copy projects — Major (zoom-out 3, catalyst F4)
* Mirror + `wip` + delete loses ignored files/hooks/config and makes `.env`-holding repositories wait forever (`keep.rs:474-481`). Rename when the item is `crear`, no other copies, target absent; keep Organizar's path otherwise. Watch nested repos, worktree gitdirs, credentials in origin.

### Reversible delete — Major (catalyst F3)
* All sources share the destination's drive: delete = rename to `.sounding\trash\<run>`, purge later after a re-check.

### Split the design — Major (zoom-out 2)
* One-time cleanup and lasting `sounding repo` feature share no data flow; ship separately.

### Provenance import is speculative — Major (zoom-out 4), Nit (catalyst F7)
* Zero-code: keep `consolidation.db` as is under `.sounding\files`; or import tables verbatim with a view.

### BUG-20 diagnosis is wrong — Major (zoom-out 5)
* `repo.rs:462-506` already passes the limit to `connection_pages` (`shared.rs:413,430-435`) with no client filter; the 2 min 9 s comes from elsewhere. Measure first.

### Templates: one creation path, no cache table, reuse — Major (zoom-out 6, catalyst F5, F8)
* GitHub `generate` makes its own commit, so CUJ 4's "one commit" fails; use the local clone copy + today's `publish`. Compute facts at list time (or store `analysed_head`). Reuse `project::catalog::stacks_of`; defer or adopt cargo-generate placeholders.

### commit/push need an ADR — Major (zoom-out 7)
* They write into existing repositories; B-18 says such an exception needs its ADR.

### Where `repo new` lands is contradictory — Major (zoom-out 8)
* Open Question keeps the home (`B:\platform`), Templates clones into the destination.

### Leftover handling has no component — Major (zoom-out 9)
* Reuse `release`/`github::disk::survey` as the gate and intake's rename as the mover; a `.bundle` or an unindexed bare repository must not be filed as "files".

### Host folders contradict ORGANIZE R-1/R-11 — Major (zoom-out 10), Nit (catalyst F9)
* Either keep R-1 or amend it; dotless `host-port` names can collide with account names.

### Index currency outside Sounding — Major (catalyst F6)
* Re-read a row when `.git` files are newer than `scanned_at`; check disk at `<dest>\<org>\<repo>` before cloning.

### Nits
* One guard extracted from `intake.rs:119-125` (zoom-out 11).
* `_entrada`: move, not rename (zoom-out 12).
* Code-level detail in the architecture text; BUG-19 trace belongs in BUGS (zoom-out 13).
* `publish` uses its own git closure; `repo commit` re-declares git flags; two prompt mechanisms; no `--template` flag; `new` vs `repo new` (zoom-out 14).
* "Stage C" does not exist; `mapa-borrado-archivos.csv` missing from the table; Goal 3 vs `d-keys.json` (zoom-out 15).
* Leftover names keep Spanish/underscore names; name by content (catalyst F10).
