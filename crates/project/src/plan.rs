//! Workspace-scoped project state used by Sounding to plan and resume multi-wave work.

use std::fs::{self, OpenOptions};
use std::io::Write as _;
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

const PROJECT_DIR: &str = "docs/taskfile-migration";
const MANIFEST: &str = "PROJECT.json";
const WAVE_COUNT: u8 = 8;

#[derive(Debug, thiserror::Error)]
pub enum PlanError {
    #[error("project name must contain only lowercase letters, digits, and hyphens")]
    InvalidName,
    #[error("project purpose must not be empty")]
    EmptyPurpose,
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("could not read project state at {path}: {source}")]
    State {
        path: PathBuf,
        source: serde_json::Error,
    },
    #[error("project manifest has an unsupported or incomplete shape: {0}")]
    InvalidManifest(PathBuf),
    #[error("existing project at {path} has a different name, purpose, or workspace")]
    IdentityConflict { path: PathBuf },
    #[error("directory exists without Sounding project state: {0}")]
    UnrecognizedExisting(PathBuf),
    #[error("path resolves outside the selected workspace: {0}")]
    PathEscape(PathBuf),
    #[error("wave number must be between 1 and {WAVE_COUNT}, got {0}")]
    InvalidWave(u8),
    #[error("wave {number} cannot start before wave {previous} is completed")]
    WaveOrder { number: u8, previous: u8 },
    #[error("invalid wave transition: {from} -> {to}")]
    InvalidTransition { from: String, to: String },
    #[error("evidence file does not exist inside the workspace: {0}")]
    EvidenceMissing(PathBuf),
    #[error("evidence path must be relative and contain no parent traversal: {0}")]
    InvalidEvidencePath(PathBuf),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WaveState {
    Pending,
    Discovery,
    Analysis,
    Specification,
    Implementation,
    Validation,
    Correction,
    Completed,
}

