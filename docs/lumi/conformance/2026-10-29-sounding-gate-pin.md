<!-- As-built reading. Host: monorepo main, apps/sounding at 4884ff673 plus the commit that carries this file
     (crates/app/src/pin.rs, agents.rs, sessions.rs, bridge.rs; the shared gate crate at inovacc/crates gate/).
     Read 2026-10-29. Specification: B:\rust\standards, lumi/spec/19-authorization.md and spec/14-interop.md at 083401c. -->
# Lumi's gate on Sounding, the PIN — as-built reading

Vocabulary from that tree's `docs/GOVERNANCE.md` section 2. "Walked" is a case driven on the operator's machine by script
over the window's DevTools port; it is a fact, not a level met. Only the operator declares a level.

| Rule | Reading | Evidence |
|---|---|---|
| States and G1–G6 (section 3.1): setup, enrollment, putting it off, lock, unlock | READ at `crates/app/src/pin.rs`; walked | Operator's installation: G1, G2, G4 by script; G3 by the person at 11:30:03. Isolated data folder: G3, G5, a wrong PIN counted, G6 with the count reset |
| G7–G12, rotation, removal, recovery (sections 3.1, 4.4–4.6) | NOT IMPLEMENTED in Sounding (the gate crate has them; no surface calls them) | `pin.rs` module doc |
| The verifier: Argon2id, one per installation, in the OS credential store (R-19.45) | READ | Entry `lumi-gate-<instance>` under service `sounding`; the state file holds no value (walked: no PIN digits in it or in any event) |
| The value typed only on the host's own surface, field cleared after use (R-19.40, R-19.110) | READ at `ui/src/PinSettings.tsx`, `ui/src/AgentSession.tsx`; walked | Configuración and the grant form in the Lumi panel |
| Security events, only section 5.5's fields (R-19.53, R-19.54) | READ; walked | Index table `security_events`; each walked event carried only the listed fields |
| Outside `ACTIVE` every new agent and peer request refused, `peer.refused` on the wire, no data, after the `paired` check (R-19.144; `14` section 4.11, R-14.58–R-14.60) | READ at `agents.rs` (`lumi.pair.request`, `lumi.pair.claim` before the code is spent, `lumi.link.open` and `lumi.call` after `peer.unknown`) and `sessions.rs` (a message from a known session is not held or acted on, whatever its grant); walked | Isolated folder: `pair_begin` refused with no PIN and when locked, a code shown when `ACTIVE`; a session message while locked answered `peer.refused`, shown in the panel as refused |
| The refusal audit records the state's code (R-19.144) | PARTIAL: the audit is a security event (`surface` `pairing` or `remote`, `actor` `agent:<name>` or `peer:<session id>`, `outcome` `not_enrolled` or `refused`); `LOCKED` and the recovery states share the outcome `refused`, since section 5.5 admits no code field | `gate::Gate::admit` |
| An agent's call and a session's message have no surface of their own in section 5.5 | DEVIATES (wording): recorded as `remote`, the closest listed surface | `agents.rs`, `sessions.rs` |
| Granting a session asks the credential (R-19.124; `14` section 4.13 grants) | READ at `main.rs` `session_grant`; walked | Isolated folder: a wrong PIN refused ("PIN incorrecto (1 fallo seguido)", event `grant_issue` `wrong`), the right one granted (`grant_issue` `ok`) and the held message answered |
| Accepting a pairing asks the credential (`14` section 4.8 step 1, R-14.65) | NOT IMPLEMENTED: the eight-digit pairing completes when the agent presents the code; there is no acceptance press to confirm (Sounding backlog B-2) | `agents.rs` |
| Revoking a grant or forgetting an agent is one press in every state (R-19.7, R-19.143) | READ | Unchanged: no PIN asked |
