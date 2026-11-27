//! Sounding's workspace-scoped planning project interface.

use std::path::Path;

use anyhow::{Result, bail};
use project::plan::{self, WaveState};

/// Initializes or resumes a Sounding project in a workspace.
pub fn create(
    workspace: &Path,
    artifacts_dir: Option<&Path>,
    name: &str,
    purpose: &str,
    json: bool,
) -> Result<String> {
    let manifest = artifacts_dir
        .map_or_else(
            || workspace.join("docs/taskfile-migration"),
            Path::to_path_buf,
        )
        .join("PROJECT.json");
    let existed = manifest.is_file();
    let record = plan::create_or_resume_in(workspace, artifacts_dir, name, purpose)?;
    if json {
        return Ok(serde_json::to_string_pretty(&serde_json::json!({
            "status": if existed { "resumed" } else { "created" },
            "project": record,
            "artifacts": record.artifacts_dir
        }))?);
    }
    Ok(format!(
        "proyecto {}: {}\nworkspace: {}\nartefactos: {}\n",
        if existed { "retomado" } else { "inicializado" },
        record.name,
        record.workspace.display(),
        record.artifacts_dir.display()
    ))
}

/// Shows the stored project state.
pub fn show(workspace: &Path, artifacts_dir: Option<&Path>, json: bool) -> Result<String> {
    let record = plan::read_in(workspace, artifacts_dir)?;
    if json {
        return Ok(serde_json::to_string_pretty(&record)?);
    }
    let mut output = format!(
        "{}\n{}\nwave actual: {}\n",
        record.name, record.purpose, record.current_wave
    );
    for wave in &record.waves {
        let evidence = wave
            .evidence
            .iter()
            .map(|entry| entry.path.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        output.push_str(&format!(
            "  wave {}: {}{}\n",
            wave.number,
            wave.state.as_str(),
            if evidence.is_empty() {
                String::new()
            } else {
                format!(" (evidencia: {evidence})")
            }
        ));
    }
    Ok(output)
}

/// Advances one wave and records the evidence path when that state requires it.
pub fn wave(
    workspace: &Path,
    artifacts_dir: Option<&Path>,
    number: u8,
    state: &str,
    evidence: Option<&str>,
    json: bool,
) -> Result<String> {
    let state = parse_wave_state(state)?;
    let record = plan::set_wave_in(workspace, artifacts_dir, number, state, evidence)?;
    if json {
        return Ok(serde_json::to_string_pretty(&record)?);
    }
    Ok(format!(
        "wave {number}: {} (current wave {})\n",
        state.as_str(),
        record.current_wave
    ))
}

/// Adds a workspace-relative evidence checkpoint without advancing the wave.
pub fn evidence(
    workspace: &Path,
    artifacts_dir: Option<&Path>,
    number: u8,
    path: &str,
    json: bool,
) -> Result<String> {
    let record = plan::record_evidence_in(workspace, artifacts_dir, number, path)?;
    if json {
        return Ok(serde_json::to_string_pretty(&record)?);
    }
    Ok(format!("evidencia registrada en wave {number}: {path}\n"))
}

fn parse_wave_state(value: &str) -> Result<WaveState> {
    match value.trim().to_ascii_lowercase().as_str() {
        "pending" => Ok(WaveState::Pending),
        "discovery" => Ok(WaveState::Discovery),
        "analysis" => Ok(WaveState::Analysis),
        "specification" => Ok(WaveState::Specification),
        "implementation" => Ok(WaveState::Implementation),
        "validation" => Ok(WaveState::Validation),
        "correction" => Ok(WaveState::Correction),
        "completed" => Ok(WaveState::Completed),
        other => bail!(
            "unknown wave state {other:?}; use pending, discovery, analysis, specification, implementation, validation, correction, or completed"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wave_states_are_parsed_without_accepting_unknown_values() {
        assert_eq!(
            parse_wave_state("DISCOVERY").expect("state"),
            WaveState::Discovery
        );
        assert!(parse_wave_state("done").is_err());
    }
}
