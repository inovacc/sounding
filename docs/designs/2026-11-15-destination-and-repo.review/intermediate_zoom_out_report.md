# Goldfish Review Report — Stage 8 (Intermediate Zoom Out)

**Target:** full file. Reviewer `egm-zoom-out`: completed. Verdict: not ready; rewrite around a smaller shape.

1. **Major — adopt Alternative A.** `intake.rs:119-121` already carries a folder under the destination and renames on the same drive. With intake as the only legal source under dest and holders = "under dest and not under `.sounding`", the guard is one prefix test, no zone classifier for underscore names; what remains in intake is by definition not imported.
2. **Major — index refresh on disk change (catalyst F6) is the currency mechanism**; `repo commit`/`push` become thin wrappers kept only because the operator asked, or a later slice.
3. **Major — no `templates` table or `template add|remove`**: GitHub's `is_template` (`repo.rs:140`, settable `repo.rs:804`) is the registry; facts computed at list time.
4. **Major — the cleanup is a runbook of existing commands plus the one guard change**; host-folder naming and provenance table each need their own justification (R-1/R-11 already place other hosts at `<org>\<repo>`, `-2` suffix on collision).
5. Nit — `organize_journal` and `copia/<slug>` refs already answer provenance for every move; the old ledger is a closed record.
6. Nit — redraw the destination diagram after the decisions (`.sounding\trash`, no host line).
