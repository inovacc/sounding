# Code Intelligence: discovery and delivery plan
<!-- rev:001 (RFC 3339) 2026-11-24T12:20:17Z -->

This document reconciles the operator's `Sounding — Code Intelligence, Impact Analysis and Optimization Engine` directive with the Sounding implementation observed on 2026-11-24. It is the working master plan for Waves 0–13. It does not claim that proposed capabilities have been implemented.

## Current execution state

| Work | State | Evidence / next action |
|---|---|---|
| Wave 0 discovery | Awaiting operator review | Evidence and the first acceptance contract are recorded below. The operator's directive says the exit condition is validated discovery and an architectural plan; this document has not been reviewed by the operator yet. |
| First running path | Existing repository listing exercised | The installed `sounding repos` command returned the indexed repositories, including the Storytold repositories under `D:\repos\storytold`. It lists repository, branch, commit and file counts, not framework evidence or a reusable report. |
| Wave 1: organization technology report | Blocked before implementation | `sounding feature code-intelligence-report --repo inovacc/sounding --kind feat --check` refused because three worktrees are already open: `inovacc_sounding_taskfile-project`, `sounding-lumi-chat`, `sounding-organize`; the configured maximum is three. The Sounding one-door worktree rule prevents bypassing this with a manual branch/worktree. Re-run the check after an existing worktree is properly finished. |
| Sounding desktop | Process present | Windows process PID 3464 is running `C:\Users\dyamm\AppData\Local\Sounding\cargo\bin\sounding.exe`. Process presence is not evidence that the requested report capability exists. |

The checkout at `B:\platform\inovacc\sounding` was already dirty before this plan was added (`Cargo.lock`, `README.md`, app, CLI, project and UI files). Those changes are outside this plan and must be preserved. No source code was changed for Code Intelligence in this discovery pass. No tests or builds were run.

## Wave 0 evidence snapshot

### Architecture and existing capabilities

| Area | Observed implementation | Limit / implication |
|---|---|---|
| Workspace | Cargo workspace with domain, git, index, organize, project, synergy, aihost, cli and app crates (`Cargo.toml:1-4`). Shared `complexity` and `codegraph` crates are already wired (`Cargo.toml:23,45-47`). | Extend these before adding another parser, graph store, or complexity implementation. |
| Repository index | SQLite stores repositories, files, commit data, and per-repository knowledge graphs (`crates/index/src/lib.rs:29,57,77,83,95,692,862,877,1069,1088`). | The live CLI listing exercised here exposes indexed metadata, not an organization technology report. |
| Code graph | `crates/app/src/knowledge.rs:82` parses repository files and caches the graph by repository and HEAD (`:272-292`). It uses the shared CodeGraph kernel. | Local graph is scoped to one repo/HEAD; cross-file links are a unique-name heuristic. The documented caps are 10,000 files, 1 MiB per file, 128 MiB total and 250,000 graph items (`:20-30`). Partial or skipped inputs must remain visible. |
| Parser coverage | `shared/codegraph/README.md` and `docs/KNOWLEDGE.md:8` describe tree-sitter-based extraction across 20 language families, declarations and within-file edges. | Cross-file resolution, framework synthesis and a general graph store are explicitly not ported. Do not overstate semantic completeness. |
| Similarity | `crates/synergy/src/lib.rs:1-19,200` compares repository blob-id MinHash fingerprints (128 slots; approximate similarity). | Repository-level similarity estimate is not function-level, behavioral, or semantic duplicate proof. Existing copy grouping in Organize is history/origin-based (`crates/organize/src/group.rs:100-147`), not duplicate-code detection. |
| Complexity and effort | `crates/app/src/effort.rs:8,122,143` computes single-repository hotspots/complexity impact and uses the shared complexity crate. | It is not cross-repository dependency propagation or graph blast radius. B-1 already tracks a partial cross-repository feature-impact path and must be incorporated, not silently replaced. |
| CLI / Lumi | CLI commands are declared in `crates/cli/src/lib.rs:37-404,905`; Lumi tools are declared in `crates/app/src/lumi.rs:608-821`; the MCP bridge routes to the local Sounding process (`crates/app/src/bridge.rs:1-7`). | There is no generic Code Intelligence report command in the inspected command surface. Lumi's tool surface is not equivalent to the full CLI. The separate Lumi app-discovery specification remains proposed and does not create this implementation. |
| Existing constraints | `docs/KNOWLEDGE.md:16-23,33-45` describes per-repository views, AI layers, source transfer consent, vector storage and live-service prerequisites. `docs/ISSUES.md:12,14,20-21` records search, Lumi, external-data and imported-tool limitations. | New analysis must keep local deterministic evidence separate from remote AI/vector features and their authorization gates. |

