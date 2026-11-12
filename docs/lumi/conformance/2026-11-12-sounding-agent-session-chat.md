# Agent session as a conversation, and read-only requests of a local session — as-built reading

Point-in-time reading against the Lumi specification at `B:\platform\inovacc-shared\specs\lumi` commit `c08d538`, made
2026-11-12: spec/13 section 4 (R-13.7, the "Messages" and "Agent-session line" rows; Figma F16, F17), spec/14 section
4.10 (R-14.63, R-14.44, R-14.45) and 4.8 step 5 (R-14.71), spec/22 R-22.15, R-22.16, spec/19 R-19.144. Host: `apps/sounding`
worktree `sounding-lumi-chat`, branch `feat/lumi-agent-chat`. Machine facts, not a level met; only the operator declares one.
The specification tree was not edited.

## Operator decisions this host acts on

- 2026-11-12, the chat: *"el asistente Lumi… abría en una sección del chat en vez de abrir en el chat completo… tiene como
  un grupo, una separación física que no es amigable. Deberían ser como dos personas conversando. Y si acaso yo quisiera
  dar un input en el chat, poder estar en el mismo contexto de la operación que se está ejecutando."*
- 2026-11-12, the gate: *"la idea no es tener al usuario enfrente de la máquina… eso no es una tarea destructiva, así que
  no se necesita PIN"*.

## Requirement reading

| Rule | Reading | Evidence |
|---|---|---|
| R-13.7 "Messages": in an agent session each party's bubbles carry its mark (24 px) and its verified name, the local host on the right | Was **DEVIATES**: the session had its own step log above Lumi's message list (a separate section). Now READ: the agent's message is a left bubble with its mark at 24 px and "sesión: <name> (no verificada)"; Lumi's reply is a right bubble with Lumi's icon at 24 px; both are items of the one message list. The window itself was not looked at. | `ui/src/AgentSession.tsx:238` (`AgentStepView`), `ui/src/LumiChat.tsx:59`, `ui/src/agentConversation.ts:13` |
| R-13.7 "Messages": work and tool steps in the activity lane or trace chips | Was DEVIATES (a step log). Now READ: `session_work`, `call`, `result`, `session_status` render as activity chips in the list (the last work step per session only). | `ui/src/AgentSession.tsx` (`AgentStepView`), `ui/test/agentConversation.test.ts` |
| R-13.7 "Agent-session line" under the header | READ, unchanged in kind: the panel under the header keeps the session line (Follow, Limpiar, the live-call band, grants, scopes, paired agents); the steps moved out of it into the list. | `ui/src/AgentSession.tsx` (`AgentSession`), `ui/src/App.tsx` |
| spec/13 "Host surface": grants and pairing are host-surface cards, never chat bubbles | READ: pair, scope_request, scope_answered, session_granted, held-message grant (PIN, Permitir 1 h / 8 h, Ignorar) are dashed cards in the flow (`data-party="host"`), not bubbles. | `ui/src/AgentSession.tsx` (`AgentStepView`, `GrantForm`, `ScopeForm`) |
| R-14.63 prefix | DEVIATES (wording), unchanged: "agente:" and "sesión:" in Spanish instead of `agent:`/`peer:`. | `ui/src/AgentSession.tsx` |
| The person writes into a running agent session and Lumi's next turn for it has that context | The spec is **silent** (R-14.45 says nothing of the session is replayed to the model unless the person asks; R-14.71 keeps the agent's own commands as the history). An operator decision is pending to be written into the spec tree by its own process; no rule id is invented here. Implemented as the host's behaviour: while Lumi works for a session, what the person types in the composer becomes their bubble in the same list ("Tú · a la sesión: <name>") and is stored in that session's conversation; the session's next turn replays it before the new question, marked as the person's. Nothing is sent to the external agent or the platform model from that path; the person's note is excluded from the window's own platform history. Outside "Lumi is working for a session" the composer is the ordinary chat. As built the note reaches the next turn, not the one already running; Lumi does not answer the note by itself. | `crates/app/src/agent_chat.rs:180` (`interject`), `crates/app/src/main.rs:985` (`session_interject`), `ui/src/LumiChat.tsx:218`, `ui/src/agentConversation.ts:51,63` |
| R-14.45 nothing of the session is replayed to the model unless the person asks | DEVIATES, by the operator decision above, for the person's own notes only: they are replayed into that session's next turn (the history stays the last 4 messages, so a note can fall out of it). | `crates/app/src/agent_chat.rs` (`replay`) |
| R-19.144 with the gate not `ACTIVE`, no grant lets a session message through | **DEVIATES**, by operator decision of 2026-11-12 (the second quote above): a message of a local session is admitted (tool-level gating, below; 2026-11-12 it replaced word classification) and acted on with the PIN not `ACTIVE` (not enrolled) and without Permitir 1 h / 8 h. Kept: a gate the person LOCKED (or in recovery) answers `peer.refused` for every request; a request that writes outside the index, deletes, rotates a credential, spends money, applies an organize plan, or is of a kind the table does not list stays gated exactly as before (PIN `ACTIVE`, then the grant). Each admission without a grant writes one security event (`surface` `remote`, `outcome` `ok`, actor `peer:<id>`). The MCP pairing of external agents (`agents.rs`) is untouched. | `crates/app/src/effect.rs` (`TOOLS`, `admitted`, `guarded`); `crates/app/src/sessions.rs` (`inbound`, `act`); `crates/app/src/lumi.rs` (`ask`); `crates/app/src/pin.rs` (`state`, `record_admitted`) |
| spec/19 grant flow (Q-14.1, Q-14.2) | DEVIATES for read-only requests, as above; unchanged for gated ones. | `crates/app/src/sessions.rs` |

