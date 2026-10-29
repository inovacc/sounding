<!-- As-built reading. Host: monorepo main, apps/sounding at feb30ef55 plus the commit that carries this file
     (crates/app/src/scopes.rs, agents.rs, bridge.rs, pin.rs; ui/src/AgentSession.tsx; the shared gate crate's
     Gate::pressed at inovacc/crates gate/). Read 2026-10-29. Specification: B:\rust\standards, lumi/spec/14-interop.md
     sections 4.3, 4.4, 4.8 and 9, and spec/19-authorization.md section 5.5, at 083401c. -->
# Sounding's scope grants for paired agents — as-built reading

Vocabulary from that tree's `docs/GOVERNANCE.md` section 2. "Walked" is a case driven on the operator's machine by script
over the window's DevTools port; it is a fact, not a level met. Only the operator declares a level.

Walked 2026-10-29 on an isolated data folder (its own PIN, credential entry and index, deleted afterwards), a test agent
paired through the bridge: a call with no grant raised the card and waited; «Solo esta vez» with the PIN answered it and
the next call asked again; «Rechazar» answered `peer.scope_refused` and a call within 60 s was refused with no card; a
wrong PIN was refused on the card («PIN incorrecto (1 fallo seguido)») and the right one granted 7 days, then 30; a call
under a grant raised no card; both grants were still there after a restart; «Revocar» removed one and the next call asked
again; a card left unanswered ended at 120 s; locking while a card waited answered `peer.refused`. 17 security events, only
section 5.5's fields, no PIN digits. Once, in the first scripted run, the right PIN on the card was recorded as two wrong
attempts; not reproduced in two later runs of the same steps, cause not found (the window was also being handled by hand
at that time). Not walked: the operator's installation (it was closed during the run), a grant limited to one repository
(the isolated index had none; unit test only).

| Rule | Reading | Evidence |
|---|---|---|
| An agent holds no grant at pairing; a host whose paired agents reach every tool deviates (section 4.8 step 3, L20) | READ | `agents.rs` `lumi.call`: no covering grant, nothing read, `peer.scope_missing` −31005 with `{scope}` |
| Scope names `read.<topic>`, named by the answering host (section 5 field table) | READ: one scope per catalogued tool, `read.<tool>`; every Sounding tool reads, so there is no `write.` scope | `scopes.rs` `scope_of`, `tool_of` |
| The asking side turns `scope_missing` into `lumi.scope.request`, waits, retries the call once on approval (section 4.3 step 2) | READ | `bridge.rs` `call`; the retry keeps the call's `idempotency_key` |
| `reason` is one sentence the asking model wrote (R-14.13) | DEVIATES: the bridge writes it («<agent> quiere usar «<tool>».»); an MCP tool call carries no reason from the model | `bridge.rs` |
| One scope per request; a request whose `scope` is not one string is refused −32602 with no notification (R-14.16) | READ: also a scope outside the catalogue | `agents.rs` `lumi.scope.request` |
| The notification: name, scope, tools, constraints, reason, proposed expiry, in the panel and the agent session (R-14.14) | PARTIAL: the card shows the agent, the tool's label, the scope, the repository of the call and the reason; the expiry is the person's choice on the card; Sounding has one panel for both | `ui/src/AgentSession.tsx` `ScopeForm` |
| Approve once, approve persistently, or refuse; a persistent read and, absent a `read_once: press` declaration, a `once` read need the credential (R-14.52, R-14.53) | READ: both approvals verify Lumi's PIN on `scope_approval`; Sounding declares no `read_once` press | `scopes.rs` `decide`, `pin.rs` `confirm` |
| A persistent grant at most 30 days (R-14.62) | READ: 1, 7 or 30 days | `scopes.rs` `DAYS` |
| Narrowing members (`authorization_details`) | PARTIAL: the person may limit the grant to the repository of the call that asked; the request carries no `authorization_details` | `scopes.rs` `note_missing`, `Grant.repository` |
| Refusal hold 60 s, `peer.scope_refused` with no notification (section 4.3 step 4, section 9) | READ | `scopes.rs` `held` |
| Scope decision timeout 120 s; a lock before the decision refuses, answered `peer.refused` (section 4.3 grant table) | READ | `scopes.rs` `request`, `refuse_waiting`; `pin.rs` `gate_lock` |
| `lumi.scope.result {scope, status, expires_at?}` | READ: the JSON-RPC result carries those members | `agents.rs` |
| A `once` grant serves one call and expires unused after 10 minutes (section 4.3 grant table, section 9) | READ | `scopes.rs` `authorize`, `ONCE_LIFETIME` |
| Revoking a grant is one press in every gate state; removing the peer revokes its grants (R-19.143, section 4.3 grant table) | READ | `scopes.rs` `revoke`, `forget`; `agents.rs` `forget` |
| Approvals, refusals and revocations are security events naming the form (R-14.66; `19` section 5.5) | READ: approvals `scope_approval` `credential` through the gate's verify; a refusal `scope_approval` `refused` `press`; a revocation `grant_revoke` `press` with the grant id | `gate::Gate::pressed`, `scopes.rs` |
| The grant record is `16` section 5.3's `grant` (G-032) | DEVIATES: Sounding keeps its own record (agent, scope, tool, repository, once, dates) in `agent-scopes.json` | `scopes.rs` `Grant` |
| Renewal on the host's own surface (R-14.62) | NOT IMPLEMENTED: a grant ends at its date and the agent asks again | — |
| A rotated or recovered credential revokes every grant (R-14.68) | NOT IMPLEMENTED: Sounding has no rotation or recovery surface yet (B-2) | — |
| Agent calls audited with `provider: "agent"` and `kinds: ["agent_call", <tool>]` (section 4.8 step 3) | DEVIATES, unchanged: `provider` `peer`, kinds the tool's name (`ISSUES.md` I-8) | `audit.rs` |