### Live input exercised

The installed `sounding repos` command was run against the user's current local index. Its output included 80 entries under `D:\repos\storytold`, including a repository named `egui`, alongside `designcraft`, `vectorcraft`, and the other indexed repositories. It also included the existing Inovacc repositories under `B:\platform`.

This is an index inventory, not an answer to “does Storytold use GPUI, egui, or Tauri?” A repository name is not sufficient evidence of what an organization uses, and the CLI output did not inspect manifests or source declarations. No technology conclusion or generated report is claimed here. The external Storytold repositories remain under `D:\repos`; this initiative does not move them into `B:\platform`.

The live execution establishes that the current installed CLI can enumerate this indexed input. It does not establish that the modified source checkout builds, that the desktop UI was interacted with during this turn, or that any new report path exists.

### Reuse decisions for the initial design

1. Use the existing repository index, Git reader, per-repository codegraph, shared complexity engine, and current structured CLI/Lumi boundaries.
2. Preserve source repositories as read-only inputs. Index/report writes stay in Sounding's index or explicit report destination.
3. Keep the first report deterministic and local: inspect indexed HEAD snapshots and explicit project metadata/manifests; cite each finding with repository, commit, path, and line or manifest key. Do not upload source or require embeddings.
4. Represent coverage explicitly: indexed repositories, analyzed repositories, excluded/unreadable repositories, snapshot identity, detectors invoked, evidence count, and limits. Unknown is a valid result.
5. Treat framework detection as evidence-ranked candidates, not definitive usage inferred from repository names. Distinguish a dependency declaration, import/use evidence, config evidence, and documentation mention.
6. Do not add an independent graph database or duplicate parser in Wave 1. Revisit only if a documented capability cannot be represented by the existing index and codegraph without compromising isolation or evidence quality.

## First vertical slice: organization technology report

The first user-facing capability is a reproducible report over repositories already indexed for one organization. It addresses the concrete query: “Does Storytold use GPUI, egui, or Tauri?” The first implementation must answer from local indexed snapshots and show evidence rather than returning a bare model-generated assertion.

### Proposed invocation and output contract

The invocation name and exact CLI syntax are pending implementation. Do not advertise a slash command or Lumi tool until it is registered and exercised. The report contract is:

- **Input:** organization/owner selector; optional technology set; optional snapshot policy (default indexed HEAD).
- **Scope:** only local repositories belonging to that explicitly selected organization and already admitted to the Sounding index. No implicit network clone, fetch, or cross-organization expansion.
- **Per-repository result:** `detected`, `not detected in inspected evidence`, `unknown`, `unreadable`, or `not indexed`; technologies are independently classified.
- **Evidence:** repository identity, HEAD commit, path and line/key where available, detection class, detector/version, and short evidence excerpt or stable digest.
- **Coverage:** total indexed, attempted, analyzed, partial, skipped, and failed repository counts, with reasons. A partial scan never becomes a complete negative claim.
- **Reproducibility:** record query, detector set/version, index snapshot/HEAD identities and generation time; deterministic ordering and stable machine-readable form.
- **Privacy and effects:** read-only repository access; local processing by default; no source upload; no repository writes; no report publication without a separate explicit destination/action.
- **Human-readable answer:** summarize findings and gaps, link each claim to evidence, and state when the evidence cannot answer framework usage.

The first detector should start with explicit project manifests and configuration files, then add source import/use evidence only when the parser can provide source locations. Documentation-only mentions must be labeled as such. The initial detector set must be narrow and declared; this plan does not assume that package names or directory names prove runtime use.

