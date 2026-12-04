//! `sounding passthrough <git|gh> --to <EXE> ARGS...`: runs the original tool exactly as typed and records the call.
//!
//! The launcher that replaces `git.exe` / `gh.exe` runs this command (`shims/mod.rs`); the original sits beside it as
//! `orig-<tool>.exe`. Each call is one JSON line in `passthrough.jsonl` (beside the index): which tool, which verb,
//! which flag NAMES, who called, the exit code and the time. That list is the gap list: the commands Sounding has
//! still to absorb before the tools can be retired. An argument's value is never written: a commit message, a URL
//! with a token or a `gh secret set` body must not reach the log.
//!
//! This path never opens the index and never parses the tool's arguments with clap: they belong to the tool.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::io::Write as _;
use std::path::Path;
use std::process::Command;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context as _, Result};

/// The environment variable that counts how many passthroughs deep this process runs.
pub const DEPTH_VAR: &str = "SOUNDING_PASSTHROUGH_DEPTH";
/// A passthrough that finds itself this deep refuses to run: a launcher that points at itself would otherwise loop.
const MAX_DEPTH: u32 = 8;
/// How many ancestors the log keeps.
const CALLERS: usize = 4;
/// How many flag names one line keeps.
const MAX_FLAGS: usize = 16;

/// What a call is, with no value in it.
#[derive(Debug, PartialEq, Eq)]
pub struct Classified {
    pub verb: String,
    pub flags: Vec<String>,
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

/// A flag's name, or `None` when the token is not safely a name: `--body=x` gives `--body`; a single-dash token
/// longer than four letters (`-secret`) is more likely a value than a flag cluster, so it is dropped.
fn flag_name(t: &str) -> Option<String> {
    if !t.starts_with('-') || t == "-" || t == "--" {
        return None;
    }
    let name = t.split_once('=').map_or(t, |(n, _)| n);
    let (dashes, body) = if let Some(b) = name.strip_prefix("--") {
        (2usize, b)
    } else {
        (1usize, &name[1..])
    };
    let ok = !body.is_empty()
        && body.len() <= 40
        && (dashes == 2 || body.len() <= 4)
        && body.chars().next().is_some_and(|c| c.is_ascii_alphanumeric())
        && body
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    ok.then(|| name.to_owned())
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
    if is_word(s) { s.to_owned() } else { "?".to_owned() }
}

/// The verb and flag names of a call to `tool` (`git` or `gh`), from its arguments exactly as typed.
pub fn classify(tool: &str, args: &[OsString]) -> Classified {
    let toks: Vec<String> = args.iter().map(|a| a.to_string_lossy().into_owned()).collect();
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
    let mut verb = words.first().map_or_else(String::new, |w| word_or_unknown(w));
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

/// Days since 1970-01-01 of a civil date (Howard Hinnant's `days_from_civil`).
fn days_from_civil(y: i64, m: i64, d: i64) -> Option<i64> {
    let y = if m <= 2 { y.checked_sub(1)? } else { y };
    let era = y.div_euclid(400);
    let yoe = y.checked_sub(era.checked_mul(400)?)?;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era.checked_mul(146_097)?
        .checked_add(doe)?
        .checked_sub(719_468)
}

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
pub fn format_ts(secs: i64) -> String {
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

/// Seconds since the Unix epoch of a `format_ts` string; `None` for anything else.
pub fn parse_ts(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() != 20
        || b[4] != b'-'
        || b[7] != b'-'
        || b[10] != b'T'
        || b[13] != b':'
        || b[16] != b':'
        || b[19] != b'Z'
    {
        return None;
    }
    let num = |a: usize, z: usize| s.get(a..z)?.parse::<i64>().ok();
    let (y, mo, d) = (num(0, 4)?, num(5, 7)?, num(8, 10)?);
    let (h, mi, se) = (num(11, 13)?, num(14, 16)?, num(17, 19)?);
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 || se > 60 {
        return None;
    }
    days_from_civil(y, mo, d)?
        .checked_mul(86_400)?
        .checked_add(h * 3600 + mi * 60 + se)
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_secs()).ok())
        .unwrap_or(0)
}

// ---- processes (Windows) ------------------------------------------------------------------------------------------

/// Up to `limit` ancestor executable names, nearest first; the first is whoever started this process (the launcher).
#[cfg(windows)]
#[allow(unsafe_code)]
pub fn callers(limit: usize) -> Vec<String> {
    use std::collections::HashMap;
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
    };
    // SAFETY: a snapshot request with no process filter; the returned handle is checked against
    // INVALID_HANDLE_VALUE and closed below.
    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snap == INVALID_HANDLE_VALUE {
        return Vec::new();
    }
    let mut table: HashMap<u32, (u32, String)> = HashMap::new();
    // SAFETY: PROCESSENTRY32W is plain data, all-zero is a valid value; dwSize is set before the first call as the
    // API requires; both Process32 calls get a valid snapshot handle and an exclusive reference to the entry.
    unsafe {
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = u32::try_from(std::mem::size_of::<PROCESSENTRY32W>()).unwrap_or(0);
        let mut ok = Process32FirstW(snap, &mut entry);
        while ok != 0 {
            let len = entry
                .szExeFile
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(entry.szExeFile.len());
            table.insert(
                entry.th32ProcessID,
                (
                    entry.th32ParentProcessID,
                    String::from_utf16_lossy(&entry.szExeFile[..len]),
                ),
            );
            ok = Process32NextW(snap, &mut entry);
        }
        CloseHandle(snap);
    }
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    let mut pid = std::process::id();
    while out.len() < limit && seen.insert(pid) {
        let Some((ppid, _)) = table.get(&pid) else { break };
        let Some((_, name)) = table.get(ppid) else { break };
        out.push(name.clone());
        pid = *ppid;
    }
    out
}

