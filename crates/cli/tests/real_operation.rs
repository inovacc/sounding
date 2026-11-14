//! Read-only run on real data, off unless `SOUNDING_REAL_OPERATION=1`: a temporary index holding one folder, then
//! `plan --dest D:\repos`. Nothing is applied and nothing is written outside the temporary index.

#[test]
fn plan_one_real_folder_against_d_repos() {
    if std::env::var("SOUNDING_REAL_OPERATION").ok().as_deref() != Some("1") {
        eprintln!("skipped: set SOUNDING_REAL_OPERATION=1");
        return;
    }
    // the folder comes from the person running it, never from this file (operator, 2026-11-14)
    let Ok(source) = std::env::var("SOUNDING_REAL_OPERATION_SOURCE") else {
        eprintln!("skipped: set SOUNDING_REAL_OPERATION_SOURCE to the folder to plan");
        return;
    };
    let source = source.as_str();
    let dest = r"D:\repos";
    let db = std::env::temp_dir().join(format!(
        "sounding-real-operation-{}.sqlite",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&db);
    let db_s = db.to_string_lossy().into_owned();
    let scan = cli::run(["sounding", "--db", db_s.as_str(), "scan", source]);
    assert_eq!(scan, 0, "scan");
    let plan = cli::run(["sounding", "--db", db_s.as_str(), "plan", "--dest", dest]);
    assert_eq!(plan, 0, "plan");
    let _ = std::fs::remove_file(&db);
}