## Gap analysis against the supplied directive

Status means present in the inspected implementation, not that the proposed initiative is complete.

| Capability requested | Initial status | Evidence / work boundary |
|---|---|---|
| Universal discovery and indexing | Partial | `sounding scan` indexes Git repositories and files; no evidence yet of the requested package/module/config/spec entity coverage or incremental change coverage for all inputs. Inventory actual persisted fields before expanding schema. |
| Stable language adapter contract | Partial | `shared/codegraph` parses a documented set of language families. The supplied directive's adapter contract and broader entity coverage are not established by that fact alone. |
| Persistent, evidence-bearing knowledge graph | Partial | Per-repository graph cached by HEAD exists. Rich typed cross-repository edges, provenance classifications, graph integrity contracts and general traversal remain to be designed. |
| Feature intelligence registry | Missing in inspected surfaces | No feature-level registry was found in the inspected index, app, CLI and knowledge docs. Verify across the full workspace before implementation. |
| Similarity and duplicate logic | Partial | Repo-level MinHash and project-copy grouping exist; structural/function/behavioral and cross-language duplicate evidence remain absent. |
| Direct, reverse and transitive dependencies | Partial | Some per-file graph edges and file dependency derivation exist. No general, verified, cross-repository dependency/path model was found in inspected surfaces. |
| Predicted and actual blast radius | Missing/partial | Single-repository complexity impact exists; B-1 requests cross-repository impact and remains open. A graph-propagated prediction/post-change comparison is not established. |
| Optimization intelligence | Missing in inspected surfaces | Existing hotspot/complexity estimates are not profiling-backed optimization baselines, proposal measurements or behavior-preserving comparisons. |
| Architecture, contracts, security and semantic diff | Partial/unknown | Related source and issue surfaces exist, but a unified evidence contract or lifecycle gate was not established. Needs scoped audit before implementation. |
| Test impact and regression intelligence | Missing in inspected surfaces | No test-to-code dependency mapping or impact planner was found in the inspected app/index/CLI surfaces. |
| Feature history and specification traceability | Partial/unknown | Git history is indexed; no evidence yet of a registry linking features to specs, tests, owners and lineage. |
| Cross-repository and agent intelligence | Partial | Repository-level synergy and Lumi tools exist; they do not establish graph edges, multi-agent conflict detection or complete org access controls. |
| CLI, MCP, API and lifecycle integration | Partial | CLI and local MCP/Lumi routing exist. No Code Intelligence report operation or mandatory analysis gate is registered. |
| Performance, reliability, continuous feedback | Unknown | No baseline was measured in this read-only discovery pass. Define representative fixtures and resource objectives before performance claims. |

“Missing in inspected surfaces” is intentionally scoped: it is not a proof that no related helper exists anywhere in the workspace. Wave 1 implementation must re-run targeted searches and inspect the selected integration files before adding behavior.

## Initial backlog and dependencies

