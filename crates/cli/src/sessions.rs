//! `sounding sessions`: the harness sessions the person keeps (claude, codex), each with its name and folder, saved
//! in the index, listed with which ones are open now, and opened from a menu, one Windows Terminal tab each,
//! continuing its last conversation.
//!
//! A claude session is opened as `claude --continue --remote-control <name> <its arguments>`; a codex session as
//! `codex resume --last <its arguments>`. The tab runs PowerShell or `cmd`, which stays open when the harness ends;
//! after opening a claude tab, `open` waits for the session to appear in claude's registry and says whether it did.
//! Whether a claude session is open is read from the harness's own registry
//! (`~/.claude/sessions/<pid>.json`, the record's `name` and a live `pid`); codex keeps no such registry, so a
//! codex session is never reported as open.

use std::fmt::Write as _;
use std::io::{BufRead as _, IsTerminal as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context as _, Result, bail};
use index::Index;
use serde::{Deserialize, Serialize};

/// The harnesses a session can run.
const HARNESSES: [&str; 2] = ["claude", "codex"];

/// A session the person keeps.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Saved {
    pub name: String,
    pub dir: PathBuf,
    pub harness: String,
    /// The person's own arguments for the harness, after the ones Sounding gives.
    #[serde(default)]
    pub args: Vec<String>,
    /// The last time a `sounding sessions` command saw it open, in seconds since 1970 (UTC). What `restore` reads to
    /// know which sessions were open before the machine restarted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_open: Option<u64>,
    /// The process claude registered the last time `sessions open` opened it: which live session is this one when
    /// another saved session shares its folder (rule 1 of `match_live`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opened_pid: Option<u64>,
}

/// What `sounding sessions` was asked.
pub enum Action {
    List {
        json: bool,
    },
    Add {
        name: String,
        dir: PathBuf,
        harness: String,
        args: Vec<String>,
    },
    Remove {
        name: String,
    },
    Open {
        names: Vec<String>,
        all: bool,
        /// Open a session the registry says is already open.
        force: bool,
        /// Print the commands and open nothing.
        dry_run: bool,
        /// The shell the tab runs: `powershell` or `cmd`.
        shell: String,
    },
    /// After a restart: the saved sessions, with those seen open in the `hours` before the machine started marked;
    /// the person confirms or changes the marks, and the marked ones are opened.
    Restore {
        /// Open the marked ones without asking.
        yes: bool,
        dry_run: bool,
        shell: String,
        hours: u64,
    },
    /// Records which saved sessions are open now, and says nothing (for a hook at session start).
    Seen,
}

/// The clock, in seconds since 1970.
fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// When the machine started, in seconds since 1970: the clock less the time Windows has been running.
#[allow(unsafe_code)]
fn boot_secs() -> u64 {
    // SAFETY: GetTickCount64 takes no argument and only reads the milliseconds since the system started.
    let up_ms = unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount64() };
    now_secs().saturating_sub(up_ms / 1000)
}

/// Writes `at` as the last time each saved session open now was seen open. Returns whether any changed.
fn note_open(all: &mut [Saved], open: &[Live], at: u64) -> bool {
    let saved = all.to_vec();
    let mut changed = false;
    for s in all.iter_mut() {
        if is_open(s, open, &saved) {
            s.last_open = Some(at);
            changed = true;
        }
    }
    changed
}

/// For each saved session, whether `restore` marks it: it is not open now, and it was last seen open in the `window`
/// seconds before `boot` (the record of a session seen after the start is of this run, not of the last one).
fn restore_marks(all: &[Saved], open: &[Live], boot: u64, window: u64) -> Vec<bool> {
    let saved = all.to_vec();
    all.iter()
        .map(|s| {
            !is_open(s, open, &saved)
                && s.last_open
                    .is_some_and(|t| t < boot && t >= boot.saturating_sub(window))
        })
        .collect()
}

/// What the person typed at the restore menu: Enter keeps the marks, `n` marks none, numbers and ranges mark only
/// those. `None` when it is not understood.
fn restore_pick(input: &str, marks: &[bool]) -> Option<Vec<usize>> {
    let t = input.trim();
    if t.is_empty() {
        return Some((0..marks.len()).filter(|&i| marks[i]).collect());
    }
    if t.eq_ignore_ascii_case("n") {
        return Some(Vec::new());
    }
    pick(t, marks.len())
}

/// The saved sessions, in the order they were added.
fn load(idx: &Index) -> Result<Vec<Saved>> {
    match idx.setting(index::SETTING_SESSIONS)? {
        Some(text) => serde_json::from_str(&text).context("las sesiones guardadas no se leen"),
        None => Ok(Vec::new()),
    }
}

fn store(idx: &Index, all: &[Saved]) -> Result<()> {
    let text = if all.is_empty() {
        String::new()
    } else {
        serde_json::to_string(all)?
    };
    idx.set_setting(index::SETTING_SESSIONS, &text)?;
    Ok(())
}

/// Points every saved session whose folder is `old` or inside it at the same place under `new` (a repository moved).
/// Returns how many; with `apply` false nothing is written and the count is what would change.
///
/// # Errors
/// The saved sessions cannot be read or written.
pub(crate) fn repoint(idx: &Index, old: &Path, new: &Path, apply: bool) -> Result<usize> {
    let mut all = load(idx)?;
    let mut n = 0;
    for s in &mut all {
        if let Some(dir) = rebased(&s.dir, old, new) {
            s.dir = dir;
            n += 1;
        }
    }
    if apply && n > 0 {
        store(idx, &all)?;
    }
    Ok(n)
}

/// The saved sessions whose folder is on disk under one of `folders`, for the command about to remove worktrees there.
///
/// # Errors
/// The saved sessions cannot be read.
pub(crate) fn present_under(idx: &Index, folders: &[PathBuf]) -> Result<Vec<Saved>> {
    let mut all = load(idx)?;
    all.retain(|s| {
        s.dir.is_dir()
            && folders
                .iter()
                .any(|f| organize::is_under(&s.dir.to_string_lossy(), &f.to_string_lossy()))
    });
    Ok(all)
}

/// Drops the saved sessions of `before` ([`present_under`], read before the removal) whose folder went with it
/// (BUG-219). One whose folder was already gone before is not of `before` and stays, marked in the list. Returns the
/// names dropped.
///
/// # Errors
/// The saved sessions cannot be read or written.
pub(crate) fn forget_gone(idx: &Index, before: &[Saved]) -> Result<Vec<String>> {
    let (gone, left): (Vec<Saved>, Vec<Saved>) = load(idx)?.into_iter().partition(|s| {
        before.iter().any(|b| b.name == s.name && b.dir == s.dir)
            && organize::folder_is_gone(&s.dir)
    });
    if !gone.is_empty() {
        store(idx, &left)?;
    }
    Ok(gone.into_iter().map(|s| s.name).collect())
}

/// The form of `p` in which two paths Windows takes as one are the same text.
fn fold(p: &Path) -> String {
    p.to_string_lossy()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase()
}

/// Where `dir` is once `old` is renamed to `new`; `None` when `dir` is neither `old` nor inside it.
fn rebased(dir: &Path, old: &Path, new: &Path) -> Option<PathBuf> {
    let (old_l, dir_l) = (fold(old), fold(dir));
    if dir_l != old_l && !dir_l.starts_with(&format!("{old_l}\\")) {
        return None;
    }
    // ASCII lowercasing keeps byte offsets, so the tail is cut from the original text
    let dir = dir.to_string_lossy().replace('/', "\\");
    let tail = dir.trim_end_matches('\\').get(old_l.len()..).unwrap_or("");
    Some(PathBuf::from(format!("{}{tail}", new.display())))
}

/// A name is what the tab is titled and what other sessions address it by: letters, digits, `-` and `_`.
fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 40
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Whether `text` can travel through Windows Terminal and `cmd /k` as one argument: neither parser's own characters
/// (`;` separates commands for the terminal; `&`, `|`, `<`, `>`, `^`, `%`, `"` and a line break mean something to cmd).
fn travels(text: &str) -> bool {
    !text
        .chars()
        .any(|c| matches!(c, ';' | '&' | '|' | '<' | '>' | '^' | '%' | '"') || c.is_control())
}

/// Why `s` cannot be opened as it is saved, if anything.
fn refusal(s: &Saved) -> Option<String> {
    if !valid_name(&s.name) {
        return Some(format!("nombre no válido «{}»", s.name));
    }
    if !HARNESSES.contains(&s.harness.as_str()) {
        return Some(format!("harness «{}»: usa claude o codex", s.harness));
    }
    if !travels(&s.dir.display().to_string()) {
        return Some(format!(
            "la carpeta lleva un carácter que el terminal interpreta: {}",
            s.dir.display()
        ));
    }
    s.args
        .iter()
        .find(|a| !travels(a) || !travels_powershell(a))
        .map(|a| format!("el argumento «{a}» lleva un carácter que el terminal, cmd o PowerShell interpretan (; & | < > ^ % \" $ ` ' ( ) {{ }} # @ ,)"))
}

/// Whether `text` reaches the harness as written when PowerShell reads it after `-Command`: none of the characters
/// PowerShell gives a meaning to. The folder does not go through the shell, so only the arguments are asked this.
fn travels_powershell(text: &str) -> bool {
    !text.chars().any(|c| {
        matches!(
            c,
            '$' | '`' | '\'' | '(' | ')' | '{' | '}' | '#' | '@' | ','
        )
    })
}

/// The shells a tab can run the harness in.
pub const SHELLS: [&str; 2] = ["powershell", "cmd"];

/// The program and the arguments that make `shell` run a command and stay open after it. PowerShell is `pwsh` when
/// it is installed, Windows PowerShell otherwise.
fn shell_prefix(shell: &str) -> Vec<String> {
    if shell == "cmd" {
        return vec!["cmd".to_owned(), "/k".to_owned()];
    }
    let exe = if crate::newproject::on_path("pwsh").is_some() {
        "pwsh"
    } else {
        "powershell"
    };
    vec![
        exe.to_owned(),
        "-NoLogo".to_owned(),
        "-NoExit".to_owned(),
        "-Command".to_owned(),
    ]
}

