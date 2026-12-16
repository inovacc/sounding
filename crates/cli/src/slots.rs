//! `sounding slots`: the build semaphore of this machine, at most [`MAX`] compilations at once, held as files.
//!
//! The operator gave it to Sounding on 2026-12-16 («almanac no es el encargado de eso, eres tu»); it was the script
//! `~/.claude/tools/build_slots.py`. This is a port of that script and keeps what it reads and writes, so both work
//! on the same slots while sessions move over: one JSON file per slot in `~/.claude/tmp/build-slots/`, named
//! `<session>--<target>` made safe plus 12 hex digits of SHA-256 of `session\0target`, holding `session`, `target`,
//! `jobs` and `started` (`YYYY-MM-DDTHH:MM:SS+00:00`); `history.log` gets one line per release; `.lock` is a folder
//! made for the duration of one call. The answer lines (`GO`, `WAIT`, `RELEASED`, the `slots in use` table) are the
//! script's, so a caller that reads them reads the same words.
//!
//! What counts as in use is the larger of two numbers: the slot files of other callers younger than
//! [`STALE_HOURS`], and the builds alive right now (a `cargo` process tree counted once, a `go` with a `compile`,
//! `asm`, `cgo` or `link` child). A slot older than [`STALE_HOURS`] is not counted and is never deleted by another
//! caller. Memory is a separate gate (`almanac procs memory verdict`).
//!
//! Added over the script: `acquire --wait`, which polls every 30 s inside the command until a slot is free, so no
//! caller writes a shell loop around it.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use sha2::{Digest, Sha256};

/// At most this many compilations at once on the machine.
pub const MAX: usize = 2;
/// A slot older than this is not counted.
pub const STALE_HOURS: f64 = 4.0;
/// Never more than `-j2` on this machine.
pub const MAX_JOBS: u32 = 2;
const POLL: Duration = Duration::from_secs(30);

/// The folder of the slot files: `~/.claude/tmp/build-slots`.
///
/// # Errors
/// No `USERPROFILE` (nor `HOME`) in the environment.
pub fn dir() -> Result<PathBuf> {
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .context("no hay USERPROFILE ni HOME: no sé dónde están los slots")?;
    Ok(Path::new(&home).join(".claude").join("tmp").join("build-slots"))
}

/// The file name of a slot, without `.json`: readable, plus a digest of the exact pair so `agent one` and
/// `agent_one` never share it. The same name `build_slots.py` gives.
#[must_use]
pub fn slug(session: &str, target: &str) -> String {
    let digest = Sha256::digest(format!("{session}\0{target}").as_bytes());
    let hex: String = digest
        .iter()
        .take(6)
        .fold(String::new(), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        });
    let mut safe = String::new();
    let mut in_run = false;
    for c in format!("{session}--{target}").chars() {
        if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
            safe.push(c);
            in_run = false;
        } else if !in_run {
            safe.push('_');
            in_run = true;
        }
    }
    let cut: String = safe.chars().take(120).collect();
    format!("{cut}-{hex}")
}

/// One slot as its file holds it.
#[derive(Debug, Clone, PartialEq)]
pub struct Slot {
    pub session: String,
    pub target: String,
    pub jobs: Option<u64>,
    pub started: String,
    pub age_h: f64,
    pub file: String,
}

/// The live compilers: `builds` counts build trees, the rest count processes; all are `None` when the process list
/// could not be read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Live {
    pub builds: i64,
    pub cargo: i64,
    pub rustc: i64,
    pub go: i64,
    pub link: i64,
}

/// One process: its image name in lower case without `.exe`, its id, its parent's id.
pub type Proc = (String, u32, u32);

