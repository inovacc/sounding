//! Read-only run on real data, off unless `SOUNDING_REAL_OPERATION=1`: a temporary index holding one folder, then
//! `plan --dest D:\repos`. Nothing is applied and nothing is written outside the temporary index.

#[test]
fn plan_london_bridge_operation_against_d_repos() {
    if std::env::var("SOUNDING_REAL_OPERATION").ok().as_deref() != Some("1") {
        eprintln!("skipped: set SOUNDING_REAL_OPERATION=1");
        return;
    }
    let source = r"B:\projects\others\My Drive_2\dell\projects\operation";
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
