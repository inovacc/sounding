# As-built reading: Sounding's Lumi capture, voice and MCP bridge

<!-- As-built reading. Date 2026-10-26. Specification read at B:\rust\lumi 13044ff. Host: Sounding, working copy
(no commits yet). Point-in-time record: not edited after its date; a later reading supersedes it. -->

Read against the Lumi specification at commit `13044ff`. Vocabulary from that tree's `docs/GOVERNANCE.md` section 2. A case
walked on the operator's machine is a fact, not a level met; only the operator declares a level.

## Capture (R-11.7)

| Rule | Reading | Evidence |
|---|---|---|
| One image per message, PNG or JPEG, sent inline and never stored | READ at `crates/app/src/capture.rs`, `crates/app/src/lumi.rs` (`check_image`, `ask`) | Screen capture 1920×1080 JPEG ≈275 KiB described correctly by Lumi; pasted PNG accepted |
| Capture leaves the host window out | READ: the window is hidden for 350 ms during the capture and restored (maximized state kept) | `capture::screen` |

## Voice (R-11.6, R-03.14/15/21/22, R-10.46)

| Rule | Reading | Evidence |
|---|---|---|
| Minimum 600 ms, silence gate, 60 s cap, nothing sent when discarded | READ at `ui/src/useVoice.ts` | Real microphone: text landed in the box; a quiet or short recording was dropped with a message |
| Transcription verbatim, audio never stored | READ at `lumi::transcribe` | Synthetic WAV transcribed exactly; wrong mime refused |

## MCP symbiosis (spec/14 section 4.8, section 4.10, section 5, section 7, section 8, section 9, R-14.70)

| Rule | Reading | Evidence |
|---|---|---|
| Registry entry and pipe (section 8) | READ: `%LOCALAPPDATA%\Lumi\instances\<ULID>.json` `{instance,name,pipe,pid,started_at}`, pipe `\\.\pipe\lumi-<ULID>`, written only once listening, removed on exit | `crates/app/src/agents.rs` (`start`, `serve`, `register`) |
| An agent's command reaches Lumi through MCP (R-14.70) | READ: `sounding mcp` is a stdio MCP server (2025-06-18) that forwards every `tools/call` over the pipe as `lumi.call` | `crates/app/src/bridge.rs`; `.scripts/55-A_mcp_client.mjs` run: list, show, history, ask answered; history matched `git log` of `web` |
| Visible agent session, prefix "agente:", Follow on by default (section 4.10) | READ | `ui/src/AgentSession.tsx`; window capture showed each step and moved to web › Métricas |
| Error codes and limits (section 7, section 9) | READ: −31001, −31002, −31003, −31004, −31008, −31013; 200 000-byte result cap; 30 calls/min; a code waits 10 min, 5 wrong codes void it, 4 wait at once, a closed bridge connection voids its codes | `agents.rs` (`handle`), `pairing.rs`; "Rechazar" in the panel voids the code |
| Pairing by the 6-digit code over X25519 with a commitment round, confirmed with the host's credential, no bearer token (section 4.1 step 4, section 4.8 step 1, R-14.50, R-14.65) | DEVIATES: pairing by the eight-digit code shown in Lumi's panel and a bearer token, the shape Hubblr and Prumo ship, which section 4.8 deprecates for new pairings after 2026-10-22; no host credential confirms it (Sounding has none); the link is plaintext JSON lines, no Noise session. Operator's choice, 2026-10-26 | `crates/app/src/pairing.rs`; `.scripts/61-A_mcp_pairing.mjs` run: unpaired call refused with the instruction, wrong code answered with tries left, right code paired, a second bridge reconnected with no code, "Olvidar" refused the next call |
| Permanent pairing (section 4.8 step 2) | READ: `peer-pairings.json` beside the index keeps `{agent, token_sha256, created_at, last_seen}`, never the token; the bridge keeps the token in the Windows Credential Manager (`sounding agente`, `<instance>/<agent>`); forgetting in the panel refuses the token at once, live connections included | After the run the file held `[]` and no `sounding agente` entry was left |
| Scope grants per tool and repository | NOT IMPLEMENTED: an accepted agent can call every read tool on every indexed repository | Distance: MCP 3c |
| Audit rows of agent calls (spec/08) | NOT IMPLEMENTED: the session lives in the panel only (last 200 steps) | Follows I-8 |
| Pipe access control | PARTIAL: `reject_remote_clients` set; the default DACL is kept (same user) | `agents.rs` |

Every tool reads; none writes to a repository or the index. Answers carry repository names, never folder paths or
emails (`crates/app/src/tools.rs`).