| ID | Wave | Task | Depends on | Acceptance contract | State |
|---|---:|---|---|---|---|
| CI-0 | 0 | Reconcile supplied initiative with Sounding architecture; inventory reuse, constraints, gaps and current live input. | None | Evidence references point to inspected files or captured command output; proposed capabilities are not presented as delivered. | Awaiting operator review |
| CI-1 | 1 | Implement an organization technology report over indexed HEAD snapshots, beginning with Storytold and GPUI/egui/Tauri evidence. | CI-0; an available Sounding feature worktree | Deterministic structured output; per-repository evidence and completeness; unknown/partial states; local-only read path; no repo writes. Exercise the report against actual indexed repos before presenting output. | Blocked: feature worktree capacity |
| CI-2 | 1, 11 | Expose the report through CLI, then Lumi/MCP using the existing native operation path and authorization boundary. | CI-1; Lumi loopback discovery spec implementation for discovery exposure | CLI and Lumi return the same structured report; audit shows discovery separately from report execution; no arbitrary shell/CLI passthrough. | Pending |
| CI-3 | 1 | Define versioned entity, location, snapshot, evidence, confidence and coverage contracts shared by analyzers. | CI-0; inventory schema in selected worktree | Contracts distinguish static, runtime-observed, inferred, stale and unknown relationships; snapshot identity is mandatory. | Pending |
| CI-4 | 1 | Audit existing index and codegraph before extending symbol/config/spec persistence or parser adapters. | CI-0, CI-3 | A reuse/extension decision identifies each existing table/API and the exact uncovered entity before schema changes. | Pending |
| CI-5 | 2 | Add typed graph relations, provenance, validation and forward/reverse/transitive traversal using existing persistence where suitable. | CI-3, CI-4 | Known fixture relationships return evidence and preserve unresolved/ambiguous results as unknown. | Pending |
| CI-6 | 3 | Extend similarity from repo fingerprints to deterministic structural candidates and reuse reports. | CI-3, CI-4 | Labeled corpus reports precision/recall; estimates remain distinct from equivalence claims. | Pending |
| CI-7 | 4–5 | Add dependency paths, change prediction, feature impact and post-change comparison; consume B-1 rather than duplicate it. | CI-3, CI-5; B-1 audit | Direct/reverse/transitive paths include evidence, confidence and bounded scope; prediction and observed change are separately reported. | Pending |
| CI-8 | 6–8 | Add profiling-backed optimization, architecture/security/contract and test-impact adapters by composing mature tools. | CI-3–CI-5; each adapter's authority and data policy | Every finding identifies tool/version, input snapshot, evidence and measured vs inferred status; policies authorize execution. | Pending |
| CI-9 | 9–10 | Add feature registry, history/spec traceability, cross-repository and agent/worktree relations. | CI-3, CI-5–CI-8 | Each feature claim links source/spec/tests and owning repo; organization boundaries apply to every query. | Pending |
| CI-10 | 11–13 | Integrate lifecycle gates and recovery, then set scale/reliability and freshness objectives with operational feedback. | CI-1–CI-9; approved execution policy | Mandatory checks are scope-aware; interrupted runs resume safely; freshness and analyzer regressions are observable. | Pending |

Existing backlog B-1 already covers cross-repository feature simulation, complexity impact and effort. It remains the source record and first consumer of dependency/blast-radius capabilities. B-17 covers dependency scanning and should be coordinated with CI-7/CI-8 rather than implemented as a competing dependency analyzer. Existing B-9/B-10/B-11 and I-13 describe semantic/vector services and their authorization/data-transfer prerequisites; the local-first report does not depend on those services.

## Wave ordering and gates

The supplied W0–W13 sequence remains the umbrella ordering. The following dependency edges constrain execution:

```text
CI-0 → CI-3 → CI-4 → CI-5 → CI-7 → CI-9 → CI-10
             ↘ CI-1 → CI-2
              ↘ CI-6
               ↘ CI-8
```

Waves 2–10 must not be started as broad parallel implementation before CI-3/CI-4 establish shared evidence and index extension points. The technology report is the first narrow vertical slice because it serves a real indexed organization question and forces scope, evidence, coverage and unknown-state behavior through the app-facing surface.

## Acceptance and evidence rules

For every report and graph answer:

1. Identify the exact repository and commit/worktree snapshot analyzed.
2. Attach evidence locations and detector provenance to each positive claim.
3. Include the complete attempted scope and every partial, skipped, unreadable or excluded input.
4. Separate verified source/config evidence from inference and documentation mentions.
5. Return an explicit unknown when the detector cannot resolve a claim; never treat absent indexed evidence as proof of absence.
6. Make repeated runs on the same snapshot and detector version deterministically ordered and semantically identical.
7. Keep repository reads read-only, preserve organization authorization, and record any non-local data flow before it can occur.
8. Keep analysis, proposal, authorization, execution and post-change observation as distinct states.

## Immediate next action

Re-run `sounding feature code-intelligence-report --repo inovacc/sounding --kind feat --check` after one of the three existing feature worktrees is closed through Sounding's normal finish flow. Then implement CI-1 in that worktree, exercise it against the indexed Storytold organization, and only after observing the real report expose it through CLI/Lumi. Until then CI-1 is blocked and no framework answer is claimed.
