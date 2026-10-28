# Lumi in Sounding — Figma and specification audit

Point-in-time comparison, 2026-10-27. Source specification checkout: `B:\rust\lumi` at `0b253a6`.
Design source: Figma file `IG1gDRsAOOHHhyanW2ObUj`, page `Lumi · chat panel` (`149:2`), panel set
`152:399`; the frame names and the normative mapping are recorded in `B:\rust\lumi\spec\13-design.md`
and `B:\rust\lumi\docs\design\README.md`. The whole panel set (Idle, Answering, Card, Attachment,
Recording and F01–F25) was inspected as one Figma sheet; the agent-session sequence F16–F20 was also
read at frame level.

This is an as-built reading of Sounding, not a claim that every Lumi host has the same scope. “Absent”
means no matching flow was found in Sounding’s current UI and command catalog. The user can decide
whether those gaps are in scope for Sounding.

## Headline

Sounding has a usable chat, image/voice input, current-view context and a read-only MCP agent bridge.
The agent session is visible, but most of Lumi’s consent, authorization, recovery, peer-scope,
learning and autonomous-task states in Figma are not implemented here. Pairing exists with a
deprecated eight-digit code and bearer token; the Lumi contract specifies the newer six-digit
commitment flow. The gap is material: the designs communicate protections and state that Sounding’s
current behavior does not provide.

## Panel sheet, state by state

| Figma state | Design purpose | Sounding reading | Evidence |
|---|---|---|---|
| Idle | Chat, host context, composer | PARTIAL — Lumi chat and repository/commit context exist; conversation history, specialist/trace chips and full host-context line do not match the frame. | `ui/src/LumiChat.tsx`; `ui/src/App.tsx` (Lumi context and header) |
| Answering | Turn activity and progress | PARTIAL — a “Lumi está pensando…” message appears; there is no elapsed-time activity lane with recorded steps and Stop control for the model turn. | `ui/src/LumiChat.tsx` (busy state); `B:\rust\lumi\spec\13-design.md` §4, R-13.7 |
| Card | Proposed change with impact and confirmation | ABSENT — Sounding’s assistant has no proposal-card flow or host lock-credential gate. | `crates/app/src/tools.rs` (read-only tool catalogue); `crates/app/src/lumi.rs` (tool dispatch) |
| Attachment | Image attached to a question | PARTIAL — image capture/paste/drop exists; the full Figma attachment chip, remove affordance and surrounding composer state are not a one-to-one match. | `ui/src/LumiChat.tsx`; `crates/app/src/capture.rs` |
| Recording | Voice input | PARTIAL — microphone capture/transcription exists; Sounding shows its own voice state, not the complete Figma voice-pill behavior. | `ui/src/useVoice.ts`; `ui/src/LumiChat.tsx` |
| F01 Not enrolled | No protected action before enrollment | ABSENT — Sounding’s setup is for an API key, not a host lock credential or enrollment gate. | `ui/src/LumiChat.tsx` (setup screen); `B:\rust\lumi\spec\13-design.md` §5 S01 |
| F02 Enrollment | Create the host credential | ABSENT — no PIN/credential enrollment flow. | `ui/src/LumiChat.tsx`; `crates/app/src/lumi.rs` |
| F03 High impact card | Protected high-impact proposal | ABSENT — no action card or confirmation gate. | `crates/app/src/tools.rs`; `B:\rust\lumi\spec\13-design.md` §5 S03 |
| F04 Low impact card | Low-impact proposal and refusal | ABSENT — no action-card lifecycle. | `crates/app/src/tools.rs`; `B:\rust\lumi\spec\13-design.md` §5 S03 |
| F05 Send card | Show what information leaves the host | ABSENT — no send-card preview/confirmation flow. | `crates/app/src/lumi.rs`; `B:\rust\lumi\spec\13-design.md` §5 S03 |
| F06 Rotation | Rotate host credential | ABSENT — no credential rotation UI or command. | `crates/app/src/lumi.rs`; `B:\rust\lumi\spec\13-design.md` §5 S04 |
| F07 Recovery | Credential recovery state | ABSENT — no recovery flow. | `crates/app/src/lumi.rs`; `B:\rust\lumi\spec\13-design.md` §5 S05 |
| F08 Locked | Locked-host state and throttle | ABSENT — no lockout screen or unlock control. | `crates/app/src/lumi.rs`; `B:\rust\lumi\spec\13-design.md` §5 S06 |
| F09 Wrong PIN | Refuse action and show attempts left | ABSENT — there is no PIN challenge. | `crates/app/src/lumi.rs`; `B:\rust\lumi\spec\13-design.md` §5 S07 |
| F10 Stale card | Explain stale proposal and require a new one | ABSENT — there is no proposal-card lifecycle. | `crates/app/src/lumi.rs`; `B:\rust\lumi\spec\13-design.md` §5 S07 |
| F11 Grants | View and revoke bounded grants | PARTIAL — the panel lists paired agents and allows forgetting them; it has no per-tool/repository scope grants, uses, or expiry. | `ui/src/AgentSession.tsx`; `crates/app/src/agents.rs` module notes; `B:\rust\lumi\spec\13-design.md` §5 S08 |
| F12 Thinking | Elapsed time and recorded activity | PARTIAL — a thinking label exists; no measured elapsed time, recorded activity sequence or stop action. | `ui/src/LumiChat.tsx`; `B:\rust\lumi\spec\13-design.md` §5 S09 |
| F13 Tool activity | Content-free activity steps | PARTIAL — external MCP calls have a visible activity history; internal Gemini function calls do not have the same recorded activity lane. | `ui/src/AgentSession.tsx`; `crates/app/src/agents.rs`; `crates/app/src/lumi.rs` |
| F14 Failed | Keep traces and show a failure callout | PARTIAL — chat shows an error string; it does not preserve the Figma trace-and-code callout sequence. | `ui/src/LumiChat.tsx`; `B:\rust\lumi\spec\13-design.md` §5 S10 |
| F15 Stopped | User-stopped turn state | ABSENT — no Stop control for the model turn. | `ui/src/LumiChat.tsx`; `B:\rust\lumi\spec\13-design.md` §5 S10 |
| F16 Agent session | Verified parties, visible episode, content-free steps | PARTIAL — MCP pairing/calls/results appear in a separate panel and Follow can navigate to the called view; verified party marks, the session line and matching message presentation are absent. | `ui/src/AgentSession.tsx`; `ui/src/App.tsx`; `crates/app/src/agents.rs` |
| F17 Agent session unverified | Explicitly identify and block an unverified peer | ABSENT — a pairing request is shown, but there is no Figma-style “not verified” party state or unverified-call refusal screen. | `ui/src/AgentSession.tsx`; `crates/app/src/agents.rs` |
| F18 Pairing | Compare pairing material and accept/refuse | PARTIAL / DEVIATES — Sounding has pairing and refusal, but uses an eight-digit code and bearer token; spec 14 and the Figma state call for six-digit commitment-based pairing confirmed on the host. | `crates/app/src/pairing.rs`; `crates/app/src/agents.rs`; `B:\rust\lumi\spec\13-design.md` §5 S12 |
| F19 Scope request | Review a peer’s requested permissions | ABSENT — pairing authorizes all catalogued read tools; no per-scope request or approve/refuse/once decision. | `crates/app/src/agents.rs` module notes; `crates/app/src/tools.rs`; `B:\rust\lumi\spec\13-design.md` §5 S13 |
| F20 Peer call status | Show each peer call’s authorization/waiting/result state | PARTIAL — Sounding logs tool call/result/error; it has no scope authorization or waiting-for-person states. | `ui/src/AgentSession.tsx`; `crates/app/src/agents.rs`; `B:\rust\lumi\spec\13-design.md` §5 S13 |
| F21 Revealed after hold | Reveal recorded steps and interruption state | ABSENT — no held-panel episode or reveal-after-hold flow. | `ui/src/App.tsx`; `crates/app/src/agents.rs`; `B:\rust\lumi\spec\13-design.md` §5 S14 |
| F22 Memory candidate | Review, edit, approve or discard learned memory | ABSENT — no learned-memory review surface. | `ui/src/App.tsx`; `crates/app/src/lumi.rs`; `B:\rust\lumi\spec\13-design.md` §5 S15 |
| F23 Skill review | Review and revoke a learned skill | ABSENT — no skill lifecycle surface. | `ui/src/App.tsx`; `crates/app/src/lumi.rs`; `B:\rust\lumi\spec\13-design.md` §5 S15 |
| F24 Task running | Pause or stop an autonomous task | ABSENT — no standing-task run or pause control. | `ui/src/App.tsx`; `crates/app/src/lumi.rs`; `B:\rust\lumi\spec\13-design.md` §5 S16 |
| F25 Authorization invalidated | Require reauthorization after untrusted content | ABSENT — no authorization invalidation or reauthorization card. | `crates/app/src/lumi.rs`; `B:\rust\lumi\spec\13-design.md` §5 S17 |

