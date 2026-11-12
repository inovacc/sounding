# Sounding: agent instructions
<!-- rev:009 (RFC 3339) 2026-11-12T06:38:46Z -->

Sounding (named d-coder until 2026-10-26) is a Windows desktop app (Tauri 2, Rust, React, SQLite) that reads git repositories without modifying them,
with Lumi, the in-app assistant. What it does for a person is in [`README.md`](README.md).

## Layout

A cargo workspace, edition 2024, `unsafe_code = "deny"` ([`Cargo.toml`](Cargo.toml)); the one `allow` is the console attach in `crates/app/src/console.rs`:

- `crates/domain`: pure types (commits, diffs, insights);
- `crates/git`: the read-only git reader (libgit2);
- `crates/index`: the SQLite index;
- `crates/organize`: Organizar's decisions, from the index's data only (which repositories are one project, which copy is
  canonical, what each other copy still holds); it reads and writes no repository;
- `crates/cli`: the command line (`scan`, `repos`, `duplicates`, `states`, `log`, `files`, `refs`, `status`, `diff`), a library run by `sounding.exe`;
- `crates/app`: the Tauri host and the one binary `sounding` (window, command line, MCP bridge `sounding mcp`), including Lumi;
- `ui/`: the React front end.

## Commands

| Purpose | Command |
|---|---|
| Format, lint, test | `cargo fmt --all --check` · `cargo clippy --workspace --all-targets --offline -- -D warnings` · `cargo test --workspace --offline` |
| Type-check the UI | `npx --prefix ui tsc -b ui` |
| Run in development | `cargo tauri dev` in `crates/app` |
| Build the installer | `cargo tauri build --bundles nsis` (output `target\release\bundle\nsis\`) |

## Boundaries

- **Repositories are read, never written.** No code path may write to, fetch into or check out a repository the app
  analyses; tests run on throwaway copies.
  **Organizar** (specified 2026-11-01; its slice 1, `sounding duplicates`, only reads: [`docs/ORGANIZE.md`](docs/ORGANIZE.md),
  ADR-0002) will be the one exception, writing only into the destination tree the person chooses; the rule above
  changes text only when the slice that writes (3) lands.
- **Lumi's rules come from the Lumi specification** at `B:\platform\inovacc-shared\specs\lumi` (folder `lumi/` of
  `github.com/inovacc-shared/specs`, branch `main`; moved there from `B:\rust\lumi` on 2026-10-28, ADR 0017, with
  its history, so the commit ids in earlier readings still resolve), never from this code. A difference is a
  distance recorded here, in [`docs/lumi/conformance/`](docs/lumi/conformance/), and never written into that tree.
- **Secrets stay in the Windows Credential Manager** (the platform key: service `sounding`, user `ai.inovacc.dev`;
  agent tokens: service `sounding agente`; the earlier `d-coder` and `d-coder agente` are read until 2026-11-26). Never print, log or commit one.
- Lumi conversations and repository summaries go to `api.inovacc.dev` as documented in `README.md`. The signed updater checks and downloads release artifacts from `github.com/inovacc/sounding`; it does not send repository data.
- Every crate keeps `publish = false`. Windows comes first; other platforms are deferred.
- The visual design comes from the company Figma file `IG1gDRsAOOHHhyanW2ObUj`; the app is Sounding, never shown as
  Inova Cloud.

## Where it lives and how it ships

Sounding is a product of the private monorepo (`apps/sounding`), its own cargo workspace. Only installers go public, to
`inovacc/sounding`, through `.github/workflows/sounding-release.yml` on a `sounding/vX.Y.Z` tag: [`docs/RELEASING.md`](docs/RELEASING.md).

## Records

Defects to fix: [`docs/BUGS.md`](docs/BUGS.md). Future work: [`docs/BACKLOG.md`](docs/BACKLOG.md). Limitations
accepted on purpose: [`docs/ISSUES.md`](docs/ISSUES.md). Living Markdown carries a `rev` tag under its H1, bumped on
every edit.
