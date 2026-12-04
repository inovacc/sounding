# D2: Sounding gap analysis for "Local Organizational Intelligence and Evidence Correlation"
<!-- point-in-time audit, 2026-12-04 -->

> Read with care: the audit read the primary checkout at `34bc0a9` (49 commits behind `origin/main`, with uncommitted changes of another session), so its `file:line` are at that commit and its "no Taskfile" finding is wrong (`origin/main` has `Taskfile.yml`). The directive it measures is [directive.md](directive.md), the operator's text as given on 2026-12-04. Since then the operator decided, for Motus, that the InovaCC platform's model counts as ours (relayed by the motus session, 2026-12-04); whether that holds for Sounding's Lumi is open. The acquisition contract this gap calls for is `inovacc-shared/specs` `acquisition/` (request and evidence record merged in specs PR #50, 1fbaf1e).

Directive: `C:\Users\dyamm\Downloads\# Sounding — Local Organizational I.txt` (§1–§10; this file is its §11 step 1).
Checkout: `B:\platform\inovacc\sounding`, branch `main`, HEAD `34bc0a9`, with uncommitted edits in the files that
`git status` lists (`lumi.rs`, `main.rs` and others). Line numbers refer to that working tree. Read-only: nothing was
built, run or edited. Where it already holds, the earlier audit
`docs/superpowers/specs/2026-11-30-business-ecosystem-intelligence/D1.md` (called **D1** below) is cited, not
repeated. Motus side: `B:\platform\inovacc\motus\docs\specs\2026-12-04-observable-local-evidence.md` plus its MCP
surface only.

Status: **EXISTS** = present. **PARTIAL** = some of it exists, or a reusable piece exists. **MISSING** = not
found. **CONFLICT** = current code or a binding rule contradicts the directive. Paths are relative to the Sounding
root unless prefixed `motus/` or `specs/` (= `B:\platform\inovacc-shared\specs`).

## §1 Architectural boundaries

| requirement | status | evidence | reusable piece |
|---|---|---|---|
| Sounding and Motus are separate apps and processes | EXISTS | `grep -rniI motus crates ui/src`: only test fixture names in `crates/project/src/worktree.rs:1028-1040`; no crate, process or IPC reference | — |
| Sounding owns knowledge, evidence, investigation | PARTIAL | Technical knowledge only: `knowledge.rs:251` `ensure_graph`, index tables `crates/index/src/lib.rs:101-315`; no evidence or investigation entity (D1, capability matrix) | index, knowledge graph |
| Motus owns information acquisition | CONFLICT | Sounding takes its own screen captures for Lumi: `capture.rs:1-3` ("a capture of the screen Sounding is on") | Image type `capture.rs`, `lumi.rs:402` `MAX_IMAGE_BYTES` |
| Lumi stays the orchestration agent | EXISTS | `lumi.rs:503` `ask`, tool loop `lumi.rs:535`, 21 function declarations `lumi.rs:687-834` | Lumi tool loop |
| Communication over an existing local MCP | PARTIAL | Sounding is an MCP **server** only: `bridge.rs:1-4` (stdio → named pipe `\\.\pipe\lumi-<instance>`, `agents.rs:1-5`). It has no MCP **client**. Motus is an MCP server: `motus/src/server.rs:1-3` (loopback `127.0.0.1:<port>/mcp`, bearer token, rmcp Streamable HTTP) and `motus mcp stdio` over the control pipe (`motus/src/control.rs:1-3`, `\\.\pipe\motus-control-<SID>`) | Motus `motus_submit` / `motus_operation` / `motus_cancel` / `motus_schedule` (`motus/src/mcp.rs:1530`, `1518`, `1542`, `1354`) |
| Communication over an existing local "L2L" | CONFLICT | `grep -rniI "\bL2L\b"` over the sounding, motus and `~/.claude/docs` trees: the only hit is the Motus directive. In `specs/lumi`, L2L is **Lumi-to-Lumi v2**: "a second peer transport **through the platform**, negotiated over HTTPS", status PROPOSED (`specs/lumi/docs/adr/0014-lumi-to-lumi-v2.md:1`, `:9-12`). It is neither local nor implemented. The local peer link is `spec/14-interop.md` (named pipe), which Sounding implements as plaintext with no Noise session (`agents.rs:10-12`) | spec 14 pipe + JSON-RPC lines (`agents.rs`, `bridge.rs:48-60`) |
| Sounding never drives mouse/keyboard | EXISTS | `grep -rnIE "SendInput\|enigo\|mouse_event\|keybd_event\|SetCursorPos\|autoit" crates`: 0 hits | — |
| Sounding works when Motus is down | EXISTS | There is no dependency on Motus (same grep as row 1), so this holds trivially. It must be kept when a client is added | — |
| Do not embed Motus or duplicate its engine | EXISTS | Same grep; no automation crate in `Cargo.toml` | — |
| All storage, indexing, analysis **and AI inference** local | CONFLICT | Lumi inference is remote: `lumi.rs:19` `BASE_URL = "https://api.inovacc.dev/ai"`, `lumi.rs:1268-1273` `reqwest` POST; the Gemini native route `lumi.rs:1215-1221`; `kb.rs:17` `MODEL = "anthropic/medium"`; embeddings and vectors are remote, `knowledge.rs:28`, `:449` | `audit.rs` upload rows (they record what would leave) |