/// Counts the live compilers in `procs`. A `cargo` with a `cargo` anywhere among its ancestors is not counted
/// again (rustup's proxy starts the real cargo, `cargo clippy` goes cargo → cargo → cargo-clippy → cargo: one build).
/// A `go` counts as a build when one of its children is `compile`, `asm`, `cgo` or `link`.
#[must_use]
pub fn count(procs: &[Proc]) -> Live {
    let parent: HashMap<u32, u32> = procs.iter().map(|(_, p, pp)| (*p, *pp)).collect();
    let image: HashMap<u32, &str> = procs.iter().map(|(i, p, _)| (*p, i.as_str())).collect();
    let under_a_cargo = |pid: u32| {
        let mut seen = HashSet::from([pid]);
        let mut at = pid;
        while let Some(&up) = parent.get(&at) {
            if up == 0 || !seen.insert(up) {
                return false;
            }
            if image.get(&up) == Some(&"cargo") {
                return true;
            }
            at = up;
        }
        false
    };
    let mut live = Live::default();
    for (img, pid, _) in procs {
        match img.as_str() {
            "cargo" => {
                live.cargo += 1;
                if !under_a_cargo(*pid) {
                    live.builds += 1;
                }
            }
            "rustc" => live.rustc += 1,
            "go" => live.go += 1,
            "link" => live.link += 1,
            _ => {}
        }
    }
    let go_pids: HashSet<u32> = procs
        .iter()
        .filter(|(i, _, _)| i == "go")
        .map(|(_, p, _)| *p)
        .collect();
    let compiling: HashSet<u32> = procs
        .iter()
        .filter(|(i, _, pp)| matches!(i.as_str(), "compile" | "asm" | "cgo" | "link") && go_pids.contains(pp))
        .map(|(_, _, pp)| *pp)
        .collect();
    live.builds += i64::try_from(compiling.len()).unwrap_or(i64::MAX);
    live
}

/// Every process on the machine, from one Toolhelp snapshot.
#[cfg(windows)]
fn processes() -> Option<Vec<Proc>> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
    };
    // SAFETY: a snapshot of processes takes no pointers; the handle is checked before use and closed below.
    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snap == INVALID_HANDLE_VALUE {
        return None;
    }
    let mut out = Vec::new();
    // SAFETY: PROCESSENTRY32W is plain data; zeroed is a valid value and dwSize is set as the API requires.
    let mut e: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    e.dwSize = u32::try_from(std::mem::size_of::<PROCESSENTRY32W>()).unwrap_or(0);
    // SAFETY: `snap` is a live snapshot handle and `e` is a valid, sized entry for the whole loop.
    let mut ok = unsafe { Process32FirstW(snap, &raw mut e) } != 0;
    while ok {
        let len = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
        let name = String::from_utf16_lossy(&e.szExeFile[..len]).to_lowercase();
        let name = name.strip_suffix(".exe").unwrap_or(&name).to_owned();
        out.push((name, e.th32ProcessID, e.th32ParentProcessID));
        // SAFETY: as above.
        ok = unsafe { Process32NextW(snap, &raw mut e) } != 0;
    }
    // SAFETY: `snap` came from CreateToolhelp32Snapshot and is closed once.
    unsafe { CloseHandle(snap) };
    Some(out)
}

#[cfg(not(windows))]
fn processes() -> Option<Vec<Proc>> {
    // Windows first (operator's rule): elsewhere the live count is unknown and only the slot files count.
    None
}

fn live_now() -> (Live, bool) {
    match processes() {
        Some(p) => (count(&p), true),
        None => (
            Live {
                builds: -1,
                cargo: -1,
                rustc: -1,
                go: -1,
                link: -1,
            },
            false,
        ),
    }
}

/// Days since 1970-01-01 to a civil date (Howard Hinnant's algorithm).
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = u32::try_from(doy - (153 * mp + 2) / 5 + 1).unwrap_or(1);
    let m = u32::try_from(if mp < 10 { mp + 3 } else { mp - 9 }).unwrap_or(1);
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// A civil date to days since 1970-01-01.
fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let m = i64::from(m);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// `secs` since the epoch as `YYYY-MM-DDTHH:MM:SS+00:00`, the form the script writes.
#[must_use]
pub fn iso(secs: i64) -> String {
    let (y, m, d) = civil(secs.div_euclid(86_400));
    let t = secs.rem_euclid(86_400);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}+00:00",
        t / 3600,
        t % 3600 / 60,
        t % 60
    )
}

