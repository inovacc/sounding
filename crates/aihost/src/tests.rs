//! The conformance tests of aihost `10`, against a temporary home and a recording CLI runner. C-18 (the headers helper)
//! does not apply: the plugin declares no MCP server.

use super::*;
use std::cell::RefCell;
use std::collections::BTreeMap;

struct Recorder {
    calls: RefCell<Vec<String>>,
    present: bool,
    answer: Box<dyn Fn(&str) -> Outcome>,
}

impl Recorder {
    fn ok() -> Self {
        Self {
            calls: RefCell::new(Vec::new()),
            present: true,
            answer: Box::new(|cmd| {
                if cmd.ends_with("plugin list") {
                    Outcome::Ok(format!("{NAME}@{NAME}  enabled"))
                } else {
                    Outcome::Ok(String::new())
                }
            }),
        }
    }

    fn missing() -> Self {
        Self {
            calls: RefCell::new(Vec::new()),
            present: false,
            answer: Box::new(|_| Outcome::NotFound),
        }
    }

    fn calls(&self) -> Vec<String> {
        self.calls.borrow().clone()
    }
}

impl Cli for Recorder {
    fn run(&self, program: &str, args: &[&str]) -> Outcome {
        let cmd = format!("{program} {}", args.join(" "));
        self.calls.borrow_mut().push(cmd.clone());
        (self.answer)(&cmd)
    }

    fn on_path(&self, _: &str) -> bool {
        self.present
    }
}