## §2 Local Evidence Store

| requirement | status | evidence | reusable piece |
|---|---|---|---|
| Persistent, auditable evidence repository | MISSING | Migrations `crates/index/src/lib.rs:99-315` create 19 tables, none for evidence | migration list `lib.rs:99`; `upload_rows` audit pattern `lib.rs:176-190` |
| Sources: Gmail/email, Google Chat/Meet/Calendar/Drive, Jira, Confluence | MISSING | `grep -rniIE "jira\|confluence\|atlassian\|gmail\|google ?(chat\|meet\|calendar\|drive)\|\.eml\b\|mbox\|imap" crates ui/src`: 0 hits | — |
| Source: Git repositories and hosting | PARTIAL | Commits persisted with author and times, `lib.rs:109-120`; refs `lib.rs:122`; GitHub PRs, issues and comments fetched live, read-only, never stored: `github.rs:1-4`, Lumi tools `lumi.rs:722-746` | `git` crate, `commits` table, `github.rs` |
| Source: manually imported documents, screenshots, files | PARTIAL | A dropped image goes out with one question and is never stored: `capture.rs:1-3`. Chat artifacts are persisted: `lumi_artifacts` `lib.rs:291-305` | `lumi_artifacts` + revisions |
| Content-addressable store for originals | MISSING | `grep -rnIE "blake3\|content_hash\|cas"` in `crates`: none. Closest: Git blob ids `files.blob` `lib.rs:129-134`; per-revision checksum `lib.rs:566` `artifact_checksum` | `sha2` (already an index dependency, `crates/index/Cargo.toml`) |
| SQLite for metadata and state | EXISTS | `rusqlite` 0.37 bundled `Cargo.toml:35`; WAL `lib.rs:670`; per-user file `%LOCALAPPDATA%\Sounding\index.sqlite` `lib.rs:334-343` | the `Index` type + migrations |
| Tantivy full-text | MISSING | `grep -rnI tantivy crates Cargo.toml`: 0; no `fts5` in the migrations either | — |
| Local graph of entity relationships | PARTIAL | `knowledge_graphs`, one JSON row per repository, replaced on a new HEAD: `lib.rs:149-154` (D1, "Entry, persistence") | `GraphNode`/`GraphEdge` `knowledge.rs:59-80` |
| Local semantic indexing | CONFLICT | Embeddings are created and vectors stored on `api.inovacc.dev`: `knowledge.rs:28`, `:449` ("vectors_stored": platform vector database); `lumi.rs:826-835`. A local `knowledge_embeddings` BLOB table exists, `lib.rs:155-165` | `knowledge_embeddings` table |
| Record fields: id, source locator, event and acquisition time, author/participants, project, content/ref, hash, method, entities, provenance, sensitivity, completeness | MISSING | No such record type. Pieces: ULID `agents.rs:51`; SHA-256 of sent bytes `audit.rs:140`; client-name marking `ua_ai.rs:51-52` (`SETTING_CLIENT_NAMES` `lib.rs:322`); completeness flags `truncated`/`skipped_files` `knowledge.rs:42-50` | ULID, sha2, client-names classification, truncation flags |
| Originals preserved; corrections separate | PARTIAL | Immutable checksummed revisions, a restore makes a new revision: `lib.rs:306-315`, test `lib.rs:1937` | `lumi_artifact_revisions` model |
| Deduplication | PARTIAL | Repository-level only: synergy MinHash (D1), Organizar duplicates (`dirty_hash` `lib.rs:224`). No item-level dedup | hashing approach |
| Versioning | PARTIAL | Artifact revisions `lib.rs:306`. Knowledge docs and graphs are overwritten (`PRIMARY KEY (repo_id, doc)` `lib.rs:145`; `repo_id PRIMARY KEY` `lib.rs:150`) | revisions table |
| Configurable retention | MISSING | `grep -rnIE "retention\|retain_days\|ttl"` in `crates`: only in-memory `Vec::retain` calls (`activity.rs:109`) | `settings` key/value `lib.rs:284-288` |
| Encryption at rest | MISSING | `grep -rnIE "sqlcipher\|aes\|chacha\|dpapi\|CryptProtect" crates`: 0. The index is a plain SQLite file, `lib.rs:334-343` | Credential Manager already used for keys (`lumi.rs:4-6`) |
| Controlled deletion | PARTIAL | Delete by repository with cascade, `lib.rs:1052`; no tombstone and no deletion audit | `security_events` table `lib.rs:192-196` |
| No external infrastructure | CONFLICT | Same as the §1 inference row and the semantic row above | — |

