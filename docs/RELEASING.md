# Releasing Sounding
<!-- rev:003 (RFC 3339) 2026-11-25T12:53:39Z -->

Sounding's source is the private standalone repository `inovacc/sounding`. The release coordinator, reusable Windows
build, and signing secrets live in the private monorepo `inovacc/monorepo`. Its workflow checks out the Sounding tag
and the pinned `inovacc-shared/github` path dependency before building. The artifact repository is also
`inovacc/sounding`; as of 2026-11-25 GitHub reports it as private, so its release assets are private unless that
repository's visibility changes.

The Sounding source tag and the coordinator tag use the same name, `sounding/vX.Y.Z`. The release workflow checks out
that exact source tag; `workflow_dispatch` accepts an explicit source ref for a non-tag build.

## Cutting a release

1. Set the version with the repository's tool, never by hand (six sites carry it):
   `cargo run -p bump -- show sounding`, then `cargo run -p bump -- next sounding patch` (or `set sounding X.Y.Z`).
2. Write the public notes in `release-notes/vX.Y.Z.md`, in Spanish, for the person who installs it: what they can now do,
   never a file, crate, command or commit. Its first paragraph is the one-sentence summary.
3. Commit the source and create/push `sounding/vX.Y.Z` in `inovacc/sounding`.
4. Commit the matching coordinator version/workflow and create/push the same tag in `inovacc/monorepo` (the tag must
   equal the version, or the workflow refuses it).
5. `.github/workflows/sounding-release.yml` checks out both private source dependencies, builds the NSIS installer on a
   Windows runner, starts the built program for
   eight seconds, scans it for client terms (the shared `LEAK_TERMS` secret), creates `latest.json` from the signed
   installer and release notes, packages everything and publishes to `inovacc/sounding` as `vX.Y.Z`. Installed copies
   check `https://github.com/inovacc/sounding/releases/latest/download/latest.json`. A run started by hand
   (`workflow_dispatch`) builds and packages without publishing unless `publish` is ticked.

## Secrets (monorepo Actions secrets)

| Secret | Use |
|---|---|
| `RELEASES_REPO_TOKEN` | checks out the private Sounding source and shared GitHub crate, and publishes the release assets |
| `TAURI_SIGNING_PRIVATE_KEY_SOUNDING`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD_SOUNDING` | Sounding's own updater signing key; its public half is embedded in `crates/app/tauri.conf.json`. A copy of the key is kept under the operator's profile (`.sounding\release-signing`), because a secret cannot be read back |
| `LEAK_TERMS` | client terms the build must not contain (shared) |

## Update behavior and limits

The installer is not Authenticode code-signed. The updater verifies signed NSIS artifacts with the embedded Tauri
public key. The already-published `v0.1.0` predates the updater and its manifest, so an installation of that version
must be updated manually once to receive automatic updates. Rotating the updater key after an updater-enabled release
forces a manual reinstall.
