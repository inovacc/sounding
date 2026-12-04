# Sounding — Business Intent & Ecosystem Intelligence
<!-- rev:002 (RFC 3339) 2026-11-30T12:07:25-03:00 -->

* **Author:** Dyam Marcano
* **Date:** 2026-11-30
* **Status:** Initial Goldfish-reviewed concept; owner refinement is pending.
* **Grounding:** [B0 baseline](B0.md), [D1 current-state audit](D1.md), [EGM brainstorm review](brainstorm-review.md).

## Overview

Sounding should help a person understand how selected software repositories cooperate to provide business capabilities. It should identify likely providers and consumers from source and repository artifacts such as contracts, API clients, events, configuration and documentation, then show the evidence behind each relationship. A repository may contain several components; some relationships may remain ambiguous or unknown.

The person chooses the repositories and explicitly starts analysis. The map is reconstructed from pinned repository revisions. Source repositories remain read-only, and the analysis does not call live services, deploy systems or claim that a statically discovered path is active in production. Readers begin with business-level explanations and can inspect the underlying evidence.

Repository contents are untrusted input. Analysis uses bounded parsing and does not run repository builds, tests, binaries, CI hooks or scripts. It must defend against path escapes, prompt injection through source/docs, secret or personal-data leakage, and unbounded work.

This is an extension of Sounding's existing repository and knowledge workflows. It is not a replacement mapper: the current local source graph, consented per-repository business-domain generation, content-similarity report, index, Git reader, CodeGraph parser, React Flow dependency and MCP/CLI surfaces have distinct roles and must not be conflated. See [D1](D1.md).

## Analysis

The existing application provides a structural graph for one repository and an AI-generated business-domain view for one repository after permission. `synergy` estimates similarity of repository file contents. These are useful inputs, but none currently supplies a verified organization-level business dependency map. B-1 already calls for cross-repository feature impact, while B-35 defines a separate organization technology report; their relationship to this capability needs an explicit first-slice decision.

The Goldfish review found the central risk: static evidence can support a technical relationship without proving business intent, deployment, or runtime use. The map must show the evidence category and coverage, preserve competing interpretations, and keep “unscanned,” “unresolved,” “ambiguous,” “contradicted,” and “not found in inspected evidence” distinct. A plausible edge is not proof of live behavior.

An explicit run should make its exact scope and revisions visible before it starts. Its result should explain what was analyzed, what was skipped, what could not be resolved, and which limits applied. Analysis needs aggregate bounds across repository count, files, bytes, candidate matches, graph size and duration; one-repository limits cannot simply be multiplied across an organization. It should not hold the shared SQLite index lock through long parsing/correlation work. A completed result should be published as one validated snapshot so partial work cannot replace the last usable result.

Any model-based business interpretation raises a separate cost and data-transfer decision. Sounding currently has consented remote knowledge flows, but the master prompt does not decide whether new interpretation is local, remote or hybrid. The design must specify which data leaves the device, the user's opt-in, hard per-run budgets, privacy protections, provenance and how model output remains distinct from deterministic facts.

The scope in the owner prompt is a multi-wave product program: explicit ecosystem selection, evidence persistence, adapters/correlation, a business explorer, journeys, drift and impact analysis, recommendations, historical comparison, what-if scenarios and MCP parity. Goldfish recommends proving a smaller first user-visible slice before the full suite. The first slice itself is not yet chosen by the owner.

## Goals vs. Non-Goals

* **In-scope goals:**
  * Let the person explicitly choose a repository, selected repositories, a named organization, or an explicitly assembled cross-organization scope.
  * Identify business capabilities and likely producer/consumer relationships from repository evidence, with uncertainty and coverage visible.
  * Preserve provenance down to immutable repository revision and source location where available.
  * Offer a business-level map with reversible navigation to technical evidence, using React Flow as selected in the owner prompt and reusing Sounding's design system.
  * Support business, communication, infrastructure, risk, impact and refactoring views over shared facts.
  * Keep all analysis on demand and make the same scoped results available through the intended app, CLI and MCP surfaces.
  * Sequence delivery into independently useful waves while preserving current Sounding behavior.

* **Out-of-scope non-goals:**
  * Automatically scanning every accessible repository, continuous monitoring, commit-triggered remapping or mandatory CI integration.
  * Modifying analyzed source repositories, deploying systems, or inducing real service failures.
  * Treating static analysis as evidence of live deployment, health, traffic or runtime behavior.
  * Using a generic source-code graph, README generator, chatbot, or vector search as the whole product.
  * Exporting files/PDFs or publishing an external portal in this feature scope.
  * Adding a new graph or vector database before an audit demonstrates that current persistence cannot meet a concrete need.

## Alternatives Weighed

No alternative has been explicitly rejected by the owner during this brainstorm. The following approaches remain available for the first slice:

1. **Selected-repository evidence map first.** Correlate a user-selected set using a narrow set of inspectable technical signals, show ambiguity/unknowns, and layer business interpretation only where evidence supports it. Goldfish recommends considering this because it limits cost and gives an early check that the map answers a real question. It would defer whole-organization coverage and advanced analyses.
2. **Named-organization scan first.** Analyze repositories already admitted to one explicitly selected organization and report exact scope and coverage, including inaccessible or skipped repositories. This fits the master prompt's organization view but makes limits, access gaps and correlation cost more important before value can be judged.
3. **Full program as the first delivery.** Build scope management, canonical graph, all extractors, business explorer, journeys, recommendations, history, scenarios and MCP together. This follows the full vision but carries the highest schedule, migration and integration risk, and gives no early evidence that the core relation model is useful.

Other architecture choices remain open: local vs. remote model interpretation; a native React Flow boundary vs. extending the current embedded viewer; and the exact persistence model for immutable ecosystem snapshots. The current per-repository JSON cache is not a decision for ecosystem storage.

## Key Decisions & Staging for Next Steps

**Owner decisions already stated in the master prompt:**

* Analysis, mapping, correlation, refresh, simulation and recommendations are explicitly on demand.
* Scope is operator-selected; authentication or repository visibility alone does not grant analysis scope.
* React Flow is selected for the interactive map.
* The experience prioritizes business understanding, with technical evidence available by drill-through and a way to return to the higher-level context.
* The same canonical knowledge is intended to serve the UI, queries and MCP. MCP may return structured improvement proposals but does not authorize source mutation.
* History/time travel, journeys, drift and what-if scenarios are accepted capabilities, to be staged rather than treated as already implemented.
* Sounding observes, diagnoses, simulates and recommends; it does not alter analyzed source code, deploy, or cause real failures.

**Not yet decided:**

* First user-visible scope and question.
* First supported evidence formats and relationship types.
* Evidence-status vocabulary and the threshold between a confirmed technical link and a business interpretation.
* Local/remote model boundary, user consent, data handling and budget.
* Snapshot storage shape, retention and rollback behavior.
* UI integration boundary and how to reconcile the first slice with B-1/B-35.

Next: owner reviews this brief and chooses how to address the Goldfish objections. Only after the concept is settled should `egm-draft` write the formal design section by section, with the requested approval gates. No product implementation is authorized by this brief.