## §3 Organizational knowledge model

| requirement | status | evidence | reusable piece |
|---|---|---|---|
| Extend the existing technical model | PARTIAL | Code-structure nodes and edges only, `knowledge.rs:59-80`; the edge kinds are code relations (`extends`, `implements`, `instantiates`, `function_ref`, `knowledge.rs:34-39`) | `KnowledgeGraph` |
| Requirements, mandates, emails, meetings, decisions, Jira items, acceptance criteria, business rules | MISSING | No types; same zero-hit grep as §2 | — |
| Repositories, services, components, commits | PARTIAL | `repositories`/`commits` tables `lib.rs:101-120`; codegraph components; per-repo business domains are produced by a **remote** model, `ua_ai.rs:404` (D1) | index, codegraph, ua_ai output shape `ua_ai.rs:232` |
| Pull requests | PARTIAL | Fetched live, not stored: `lumi.rs:722`, `github.rs` | `github.rs` |
| Tests and deployments | MISSING | Only grouping of test files in the UA view, `ua_ai.rs:1344` (`TEST_GROUP`) | — |
| The relation vocabulary (originates_from … has_evidence) | MISSING | `GraphEdge` has `source`/`target`/`kind` only, `knowledge.rs:72-76`; none of the ten names exists as a business relation | edge struct |
| Inferred vs evidence-established relations kept apart | MISSING | The unique-name linker emits edges with no provenance flag, `knowledge.rs:34` (`LINKED_REFERENCES`); D1 "Risks" | — |

## §4 Temporal correlation engine

| requirement | status | evidence | reusable piece |
|---|---|---|---|
| Windows: 24 h, 7 d, 30 d, custom, project period | MISSING | No time-window query. Commit context is count-based: `lumi.rs:34` `RECENT_COMMITS = 30` | `commits.author_time`/`committer_time` `lib.rs:116-117` |
| Chronology from requirement to implementation | MISSING | No cross-source event model | `Historial` tab (commit timeline) `ui/src/App.tsx:95` |
| Event time vs acquisition time | PARTIAL | Git only: author/committer time `lib.rs:116-117` vs `repositories.scanned_at` `lib.rs:107` (per repository, not per item) | those columns |
| Historical decisions preserved, never silently replaced | MISSING | The current knowledge caches replace in place (`lib.rs:145`, `:150`); this pattern must not be reused for evidence | artifact revisions `lib.rs:306` |

## §5 Autonomous investigation through Lumi