#[cfg(not(windows))]
pub fn callers(_limit: usize) -> Vec<String> {
    Vec::new()
}

/// Makes Ctrl+C and Ctrl+Break a no-op in THIS process, so only the child it waits for reacts to them. A handler
/// routine (not `SetConsoleCtrlHandler(NULL, TRUE)`, which children inherit and which would make the original tool
/// ignore Ctrl+C too).
#[cfg(windows)]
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

#[cfg(not(windows))]
fn ignore_ctrl_c() {}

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
    ts: &str,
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
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(log) {
        let _ = f.write_all(line.as_bytes());
    }
}

/// Runs `to` with `args`, standard streams inherited, and returns its exit code (0 to 255; anything else is 1; 127
/// when `to` does not exist; 126 when it cannot be started). One line goes to `log` afterwards.
pub fn run(tool: &str, to: &Path, args: &[OsString], log: &Path) -> i32 {
    let depth_in = std::env::var(DEPTH_VAR)
        .ok()
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(0);
    if depth_in >= MAX_DEPTH {
        eprintln!("sounding passthrough: demasiados niveles ({depth_in}); el lanzador se llama a sí mismo");
        return 126;
    }
    let depth = depth_in.checked_add(1).unwrap_or(u32::MAX);
    let started = Instant::now();
    let classified = classify(tool, args);
    let code = if to.is_file() {
        ignore_ctrl_c();
        match Command::new(to).args(args).env(DEPTH_VAR, depth.to_string()).status() {
            Ok(st) => st
                .code()
                .and_then(|c| u8::try_from(c).ok())
                .map_or(1, i32::from),
            Err(e) => {
                eprintln!("sounding passthrough: no se pudo lanzar {}: {e}", to.display());
                126
            }
        }
    } else {
        eprintln!("sounding passthrough: no existe {}", to.display());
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
        &format_ts(now_secs()),
    );
    append_line(log, &line);
    code
}

/// Entry of the fast path: `args` is everything after `passthrough` (`<tool> --to <EXE> ARGS...`). The log is
/// `passthrough.jsonl` beside the index.
pub fn main(args: &[OsString]) -> u8 {
    let tool = args.first().and_then(|a| a.to_str()).unwrap_or("");
    let to_flag = args.get(1).is_some_and(|a| a == "--to");
    let (Some(to), true, true) = (args.get(2), to_flag, matches!(tool, "git" | "gh")) else {
        eprintln!("uso: sounding passthrough <git|gh> --to <EXE> [ARGS...]  |  sounding passthrough report");
        return 2;
    };
    let log = index::default_path().with_file_name("passthrough.jsonl");
    u8::try_from(run(tool, Path::new(to), &args[3..], &log)).unwrap_or(1)
}

// ---- report -------------------------------------------------------------------------------------------------------

/// One row of the gap list.
#[derive(Debug, PartialEq, Eq)]
pub struct Row {
    pub tool: String,
    pub verb: String,
    pub count: u64,
    pub callers: BTreeSet<String>,
    pub last: String,
    pub failures: u64,
}

