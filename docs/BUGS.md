# Bugs
<!-- rev:002 (RFC 3339) 2026-11-17T14:29:05Z -->

Defects to fix. Limitations accepted on purpose go in [`ISSUES.md`](ISSUES.md).

The `REL-` rows were found on 2026-11-17 while running and trying to publish the default branch `monorepo` at
`4eb1e5f`. `feat/lumi-agent-chat` keeps its own rows (`BUG-`) in its copy of this file; the two lists meet when that
branch merges.

| Id | Since | Defect | Evidence |
|---|---|---|---|
| REL-1 | 2026-11-17 | The default branch cannot open the index this machine already has: it supports schema 6 and the index is at 13, written by a build of `feat/lumi-agent-chat` (83 commits ahead of `monorepo`, none merged). The program prints one line to the console and exits with code 1; no window explains it. | `cargo tauri dev` in `crates/app` at `4eb1e5f`: `cannot open index C:\Users\<user>\AppData\Local\Sounding\index.sqlite: index schema version 13 is newer than this build supports (6)`, exit code 1. `crates/index/src/lib.rs:294`. `git rev-list --left-right --count monorepo...origin/feat/lumi-agent-chat` → `0 83` |
| REL-2 | 2026-11-17 | No release can be cut. The workflow `docs/RELEASING.md` names stayed in `inovacc/monorepo` and builds a folder that left it; this repository has no `.github` folder, no workflow and no Actions secret. | `inovacc/monorepo` `.github/workflows/sounding-release.yml:26` (`working-directory: apps/sounding/crates/app`); monorepo commit `43ba930b0` "the extracted apps leave the monorepo"; `gh workflow list --all` and `gh secret list -R inovacc/sounding` both return nothing |
| REL-3 | 2026-11-17 | `inovacc/sounding` is private and carries the source on its default branch, while `docs/RELEASING.md`, `AGENTS.md` and the updater endpoint treat it as the public, installers-only repository. Release assets inherit the repository's visibility, so an installer or `latest.json` uploaded there is not public. Not measured: an unauthenticated request to the endpoint. | `gh repo view --json visibility,defaultBranchRef` → `PRIVATE`, `monorepo`; `crates/app/tauri.conf.json:62`; `docs/RELEASING.md:8` |
| REL-4 | 2026-11-17 | The version cannot be set the documented way: `cargo run -p bump` is not a member of this workspace. The tree still carries `0.1.0`, the version released on 2026-10-27. | `Cargo.toml:4` (members) and `:7`; `ui/package.json:4`; the tool is `tooling/bump` in `inovacc/monorepo`; `gh release list` → `v0.1.0 2026-10-27` |
| REL-5 | 2026-11-17 | The copy of the updater signing key is not where `docs/RELEASING.md` says it is kept, so a new release cannot be signed with the key whose public half is embedded in the app unless the key is found elsewhere. | `docs/RELEASING.md:29` names `.sounding\release-signing` under the operator's profile; that folder does not exist on this machine (2026-11-17) |
| REL-6 | 2026-11-17 | A second running copy loses the Conocimiento views: the gateway port is fixed at 5180 and the second copy cannot listen on it. It says so only on the console. | `crates/app/src/original_views.rs:25`; console: `original views: cannot listen on 127.0.0.1:5180: … (os error 10048)`; self-check finding `iframe-unavailable` in Conocimiento |
