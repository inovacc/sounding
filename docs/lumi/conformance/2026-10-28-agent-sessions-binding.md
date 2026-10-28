<!-- As-built reading. Host: monorepo main 4fc5975d6 (apps/sounding; crates/app/src/sessions.rs last changed in cfff36615).
     Read 2026-10-28. Specification: B:\rust\standards, lumi/spec/14-interop.md section 4.13 at 8da2f2b (PROPOSED; ADR 0015,
     H-067; Q-14.4 decided by H-070; the commander paragraph points at ADR 0018, Proposed). -->
# Agent sessions on this machine, the binding — as-built reading

Section 4.13 is PROPOSED: it binds no host and carries no requirement ids, so this reading is keyed by its paragraphs. It
answers the subsection's own call for a host to verify the observed binding live and record it in its repository. It
supersedes the single 4.13 row of [`2026-10-28-agent-sessions-and-marks.md`](2026-10-28-agent-sessions-and-marks.md),
which was read against the earlier tree (`B:\rust\lumi` `aeaa07a`). These are machine facts, not a level met; only the
operator declares one.

## Operator decisions this host acts on

- 2026-10-28, Q-14.1 and Q-14.2 for this host: *"Permiso por sesión"*. The person grants one session for 1 or 8 hours,
  revocable. Without a grant, a session's message is held, shown and not acted on.
- ADR 0018 (a paired commander's orders) is Proposed. Sounding implements none of it; the commander session asked that
  nothing be built until the operator accepts it (2026-10-28).

## Paragraph reading

| Section 4.13 paragraph | Reading | Evidence |
|---|---|---|
| Discovery: the registry, this machine only, address resolved at every send, shown by name and project | READ for registry, machine filter, fresh address and display. PARTIAL for presence: the list keeps every record of this machine and does not check that its inbox is present right now; only a send or the self-check's probe connects. | `sessions.rs` `parse_record` (`pidDomain` equals `win32:<host>`), `list`, `send` (calls `list` again), `reachable` |
| Lumi's own inbox | READ:<br>- a pipe `\\.\pipe\LOCAL\cc-msg-<32 hex>` with remote clients rejected;<br>- record `name` `sounding-lumi`, `kind` `lumi`;<br>- key file written before the record, both BOM-less (the live record starts `7B 22`);<br>- both removed at exit;<br>- a fresh pipe instance before each connection is handled, so an empty connection leaves the inbox accepting;<br>- Lumi reads another session's key file only to send to it. DEVIATES: a sibling Lumi does not clean a dead Lumi record. | `start`, `publish`, `serve`, `stop`, `send`; module doc |
| What Lumi sends | READ:<br>- one `user` frame per connection after the auth line;<br>- the envelope names `sounding-lumi` and gives Lumi's inbox as the reply address;<br>- a closing envelope tag inside the text is defused;<br>- text capped at 16 KiB with a note;<br>- 5 s timeout.<br>Authorization is the decided bounded grant per exact session id. Lumi sends only the reply to a granted session's message and starts no send of its own. UNVERIFIED: that the reply passes the host's seam (L15) and never names a provider or model (L13); the reply is Lumi's answer text. | `frame`, `send`, `capped`, `act`, `MAX_TEXT_OUT`, `SEND_TIMEOUT` |
| What Lumi accepts | READ:<br>- the token is compared in constant time;<br>- a frame is shown in Lumi's panel with the session's name and id ("sesión: …, no verificada");<br>- a sender with no record of this machine is shown and never acted on (`agent.unknown`);<br>- the message authorizes nothing; the person's prior grant does;<br>- nothing is written back on receipt, so "delivered" is never reported as "read".<br>PARTIAL for the inbound policy: `hold` without a grant, act with one, no `refuse`. | `connection`, `inbound`, `granted`, `MAX_HELD` (20 held at most), `MAX_INBOUND` (4 MiB) |
| Control frames | READ: an inbound `control` frame is shown as a step and not acted on. Lumi sends no `control` frame (no `notify_when_idle`). | `inbound` |
| Orchestration (`agent_session.send`, `.read`, `.notify_idle` as task operations of `23`) | NOT IMPLEMENTED. Launching a terminal: n/a, Sounding has no such operation. | no match for `agent_session` or `notify_when_idle` in `crates/app/src` |
| Errors | PARTIAL: `agent.unknown` and `agent.unreachable` are returned. `agent.refused`, `agent.stale` and `gate.*` are not (no send without a grant exists to refuse). | `send`, `reachable` |
| Limits | READ: 5 s per send, 16 KiB from Lumi. DEVIATES: Lumi's inbox accepts more than one frame per connection (it reads lines until the sender closes). Sessions per task: n/a, no task operations. | `connection`, `send` |
| Security | READ: the OS user boundary (pipe in `LOCAL`, remote clients rejected), an unknown frame shape is dropped (fails closed), no grant or credential in a frame. | `serve`, `parse_message`, `frame` |

## The binding, observed live on this machine

Harness versions seen in the registry on 2026-10-28: Claude Code 2.1.311 and 2.1.312. The subsection's table was
read on 2.1.296.

| Element | Observed 2026-10-28 |
|---|---|
| Registry | `~/.claude/sessions/<pid>.json`, BOM-less. Every field the table lists is present. The harness's records also carry `bridgeSessionId`, `entrypoint`, `nameSince`, `nameSource`, `statusUpdatedAt` and `updatedAt`. Sounding's record writes all of them except `bridgeSessionId` and `nameSince`, and the harness's sessions list it. |
| Key file | `<pid>.<sha256(lowercase(inbox)) hex>.key`, as the table says. Sounding computes the same name for any case of the inbox path (`sessions.rs` test `key_path`). |
| Inbox, auth, liveness | As the table says. Lumi's send opens the pipe once empty, then again to write. A Claude Code session accepted the second connection, so a connect-only probe followed by a send works. |
| Frame | As the table says, both ways. The "sounding" session received Lumi's replies wrapped as `cross-session-message from-name="sounding-lumi"` (2026-10-28). Lumi received the "commander" session's message and replied with 626 bytes (Lumi's panel, the same day). |
| Control | A receiving session sends `peer_message_status` back after a delivery; Lumi's panel showed it as "sesión: commander avisa: peer_message_status". `peer_idle_notice` was not seen. |
| Inbound policy, cap | Not exercised: no session's `crossSessionInbound` was read, and no message above 16 KiB was sent. |

## Distances and open evidence

- **Dead Lumi records are not cleaned**, the inbox accepts several frames per connection, there is no `refuse` policy
  and no orchestration task operations. Section 4.13 is PROPOSED, so these are recorded, not scheduled. They are
  revisited when the operator decides Q-14.1–Q-14.5 for the tree.
- **The live observations are this session's own** (self-run, same model). The steps are in Lumi's panel in the running
  app. Neither Codex nor the operator repeated them.