/// Groups the lines of a log by tool and verb, most called first. `since` is a cutoff in Unix seconds; lines that do
/// not parse are skipped.
pub fn summarize(text: &str, since: Option<i64>) -> Vec<Row> {
    let mut map: BTreeMap<(String, String), Row> = BTreeMap::new();
    for line in text.lines() {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else { continue };
        let (Some(ts), Some(tool)) = (v["ts"].as_str(), v["tool"].as_str()) else { continue };
        if let Some(cut) = since
            && parse_ts(ts).is_none_or(|t| t < cut)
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
                last: String::new(),
                failures: 0,
            });
        row.count = row.count.saturating_add(1);
        if v["exit"].as_i64() != Some(0) {
            row.failures = row.failures.saturating_add(1);
        }
        if let Some(cs) = v["callers"].as_array() {
            // [0] is the launcher itself; the caller that matters is the next one
            if let Some(c) = cs.get(1).or_else(|| cs.first()).and_then(|c| c.as_str()) {
                row.callers.insert(c.to_owned());
            }
        }
        if ts > row.last.as_str() {
            row.last = ts.to_owned();
        }
    }
    let mut rows: Vec<Row> = map.into_values().collect();
    rows.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| (&a.tool, &a.verb).cmp(&(&b.tool, &b.verb))));
    rows
}

