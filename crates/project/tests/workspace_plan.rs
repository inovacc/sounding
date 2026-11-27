use std::fs;

use project::plan::{self, PlanError, WaveState};

fn workspace(test: &str) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!("sounding-plan-{test}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).expect("create workspace");
    path
}

#[test]
fn create_makes_migration_artifacts_and_resume_preserves_edits() {
    let root = workspace("resume");
    let project = plan::create_or_resume(
        &root,
        "platform-taskfile-standardization",
        "Migrate reusable development automation to Taskfile.",
    )
    .expect("create project");
    let inventory = root.join("docs/taskfile-migration/INVENTORY.md");
    fs::write(&inventory, "# Actual inventory\n").expect("edit inventory");

    let resumed = plan::create_or_resume(
        &root,
        "platform-taskfile-standardization",
        "Migrate reusable development automation to Taskfile.",
    )
    .expect("resume project");

    assert_eq!(project, resumed);
    assert_eq!(
        fs::read_to_string(inventory).expect("read inventory"),
        "# Actual inventory\n"
    );
    assert!(root.join("docs/taskfile-migration/STATE.md").is_file());
    let _ = fs::remove_dir_all(root);
}

#[test]
fn create_refuses_a_different_identity_without_overwriting_existing_state() {
    let root = workspace("identity");
    plan::create_or_resume(&root, "first-project", "First purpose.").expect("create project");

    let error = plan::create_or_resume(&root, "other-project", "Different purpose.")
        .expect_err("conflicting identity must fail");

    assert!(matches!(error, PlanError::IdentityConflict { .. }));
    let stored = plan::read(&root).expect("original project remains");
    assert_eq!(stored.name, "first-project");
    let _ = fs::remove_dir_all(root);
}

#[test]
fn waves_follow_the_state_machine_and_completion_requires_workspace_evidence() {
    let root = workspace("waves");
    plan::create_or_resume(&root, "wave-project", "Track one wave.").expect("create project");
    plan::set_wave(&root, 1, WaveState::Discovery, None).expect("start discovery");

    assert!(matches!(
        plan::set_wave(&root, 1, WaveState::Specification, None),
        Err(PlanError::InvalidTransition { .. })
    ));
    for (state, evidence) in [
        (WaveState::Analysis, "evidence/inventory.md"),
        (WaveState::Specification, "evidence/architecture.md"),
        (WaveState::Implementation, "evidence/implementation.md"),
        (WaveState::Validation, "evidence/validation.md"),
    ] {
        fs::create_dir_all(root.join("evidence")).expect("evidence directory");
        fs::write(root.join(evidence), state.as_str()).expect("write evidence");
        plan::set_wave(&root, 1, state, Some(evidence)).expect("advance with evidence");
    }
    assert!(matches!(
        plan::set_wave(&root, 1, WaveState::Completed, Some("missing.txt")),
        Err(PlanError::EvidenceMissing(_))
    ));
    fs::write(root.join("evidence/final.md"), "observed output\n").expect("final evidence");
    plan::set_wave(&root, 1, WaveState::Completed, Some("evidence/final.md"))
        .expect("complete with existing evidence");
    assert_eq!(
        plan::read(&root).expect("read").waves[0].state,
        WaveState::Completed
    );
    let _ = fs::remove_dir_all(root);
}

#[test]
fn evidence_can_be_appended_without_advancing_the_current_wave() {
    let root = workspace("evidence");
    let project = plan::create_or_resume(&root, "evidence-project", "Record a checkpoint.")
        .expect("create project");
    fs::write(root.join("scan.txt"), "observed command output\n").expect("evidence file");

    let updated = plan::record_evidence(&root, 1, "scan.txt").expect("record evidence");

    assert_eq!(updated.waves[0].state, WaveState::Pending);
    assert_eq!(updated.current_wave, project.current_wave);
    assert_eq!(updated.waves[0].evidence[0].path, "scan.txt");
    assert!(matches!(
        plan::record_evidence(&root, 1, "../outside.txt"),
        Err(PlanError::InvalidEvidencePath(_))
    ));
    let _ = fs::remove_dir_all(root);
}

