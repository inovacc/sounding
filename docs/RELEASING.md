# Releasing Sounding
<!-- rev:004 (RFC 3339) 2026-11-25T14:59:59Z -->

Sounding owns its source and Windows release workflow in the private repository `inovacc/sounding`. GitHub release
assets and automatic updater downloads are private to people who can access that repository.

## Cutting a release

1. Check the current workspace/UI version with `./scripts/release-version.ps1 -Action show`.
2. Increment or set it with `./scripts/release-version.ps1 -Action next -Part patch` or
   `./scripts/release-version.ps1 -Action set -Version X.Y.Z`.
3. Write `release-notes/vX.Y.Z.md` in Spanish for the person installing Sounding. The first paragraph becomes the
   updater summary and release body; describe user-visible changes, not files or commits.
4. Review and commit the version files and release notes, then push the tag `vX.Y.Z` to `inovacc/sounding`.
5. `.github/workflows/release.yml` checks out Sounding's private submodules and the pinned
   `inovacc-shared/github` path dependency, builds the UI and signed NSIS installer on Windows, observes the built
   executable's startup, scans it and `ui/dist` for client terms, then creates a portable ZIP, `latest.json`, and
   SHA-256 files. A `vX.Y.Z` tag publishes these assets as a private GitHub release. A manual dispatch uploads a build
   artifact without publishing by default; select `publish` only when the selected ref is ready for a release.

The app points its updater at `https://github.com/inovacc/sounding/releases/latest/download/latest.json`, without
authentication headers. Since `inovacc/sounding` is private, an installed app cannot fetch that manifest and installer
anonymously. This release workflow publishes private assets for authenticated manual downloads; it does not enable
automatic in-app updates. Making those updates available requires a public endpoint or an authenticated distribution
service. Also, the first updater-enabled build cannot update installations of `v0.1.0` automatically; those
installations need one manual update. Rotating the Tauri updater key after an updater-enabled release also requires a
manual reinstall.

## GitHub Actions secrets

Configure these secrets in `inovacc/sounding` before dispatching a release build. GitHub will not reveal values stored
in `inovacc/monorepo`; provide the existing values through the repository's secret settings. Do not rotate the updater
key as part of repository separation.

| Secret | Use |
|---|---|
| `RELEASES_REPO_TOKEN` | Read access to Sounding and its private submodule/path-dependency repositories during checkout |
| `TAURI_SIGNING_PRIVATE_KEY_SOUNDING` | Signs Tauri updater artifacts; the matching public key is embedded in `crates/app/tauri.conf.json` |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD_SOUNDING` | Password for the Tauri updater private key, when it has one. If the existing key is passwordless, leave this secret unset; the workflow passes an explicit empty password to Tauri. |
| `LEAK_TERMS` | Newline-separated client terms that must not appear in the executable or UI bundle |

The workflow's repository-scoped `GITHUB_TOKEN` publishes releases to `inovacc/sounding`; it is not stored as a secret.

## Update behavior and limits

The installer is not Authenticode-signed. The updater validates the signed NSIS artifact with the embedded Tauri public
key. GitHub release assets stay private while `inovacc/sounding` remains private.
