//! The call itself: this program, under the name `gh.exe`, runs the original exactly as typed and notes the call.
//!
//! Each call is one JSON line in `passthrough.jsonl` (beside the index): which tool, which verb, which flag NAMES, who
//! called, the exit code and the time. That list is what Sounding still has to do itself before a tool can be
//! retired. An argument's value is never written: a commit message, a URL with a token or a `gh secret set` body must
//! not reach the notes.
//!
//! This path never opens the index and never parses the tool's arguments: they belong to the tool.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ffi::OsString;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::Path;
use std::process::Command;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context as _, Result};

/// The environment variable that counts how many passthroughs deep this process runs.
const DEPTH_VAR: &str = "SOUNDING_PASSTHROUGH_DEPTH";
/// A call that finds itself this deep refuses to run: a copy that points at itself would otherwise loop.
const MAX_DEPTH: u32 = 8;
/// How many ancestors the log keeps.
const CALLERS: usize = 4;
/// How many flag names one line keeps.
const MAX_FLAGS: usize = 16;

/// What a call is, with no value in it.
#[derive(Debug, PartialEq, Eq)]
struct Classified {
    verb: String,
    flags: Vec<String>,
}

/// git's global options that take the next argument as their value.
const GIT_VALUE_OPTS: &[&str] = &[
    "-C",
    "-c",
    "--git-dir",
    "--work-tree",
    "--namespace",
    "--super-prefix",
    "--config-env",
];
/// gh's options that take the next argument as their value, wherever they stand.
const GH_VALUE_OPTS: &[&str] = &["-R", "--repo", "--hostname"];
/// gh's command groups: only these have a second word that is a subcommand (`pr create`); in any other command the
/// second word is a value (`api repos/x/y`, `browse main`).
const GH_GROUPS: &[&str] = &[
    "pr",
    "issue",
    "repo",
    "run",
    "workflow",
    "release",
    "gist",
    "secret",
    "variable",
    "label",
    "cache",
    "codespace",
    "project",
    "ruleset",
    "ssh-key",
    "gpg-key",
    "auth",
    "config",
    "extension",
    "alias",
    "org",
    "search",
    "attestation",
];

/// A word that can be a verb: letters, digits, `-`, `_`, at most 40; anything else could carry a value.
fn is_word(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 40
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// A flag's name, or `None` when the token is not safely a name: `--body=x` gives `--body`, and a single dash gives
/// its first letter only, because what follows it can be the value (`-bsecret`).
fn flag_name(t: &str) -> Option<String> {
    if let Some(long) = t.strip_prefix("--") {
        let name = long.split_once('=').map_or(long, |(n, _)| n);
        let ok = is_word(name) && name.starts_with(|c: char| c.is_ascii_alphanumeric());
        return ok.then(|| format!("--{name}"));
    }
    let letter = t.strip_prefix('-')?.chars().next()?;
    letter.is_ascii_alphanumeric().then(|| format!("-{letter}"))
}

fn push_flag(flags: &mut Vec<String>, t: &str) {
    if flags.len() < MAX_FLAGS
        && let Some(n) = flag_name(t)
        && !flags.contains(&n)
    {
        flags.push(n);
    }
}

fn word_or_unknown(s: &str) -> String {
    if is_word(s) {
        s.to_owned()
    } else {
        "?".to_owned()
    }
}

/// The verb and flag names of a call to `tool` (`git` or `gh`), from its arguments exactly as typed.
fn classify(tool: &str, args: &[OsString]) -> Classified {
    let toks: Vec<String> = args
        .iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    if tool == "gh" {
        classify_gh(&toks)
    } else {
        classify_git(&toks)
    }
}

fn classify_git(toks: &[String]) -> Classified {
    let mut flags = Vec::new();
    let mut i = 0;
    let mut verb = None;
    while i < toks.len() {
        let t = toks[i].as_str();
        if t == "--" {
            break;
        }
        if !t.starts_with('-') || t == "-" {
            verb = Some(i);
            break;
        }
        if GIT_VALUE_OPTS.contains(&t) {
            // the next argument is this option's value (`-c user.name=x`, `-C path`): never read
            i = i.saturating_add(2);
            continue;
        }
        push_flag(&mut flags, t);
        i = i.saturating_add(1);
    }
    match verb {
        Some(v) => {
            let mut after = Vec::new();
            for t in &toks[v + 1..] {
                if t == "--" {
                    break;
                }
                push_flag(&mut after, t);
            }
            Classified {
                verb: word_or_unknown(&toks[v]),
                flags: after,
            }
        }
        None => Classified {
            verb: String::new(),
            flags,
        },
    }
}

fn classify_gh(toks: &[String]) -> Classified {
    let mut flags = Vec::new();
    let mut words: Vec<&str> = Vec::new();
    let mut skip = false;
    for t in toks {
        if skip {
            skip = false;
            continue;
        }
        if t == "--" {
            break;
        }
        if t.starts_with('-') && t != "-" {
            if GH_VALUE_OPTS.contains(&t.as_str()) {
                skip = true;
            }
            push_flag(&mut flags, t);
        } else if words.len() < 2 {
            words.push(t);
        }
    }
    let mut verb = words
        .first()
        .map_or_else(String::new, |w| word_or_unknown(w));
    if let (Some(first), Some(second)) = (words.first(), words.get(1))
        && GH_GROUPS.contains(first)
        && is_word(second)
    {
        verb.push(' ');
        verb.push_str(second);
    }
    Classified { verb, flags }
}

// ---- time ---------------------------------------------------------------------------------------------------------

/// Civil date of a day count since 1970-01-01 (`civil_from_days`).
fn civil_from_days(z: i64) -> Option<(i64, i64, i64)> {
    let z = z.checked_add(719_468)?;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe.checked_add(era.checked_mul(400)?)?;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    Some((if m <= 2 { y.checked_add(1)? } else { y }, m, d))
}

/// `2026-12-04T10:20:30Z` for a count of seconds since the Unix epoch.
fn format_ts(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days).unwrap_or((1970, 1, 1));
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_secs()).ok())
        .unwrap_or(0)
}