## Other Figma components and host wireframe

- **Host template, Tauri (`281:4079`, `281:4122`):** the app does dock Lumi at the right; the current maximized capture has the same broad host/panel split. The detailed Figma context line and panel contract are only partial.
- **Activity step (`149:77`):** external-agent call/result/error rows exist. They are not the Figma’s typed, timed activity-step component, so this is partial.
- **Action card (`149:186`):** absent from Sounding’s current Lumi tool/action flows.
- **Edge tab (`149:195`, collapsed `152:1150`):** a Lumi edge tab exists when the panel closes; its verified-peer/busy variants are not implemented.
- **Party mark (`162:13206`):** absent; Sounding currently renders names as text.
- **Message (`149:28`):** ordinary chat bubbles exist; peer/local identity marks and the full agent-session presentation are absent.

## Change made while auditing the agent-session contract

An external agent call now gets an accent-tinted live banner and an accent-tagged `LLAMADA` step;
the row identifies the agent and tool. Parameters and returned answer text are no longer copied into
the UI activity events. This follows the Figma rule that activity steps identify the operation but do
not repeat the message body. Relevant implementation: `ui/src/AgentSession.tsx`, `ui/src/app.css`,
`crates/app/src/agents.rs`.

## Runtime observations

- `npx --prefix ui tsc -b ui`: exit code 0 (machine output only).
- `npm --prefix ui run selfcheck`, against the maximized Tauri window at WebView debug port 9223:
  11 screenshots, 0 observations, exit code 0. The selected `.github` repository still exposes the
  known “no compatible functions” Esfuerzo state in the capture report; this is repository content,
  not a Lumi design result.
- `sounding mcp` external-agent path: `github_issues` for indexed repository `warden` returned an
  empty list in 1.6 s. The maximized panel showed a distinct `LLAMADA` row and the agent/tool name.
  The transient live banner was not captured in that screenshot. These observations do not establish
  the human’s design verdict.

## Main gaps to decide next

1. The security/authorization spine: host credential, proposal cards, lock/recovery, grants, and
   per-peer scope checks (F01–F11, F18–F20).
2. Full turn activity and failure/stop presentation (F12–F15), including internal model tool calls.
3. Learning, autonomy and reauthorization (F22–F25), if Sounding intends to host these Lumi
   capabilities.
4. Verified party identity and the six-digit commitment pairing flow (F16–F18).

