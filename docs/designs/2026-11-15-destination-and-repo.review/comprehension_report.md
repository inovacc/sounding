# Comprehension Report — Stage 6

**Target:** `docs/designs/2026-11-15-destination-and-repo.md` (FeatureRange 1-278, DetailedRange 279-385). Reviewer `egm-comprehension`: completed.

**What this proposes**

One layout for `D:\repos`: organization folders, host folders, and one Sounding folder `.sounding` (`intake`, `files`). Ten underscore folders from an earlier script consolidation are emptied: scanned into the index, moved with Organizar's `move --delete`, waiting ones through `move-review` (Lumi), non-repositories renamed into `.sounding\files`. `_ledger` becomes a `provenance` table. New `sounding repo commit|push|template|new` (list and clone exist), git through the shared crate, index updated after. Templates are GitHub repositories analysed into a `templates` table.

**How the existing system works, per this document**

Sounding keeps a SQLite index (`scan`, `map`, `states`). Organizar plans into `<dest>\<org>\<repo>`, applies, deletes a source only when the destination holds all of it; today it refuses a source under the destination (`keep.rs:188`). `sounding new` creates under the home (`B:\platform`). Intake, `repo list|clone`, the `destination` setting and `gitcli::clone` were built 2026-11-15. `gh` work is invisible to the index.

## Findings

1. Major — "Stage C" (line 86) does not exist.
2. Major — Goal 1/3 vs `d-keys.json`: `_ledger` stays at the top level until the file leaves; goal not measurable as written.
3. Major — `repo new` location: home (Open Questions) vs destination (Templates via `repo clone`).
4. Major — naming of `<org>` for repositories without origin (`_sin-origin` 286, `_origen` 59) never explained.
5. Major — table sub-counts do not add up (`_origen` 1009 vs 1002, `_staging` 85 vs 84, `_otros` "+1" outside).
6. Major — "proof index" vs the real index: relation not explained.
7. Major — undefined terms: Sounding, Organizar, Lumi (trusted or checked?), Warden, operator vs person, home, project.
8. Major — `_entrada` vs `.sounding\intake`: same mechanism? what happens to the 4 lensr repositories?
9. Major — template registration: does `repo list` write rows or clone? when does analysis run?
10. Major — non-GitHub template path vs CUJ 4 "exists on GitHub".
11. Nit — form of `--repo <r>`; `repo_key`, `plan_into`, `moving_out`, `store_read` unglossed.
12. Nit — `copia/…/wip` ref scheme assumed.
13. Nit — `mapa-borrado-archivos.csv` missing from the table.
14. Nit — operator quotes only in Spanish.
15. Nit — rollback has no procedure.
16. Nit — B-24/B-26 unexplained; YAML dependency unclear.
