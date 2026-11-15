# Goldfish Review Report — Stage 9 (Implementation Readiness)

**Target:** DetailedRange 279-385.

| Reviewer | Status |
| --- | --- |
| `egm-implementation-readiness` | completed (4 Blocker, 10 Major, 2 Nit) |
| `egm-codebase-details` | completed (4 Blocker, 9 Major, 5 Nit) |
| `egm-style` | completed (7 Major, 10 Nit) |

## Blockers
1. **Self-holding source** (both): `held` must exclude rows under `folder`, the other old folders and `.sounding`, in `candidates` and in the pre-delete re-check; test: two identical copies under `<dest>\_x` and nothing at `<org>\<repo>` stay `espera`.
2. **Guard placement and signature** (both): `Cmd::Move` (`cli/lib.rs:1222-1273`) runs `plan_into` and `apply_part` before `moving_out`; the only overlap check (`keep.rs:188`) is reached after apply wrote. `judge` has no plan targets; `moving_out` gains them or the check moves before apply; second caller `app/src/move_review.rs:69`.
3. **No phases** (readiness): split into phases each buildable and tested; tie folder runs to landed code.
4. **`repo new` location and flow** (readiness): one ordered flow per template source, one target folder.
5. **BUG-19 left as an investigation** (codebase): `wip_add` (`plan.rs:997-1017`) with `…/wip-1` present returns `None` (work not planned); decide idempotence vs `wip-2`; name every caller (`plan.rs:962`, `1172`).
6. **BUG-20 fix is a no-op** (codebase): `repo_list` (`repo.rs:462-507`) already passes the limit to `connection_pages` (`shared.rs:413, 430-436`), test `connection_pages_follow_cursors_and_cap_at_the_limit`; the stale note `repo.rs:14-15` misled the diagnosis. Measure first.

## Major
* Missing files/deps: `crates/cli/Cargo.toml` (rusqlite, TOML, YAML, CSV readers; the shared crate's `prompter` feature is off by default), `crates/project/src/catalog.rs` (`stacks_of` private), `app/src/move_review.rs`.
* `crates/project` detects stack by file presence only; no egui/ratatui `Stack`; `Kind` never detected — new rules needed.
* Templates: binary files cannot pass `project::create` (text only); `.sounding-template.toml` schema, template naming, gate classification, version source undefined; two commits with GitHub generate.
* Host folders: derive the host from `normalize_origin(..).host`; change `plan.rs:1131/1294/1387` and `keep.rs:602` together; `safe_component` (`plan.rs:585`); amend ORGANIZE R-1, R-11, R-12; existing non-GitHub repositories at `<org>\<repo>`.
* Schemas for `provenance`/`templates`: types, keys, idempotent re-import, indexes, `provenance_of` matching, position in `MIGRATIONS`.
* Provenance mapping not column-level; CSV headers; malformed rows; `show` output.
* Rename steps have no command; raw renames leave index rows on old roots; reuse `intake::AREA`.
* `repo commit/push`: return types, errors, nothing to commit, hooks, identity, detached HEAD, no origin, non-fast-forward, `--all` meaning, `--repo` resolution, boundary text.
* Bare repositories: plan/apply action undefined; ORGANIZE §7 says out of scope.
* CLI shape: `sounding provenance import <folder>` vs positional `sounding provenance <path>` ambiguous under clap.
* Tests named only for Organizar.
* Style: undefined terms (BUG-19, "secret-named", "archive facts", "build slot", "GitHub's generate"); verification items lack pass conditions; YAML crate not cited.

## Nits
* `newproject::publish` uses its own `Command::new("git")` (`newproject.rs:335-348`).
* **Shipped code:** `repocmd::already_here` uses `starts_with(dest)`, so a copy in `_origen` counts as in place and no `move` is suggested.
* "Stage C"; `cargo fmt --check` and `--offline` missing; `project::bootstrap::files` is `project::files`; fragile line numbers; wording nits.