/// The folder under `projects` (claude's `~/.claude/projects`) where claude keeps the conversations of `dir`: the
/// path with every character that is not a letter or a digit turned into `-`.
pub(crate) fn conversation_folder(projects: &Path, dir: &Path) -> PathBuf {
    projects.join(
        dir.display()
            .to_string()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect::<String>(),
    )
}

/// Whether the conversation file `file` is one `claude --continue` goes on with: one of its first lines says it was
/// held at the terminal (`"entrypoint":"cli"`). A conversation of a run without a terminal (`sdk-cli`) is left out
/// by claude, and `--continue` then ends at once.
fn is_resumable(file: &Path) -> bool {
    use std::io::BufRead;
    std::fs::File::open(file).is_ok_and(|f| {
        std::io::BufReader::new(f)
            .lines()
            .take(40)
            .map_while(Result::ok)
            .any(|l| l.contains(r#""entrypoint":"cli""#))
    })
}

/// Whether claude has a conversation of `dir` to continue: a resumable `.jsonl` in its folder under `projects`.
fn has_conversation(projects: &Path, dir: &Path) -> bool {
    std::fs::read_dir(conversation_folder(projects, dir)).is_ok_and(|entries| {
        entries.flatten().any(|e| {
            let p = e.path();
            p.extension().and_then(|x| x.to_str()) == Some("jsonl") && is_resumable(&p)
        })
    })
}

/// Whether `s` has a conversation to go on with. Claude: read from its conversations. Codex keeps no record by
/// folder that is read here, so it is always asked to resume.
fn resumes(s: &Saved) -> bool {
    if s.harness != "claude" {
        return true;
    }
    claude_projects().is_some_and(|projects| has_conversation(&projects, &s.dir))
}

/// Claude's `~/.claude/projects` of this account. Always `None` in this crate's tests, which therefore never read or
/// rename anything of the person's: they pass a temporary folder to the functions that take one.
pub(crate) fn claude_projects() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    std::env::var_os("USERPROFILE").map(|home| Path::new(&home).join(".claude").join("projects"))
}

/// The first folder the conversation `file` names (`cwd`) in its first lines.
///
/// # Errors
/// The file cannot be read.
fn first_cwd(file: &Path) -> std::io::Result<Option<String>> {
    for line in std::io::BufReader::new(std::fs::File::open(file)?)
        .lines()
        .take(40)
    {
        let cwd = serde_json::from_str::<serde_json::Value>(&line?)
            .ok()
            .and_then(|v| v.get("cwd")?.as_str().map(str::to_owned));
        if cwd.is_some() {
            return Ok(cwd);
        }
    }
    Ok(None)
}

/// Why the conversation folder `folder` cannot be taken as `dir`'s alone, if it cannot: a conversation in it names
/// another folder, none names one, or one cannot be read.
fn not_only_of(folder: &Path, dir: &Path) -> Option<String> {
    let unread = |p: &Path, e: std::io::Error| format!("no se pudo leer {}: {e}", p.display());
    let entries = match std::fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(e) => return Some(unread(folder, e)),
    };
    let mut named = false;
    for entry in entries {
        let file = match entry {
            Ok(entry) => entry.path(),
            Err(e) => return Some(unread(folder, e)),
        };
        if file.extension().and_then(|x| x.to_str()) != Some("jsonl") {
            continue;
        }
        match first_cwd(&file) {
            Err(e) => return Some(unread(&file, e)),
            Ok(Some(cwd)) if fold(Path::new(&cwd)) != fold(dir) => {
                return Some(format!(
                    "{} guarda una conversación de {cwd}",
                    folder.display()
                ));
            }
            Ok(cwd) => named |= cwd.is_some(),
        }
    }
    (!named).then(|| {
        format!(
            "ninguna conversación de {} dice de qué carpeta es",
            folder.display()
        )
    })
}

/// What a repository move does, or with a dry run would do, with claude's conversations.
#[derive(Debug, Default)]
pub(crate) struct Conversations {
    /// Lines for the report, each starting with a line break; empty when there is nothing to say.
    pub(crate) lines: String,
    /// Renames that failed, each with what to do.
    pub(crate) failed: Vec<String>,
}

/// Renames, under `projects`, the conversation folder of `old` to the one of `new`, and likewise for the folder of
/// each saved session inside `old`, so that `sessions open` finds them after a repository move. With `apply` false
/// nothing is renamed. Call it before [`repoint`], which changes the saved folders it reads. Nothing is merged,
/// overwritten or deleted.
///
/// The folder's name loses information (`a-b` and `a\b` give the same one), so a folder is renamed only when its
/// conversations say it is of that folder alone: each `.jsonl` is read for the folder it names (`cwd`), and nothing
/// else of its content is printed. Folders are never matched by prefix, so conversations of a subfolder with no
/// saved session stay under the old name.
///
/// # Errors
/// The saved sessions cannot be read.
pub(crate) fn move_conversations(
    idx: &Index,
    projects: &Path,
    old: &Path,
    new: &Path,
    apply: bool,
) -> Result<Conversations> {
    let mut pairs = vec![(old.to_path_buf(), new.to_path_buf())];
    pairs.extend(
        load(idx)?
            .into_iter()
            .filter_map(|s| rebased(&s.dir, old, new).map(|to| (s.dir, to))),
    );
    let key = |dir: &Path| fold(&conversation_folder(projects, dir));
    let mut done = Conversations::default();
    let mut seen = std::collections::BTreeSet::new();
    let mut moved = 0_usize;
    for (dir, to_dir) in pairs {
        let from_key = key(&dir);
        let from = conversation_folder(projects, &dir);
        if from_key == key(&to_dir) || !from.is_dir() || !seen.insert(from_key.clone()) {
            continue;
        }
        let to = conversation_folder(projects, &to_dir);
        if to.exists() {
            let _ = write!(
                done.lines,
                "\n  conversaciones de claude sin mover: {} ya existe y no se mezcla con {}",
                to.display(),
                from.display()
            );
        } else if let Some(why) = not_only_of(&from, &dir) {
            let _ = write!(done.lines, "\n  conversaciones de claude sin mover: {why}");
        } else if let Some(e) = apply.then(|| std::fs::rename(&from, &to).err()).flatten() {
            done.failed.push(format!(
                "conversaciones de claude: {e}; se repara cerrando las sesiones de esa carpeta y renombrando {} a {}",
                from.display(),
                to.display()
            ));
        } else {
            moved += 1;
        }
    }
    if moved > 0 {
        let went = if apply { "fueron" } else { "irían" };
        let _ = write!(
            done.lines,
            "\n  conversaciones de claude: {went} con la carpeta (carpetas de conversaciones: {moved})"
        );
    }
    Ok(done)
}

/// The harness's command line for `s`, without the terminal around it. With `resume` it goes on with the folder's
/// last conversation; without, claude starts a new one (in a folder with no conversation `--continue` ends at once
/// and the tab is left at a prompt).
#[must_use]
pub fn harness_command(s: &Saved, resume: bool) -> Vec<String> {
    let mut v = vec![s.harness.clone()];
    if s.harness == "codex" {
        if resume {
            v.extend(["resume".to_owned(), "--last".to_owned()]);
        }
    } else {
        if resume {
            v.push("--continue".to_owned());
        }
        v.extend(["--remote-control".to_owned(), s.name.clone()]);
    }
    v.extend(s.args.iter().cloned());
    v
}

/// The arguments given to `wt` to open `s` in a new tab of the current window, the harness run by `shell`
/// (`powershell` or `cmd`), which stays open when the harness ends.
#[must_use]
pub fn tab_arguments(s: &Saved, resume: bool, shell: &str) -> Vec<String> {
    let mut v = vec![
        "-w".to_owned(),
        "0".to_owned(),
        "new-tab".to_owned(),
        "--title".to_owned(),
        s.name.clone(),
        "-d".to_owned(),
        s.dir.display().to_string(),
    ];
    v.extend(shell_prefix(shell));
    let harness = harness_command(s, resume);
    if shell == "cmd" {
        v.extend(harness);
    } else {
        v.extend(harness.into_iter().map(|a| powershell_word(&a)));
    }
    v
}

/// `arg` as one word of the line PowerShell reads after `-Command`: it joins what it is given with spaces and parses
/// the result, so an argument with a space, or an empty one, goes between single quotes (BUG-183). A single quote
/// never comes inside one: [`refusal`] turns it away.
fn powershell_word(arg: &str) -> String {
    if arg.is_empty() || arg.contains(char::is_whitespace) {
        format!("'{arg}'")
    } else {
        arg.to_owned()
    }
}

/// What the person typed at the menu, as positions in a list of `n`: numbers and ranges (`1 3`, `2-4`, `1,5`),
/// `a` or `*` for all. `None` when any part is not one of those or is out of range; an empty line chooses nothing.
#[must_use]
pub fn pick(input: &str, n: usize) -> Option<Vec<usize>> {
    let input = input.trim();
    if input.eq_ignore_ascii_case("a") || input == "*" {
        return Some((0..n).collect());
    }
    let mut out: Vec<usize> = Vec::new();
    for part in input
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|p| !p.is_empty())
    {
        let (from, to) = match part.split_once('-') {
            Some((a, b)) => (a.parse::<usize>().ok()?, b.parse::<usize>().ok()?),
            None => {
                let x = part.parse::<usize>().ok()?;
                (x, x)
            }
        };
        if from == 0 || to < from || to > n {
            return None;
        }
        for i in from..=to {
            if !out.contains(&(i - 1)) {
                out.push(i - 1);
            }
        }
    }
    Some(out)
}

/// The names the claude registry in `registry` holds, each with its process id.
fn registry_names(registry: &Path) -> Vec<(String, u64, String)> {
    let Ok(entries) = std::fs::read_dir(registry) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for e in entries.flatten() {
        let p = e.path();
        if p.extension().and_then(|x| x.to_str()) != Some("json") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&p) else {
            continue;
        };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else {
            continue;
        };
        if let (Some(name), Some(pid)) = (
            v.get("name").and_then(|x| x.as_str()),
            v.get("pid").and_then(serde_json::Value::as_u64),
        ) {
            let cwd = v.get("cwd").and_then(|x| x.as_str()).unwrap_or("");
            out.push((name.to_owned(), pid, cwd.to_owned()));
        }
    }
    out
}