// ---- processes ------------------------------------------------------------------------------------------

/// Up to `limit` ancestor executable names, nearest first: who called.
fn callers(limit: usize) -> Vec<String> {
    let Ok(running) = crate::sessions::snapshot() else {
        return Vec::new();
    };
    let table: HashMap<u32, (u32, String)> = running
        .into_iter()
        .map(|p| (p.id, (p.parent, p.image)))
        .collect();
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    let mut pid = std::process::id();
    while out.len() < limit && seen.insert(pid) {
        let Some((parent, _)) = table.get(&pid) else {
            break;
        };
        let Some((_, name)) = table.get(parent) else {
            break;
        };
        out.push(name.clone());
        pid = *parent;
    }
    out
}

/// Makes Ctrl+C and Ctrl+Break a no-op in THIS process, so only the child it waits for reacts to them. A handler
/// routine (not `SetConsoleCtrlHandler(NULL, TRUE)`, which children inherit and which would make the original tool
/// ignore Ctrl+C too).
#[allow(unsafe_code)]
fn ignore_ctrl_c() {
    use windows_sys::Win32::System::Console::SetConsoleCtrlHandler;
    unsafe extern "system" fn handler(_kind: u32) -> i32 {
        1
    }
    // SAFETY: registers a routine with the exact signature the API calls; it only returns TRUE ("handled").
    unsafe {
        SetConsoleCtrlHandler(Some(handler), 1);
    }
}

/// Ties `child` to this process: whoever ends this process ends the original too, as when it was called itself, and a
/// caller that waits for the end of its output is not left waiting. What the original starts is not tied (a browser
/// it opened stays open). When Windows refuses, the call goes on without it.
#[allow(unsafe_code)]
fn tie(child: &std::process::Child) {
    use std::os::windows::io::AsRawHandle as _;
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JobObjectExtendedLimitInformation, SetInformationJobObject,
    };
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags =
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK;
    let Ok(size) = u32::try_from(size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>()) else {
        return;
    };
    // SAFETY: the job is made with default security and no name, and used only when it is not null; `limits` is a live
    // value of the type the class asks for, of `size` bytes; the process handle is the live child's, borrowed for the
    // call. The job's handle is left open on purpose: Windows closes it when this process ends, which ends the child.
    unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if !job.is_null()
            && SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                (&raw const limits).cast(),
                size,
            ) != 0
        {
            AssignProcessToJobObject(job, child.as_raw_handle());
        }
    }
}

// ---- the call -----------------------------------------------------------------------------------------------------

