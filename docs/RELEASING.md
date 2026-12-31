# Releasing Sounding
<!-- rev:018 (RFC 3339) 2026-12-25T01:47:35Z -->

Sounding owns its source, versioning, and Windows release workflow in the public repository `inovacc/sounding`.
Release assets and automatic updater downloads are public.

## Cutting a release

1. Check the current workspace/UI version with `./scripts/release-version.ps1 -Action show`.
2. Increment or set it with `./scripts/release-version.ps1 -Action next -Part patch` or
   `./scripts/release-version.ps1 -Action set -Version X.Y.Z`.
3. Write `release-notes/vX.Y.Z.md` in Spanish for the person installing Sounding. The first paragraph becomes the
   updater summary and release body; describe user-visible changes, not files or commits.
4. Commit the version files and notes to `main`, then push tag `vX.Y.Z` to `inovacc/sounding`. The tag starts
   `.github/workflows/release.yml` on GitHub's Windows runner; the workflow builds and publishes the release.
5. The workflow checks out Sounding's private submodules and the pinned `inovacc-shared/github` path dependency,
   builds the UI and NSIS packages with the console program inside (`crates/app/installer/`), observes the built
   executable's startup, and scans both executables and `ui/dist`
   for client terms if `LEAK_TERMS` is configured in Sounding. It then creates a portable ZIP, a signed NSIS setup
   executable, `latest.json`, and SHA-256 files. With Tauri v2 (`createUpdaterArtifacts: true`), `.exe.sig` is the
   signature of the updater artifact and the manifest URL points to that `.exe`.

The `panel` package lives in `ui/vendor/panel` so a clean GitHub checkout can build Sounding without a sibling
repository. Its source snapshot and refresh notes are in `ui/vendor/panel/UPSTREAM.md`; reconcile later Lumi panel
changes deliberately.

Sounding's updater reads `https://github.com/inovacc/sounding/releases/latest/download/latest.json` without
authentication headers. The new updater key can be initialized before the first delivery; after a signed release is
delivered, changing that key will require users to install manually.

## GitHub Actions secrets

Warden lists `RELEASES_REPO_TOKEN` and `TAURI_SIGNING_PRIVATE_KEY_SOUNDING` in the Sounding repository. The release
workflow requires both; the signing password is optional when the existing key has no password. The token checks out
private dependencies and publishes assets to `inovacc/sounding`.

The organization search found `LEAK_TERMS` only as a repository secret in `inovacc/monorepo`. Its value is not recorded
in Warden, and Sounding does not read secrets from that archived repository. The name was found, so it was not deleted.
When `LEAK_TERMS` is absent from Sounding, the release workflow emits a warning and skips only that custom term scan.

Use `scripts/publish-release-secrets.ps1` to publish values held in Warden's `prod` profile to Sounding's repository
secrets. It does not print values. Keep the updater public key in `crates/app/tauri.conf.json` paired with the private
key in Warden. Treat that signing key as a stable release identity; rotate it only if exposure or compromise is
suspected.

## Update behavior and limits

The NSIS setup executable is not Authenticode-signed. Tauri signs the updater artifact and emits the matching `.exe.sig`
with the minisign private key held in Warden; Tauri clients validate it with the embedded public key. GitHub release
assets are public with `inovacc/sounding`.

Sounding's R2 updater uses separate Ed25519 public keys for the control-plane response and release artifact. The private
artifact-signing seed belongs to the updater publishing infrastructure and must never enter the app or repository.
`crates/app/src/self_update.rs` contains the client path. From 0.1.4 the release workflow passes the build its R2
configuration: the release-artifact public key (in the workflow) and the control plane's response public key, read from
the repository variable `SOUNDING_UPDATE_SIGNER_PUBKEY`. While that variable is unset the build makes no control-plane
request. With it set, a machine where the person has a platform key and organization id asks the control plane at every
update check, with that key as a bearer; a refusal or an empty answer falls through to the Tauri updater, and no other
credential is tried. Without them no client is built and the Tauri updater is the update path. No application secret is
compiled in: 0.1.4 to 0.1.7 carried the HMAC secret `SOUNDING_UPDATE_APP_SECRET` (Warden
`Sounding/Release/update-app-secret`) inside the public executable, which the applications contract forbids
(`docs/platform-knowledge/2026-12-04-audit.md`, F-5); the workflow stopped passing it after 0.1.7, and rotating or
retiring it is the operator's decision (D-1 there). Until a release is published to the control plane the Tauri updater
is the update path. The platform integration guidance is in
`inovacc/casement/shared/specs/updater/docs/playbooks/TAURI-V2.md`.