| requirement | status | evidence | reusable piece |
|---|---|---|---|
| Evidence-driven workflow in Lumi | PARTIAL | One synchronous turn, at most 5 tool rounds: `lumi.rs:59`, `:535`. No investigation entity | tool loop, `effect.rs` gate |
| 1 identify the gap | PARTIAL | Only a final-round prompt that asks the model to "say which piece of data is missing" (`lumi.rs:535-560`); model-driven, not structured | — |
| 2 search local evidence | MISSING | Local search covers code (`repository_code_search` `lumi.rs:713`, `crates/git/src/search.rs`); `knowledge_search` is remote, `lumi.rs:834-835` | `git::search` |
| 3 choose the external application | MISSING | — | — |
| 4 structured acquisition request | MISSING | — | Motus `ExecuteArgs` `motus/src/mcp.rs:379-452` |
| 5 submit to Motus | MISSING | Sounding has no MCP client (see §1) | `motus_submit` `motus/src/mcp.rs:1530` |
| 6 monitor status | MISSING | Not in Sounding. Patterns exist: `activity.rs:48-51` (`Busy`), `organize_runs` heartbeat `lib.rs:257-271` | `motus_operation` `motus/src/mcp.rs:1518` |
| 7–8 receive, validate, persist | MISSING | — | `validate_artifact` `lib.rs:885` |
| 9–10 re-evaluate until done, cancelled, limit or blocker | MISSING | No durable investigation state. A resumable journal pattern exists: `organize_journal` PK `(dest, project, step)` `lib.rs:243-254` | journal + heartbeat |
| No repeated equivalent searches | MISSING | — | — |
| Proactive runs via "the existing local scheduling mechanism" | MISSING | `grep -rniIE "schedul\|cron\|proactive"` in `crates`, `ui/src`: only the update-trigger label `self_update.rs:74` and UA test data. The only scheduler is Motus's `motus_schedule` (`motus/src/mcp.rs:1352-1354`), which runs Motus objectives, not Lumi | — |
| Never fabricate; report failed acquisition | PARTIAL | Final-round instruction to answer "only with what the tools returned", `lumi.rs:549-556`; each send is logged with its outcome, `audit.rs:1-4` | upload rows |
| Investigation reasoning stays local | CONFLICT | Every round is `generate_raw` → `api.inovacc.dev`, `lumi.rs:1215-1221`, `:1268-1273` | — |

## §6 Jira and mandate analysis

| requirement | status | evidence | reusable piece |
|---|---|---|---|
| Requirement → epic/story coverage; unsupported stories; missing acceptance criteria and rules; contradictions; dependencies; affected repos; missing implementation/test work; undocumented decisions; risks | MISSING | Zero-hit grep from §2 (`jira\|confluence\|…`). "Affected repositories" also needs B-1 cross-repo impact, still open (D1, "Existing plans") | codegraph, synergy (similarity signal only, D1) |
| Configurable taxonomies (Jira subtask conventions) | MISSING | — | `settings` table `lib.rs:284` |
| Proposed subtasks with parent, objective, rationale, components, dependencies, acceptance, evidence, questions | MISSING | — | Organizar plan-then-apply proposal pattern `ui/src/OrganizePlan.tsx`, `crates/organize/src/plan.rs` |
| Never create or modify Jira issues automatically | EXISTS | No Jira write path (zero-hit grep). The gate has unlisted tools default to gated: `effect.rs:10-15`, `:33` | `Effect::Gated` |

## §7 Shared Motus acquisition contract

| requirement | status | evidence | reusable piece |
|---|---|---|---|
| Versioned local protocol | MISSING | Not in Sounding. Version-negotiation patterns: `bridge.rs:21-22` (MCP protocol list), `bridge.rs:200` (`"protocols": [1]`) | those patterns |
| Request fields (protocol_version … execution_limits) | MISSING | Not in Sounding. On the Motus side `motus_execute`/`motus_submit` take an objective, an agent, end conditions and a budget (`motus/src/mcp.rs:379-452`); the directive's field names are not there (open question) | Motus args |
| Response fields (request_id … completed_at) | MISSING | Not in Sounding. Motus reports carry per-step `evidence`, `motus/src/agent.rs:1128-1129` | Motus operation report |
| Status, progress, pause, resume, cancel | PARTIAL | Motus side only: `motus_operation`, `motus_cancel`; `paused` → `resume_of`, `motus/src/mcp.rs:636-639`, `motus/src/tools.rs:1513` | Motus tools |
| Reuse MCP; no competing transport | PARTIAL | Both apps speak MCP (§1). Sounding's MCP is hand-written JSON-RPC (`bridge.rs:48-60`), Motus's is `rmcp` (`motus/src/mcp.rs:14-26`). Motus also has a gRPC/TLS machine link (`motus/crates/link/src/lib.rs:1-11`), which is a different transport | Motus MCP |
| Sounding validates artifacts and owns persistence | PARTIAL | Checksum validation exists for chat artifacts only, `lib.rs:566-590`, `:885` | `validate_artifact` |
| Motus never touches Sounding's DB | EXISTS | `grep -rniI sounding motus/src motus/crates`: 0 hits | — |