## Distances and open evidence

- **Classification by words (superseded 2026-11-12, later the same day).** The first build classified the message with
  `kind_of`; on the real binary the read-only request "...copias repetidas: la canónica, qué aporta cada copia y
  cuáles son redundantes... No escribas nada" hit the word `"copia "`, was classed a write and answered `peer.refused`
  with the gate `UNINITIALIZED`. Words cannot classify natural language ("no borres nada", "copia", "crea un informe"
  all misfire), so `kind_of`, `Kind` and `TABLE` were removed.
- **Tool-level gating (2026-11-12).** A message of a known local session is always admitted for a turn (one security
  event, `peer:<id>`), except with the gate LOCKED or in recovery (`peer.refused`). Gating is on what Lumi's turn runs:
  `crates/app/src/effect.rs` `TOOLS` gives each tool of `lumi::function_declarations` an effect; read-only ones run;
  `knowledge_index` (uploads paths and signatures to api.inovacc.dev) and any tool not listed are gated. A gated tool
  runs only with the gate `ACTIVE` and a grant for the session (`guarded`, called in `lumi::ask` before `run_tool`);
  otherwise it returns "necesita el permiso de la persona" to the model, so Lumi tells the session in words, and with
  the gate `ACTIVE` the turn leaves a held card (`session_message`, `granted: false`, id `<message>:permiso`) whose
  grant runs the request again. The window, the self-check and the MCP pairing call as `Caller::Person` and are not
  gated there. Lumi's turn has no tool to add a folder to the index, list duplicates or produce an organize plan; those
  exist as CLI/window features (`sounding duplicates`, Organizar), not as Lumi tools.
- **Persistence.** The agent's steps in the list are not written to the window's local conversation store (a pairing
  code and a session's text stay in memory); the person's notes are.
- **"Nueva conversación"** clears the agent steps and so ends the conversation in the window (R-14.71 "on the person
  starting a new conversation in that agent session"); the host-side session of the agent is not reset by it.
- **Not run by Codex:** fmt, clippy, the app's tests and the UI tests were self-run (same model).
- **UNPROVEN:** the window was not opened; nothing here is seen on screen. The release executable was built, not run.
