# Releasing Sounding
<!-- rev:012 (RFC 3339) 2026-12-01T01:12:34Z -->

Sounding owns its source and Windows release workflow in the public repository `inovacc/sounding`. GitHub release
assets and automatic updater downloads are public.

## Cutting a release

1. Check the current workspace/UI version with `./scripts/release-version.ps1 -Action show`.
2. Increment or set it with `./scripts/release-version.ps1 -Action next -Part patch` or
   `./scripts/release-version.ps1 -Action set -Version X.Y.Z`.
3. Write `release-notes/vX.Y.Z.md` in Spanish for the person installing Sounding. The first paragraph becomes the
   updater summary and release body; describe user-visible changes, not files or commits.
4. Commit the version files and release notes in `inovacc/sounding`, then push the commit and tag `vX.Y.Z`.
5. Dispatch `inovacc/monorepo` → `.github/workflows/sounding-release.yml` with `source_ref=vX.Y.Z` and
   `publish=true`. That workflow passes its GitHub Actions secrets to Sounding's reusable workflow without printing or
   copying their values. The build and public GitHub release run on GitHub's Windows runner.
6. The workflow checks out Sounding's private submodules and the pinned `inovacc-shared/github` path dependency,
   builds the UI and NSIS packages, observes the built executable's startup, scans it and `ui/dist` for client terms,
   then creates a portable ZIP, a signed NSIS setup executable, `latest.json`, and SHA-256 files. With the current
   Tauri v2 configuration (`createUpdaterArtifacts: true`), the `.exe.sig` is the signature of the updater artifact
   and the manifest URL points to that `.exe`.

The Sounding workflow is reusable (`workflow_call`) and does not build from tag pushes: `LEAK_TERMS` is held by the
`inovacc/monorepo` repository. The updater points at
`https://github.com/inovacc/sounding/releases/latest/download/latest.json`, without authentication headers. A new updater
key can be initialized before the first delivery; after a signed release is delivered, changing that key will require
users to install manually.
## GitHub Actions secrets

The release starts from `.github/workflows/sounding-release.yml` in `inovacc/monorepo`. Its reusable call passes the
monorepo repository's Actions secrets to Sounding without printing their values. `LEAK_TERMS` is required by the build's
client-term scan. Warden and GitHub list this secret in `inovacc/monorepo`; the value is not recorded in Warden, so the
current release must keep using the monorepo secret. It was found there, so it must not be deleted.

| Secret | Use |
|---|---|
| `RELEASES_REPO_TOKEN` | Checks out Sounding's private submodules and pinned path dependency, and publishes assets to `inovacc/sounding` |
| `TAURI_SIGNING_PRIVATE_KEY_SOUNDING` | Signs Tauri updater artifacts; the matching public key is embedded in `crates/app/tauri.conf.json` |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD_SOUNDING` | Password for the Tauri updater private key, when it has one. If the existing key is passwordless, leave this secret unset. |
| `LEAK_TERMS` | Newline-separated client terms that must not appear in the executable or UI bundle; required before packaging |

The Warden publication script can copy Warden-recorded values to Sounding's repository secrets when that standalone target
is used. The current public release route instead inherits the caller's monorepo secrets, including `LEAK_TERMS`.
## Update behavior and limits

The NSIS setup executable is not Authenticode-signed. Tauri signs the updater artifact and emits the matching `.exe.sig`
with the minisign private key held in Warden; Tauri clients validate it with the embedded public key. GitHub release
assets are public with `inovacc/sounding`.