## §8 Investigation interface

| requirement | status | evidence | reusable piece |
|---|---|---|---|
| Evidence explorer | MISSING | Tabs `ui/src/App.tsx:95`: Historial, Cambios, Archivos, Conocimiento, Hallazgos, Métricas, Esfuerzo | `Insights.tsx` (Hallazgos list) |
| Investigation timeline | MISSING | — | Historial tab, `Charts.tsx` (D3 columns) |
| Organizational knowledge graph | PARTIAL | Single-repo Understand Anything iframe fed by `postMessage`: `KnowledgeGraphView.tsx:282`, `:307`; `@xyflow/react` is already a dependency, `ui/package.json:22` (D1) | `KnowledgeView.tsx`, React Flow |
| Mandate-to-repository traceability; epic/story coverage | MISSING | — | `Charts.tsx` |
| Suggested technical subtasks | MISSING | — | `OrganizePlan.tsx` (review-before-apply UI) |
| Motus execution status | MISSING | — | `OrganizeProgress.tsx` (progress from index rows), `AgentSession.tsx` (live steps of an external agent) |
| Missing information and contradictions | MISSING | — | — |
| Source references and evidence inspection | PARTIAL | Follow-to-file in `AgentSession.tsx` (header); Archivos view `App.tsx:1144`; artifact reads `LumiChat.tsx:30` | those |
| Conclusions classified confirmed/inferred/contradictory/incomplete/unknown | MISSING | No such field in any UI or Rust type | — |

## §9 Security and governance

| requirement | status | evidence | reusable piece |
|---|---|---|---|
| Fully local execution | CONFLICT | `lumi.rs:19`, `:1268-1273`; `kb.rs:17`; `knowledge.rs:28`; and the binding Lumi spec names inference as a core platform profile: `specs/lumi/spec/20-platform.md:3` ("core (C0) for the credential and inference") | — |
| No corporate data, prompts, screenshots or indexes to external AI | CONFLICT | Conversation, repository summary, GitHub data and screen captures leave: `lumi.rs:1-10`, `lumi.rs:529-533` (`kinds` conversation, repository_summary, image); docs, manifests and commits leave: `kb.rs:6-8`; "no confidentiality seam… every text leaves as written": `audit.rs:6-7` | upload rows (`audit.rs`) as the measurement of what leaves |
| No telemetry to external services | PARTIAL | Update check sends component/runtime/version/OS facts to the release service, `self_update.rs:60-80`; self-check makes an unauthenticated health GET, `selfcheck.rs:4-6` | — |
| Respect permissions and policies | PARTIAL | Per-tool scope grants for agents `scopes.rs:1-8`; PIN gate `effect.rs:10-15`; client-name block on the remote UA path (D1) | scopes, PIN, client names |
| Acquired content is data, not instructions | MISSING | `grep -rniIE "untrusted\|injection" crates/app/src`: 0 hits; tool results go straight into the model contents (`lumi.rs:535-540`, kind `tool_results`) | — |
| Protect credentials and sessions | EXISTS | Credential Manager, never logged: `lumi.rs:4-6`; agent tokens stored as hashes `pairing.rs:7`, `bridge.rs:6-9` | keyring use |
| Explicit authorization before external change or communication | PARTIAL | Gated effects for writes, money and uploads, `effect.rs:10-15`; but each chat turn is sent with no per-send authorization (`lumi.rs:5-6`), and local sessions are always admitted (`effect.rs:7-9`) | `effect.rs` |

## §10 Acceptance criteria and testing