/// The seconds since the epoch an ISO time names, with its offset (`+00:00`, `-03:00`, `Z`); `None` when it is not
/// one. Fractions of a second are ignored.
#[must_use]
pub fn parse_iso(s: &str) -> Option<i64> {
    let s = s.trim();
    let (date, rest) = s.split_once('T')?;
    let mut dp = date.split('-');
    let y: i64 = dp.next()?.parse().ok()?;
    let m: u32 = dp.next()?.parse().ok()?;
    let d: u32 = dp.next()?.parse().ok()?;
    if dp.next().is_some() || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let (clock, offset) = if let Some(c) = rest.strip_suffix('Z') {
        (c, 0)
    } else {
        let at = rest.rfind(['+', '-'])?;
        let (c, o) = rest.split_at(at);
        let sign = if o.starts_with('-') { -1 } else { 1 };
        let (oh, om) = o[1..].split_once(':')?;
        let oh: i64 = oh.parse().ok()?;
        let om: i64 = om.parse().ok()?;
        (c, sign * (oh * 3600 + om * 60))
    };
    let clock = clock.split('.').next()?;
    let mut cp = clock.split(':');
    let hh: i64 = cp.next()?.parse().ok()?;
    let mm: i64 = cp.next()?.parse().ok()?;
    let ss: i64 = cp.next()?.parse().ok()?;
    if cp.next().is_some() || hh > 23 || mm > 59 || ss > 60 {
        return None;
    }
    let days = days_from_civil(y, m, d);
    days.checked_mul(86_400)?
        .checked_add(hh * 3600 + mm * 60 + ss)?
        .checked_sub(offset)
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// The slots in `dir`, split into active and stale at `now`. A file that cannot be read or parsed is skipped.
#[must_use]
pub fn read_slots(dir: &Path, now: i64) -> (Vec<Slot>, Vec<Slot>) {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|x| x == "json"))
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    let (mut active, mut stale) = (Vec::new(), Vec::new());
    for path in files {
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else {
            continue;
        };
        let (Some(session), Some(target), Some(started)) = (
            v.get("session").and_then(serde_json::Value::as_str),
            v.get("target").and_then(serde_json::Value::as_str),
            v.get("started").and_then(serde_json::Value::as_str),
        ) else {
            continue;
        };
        let Some(at) = parse_iso(started) else {
            continue;
        };
        #[allow(clippy::cast_precision_loss)]
        let age_h = ((now - at) as f64 / 3600.0 * 100.0).round() / 100.0;
        let slot = Slot {
            session: session.to_owned(),
            target: target.to_owned(),
            jobs: v.get("jobs").and_then(serde_json::Value::as_u64),
            started: started.to_owned(),
            age_h,
            file: path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
        };
        if age_h > STALE_HOURS {
            stale.push(slot);
        } else {
            active.push(slot);
        }
    }
    (active, stale)
}

/// The table the script prints after every answer.
#[must_use]
pub fn describe(active: &[Slot], stale: &[Slot], live: &Live) -> String {
    let mut s = format!(
        "slots in use: {}/{MAX}   live compilers: builds={}, cargo={}, rustc={}, go={}, link={}",
        active.len(),
        live.builds,
        live.cargo,
        live.rustc,
        live.go,
        live.link
    );
    for a in active {
        let jobs = a.jobs.map_or_else(|| "?".to_owned(), |j| j.to_string());
        let _ = write!(
            s,
            "\n  HELD   {}  {}  -j{jobs}  since {} ({} h)",
            a.session, a.target, a.started, a.age_h
        );
    }
    for a in stale {
        let _ = write!(
            s,
            "\n  STALE  {}  {}  since {} ({} h) — not counted; its owner releases it",
            a.session, a.target, a.started, a.age_h
        );
    }
    s
}

/// What `acquire` decides, given whether the caller already holds its slot, the other callers' active slots and
/// the live builds (negative when unknown, then only the files count).
#[must_use]
pub fn decide(holds: bool, others: usize, live_builds: i64) -> Option<usize> {
    if holds {
        return None;
    }
    let live = usize::try_from(live_builds.max(0)).unwrap_or(usize::MAX);
    Some(others.max(live))
}

/// The lock folder of one call: made at the start, removed at the end; one left by a killed call is cleared after
/// a minute.
struct Lock(PathBuf);