/// A running process: the name of its executable file and its id.
type Process = (String, u64);

/// Whether `image`, the name of an executable file, is one claude runs as.
fn is_claude_image(image: &str) -> bool {
    let image = image.to_ascii_lowercase();
    image.starts_with("claude") || image.starts_with("node")
}

/// The processes running now, read from Windows itself: `tasklist` took minutes on a loaded machine (BUG-191).
///
/// # Errors
/// Fails when Windows does not give the list, or stops before its end.
fn processes() -> Result<Vec<Process>> {
    Ok(snapshot()?
        .into_iter()
        .map(|p| (p.image, u64::from(p.id)))
        .collect())
}

/// A running process as Windows lists it.
pub(crate) struct Running {
    /// The name of its executable file.
    pub(crate) image: String,
    pub(crate) id: u32,
    /// The process that started it, which may have ended.
    pub(crate) parent: u32,
}

/// Every running process.
///
/// # Errors
/// Fails when Windows does not give the list, or stops before its end.
#[allow(unsafe_code)]
pub(crate) fn snapshot() -> Result<Vec<Running>> {
    use windows_sys::Win32::Foundation::{CloseHandle, ERROR_NO_MORE_FILES, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };
    // SAFETY: takes two plain values; the handle it returns is checked before use and closed below.
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snapshot == INVALID_HANDLE_VALUE {
        return Err(std::io::Error::last_os_error()).context("Windows no dio la lista de procesos");
    }
    let mut entry = PROCESSENTRY32W {
        dwSize: u32::try_from(size_of::<PROCESSENTRY32W>())?,
        ..Default::default()
    };
    let mut out = Vec::new();
    // SAFETY: `snapshot` is open and `entry` is a live PROCESSENTRY32W whose `dwSize` is set, as the call asks.
    let mut more = unsafe { Process32FirstW(snapshot, &raw mut entry) };
    while more != 0 {
        let end = entry
            .szExeFile
            .iter()
            .position(|c| *c == 0)
            .unwrap_or(entry.szExeFile.len());
        out.push(Running {
            image: String::from_utf16_lossy(&entry.szExeFile[..end]),
            id: entry.th32ProcessID,
            parent: entry.th32ParentProcessID,
        });
        // SAFETY: as for Process32FirstW above.
        more = unsafe { Process32NextW(snapshot, &raw mut entry) };
    }
    let ended = std::io::Error::last_os_error();
    // SAFETY: `snapshot` is open, and nothing uses it after this.
    unsafe { CloseHandle(snapshot) };
    if ended.raw_os_error() != i32::try_from(ERROR_NO_MORE_FILES).ok() {
        return Err(ended).context("Windows no dio la lista de procesos entera");
    }
    Ok(out)
}

/// A session in claude's registry: the name claude gave it, its process id, its folder.
type Live = (String, u64, String);

fn registry_dir() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE").map(|h| Path::new(&h).join(".claude").join("sessions"))
}

/// Those of `registered` whose process is in `running` and is claude's: a process id is reused, so the name of the
/// executable is read too.
fn still_running(registered: Vec<Live>, running: &[Process]) -> Vec<Live> {
    registered
        .into_iter()
        .filter(|(_, pid, _)| {
            running
                .iter()
                .any(|(image, id)| id == pid && is_claude_image(image))
        })
        .collect()
}

/// The claude sessions open now: those of the registry whose process runs.
///
/// # Errors
/// Fails when the processes cannot be read: an empty answer would read as «no session is open».
fn open_sessions() -> Result<Vec<Live>> {
    let Some(registry) = registry_dir() else {
        return Ok(Vec::new());
    };
    let running = processes().context("no se sabe qué sesiones están abiertas")?;
    Ok(still_running(registry_names(&registry), &running))
}

/// The claude sessions open now, each with the identifier of its conversation.
///
/// # Errors
/// As [`open_sessions`].
pub(crate) fn open_with_id() -> Result<Vec<(String, String)>> {
    let Some(registry) = registry_dir() else {
        return Ok(Vec::new());
    };
    let live = open_sessions()?;
    Ok(std::fs::read_dir(registry)?
        .flatten()
        .filter_map(|e| std::fs::read_to_string(e.path()).ok())
        .filter_map(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .filter(|v| live.iter().any(|l| Some(l.1) == v["pid"].as_u64()))
        .filter_map(|v| {
            Some((
                v["name"].as_str()?.to_owned(),
                v["sessionId"].as_str()?.to_owned(),
            ))
        })
        .collect())
}

/// Whether `cwd`, a folder as claude's registry writes it, is `dir`: Windows paths, compared without case, with
/// either slash and without a slash at the end.
fn same_folder(cwd: &str, dir: &Path) -> bool {
    let norm = |t: &str| {
        t.replace('/', "\\")
            .trim_end_matches('\\')
            .to_ascii_lowercase()
    };
    !cwd.is_empty() && norm(cwd) == norm(&dir.display().to_string())
}

/// The one rule both `sessions list` and `sessions open` use to say which of `cands` is `s` (wave 5 item 5.1,
/// BUG-137), in this order:
/// 1. the process `open` saw claude register for `s` (`opened_pid`), still in its folder;
/// 2. the one under its name;
/// 3. the one in its folder, only when no other of `rivals` could claim it: one whose name is a rival's, or whose
///    process a rival recorded, is that rival's; and a rival in the same folder that has no session of its own by
///    rule 1 or 2 makes the folder a tie, which goes to nobody.
///
/// `rivals` are the saved sessions `list` shows, or the ones `open` is opening.
fn match_live<'a>(s: &Saved, cands: &[&'a Live], rivals: &[Saved]) -> Option<&'a Live> {
    let own = |r: &Saved, l: &Live| {
        (r.opened_pid == Some(l.1) && same_folder(&l.2, &r.dir)) || l.0 == r.name
    };
    if let Some(l) = cands
        .iter()
        .find(|l| s.opened_pid == Some(l.1) && same_folder(&l.2, &s.dir))
        .or_else(|| cands.iter().find(|l| l.0 == s.name))
    {
        return Some(*l);
    }
    let others: Vec<&Saved> = rivals
        .iter()
        .filter(|r| r.name != s.name && r.harness == "claude")
        .collect();
    let tie = others.iter().any(|r| {
        same_folder(&r.dir.display().to_string(), &s.dir) && !cands.iter().any(|l| own(r, l))
    });
    if tie {
        return None;
    }
    cands
        .iter()
        .find(|l| same_folder(&l.2, &s.dir) && !others.iter().any(|r| own(r, l)))
        .copied()
}

/// The open session that is `s`, by [`match_live`]. Claude registers a continued conversation under the name that
/// conversation already had, which need not be the saved one.
fn opened_as<'a>(s: &Saved, open: &'a [Live], saved: &[Saved]) -> Option<&'a Live> {
    if s.harness != "claude" {
        return None;
    }
    match_live(s, &open.iter().collect::<Vec<_>>(), saved)
}

/// The open sessions that are no saved session, by name or by folder: name and folder, in name order.
fn unsaved(all: &[Saved], open: &[Live]) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = open
        .iter()
        .filter(|live| !all.iter().any(|s| opened_as(s, open, all) == Some(*live)))
        .map(|(name, _, cwd)| (name.clone(), cwd.clone()))
        .collect();
    v.sort();
    v
}

fn is_open(s: &Saved, open: &[Live], saved: &[Saved]) -> bool {
    opened_as(s, open, saved).is_some()
}

fn table(all: &[Saved], open: &[Live]) -> String {
    let saved = all.to_vec();
    let w = all.iter().map(|s| s.name.len()).max().unwrap_or(0);
    let mut out = String::new();
    for (i, s) in all.iter().enumerate() {
        let live = opened_as(s, open, &saved);
        let other = live
            .filter(|(name, _, _)| name != &s.name)
            .map(|(name, _, _)| format!("  (claude la llama {name})"))
            .unwrap_or_default();
        let gone = if organize::folder_is_gone(&s.dir) {
            "  (la carpeta ya no existe)"
        } else {
            ""
        };
        out.push_str(&format!(
            "{:>3}  {:<w$}  {:<6}  {:<8}  {}{gone}{other}\n",
            i + 1,
            s.name,
            s.harness,
            if live.is_some() { "abierta" } else { "" },
            s.dir.display()
        ));
    }
    out
}

/// How long a claude session is given to appear in claude's registry after its tab is opened, in seconds.
const REGISTER_WAIT_SECS: u64 = 20;

/// The session of `now`, the registry read after a tab was opened, that is `s` and whose process was not in
/// `before`, the registry's process ids read before the tab.
fn registered_since<'a>(
    before: &[u64],
    now: &'a [Live],
    s: &Saved,
    saved: &[Saved],
) -> Option<&'a Live> {
    let new: Vec<&Live> = now
        .iter()
        .filter(|(_, pid, _)| !before.contains(pid))
        .collect();
    match_live(s, &new, saved)
}

/// Whether an ancestor of `p` in `now` is claude. A parent id may name a later process that reused it, so the walk
/// is bounded by the length of the list.
fn under_claude(p: &Running, now: &[Running]) -> bool {
    let mut parent = p.parent;
    for _ in 0..now.len() {
        match now.iter().find(|q| q.id == parent) {
            Some(q) if q.image.to_ascii_lowercase().starts_with("claude") => return true,
            Some(q) => parent = q.parent,
            None => return false,
        }
    }
    false
}

