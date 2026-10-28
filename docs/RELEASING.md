# Releasing Sounding
<!-- rev:002 (RFC 3339) 2026-10-27T15:13:07Z -->

Sounding lives in the private monorepo (`apps/sounding`) and ships the way Prumo and Lensr do: **private source,
public installers**. Release assets inherit their repository's visibility, so there are two repositories:

- the private monorepo: source, tests, CI and this document;
- **`inovacc/sounding`**, public: no source, only what a release uploads (the installer, the portable ZIP, their
  `.sha256` files, the installer's `.sig`, `latest.json`) and a README.

## Cutting a release

1. Set the version with the repository's tool, never by hand (six sites carry it):
   `cargo run -p bump -- show sounding`, then `cargo run -p bump -- next sounding patch` (or `set sounding X.Y.Z`).
2. Write the public notes in `release-notes/vX.Y.Z.md`, in Spanish, for the person who installs it: what they can now do,
   never a file, crate, command or commit. Its first paragraph is the one-sentence summary.
3. Commit, tag `sounding/vX.Y.Z` (the tag must equal the version, or the workflow refuses it) and push the tag.
4. `.github/workflows/sounding-release.yml` builds the NSIS installer on a Windows runner, starts the built program for
   eight seconds, scans it for client terms (the shared `LEAK_TERMS` secret), creates `latest.json` from the signed
   installer and release notes, packages everything and publishes to `inovacc/sounding` as `vX.Y.Z`. Installed copies
   check `https://github.com/inovacc/sounding/releases/latest/download/latest.json`. A run started by hand
   (`workflow_dispatch`) builds and packages without publishing unless `publish` is ticked.

## Secrets (monorepo Actions secrets)

| Secret | Use |
|---|---|
| `RELEASES_REPO_TOKEN` | publishes to the public repository (shared with the other products) |
| `TAURI_SIGNING_PRIVATE_KEY_SOUNDING`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD_SOUNDING` | Sounding's own updater signing key; its public half is embedded in `crates/app/tauri.conf.json`. A copy of the key is kept under the operator's profile (`.sounding\release-signing`), because a secret cannot be read back |
| `LEAK_TERMS` | client terms the build must not contain (shared) |

## Update behavior and limits

The installer is not Authenticode code-signed. The updater verifies signed NSIS artifacts with the embedded Tauri
public key. The already-published `v0.1.0` predates the updater and its manifest, so an installation of that version
must be updated manually once to receive automatic updates. Rotating the updater key after an updater-enabled release
forces a manual reinstall.
