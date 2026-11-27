use std::fs;

use cli::workspace_project;

fn workspace(test: &str) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!(
        "sounding-cli-project-{test}-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).expect("create workspace");
    path
}

#[test]
fn create_and_show_return_a_machine_readable_project_record() {
    let root = workspace("json");
    let created = workspace_project::create(
        &root,
        None,
        "platform-taskfile-standardization",
        "Migrate automation to Taskfile.",
        true,
    )
    .expect("create");
    let created: serde_json::Value = serde_json::from_str(&created).expect("create json");
    assert_eq!(
        created["project"]["name"],
        "platform-taskfile-standardization"
    );

    let shown = workspace_project::show(&root, None, true).expect("show");
    let shown: serde_json::Value = serde_json::from_str(&shown).expect("show json");
    assert_eq!(shown["current_wave"], 1);
    assert_eq!(shown["waves"].as_array().expect("waves").len(), 8);
    let _ = fs::remove_dir_all(root);
}

#[test]
fn wave_command_rejects_unknown_states_and_records_valid_checkpoints() {
    let root = workspace("wave");
    workspace_project::create(&root, None, "wave-project", "Track waves.", false).expect("create");
    assert!(workspace_project::wave(&root, None, 1, "unknown", None, false).is_err());
    workspace_project::wave(&root, None, 1, "discovery", None, false).expect("start discovery");
    let state =
        fs::read_to_string(root.join("docs/taskfile-migration/STATE.md")).expect("state artifact");
    assert!(state.contains("| 1 | discovery |"));
    let _ = fs::remove_dir_all(root);
}