impl WaveState {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Discovery => "discovery",
            Self::Analysis => "analysis",
            Self::Specification => "specification",
            Self::Implementation => "implementation",
            Self::Validation => "validation",
            Self::Correction => "correction",
            Self::Completed => "completed",
        }
    }

    fn next(self, to: Self) -> bool {
        matches!(
            (self, to),
            (Self::Pending, Self::Discovery)
                | (Self::Discovery, Self::Analysis)
                | (Self::Analysis, Self::Specification)
                | (Self::Specification, Self::Implementation)
                | (Self::Implementation, Self::Validation)
                | (Self::Validation, Self::Correction)
                | (Self::Validation, Self::Completed)
                | (Self::Correction, Self::Implementation)
        )
    }

    fn needs_evidence(self) -> bool {
        !matches!(self, Self::Pending | Self::Discovery)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Evidence {
    pub path: String,
    pub recorded_at: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wave {
    pub number: u8,
    pub state: WaveState,
    pub evidence: Vec<Evidence>,
    pub updated_at: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceProject {
    pub name: String,
    pub purpose: String,
    pub workspace: PathBuf,
    pub artifacts_dir: PathBuf,
    pub created_at: u64,
    pub updated_at: u64,
    pub current_wave: u8,
    pub waves: Vec<Wave>,
}

/// Creates a project once, or resumes a matching project without replacing its artifacts.
pub fn create_or_resume(
    workspace: &Path,
    name: &str,
    purpose: &str,
) -> Result<WorkspaceProject, PlanError> {
    create_or_resume_in(workspace, None, name, purpose)
}

/// Creates or resumes a project whose artifacts are stored in `artifacts_dir`, which must remain inside `workspace`.
pub fn create_or_resume_in(
    workspace: &Path,
    artifacts_dir: Option<&Path>,
    name: &str,
    purpose: &str,
) -> Result<WorkspaceProject, PlanError> {
    if !super::valid_name(name) {
        return Err(PlanError::InvalidName);
    }
    if purpose.trim().is_empty() {
        return Err(PlanError::EmptyPurpose);
    }
    let root = workspace.canonicalize().map_err(|source| PlanError::Io {
        path: workspace.to_path_buf(),
        source,
    })?;
    if !root.is_dir() {
        return Err(PlanError::Io {
            path: root,
            source: std::io::Error::new(
                std::io::ErrorKind::NotADirectory,
                "workspace is not a directory",
            ),
        });
    }
    let dir = resolve_project_dir(&root, artifacts_dir, true)?;
    let manifest = dir.join(MANIFEST);

    if dir.exists() {
        if !manifest.is_file() {
            return Err(PlanError::UnrecognizedExisting(dir));
        }
        let existing = read_manifest(&manifest)?;
        if existing.name != name
            || existing.purpose != purpose.trim()
            || existing.workspace != root
            || existing.artifacts_dir != dir
        {
            return Err(PlanError::IdentityConflict { path: manifest });
        }
        ensure_artifacts(&dir, &existing)?;
        return Ok(existing);
    }

    fs::create_dir(&dir).map_err(|source| PlanError::Io {
        path: dir.clone(),
        source,
    })?;
    let now = unix_seconds();
    let project = WorkspaceProject {
        name: name.to_owned(),
        purpose: purpose.trim().to_owned(),
        workspace: root,
        artifacts_dir: dir.clone(),
        created_at: now,
        updated_at: now,
        current_wave: 1,
        waves: (1..=WAVE_COUNT)
            .map(|number| Wave {
                number,
                state: WaveState::Pending,
                evidence: Vec::new(),
                updated_at: now,
            })
            .collect(),
    };
    if let Err(error) =
        write_manifest(&manifest, &project).and_then(|()| ensure_artifacts(&dir, &project))
    {
        if !manifest.exists() {
            let _ = fs::remove_dir(&dir);
        }
        return Err(error);
    }
    Ok(project)
}

/// Reads the project manifest at `workspace/docs/taskfile-migration/PROJECT.json`.
pub fn read(workspace: &Path) -> Result<WorkspaceProject, PlanError> {
    read_in(workspace, None)
}

/// Reads project state from the default or supplied in-workspace artifact directory.
pub fn read_in(
    workspace: &Path,
    artifacts_dir: Option<&Path>,
) -> Result<WorkspaceProject, PlanError> {
    let root = workspace.canonicalize().map_err(|source| PlanError::Io {
        path: workspace.to_path_buf(),
        source,
    })?;
    let dir = resolve_project_dir(&root, artifacts_dir, false)?;
    let manifest = dir.join(MANIFEST);
    let project = read_manifest(&manifest)?;
    if project.workspace != root || project.artifacts_dir != dir {
        return Err(PlanError::IdentityConflict { path: manifest });
    }
    Ok(project)
}

/// Advances one wave by one state, requiring an existing in-workspace evidence file for every state after discovery.
pub fn set_wave(
    workspace: &Path,
    number: u8,
    state: WaveState,
    evidence: Option<&str>,
) -> Result<WorkspaceProject, PlanError> {
    set_wave_in(workspace, None, number, state, evidence)
}

/// Advances a wave for a project stored in the given artifact directory.
pub fn set_wave_in(
    workspace: &Path,
    artifacts_dir: Option<&Path>,
    number: u8,
    state: WaveState,
    evidence: Option<&str>,
) -> Result<WorkspaceProject, PlanError> {
    if !(1..=WAVE_COUNT).contains(&number) {
        return Err(PlanError::InvalidWave(number));
    }
    let mut project = read_in(workspace, artifacts_dir)?;
    if number > 1 && project.waves[usize::from(number - 2)].state != WaveState::Completed {
        return Err(PlanError::WaveOrder {
            number,
            previous: number - 1,
        });
    }
    let wave = project
        .waves
        .get_mut(usize::from(number - 1))
        .ok_or(PlanError::InvalidWave(number))?;
    if !wave.state.next(state) {
        return Err(PlanError::InvalidTransition {
            from: wave.state.as_str().to_owned(),
            to: state.as_str().to_owned(),
        });
    }
    if state.needs_evidence() {
        let path = evidence.ok_or_else(|| PlanError::EvidenceMissing(PathBuf::new()))?;
        let relative = Path::new(path);
        if relative.is_absolute()
            || relative.components().any(|part| {
                matches!(
                    part,
                    Component::ParentDir | Component::RootDir | Component::Prefix(_)
                )
            })
        {
            return Err(PlanError::InvalidEvidencePath(relative.to_path_buf()));
        }
        let candidate = project.workspace.join(relative);
        let canonical = candidate
            .canonicalize()
            .map_err(|_| PlanError::EvidenceMissing(candidate.clone()))?;
        if !canonical.starts_with(&project.workspace) || !canonical.is_file() {
            return Err(PlanError::EvidenceMissing(candidate));
        }
        wave.evidence.push(Evidence {
            path: relative.to_string_lossy().into_owned(),
            recorded_at: unix_seconds(),
        });
    }
    let now = unix_seconds();
    wave.state = state;
    wave.updated_at = now;
    project.updated_at = now;
    project.current_wave = project
        .waves
        .iter()
        .find(|candidate| candidate.state != WaveState::Completed)
        .map_or(WAVE_COUNT, |candidate| candidate.number);

    let dir = project.artifacts_dir.clone();
    write_manifest(&dir.join(MANIFEST), &project)?;
    write_state(&dir.join("STATE.md"), &project)?;
    Ok(project)
}

/// Records an existing workspace-relative checkpoint without changing the wave state.
pub fn record_evidence(
    workspace: &Path,
    number: u8,
    evidence: &str,
) -> Result<WorkspaceProject, PlanError> {
    record_evidence_in(workspace, None, number, evidence)
}

/// Records evidence for a wave while leaving its state and the current wave unchanged.
pub fn record_evidence_in(
    workspace: &Path,
    artifacts_dir: Option<&Path>,
    number: u8,
    evidence: &str,
) -> Result<WorkspaceProject, PlanError> {
    if !(1..=WAVE_COUNT).contains(&number) {
        return Err(PlanError::InvalidWave(number));
    }
    let mut project = read_in(workspace, artifacts_dir)?;
    let relative = Path::new(evidence);
    if relative.as_os_str().is_empty()
        || relative.is_absolute()
        || relative.components().any(|part| {
            matches!(
                part,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return Err(PlanError::InvalidEvidencePath(relative.to_path_buf()));
    }
    let candidate = project.workspace.join(relative);
    let canonical = candidate
        .canonicalize()
        .map_err(|_| PlanError::EvidenceMissing(candidate.clone()))?;
    if !canonical.starts_with(&project.workspace) || !canonical.is_file() {
        return Err(PlanError::EvidenceMissing(candidate));
    }
    let now = unix_seconds();
    let wave = project
        .waves
        .get_mut(usize::from(number - 1))
        .ok_or(PlanError::InvalidWave(number))?;
    wave.evidence.push(Evidence {
        path: relative.to_string_lossy().into_owned(),
        recorded_at: now,
    });
    wave.updated_at = now;
    project.updated_at = now;
    let dir = project.artifacts_dir.clone();
    write_manifest(&dir.join(MANIFEST), &project)?;
    write_state(&dir.join("STATE.md"), &project)?;
    Ok(project)
}

fn resolve_project_dir(
    root: &Path,
    requested: Option<&Path>,
    create_parent: bool,
) -> Result<PathBuf, PlanError> {
    let dir = requested.map_or_else(
        || root.join(PROJECT_DIR),
        |path| {
            if path.is_absolute() {
                path.to_path_buf()
            } else {
                root.join(path)
            }
        },
    );
    if dir
        .components()
        .any(|part| matches!(part, Component::ParentDir))
    {
        return Err(PlanError::PathEscape(dir));
    }
    if dir == root {
        return Err(PlanError::PathEscape(dir));
    }
    let parent = dir
        .parent()
        .ok_or_else(|| PlanError::PathEscape(dir.clone()))?;
    let mut ancestor = parent;
    while !ancestor.exists() {
        ancestor = ancestor
            .parent()
            .ok_or_else(|| PlanError::PathEscape(dir.clone()))?;
    }
    let canonical_ancestor = ancestor.canonicalize().map_err(|source| PlanError::Io {
        path: ancestor.to_path_buf(),
        source,
    })?;
    if !canonical_ancestor.starts_with(root) {
        return Err(PlanError::PathEscape(canonical_ancestor));
    }
    if create_parent {
        fs::create_dir_all(parent).map_err(|source| PlanError::Io {
            path: parent.to_path_buf(),
            source,
        })?;
        let canonical_parent = parent.canonicalize().map_err(|source| PlanError::Io {
            path: parent.to_path_buf(),
            source,
        })?;
        if !canonical_parent.starts_with(root) {
            return Err(PlanError::PathEscape(canonical_parent));
        }
    }
    if dir.exists() {
        let canonical = dir.canonicalize().map_err(|source| PlanError::Io {
            path: dir.clone(),
            source,
        })?;
        if !canonical.starts_with(root) {
            return Err(PlanError::PathEscape(canonical));
        }
        Ok(canonical)
    } else {
        let canonical_parent = parent.canonicalize().map_err(|source| PlanError::Io {
            path: parent.to_path_buf(),
            source,
        })?;
        if !canonical_parent.starts_with(root) {
            return Err(PlanError::PathEscape(canonical_parent));
        }
        let name = dir
            .file_name()
            .ok_or_else(|| PlanError::PathEscape(dir.clone()))?;
        Ok(canonical_parent.join(name))
    }
}

fn read_manifest(path: &Path) -> Result<WorkspaceProject, PlanError> {
    let canonical = path.canonicalize().map_err(|source| PlanError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let canonical_parent = parent.canonicalize().map_err(|source| PlanError::Io {
        path: parent.to_path_buf(),
        source,
    })?;
    if !canonical.starts_with(canonical_parent) {
        return Err(PlanError::PathEscape(canonical));
    }
    let bytes = fs::read(&canonical).map_err(|source| PlanError::Io {
        path: canonical.clone(),
        source,
    })?;
    let project: WorkspaceProject =
        serde_json::from_slice(&bytes).map_err(|source| PlanError::State {
            path: path.to_path_buf(),
            source,
        })?;
    if project.waves.len() != usize::from(WAVE_COUNT)
        || project
            .waves
            .iter()
            .enumerate()
            .any(|(index, wave)| wave.number != index as u8 + 1)
    {
        return Err(PlanError::InvalidManifest(path.to_path_buf()));
    }
    Ok(project)
}

fn write_manifest(path: &Path, project: &WorkspaceProject) -> Result<(), PlanError> {
    let bytes = serde_json::to_vec_pretty(project).map_err(|source| PlanError::State {
        path: path.to_path_buf(),
        source,
    })?;
    write_atomic(path, &bytes)
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), PlanError> {
    let mut temp = path.as_os_str().to_owned();
    temp.push(format!(".tmp-{}-{}", std::process::id(), unix_millis()));
    let temp = PathBuf::from(temp);
    let result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)
            .map_err(|source| PlanError::Io {
                path: temp.clone(),
                source,
            })?;
        file.write_all(bytes).map_err(|source| PlanError::Io {
            path: temp.clone(),
            source,
        })?;
        file.sync_all().map_err(|source| PlanError::Io {
            path: temp.clone(),
            source,
        })?;
        fs::rename(&temp, path).map_err(|source| PlanError::Io {
            path: path.to_path_buf(),
            source,
        })
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

fn ensure_artifacts(dir: &Path, project: &WorkspaceProject) -> Result<(), PlanError> {
    let artifacts = [
        (
            "INVENTORY.md",
            "# Automation inventory\n\nNot yet inventoried.\n",
        ),
        (
            "DEPENDENCY_GRAPH.md",
            "# Automation dependency graph\n\nNot yet inventoried.\n",
        ),
        (
            "ARCHITECTURE.md",
            "# Taskfile architecture\n\nNot yet specified.\n",
        ),
        (
            "MIGRATION_PLAN.md",
            "# Migration plan\n\nNot yet specified.\n",
        ),
        (
            "MIGRATION_BACKLOG.md",
            "# Migration backlog\n\nNo items recorded yet.\n",
        ),
        (
            "VALIDATION_REPORT.md",
            "# Validation report\n\nNo validation evidence recorded yet.\n",
        ),
        (
            "EXCEPTIONS.md",
            "# Exceptions\n\nNo exceptions recorded yet.\n",
        ),
        (
            "FINAL_REPORT.md",
            "# Final report\n\nThe migration has not been assessed for completion.\n",
        ),
    ];
    for (name, content) in artifacts {
        let path = dir.join(name);
        if !path.exists() {
            create_new(&path, content.as_bytes())?;
        }
    }
    let state = dir.join("STATE.md");
    if !state.exists() {
        write_state(&state, project)?;
    }
    Ok(())
}

fn create_new(path: &Path, content: &[u8]) -> Result<(), PlanError> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|source| PlanError::Io {
            path: path.to_path_buf(),
            source,
        })?;
    file.write_all(content).map_err(|source| PlanError::Io {
        path: path.to_path_buf(),
        source,
    })
}

fn write_state(path: &Path, project: &WorkspaceProject) -> Result<(), PlanError> {
    let mut content = format!(
        "# Project state\n\n- Name: `{}`\n- Purpose: {}\n- Workspace: `{}`\n- Current wave: {}\n- Updated (Unix seconds): {}\n\n| Wave | State | Evidence |\n|---:|---|---|\n",
        project.name,
        project.purpose,
        project.workspace.display(),
        project.current_wave,
        project.updated_at
    );
    for wave in &project.waves {
        let evidence = wave
            .evidence
            .iter()
            .map(|item| format!("`{}`", item.path))
            .collect::<Vec<_>>()
            .join(", ");
        content.push_str(&format!(
            "| {} | {} | {} |\n",
            wave.number,
            wave.state.as_str(),
            evidence
        ));
    }
    write_atomic(path, content.as_bytes())
}

fn unix_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs())
}

fn unix_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_millis())
}