| requirement | status | evidence | reusable piece |
|---|---|---|---|
| Test harness exists | PARTIAL | Rust in-module `#[test]`s across crates (e.g. `lib.rs:1937`, `effect.rs` 10 tests); integration tests `crates/cli/tests/real_operation.rs`, `crates/organize/tests/{intake,keep,organize}_flow.rs`; UI with `node --test` (`ui/test/organize.test.ts:1-3`, 8 files); visual self-check `ui/package.json:10` → `ui/tools/selfcheck.mjs`; in-app self-check `selfcheck.rs:1-9`. Commands documented as raw cargo, `AGENTS.md:33` | `crates/organize/tests/*_flow.rs` style; `selfcheck.rs` component list |
| Runner is a Taskfile | CONFLICT | `ls` of the root: no `Taskfile.yml`; the global rule *Taskfile is the one runner* requires one before build/test | — |
| Ingestion+dedup, temporal, provenance, mandate→Jira, Jira→repo, contradictions, gap investigation, Motus integration, partial results | MISSING | No code under test (rows above) | — |
| Pause, resume, cancel; recovery after process kill | MISSING | Pattern only: heartbeat-without-finish = killed, `lib.rs:257`; journal resume `lib.rs:243-254` | Organizar journal |
| Offline operation | CONFLICT | Lumi fails without the platform: error text `lumi.rs:1281` ("No se pudo conectar con la plataforma de IA"); every Lumi turn needs `api.inovacc.dev` | non-Lumi features already work offline (index, git) |
| Unauthorized-modification and egress prevention | PARTIAL | `effect.rs` tests (10) cover the gate; no egress test (calls to the platform are by design) | `effect.rs` tests, `audit.rs` tests |
| E2E fictional Mastercard fixture | MISSING | `grep -rniIl mastercard` in sounding `crates ui/src docs` and motus `src crates tests`: 0 | `crates/organize/tests` fixture style |

## Conflicts with existing rules or code

1. **Lumi inference is remote** (§1, §5, §9). The model runs through `api.inovacc.dev`, which relays to Gemini and
   `anthropic/*` routes: `crates/app/src/lumi.rs:1-10`, `:19`, `:1215-1221`, `:1268-1273`; `crates/app/src/kb.rs:17`.
   The same `lumi::complete` is called from `ua_ai.rs:404`, `:676`, `:977`, `:1169`, `kb.rs:284` and
   `move_review.rs:117`.
