use super::*;
use serde_json::{Value, json};

fn nobody() -> Result<Vec<Open>> {
    Ok(Vec::new())
}

struct Bench {
    root: PathBuf,
    desk: Desk,
}

impl Bench {
    fn new(tag: &str) -> Self {
        let root = std::env::temp_dir().join(format!("notary-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for d in ["repo/.git", "other", "data", "home", "temp"] {
            std::fs::create_dir_all(root.join(d)).expect("dir");
        }
        let desk = Desk {
            db: root.join("data").join("notary.sqlite"),
            data: root.join("data"),
            home: root.join("home"),
            temp: root.join("temp"),
        };
        Self { root, desk }
    }
    fn call(&self, tool: &str, input: &Value) -> Option<String> {
        let event = json!({"session_id": "s1", "cwd": self.root.join("repo"), "tool_name": tool, "tool_input": input});
        answer(&self.desk, &event.to_string(), 1_000)
            .expect("answer")
            .map(|j| {
                let v: Value = serde_json::from_str(&j).expect("json");
                assert_eq!(v["hookSpecificOutput"]["permissionDecision"], "deny");
                v["hookSpecificOutput"]["permissionDecisionReason"]
                    .as_str()
                    .expect("why")
                    .to_owned()
            })
    }
    fn write(&self, file: &str) -> Option<String> {
        self.call(
            "Write",
            &json!({"file_path": self.root.join(file), "content": "MARCA"}),
        )
    }
    fn on(&self) -> Connection {
        let conn = self.desk.open().expect("open");
        let open = || {
            Ok(vec![Open {
                name: "uno".into(),
                id: "s1".into(),
            }])
        };
        switch(&conn, open, Some("uno"), true).expect("on");
        conn
    }
    fn plan(&self) -> String {
        format!(
            "value: podrá ver X\ndemo: d\nscope: ['{}']\nwaves: [{{name: a, deliverable: b, proof: c, minutes: 30}}]\n",
            self.root.join("repo").display()
        )
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[test]
fn no_plan_no_change_then_the_corrected_plan_opens_its_folder_only() {
    let b = Bench::new("gate");
    assert_eq!(
        b.write("repo/a.rs"),
        None,
        "a session that is not governed is left alone"
    );
    let conn = b.on();
    let why = b.write("repo/a.rs").expect("refused");
    assert!(
        why.contains("--session s1") && why.contains("waves:"),
        "{why}"
    );
    assert!(b.call("Bash", &json!({"command": "git push"})).is_some());
    assert_eq!(b.call("Read", &json!({})), None);
    assert_eq!(b.write("temp/plan.yaml"), None, "its own notes");

    let gaps = submit(&conn, &b.desk, ("s1", "uno"), "value: podrá ver X\n", 1_000)
        .expect_err("gaps")
        .to_string();
    assert!(
        gaps.contains("demo:") && gaps.contains("Sigues sin plan"),
        "{gaps}"
    );
    assert!(b.write("repo/a.rs").is_some());

    submit(&conn, &b.desk, ("s1", "uno"), &b.plan(), 1_000).expect("accepted");
    assert_eq!(b.write("repo/a.rs"), None);
    assert!(
        b.write("other/a.rs")
            .expect("outside")
            .contains("fuera de las carpetas")
    );
    assert_eq!(b.call("Bash", &json!({"command": "git push"})), None);
    let run = |c: String| b.call("Bash", &json!({ "command": c }));
    let other = b
        .root
        .join("other")
        .display()
        .to_string()
        .replace('\\', "/");
    for c in [
        format!("echo x > '{other}/a.rs'"),
        format!("cd '{other}' && rm a.rs"),
        "rm ../other/a.rs".to_owned(),
    ] {
        let why = run(c.clone()).expect("outside from the terminal");
        assert!(why.contains("fuera de las carpetas"), "{c}: {why}");
    }
    for c in ["echo x > a.rs", "rm -rf target", "rm \"$SOMEWHERE/a\""] {
        assert_eq!(run(c.to_owned()), None, "{c}");
    }
    assert!(run("rm ../data/notary.sqlite".to_owned()).is_some());

    let bad = submit(&conn, &b.desk, ("s1", "uno"), "value: x\n", 1_000)
        .expect_err("bad")
        .to_string();
    assert!(bad.contains("Sigue vigente la revisión 1"), "{bad}");
    assert_eq!(
        b.write("repo/a.rs"),
        None,
        "a bad revision leaves the good one"
    );
}

#[test]
fn a_governed_session_cannot_switch_the_notary_nor_write_its_data() {
    let b = Bench::new("control");
    let conn = b.on();
    submit(&conn, &b.desk, ("s1", "uno"), &b.plan(), 1).expect("accepted");
    assert!(
        b.call("Bash", &json!({"command": "sounding notary off"}))
            .is_some()
    );
    assert!(b.write("data/notary.sqlite").is_some());
    switch(&conn, nobody, None, false).expect("off for all");
    assert_eq!(b.write("other/a.rs"), None);
}

#[test]
fn on_for_all_leaves_out_the_one_switched_off() {
    let b = Bench::new("all");
    let conn = b.on();
    switch(&conn, nobody, None, true).expect("all");
    assert!(governed(&conn, "s2").expect("s2"));
    let open = || {
        Ok(vec![Open {
            name: "dos".into(),
            id: "s2".into(),
        }])
    };
    switch(&conn, open, Some("dos"), false).expect("off");
    assert!(!governed(&conn, "s2").expect("s2") && governed(&conn, "s1").expect("s1"));
    assert!(switch(&conn, open, Some("nadie"), true).is_err());
}

#[test]
fn nothing_of_a_call_but_its_names_is_kept() {
    let b = Bench::new("names");
    let conn = b.on();
    let _ = b.write("repo/SECRETO.rs");
    let _ = b.call("Bash", &json!({"command": "curl MARCA"}));
    let said = log(&conn, "s1", 1_000).expect("log");
    assert!(said.contains("Write, negado: sin plan"), "{said}");
    drop(conn);
    for f in std::fs::read_dir(b.root.join("data"))
        .expect("dir")
        .flatten()
    {
        let bytes = std::fs::read(f.path()).expect("read");
        for mark in ["MARCA", "SECRETO"] {
            assert!(
                !bytes.windows(mark.len()).any(|w| w == mark.as_bytes()),
                "{mark} in {:?}",
                f.path()
            );
        }
    }
}

#[test]
fn an_id_open_twice_is_one_session_and_a_known_one_needs_no_list() {
    let b = Bench::new("twice");
    let conn = b.on();
    let twice = || {
        let o = || Open {
            name: "dos".into(),
            id: "s2".into(),
        };
        Ok(vec![o(), o()])
    };
    assert_eq!(session_id("s2", &conn, twice).expect("one"), "s2");
    let _ = b.call("Read", &json!({}));
    let broken = || bail!("no list");
    assert_eq!(session_id("s1", &conn, broken).expect("known"), "s1");
    assert!(session_id("s3", &conn, broken).is_err());
}

#[test]
fn a_note_that_cannot_be_written_does_not_let_a_refused_call_through() {
    let b = Bench::new("notes");
    let conn = b.on();
    conn.execute_batch(
        "CREATE TRIGGER no_notes BEFORE INSERT ON events BEGIN SELECT RAISE(ABORT, 'x'); END;",
    )
    .expect("trigger");
    assert!(b.write("repo/a.rs").is_some());
    assert!(b.root.join("data/notary-failures.log").is_file());
}

#[test]
fn an_event_it_cannot_read_is_an_error_not_a_refusal() {
    let b = Bench::new("broken");
    for e in ["", "{}", "{\"session_id\":\"s1\"}"] {
        assert!(answer(&b.desk, e, 1).is_err(), "{e}");
    }
}

#[test]
fn status_says_plan_last_run_and_who_does_not_ask() {
    let b = Bench::new("status");
    let conn = b.on();
    let open = [
        Open {
            name: "uno".into(),
            id: "s1".into(),
        },
        Open {
            name: "dos".into(),
            id: "s2".into(),
        },
    ];
    let quilate = "1970-01-01T00:10:00+00:00\tuno\tuno/x\texit=0\tcmd=task check JOBS={jobs}\n\
                   1970-01-01T00:20:00+00:00\tuno\tuno/x\texit=0\tcmd=task install:cli\n\
                   1970-01-01T00:30:00+00:00\tuno\tuno/x\texit=0\tcmd=task fmt:check\n";
    let said = status(&conn, &open, quilate, 600 + 91 * 60).expect("status");
    assert!(
        said.contains("todavía no lo consulta") && said.contains("dos: sin notario"),
        "{said}"
    );
    assert!(
        said.contains("hace 91 min, task check, salida 0; hace demasiado"),
        "{said}"
    );
    submit(&conn, &b.desk, ("s1", "uno"), &b.plan(), 600).expect("accepted");
    let _ = b.write("repo/a.rs");
    let said = status(&conn, &open, quilate, 600 + 90 * 60).expect("status");
    assert!(
        said.contains("plan: podrá ver X (revisión 1, hace 90 min, 1 ola(s))"),
        "{said}"
    );
    assert!(
        said.contains("uno: con notario\n") && !said.contains("demasiado"),
        "{said}"
    );
}

#[test]
fn health_says_who_is_governed_and_creates_nothing() {
    let b = Bench::new("health");
    assert_eq!(health_of(&b.desk.db).expect("none"), "sin encender");
    assert!(!b.desk.db.exists());
    let conn = b.on();
    assert_eq!(
        health_of(&b.desk.db).expect("one"),
        "encendido en 1 sesiones"
    );
    conn.execute("INSERT INTO governed VALUES (?1, 1)", [EVERYONE])
        .expect("everyone");
    assert_eq!(
        health_of(&b.desk.db).expect("all"),
        "encendido en todas las sesiones"
    );
    let odd = b.root.join("odd.sqlite");
    std::fs::write(&odd, "this is not a database, only a text long enough").expect("odd");
    assert!(health_of(&odd).is_err());
}