/// `sounding passthrough report`: the gap list, as text or JSON.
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
                    "callers": r.callers, "last": r.last, "failures": r.failures,
                })
            })
            .collect();
        return Ok(serde_json::to_string_pretty(&v)?);
    }
    if rows.is_empty() {
        return Ok(format!("sin llamadas registradas en {}", log.display()));
    }
    let mut out = format!(
        "{:<5} {:<24} {:>8} {:>6}  {:<20}  {}\n",
        "tool", "verbo", "llamadas", "fallos", "última", "llamadores"
    );
    for r in &rows {
        let callers: Vec<&str> = r.callers.iter().map(String::as_str).collect();
        out.push_str(&format!(
            "{:<5} {:<24} {:>8} {:>6}  {:<20}  {}\n",
            r.tool,
            if r.verb.is_empty() { "-" } else { &r.verb },
            r.count,
            r.failures,
            r.last,
            callers.join(", ")
        ));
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
            &os(&["-C", "D:\\secret-path", "-c", "user.password=hunter2", "--no-pager", "status", "-sb"]),
        );
        assert_eq!(c.verb, "status");
        assert_eq!(c.flags, ["-sb"]);
        let all = format!("{c:?}");
        assert!(!all.contains("hunter2") && !all.contains("secret-path"));
    }

    #[test]
    fn git_commit_message_is_not_logged() {
        let c = classify("git", &os(&["commit", "-m", "token ghp_abc", "--amend", "--author=Eve <e@x>"]));
        assert_eq!(c.verb, "commit");
        assert_eq!(c.flags, ["-m", "--amend", "--author"]);
        assert!(!format!("{c:?}").contains("ghp_abc"));
    }

    #[test]
    fn git_without_verb_keeps_the_boolean_flag() {
        assert_eq!(classify("git", &os(&["--version"])).flags, ["--version"]);
        assert_eq!(classify("git", &os(&[])), Classified { verb: String::new(), flags: vec![] });
    }

    #[test]
    fn git_dash_dash_ends_flags_and_odd_values_are_dropped() {
        let c = classify("git", &os(&["checkout", "--", "--looks-like-a-flag.txt", "-hunter2value"]));
        assert_eq!(c.flags, Vec::<String>::new());
        // a long single-dash token after a value flag is not a flag name
        let c = classify("git", &os(&["commit", "-m", "-hunter2value"]));
        assert_eq!(c.flags, ["-m"]);
    }

    #[test]
    fn git_verb_that_is_not_a_word_is_unknown() {
        assert_eq!(classify("git", &os(&["/c/x"])).verb, "?");
    }

    #[test]
    fn gh_takes_two_words_for_a_group_and_names_only() {
        let c = classify("gh", &os(&["pr", "create", "--body", "super secret", "-t", "x", "--repo=a/b"]));
        assert_eq!(c.verb, "pr create");
        assert_eq!(c.flags, ["--body", "-t", "--repo"]);
        assert!(!format!("{c:?}").contains("secret"));
    }

    #[test]
    fn gh_value_option_before_the_verb_is_skipped_and_api_has_one_word() {
        assert_eq!(classify("gh", &os(&["-R", "o/r", "issue", "list"])).verb, "issue list");
        assert_eq!(classify("gh", &os(&["api", "repos/o/r"])).verb, "api");
        assert_eq!(classify("gh", &os(&["secret", "set", "NAME", "--body", "v"])).verb, "secret set");
    }

    #[test]
    fn flags_are_capped() {
        let many: Vec<String> = (0..40).map(|i| format!("--f{i}")).collect();
        let args: Vec<OsString> = std::iter::once("log".to_owned()).chain(many).map(OsString::from).collect();
        assert_eq!(classify("git", &args).flags.len(), MAX_FLAGS);
    }

    #[test]
    fn timestamps_round_trip_and_hit_the_edges() {
        assert_eq!(format_ts(0), "1970-01-01T00:00:00Z");
        assert_eq!(format_ts(1_709_164_800), "2024-02-29T00:00:00Z");
        assert_eq!(parse_ts("2024-02-29T00:00:00Z"), Some(1_709_164_800));
        for t in [0_i64, 86_399, 86_400, 951_782_400, 4_102_444_800, 5_000_000_000] {
            assert_eq!(parse_ts(&format_ts(t)), Some(t), "{t}");
        }
        assert_eq!(parse_ts("2024-13-01T00:00:00Z"), None);
        assert_eq!(parse_ts("2024-02-29 00:00:00Z"), None);
        assert_eq!(parse_ts(""), None);
        // far outside any real date: no panic, no wrap
        assert!(civil_from_days(i64::MAX).is_none());
    }

    #[test]
    fn record_is_one_line_with_no_values() {
        let c = classify("git", &os(&["commit", "-m", "secret"]));
        let line = record("git", &c, "D:\\x", 0, 12, 1, &["git.exe".into(), "bash.exe".into()], "2026-12-04T00:00:00Z");
        assert!(line.ends_with('\n') && line.matches('\n').count() == 1);
        assert!(!line.contains("secret"));
        let v: serde_json::Value = serde_json::from_str(&line).expect("json");
        assert_eq!(v["verb"], "commit");
        assert_eq!(v["flags"][0], "-m");
        assert_eq!(v["callers"][1], "bash.exe");
    }

    #[test]
    fn summary_groups_counts_and_sorts() {
        let l = |tool: &str, verb: &str, exit: i32, ts: &str, caller: &str| {
            format!(
                "{{\"ts\":\"{ts}\",\"tool\":\"{tool}\",\"verb\":\"{verb}\",\"exit\":{exit},\"callers\":[\"git.exe\",\"{caller}\"]}}\n"
            )
        };
        let text = [
            l("git", "status", 0, "2026-12-01T00:00:00Z", "a.exe"),
            l("git", "status", 1, "2026-12-03T00:00:00Z", "b.exe"),
            l("git", "status", 0, "2026-12-02T00:00:00Z", "a.exe"),
            l("gh", "pr create", 0, "2026-12-02T00:00:00Z", "a.exe"),
            "not json\n".to_owned(),
        ]
        .concat();
        let rows = summarize(&text, None);
        assert_eq!(rows.len(), 2);
        assert_eq!((rows[0].verb.as_str(), rows[0].count, rows[0].failures), ("status", 3, 1));
        assert_eq!(rows[0].callers.len(), 2);
        assert_eq!(rows[0].last, "2026-12-03T00:00:00Z");
        let cut = parse_ts("2026-12-02T12:00:00Z");
        let rows = summarize(&text, cut);
        assert_eq!((rows.len(), rows[0].count), (1, 1));
    }

    #[cfg(windows)]
    fn cmd_exe() -> std::path::PathBuf {
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        Path::new(&root).join("System32").join("cmd.exe")
    }

    #[cfg(windows)]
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
        assert_eq!((v["exit"].as_i64(), v["tool"].as_str()), (Some(3), Some("git")));
        assert_eq!(v["depth"], 1);
        // a second call appends
        assert_eq!(run("gh", &cmd_exe(), &os(&["/c", "exit", "0"]), &log), 0);
        assert_eq!(std::fs::read_to_string(&log).expect("log").lines().count(), 2);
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

    #[test]
    fn main_refuses_a_malformed_call() {
        assert_eq!(main(&os(&[])), 2);
        assert_eq!(main(&os(&["svn", "--to", "x"])), 2);
        assert_eq!(main(&os(&["git", "x"])), 2);
    }
}
