# Sounding app install, data upgrade and updater test
<!-- rev:004 (RFC 3339) 2026-11-30T23:11:03Z -->

## Intent

Give the operator one CLI command to install or upgrade Sounding from a local Windows package, preserve and migrate the existing per-user data, and exercise the signed auto-updater across test environments.

The actual data root is `%LOCALAPPDATA%\Sounding` (normally `%AppData%\..\Local\Sounding`), with the main index at `index.sqlite`. The operator's machine currently has this directory and an approximately 1.5 GB index; install work must treat it as valuable state and must not reset it.

## Current behavior and evidence

- The CLI executes `open_index()` before dispatching any command (`crates/cli/src/lib.rs`). That opens SQLite and applies pending schema migrations, so a new `sounding app install` command must be handled before ordinary index opening.
- `Index::open()` applies ordered SQLite migrations based on `PRAGMA user_version`; it refuses a database whose schema is newer than the current binary (`crates/index/src/lib.rs`). These migrations are transactional, one version at a time.
- `index::default_path()` moves `%LOCALAPPDATA%\d-coder` to `%LOCALAPPDATA%\Sounding` only when the new directory does not exist. When both exist, it keeps and uses `Sounding`; it does not merge them (`crates/index/src/lib.rs`).
- The app writes its executable path to `window.path` beside the index on GUI startup (`crates/app/src/main.rs`); the console launcher uses this path to open the GUI (`crates/cli/src/bin/sounding-cli.rs`).
- The app's update UI calls Tauri's updater plugin. Development builds skip auto-install and expose a manual check in Settings (`ui/src/UpdateCenter.tsx`). The current scheduler's first automatic check is delayed by one hour, while README.md currently says checks begin at startup; reconcile this description before the test.
- The configured Tauri update manifest is `https://github.com/inovacc/sounding/releases/latest/download/latest.json` with no auth headers (`crates/app/tauri.conf.json`). Sounding's source repository and GitHub release assets are public, so the manifest and download URL are anonymously reachable.
- With Sounding's `createUpdaterArtifacts: true` Tauri v2 configuration, Windows produces a normal NSIS setup executable and a matching `.exe.sig`; the release manifest's URL and signature use that executable. Tauri's `.nsis.zip` archive is produced in `v1Compatible` mode, which Sounding does not use. The recently built `--no-bundle` `sounding.exe` is a standalone GUI binary, not an install/update package. See the [Tauri updater documentation](https://v2.tauri.app/plugin/updater/).

## Updater trust and signing-key lifecycle

Sounding has two update paths and keeps their signing roles separate:

1. **Tauri updater (minisign).** The private Tauri key signs updater artifacts. Its source of truth is Warden's `prod` entry `Sounding/Release/tauri-updater`; Warden publishes it to GitHub Actions as `TAURI_SIGNING_PRIVATE_KEY_SOUNDING`. The matching public key is committed in `crates/app/tauri.conf.json` and is used by Tauri clients to verify the downloaded updater artifact. The key-initialization and publication entry points are `scripts/initialize-updater-signing.ps1` and `scripts/publish-release-secrets.ps1`.
2. **Control-plane / R2 path (Ed25519).** `crates/app/src/self_update.rs` pins separate public keys for the signed control-plane response and the release artifact. The corresponding private signing material belongs only to the updater publishing infrastructure; it must not be placed in the app, source repository, or a public key field. A control-plane decision authorizes an offer; the artifact signature and digest independently verify the bytes before the NSIS installer starts.

The Tauri private key is stable release identity. Do not rotate it as routine maintenance. Rotate only after exposure or compromise is suspected, and treat the rotation as a hard break: installed copies pin the old public key and need a manually installed build carrying the new public key before signed automatic updates resume. The operator reports no Sounding delivery before the key initialized on 2026-11-30, so that initial key replacement did not strand delivered installs. Never print or commit a private key or secret; logs and documentation may show public keys and secret names only.