fn home(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("sounding-aihost-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(d.join(".claude")).expect("mkdir");
    fs::create_dir_all(d.join(".codex")).expect("mkdir");
    d
}

/// Every file under `dir`, relative path → bytes.
fn snapshot(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(base: &Path, d: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for e in fs::read_dir(d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(base, &p, out);
            } else {
                let rel = p
                    .strip_prefix(base)
                    .unwrap_or(&p)
                    .to_string_lossy()
                    .replace('\\', "/");
                out.insert(rel, fs::read(&p).unwrap_or_default());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

#[test]
fn c1_c2_every_asset_has_a_known_kind_and_its_frontmatter() {
    for a in assets::all() {
        assert_ne!(a.kind(), Kind::Unknown, "{}", a.path);
        assert!(
            a.field("description").is_some_and(|d| !d.is_empty()),
            "{}",
            a.path
        );
        match a.kind() {
            Kind::Command => assert!(a.field("name").is_none(), "{} carries name", a.path),
            _ => assert!(a.field("name").is_some(), "{}", a.path),
        }
    }
    assert_eq!(Kind::of("docs/x.md"), Kind::Unknown);
    assert_eq!(Kind::of("skills/x/SKILL.md"), Kind::Skill);
}

#[test]
fn c3_an_unknown_field_or_an_unclosed_delimiter_fails_naming_the_asset() {
    let e = fill("skills/x/SKILL.md", "v <%.Port%>", Host::Claude).expect_err("unknown");
    assert!(
        e.to_string().contains("skills/x/SKILL.md") && e.to_string().contains(".Port"),
        "{e}"
    );
    let e = fill("commands/y.md", "v <%.Name", Host::Claude).expect_err("unclosed");
    assert!(e.to_string().contains("commands/y.md"), "{e}");
    assert_eq!(
        fill("a", "<%.Name%>@<%.Host%>", Host::Codex).expect("ok"),
        "sounding@codex"
    );
}

#[test]
fn c4_crlf_renders_as_lf_with_one_trailing_newline() {
    let set = [Asset::new(
        "commands/x.md",
        "description: x\r\n",
        "line\r\nline\r\n\r\n\r\n",
    )];
    for h in Host::ALL {
        for (p, b) in render(h, &set).expect("render") {
            if p.ends_with(".md") {
                let s = String::from_utf8(b).expect("utf8");
                assert!(!s.contains('\r'), "{p}");
                assert!(s.ends_with('\n') && !s.ends_with("\n\n"), "{p}: {s:?}");
            }
        }
    }
}

#[test]
fn c5_rendering_is_sorted_and_independent_of_the_order() {
    let set = assets::all();
    let mut rev = set.clone();
    rev.reverse();
    for h in Host::ALL {
        let a = render(h, &set).expect("render");
        assert_eq!(a, render(h, &rev).expect("render"));
        let paths: Vec<&String> = a.iter().map(|(p, _)| p).collect();
        let mut sorted = paths.clone();
        sorted.sort();
        assert_eq!(paths, sorted);
    }
}

#[test]
fn c6_c7_c17_assets_name_no_other_server_only_what_the_plugin_ships_and_no_credential() {
    let set = assets::all();
    let names: Vec<String> = set.iter().map(Asset::name).collect();
    for a in &set {
        let text = format!("{}\n{}", a.frontmatter, a.body);
        assert!(!text.contains("mcp__"), "{}", a.path);
        // every skill a command sends the person to is shipped
        for (i, _) in text.match_indices("Use the `") {
            let rest = &text[i + 9..];
            let name = &rest[..rest.find('`').unwrap_or(0)];
            assert!(names.iter().any(|n| n == name), "{} names {name}", a.path);
        }
    }
    for h in Host::ALL {
        for (p, b) in h.render().expect("render") {
            let s = String::from_utf8_lossy(&b).to_lowercase();
            for bad in ["token\":", "authorization", "bearer ", "ghp_", "sk-"] {
                assert!(!s.contains(bad), "{p} holds {bad}");
            }
        }
    }
}

#[test]
fn c8_c9_render_touches_nothing_declares_no_server_and_matches_each_layout() {
    let claude: Vec<String> = Host::Claude
        .render()
        .expect("render")
        .into_iter()
        .map(|(p, _)| p)
        .collect();
    for p in [
        ".claude-plugin/plugin.json",
        ".claude-plugin/marketplace.json",
        "hooks/hooks.json",
        "skills/sounding/SKILL.md",
        "commands/new.md",
    ] {
        assert!(claude.contains(&p.to_owned()), "{p}");
    }
    let (_, hooks) = Host::Claude
        .render()
        .expect("render")
        .into_iter()
        .find(|(p, _)| p == "hooks/hooks.json")
        .expect("hooks");
    let hooks: Value = serde_json::from_slice(&hooks).expect("json");
    let command = &hooks["hooks"]["PreToolUse"][0]["hooks"][0]["command"];
    assert_eq!(command, "sounding notary hook || true");
    let codex = Host::Codex.render().expect("render");
    let paths: Vec<&str> = codex.iter().map(|(p, _)| p.as_str()).collect();
    assert!(paths.contains(&".codex-plugin/plugin.json"));
    assert!(
        !paths.contains(&"plugin.json"),
        "a root plugin.json is not Codex's manifest"
    );
    assert!(
        paths
            .iter()
            .all(|p| p.starts_with(".codex-plugin/") || p.starts_with("skills/")),
        "{paths:?}"
    );
    for h in Host::ALL {
        let files = h.render().expect("render");
        assert!(files.iter().all(|(p, _)| !p.ends_with(".mcp.json")));
        for (p, b) in &files {
            if p.ends_with(".json") {
                let v: Value = serde_json::from_slice(b).expect("json");
                assert!(b.ends_with(b"\n"));
                if p.ends_with("plugin.json") {
                    for k in ["name", "version", "description"] {
                        assert!(v.get(k).is_some(), "{p} lacks {k}");
                    }
                }
                if p.ends_with("marketplace.json") {
                    assert_eq!(v["name"], NAME);
                    assert_eq!(v["plugins"][0]["name"], NAME);
                    assert!(v["owner"].is_object());
                }
                if p == ".codex-plugin/plugin.json" {
                    assert_eq!(v["skills"], "skills");
                    assert!(v.get("mcpServers").is_none());
                }
            }
        }
    }
}

#[test]
fn c10_codex_carries_the_command_library_whole_and_omits_the_empty_agent_library() {
    let files = Host::Codex.render().expect("render");
    let lib = files
        .iter()
        .find(|(p, _)| p == "skills/sounding-command-library/SKILL.md")
        .map(|(_, b)| String::from_utf8_lossy(b).into_owned())
        .expect("command library");
    assert!(lib.starts_with("---\nname: sounding-command-library\ndescription: "));
    for a in assets::all().iter().filter(|a| a.kind() == Kind::Command) {
        assert!(lib.contains(&format!("## {}", a.name())), "{}", a.name());
        assert!(
            lib.contains(a.body.trim_end()),
            "the full body of {}",
            a.name()
        );
    }
    assert!(!files.iter().any(|(p, _)| p.contains("agent-library")));
    // a plugin without commands has no command library
    let only_skill = [Asset::new(
        "skills/s/SKILL.md",
        "name: s\ndescription: d",
        "b",
    )];
    assert!(
        !render(Host::Codex, &only_skill)
            .expect("render")
            .iter()
            .any(|(p, _)| p.contains("library"))
    );
}

#[test]
fn c11_a_stale_owned_file_is_swept_and_a_file_beside_survives() {
    let h = home("sweep");
    let cli = Recorder::ok();
    let env = Env {
        home: h.clone(),
        cli: &cli,
    };
    install(Host::Claude, &env).expect("install");
    let t = Host::Claude.install_target(&h);
    fs::write(t.join("commands").join("old.md"), "old").expect("w");
    fs::write(t.join("harness-state.json"), "{}").expect("w");
    let r = install(Host::Claude, &env).expect("install");
    assert_eq!(r.swept, 1);
    assert!(!t.join("commands").join("old.md").exists());
    assert!(t.join("harness-state.json").exists());
    let _ = fs::remove_dir_all(h);
}

#[test]
fn c12_a_file_that_is_not_a_json_object_or_a_wrong_typed_key_stops_and_stays_byte_identical() {
    for (host, file, text) in [
        (Host::Claude, ".claude/settings.json", "[1, 2]"),
        (Host::Claude, ".claude/settings.json", "{ not json"),
        (
            Host::Claude,
            ".claude/settings.json",
            "{\"enabledPlugins\": [\"x\"]}",
        ),
        (Host::Codex, ".agents/plugins/marketplace.json", "\"x\""),
        (
            Host::Codex,
            ".agents/plugins/marketplace.json",
            "{\"plugins\": {}}",
        ),
    ] {
        let h = home("bad");
        let p: PathBuf = file.split('/').fold(h.clone(), |a, c| a.join(c));
        fs::create_dir_all(p.parent().expect("parent")).expect("mkdir");
        fs::write(&p, text).expect("w");
        let cli = Recorder::ok();
        let env = Env {
            home: h.clone(),
            cli: &cli,
        };
        let e = install(host, &env).expect_err(text);
        assert!(e.to_string().contains(&p.display().to_string()), "{e}");
        assert_eq!(fs::read_to_string(&p).expect("r"), text);
        assert!(
            !host.install_target(&h).exists(),
            "nothing written before the refusal"
        );
        assert!(cli.calls().is_empty());
        let _ = fs::remove_dir_all(h);
    }
}

#[test]
fn c13_unrelated_keys_and_entries_survive_the_patch() {
    let h = home("keep");
    fs::write(
        h.join(".claude/settings.json"),
        r#"{"theme":"dark","enabledPlugins":{"other@x":false}}"#,
    )
    .expect("w");
    fs::create_dir_all(h.join(".agents/plugins")).expect("mkdir");
    fs::write(
        h.join(".agents/plugins/marketplace.json"),
        r#"{"name":"local-codex","plugins":[{"name":"unravel"}],"extra":1}"#,
    )
    .expect("w");
    let cli = Recorder::ok();
    let env = Env {
        home: h.clone(),
        cli: &cli,
    };
    install(Host::Claude, &env).expect("claude");
    install(Host::Codex, &env).expect("codex");
    let s: Value =
        serde_json::from_str(&fs::read_to_string(h.join(".claude/settings.json")).expect("r"))
            .expect("j");
    assert_eq!(s["theme"], "dark");
    assert_eq!(s["enabledPlugins"]["other@x"], false);
    assert_eq!(s["enabledPlugins"]["sounding@sounding"], true);
    let m: Value = serde_json::from_str(
        &fs::read_to_string(h.join(".agents/plugins/marketplace.json")).expect("r"),
    )
    .expect("j");
    assert_eq!(m["extra"], 1);
    let names: Vec<&str> = m["plugins"]
        .as_array()
        .expect("a")
        .iter()
        .filter_map(|p| p["name"].as_str())
        .collect();
    assert_eq!(names, ["unravel", "sounding"]);
    let _ = fs::remove_dir_all(h);
}

#[test]
fn c14_without_the_cli_the_install_succeeds_says_not_registered_and_gives_the_commands() {
    let h = home("nocli");
    let cli = Recorder::missing();
    let env = Env {
        home: h.clone(),
        cli: &cli,
    };
    let r = install(Host::Claude, &env).expect("install");
    assert!(!r.registered);
    assert!(r.files > 0);
    assert_eq!(r.by_hand.len(), 3, "{r:#?}");
    assert!(r.by_hand[0].starts_with("claude plugin marketplace add"));
    assert!(r.by_hand[1].starts_with("claude plugin install sounding@sounding"));
    assert_eq!(r.by_hand[2], "claude plugin update sounding@sounding");
    let _ = fs::remove_dir_all(h);
}

#[test]
fn c15_installing_twice_equals_once_and_uninstalling_twice_succeeds() {
    let h = home("twice");
    let cli = Recorder::ok();
    let env = Env {
        home: h.clone(),
        cli: &cli,
    };
    for host in Host::ALL {
        install(host, &env).expect("1");
    }
    let once = snapshot(&h);
    for host in Host::ALL {
        install(host, &env).expect("2");
    }
    assert_eq!(snapshot(&h), once);
    for host in Host::ALL {
        let r = uninstall(host, &env).expect("u1");
        assert!(r.found && r.removed, "{r:#?}");
        let r = uninstall(host, &env).expect("u2");
        assert!(!r.found && !r.removed, "{r:#?}");
    }
    let _ = fs::remove_dir_all(h);
}

#[test]
fn c16_uninstall_deregisters_first_and_a_failed_step_keeps_the_tree() {
    let h = home("order");
    let cli = Recorder::ok();
    let env = Env {
        home: h.clone(),
        cli: &cli,
    };
    install(Host::Claude, &env).expect("install");
    let failing = Recorder {
        calls: RefCell::new(Vec::new()),
        present: true,
        answer: Box::new(|cmd| {
            if cmd.contains("uninstall") {
                Outcome::Failed("plugin is in use".to_owned())
            } else {
                Outcome::Ok(String::new())
            }
        }),
    };
    let env2 = Env {
        home: h.clone(),
        cli: &failing,
    };
    let r = uninstall(Host::Claude, &env2).expect("uninstall");
    assert_eq!(
        failing.calls(),
        [
            "claude plugin uninstall sounding@sounding",
            "claude plugin marketplace remove sounding"
        ]
    );
    assert!(
        !r.removed && Host::Claude.install_target(&h).exists(),
        "{r:#?}"
    );
    assert_eq!(r.by_hand, ["claude plugin uninstall sounding@sounding"]);
    let r = uninstall(Host::Claude, &env).expect("uninstall");
    assert!(r.removed);
    let s = fs::read_to_string(h.join(".claude/settings.json")).expect("r");
    assert!(!s.contains("sounding@sounding"), "{s}");
    let _ = fs::remove_dir_all(h);
}

#[test]
fn c19_c20_the_doctor_reports_each_check_takes_the_worst_and_changes_nothing() {
    let h = home("doctor");
    let cli = Recorder::ok();
    let env = Env {
        home: h.clone(),
        cli: &cli,
    };
    let before = snapshot(&h);
    let d = doctor(Host::Claude, &env);
    assert_eq!(snapshot(&h), before, "the doctor wrote");
    assert_eq!(cli.calls(), ["claude plugin list"]);
    assert_eq!(d.verdict(), Verdict::Fail);
    for what in [
        "árbol del plugin",
        "versión",
        "CLI en el PATH",
        "activado en settings.json",
        "registrado en Claude Code",
    ] {
        assert!(d.checks.iter().any(|c| c.what == what), "{what}");
    }
    install(Host::Claude, &env).expect("install");
    install(Host::Codex, &env).expect("install");
    let before = snapshot(&h);
    let calls = cli.calls().len();
    assert_eq!(doctor(Host::Claude, &env).verdict(), Verdict::Pass);
    assert_eq!(doctor(Host::Codex, &env).verdict(), Verdict::Pass);
    let _ = status(Host::Claude, &env);
    assert_eq!(snapshot(&h), before);
    assert_eq!(&cli.calls()[calls..], ["claude plugin list"]);
    // a CLI missing with the files in place is a warning, not a failure
    let gone = Recorder {
        calls: RefCell::new(Vec::new()),
        present: false,
        answer: Box::new(|_| Outcome::NotFound),
    };
    let d = doctor(
        Host::Codex,
        &Env {
            home: h.clone(),
            cli: &gone,
        },
    );
    assert_eq!(d.verdict(), Verdict::Warn, "{d:#?}");
    let _ = fs::remove_dir_all(h);
}

#[test]
fn the_package_for_codex_is_a_local_marketplace_and_the_hint_is_printed_not_run() {
    let p = Host::Codex.render_package().expect("package");
    let paths: Vec<&str> = p.iter().map(|(p, _)| p.as_str()).collect();
    assert!(paths.contains(&".agents/plugins/marketplace.json"));
    assert!(paths.contains(&"plugins/sounding/.codex-plugin/plugin.json"));
    let hint = Host::Codex.register_hint(Path::new("D:\\pkg"));
    assert_eq!(hint[1], "codex plugin add sounding@sounding-local");
}
