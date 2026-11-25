# Sounding release independence design

## Intent

Make `inovacc/sounding` the owner of Sounding versioning and Windows releases so publishing no longer depends on the archived `inovacc/monorepo` repository. Sounding already has its own source repository; this change moves the remaining release path there.

## Goals

- Build and publish a tagged Sounding release from a workflow stored in `inovacc/sounding`.
- Keep the existing Windows installer, updater signature, release notes, checksums, and client-term scan behavior.
- Keep version changes and their command or script in the Sounding repository.
- Keep the existing shared crates and submodules as explicit external dependencies; pin/check them out where the release build needs them.
- Update `AGENTS.md` and `docs/RELEASING.md` so the instructions describe the standalone flow.

## Non-goals

- Vendor or rewrite `shared/codegraph`, `shared/complexity`, `shared/gate`, or the shared GitHub crate.
- Change Sounding’s repository visibility, updater endpoint, signing key, or product behavior.
- Rename the default branch as part of this release-pipeline change.

The repository is currently private, so its GitHub release assets are private. The app's configured `latest.json` endpoint has no authentication headers, so the existing updater cannot fetch these private assets anonymously. This change supports authenticated manual downloads; automatic updates need a reachable public endpoint or an authenticated distribution service and are outside this design.

## Approaches

1. **Move release and versioning into Sounding (chosen).** Put the Windows release workflow and version bump path in `inovacc/sounding`; configure the existing signing and leak-scan secrets there. This removes the archived coordinator from release operations while preserving shared-library boundaries.
2. **Make Sounding fully self-contained.** Copy or refactor shared crates into Sounding before moving releases. This would remove more repository dependencies, but expands scope and risks divergence from the shared libraries.

## Design

- A tag in the Sounding repository triggers its own Windows release workflow; a manual dispatch can build without publishing unless `publish` is explicitly selected.
- The workflow builds from the checked-out Sounding workspace and resolves the shared path dependency and submodules from pinned repositories/commits.
- The release job fails before publishing if the existing Tauri signing key or required `LEAK_TERMS` are missing. The password secret is optional for a passwordless key; the workflow supplies an explicit empty password in that case. Secret values are never copied into source or printed. The key must be provisioned in `inovacc/sounding` through the repository’s secret store; if its value cannot be recovered from the archived coordinator, the operator must supply the existing key through the approved secret channel.
- A version command/script updates the workspace Cargo version, lockfile, and UI package version/lockfile from the Sounding repository. Release notes remain human-authored as `release-notes/vX.Y.Z.md`, and the workflow requires the matching file.
- Historical documents may mention the old monorepo location when describing past events; current release instructions and active automation must not depend on it.

## Constraints and open implementation details

- `inovacc/monorepo` is archived and read-only. Its workflow cannot be edited or pushed.
- `inovacc/sounding` currently has no Actions secrets listed, and the documented local signing-key directory was absent during inspection. This design moves the release mechanism; it cannot recreate an unavailable signing key.
- Before enabling a published release, confirm that the existing updater signing key and `LEAK_TERMS` are available as secrets in `inovacc/sounding`; configure the password secret only if the key is password-protected. Until then, workflow runs may build only if signing requirements can be met; no release can be declared ready from configuration alone.

## Acceptance

- The Sounding repository contains the release workflow and versioning command.
- No active release step needs `inovacc/monorepo` or its bump tool.
- The workflow produces the configured signed Windows release artifacts and publishes them to the Sounding repository when explicitly triggered for a release.
- Release assets remain private; this design does not promise anonymous in-app updates. The release remains unproven until a real build is run and the resulting app is launched; the human decides whether it is ready.
- The release remains unproven until a real build is run and the resulting app is launched; the human decides whether it is ready.
