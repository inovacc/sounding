# Sounding Release Independence Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Move Sounding release automation and versioning into `inovacc/sounding`, removing release-time dependence on archived `inovacc/monorepo`.

**Architecture:** Add a local PowerShell version command and a Windows GitHub Actions release workflow to the Sounding repository. Keep the existing shared repositories as external, pinned dependencies, keep releases private, and require the existing signing and leak-scan secrets in Sounding's repository settings.

**Tech Stack:** PowerShell, GitHub Actions, Cargo, npm, Tauri v2, GitHub Releases.

**Spec:** `docs/superpowers/specs/2026-11-25-sounding-release-independence-design.md`

## Global Constraints

- Keep `inovacc/sounding` private; release assets and updater downloads remain private.
- Do not claim anonymous in-app updates: the current updater endpoint has no authentication and cannot fetch this private repo's assets.
- Do not change the embedded Tauri updater public key or rotate the corresponding private key.
- Keep `shared/codegraph`, `shared/complexity`, `shared/gate`, and `inovacc-shared/github` as external dependencies.
- Never place secret values in files, logs, command output, or release artifacts.
- Fail closed if the Tauri private key or required `LEAK_TERMS` are absent; if the key is passwordless, pass an explicit empty password to Tauri.
- Do not make a release tag until the operator has populated required repo secrets and the built app has been launched.

## Review Focus

- Missing signing key: workflow stops before packaging. For a passwordless key, explicitly pass an empty password; for a protected key, use the matching secret.
- Missing client-term list: workflow refuses the build; require `LEAK_TERMS` before scanning.
- Private submodule checkout denied or UI bundle missing: fail before packaging; use the scoped checkout secret and scan `ui/dist`.
- Tag version differs from Cargo workspace version: fail before building; compare normalized `vX.Y.Z` to `[workspace.package].version`.
- Private GitHub updater URL has no authentication: document authenticated manual downloads and do not claim automatic update availability.

## File Structure

- Create `scripts/release-version.ps1`: show, set, and increment the workspace/UI version without committing or tagging.
- Create `.github/workflows/release.yml`: build, launch-smoke, scan, package, checksum, and optionally publish Sounding releases.
- Modify `AGENTS.md`: replace monorepo-owned release instructions with the standalone workflow and secret names.
- Modify `docs/RELEASING.md`: document version, notes, tag, workflow, private artifact access, and secret setup.
- Modify `README.md` only if it contains outdated release-install wording.

---

### Task 1: Add repository-local version command

**Files:**
- Create: `scripts/release-version.ps1`

**Interfaces:**
- `-Action show` prints the current Cargo workspace version.
- `-Action set -Version X.Y.Z` updates `[workspace.package].version`, `Cargo.lock`, `ui/package.json`, and `ui/package-lock.json`.
- `-Action next -Part patch|minor|major` increments the current version and updates the same files.
- The command does not create a commit, tag, release note, or GitHub release.

- [x] Add parameter validation and a clean failure for malformed semantic versions or a missing required parameter.
- [x] Update `Cargo.toml`'s workspace version, use `cargo metadata --offline --format-version 1` to refresh workspace package entries in `Cargo.lock`, and use `npm --prefix ui version <version> --no-git-tag-version` to update both UI version files.
- [x] Print the old and new version and the exact files changed; leave Git staging untouched.
- [x] Run `scripts/release-version.ps1 -Action show` and compare its output with the workspace and UI manifests. Also ran the idempotent `set` action for `0.1.1`.

### Task 2: Move the Windows release flow into Sounding

**Files:**
- Create: `.github/workflows/release.yml`

**Interfaces:**
- Push tags `v*` to build and publish to this repository.
- `workflow_dispatch` accepts `publish` (boolean, default `false`); it builds the workflow's selected branch without publishing by default.
- Required secrets: `RELEASES_REPO_TOKEN` for private submodules, `TAURI_SIGNING_PRIVATE_KEY_SOUNDING`, and `LEAK_TERMS`. `TAURI_SIGNING_PRIVATE_KEY_PASSWORD_SOUNDING` is required only when the existing key has a password.
- The workflow checks Sounding out at `inovacc/sounding` and the pinned `inovacc-shared/github` commit at `inovacc-shared/github`, preserving the existing relative Cargo path dependency.

- [x] Add a preflight that verifies the tag/version match and required secret presence without printing any secret values.
- [x] Run `npm ci --prefix ../../ui` from `inovacc/sounding/crates/app`, install `tauri-cli` 2.11.4, then build the UI and NSIS installer with updater artifacts enabled and the existing signing key names.
- [x] Launch the packaged Sounding executable for the existing eight-second smoke window; capture exit/launch failure as a failed workflow step.
- [x] Scan the executable and all files under `ui/dist` against `LEAK_TERMS`, reporting hit file names and term numbers only.
- [x] Require `release-notes/vX.Y.Z.md` for the selected version; package the installer, `.sig`, portable ZIP, `latest.json`, and SHA-256 files; publish only for a tag or explicit `publish: true` dispatch.
- [x] Use the repository's built-in `GITHUB_TOKEN` with `contents: write` for a release in `inovacc/sounding`; do not depend on the archived monorepo workflow.

### Task 3: Update current release instructions

**Files:**
- Modify: `AGENTS.md`
- Modify: `docs/RELEASING.md`
- Modify: `README.md` only if needed

- [x] Document the version command, release-note naming, `vX.Y.Z` tag, and workflow dispatch behavior.
- [x] Document the private release audience and the exact repository secret names and their purpose.
- [x] Remove active instructions that require `inovacc/monorepo`, its `bump` tool, or matching coordinator tags; keep historical migration records intact.
- [x] Confirm current release instructions no longer route a new release through the archived repository.

### Task 4: Exercise the independent release path

**Files:**
- No new source files.

- [x] Run the version command's `show` action and record its output (`0.1.1`).
- [x] Review the workflow definition and resolve the source checkout paths for the `shared/*` submodules and `inovacc-shared/github` dependency.
- [x] Check repository secret names without reading values; `inovacc/sounding` currently has zero Actions secrets.
- [ ] If secrets are present, dispatch a non-publishing build, inspect its raw job output, and launch the produced app before a publish tag is considered.
  - 2026-12-25: overtaken, not run. The three secrets are there (`gh secret list`) and `release.yml` published 0.1.6, 0.1.7 and 0.1.8 (runs 47212170163, 47273091590, 47437777234).
- [x] Do not create or push a release tag while any required secret is missing or the built app has not been launched; no tag was created because the repository has zero Actions secrets.

\n