impl Lock {
    fn take(dir: &Path) -> Result<Self> {
        fs::create_dir_all(dir).with_context(|| format!("no se pudo crear {}", dir.display()))?;
        let lock = dir.join(".lock");
        // longer than the script's 10 s: on a busy machine a release that gave up left its slot held
        for _ in 0..600 {
            match fs::create_dir(&lock) {
                Ok(()) => return Ok(Self(lock)),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    let old = fs::metadata(&lock)
                        .and_then(|m| m.modified())
                        .ok()
                        .and_then(|t| t.elapsed().ok())
                        .is_some_and(|age| age > Duration::from_secs(60));
                    if old {
                        let _ = fs::remove_dir(&lock);
                        continue;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
                Err(e) => return Err(e).context("no se pudo tomar el lock de los slots"),
            }
        }
        bail!("slots: no se pudo tomar el lock en 60 s; no se cambió nada")
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        let _ = fs::remove_dir(&self.0);
    }
}

/// `sounding slots list`.
///
/// # Errors
/// The slot folder cannot be found or locked.
pub fn list(dir: &Path) -> Result<String> {
    let _lock = Lock::take(dir)?;
    let (active, stale) = read_slots(dir, now_secs());
    Ok(describe(&active, &stale, &live_now().0))
}

/// What `acquire` answered: the text, and whether a slot is now held (exit 0) or the caller must wait (exit 3).
pub struct Answer {
    pub text: String,
    pub go: bool,
}

/// `sounding slots acquire`: one try.
///
/// # Errors
/// `jobs` above [`MAX_JOBS`], or the slot folder cannot be locked or written.
pub fn acquire(dir: &Path, session: &str, target: &str, jobs: u32) -> Result<Answer> {
    if jobs > MAX_JOBS {
        bail!("slots: nunca más de -j{MAX_JOBS} en esta máquina");
    }
    let _lock = Lock::take(dir)?;
    let now = now_secs();
    let (active, stale) = read_slots(dir, now);
    let (live, _) = live_now();
    let mine = format!("{}.json", slug(session, target));
    let others = active.iter().filter(|s| s.file != mine).count();
    let Some(in_use) = decide(others < active.len(), others, live.builds) else {
        return Ok(Answer {
            text: format!(
                "GO  {session}  {target}  slot already held   release it on every exit path\n{}",
                describe(&active, &stale, &live)
            ),
            go: true,
        });
    };
    if in_use >= MAX {
        return Ok(Answer {
            text: format!(
                "WAIT  {in_use} builds running (slot files of others: {others}, live builds: {}); poll again in 30 s\n{}",
                live.builds,
                describe(&active, &stale, &live)
            ),
            go: false,
        });
    }
    let body = serde_json::json!({
        "session": session, "target": target, "jobs": jobs, "started": iso(now),
    });
    fs::write(dir.join(&mine), body.to_string())
        .with_context(|| format!("no se pudo escribir el slot {mine}"))?;
    let (active, stale) = read_slots(dir, now);
    Ok(Answer {
        text: format!(
            "GO  {session}  {target}  -j{jobs}   release it on every exit path\n{}",
            describe(&active, &stale, &live)
        ),
        go: true,
    })
}

/// `sounding slots acquire --wait`: tries every 30 s until a slot is free, printing each answer through `say`.
///
/// # Errors
/// As [`acquire`].
pub fn acquire_waiting(
    dir: &Path,
    session: &str,
    target: &str,
    jobs: u32,
    mut say: impl FnMut(&str),
) -> Result<Answer> {
    loop {
        let a = acquire(dir, session, target, jobs)?;
        if a.go {
            return Ok(a);
        }
        say(&a.text);
        std::thread::sleep(POLL);
    }
}

/// `sounding slots release`: removes the caller's own slot and appends one line to `history.log`.
///
/// # Errors
/// The slot folder cannot be locked, or the history cannot be written.
pub fn release(dir: &Path, session: &str, target: &str, exit: &str) -> Result<String> {
    let _lock = Lock::take(dir)?;
    let now = now_secs();
    let mine = dir.join(format!("{}.json", slug(session, target)));
    let held = mine.is_file();
    let started = if held {
        fs::read_to_string(&mine)
            .ok()
            .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
            .and_then(|v| v.get("started").and_then(serde_json::Value::as_str).map(str::to_owned))
            .unwrap_or_else(|| "?".to_owned())
    } else {
        "?".to_owned()
    };
    if held {
        fs::remove_file(&mine).with_context(|| format!("no se pudo quitar {}", mine.display()))?;
    }
    let mut log = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("history.log"))
        .context("no se pudo abrir history.log")?;
    writeln!(log, "{}\t{session}\t{target}\texit={exit}\tstarted={started}", iso(now))
        .context("no se pudo escribir history.log")?;
    let (active, stale) = read_slots(dir, now);
    Ok(format!(
        "{}  {session}  {target}  exit={exit}\n{}",
        if held { "RELEASED" } else { "NO SLOT WAS HELD" },
        describe(&active, &stale, &live_now().0)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(img: &str, pid: u32, ppid: u32) -> Proc {
        (img.to_owned(), pid, ppid)
    }

    #[test]
    fn the_slot_name_is_the_one_the_script_gives() {
        // from `python -c` over build_slots.slug("sounding", "sounding/deliver-ready"), run 2026-12-16
        assert_eq!(
            slug("sounding", "sounding/deliver-ready"),
            format!("sounding--sounding_deliver-ready-{}", &hex_of("sounding\0sounding/deliver-ready")[..12])
        );
        assert_ne!(slug("agent one", "t"), slug("agent_one", "t"));
        assert!(slug(&"x".repeat(300), "t").len() <= 120 + 13);
    }

    fn hex_of(s: &str) -> String {
        Sha256::digest(s.as_bytes())
            .iter()
            .fold(String::new(), |mut o, b| {
                let _ = write!(o, "{b:02x}");
                o
            })
    }

    #[test]
    fn one_cargo_tree_is_one_build_and_a_go_counts_only_while_it_compiles() {
        let procs = [
            p("task", 1, 0),
            p("cargo", 2, 1), // rustup's proxy
            p("cargo", 3, 2), // the real cargo
            p("cargo-clippy", 4, 3),
            p("cargo", 5, 4), // clippy's cargo: still one build
            p("rustc", 6, 5),
            p("go", 10, 1),   // a go run that only serves
            p("go", 11, 1),
            p("compile", 12, 11),
            p("link", 13, 11),
            p("cargo", 20, 0), // a second build
        ];
        let live = count(&procs);
        assert_eq!(live.builds, 3, "{live:?}");
        assert_eq!((live.cargo, live.rustc, live.go, live.link), (4, 1, 2, 1));
    }

    #[test]
    fn a_parent_cycle_does_not_loop() {
        let procs = [p("x", 1, 2), p("y", 2, 1), p("cargo", 3, 1)];
        assert_eq!(count(&procs).builds, 1);
    }

    #[test]
    fn times_go_both_ways_and_offsets_count() {
        let t = parse_iso("2026-12-16T12:34:56+00:00").expect("parsed");
        assert_eq!(iso(t), "2026-12-16T12:34:56+00:00");
        assert_eq!(parse_iso("2026-12-16T09:34:56-03:00"), Some(t));
        assert_eq!(parse_iso("2026-12-16T12:34:56.123456+00:00"), Some(t));
        assert_eq!(parse_iso("2026-12-16T12:34:56Z"), Some(t));
        assert_eq!(iso(0), "1970-01-01T00:00:00+00:00");
        assert_eq!(parse_iso("2024-02-29T00:00:00+00:00").map(iso).as_deref(), Some("2024-02-29T00:00:00+00:00"));
        for bad in ["", "T", "2026-13-01T00:00:00+00:00", "2026-12-16", "2026-12-16T25:00:00+00:00", "x-1-1T0:0:0Z"] {
            assert_eq!(parse_iso(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_held_slot_is_granted_again_and_the_count_is_the_larger_of_files_and_live_builds() {
        assert_eq!(decide(true, 5, 9), None);
        assert_eq!(decide(false, 1, 0), Some(1));
        assert_eq!(decide(false, 0, 2), Some(2));
        assert_eq!(decide(false, 2, -1), Some(2));
        assert_eq!(decide(false, 0, -1), Some(0));
    }

    #[test]
    fn acquire_waits_at_two_and_release_frees_and_logs() {
        let dir = std::env::temp_dir().join(format!("sounding-slots-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("dir");
        let now = now_secs();
        for (s, t) in [("a", "x/1"), ("b", "x/2")] {
            let body = serde_json::json!({"session": s, "target": t, "jobs": 2, "started": iso(now)});
            fs::write(dir.join(format!("{}.json", slug(s, t))), body.to_string()).expect("slot");
        }
        // a third caller waits while two slots are held (the live builds can only add)
        let a = acquire(&dir, "c", "x/3", 2).expect("asked");
        assert!(!a.go && a.text.starts_with("WAIT"), "{}", a.text);
        // a holder asking again is told GO
        let again = acquire(&dir, "a", "x/1", 2).expect("asked");
        assert!(again.go && again.text.contains("slot already held"), "{}", again.text);
        let r = release(&dir, "a", "x/1", "0").expect("released");
        assert!(r.starts_with("RELEASED  a  x/1  exit=0"), "{r}");
        let none = release(&dir, "a", "x/1", "0").expect("released");
        assert!(none.starts_with("NO SLOT WAS HELD"), "{none}");
        let log = fs::read_to_string(dir.join("history.log")).expect("log");
        assert_eq!(log.lines().count(), 2);
        assert!(log.lines().next().is_some_and(|l| l.contains("\ta\tx/1\texit=0\tstarted=2")));
        // a stale slot does not count
        let old = serde_json::json!({"session": "d", "target": "x/4", "jobs": 2, "started": iso(now - 5 * 3600)});
        fs::write(dir.join(format!("{}.json", slug("d", "x/4"))), old.to_string()).expect("slot");
        let (active, stale) = read_slots(&dir, now);
        assert_eq!((active.len(), stale.len()), (1, 1));
        assert!(acquire(&dir, "c", "x/3", 3).is_err(), "-j3 is refused");
        let _ = fs::remove_dir_all(&dir);
    }
}