/// How many claude processes are running that were not in `before` (the processes read before the tabs were
/// opened) and that `registry` does not hold: a claude waiting at its first question (BUG-54). The new claude is no
/// descendant of ours, so it is known only by being new. One started by another claude is not a tab.
///
/// `None` when it cannot be told that there is none: a new `node` may be claude installed by npm, which does not run
/// as `claude…`, and a new claude registered under a process not in `claimed` (the ones matched to a session) may be
/// one of the missing ones, as when two share a folder.
fn unregistered_claude(
    before: &[Running],
    now: &[Running],
    registry: &[Live],
    claimed: &[(String, u64)],
) -> Option<usize> {
    let is = |p: &Running, name: &str| p.image.to_ascii_lowercase().starts_with(name);
    // a process id is reused, so a process is an old one only with the same image too
    let new: Vec<&Running> = now
        .iter()
        .filter(|p| {
            !before
                .iter()
                .any(|b| b.id == p.id && b.image.eq_ignore_ascii_case(&p.image))
        })
        .filter(|p| !under_claude(p, now))
        .collect();
    let waiting = new
        .iter()
        .filter(|p| is(p, "claude"))
        .filter(|p| !registry.iter().any(|(_, pid, _)| *pid == u64::from(p.id)))
        .count();
    if waiting > 0 {
        return Some(waiting);
    }
    let unknown = new.iter().any(|p| {
        is(p, "node")
            || (is(p, "claude") && !claimed.iter().any(|(_, pid)| *pid == u64::from(p.id)))
    });
    (!unknown).then_some(0)
}

/// What is said of each of the `missing` sessions when the wait ends, from what [`unregistered_claude`] told.
/// With fewer claude processes waiting than sessions missing, it cannot be told which session each one is.
fn not_registered(waiting: Option<usize>, missing: usize) -> String {
    match waiting {
        Some(0) => "la pestaña se abrió y no hay ningún proceso claude nuevo en marcha: terminó o no llegó a arrancar; mira la pestaña".to_owned(),
        Some(n) if n >= missing => format!(
            "claude está en marcha y no se ha registrado en {REGISTER_WAIT_SECS} s: seguramente espera una respuesta tuya en su pestaña"
        ),
        _ => format!(
            "la pestaña se abrió y claude no la registró en {REGISTER_WAIT_SECS} s; mira la pestaña (espera una respuesta tuya o terminó)"
        ),
    }
}

/// One line of progress, shown at once: `open` takes seconds and says what it is doing while it does it.
fn say(line: &str) {
    println!("{line}");
    let _ = std::io::stdout().flush();
}

/// Waits for each of `pending` (claude sessions whose tab was just opened) to appear in claude's registry, saying
/// each one as it appears and, every five seconds, which ones are still missing. Returns the name and process id of each
/// one that appeared; the sessions being opened together are the rivals of [`match_live`]. `running_before`, the
/// processes read before the tabs, tells at the end whether a missing one is waiting or ended; `None` if unread.
fn wait_registered(
    mut pending: Vec<Saved>,
    before: &[u64],
    running_before: Option<&[Running]>,
) -> Vec<(String, u64)> {
    let rivals = pending.clone();
    let mut seen: Vec<(String, u64)> = Vec::new();
    let total = pending.len();
    if total == 0 {
        return Vec::new();
    }
    say(&format!(
        "esperando a que claude registre {total} (hasta {REGISTER_WAIT_SECS} s)"
    ));
    let started = std::time::Instant::now();
    let mut told = 0;
    let mut unread = false;
    while !pending.is_empty() && started.elapsed().as_secs() < REGISTER_WAIT_SECS {
        std::thread::sleep(std::time::Duration::from_secs(1));
        let now = match open_sessions() {
            Ok(now) => now,
            Err(e) => {
                if !unread {
                    say(&format!("  {e:#}; se vuelve a intentar"));
                    unread = true;
                }
                continue;
            }
        };
        pending.retain(|s| match registered_since(before, &now, s, &rivals) {
            Some((name, pid, _)) => {
                let other = if name == &s.name {
                    String::new()
                } else {
                    format!(", claude la llama {name}")
                };
                say(&format!(
                    "  {}: abierta, claude la registró (proceso {pid}{other})",
                    s.name
                ));
                seen.push((s.name.clone(), *pid));
                false
            }
            None => true,
        });
        let secs = started.elapsed().as_secs();
        if !pending.is_empty() && secs / 5 > told {
            told = secs / 5;
            let names: Vec<&str> = pending.iter().map(|s| s.name.as_str()).collect();
            say(&format!("  {secs} s, faltan: {}", names.join(", ")));
        }
    }
    if !pending.is_empty() {
        // the processes first: one that registers between the two reads then counts as registered, not as waiting
        let waiting = running_before.and_then(|then| {
            let now = snapshot().ok()?;
            let registry = registry_names(&registry_dir()?);
            unregistered_claude(then, &now, &registry, &seen)
        });
        let why = not_registered(waiting, pending.len());
        for s in &pending {
            say(&format!("  {}: {why}", s.name));
        }
    }
    let _ = total;
    seen
}

/// What a running claude session puts in its children's environment about itself, as read in one on 2026-11-29
/// (claude 2.1.332). Names a person sets to configure claude (`CLAUDE_CONFIG_DIR`, `CLAUDE_CODE_GIT_BASH_PATH`,
/// `CLAUDE_CODE_USE_*`) are not here: the opened session needs them.
const SESSION_MARKERS: [&str; 10] = [
    "CLAUDECODE",
    "CLAUDE_PID",
    "CLAUDE_CODE_BRIDGE_SESSION_ID",
    "CLAUDE_CODE_CHILD_NOTES_DIR",
    "CLAUDE_CODE_CHILD_SESSION",
    "CLAUDE_CODE_ENTRYPOINT",
    "CLAUDE_CODE_MESSAGING_SOCKET",
    "CLAUDE_CODE_MESSAGING_TOKEN",
    "CLAUDE_CODE_SESSION_ATTENDED",
    "CLAUDE_CODE_SESSION_ID",
];

/// The names among `names` that identify the calling claude session ([`SESSION_MARKERS`], whatever their case,
/// as Windows compares variable names). A tab opened for another session must not receive them.
fn harness_session_vars(
    names: impl Iterator<Item = std::ffi::OsString>,
) -> Vec<std::ffi::OsString> {
    names
        .filter(|name| {
            name.to_str().is_some_and(|n| {
                SESSION_MARKERS
                    .iter()
                    .any(|marker| marker.eq_ignore_ascii_case(n))
            })
        })
        .collect()
}

/// Opens `s` in a new terminal tab. It returns when the terminal took the tab, not when the harness is up.
fn open_tab(s: &Saved, shell: &str) -> Result<()> {
    open_tab_with(s, resumes(s), shell)
}

/// A session name for the folder `dir`: its name with every character [`valid_name`] refuses turned into `-`, cut
/// to the length it allows.
fn tab_name(dir: &Path) -> String {
    let name: String = dir
        .file_name()
        .map(|n| {
            n.to_string_lossy()
                .chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() || c == '_' {
                        c
                    } else {
                        '-'
                    }
                })
                .take(40)
                .collect()
        })
        .unwrap_or_default();
    if name.is_empty() {
        "sesion".to_owned()
    } else {
        name
    }
}

/// The session [`open_new`] opens: `harness` in `dir`, named after the folder, with no arguments of the person.
fn new_session(harness: &str, dir: PathBuf) -> Saved {
    Saved {
        name: tab_name(&dir),
        dir,
        harness: harness.to_owned(),
        args: Vec::new(),
        last_open: None,
        opened_pid: None,
    }
}

/// Opens `harness` on a new conversation in `dir`, in a new terminal tab, under `name` (the saved one, see [`keep`])
/// or, without it, the folder's. Nothing is saved here and the registration is not waited for.
///
/// # Errors
/// Fails when the folder cannot travel to the terminal or does not exist, the harness is not on the PATH, or `wt`
/// cannot be run or refuses.
pub(crate) fn open_new(harness: &str, dir: &Path, name: Option<&str>) -> Result<()> {
    let dir = std::path::absolute(dir).with_context(|| format!("la carpeta {}", dir.display()))?;
    let mut s = new_session(harness, dir);
    if let Some(name) = name {
        name.clone_into(&mut s.name);
    }
    open_tab_with(&s, false, SHELLS[0])
}

/// `base`, or the first of `base-2`, `base-3`… no session of `all` has, cut so that [`valid_name`] takes it.
/// `base` is a [`tab_name`], so ASCII.
fn free_name(base: &str, all: &[Saved]) -> String {
    let mut name = base.to_owned();
    let mut n = 1_usize;
    while all.iter().any(|s| s.name == name) {
        n += 1;
        let suffix = format!("-{n}");
        name = format!("{}{suffix}", &base[..base.len().min(40 - suffix.len())]);
    }
    name
}

/// Saves the session `harness` is about to start in `dir`, as `sessions add` would, and returns its name. A folder
/// already saved for that harness is left as it is, and its name is returned.
///
/// # Errors
/// The saved sessions cannot be read or written, or `add` would refuse this one.
pub(crate) fn keep(idx: &Index, harness: &str, dir: &Path) -> Result<String> {
    let dir = std::path::absolute(dir).with_context(|| format!("la carpeta {}", dir.display()))?;
    let mut all = load(idx)?;
    if let Some(s) = all
        .iter()
        .find(|s| s.harness == harness && fold(&s.dir) == fold(&dir))
    {
        return Ok(s.name.clone());
    }
    let mut new = new_session(harness, dir);
    new.name = free_name(&new.name, &all);
    let name = new.name.clone();
    add(idx, &mut all, new)?;
    Ok(name)
}

/// What `sessions add` does with `new`: checks its name, folder and arguments, replaces the session of that name
/// (keeping when it was last seen open) or appends it, and stores `all`. Returns which of the two it did.
///
/// # Errors
/// The name, the folder, the harness or an argument is refused, or the index cannot be written.
fn add(idx: &Index, all: &mut Vec<Saved>, mut new: Saved) -> Result<&'static str> {
    if !valid_name(&new.name) {
        bail!(
            "nombre no válido «{}»: letras, dígitos, - y _, hasta 40",
            new.name
        );
    }
    new.dir = std::path::absolute(&new.dir)
        .with_context(|| format!("la carpeta {}", new.dir.display()))?;
    if !new.dir.is_dir() {
        bail!("la carpeta no existe: {}", new.dir.display());
    }
    new.last_open = all
        .iter()
        .find(|s| s.name == new.name)
        .and_then(|s| s.last_open);
    if let Some(why) = refusal(&new) {
        bail!("{why}");
    }
    let said = match all.iter_mut().find(|s| s.name == new.name) {
        Some(old) => {
            *old = new;
            "actualizada"
        }
        None => {
            all.push(new);
            "guardada"
        }
    };
    store(idx, all)?;
    Ok(said)
}

