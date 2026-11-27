# Sounding Workspace Projects Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Let Sounding initialize and resume a durable, workspace-scoped migration project and track its Waves from the CLI.

**Architecture:** Add a small project-plan domain module that stores a validated JSON manifest and required Markdown artifacts under the requested workspace. Add `sounding create project` for idempotent initialization, `sounding project show|wave` for state tracking, and `sounding project evidence` to append a checkpoint without changing Wave state. Keep GitHub, repository creation, publishing, and external services out of this workflow.

**Tech Stack:** Rust 2024, Clap, Serde/Serde JSON, filesystem, existing Cargo workspace.

**Spec:** `docs/taskfile-migration/SPECIFICATION.md` (derived from the supplied taskfile migration brief).

## Global Constraints

- Workspace paths must be explicit or resolve to `B:\platform`; all writes stay under that workspace.
- Reusing a matching project must preserve its existing artifact contents.
- A conflicting project identity or malformed state must return an error without overwriting files.
- No new repository, branch, remote, publication, or external service is created by project initialization.
- Use Windows-compatible paths and preserve process error codes.

## Review Focus

- Existing project: repeated creation resumes and leaves edited artifacts byte-for-byte unchanged.
- Path escape: a project path resolving outside the chosen workspace is refused.
- Interrupted initialization: temporary state files do not make an incomplete project look complete.
- Invalid Wave transition: rejected state changes do not alter the manifest.
- Malformed manifest: report it without resetting or overwriting it.

---

### Task 1: Project state and artifact initialization

**Files:**
- Create: `crates/project/src/plan.rs`
- Modify: `crates/project/src/lib.rs`
- Modify: `crates/project/Cargo.toml`
- Test: unit tests in `crates/project/src/plan.rs`

**Interfaces:**
- `create_or_resume(workspace: &Path, name: &str, purpose: &str) -> Result<WorkspaceProject, PlanError>`
- `read(workspace: &Path) -> Result<WorkspaceProject, PlanError>`
- `set_wave(workspace: &Path, number: u8, state: WaveState, evidence: Option<&str>) -> Result<WorkspaceProject, PlanError>`
- `record_evidence(workspace: &Path, number: u8, evidence: &str) -> Result<WorkspaceProject, PlanError>`

- [ ] Write tests for new initialization, matching resume preserving edited files, conflicting identity, invalid path/state, and valid/invalid Wave transitions.
- [ ] Run the focused tests and observe the expected missing-API failures.
- [ ] Implement atomic manifest writes and create the nine required migration artifacts only on first initialization.
- [ ] Run the focused tests and inspect the filesystem effects in a temporary workspace.

### Task 2: CLI commands and contract tests

**Files:**
- Modify: `crates/cli/src/lib.rs`
- Create: `crates/cli/src/workspace_project.rs`
- Test: CLI contract tests in `crates/cli/src/lib.rs`

**Interfaces:**
- `sounding create project --name <name> --workspace <dir> --purpose <text> [--json]`
- `sounding project show --workspace <dir> [--json]`
- `sounding project wave --workspace <dir> --number <1..8> --state <pending|discovery|analysis|specification|implementation|validation|correction|completed> [--evidence <text>]`
- `sounding project evidence --workspace <dir> --number <1..8> --file <workspace-relative-file>`

- [ ] Test Clap parsing, JSON output, path resolution, and nonzero error propagation.
- [ ] Run the focused tests and observe expected failures.
- [ ] Wire the commands to the domain module without changing existing `sounding projects` behavior.
- [ ] Run the CLI tests and inspect `sounding --help` output.

### Task 3: Sounding agent interface and real workspace use

**Files:**
- Modify: `crates/aihost/src/lib.rs`
- Modify: `crates/aihost/src/assets.rs`
- Create: `docs/taskfile-migration/SPECIFICATION.md`

- [ ] Add the new project workflow to Sounding's generated agent instructions and command catalog.
- [ ] Run the relevant agent-asset contract tests.
- [ ] Build the CLI under the repository's memory/build semaphore rules.
- [ ] Run the built CLI against `B:\platform` to initialize and record the first migration inventory.
- [ ] Capture the actual command output and inspect the new project files and Git status.

## Wave coverage

This implementation covers the task brief's persistent project bootstrap and Wave progress recording. Recursive workspace inventory and Taskfile migration remain work performed through this interface after the initial project is created; they are not silently claimed as complete here.
