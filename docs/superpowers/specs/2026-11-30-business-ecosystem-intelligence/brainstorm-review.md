# EGM brainstorm review
<!-- rev:001 (RFC 3339) 2026-11-30T12:05:04-03:00 -->

## Review setup

Seven fresh-context Goldfish reviews were dispatched in `BRAINSTORM` mode after the owner approved the anchored hypothesis. Each was instructed to read its installed EGM persona, the complete owner prompt, [B0](B0.md), [D1](D1.md), and relevant Sounding source. Reviewers were read-only. The work used separate contexts (`fork_turns: none`); this is evidence of transcript separation, not proof that the host injects no user or project instructions.

## Synthesized findings

### Architecture, scale and cost — Design Critic

- **Major — Aggregate analysis bounds:** Per-repository graph limits cannot be multiplied across an arbitrary organization. Define maximum repositories, files, bytes, graph items, candidate relations, duration and rendered subgraph size; show truncation and coverage.
- **Major — Persistence and contention:** The existing SQLite graph is one replaceable row per repository. Do not use it as a full ecosystem-history store without defining snapshot size, retention, atomic publication and measured index contention.
- **Major — Model cost and transfer:** Existing domain interpretation is remote and consented. The new concept does not establish which stages require a model, what leaves the device, or per-run token/input budgets. Decide that before designing interpretation APIs; any transfer needs a separate opt-in boundary and hard bounds.
- **Major — Lock duration:** Avoid holding the shared index mutex while parsing or correlating a multi-repository scope. Pin repository revisions, perform work outside long critical sections, and publish in a short transaction.
- **Major — Candidate explosion:** Cross-repository matching can become quadratic and produce many ambiguous candidates. Use bounded candidate keys, preserve ambiguity/evidence, and cap edges.
- **Nit — Graph rendering:** The current viewer is an iframe and repo-scoped. Do not assume it can render a full organization graph; use filtered or progressive expansion with explicit size limits.

### Operational visibility — Codebase Details

- **Major:** Each explicit run needs a stable run ID, selected repositories and pinned revisions, real stage transitions/durations/work counts, skipped/truncated inputs, correlation outcomes and terminal status. Keep repository contents and secrets out of diagnostics.
- **Major:** Each relation candidate needs source revision/location, extraction method/version, evidence category, resolver outcome and reason for uncertainty or rejection. Report coverage, ambiguity and unresolved counts so “not found” is not confused with “not scanned.”
- **Major:** Static code/config analysis cannot show that an endpoint is deployed, active, called in production or safely degraded. Label results as static evidence and keep runtime behavior unknown unless separately and explicitly measured.
- **Nit:** Surface per-repository parser limits and skipped-file counts in run coverage and drill-through.

### Scope and first slice — Zoom-Out Architect

- **Major:** Static evidence can support a technical link without proving its organizational purpose or production use. Keep technical facts distinct from business interpretation; uncertain business meaning must not look like confirmed intent.
- **Major:** The prompt includes journeys, impact, recommendations, history, drift, scenarios and MCP proposals. Treat these as a sequenced program; first prove that a scoped evidence map answers a recurring question.
- **Major:** Do not merge `synergy` similarity, source structure and AI-generated business interpretation into one undifferentiated relationship. Reuse the index, Git reader, CodeGraph, React Flow dependency and viewer where they fit, while preserving their different meanings.
- **Suggested first slice, not an owner decision:** Answer “What evidence connects these selected repositories, and what remains unknown?” before simulations, recommendations, history and editable scenarios.

### User understanding — Comprehension

- **Major:** Before analysis, show the exact selected repositories/revisions, indexing and access gaps, expected coverage and unresolved external dependencies; require explicit scope confirmation.
- **Major:** Explain each relation in plain language with evidence and a status that distinguishes supported fact, inference, contradiction and unknown. Preserve the reader's map position when inspecting evidence.
- **Major:** A repository can contain multiple components and business roles. Do not force one business label where evidence supports alternatives.
- **Major:** Keep the analyzed revision/time visible and distinguish source/configuration evidence from live deployment or runtime behavior.
- **Nit:** Preserve the navigation path when moving between high-level view and evidence.

### Compatibility and rollout — Implementation Readiness

- **Major:** Add an ecosystem persistence contract without reshaping existing per-repository graph records or breaking their API. Specify versioning, legacy reads and unsupported schema behavior.
- **Major:** Stable identities and snapshot/revision provenance are required to prevent stale evidence after refreshes or repository renames.
- **Major:** Publish a run only after validation; keep partial/failed work separate from the last published result. Define rollback and downgrade behavior without damaging the current index.
- **Major:** Stage UI, CLI and MCP rollout so existing consumers remain usable; do not assume all surfaces upgrade together.

### Maintainability and ownership — Structural

- **Blocker:** Separate scope/run orchestration, repository adapters, normalized facts/evidence, correlation, interpretation, snapshot publication, scenario analysis and presentation. Keep delivery to narrow slices and reuse the current index/Git reader rather than creating a parallel mapper.
- **Blocker:** Put a versioned, validated domain contract between persistence and UI/CLI/MCP. Keep storage and transport DTOs behind adapters; never promote similarity or model output to canonical fact silently.
- **Major:** Centralize run transitions, idempotency, validation, progress and atomic publication in an application-owned orchestrator.
- **Major:** Use independently testable extractors that produce a shared evidence-bearing intermediate form. Keep format-specific parsing/config resolution out of core correlation rules; preserve unsupported and ambiguous inputs.
- **Major:** Keep navigation/lens state native and independent from the vendored iframe's message format; retain the iframe only if a concrete compatibility check supports it.
- **Major:** Route UI, CLI and MCP through shared scope, run, snapshot and proposal services so authorization and read-only behavior do not drift.
- **Major:** Give immutable snapshots and what-if overlays separate identities/lifecycles; bind results to exact inputs and extractor versions.
- **Nit:** Assign ownership with B-1/B-35 before implementation to prevent duplicate dependency/report engines.

### Contradictions — Inventive Catalyst

**No false compromise detected.** The hypothesis keeps business-level navigation, evidence drill-through, explicit scope and static/on-demand analysis as compatible constraints; the review found no accepted trade-off that calls for an inventive transform.

## Isolation check

No returned review mentioned the parent-only marker used for the context-separation spot check. This does not establish isolation from filesystem state or host-injected instructions. Reviewers did cite the supplied artifacts and the existing repository directly, as requested.

## Owner decisions still open

1. What is the first user-visible slice: a selected-repository evidence map, a named-organization map, or another question from the master prompt?
2. Which initial relation types must be supported before the result is useful (for example HTTP/gRPC, events, shared contracts or business-only candidates)?
3. Which business interpretations may use a model, and what information may leave the device for that step?
4. How should the first slice reconcile with B-35's organization technology report and B-1's feature-impact work?
5. Should the first graph be a native React Flow surface or an extension of the current vendored iframe? The master prompt selects React Flow, but the integration boundary remains open.

No option in this report is marked “rejected by author.” Goldfish recommendations remain recommendations until the owner decides.
