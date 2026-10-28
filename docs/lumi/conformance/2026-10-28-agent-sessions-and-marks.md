# Agent sessions and agent product marks — as-built reading

Point-in-time reading against the Lumi specification at `B:\rust\lumi` master `aeaa07a` (H-070), and `ab8469f` for
the Figma product-mark variant, made 2026-10-28:
spec/22 R-22.3 as widened by H-070 with its cases C-22.3-2 and C-22.3-3, R-22.5, and spec/14 section 4.13
(PROPOSED, ADR 0015, H-067) with its open questions Q-14.1 and Q-14.2. Host: the main tree of `apps/sounding`
after the 2026-10-28 merge, uncommitted. Machine facts, not a level met; only the operator declares one.

## Operator decisions this host acts on

- 2026-10-28, Q-14.1 (what a session may do) and Q-14.2 (what happens without a grant), for this host: *"Permiso por
  sesión"*: the person grants one session for 1 or 8 hours, revocable; without a grant the message is held.
- 2026-10-28, H-070: *"cuando una sesión de Claude se comunique con Lumi, que aparezca el icono. De la misma manera,
  Codex y otros"*; chosen "Pestaña y panel", "Logo de cada producto", "Logo + «no verificado»".

## Requirement reading

| Rule | Reading | Evidence |
|---|---|---|
| R-22.3 (H-070) — an unverified agent drawn with its declared product's mark from the host's own catalogue, labelled not verified, on the edge tab while it is with Lumi, in every step and in both lists | READ, and observed once in the running window (below). The catalogue is Sounding's: Claude, Codex (OpenAI's mark), Gemini, Cursor, GitHub Copilot, path data shipped in the app. The product comes from the MCP `clientInfo.name` or, for a 4.13 session, from the registry being Claude Code's; no image from an agent is read. An uncatalogued name gets the generic agent icon. Every mark's accessible name ends "(no verificado)"; the lists and the pairing and session cards also say it in words; a single step says it only in the mark's name and title. | `ui/src/agentMarks.tsx` (`agentProduct`, `AgentMark`, `activeAgent`); `ui/src/AgentSession.tsx`; `ui/src/App.tsx` (`.lumi-tab.busy`); `.scripts/97-A_gen_agent_marks.py` |
| C-22.3-2 — a catalogued declared product | READ: a step, the busy tab and the lists draw the catalogue's mark with "no verificado". Observed twice: a Claude Code session's message → the tab, collapsed during the work, carried Claude's mark with accessible name "Claude (no verificado)"; since the operator's "muévelo al final del texto" (2026-10-28) the mark sits after the "Lumi Agent" label. | screenshots `tab-busy.png`, `tab-busy-2.png` (scratchpad of the 2026-10-28 session); `.scripts/13-A_cdp_eval_port.mjs`, `.scripts/98-A_cdp_screenshot.mjs` |
| C-22.3-3 — an uncatalogued product that sends an icon | READ: the generic agent icon with "Agente desconocido (no verificado)"; the MCP bridge keeps only the declared name, never an icon. Not exercised. | `ui/src/agentMarks.tsx`; `crates/app/src/bridge.rs` (`initialize`) |
| R-22.5 — a step never carries a person's text | **DEVIATES**: the held-message card shows the session's message text and Lumi's reply step shows the reply text (collapsed), so the person can judge what a session asks before granting it. | `ui/src/AgentSession.tsx` (`session_message`, `session_reply`); `crates/app/src/sessions.rs` |
| `14` R-14.63 — the peer's name prefixed with its principal kind | DEVIATES (wording): "agente:" for an MCP agent and "sesión:" for a 4.13 session, in Spanish, instead of `agent:`. | `ui/src/AgentSession.tsx` |
| `14` section 4.13 (PROPOSED) — list sessions, be listed, receive, send | READ and observed: Lumi publishes a record named `sounding-lumi` (kind `lumi`) with its key file; the Claude Code session "sounding" listed it as a peer, sent it two orders, and received two replies in its own inbox. Inbound frames are accepted only with Lumi's token; a sender not in the registry is shown and never acted on. | `crates/app/src/sessions.rs`; this session's transcript, 2026-10-28 |
| Q-14.1, Q-14.2 for this host | Implemented as decided above: grants of 1 h or 8 h, kept in `agent-sessions.json` beside the index, revocable; at most 20 held messages; a grant runs that session's held messages. | `crates/app/src/sessions.rs` (`GRANT_HOURS`, `MAX_HELD`, `grant`) |

## Distances and open evidence

- **Figma, READ at `ab8469f`:** spec/13 names `Lumi/Party mark` `Verified=false`, `Mark=product` (`322:7197` at 16,
  `322:7206` at 24): the host's catalogued logo with a warn dot. Sounding draws its catalogue's logo at 16 with a
  5 px `--status-warn` dot at the top right (`ui/src/app.css`, `.agent-mark::after`), seen at 4× in the running
  window; the 24 size is not used. The logos themselves are not in the company Figma file.
- **The tab shows the mark only while the panel is closed**, and an agent's call or a session's message opens the
  panel (existing behaviour), so the busy tab is seen only when the person collapses Lumi during the work.
- **Not run by Codex:** fmt, clippy `-D warnings`, tsc exit 0 and the app's 32 tests were self-run (same model).