/// [`open_tab`] with the caller saying whether the harness goes on with the folder's last conversation.
fn open_tab_with(s: &Saved, resume: bool, shell: &str) -> Result<()> {
    if let Some(why) = refusal(s) {
        bail!("{why}");
    }
    if !s.dir.is_dir() {
        bail!("la carpeta de «{}» no existe: {}", s.name, s.dir.display());
    }
    if crate::newproject::on_path(&s.harness).is_none() {
        bail!("«{}» no está en el PATH", s.harness);
    }
    let mut wt = Command::new("wt");
    wt.args(tab_arguments(s, resume, shell));
    // Run from inside a claude session, the tab would inherit that session's markers and its messaging
    // token: the new claude then saves no transcript and never registers (BUG-101, observed 2026-11-29).
    // What the person set to configure claude stays.
    for name in harness_session_vars(std::env::vars_os().map(|(name, _)| name)) {
        wt.env_remove(name);
    }
    let st = wt.status().context("abriendo Windows Terminal (wt)")?;
    if !st.success() {
        bail!("wt terminó con {st}");
    }
    Ok(())
}

/// `sounding sessions`.
///
/// # Errors
/// Fails when a name or a harness is not valid, a session does not exist, the menu is needed and there is no
/// terminal, a tab cannot be opened, or an action that says or opens sessions cannot read the running processes.
pub fn run(idx: &Index, action: Action) -> Result<String> {
    let mut all = load(idx)?;
    // Every command records which saved sessions are open now: after a restart, `restore` reads that record.
    // Without the list there is nothing to record; only the actions that need it fail.
    let open_now = open_sessions();
    match &open_now {
        Ok(open) => {
            if note_open(&mut all, open, now_secs()) {
                store(idx, &all)?;
            }
        }
        Err(e) => eprintln!("aviso: {e:#}"),
    }
    match action {
        Action::List { json } => {
            let open = open_sessions()?;
            let extra = unsaved(&all, &open);
            if json {
                let names_all = all.clone();
                let mut rows: Vec<serde_json::Value> = all
                    .iter()
                    .map(|s| {
                        serde_json::json!({
                            "name": s.name, "dir": s.dir, "harness": s.harness, "args": s.args,
                            "open": is_open(s, &open, &names_all), "saved": true,
                            "open_as": opened_as(s, &open, &names_all).map(|(name, _, _)| name),
                        })
                    })
                    .collect();
                rows.extend(extra.iter().map(|(name, dir)| {
                    serde_json::json!({
                        "name": name, "dir": dir, "harness": "claude", "args": [],
                        "open": true, "saved": false,
                    })
                }));
                return Ok(serde_json::to_string_pretty(&rows)?);
            }
            let mut out = if all.is_empty() {
                "sin sesiones guardadas: sounding sessions add <nombre> --dir <carpeta>\n"
                    .to_owned()
            } else {
                table(&all, &open)
            };
            if !extra.is_empty() {
                out.push_str(
                    "\nabiertas y sin guardar (sounding sessions add <nombre> --dir <carpeta>):\n",
                );
                for (name, dir) in &extra {
                    out.push_str(&format!("  -  {name}  claude  {dir}\n"));
                }
            }
            Ok(out.trim_end().to_owned())
        }
        Action::Add {
            name,
            dir,
            harness,
            args,
        } => {
            let new = Saved {
                name: name.clone(),
                dir,
                harness,
                args,
                last_open: None,
                opened_pid: None,
            };
            let said = add(idx, &mut all, new)?;
            Ok(format!("{name} {said}"))
        }
        Action::Remove { name } => {
            let before = all.len();
            all.retain(|s| s.name != name);
            if all.len() == before {
                bail!("no hay una sesión «{name}»");
            }
            store(idx, &all)?;
            Ok(format!(
                "{name} quitada de la lista (su carpeta y su conversación no se tocan)"
            ))
        }
        Action::Open {
            names,
            all: every,
            force,
            dry_run,
            shell,
        } => {
            if !SHELLS.contains(&shell.as_str()) {
                bail!("shell «{shell}»: usa powershell o cmd");
            }
            if all.is_empty() {
                bail!("sin sesiones guardadas: sounding sessions add <nombre> --dir <carpeta>");
            }
            let open = open_sessions()?;
            let chosen: Vec<Saved> = if every {
                all.clone()
            } else if names.is_empty() {
                menu(&all, &open)?
            } else {
                let mut v = Vec::new();
                for n in &names {
                    v.push(
                        all.iter()
                            .find(|s| &s.name == n)
                            .cloned()
                            .with_context(|| format!("no hay una sesión «{n}»"))?,
                    );
                }
                v
            };
            open_chosen(idx, &chosen, &all, &open, force, dry_run, &shell)
        }
        Action::Restore {
            yes,
            dry_run,
            shell,
            hours,
        } => {
            let open_now = open_now?;
            if !SHELLS.contains(&shell.as_str()) {
                bail!("shell «{shell}»: usa powershell o cmd");
            }
            let boot = boot_secs();
            let marks = restore_marks(&all, &open_now, boot, hours.saturating_mul(3600));
            let chosen: Vec<Saved> = if yes || !std::io::stdin().is_terminal() {
                all.iter()
                    .zip(&marks)
                    .filter(|(_, m)| **m)
                    .map(|(s, _)| s.clone())
                    .collect()
            } else {
                restore_menu(&all, &open_now, &marks)?
            };
            if chosen.is_empty() && !marks.contains(&true) {
                return Ok(format!(
                    "ninguna sesión guardada se vio abierta en las {hours} h antes del arranque; elige con: sounding sessions open"
                ));
            }
            open_chosen(idx, &chosen, &all, &open_now, false, dry_run, &shell)
        }
        Action::Seen => Ok(String::new()),
    }
}

/// Opens `chosen`, one tab each, saying each step as it happens, and waits for claude to register them.
fn open_chosen(
    idx: &Index,
    chosen: &[Saved],
    saved: &[Saved],
    open: &[Live],
    force: bool,
    dry_run: bool,
    shell: &str,
) -> Result<String> {
    {
        if chosen.is_empty() {
            return Ok("nada elegido".to_owned());
        }
        // Each step is said when it happens: opening several tabs and waiting for claude takes seconds.
        let before: Vec<u64> = registry_dir()
            .as_deref()
            .map(registry_names)
            .unwrap_or_default()
            .into_iter()
            .map(|(_, pid, _)| pid)
            .collect();
        // unread, it only leaves the last line unable to say why a session is missing
        let running_before = snapshot().ok();
        let n = chosen.len();
        let (mut tabs, mut failed, mut skipped) = (0, 0, 0);
        let mut pending: Vec<Saved> = Vec::new();
        for (i, s) in chosen.iter().enumerate() {
            let at = format!("[{}/{n}] {}", i + 1, s.name);
            if let Some(live) = opened_as(s, open, saved).filter(|_| !force) {
                skipped += 1;
                say(&format!(
                    "{at}: ya está abierta (proceso {}); --force la abre otra vez",
                    live.1
                ));
            } else if let Some(why) = refusal(s).filter(|_| dry_run) {
                say(&format!("{at}: no se abriría: {why}"));
            } else if dry_run && organize::folder_is_gone(&s.dir) {
                say(&format!(
                    "{at}: no se abriría: la carpeta {} ya no existe",
                    s.dir.display()
                ));
            } else if dry_run {
                say(&format!(
                    "{at}: wt {}",
                    tab_arguments(s, resumes(s), shell).join(" ")
                ));
            } else {
                let resume = resumes(s);
                say(&format!(
                    "{at}: abriendo pestaña ({shell}), {} en {}",
                    if resume {
                        "sigue su conversación"
                    } else {
                        "conversación nueva"
                    },
                    s.dir.display()
                ));
                match open_tab(s, shell) {
                    Ok(()) => {
                        tabs += 1;
                        if s.harness == "claude" {
                            pending.push(s.clone());
                        } else {
                            say(&format!(
                                "  {}: pestaña abierta ({} no deja registro que leer)",
                                s.name, s.harness
                            ));
                        }
                    }
                    Err(e) => {
                        failed += 1;
                        say(&format!("  {}: no se abrió: {e:#}", s.name));
                    }
                }
            }
        }
        if dry_run {
            return Ok(String::new());
        }
        let waited = pending.len();
        let seen = wait_registered(pending, &before, running_before.as_deref());
        let registered = seen.len();
        // what `list` reads to know which saved session each new process is (rule 1 of [`match_live`])
        if !seen.is_empty() {
            let mut all = load(idx)?;
            for (name, pid) in &seen {
                if let Some(s) = all.iter_mut().find(|s| &s.name == name) {
                    s.opened_pid = Some(*pid);
                }
            }
            store(idx, &all)?;
        }
        Ok(format!(
            "{tabs} pestañas abiertas; claude registró {registered} de {waited}; {skipped} ya estaban abiertas; {failed} no se abrieron"
        ))
    }
}

/// The restore menu: the list with a mark on the sessions open before the restart, one question, the ones chosen.
fn restore_menu(all: &[Saved], open: &[Live], marks: &[bool]) -> Result<Vec<Saved>> {
    for (line, m) in table(all, open).lines().zip(marks) {
        println!("{} {line}", if *m { "[x]" } else { "[ ]" });
    }
    loop {
        print!(
            "¿Cuáles restauro? (Enter = las marcadas [x], n = ninguna, o números y rangos, 2-4, a = todas): "
        );
        std::io::stdout().flush()?;
        let mut line = String::new();
        if std::io::stdin().lock().read_line(&mut line)? == 0 {
            return Ok(Vec::new());
        }
        match restore_pick(&line, marks) {
            Some(ix) => return Ok(ix.into_iter().map(|i| all[i].clone()).collect()),
            None => println!("no lo entendí: Enter, n, o números entre 1 y {}", all.len()),
        }
    }
}

