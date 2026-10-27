# Releasing Sounding
<!-- rev:001 (RFC 3339) 2026-10-27T00:52:58Z -->

Sounding lives in the private monorepo (`apps/sounding`) and ships the way Prumo and Lensr do: **private source,
public installers**. Release assets inherit their repository's visibility, so there are two repositories:

- the private monorepo: source, tests, CI and this document;
- **`inovacc/sounding`**, public: no source, only what a release uploads (the installer, the portable ZIP, their
  `.sha256` files and the installer's `.sig`) and a README.

## Cutting a release

1. Set the version with the repository's tool, never by hand (six sites carry it):
   `cargo run -p bump -- show sounding`, then `cargo run -p bump -- next sounding patch` (or `set sounding X.Y.Z`).
2. Write the public notes in `release-notes/vX.Y.Z.md`, in Spanish, for the person who installs it: what they can now do,
   never a file, crate, command or commit. Its first paragraph is the one-sentence summary.
3. Commit, tag `sounding/vX.Y.Z` (the tag must equal the version, or the workflow refuses it) and push the tag.
4. `.github/workflows/sounding-release.yml` builds the NSIS installer on a Windows runner, starts the built program for
   eight seconds, scans it for client terms (the shared `LEAK_TERMS` secret), packages it and publishes the release to
   `inovacc/sounding` as `vX.Y.Z`. A run started by hand (`workflow_dispatch`) builds and packages without publishing
   unless `publish` is ticked.

## Secrets (monorepo Actions secrets)

| Secret | Use |
|---|---|
| `RELEASES_REPO_TOKEN` | publishes to the public repository (shared with the other products) |
| `TAURI_SIGNING_PRIVATE_KEY_SOUNDING`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD_SOUNDING` | Sounding's own updater signing key; the public half is in the workflow's build command. A copy of the key is kept under the operator's profile (`.sounding\release-signing`), because a secret cannot be read back |
| `LEAK_TERMS` | client terms the build must not contain (shared) |

## What this release does not do

The installer is not code-signed, and the app has no updater yet: the key exists so the shared release workflow, which
requires a signed installer, can run. Both are recorded in [`ISSUES.md`](ISSUES.md) (I-11) and [`BACKLOG.md`](BACKLOG.md)
(B-7). Rotating the key before an updater ships breaks nothing; after, it forces a reinstall.