2. **The binding Lumi spec makes platform inference core.** `specs/lumi/spec/20-platform.md:3` (profile "core (C0)
   for the credential and inference"). The `lumi-spec` skill says this spec rules over every host, so §9 conflicts
   with a rule, not only with the code. Its `LOCAL_ONLY` residency (`20-platform.md:333-343`) is about storage, not
   inference.
3. **Screenshots and corporate text leave the machine** (§9). `capture.rs:1-3` together with `lumi.rs:529-533`
   (image kind); `kb.rs:6-8` (docs, manifests, commit summaries); `audit.rs:6-7` (no confidentiality seam).
4. **Semantic indexing is remote** (§2, §9). `knowledge.rs:28`, `:449`; `lumi.rs:826-835`.
5. **"Local L2L" does not exist.** L2L is Lumi-to-Lumi v2, PROPOSED, a transport **through the platform** over
   HTTPS: `specs/lumi/docs/adr/0014-lumi-to-lumi-v2.md:1`, `:9-12`. Only MCP qualifies as an existing local channel.
6. **Sounding acquires screen information itself** (§1, where Motus owns acquisition): `capture.rs:1-3`.
7. **No offline Lumi** (§10): `lumi.rs:1281`.
8. **No Taskfile** (the operator's global rule vs §10 harness): the repository root has no `Taskfile.yml`; tests
   are run as raw cargo per `AGENTS.md:33`.
9. **Overwrite-in-place knowledge caches** (§4 "preserve historical decisions"): `crates/index/src/lib.rs:145`,
   `:150`. This is only a conflict if the caches are reused for evidence.
10. **Motus's own agent is also remote** (§1 "all AI inference local", Motus §9): `motus/src/agents.rs:133-135`
    allows only `anthropic/<tier>` routes; `motus/src/agent.rs:1296`. It is outside this audit's scope, but the
    end-to-end flow inherits it.

## Reusable capabilities (ranked by directive coverage)

1. **SQLite index + ordered migrations** (`crates/index/src/lib.rs:99-315`, WAL `:670`): the home for evidence
   metadata, investigation state, relations and settings (§2, §3, §4, §5, §6). Backward-compatible by appending
   migrations.
2. **Motus MCP job surface** (`motus/src/mcp.rs:1530` submit, `:1518` operation, `:1542` cancel, `paused`/`resume_of`
   `:636-639`, `:1354` schedule; loopback HTTP + bearer `motus/src/server.rs:1-3`; stdio via control pipe): the
   transport and most of the lifecycle for §5 steps 5–7 and §7. Sounding needs an MCP client for it.
3. **Lumi tool loop + effect gate** (`lumi.rs:535`, `:687-834`; `effect.rs:10-33`): the place for investigation tools
   (search evidence, request acquisition) and for gating outward acts (§5, §6, §9). Its inference backend is the conflict.
4. **Immutable checksummed revisions** (`lumi_artifact_revisions` `lib.rs:306-315`, `validate_artifact` `:885`): the
   original-plus-correction and versioning model (§2, §7 validation).
5. **Organizar journal + run heartbeat** (`lib.rs:243-271`): resume after a kill, progress shown to the window (§5
   durability, §8 status, §10 recovery).
6. **Upload rows / audit** (`audit.rs:1-7`, `upload_rows` `lib.rs:176-190`, `security_events` `:192`): audit trail
   and egress measurement (§2 auditable, §9, §10 egress tests).
7. **Knowledge graph + React Flow + UI views** (`knowledge.rs:42-80`, `KnowledgeView.tsx`, `ui/package.json:22`,
   `OrganizeProgress.tsx`, `OrganizePlan.tsx`, `AgentSession.tsx`, `Charts.tsx`, `Insights.tsx`): starting points
   for §3 and §8 (D1 "Reuse and extension points").
8. **Git reader + commits table + read-only `github.rs`** (`lib.rs:109-120`, `github.rs:1-4`): the git/hosting
   evidence source and its event times (§2, §3, §4).
9. **Credential Manager, scope grants, client-name classification** (`lumi.rs:4-6`, `scopes.rs:1-8`,
   `ua_ai.rs:51-52`): credentials and the first step toward sensitivity classification (§2, §9).
10. **Test layouts** (`crates/*/tests/*_flow.rs`, `ui/test/*.test.ts` with `node --test`, `selfcheck.rs`): the
    harness style §10 extends.

## Open questions

- **What does the operator mean by "local L2L"?** The only L2L found (spec 25 / ADR 0014) is platform-relayed and
  PROPOSED. Is it a different local protocol, or does MCP alone satisfy §1/§7?
- **Which local model runs Lumi?** §9 needs a local inference runtime. None exists in Sounding: `grep -rnwiIE "ollama|onnx|candle|gguf|llama_cpp|llama-cpp" crates Cargo.toml` gives 0 hits (an unbounded `llama` matches only the Spanish verb "Llama" in `bridge.rs`). Does the Lumi spec need an
  amendment (spec 20 C0 inference) first, and who decides it?
- **Is `api.inovacc.dev` an "external AI provider" in the sense of §9?** It is the operator's platform, but it relays
  to Gemini and Anthropic routes (`lumi.rs:20-22`, `kb.rs:17`). This audit treats it as external.
- **What happens to existing remote features** (UA domains, Conocimiento docs, embeddings, move review)? Are they
  disabled for evidence data, kept separate, or ported?
- **Motus's request fields** (`protocol_version`, `investigation_id`, `time_range`, `allowed_actions`, …) were not
  matched field by field against `ExecuteArgs`. Only `motus/src/mcp.rs:379-452` was skimmed.
- **Which Motus MCP transport** does Sounding use: loopback HTTP with a bearer token (where is the token found?) or
  `motus mcp stdio` as a child process?
- **Where is Lumi conversation history persisted?** It was not established. `agent_chat.rs` holds sessions;
  `lumi_artifacts` holds artifacts.
- **Index lock contention.** Long ingestion while the window uses the same SQLite file is untested; the
  concepts_brief flags the same risk for analysis jobs.
- **Is GitHub-via-`gh` acquisition allowed** for Sounding, given that Motus §2 forbids API substitution for its
  own acquisition? The Sounding directive is silent.
- **Self-update facts** (`self_update.rs:60-80`): are they "telemetry" under §9?
