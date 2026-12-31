//! An old form, run in the built program: it answers what the new one answers, and says so on stderr only.

use std::process::{Command, Output};

fn sounding(db: &std::path::Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_sounding-cli"))
        .arg("--db")
        .arg(db)
        .args(args)
        .output()
        .expect("run sounding")
}

#[test]
fn an_old_form_answers_the_same_and_names_the_new_one_on_stderr() {
    let dir = std::env::temp_dir().join(format!("sounding-old-forms-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch folder");
    let db = dir.join("index.sqlite");
    for (old, new, until) in [
        (&["/repos"][..], &["repos"][..], "2027-01-24"),
        (
            &["/organize", "status"],
            &["organize", "states", "--json"],
            "2027-01-24",
        ),
        (&["states"], &["organize", "states"], "2027-01-31"),
        (&["rescan"], &["repo", "rescan"], "2027-01-31"),
    ] {
        let was = sounding(&db, old);
        let is = sounding(&db, new);
        assert_eq!(was.status.code(), is.status.code(), "{old:?}");
        assert_eq!(was.stdout, is.stdout, "{old:?}");
        let said = String::from_utf8_lossy(&was.stderr).into_owned();
        assert!(said.contains(until), "{old:?}: {said}");
        assert!(
            said.contains(&format!("«sounding {}»", new.join(" "))),
            "{old:?}: {said}"
        );
        assert!(
            !String::from_utf8_lossy(&is.stderr).contains("forma antigua"),
            "{new:?}"
        );
    }
    let _ = std::fs::remove_dir_all(dir);
}
