# Platform Taskfile Standardization
<!-- rev:001 (RFC 3339) 2026-11-23T17:40:18Z -->

## Purpose

Move reusable and repetitive software development orchestration under `B:\platform` to Taskfile, while leaving native compilers, package managers, test runners, and genuine helper programs in place. Sounding tracks objectives, specifications, inventory, dependencies, Waves, evidence, and decisions; Taskfile runs reusable SDLC operations.

## Boundaries

- The migration scope is `B:\platform`; never modify files outside it.
- Discover repository boundaries and project types before classifying automation.
- Exclude third-party dependencies, generated vendor trees, caches, and unrelated personal files.
- Do not create applications or replace the existing platform architecture.
- Do not delete an existing orchestrator until an equivalent Task implementation has preserved its behavior and active consumers have moved.
- Never run destructive commands, publish, deploy, or modify external resources without authorization.

## Taskfile policy

Taskfile is the canonical entry point for reusable development operations. Keep native tools such as Cargo, Go, Docker, Node, PowerShell, compilers, test frameworks, scanners, and generators. Prefer Task's native composition and dependency features. Do not create wrappers that only call the old orchestrator. Keep per-repository Taskfiles where repositories are independently operated; centralize shared tasks only where ownership and semantics justify it. Preserve Windows behavior and cross-platform support where already required.

Classify every discovered candidate as `MIGRATE`, `RETAIN_AS_HELPER`, `RETAIN_NATIVE_REQUIREMENT`, `REMOVE`, or `NEEDS_INVESTIGATION`. Record its path, owner, invocation, purpose, dependencies, parameters, environment, inputs, outputs, consumers, side effects, security requirements, platform, proposed task name, complexity, and rationale.

## Wave state machine

Each Wave moves through `PENDING → DISCOVERY → ANALYSIS → SPECIFICATION → IMPLEMENTATION → VALIDATION → COMPLETED`. A failed validation moves to `CORRECTION`, then back to `IMPLEMENTATION`. State advances require recorded evidence. Work must resume after interruption without duplicating completed work.

## Waves and acceptance

1. **Sounding project initialization:** create or resume one project for `B:\platform`; establish workspace structure, repositories, relationships, shared libraries, tools, automation, and a migration backlog.
2. **Automation inventory:** recursively inspect all in-scope repositories and record/classify every reusable development entry point and its dependencies.
3. **Architecture and specification:** define root, repository, application, and shared Taskfile ownership; give every candidate a target and behavioral contract.
4. **Incremental implementation:** migrate in dependency order; compare observable behavior; preserve sequencing, exit codes, environment handling, and secrets; remove old orchestration only after equivalence is established.
5. **Developer and CI integration:** route relevant CI, hooks, IDE tasks, onboarding, and agent instructions through Task without inventing unused CI providers.
6. **Redundancy removal:** remove obsolete orchestration only when no active consumer relies on it; retain a migration map and documented exceptions.
7. **Governance:** add `task governance:check`, integrate it into relevant CI, and prove detection with a temporary unauthorized automation example that is then removed.
8. **Final audit:** rescan, exercise Task behavior, document validation evidence, exceptions, and blockers. The final report must state coverage and mark unverifiable claims.

## Required project artifacts

Maintain `INVENTORY.md`, `DEPENDENCY_GRAPH.md`, `ARCHITECTURE.md`, `MIGRATION_PLAN.md`, `MIGRATION_BACKLOG.md`, `VALIDATION_REPORT.md`, `EXCEPTIONS.md`, `FINAL_REPORT.md`, and `STATE.md` under `docs/taskfile-migration/`. Keep the specification and project state there too.

Use `sounding project evidence --number N --file <workspace-relative-path>` to append an existing checkpoint without advancing the Wave. Evidence must resolve to a file inside the workspace; each record stores the relative path and timestamp in `PROJECT.json` and is reflected in `STATE.md`.

## Completion bar

Completion requires every in-scope automation entry point to have a documented classification; every migratable operation to have a Task implementation preserving behavior; redundant active orchestrators to be removed or excepted; CI and agent instructions to use Task; relevant behavior to have real evidence; governance to be active; and Sounding's backlog to reflect only evidence-supported completion. A machine check is evidence about that check; it does not establish that the application or migration is correct in real use.