/// The JSON line of one call; no argument value is in it.
#[allow(clippy::too_many_arguments)]
fn record(
    tool: &str,
    c: &Classified,
    cwd: &str,
    exit: i32,
    ms: u128,
    depth: u32,
    callers: &[String],
    ts: i64,
) -> String {
    let v = serde_json::json!({
        "ts": ts,
        "tool": tool,
        "verb": c.verb,
        "flags": c.flags,
        "cwd": cwd,
        "exit": exit,
        "ms": u64::try_from(ms).unwrap_or(u64::MAX),
        "depth": depth,
        "callers": callers,
    });
    format!("{v}\n")
}

/// Appends one line, in one write; a failure is silent (the log never changes the tool's exit code).
fn append_line(log: &Path, line: &str) {
    if let Some(dir) = log.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log)
    {
        let _ = f.write_all(line.as_bytes());
    }
}

/// Runs `to` with `args`, standard streams inherited, and returns its exit code (127 when `to` does not exist, 126 when
/// it cannot be started). One line goes to `log` afterwards.
pub fn run(tool: &str, to: &Path, args: &[OsString], log: &Path) -> i32 {
    let depth_in = std::env::var(DEPTH_VAR)
        .ok()
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(0);
    if depth_in >= MAX_DEPTH {
        eprintln!(
            "sounding, en lugar de {tool}: demasiados niveles ({depth_in}); la copia se llama a sí misma"
        );
        return 126;
    }
    let depth = depth_in.checked_add(1).unwrap_or(u32::MAX);
    let started = Instant::now();
    let classified = classify(tool, args);
    let code = if to.is_file() {
        ignore_ctrl_c();
        let ended = Command::new(to)
            .args(args)
            .env(DEPTH_VAR, depth.to_string())
            .spawn()
            .and_then(|mut child| {
                tie(&child);
                child.wait()
            });
        match ended {
            Ok(st) => st.code().unwrap_or(1),
            Err(e) => {
                eprintln!(
                    "sounding, en lugar de {tool}: no se pudo lanzar {}: {e}",
                    to.display()
                );
                126
            }
        }
    } else {
        eprintln!("sounding, en lugar de {tool}: no existe {}", to.display());
        127
    };
    let cwd = std::env::current_dir()
        .map(|p| p.display().to_string())
        .unwrap_or_default();
    let line = record(
        tool,
        &classified,
        &cwd,
        code,
        started.elapsed().as_millis(),
        depth,
        &callers(CALLERS),
        now_secs(),
    );
    append_line(log, &line);
    code
}

// ---- report -------------------------------------------------------------------------------------------------------

/// One row of the gap list.
#[derive(Debug, PartialEq, Eq)]
struct Row {
    tool: String,
    verb: String,
    count: u64,
    callers: BTreeSet<String>,
    last: i64,
    failures: u64,
}

/// Groups the lines of a log by tool and verb, most called first. `since` is a cutoff in Unix seconds; lines that do
/// not parse are skipped.
fn summarize(text: &str, since: Option<i64>) -> Vec<Row> {
    let mut map: BTreeMap<(String, String), Row> = BTreeMap::new();
    for line in text.lines() {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        let (Some(ts), Some(tool)) = (v["ts"].as_i64(), v["tool"].as_str()) else {
            continue;
        };
        if let Some(cut) = since
            && ts < cut
        {
            continue;
        }
        let verb = v["verb"].as_str().unwrap_or("").to_owned();
        let row = map
            .entry((tool.to_owned(), verb.clone()))
            .or_insert_with(|| Row {
                tool: tool.to_owned(),
                verb,
                count: 0,
                callers: BTreeSet::new(),
                last: ts,
                failures: 0,
            });
        row.count = row.count.saturating_add(1);
        if v["exit"].as_i64() != Some(0) {
            row.failures = row.failures.saturating_add(1);
        }
        if let Some(caller) = v["callers"].get(0).and_then(|c| c.as_str()) {
            row.callers.insert(caller.to_owned());
        }
        row.last = row.last.max(ts);
    }
    let mut rows: Vec<Row> = map.into_values().collect();
    rows.sort_by(|a, b| {
        b.count
            .cmp(&a.count)
            .then_with(|| (&a.tool, &a.verb).cmp(&(&b.tool, &b.verb)))
    });
    rows
}

