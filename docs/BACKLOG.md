# Backlog
<!-- rev:002 (RFC 3339) 2026-10-27T00:52:58Z -->

Future work, in the order the operator set. Accepted limitations are in [`ISSUES.md`](ISSUES.md).

| Id | Since | Work | Source |
|---|---|---|---|
| B-1 | 2026-10-26 | Simulate a feature across repositories: which repositories it touches and how they depend on each other, the complexity impact in each (`cargo complexity`), and the effort in hours by Prumo's method | Operator, 2026-10-26: *"Terminar MCP y luego esto"*; *"prumo en su logica ya resolvio eso"* |
| B-2 | 2026-10-26 | Pair agents as the Lumi specification requires: a six-digit code over X25519 with a commitment round, confirmed with a Sounding credential (a PIN Sounding does not have yet), and a Noise session bound to the agent's key. It replaces the eight-digit code and bearer token, which the spec deprecates for new pairings | `spec/14` section 4.1 step 4, section 4.8 step 1; [conformance reading](lumi/conformance/2026-10-26-sounding-capture-voice-mcp.md) |
| B-3 | 2026-10-26 | Scope grants per tool and repository for paired agents | `spec/14` section 4.3; reading above |
| B-4 | 2026-10-26 | Lumi sessions and records: conversations that survive "Nueva conversación" and a restart, and audit rows for agent calls | `spec/08`; `ISSUES.md` I-8 |
| B-5 | 2026-10-26 | A Sounding mode in the Figma `App` collection, so the app stops using the provisional accent | `ISSUES.md` I-4 |
| B-6 | 2026-10-26 | Remove what reads the product's earlier name: the `%LOCALAPPDATA%\d-coder` folder move (`crates/index`), the `d-coder` and `d-coder agente` credential services (`crates/app/src/lumi.rs`, `bridge.rs`). Deprecated 2026-10-26, removal 2026-11-26 or later, in a cleanup commit of its own | Breaking-change policy (30 days) |
| B-7 | 2026-10-26 | Self-update: register the Tauri updater plugin (the signing key and public key already exist) and publish a `latest.json`, so an installed copy finds a new release | `docs/RELEASING.md` |
| B-8 | 2026-10-26 | Link Lumi with the Claude Code sessions on this machine (list, be listed, send, receive), as `spec/14` section 4.13 proposes; the "lumi" session asked for it | Cross-session request, 2026-10-26 |