**Current integration boundary:** the Tauri route is configured in `tauri.conf.json` and the release workflow signs its updater artifact. The R2 client code exists, but `.github/workflows/release.yml` does not yet inject the R2 build configuration or publish the release artifact/metadata through the updater control plane. Until that pipeline and its Warden-sourced credentials are configured, the R2 path returns without installing and the app continues to the Tauri updater path. Do not describe R2 as active for a released Sounding build until a real release proves the complete offer, signature verification, install and restart path.

## Proposed command

Use the existing console program as the entry point:

```text
sounding app install --from <path-to-signed-nsis-setup.exe>
```

The command accepts a local NSIS setup package and hands it to the normal per-user installer. The installer copies the app into its registered destination, preserving Tauri's updater install identity. It does not treat a loose `sounding.exe` as an updatable install. A loose executable can still be run portably as it is today; an explicit copy-only mode can be considered later if the operator needs it independently of auto-updates.

## Data preservation and migration

1. Before installation or a first-launch schema migration, create a timestamped, consistent backup of the existing SQLite index. Use SQLite's online backup mechanism so an open database and its WAL are captured consistently. Put backups under `%LOCALAPPDATA%\Sounding\backups\` and report the exact path. If the backup cannot be completed, stop before replacing the app or migrating the database.
2. Leave all other data in `%LOCALAPPDATA%\Sounding` in place: settings, consent, agent pairing, gate state, cached views, identity files and unknown future files. Do not replace the folder with a package's contents.
3. Let the installed binary's existing `Index::open()` migration chain update the schema at startup. Report the previous and resulting SQLite `user_version`; never infer that migration succeeded merely from copying the executable.
4. Preserve the existing `d-coder` migration behavior. If both `%LOCALAPPDATA%\d-coder` and `%LOCALAPPDATA%\Sounding` contain data, stop and report both paths; do not merge, rename over, or delete either folder automatically.
5. If the database schema is newer than the installed binary, do not downgrade or rewrite it. Keep the backup and report that an older app cannot open this data.

## Auto-update test

- Install a signed NSIS baseline, launch it, then publish or stage a higher-version signed NSIS updater artifact and manifest. Use Settings → check for updates to trigger the check immediately; the current automatic schedule waits one hour after app start.
- Verify the real path on a disposable or backed-up copy of the data directory: manifest read, signature validation, package download, installer replacement, restart, and preservation/migration of the index and sidecar data. Record raw observations and leave the product verdict to the operator.
- A public GitHub release can serve the configured Tauri manifest without an app-side repository token. A full test still needs a higher-version signed package published to a reachable feed. Do not place a repository token in the app or change the production signing key for the test.
- `sounding app install` handles initial installation/upgrades from a local setup package. It is not a substitute for making the updater manifest reachable.

## Scope

- Add the CLI `app install` command for signed NSIS packages, with explicit source path, progress/result output and safe failure behavior.
- Add an install preflight and data-backup/migration report that preserves the existing `%LOCALAPPDATA%\Sounding` tree.
- Correct current user documentation to describe the actual update schedule and distinguish a loose executable from an installed NSIS build.
- Build a controlled update test path only after the operator selects or provides a reachable test feed and the existing signing material can be used without exposing it.

## Not in scope

- Copying or printing the Lumi platform key or Tauri private signing key.
- Routine rotation of either updater signing identity.
- Silently merging two populated data directories.
- Resetting, deleting, or pruning indexed repositories or user data.
- Publishing a production release as part of the installer feature.

## Implementation state

The operator approved implementation on 2026-11-30. The local-install command, backup/migration path, Tauri updater signing setup, and R2 client code are present in the working tree. The Tauri signing key was initialized in Warden and published by Warden to GitHub Actions on 2026-11-30. No end-to-end signed update from a published higher-version Sounding release has been observed. The R2 publication job/configuration remains an explicit gap above; keep runtime outcomes unproven until exercised on a disposable data copy.
