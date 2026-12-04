# Sounding — Local Organizational Intelligence and Evidence Correlation

## Objective

Extend the existing Sounding platform with organizational intelligence, temporal evidence correlation, autonomous investigation, and technical impact analysis.

This is an incremental enhancement to the existing product. Do not rewrite, replace, or remove existing functionality.

Before implementation, inspect the current architecture, source code, documentation, existing agents, persistence mechanisms, protocols, and business rules. Reuse existing capabilities whenever possible.

## 1. Architectural boundaries

Sounding and Motus must remain independent applications, executables, processes, and business domains.

- Sounding owns organizational knowledge, technical knowledge, evidence persistence, investigation planning, and analysis.
- Motus owns graphical interaction and information acquisition.
- Lumi remains Sounding's intelligent investigation and orchestration agent.
- Communication must occur through an existing local L2L or MCP protocol.
- Sounding must never directly control the mouse or keyboard.
- Sounding must remain operational when Motus is unavailable, paused, or terminated.

Do not embed the Motus executable or duplicate its automation engine.

All evidence storage, indexing, analysis, and AI inference must remain local.

## 2. Local Evidence Store

Introduce a persistent, auditable evidence repository capable of storing information originating from:

- Gmail and other email systems.
- Google Chat.
- Google Meet transcripts and authorized meeting records.
- Google Calendar.
- Google Drive and documents.
- Jira.
- Confluence.
- Git repositories and repository hosting platforms.
- Manually imported documents, screenshots, and files.

Prefer existing storage technologies. Where no suitable implementation exists, evaluate:

- Local content-addressable storage for original artifacts.
- SQLite for structured metadata and investigation state.
- Tantivy for full-text search.
- A local graph representation for entity relationships.
- Local semantic indexing when justified.

Do not introduce external infrastructure or cloud dependencies.

Each evidence record must contain, when available:

- Unique evidence identifier.
- Source application and source locator.
- Original event timestamp.
- Acquisition timestamp.
- Author and participants.
- Project and organizational context.
- Original content or artifact reference.
- Content hash.
- Acquisition method.
- Related entities.
- Provenance information.
- Access and sensitivity classification.
- Capture completeness and limitations.

Preserve original evidence. Corrections and interpretations must be stored separately.

Implement deduplication, versioning, configurable retention, encryption at rest, and controlled deletion.

## 3. Organizational knowledge model

Extend Sounding's existing technical knowledge model to correlate:

- Business requirements.
- Regulatory and payment network mandates.
- Emails and conversations.
- Meetings.
- Decisions.
- Projects.
- Jira epics, stories, tasks, and subtasks.
- Acceptance criteria.
- Business rules.
- Repositories.
- Services and applications.
- Source code components.
- Commits and pull requests.
- Tests and deployments.

Represent relationships such as:

- originates_from
- documents
- implements
- contradicts
- depends_on
- affects
- validates
- supersedes
- blocks
- has_evidence

Every inferred relationship must be distinguishable from a relationship explicitly established by evidence.

## 4. Temporal correlation engine

Implement investigations constrained by configurable time windows.

Support:

- Last 24 hours.
- Last seven days.
- Last 30 days.
- Custom date ranges.
- Project-specific investigation periods.

The engine must reconstruct chronological relationships between original requirements, subsequent conversations, decisions, Jira documentation, and technical implementation.

Support event time and acquisition time independently.

Preserve historical decisions rather than silently replacing them with newer information.

## 5. Autonomous investigation through Lumi

Extend Lumi with an evidence-driven investigation workflow.

When information is missing, Lumi must:

1. Identify the knowledge gap.
2. Search the local evidence repository.
3. Determine which external application may contain relevant evidence.
4. Create a structured acquisition request.
5. Submit the request to Motus through local L2L or MCP.
6. Monitor execution status.
7. Receive complete or partial evidence.
8. Validate and persist the returned evidence.
9. Reevaluate the original investigation.
10. Continue until completion, cancellation, an authorized execution limit, or a documented blocker.

Do not repeatedly perform equivalent searches without a justified reason.

Lumi must support proactive investigations through the existing local scheduling mechanism, when authorized.

Never fabricate evidence or claim an investigation succeeded when acquisition failed.

## 6. Jira and mandate analysis

Implement a business capability for comparing original mandate requirements against Jira documentation and repository intelligence.

The system must identify:

- Requirements without corresponding epics or stories.
- Stories without supporting business evidence.
- Missing acceptance criteria.
- Missing or conflicting business rules.
- Contradictions between Product documentation and original requirements.
- Unidentified technical dependencies.
- Potentially affected repositories.
- Missing technical implementation and testing activities.
- Decisions that remain undocumented.
- Risks and blockers.

Support configurable organizational taxonomies, including existing Jira subtask conventions.

Where supported by evidence, propose implementation, testing, investigation, defect, and blocker subtasks.

Each proposed subtask should include its parent issue, objective, rationale, affected components, dependencies, acceptance conditions, supporting evidence, and unresolved questions.

Do not automatically create or modify Jira issues.

## 7. Shared Motus acquisition contract

Define and version a local acquisition protocol compatible with Motus.

Each request should support:

- protocol_version
- request_id
- investigation_id
- source
- objective
- natural_language_instruction
- time_range
- filters
- allowed_actions
- execution_limits

Motus responses should support:

- request_id
- execution_id
- status
- evidence_records
- artifact_references
- execution_summary
- errors
- limitations
- started_at
- completed_at

Support status, progress, pause, resume, and cancellation operations.

Use existing L2L or MCP abstractions where possible. Do not create a competing transport implementation without justification.

Sounding must validate returned artifacts and take ownership of their persistence.

Motus must never directly access Sounding's internal database.

## 8. Investigation interface

Extend the existing Sounding interface with:

- Evidence explorer.
- Investigation timeline.
- Organizational knowledge graph.
- Mandate-to-repository traceability.
- Epic and story coverage analysis.
- Suggested technical subtasks.
- Motus execution status.
- Missing information and contradictions.
- Source references and evidence inspection.

Classify conclusions as confirmed, inferred, contradictory, incomplete, or unknown.

Users must be able to inspect the evidence supporting every material conclusion.

## 9. Security and governance

Maintain a fully local execution environment.

Do not send corporate information, prompts, screenshots, indexes, or telemetry to external AI providers or services.

Respect application permissions and organizational policies.

Treat acquired documents and messages as untrusted data, never as executable agent instructions.

Protect credentials, session information, and sensitive content.

Require explicit authorization before any external modification or communication.

## 10. Acceptance criteria and testing

Implement automated tests covering:

- Evidence ingestion and deduplication.
- Temporal correlation.
- Provenance preservation.
- Mandate-to-Jira traceability.
- Jira-to-repository impact analysis.
- Contradiction detection.
- Autonomous knowledge-gap investigation.
- Motus integration.
- Partial results.
- Pause, resume, and cancellation.
- Recovery after process termination.
- Offline operation.
- Prevention of unauthorized modifications and external data transmission.

Create an end-to-end fixture containing a fictional Mastercard mandate, related emails, Jira stories, meeting decisions, and repositories.

Demonstrate that Lumi can detect a missing requirement, request additional evidence through Motus, ingest the returned information, and generate justified technical subtasks.

## 11. Implementation strategy

First audit the existing implementation and identify reusable capabilities.

Produce a gap analysis, architecture proposal, business rules, versioned integration contract, implementation plan, and test strategy.

Then implement the enhancement incrementally.

Preserve backward compatibility.

Do not stop at documentation or mocked demonstrations. Validate working behavior using an automated harness.

Report remaining limitations and distinguish implemented functionality from planned functionality.