/// The menu: the list, one question, the sessions chosen.
fn menu(all: &[Saved], open: &[Live]) -> Result<Vec<Saved>> {
    if !std::io::stdin().is_terminal() {
        bail!("sin terminal no hay menú: nombra las sesiones o usa --all");
    }
    print!("{}", table(all, open));
    loop {
        print!("¿Cuáles abro? (números, 2-4, a = todas, Enter = ninguna): ");
        std::io::stdout().flush()?;
        let mut line = String::new();
        if std::io::stdin().lock().read_line(&mut line)? == 0 {
            return Ok(Vec::new());
        }
        match pick(&line, all.len()) {
            Some(ix) => return Ok(ix.into_iter().map(|i| all[i].clone()).collect()),
            None => println!("no lo entendí: escribe números entre 1 y {}", all.len()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saved(name: &str, harness: &str, args: &[&str]) -> Saved {
        Saved {
            name: name.to_owned(),
            dir: PathBuf::from(r"B:\somewhere\a folder"),
            harness: harness.to_owned(),
            args: args.iter().map(|a| (*a).to_owned()).collect(),
            last_open: None,
            opened_pid: None,
        }
    }

    /// BUG-219: the list marks the session whose folder is gone, and only that one.
    #[test]
    fn the_list_marks_a_session_with_no_folder() {
        let (mut here, mut gone) = (saved("here", "claude", &[]), saved("gone", "claude", &[]));
        here.dir = std::env::temp_dir();
        gone.dir = std::env::temp_dir().join("sounding-219-no-such-folder");
        let text = table(&[here, gone], &[]);
        let marked: Vec<bool> = text
            .lines()
            .map(|l| l.contains("la carpeta ya no existe"))
            .collect();
        assert_eq!(marked, [false, true], "{text}");
    }

    fn seen(name: &str, at: Option<u64>) -> Saved {
        let mut s = saved(name, "claude", &[]);
        s.dir = PathBuf::from(format!(r"B:\x\{name}"));
        s.last_open = at;
        s
    }

    #[test]
    fn restore_marks_what_was_seen_open_in_the_window_before_the_start_and_is_closed_now() {
        let boot = 100_000;
        let window = 24 * 3600;
        let all = [
            seen("before", Some(boot - 60)),
            seen("edge", Some(boot - window)),
            seen("past_edge", Some(boot - window - 1)),
            seen("after_start", Some(boot + 10)),
            seen("never", None),
            seen("open_now", Some(boot - 60)),
        ];
        let open: Vec<Live> = vec![("open_now".to_owned(), 7, r"B:\x\open_now".to_owned())];
        assert_eq!(
            restore_marks(&all, &open, boot, window),
            [true, true, false, false, false, false]
        );
    }

    #[test]
    fn seeing_sessions_open_writes_the_time_on_those_open_only() {
        let mut all = [seen("a", None), seen("b", Some(5))];
        let open: Vec<Live> = vec![("a".to_owned(), 7, String::new())];
        assert!(note_open(&mut all, &open, 42));
        assert_eq!(all[0].last_open, Some(42));
        assert_eq!(all[1].last_open, Some(5));
        assert!(!note_open(&mut all, &[], 43));
    }

    #[test]
    fn the_restore_menu_keeps_the_marks_on_enter_clears_on_n_and_takes_numbers() {
        let marks = [true, false, true];
        assert_eq!(restore_pick("\r\n", &marks), Some(vec![0, 2]));
        assert_eq!(restore_pick("N", &marks), Some(vec![]));
        assert_eq!(restore_pick("2", &marks), Some(vec![1]));
        assert_eq!(restore_pick("4", &marks), None);
    }

    #[test]
    fn a_saved_session_without_the_record_still_reads_and_does_not_write_it() -> Result<()> {
        let old: Vec<Saved> =
            serde_json::from_str(r#"[{"name":"a","dir":"B:\\a","harness":"claude","args":[]}]"#)?;
        assert_eq!(old[0].last_open, None);
        assert!(!serde_json::to_string(&old)?.contains("last_open"));
        Ok(())
    }

    #[test]
    fn a_claude_session_continues_under_its_name_with_the_persons_arguments_last() {
        let s = saved("specs", "claude", &["--model", "opus"]);
        assert_eq!(
            harness_command(&s, true),
            [
                "claude",
                "--continue",
                "--remote-control",
                "specs",
                "--model",
                "opus"
            ]
        );
    }

    #[test]
    fn a_folder_with_no_conversation_starts_a_new_one_instead_of_continuing() -> Result<()> {
        let s = saved("new", "claude", &["--model", "opus"]);
        assert_eq!(
            harness_command(&s, false),
            ["claude", "--remote-control", "new", "--model", "opus"]
        );
        assert_eq!(harness_command(&saved("x", "codex", &[]), false), ["codex"]);
        let projects = std::env::temp_dir().join(format!("sounding-conv-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&projects);
        let dir = Path::new(r"B:\platform\worktrees\inovacc_prumo_sesion-prumo");
        let folder = conversation_folder(&projects, dir);
        assert_eq!(
            folder.file_name().and_then(|n| n.to_str()),
            Some("B--platform-worktrees-inovacc-prumo-sesion-prumo")
        );
        assert!(!has_conversation(&projects, dir), "no folder");
        std::fs::create_dir_all(&folder)?;
        std::fs::write(folder.join("notes.txt"), "x")?;
        assert!(!has_conversation(&projects, dir), "no conversation file");
        std::fs::write(
            folder.join("no-terminal.jsonl"),
            "{\"type\":\"user\",\"entrypoint\":\"sdk-cli\"}\n",
        )?;
        assert!(
            !has_conversation(&projects, dir),
            "a run without a terminal is not continued"
        );
        std::fs::write(
            folder.join("made-up.jsonl"),
            "{\"type\":\"summary\"}\n{\"type\":\"user\",\"entrypoint\":\"cli\"}\n",
        )?;
        assert!(has_conversation(&projects, dir));
        let _ = std::fs::remove_dir_all(&projects);
        Ok(())
    }

    /// A temporary folder holding `projects` and a repository moved from `acme\tool` to `beta\tool`.
    fn moved_repo(name: &str) -> (PathBuf, PathBuf, PathBuf, PathBuf) {
        let base = std::env::temp_dir().join(format!("sounding-mc-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let old = base.join("acme").join("tool");
        let new = base.join("beta").join("tool");
        (base.join("projects"), old, new, base)
    }

    /// A conversation of `dir` that `claude --continue` goes on with.
    fn converse(projects: &Path, dir: &Path, file: &str) -> Result<PathBuf> {
        let folder = conversation_folder(projects, dir);
        std::fs::create_dir_all(&folder)?;
        let line = serde_json::json!({"cwd": dir.display().to_string(), "entrypoint": "cli"});
        std::fs::write(folder.join(file), format!("{line}\n"))?;
        Ok(folder)
    }

    #[test]
    fn a_move_takes_the_conversations_when_the_new_name_is_free() -> Result<()> {
        let (projects, old, new, base) = moved_repo("free");
        let idx = Index::open_in_memory()?;
        let from = converse(&projects, &old, "a.jsonl")?;

        let dry = move_conversations(&idx, &projects, &old, &new, false)?;
        assert!(dry.lines.contains("irían con la carpeta"), "{}", dry.lines);
        assert!(from.join("a.jsonl").exists() && !has_conversation(&projects, &new));

        let done = move_conversations(&idx, &projects, &old, &new, true)?;
        assert!(
            done.lines.contains("fueron con la carpeta"),
            "{}",
            done.lines
        );
        assert!(done.failed.is_empty(), "{:?}", done.failed);
        assert!(has_conversation(&projects, &new) && !from.exists());
        let _ = std::fs::remove_dir_all(base);
        Ok(())
    }

    #[test]
    fn conversations_under_the_new_name_are_neither_merged_nor_replaced() -> Result<()> {
        let (projects, old, new, base) = moved_repo("taken");
        let idx = Index::open_in_memory()?;
        let from = converse(&projects, &old, "old.jsonl")?;
        let to = converse(&projects, &new, "new.jsonl")?;
        let done = move_conversations(&idx, &projects, &old, &new, true)?;
        assert!(
            done.lines.contains(&from.display().to_string())
                && done.lines.contains(&to.display().to_string()),
            "{}",
            done.lines
        );
        assert!(!done.lines.contains("fueron"), "{}", done.lines);
        assert!(from.join("old.jsonl").exists() && !from.join("new.jsonl").exists());
        assert!(to.join("new.jsonl").exists() && !to.join("old.jsonl").exists());
        let _ = std::fs::remove_dir_all(base);
        Ok(())
    }

    #[test]
    fn without_conversations_nothing_is_said_and_a_longer_named_sibling_stays() -> Result<()> {
        let (projects, old, new, base) = moved_repo("sibling");
        let idx = Index::open_in_memory()?;
        let other = base.join("acme").join("tool-other");
        let kept = converse(&projects, &other, "o.jsonl")?;
        let done = move_conversations(&idx, &projects, &old, &new, true)?;
        assert!(
            done.lines.is_empty() && done.failed.is_empty(),
            "{}",
            done.lines
        );
        assert!(kept.join("o.jsonl").exists());
        let _ = std::fs::remove_dir_all(base);
        Ok(())
    }

    #[test]
    fn a_saved_subfolder_follows_unless_a_sibling_gives_the_same_name() -> Result<()> {
        let (projects, old, new, base) = moved_repo("sub");
        let idx = Index::open_in_memory()?;
        let mut docs = saved("docs", "claude", &[]);
        docs.dir = old.join("docs");
        let mut extra = saved("extra", "claude", &[]);
        extra.dir = old.join("extra");
        store(&idx, &[docs, extra])?;
        converse(&projects, &old.join("docs"), "d.jsonl")?;
        // `acme\tool-extra`, unrelated to `acme\tool\extra`, has the same conversation folder
        let unrelated = base.join("acme").join("tool-extra");
        let shared = converse(&projects, &unrelated, "e.jsonl")?;
        let done = move_conversations(&idx, &projects, &old, &new, true)?;
        assert!(
            has_conversation(&projects, &new.join("docs")),
            "{}",
            done.lines
        );
        assert!(shared.join("e.jsonl").exists(), "{}", done.lines);
        assert!(
            done.lines.contains(&unrelated.display().to_string()),
            "{}",
            done.lines
        );
        let _ = std::fs::remove_dir_all(base);
        Ok(())
    }

    #[test]
    fn a_folder_with_a_conversation_of_another_folder_stays_whole() -> Result<()> {
        let (projects, old, new, base) = moved_repo("mixed");
        let idx = Index::open_in_memory()?;
        let from = converse(&projects, &old, "ours.jsonl")?;
        // same conversation folder as `acme\tool`, neither beside it nor saved
        let other = base.join("acme-tool");
        converse(&projects, &other, "theirs.jsonl")?;
        let done = move_conversations(&idx, &projects, &old, &new, true)?;
        assert!(
            done.lines.contains(&other.display().to_string()),
            "{}",
            done.lines
        );
        assert!(from.join("ours.jsonl").exists() && from.join("theirs.jsonl").exists());
        assert!(!conversation_folder(&projects, &new).exists());
        let _ = std::fs::remove_dir_all(base);
        Ok(())
    }

    #[test]
    fn a_folder_that_names_no_cwd_or_cannot_be_read_stays() -> Result<()> {
        let (projects, old, new, base) = moved_repo("nocwd");
        let idx = Index::open_in_memory()?;
        let from = conversation_folder(&projects, &old);
        std::fs::create_dir_all(&from)?;
        std::fs::write(from.join("a.jsonl"), "{\"entrypoint\":\"cli\"}\n")?;
        let done = move_conversations(&idx, &projects, &old, &new, true)?;
        assert!(
            done.lines.contains("dice de qué carpeta es"),
            "{}",
            done.lines
        );
        assert!(from.join("a.jsonl").exists());

        // a folder where a file is expected cannot be read as one
        converse(&projects, &old, "b.jsonl")?;
        std::fs::create_dir(from.join("c.jsonl"))?;
        let done = move_conversations(&idx, &projects, &old, &new, true)?;
        assert!(done.lines.contains("no se pudo leer"), "{}", done.lines);
        assert!(from.join("b.jsonl").exists());
        assert!(!conversation_folder(&projects, &new).exists());
        let _ = std::fs::remove_dir_all(base);
        Ok(())
    }

    #[test]
    fn a_codex_session_resumes_its_last_conversation() {
        assert_eq!(
            harness_command(&saved("x", "codex", &[]), true),
            ["codex", "resume", "--last"]
        );
    }

    #[test]
    fn the_tab_is_titled_with_the_name_and_starts_in_the_folder() {
        let v = tab_arguments(&saved("docket", "claude", &[]), true, "cmd");
        assert_eq!(
            &v[..9],
            [
                "-w",
                "0",
                "new-tab",
                "--title",
                "docket",
                "-d",
                r"B:\somewhere\a folder",
                "cmd",
                "/k"
            ]
        );
        assert_eq!(v[9], "claude");
    }

    #[test]
    fn a_powershell_tab_stays_open_and_runs_the_harness_as_its_command() {
        let v = tab_arguments(&saved("docket", "claude", &[]), false, "powershell");
        assert!(v[7] == "pwsh" || v[7] == "powershell", "{}", v[7]);
        assert_eq!(&v[8..11], ["-NoLogo", "-NoExit", "-Command"]);
        assert_eq!(&v[11..], ["claude", "--remote-control", "docket"]);
    }

    #[test]
    fn an_argument_with_spaces_reaches_the_harness_as_one_in_both_shells() {
        let s = saved("draw", "claude", &["Lee docs/DRAW.md y trabaja", ""]);
        let v = tab_arguments(&s, false, "powershell");
        assert_eq!(&v[v.len() - 2..], ["'Lee docs/DRAW.md y trabaja'", "''"]);
        // the terminal quotes it for cmd, as for any program
        let v = tab_arguments(&s, false, "cmd");
        assert_eq!(&v[v.len() - 2..], ["Lee docs/DRAW.md y trabaja", ""]);
    }

    #[test]
    fn an_argument_powershell_would_interpret_is_refused() {
        for bad in ["$env:X", "a`b", "a'b", "(x)", "{x}", "#x", "@x", "a,b"] {
            assert!(refusal(&saved("one", "claude", &[bad])).is_some(), "{bad}");
        }
    }

    #[test]
    fn a_session_counts_as_registered_only_under_its_name_and_a_new_process() {
        let now = vec![
            ("prumo".to_owned(), 7, String::new()),
            ("docket".to_owned(), 9, String::new()),
        ];
        let prumo = saved("prumo", "claude", &[]);
        assert_eq!(
            registered_since(&[9], &now, &prumo, &[]).map(|l| l.1),
            Some(7)
        );
        assert!(registered_since(&[7, 9], &now, &prumo, &[]).is_none());
        assert!(registered_since(&[], &now, &saved("lastro", "claude", &[]), &[]).is_none());
    }

    fn proc(image: &str, id: u32, parent: u32) -> Running {
        Running {
            image: image.to_owned(),
            id,
            parent,
        }
    }

    #[test]
    fn a_new_claude_outside_the_registry_is_waiting_and_none_has_ended() {
        let before = [proc("WindowsTerminal.exe", 1, 0)];
        let shell = || proc("powershell.exe", 2, 1);
        let waiting = [shell(), proc("Claude.EXE", 3, 2)];
        assert_eq!(unregistered_claude(&before, &waiting, &[], &[]), Some(1));
        assert_eq!(unregistered_claude(&before, &[shell()], &[], &[]), Some(0));
        // the id was there under another image: it is a new process
        let reused = [proc("notepad.exe", 3, 0)];
        assert_eq!(unregistered_claude(&reused, &waiting, &[], &[]), Some(1));
        // the same process as before is not new
        assert_eq!(unregistered_claude(&waiting, &waiting, &[], &[]), Some(0));
    }

    #[test]
    fn a_registered_claude_or_one_started_by_claude_is_not_waiting() {
        let before = [proc("claude.exe", 10, 0)];
        // a child and a grandchild of a claude that was already there; parents that form a loop end the walk
        let children = [
            proc("claude.exe", 10, 0),
            proc("claude.exe", 11, 10),
            proc("bash.exe", 12, 10),
            proc("claude.exe", 13, 12),
            proc("a.exe", 20, 21),
            proc("b.exe", 21, 20),
        ];
        assert_eq!(unregistered_claude(&before, &children, &[], &[]), Some(0));
        let registry = [("prumo".to_owned(), 3, String::new())];
        let claimed = [("prumo".to_owned(), 3)];
        let two = [proc("claude.exe", 3, 0), proc("claude.exe", 4, 0)];
        assert_eq!(
            unregistered_claude(&before, &two, &registry, &claimed),
            Some(1)
        );
        assert_eq!(
            unregistered_claude(&before, &two[..1], &registry, &claimed),
            Some(0)
        );
        // registered and matched to no session: it may be a missing one, so «ended» is not said
        assert_eq!(
            unregistered_claude(&before, &two[..1], &registry, &[]),
            None
        );
    }

    #[test]
    fn a_new_node_alone_does_not_say_that_claude_ended() {
        let node = [proc("node.exe", 3, 0)];
        assert_eq!(unregistered_claude(&[], &node, &[], &[]), None);
        // the server of another session's claude is not a tab
        let server = [proc("claude.exe", 1, 0), proc("node.exe", 3, 1)];
        assert_eq!(
            unregistered_claude(&server[..1], &server, &[], &[]),
            Some(0)
        );
    }

    #[test]
    fn the_last_line_of_the_wait_says_waiting_ended_or_that_it_cannot_tell() {
        let cannot = not_registered(None, 2);
        assert!(cannot.contains("espera una respuesta tuya o terminó"));
        assert!(not_registered(Some(2), 2).starts_with("claude está en marcha"));
        assert!(not_registered(Some(3), 2).starts_with("claude está en marcha"));
        assert!(not_registered(Some(0), 2).contains("no hay ningún proceso claude nuevo"));
        assert_eq!(not_registered(Some(1), 2), cannot);
    }

    #[test]
    fn open_and_list_name_one_session_alike_when_two_share_its_folder() {
        // wave 5 item 5.1 (BUG-137): saved `a` and `b` in one folder; `b` was already open, then `a` was opened and
        // claude registered it under another name. `list` took the first one in the folder (`b`), `open` the new one
        let mut a = saved("a", "claude", &[]);
        let mut b = saved("b", "claude", &[]);
        a.dir = PathBuf::from(r"B:\shared");
        b.dir = PathBuf::from(r"B:\shared");
        let open = vec![
            ("b".to_owned(), 5, r"B:\shared".to_owned()),
            ("zed".to_owned(), 8, r"B:\shared".to_owned()),
        ];
        let all = [a.clone(), b];
        let names = all.to_vec();
        let from_open =
            registered_since(&[5], &open, &a, std::slice::from_ref(&a)).map(|l| l.0.clone());
        let from_list = opened_as(&a, &open, &names).map(|l| l.0.clone());
        assert_eq!(from_open.as_deref(), Some("zed"));
        assert_eq!(from_list, from_open);
        assert!(table(&all, &open).contains("claude la llama zed"));
        // Codex review of #139: `a` and `b` both closed in one folder and one live session of another name there:
        // it is a tie and goes to neither, until `open` recorded the process it saw for one of them
        let lone = vec![("zed".to_owned(), 8, r"B:\shared".to_owned())];
        let mut b2 = saved("b", "claude", &[]);
        b2.dir = PathBuf::from(r"B:\shared");
        let both = [a.clone(), b2.clone()];
        assert!(opened_as(&a, &lone, &both).is_none());
        assert!(opened_as(&b2, &lone, &both).is_none());
        assert_eq!(unsaved(&both, &lone).len(), 1);
        a.opened_pid = Some(8);
        let both = [a.clone(), b2.clone()];
        assert_eq!(opened_as(&a, &lone, &both).map(|l| l.1), Some(8));
        assert!(opened_as(&b2, &lone, &both).is_none());
        assert!(unsaved(&both, &lone).is_empty());
        // a process `a` recorded is never `b`'s; two opened at once in one folder are a tie; one opened alone gets it
        assert!(registered_since(&[], &lone, &b2, &both).is_none());
        let fresh = [saved("a", "claude", &[]), b2.clone()].map(|mut s| {
            s.dir = PathBuf::from(r"B:\shared");
            s
        });
        assert!(registered_since(&[], &lone, &fresh[0], &fresh).is_none());
        assert!(registered_since(&[], &lone, &fresh[0], &fresh[..1]).is_some());
    }

    #[test]
    fn a_session_claude_registered_under_another_name_is_known_by_its_folder() {
        // seen 2026-11-20: `--continue --remote-control prumo` registered as `inovacc-prumo-sesion-prumo-f8`
        let s = saved("prumo", "claude", &[]);
        let open = vec![
            ("docket".to_owned(), 9, r"B:\other".to_owned()),
            (
                "some-other-name".to_owned(),
                7,
                "b:/somewhere/A folder/".to_owned(),
            ),
        ];
        assert_eq!(opened_as(&s, &open, &[]).map(|l| l.1), Some(7));
        assert_eq!(registered_since(&[9], &open, &s, &[]).map(|l| l.1), Some(7));
        let all = [s];
        assert!(table(&all, &open).contains("abierta"));
        assert!(table(&all, &open).contains("claude la llama some-other-name"));
        assert_eq!(
            unsaved(&all, &open),
            [("docket".to_owned(), r"B:\other".to_owned())]
        );
        assert!(opened_as(&saved("prumo", "codex", &[]), &open, &[]).is_none());
    }

    #[test]
    fn the_processes_read_from_windows_hold_this_one_under_its_own_name() -> Result<()> {
        let exe = std::env::current_exe()?;
        let name = exe
            .file_name()
            .context("no name")?
            .to_string_lossy()
            .into_owned();
        let running = processes()?;
        assert!(
            running.contains(&(name.clone(), u64::from(std::process::id()))),
            "{name} is not in the {} processes read",
            running.len()
        );
        Ok(())
    }

    #[test]
    fn the_menu_reads_numbers_ranges_and_all() {
        assert_eq!(pick("1 3", 4), Some(vec![0, 2]));
        assert_eq!(pick("2-4,1", 4), Some(vec![1, 2, 3, 0]));
        assert_eq!(pick("a", 3), Some(vec![0, 1, 2]));
        assert_eq!(pick("3 3", 3), Some(vec![2]));
        assert_eq!(pick("", 3), Some(vec![]));
    }

    #[test]
    fn the_menu_refuses_what_is_out_of_range_or_not_a_number() {
        assert_eq!(pick("0", 3), None);
        assert_eq!(pick("4", 3), None);
        assert_eq!(pick("3-2", 3), None);
        assert_eq!(pick("dos", 3), None);
    }

    #[test]
    fn a_name_is_letters_digits_dash_and_underscore() {
        assert!(valid_name("lumi-browser_2"));
        assert!(!valid_name(""));
        assert!(!valid_name("a b"));
        assert!(!valid_name("a;b"));
    }

    #[test]
    fn a_tab_opened_for_a_folder_has_a_valid_name_whatever_the_folder_is_called() {
        let dir = PathBuf::from("x").join("mi proyecto.v2 (año)");
        let s = new_session("claude", dir.clone());
        assert_eq!(s.name, "mi-proyecto-v2--a-o-");
        assert_eq!(s.dir, dir);
        assert!(s.args.is_empty());
        assert!(refusal(&s).is_none(), "{:?}", refusal(&s));
        assert_eq!(
            tab_name(&Path::new("x").join("inovacc_sounding_fix")),
            "inovacc_sounding_fix"
        );
        assert_eq!(tab_name(&Path::new("x").join("a".repeat(60))).len(), 40);
        assert!(valid_name(&tab_name(Path::new(r"B:\"))));
    }

    #[test]
    fn a_started_session_is_saved_once_per_folder_and_harness_under_a_free_name() -> Result<()> {
        let idx = Index::open_in_memory()?;
        let base = std::env::temp_dir().join(format!("sounding-keep-{}", std::process::id()));
        let one = base.join("a").join("mi proyecto.v2");
        let two = base.join("b").join("mi proyecto.v2");
        std::fs::create_dir_all(&one)?;
        std::fs::create_dir_all(&two)?;
        assert_eq!(keep(&idx, "claude", &one)?, "mi-proyecto-v2");
        let mut all = load(&idx)?;
        all[0].args = vec!["--model".to_owned(), "opus".to_owned()];
        store(&idx, &all)?;
        // the same folder, written another way: nothing changes, the person's arguments included
        let shouted = PathBuf::from(one.to_string_lossy().to_ascii_uppercase());
        assert_eq!(keep(&idx, "claude", &shouted)?, "mi-proyecto-v2");
        assert_eq!(load(&idx)?, all);
        assert_eq!(keep(&idx, "claude", &two)?, "mi-proyecto-v2-2");
        assert_eq!(keep(&idx, "codex", &one)?, "mi-proyecto-v2-3");
        assert!(keep(&idx, "claude", &base.join("gone")).is_err());
        assert_eq!(load(&idx)?.len(), 3);
        std::fs::remove_dir_all(&base)?;
        // the suffix stays within the 40 characters of a name
        let long = "a".repeat(40);
        assert_eq!(
            free_name(&long, &[saved(&long, "claude", &[])]),
            format!("{}-2", "a".repeat(38))
        );
        Ok(())
    }

    #[test]
    fn an_argument_the_terminal_or_cmd_would_interpret_is_refused_when_saving_and_when_opening()
    -> Result<()> {
        let idx = Index::open_in_memory()?;
        for bad in [
            "x&whoami", "a;b", "a|b", "%PATH%", "a\"b", "a>b", "a^b", "a
b",
        ] {
            let r = run(
                &idx,
                Action::Add {
                    name: "one".to_owned(),
                    dir: std::env::temp_dir(),
                    harness: "claude".to_owned(),
                    args: vec![bad.to_owned()],
                },
            );
            assert!(r.is_err(), "{bad} was saved");
            assert!(refusal(&saved("one", "claude", &[bad])).is_some(), "{bad}");
        }
        assert!(load(&idx)?.is_empty());
        assert_eq!(
            refusal(&saved("one", "claude", &["--model", "a-b_c.1"])),
            None
        );
        Ok(())
    }

    #[test]
    fn only_a_claude_process_with_that_exact_id_counts_as_open() {
        let registered = vec![("prumo".to_owned(), 15352, r"B:\prumo".to_owned())];
        let open =
            |image: &str, pid: u64| still_running(registered.clone(), &[(image.to_owned(), pid)]);
        assert_eq!(open("claude.exe", 15352), registered);
        assert_eq!(open("Claude.EXE", 15352), registered);
        assert_eq!(open("node.exe", 15352), registered);
        assert!(open("notepad.exe", 15352).is_empty());
        assert!(open("claude.exe", 153_520).is_empty());
        assert!(still_running(registered.clone(), &[]).is_empty());
    }

    #[test]
    fn sessions_are_saved_replaced_by_name_and_removed() -> Result<()> {
        let idx = Index::open_in_memory()?;
        let dir = std::env::temp_dir();
        let add = |h: &str| Action::Add {
            name: "one".to_owned(),
            dir: dir.clone(),
            harness: h.to_owned(),
            args: vec![],
        };
        assert_eq!(run(&idx, add("claude"))?, "one guardada");
        assert_eq!(run(&idx, add("codex"))?, "one actualizada");
        let all = load(&idx)?;
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].harness, "codex");
        assert!(run(&idx, add("other")).is_err());
        run(
            &idx,
            Action::Remove {
                name: "one".to_owned(),
            },
        )?;
        assert!(load(&idx)?.is_empty());
        assert_eq!(idx.setting(index::SETTING_SESSIONS)?, None);
        Ok(())
    }

    #[test]
    fn the_registry_gives_each_records_name_and_pid_and_skips_what_is_not_a_record() -> Result<()> {
        let dir = std::env::temp_dir().join(format!("sounding-sessions-{}", std::process::id()));
        std::fs::create_dir_all(&dir)?;
        std::fs::write(dir.join("1.json"), r#"{"pid":41,"name":"made-up"}"#)?;
        std::fs::write(dir.join("2.json"), "not json")?;
        std::fs::write(dir.join("3.key"), r#"{"pid":42,"name":"a-key-file"}"#)?;
        let got = registry_names(&dir);
        std::fs::remove_dir_all(&dir)?;
        assert_eq!(got, [("made-up".to_owned(), 41, String::new())]);
        Ok(())
    }

    #[test]
    fn an_open_session_that_is_not_saved_is_listed_apart_and_a_saved_one_is_not() {
        let all = [saved("kept", "claude", &[]), saved("other", "codex", &[])];
        let open = [
            ("zeta".to_owned(), 1, r"B:\z".to_owned()),
            ("kept".to_owned(), 2, r"B:\k".to_owned()),
            ("other".to_owned(), 3, r"B:\o".to_owned()),
        ];
        assert_eq!(
            unsaved(&all, &open),
            [
                ("other".to_owned(), r"B:\o".to_owned()),
                ("zeta".to_owned(), r"B:\z".to_owned())
            ]
        );
    }

    #[test]
    fn a_tab_does_not_inherit_the_callers_claude_session() {
        let names = [
            "CLAUDECODE",
            "CLAUDE_PID",
            "CLAUDE_CODE_CHILD_SESSION",
            "CLAUDE_CODE_MESSAGING_TOKEN",
            "claude_code_session_id",
            "CLAUDE_CONFIG_DIR",
            "CLAUDE_CODE_GIT_BASH_PATH",
            "CLAUDE_CODE_SESSION_ID_2",
            "CLAUDECOD",
            "",
            "PATH",
            "SOUNDING_DB",
        ];
        let removed = harness_session_vars(names.iter().map(std::ffi::OsString::from));
        assert_eq!(
            removed,
            [
                "CLAUDECODE",
                "CLAUDE_PID",
                "CLAUDE_CODE_CHILD_SESSION",
                "CLAUDE_CODE_MESSAGING_TOKEN",
                "claude_code_session_id"
            ]
            .map(std::ffi::OsString::from)
        );
    }
}