#[test]
fn next_wave_cannot_start_before_previous_wave_has_evidence_and_is_completed() {
    let root = workspace("order");
    plan::create_or_resume(&root, "ordered-project", "Track ordered waves.")
        .expect("create project");

    let error = plan::set_wave(&root, 2, WaveState::Discovery, None)
        .expect_err("wave two must wait for wave one");

    assert!(matches!(error, PlanError::WaveOrder { .. }));
    let _ = fs::remove_dir_all(root);
}

#[test]
fn incomplete_directory_and_malformed_manifest_are_never_reset() {
    let root = workspace("incomplete");
    let project_dir = root.join("docs/taskfile-migration");
    fs::create_dir_all(&project_dir).expect("create partial project");
    fs::write(project_dir.join("INVENTORY.md"), "keep me\n").expect("partial artifact");

    let error = plan::create_or_resume(&root, "partial-project", "Purpose.")
        .expect_err("unknown directory must not be overwritten");
    assert!(matches!(error, PlanError::UnrecognizedExisting(_)));
    assert_eq!(
        fs::read_to_string(project_dir.join("INVENTORY.md")).expect("preserved"),
        "keep me\n"
    );
    let _ = fs::remove_dir_all(root);

    let root = workspace("malformed");
    let project_dir = root.join("docs/taskfile-migration");
    fs::create_dir_all(&project_dir).expect("create project folder");
    fs::write(project_dir.join("PROJECT.json"), "{").expect("write malformed state");
    assert!(plan::read(&root).is_err());
    assert_eq!(
        fs::read_to_string(project_dir.join("PROJECT.json")).expect("preserved"),
        "{"
    );
    let _ = fs::remove_dir_all(root);
}

#[test]
fn manifest_cannot_redirect_wave_writes_outside_the_selected_workspace() {
    let root = workspace("manifest-escape");
    plan::create_or_resume(&root, "safe-project", "Keep writes in scope.").expect("create project");
    let manifest = root.join("docs/taskfile-migration/PROJECT.json");
    let mut value: serde_json::Value =
        serde_json::from_slice(&fs::read(&manifest).expect("read manifest")).expect("json");
    let outside = root.join("outside");
    fs::create_dir_all(&outside).expect("outside dir");
    value["workspace"] = serde_json::Value::String(outside.to_string_lossy().into_owned());
    fs::write(&manifest, serde_json::to_vec(&value).expect("serialize")).expect("tamper state");

    assert!(plan::set_wave(&root, 1, WaveState::Discovery, None).is_err());
    assert!(
        !outside
            .join("docs/taskfile-migration/PROJECT.json")
            .exists()
    );
    let _ = fs::remove_dir_all(root);
}

#[test]
fn artifacts_can_live_in_an_in_workspace_feature_worktree() {
    let root = workspace("separate-artifacts");
    let artifacts = root.join("worktrees/docs-taskfile/docs/taskfile-migration");
    let project = plan::create_or_resume_in(
        &root,
        Some(&artifacts),
        "worktree-project",
        "Keep records in a branch worktree.",
    )
    .expect("create scoped project");

    assert_eq!(
        project.workspace,
        root.canonicalize().expect("canonical workspace")
    );
    assert_eq!(
        project.artifacts_dir,
        artifacts.canonicalize().expect("canonical artifacts")
    );
    assert!(artifacts.join("PROJECT.json").is_file());
    assert!(!root.join("docs/taskfile-migration/PROJECT.json").exists());
    assert!(matches!(
        plan::create_or_resume_in(
            &root,
            Some(&root.join("..")),
            "escaped-project",
            "Must stay in scope.",
        ),
        Err(PlanError::PathEscape(_))
    ));
    let _ = fs::remove_dir_all(root);
}