/// `sounding shims report`: the list of what was called, as text or JSON.
pub fn report(log: &Path, since_days: Option<u32>, json: bool) -> Result<String> {
    let text = match std::fs::read_to_string(log) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e).with_context(|| format!("no se pudo leer {}", log.display())),
    };
    let cutoff = since_days.map(|d| now_secs().saturating_sub(i64::from(d).saturating_mul(86_400)));
    let rows = summarize(&text, cutoff);
    if json {
        let v: Vec<serde_json::Value> = rows
            .iter()
            .map(|r| {
                serde_json::json!({
                    "tool": r.tool, "verb": r.verb, "count": r.count,
                    "callers": r.callers, "last": format_ts(r.last), "failures": r.failures,
                })
            })
            .collect();
        return Ok(serde_json::to_string_pretty(&v)?);
    }
    if rows.is_empty() {
        return Ok(format!("sin llamadas anotadas en {}\n", log.display()));
    }
    let mut out = format!(
        "{:<5} {:<24} {:>8} {:>6}  {:<20}  {}\n",
        "cmd", "verbo", "llamadas", "fallos", "última", "llamadores"
    );
    for r in &rows {
        let callers: Vec<&str> = r.callers.iter().map(String::as_str).collect();
        let _ = writeln!(
            out,
            "{:<5} {:<24} {:>8} {:>6}  {:<20}  {}",
            r.tool,
            if r.verb.is_empty() { "-" } else { &r.verb },
            r.count,
            r.failures,
            format_ts(r.last),
            callers.join(", ")
        );
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn os(a: &[&str]) -> Vec<OsString> {
        a.iter().map(OsString::from).collect()
    }

    #[test]
    fn git_skips_global_options_and_never_reads_their_values() {
        let c = classify(
            "git",
            &os(&[
                "-C",
                "D:\\secret-path",
                "-c",
                "user.password=hunter2",
                "--no-pager",
                "status",
                "-sb",
            ]),
        );
        assert_eq!(c.verb, "status");
        assert_eq!(c.flags, ["-s"]);
        let all = format!("{c:?}");
        assert!(!all.contains("hunter2") && !all.contains("secret-path"));
    }

    #[test]
    fn git_commit_message_is_not_logged() {
        let c = classify(
            "git",
            &os(&[
                "commit",
                "-m",
                "token ghp_abc",
                "--amend",
                "--author=Eve <e@x>",
            ]),
        );
        assert_eq!(c.verb, "commit");
        assert_eq!(c.flags, ["-m", "--amend", "--author"]);
        assert!(!format!("{c:?}").contains("ghp_abc"));
    }

    #[test]
    fn git_without_verb_keeps_the_boolean_flag() {
        assert_eq!(classify("git", &os(&["--version"])).flags, ["--version"]);
        assert_eq!(
            classify("git", &os(&[])),
            Classified {
                verb: String::new(),
                flags: vec![]
            }
        );
    }

    #[test]
    fn git_dash_dash_ends_flags_and_odd_values_are_dropped() {
        let c = classify(
            "git",
            &os(&["checkout", "--", "--looks-like-a-flag.txt", "-hunter2value"]),
        );
        assert_eq!(c.flags, Vec::<String>::new());
        // a value that looks like a flag gives one letter at most
        let c = classify("git", &os(&["commit", "-m", "-hunter2value"]));
        assert_eq!(c.flags, ["-m", "-h"]);
        assert_eq!(
            classify("gh", &os(&["secret", "set", "N", "-bpw1"])).flags,
            ["-b"]
        );
    }

    #[test]
    fn git_verb_that_is_not_a_word_is_unknown() {
        assert_eq!(classify("git", &os(&["/c/x"])).verb, "?");
    }

    #[test]
    fn gh_takes_two_words_for_a_group_and_names_only() {
        let c = classify(
            "gh",
            &os(&[
                "pr",
                "create",
                "--body",
                "super secret",
                "-t",
                "x",
                "--repo=a/b",
            ]),
        );
        assert_eq!(c.verb, "pr create");
        assert_eq!(c.flags, ["--body", "-t", "--repo"]);
        assert!(!format!("{c:?}").contains("secret"));
    }

    #[test]
    fn gh_value_option_before_the_verb_is_skipped_and_api_has_one_word() {
        assert_eq!(
            classify("gh", &os(&["-R", "o/r", "issue", "list"])).verb,
            "issue list"
        );
        assert_eq!(classify("gh", &os(&["api", "repos/o/r"])).verb, "api");
        assert_eq!(
            classify("gh", &os(&["secret", "set", "NAME", "--body", "v"])).verb,
            "secret set"
        );
    }

    #[test]
    fn flags_are_capped() {
        let many: Vec<String> = (0..40).map(|i| format!("--f{i}")).collect();
        let args: Vec<OsString> = std::iter::once("log".to_owned())
            .chain(many)
            .map(OsString::from)
            .collect();
        assert_eq!(classify("git", &args).flags.len(), MAX_FLAGS);
    }

    #[test]
    fn a_moment_is_written_as_a_date() {
        assert_eq!(format_ts(0), "1970-01-01T00:00:00Z");
        assert_eq!(format_ts(86_399), "1970-01-01T23:59:59Z");
        assert_eq!(format_ts(86_400), "1970-01-02T00:00:00Z");
        assert_eq!(format_ts(1_709_164_800), "2024-02-29T00:00:00Z");
        // far outside any real date: no panic, no wrap
        assert!(civil_from_days(i64::MAX).is_none());
    }

    #[test]
    fn record_is_one_line_with_no_values() {
        let c = classify("git", &os(&["commit", "-m", "secret"]));
        let line = record(
            "git",
            &c,
            "D:\\x",
            0,
            12,
            1,
            &["bash.exe".into(), "claude.exe".into()],
            7,
        );
        assert!(line.ends_with('\n') && line.matches('\n').count() == 1);
        assert!(!line.contains("secret"));
        let v: serde_json::Value = serde_json::from_str(&line).expect("json");
        assert_eq!(v["verb"], "commit");
        assert_eq!(v["flags"][0], "-m");
        assert_eq!(v["callers"][0], "bash.exe");
        assert_eq!(v["ts"], 7);
    }

    #[test]
    fn summary_groups_counts_and_sorts() {
        let l = |tool: &str, verb: &str, exit: i32, ts: i64, caller: &str| {
            format!(
                "{{\"ts\":{ts},\"tool\":\"{tool}\",\"verb\":\"{verb}\",\"exit\":{exit},\"callers\":[\"{caller}\",\"x.exe\"]}}\n"
            )
        };
        let text = [
            l("git", "status", 0, 10, "a.exe"),
            l("git", "status", 1, 30, "b.exe"),
            l("git", "status", 0, 20, "a.exe"),
            l("gh", "pr create", 0, 20, "a.exe"),
            "not json\n".to_owned(),
        ]
        .concat();
        let rows = summarize(&text, None);
        assert_eq!(rows.len(), 2);
        assert_eq!(
            (rows[0].verb.as_str(), rows[0].count, rows[0].failures),
            ("status", 3, 1)
        );
        assert_eq!(rows[0].callers.len(), 2);
        assert_eq!(rows[0].last, 30);
        let rows = summarize(&text, Some(25));
        assert_eq!((rows.len(), rows[0].count), (1, 1));
    }

    fn cmd_exe() -> std::path::PathBuf {
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        Path::new(&root).join("System32").join("cmd.exe")
    }

    #[test]
    fn run_returns_the_childs_exit_code_and_logs_one_line() {
        let dir = std::env::temp_dir().join(format!("sounding-pt-run-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let log = dir.join("passthrough.jsonl");
        let code = run("git", &cmd_exe(), &os(&["/c", "exit", "3"]), &log);
        assert_eq!(code, 3);
        let text = std::fs::read_to_string(&log).expect("log");
        assert_eq!(text.lines().count(), 1);
        let v: serde_json::Value = serde_json::from_str(text.trim()).expect("json");
        assert_eq!(
            (v["exit"].as_i64(), v["tool"].as_str()),
            (Some(3), Some("git"))
        );
        assert_eq!(v["depth"], 1);
        // a code that does not fit in a byte is given as it is, as the tool would
        assert_eq!(
            run("gh", &cmd_exe(), &os(&["/c", "exit", "300"]), &log),
            300
        );
        // each call appends
        assert_eq!(run("gh", &cmd_exe(), &os(&["/c", "exit", "0"]), &log), 0);
        assert_eq!(
            std::fs::read_to_string(&log).expect("log").lines().count(),
            3
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_original_is_127_and_unwritable_log_changes_nothing() {
        let dir = std::env::temp_dir().join(format!("sounding-pt-miss-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        // the log path is a directory: the append fails and the exit code is still the tool's
        let code = run("git", &dir.join("nope.exe"), &os(&["status"]), &dir);
        assert_eq!(code, 127);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
