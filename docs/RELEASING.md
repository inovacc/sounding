# Releasing Sounding
<!-- rev:011 (RFC 3339) 2026-11-30T23:11:03Z -->

Sounding owns its source and Windows release workflow in the public repository `inovacc/sounding`. GitHub release
assets and automatic updater downloads are public.

## Cutting a release

1. Check the current workspace/UI version with `./scripts/release-version.ps1 -Action show`.
2. Increment or set it with `./scripts/release-version.ps1 -Action next -Part patch` or
   `./scripts/release-version.ps1 -Action set -Version X.Y.Z`.
3. Write `release-notes/vX.Y.Z.md` in Spanish for the person installing Sounding. The first paragraph becomes the
   updater summary and release body; describe user-visible changes, not files or commits.
4. Publish the required GitHub Actions secrets from Warden with `scripts/publish-release-secrets.ps1` (see below).
   Review and commit the version files and release notes, then push the tag `vX.Y.Z` to `inovacc/sounding`.
5. `.github/workflows/release.yml` checks out Sounding's private submodules and the pinned
   `inovacc-shared/github` path dependency, builds the UI and NSIS packages on Windows, observes the built
   executable's startup, scans it and `ui/dist` for client terms, then creates a portable ZIP, a signed NSIS setup
   executable, `latest.json`, and SHA-256 files. With the current Tauri v2 configuration (`createUpdaterArtifacts: true`),
   the `.exe.sig` is the signature of the updater artifact and the manifest URL points to that `.exe`. A
   `vX.Y.Z` tag publishes these assets as a public GitHub release. A manual dispatch uploads a build
   artifact without publishing by default; select `publish` only when the selected ref is ready for a release.

The app points its updater at `https://github.com/inovacc/sounding/releases/latest/download/latest.json`, without
authentication headers. The public repository makes that manifest and its installer URL anonymously reachable when a
release publishes them. The `v0.1.0` release has a signed installer asset, but the operator reports that Sounding was
never delivered. A new updater key can therefore be initialized before the first delivery; after a signed release is
delivered, changing that key will require users to install manually.

## GitHub Actions secrets

Keep the source values in Warden's `prod` profile. The script validates the source entries without displaying their
values, then calls `warden github secret set` for each Actions secret. It uses Warden for both publication and the
read-back of secret names; it does not invoke `gh` or print secret values.

```powershell
.\scripts\publish-release-secrets.ps1 `
  -ReleaseTokenEntry '<Warden entry path>' `
  -UpdaterKeyEntry '<Warden entry path>' `
  -LeakTermsEntry '<Warden entry path>'
```

Pass `-UpdaterKeyPasswordEntry '<Warden entry path>'` only when the Tauri signing key has a password. Use `-WhatIf`
to inspect the proposed target and source paths without changing GitHub. The release token must have read access to
Sounding's private submodules and path dependency; keep it narrowly scoped. `LEAK_TERMS` is a newline-separated list.
The updater key's matching public key must be embedded in `crates/app/tauri.conf.json`.

For the first delivery, run `scripts/initialize-updater-signing.ps1`. It generates a passwordless Tauri key, stores
the private key in Warden's `prod` profile at `Sounding/Release/tauri-updater`, updates the public key in
`crates/app/tauri.conf.json`, and publishes `TAURI_SIGNING_PRIVATE_KEY_SOUNDING` through Warden. It removes the temporary
private-key file when it exits. Once a signed release has been delivered, preserve this key for future updates.
Treat the key as a stable release identity: do not rotate it for ordinary maintenance. Rotate only if exposure or
compromise is suspected. Rotation changes the public key embedded in new builds; every previously delivered build still
trusts the old key and needs a manual install of a build with the new key before automatic updates can resume.

Sounding's R2 updater uses separate Ed25519 public keys for the control-plane response and release artifact. The private
artifact-signing seed belongs to the updater publishing infrastructure and must never enter the app or repository.
`crates/app/src/self_update.rs` contains the client path, but the current Sounding release workflow does not yet configure
its R2 build variables or publish to the updater control plane. This route is not active until that pipeline is added and
exercised end to end; the configured Tauri updater remains the current update path. The platform integration guidance is
in `inovacc/casement/shared/specs/updater/docs/playbooks/TAURI-V2.md`.

| Secret | Use |
|---|---|
| `RELEASES_REPO_TOKEN` | Read access to Sounding and its private submodule/path-dependency repositories during checkout |
| `TAURI_SIGNING_PRIVATE_KEY_SOUNDING` | Signs Tauri updater artifacts; the matching public key is embedded in `crates/app/tauri.conf.json` |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD_SOUNDING` | Password for the Tauri updater private key, when it has one. If the existing key is passwordless, leave this secret unset; the workflow passes an explicit empty password to Tauri. |
| `LEAK_TERMS` | Newline-separated client terms that must not appear in the executable or UI bundle |

The workflow's repository-scoped `GITHUB_TOKEN` publishes releases to `inovacc/sounding`; it is not stored as a secret.

## Update behavior and limits

The NSIS setup executable is not Authenticode-signed. Tauri signs the updater artifact and emits the matching `.exe.sig`
with the minisign private key held in Warden; Tauri clients validate it with the embedded public key. GitHub release
assets are public with `inovacc/sounding`.
