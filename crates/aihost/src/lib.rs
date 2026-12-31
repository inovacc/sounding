//! Sounding's plugin for AI harnesses, by the aihost standard (`B:\platform\inovacc-shared\specs\aihost`): its
//! commands and skill ([`assets`]) rendered for Claude Code (`04`) and Codex (`05`), installed under the person's home,
//! registered, and diagnosed. CLI-first (`08` R-8.7): the plugin declares no MCP server; its assets reach Sounding
//! through the `sounding` program. Gemini CLI (`06`) is not built: Windows-first products here use Claude Code and
//! Codex.
//!
//! Nothing here reads the real home or spawns a process by itself (`03` R-3.4): every call takes an [`Env`] with the
//! home and a [`Cli`] runner; only the command line passes the real ones.

pub mod assets;

use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::{Map, Value, json};

/// The plugin's name, the product's.
pub const NAME: &str = "sounding";
/// The version follows the content (`02` R-2.9): the crate version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// What the plugin is for, in the harness's plugin list.
pub const DESCRIPTION: &str = "Sounding: create a project in the right organization after a questionnaire, start and finish feature worktrees, clean piled-up branches, and find projects that hold the same code.";

/// What can go wrong; every variant names the operation and the path (`07` R-7.7).
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{asset}: {reason}")]
    Template { asset: String, reason: String },
    #[error("{op} {path}: {source}")]
    Io {
        op: &'static str,
        path: PathBuf,
        source: std::io::Error,
    },
    #[error(
        "{path} no es un objeto JSON ({reason}); no lo sobrescribo: arréglalo a mano y vuelve a instalar"
    )]
    NotAnObject { path: PathBuf, reason: String },
    #[error(
        "en {path}, «{key}» no es {expected}; no lo reemplazo: arréglalo a mano y vuelve a instalar"
    )]
    WrongType {
        path: PathBuf,
        key: String,
        expected: &'static str,
    },
}

pub type Result<T> = std::result::Result<T, Error>;

fn io<'a>(op: &'static str, path: &'a Path) -> impl FnOnce(std::io::Error) -> Error + 'a {
    move |source| Error::Io {
        op,
        path: path.to_path_buf(),
        source,
    }
}

/// The three kinds of asset, from the path (`02` R-2.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Command,
    Agent,
    Skill,
    Unknown,
}

impl Kind {
    #[must_use]
    pub fn of(path: &str) -> Self {
        let parts: Vec<&str> = path.split('/').collect();
        match parts.as_slice() {
            ["commands", f] if f.ends_with(".md") => Self::Command,
            ["agents", f] if f.ends_with(".md") => Self::Agent,
            ["skills", _, ..] => Self::Skill,
            _ => Self::Unknown,
        }
    }
}

/// One asset: its path, frontmatter and body, apart (`02` R-2.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    pub path: &'static str,
    pub frontmatter: &'static str,
    pub body: &'static str,
}

impl Asset {
    #[must_use]
    pub const fn new(path: &'static str, frontmatter: &'static str, body: &'static str) -> Self {
        Self {
            path,
            frontmatter,
            body,
        }
    }

    #[must_use]
    pub fn kind(&self) -> Kind {
        Kind::of(self.path)
    }

    /// The value of a top-level frontmatter field.
    #[must_use]
    pub fn field(&self, key: &str) -> Option<String> {
        self.frontmatter.lines().find_map(|l| {
            let (k, v) = l.split_once(':')?;
            (k.trim() == key && !l.starts_with(' ')).then(|| v.trim().trim_matches('"').to_owned())
        })
    }

    /// The name a command is addressed by (its file name), or a skill's or agent's `name`.
    #[must_use]
    pub fn name(&self) -> String {
        match self.kind() {
            Kind::Command => self
                .path
                .trim_start_matches("commands/")
                .trim_end_matches(".md")
                .to_owned(),
            _ => self.field("name").unwrap_or_default(),
        }
    }
}

/// The harnesses this plugin is built for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Host {
    Claude,
    Codex,
}

impl Host {
    pub const ALL: [Self; 2] = [Self::Claude, Self::Codex];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
        }
    }

    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Claude => "Claude Code",
            Self::Codex => "Codex",
        }
    }

    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_lowercase().as_str() {
            "claude" | "claude-code" => Some(Self::Claude),
            "codex" => Some(Self::Codex),
            _ => None,
        }
    }

    /// Where the tree goes (`04` R-4.1, `05` R-5.1).
    #[must_use]
    pub fn install_target(self, home: &Path) -> PathBuf {
        match self {
            Self::Claude => home
                .join(".claude")
                .join("plugins")
                .join("marketplaces")
                .join(NAME),
            Self::Codex => home.join(".codex").join("plugins").join(NAME),
        }
    }

    /// The directories under the target this install owns and sweeps (`07` R-7.3, `05` R-5.6).
    #[must_use]
    pub const fn owned_dirs(self) -> &'static [&'static str] {
        match self {
            Self::Claude => &["commands", "agents", "skills"],
            Self::Codex => &["skills"],
        }
    }

    /// The configuration directory whose presence says the harness is installed (`03` R-3.6).
    fn config_dir(self, home: &Path) -> PathBuf {
        match self {
            Self::Claude => home.join(".claude"),
            Self::Codex => home.join(".codex"),
        }
    }

    /// The plugin's id in the harness.
    #[must_use]
    pub fn plugin_id(self) -> String {
        match self {
            Self::Claude => format!("{NAME}@{NAME}"),
            Self::Codex => NAME.to_owned(),
        }
    }

    /// Every file of the tree, manifests included, sorted by path; touches nothing (`03` R-3.2).
    ///
    /// # Errors
    /// Fails when an asset's template is wrong (`02` R-2.4).
    pub fn render(self) -> Result<Vec<File>> {
        render(self, &assets::all())
    }

    /// The tree to place anywhere and register by hand (`03` R-3.3).
    ///
    /// # Errors
    /// As [`Host::render`].
    pub fn render_package(self) -> Result<Vec<File>> {
        let files = self.render()?;
        Ok(match self {
            Self::Claude => files,
            Self::Codex => {
                let mut out: Vec<File> = files
                    .into_iter()
                    .map(|(p, b)| (format!("plugins/{NAME}/{p}"), b))
                    .collect();
                out.push((
                    ".agents/plugins/marketplace.json".to_owned(),
                    json_bytes(&json!({
                        "name": format!("{NAME}-local"),
                        "plugins": [codex_entry(&format!("./plugins/{NAME}"))],
                    })),
                ));
                out.sort_by(|a, b| a.0.cmp(&b.0));
                out
            }
        })
    }

    /// The commands that register a package placed at `dir`; printed, never run (`03` R-3.3).
    #[must_use]
    pub fn register_hint(self, dir: &Path) -> Vec<String> {
        match self {
            Self::Claude => vec![
                format!("claude plugin marketplace add \"{}\"", dir.display()),
                format!("claude plugin install {NAME}@{NAME}"),
            ],
            Self::Codex => vec![
                format!("codex plugin marketplace add \"{}\"", dir.display()),
                format!("codex plugin add {NAME}@{NAME}-local"),
            ],
        }
    }
}

/// One rendered file: forward-slash path and bytes.
pub type File = (String, Vec<u8>);

/// Fills the closed set of template fields (`02` R-2.4); anything else between `<%` and `%>` is an error.
///
/// # Errors
/// An unknown field or an unclosed delimiter, naming the asset.
pub fn fill(asset: &str, text: &str, host: Host) -> Result<String> {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find("<%") {
        out.push_str(&rest[..i]);
        let after = &rest[i + 2..];
        let Some(j) = after.find("%>") else {
            return Err(Error::Template {
                asset: asset.to_owned(),
                reason: "«<%» sin cerrar".to_owned(),
            });
        };
        let value = match after[..j].trim() {
            ".Name" => NAME,
            ".Version" => VERSION,
            ".Description" => DESCRIPTION,
            ".Host" => host.name(),
            other => {
                return Err(Error::Template {
                    asset: asset.to_owned(),
                    reason: format!("campo desconocido «{other}»"),
                });
            }
        };
        out.push_str(value);
        rest = &after[j + 2..];
    }
    out.push_str(rest);
    Ok(out)
}

/// LF line endings and exactly one trailing newline (`02` R-2.5).
fn normalize(text: &str) -> Vec<u8> {
    let mut s = text.replace("\r\n", "\n").replace('\r', "\n");
    while s.ends_with('\n') {
        s.pop();
    }
    s.push('\n');
    s.into_bytes()
}

fn asset_text(a: &Asset, host: Host) -> Result<(String, String)> {
    Ok((
        fill(a.path, a.frontmatter, host)?,
        fill(a.path, a.body, host)?,
    ))
}

fn json_bytes(v: &Value) -> Vec<u8> {
    let mut s = serde_json::to_string_pretty(v).unwrap_or_default();
    s.push('\n');
    s.into_bytes()
}

fn codex_entry(path: &str) -> Value {
    json!({
        "name": NAME,
        "source": { "source": "local", "path": path },
        "policy": { "installation": "AVAILABLE", "authentication": "ON_INSTALL" },
        "category": "developer-tools",
    })
}

/// What Claude Code runs before every tool call. `|| true` matters: an older `sounding`, which does not know `notary`,
/// ends with 2, and Claude Code reads that as a refusal of every call.
fn hooks() -> Value {
    json!({ "hooks": { "PreToolUse": [{
        "matcher": "*",
        "hooks": [{ "type": "command", "command": "sounding notary hook || true", "timeout": 5 }],
    }] } })
}

/// [`Host::render`] over any asset set (the tests render reordered sets).
///
/// # Errors
/// As [`fill`].
pub fn render(host: Host, set: &[Asset]) -> Result<Vec<File>> {
    let mut files: Vec<File> = Vec::new();
    let manifest = json!({
        "name": NAME,
        "version": VERSION,
        "description": DESCRIPTION,
        "license": "BSD-3-Clause",
        "keywords": ["sounding", "repositories", "worktrees", "projects"],
    });
    match host {
        Host::Claude => {
            for a in set {
                let (front, body) = asset_text(a, host)?;
                files.push((
                    a.path.to_owned(),
                    normalize(&format!("---\n{front}\n---\n\n{body}")),
                ));
            }
            files.push((
                ".claude-plugin/plugin.json".to_owned(),
                json_bytes(&manifest),
            ));
            files.push(("hooks/hooks.json".to_owned(), json_bytes(&hooks())));
            files.push((
                ".claude-plugin/marketplace.json".to_owned(),
                json_bytes(&json!({
                    "name": NAME,
                    "owner": { "name": "inovacc" },
                    "plugins": [{
                        "name": NAME,
                        "description": DESCRIPTION,
                        "version": VERSION,
                        "source": "./",
                    }],
                })),
            ));
        }
        Host::Codex => {
            let mut commands = Vec::new();
            let mut agents = Vec::new();
            for a in set {
                let (front, body) = asset_text(a, host)?;
                match a.kind() {
                    Kind::Skill => files.push((
                        a.path.to_owned(),
                        normalize(&format!("---\n{front}\n---\n\n{body}")),
                    )),
                    Kind::Command => commands.push((a, body)),
                    Kind::Agent => agents.push((a, body)),
                    Kind::Unknown => {}
                }
            }
            for (kind, members) in [("command", &commands), ("agent", &agents)] {
                if members.is_empty() {
                    continue; // omitted when the plugin has no member of its kind (R-5.3)
                }
                let mut sorted: Vec<&(&Asset, String)> = members.iter().collect();
                sorted.sort_by_key(|(a, _)| a.path);
                let mut text = format!(
                    "---\nname: {NAME}-{kind}-library\ndescription: Use when the person asks for one of Sounding's {kind}s by name ({}), or for what one does; holds each {kind} in full.\n---\n\n# Sounding's {kind}s\n\n",
                    sorted
                        .iter()
                        .map(|(a, _)| a.name())
                        .collect::<Vec<_>>()
                        .join(", ")
                );
                for (a, _) in &sorted {
                    text.push_str(&format!(
                        "- **{}**: {}\n",
                        a.name(),
                        a.field("description").unwrap_or_default()
                    ));
                }
                for (a, body) in &sorted {
                    text.push_str(&format!("\n## {}\n\n{}\n", a.name(), body.trim_end()));
                }
                files.push((
                    format!("skills/{NAME}-{kind}-library/SKILL.md"),
                    normalize(&text),
                ));
            }
            let mut m = manifest;
            m["skills"] = json!("skills");
            files.push((".codex-plugin/plugin.json".to_owned(), json_bytes(&m)));
        }
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(files)
}

// ---------------------------------------------------------------------------------------------------------------------
// The environment: home and CLI runner, injected.

/// What running a harness CLI gave (`03` R-3.7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "outcome", content = "message", rename_all = "snake_case")]
pub enum Outcome {
    Ok(String),
    NotFound,
    Failed(String),
}

impl Outcome {
    #[must_use]
    pub const fn ok(&self) -> bool {
        matches!(self, Self::Ok(_))
    }
}

/// Runs a harness CLI.
pub trait Cli {
    fn run(&self, program: &str, args: &[&str]) -> Outcome;
    fn on_path(&self, program: &str) -> bool;
}

/// The home and the CLI runner every touching call uses.
pub struct Env<'a> {
    pub home: PathBuf,
    pub cli: &'a dyn Cli,
}

/// The real CLIs, found on `PATH` as the bare name, `.exe`, `.cmd` or `.bat`; a shim runs through `cmd.exe /C`
/// without a console window.
#[derive(Clone)]
pub struct SystemCli;

impl SystemCli {
    fn find(program: &str) -> Option<PathBuf> {
        let path = std::env::var_os("PATH")?;
        for dir in std::env::split_paths(&path) {
            for ext in ["", ".exe", ".cmd", ".bat"] {
                let p = dir.join(format!("{program}{ext}"));
                if p.is_file() && (cfg!(not(windows)) || !ext.is_empty()) {
                    return Some(p);
                }
            }
        }
        None
    }
}

impl Cli for SystemCli {
    fn run(&self, program: &str, args: &[&str]) -> Outcome {
        let Some(p) = Self::find(program) else {
            return Outcome::NotFound;
        };
        let shim = p
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("cmd") || e.eq_ignore_ascii_case("bat"));
        let mut c = if shim {
            let mut c = std::process::Command::new("cmd.exe");
            c.arg("/C").arg(&p);
            c
        } else {
            std::process::Command::new(&p)
        };
        c.args(args);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        match c.output() {
            Err(e) => Outcome::Failed(e.to_string()),
            Ok(o) if o.status.success() => {
                Outcome::Ok(String::from_utf8_lossy(&o.stdout).trim().to_owned())
            }
            Ok(o) => {
                let err = String::from_utf8_lossy(&o.stderr).trim().to_owned();
                let out = String::from_utf8_lossy(&o.stdout).trim().to_owned();
                Outcome::Failed(if !err.is_empty() {
                    err
                } else if !out.is_empty() {
                    out
                } else {
                    o.status.to_string()
                })
            }
        }
    }

    fn on_path(&self, program: &str) -> bool {
        Self::find(program).is_some()
    }
}

/// The real home: `%USERPROFILE%` on Windows, `$HOME` elsewhere; unset or empty is an error (`03` R-3.5).
///
/// # Errors
/// When the variable is unset or empty.
pub fn real_home() -> std::result::Result<PathBuf, String> {
    let var = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    match std::env::var_os(var) {
        Some(v) if !v.is_empty() => Ok(PathBuf::from(v)),
        _ => Err(format!("{var} no está definida")),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Writing.

/// Writes `bytes` to `<path>.tmp` and renames it over `path` (`07` R-7.1).
fn write_whole(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(d) = path.parent() {
        fs::create_dir_all(d).map_err(io("creando", d))?;
    }
    let tmp = path.with_extension(format!(
        "{}tmp",
        path.extension()
            .and_then(|e| e.to_str())
            .map_or(String::new(), |e| format!("{e}."))
    ));
    fs::write(&tmp, bytes).map_err(io("escribiendo", &tmp))?;
    // std's rename replaces an existing file on Windows too (MoveFileExW with MOVEFILE_REPLACE_EXISTING), so the
    // destination is never removed first: a failed rename leaves the previous file whole.
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        io("renombrando a", path)(e)
    })
}

/// Reads a host-side JSON file as an object; missing or blank is an empty object; anything else stops (`07` R-7.4).
fn read_object(path: &Path) -> Result<Map<String, Value>> {
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Map::new()),
        Err(e) => return Err(io("leyendo", path)(e)),
    };
    if text.trim().is_empty() {
        return Ok(Map::new());
    }
    match serde_json::from_str::<Value>(&text) {
        Ok(Value::Object(m)) => Ok(m),
        Ok(_) => Err(Error::NotAnObject {
            path: path.to_path_buf(),
            reason: "no es un objeto".to_owned(),
        }),
        Err(e) => Err(Error::NotAnObject {
            path: path.to_path_buf(),
            reason: e.to_string(),
        }),
    }
}

/// Every file under the owned directories that `keep` does not name is removed (`07` R-7.3).
fn sweep(target: &Path, host: Host, keep: &[String]) -> usize {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(rd) = fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else {
                out.push(p);
            }
        }
    }
    let mut swept = 0;
    for d in host.owned_dirs() {
        let mut found = Vec::new();
        walk(&target.join(d), &mut found);
        for f in found {
            let rel = f
                .strip_prefix(target)
                .map(|r| r.to_string_lossy().replace('\\', "/"))
                .unwrap_or_default();
            if !keep.contains(&rel) && fs::remove_file(&f).is_ok() {
                swept += 1;
            }
        }
    }
    swept
}

fn settings_path(home: &Path) -> PathBuf {
    home.join(".claude").join("settings.json")
}

fn codex_index_path(home: &Path) -> PathBuf {
    home.join(".agents")
        .join("plugins")
        .join("marketplace.json")
}

/// One CLI step and what it returned.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Step {
    pub command: String,
    #[serde(flatten)]
    pub outcome: Outcome,
}

/// What an install did, never what it attempted (`00` R-0.4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InstallReport {
    pub host: Host,
    pub target: PathBuf,
    pub files: usize,
    pub swept: usize,
    /// The file patched to enable or index the plugin, when one was.
    pub patched: Option<PathBuf>,
    pub steps: Vec<Step>,
    /// Observed registered: every registration step returned success (Claude), or the index entry was written (Codex).
    pub registered: bool,
    /// The commands to run by hand for each step that did not succeed.
    pub by_hand: Vec<String>,
}

fn step(env: &Env<'_>, program: &str, args: &[&str]) -> Step {
    Step {
        command: format!("{program} {}", args.join(" ")),
        outcome: env.cli.run(program, args),
    }
}

/// A Claude step whose failure says it was already done counts as done; the report keeps what Claude said.
fn already(s: &Step) -> bool {
    matches!(&s.outcome, Outcome::Failed(m) if m.to_lowercase().contains("already"))
}

/// Writes the tree, sweeps what it no longer holds, then enables and registers (`07` R-7.5): files first, the person's
/// settings patched whole, the CLI best-effort.
///
/// # Errors
/// A filesystem failure, or a host-side file that is not a JSON object (left untouched).
pub fn install(host: Host, env: &Env<'_>) -> Result<InstallReport> {
    let target = host.install_target(&env.home);
    let files = host.render()?;
    // the person's file is checked before anything is written, so a refusal leaves no half install
    let patch_path = match host {
        Host::Claude => settings_path(&env.home),
        Host::Codex => codex_index_path(&env.home),
    };
    let mut doc = read_object(&patch_path)?;
    let key = match host {
        Host::Claude => "enabledPlugins",
        Host::Codex => "plugins",
    };
    let ok_type = match (host, doc.get(key)) {
        (_, None) => true,
        (Host::Claude, Some(v)) => v.is_object(),
        (Host::Codex, Some(v)) => v.is_array(),
    };
    if !ok_type {
        return Err(Error::WrongType {
            path: patch_path,
            key: key.to_owned(),
            expected: if host == Host::Claude {
                "un objeto"
            } else {
                "una lista"
            },
        });
    }
    for (p, b) in &files {
        write_whole(&target.join(p), b)?;
    }
    let keep: Vec<String> = files.iter().map(|(p, _)| p.clone()).collect();
    let swept = sweep(&target, host, &keep);
    let mut report = InstallReport {
        host,
        target: target.clone(),
        files: files.len(),
        swept,
        patched: Some(patch_path.clone()),
        steps: Vec::new(),
        registered: false,
        by_hand: Vec::new(),
    };
    match host {
        Host::Claude => {
            let enabled = doc
                .entry(key.to_owned())
                .or_insert_with(|| Value::Object(Map::new()));
            if let Value::Object(m) = enabled {
                m.insert(host.plugin_id(), Value::Bool(true));
            }
            write_whole(&patch_path, &json_bytes(&Value::Object(doc)))?;
            let t = target.to_string_lossy().into_owned();
            let id = host.plugin_id();
            let add = step(env, "claude", &["plugin", "marketplace", "add", &t]);
            let inst = step(env, "claude", &["plugin", "install", &id]);
            // an installed plugin answers `install` and keeps running its old copy
            let update = step(env, "claude", &["plugin", "update", &id]);
            let hints = host.register_hint(&target);
            for (s, h) in [
                (&add, &hints[0]),
                (&inst, &hints[1]),
                (&update, &format!("claude plugin update {id}")),
            ] {
                if !s.outcome.ok() && !already(s) {
                    report.by_hand.push(h.clone());
                }
            }
            report.registered =
                (add.outcome.ok() || already(&add)) && (inst.outcome.ok() || already(&inst));
            report.steps = vec![add, inst, update];
        }
        Host::Codex => {
            if !doc.contains_key("name") {
                doc.insert("name".to_owned(), json!("local-codex"));
            }
            let mut list: Vec<Value> = doc
                .get(key)
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .filter(|p| p.get("name").and_then(Value::as_str) != Some(NAME))
                .collect();
            list.push(codex_entry(&target.to_string_lossy()));
            doc.insert(key.to_owned(), Value::Array(list));
            write_whole(&patch_path, &json_bytes(&Value::Object(doc)))?;
            report.registered = true;
        }
    }
    eprintln!(
        "aihost.install.done host={} target={} files={} swept={} registered={}",
        host.name(),
        target.display(),
        report.files,
        report.swept,
        report.registered
    );
    Ok(report)
}

/// What an uninstall did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UninstallReport {
    pub host: Host,
    pub target: PathBuf,
    /// Whether there was anything installed.
    pub found: bool,
    pub removed: bool,
    pub steps: Vec<Step>,
    pub by_hand: Vec<String>,
}

/// Deregisters first, then removes the tree (`04` R-4.6). A step that ran and failed keeps the tree, so the harness is
/// not left pointing at a missing folder (`04` R-4.8); a missing CLI does not.
///
/// # Errors
/// A filesystem failure, or a host-side file that is not a JSON object.
pub fn uninstall(host: Host, env: &Env<'_>) -> Result<UninstallReport> {
    let target = host.install_target(&env.home);
    let patch_path = match host {
        Host::Claude => settings_path(&env.home),
        Host::Codex => codex_index_path(&env.home),
    };
    let mut doc = read_object(&patch_path)?;
    let mut report = UninstallReport {
        host,
        target: target.clone(),
        found: target.exists(),
        removed: false,
        steps: Vec::new(),
        by_hand: Vec::new(),
    };
    let mut keep_tree = false;
    match host {
        Host::Claude => {
            let id = host.plugin_id();
            let entry = doc
                .get("enabledPlugins")
                .and_then(Value::as_object)
                .is_some_and(|m| m.contains_key(&id));
            if report.found || entry {
                let un = step(env, "claude", &["plugin", "uninstall", &id]);
                let rm = step(env, "claude", &["plugin", "marketplace", "remove", NAME]);
                for (s, cmd) in [
                    (&un, format!("claude plugin uninstall {id}")),
                    (&rm, format!("claude plugin marketplace remove {NAME}")),
                ] {
                    let not_there = matches!(&s.outcome, Outcome::Failed(m) if m.to_lowercase().contains("not found") || m.to_lowercase().contains("not installed"));
                    if let Outcome::Failed(_) = s.outcome
                        && !not_there
                    {
                        keep_tree = true;
                        report.by_hand.push(cmd);
                    } else if s.outcome == Outcome::NotFound {
                        report.by_hand.push(cmd);
                    }
                }
                report.steps = vec![un, rm];
                if entry && let Some(Value::Object(m)) = doc.get_mut("enabledPlugins") {
                    m.remove(&id);
                    write_whole(&patch_path, &json_bytes(&Value::Object(doc)))?;
                }
            }
        }
        Host::Codex => {
            if let Some(Value::Array(list)) = doc.get_mut("plugins") {
                let before = list.len();
                list.retain(|p| p.get("name").and_then(Value::as_str) != Some(NAME));
                if list.len() != before {
                    report.found = true;
                    write_whole(&patch_path, &json_bytes(&Value::Object(doc)))?;
                }
            }
        }
    }
    if target.exists() && !keep_tree {
        fs::remove_dir_all(&target).map_err(io("borrando", &target))?;
        report.removed = true;
    }
    eprintln!(
        "aihost.uninstall.done host={} target={} removed={}",
        host.name(),
        target.display(),
        report.removed
    );
    Ok(report)
}

// ---------------------------------------------------------------------------------------------------------------------
// Reading: detect, status, doctor. They write nothing and run no CLI that changes state (`09` R-9.5).

/// Whether the harness is here (`03` R-3.6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Detected {
    pub present: bool,
    pub evidence: PathBuf,
    pub cli_on_path: bool,
}

#[must_use]
pub fn detect(host: Host, env: &Env<'_>) -> Detected {
    let evidence = host.config_dir(&env.home);
    Detected {
        present: evidence.is_dir(),
        evidence,
        cli_on_path: env.cli.on_path(host.name()),
    }
}

/// Where an install stands (`04` R-4.7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Status {
    pub host: Host,
    pub detected: Detected,
    pub target: PathBuf,
    pub manifest_present: bool,
    pub installed_version: Option<String>,
    pub embedded_version: &'static str,
    pub plugin_id: String,
}

fn manifest_path(host: Host, target: &Path) -> PathBuf {
    match host {
        Host::Claude => target.join(".claude-plugin").join("plugin.json"),
        Host::Codex => target.join(".codex-plugin").join("plugin.json"),
    }
}

#[must_use]
pub fn status(host: Host, env: &Env<'_>) -> Status {
    let target = host.install_target(&env.home);
    let manifest = manifest_path(host, &target);
    let installed_version = fs::read_to_string(&manifest)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v.get("version").and_then(Value::as_str).map(str::to_owned));
    Status {
        host,
        detected: detect(host, env),
        manifest_present: manifest.is_file(),
        target,
        installed_version,
        embedded_version: VERSION,
        plugin_id: host.plugin_id(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Pass,
    Warn,
    Fail,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Check {
    pub what: String,
    pub verdict: Verdict,
    pub observed: String,
    pub fix: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Doctor {
    pub host: Host,
    pub target: PathBuf,
    pub checks: Vec<Check>,
}

impl Doctor {
    /// The worst check (`09` R-9.2).
    #[must_use]
    pub fn verdict(&self) -> Verdict {
        self.checks
            .iter()
            .map(|c| c.verdict)
            .max()
            .unwrap_or(Verdict::Pass)
    }
}

fn check(what: &str, verdict: Verdict, observed: String, fix: &str) -> Check {
    Check {
        what: what.to_owned(),
        verdict,
        observed,
        fix: fix.to_owned(),
    }
}

/// The separate checks of `09` R-9.3: tree, version, CLI, registration (and enabling, for Claude). The registration of
/// Claude is read with `claude plugin list`, which changes nothing.
#[must_use]
pub fn doctor(host: Host, env: &Env<'_>) -> Doctor {
    use Verdict::{Fail, Pass, Warn};
    let s = status(host, env);
    let reinstall = format!("sounding plugin install --host {}", host.name());
    let mut checks = vec![if s.manifest_present {
        check("árbol del plugin", Pass, s.target.display().to_string(), "")
    } else {
        check(
            "árbol del plugin",
            Fail,
            format!("no está en {}", s.target.display()),
            &reinstall,
        )
    }];
    checks.push(match &s.installed_version {
        Some(v) if v == VERSION => check("versión", Pass, v.clone(), ""),
        Some(v) => check(
            "versión",
            Warn,
            format!("instalada {v}, la de este Sounding {VERSION}"),
            &reinstall,
        ),
        None => check("versión", Fail, "sin manifiesto".to_owned(), &reinstall),
    });
    checks.push(if s.detected.cli_on_path {
        check("CLI en el PATH", Pass, host.name().to_owned(), "")
    } else {
        check(
            "CLI en el PATH",
            if s.manifest_present { Warn } else { Fail },
            format!("«{}» no está en el PATH", host.name()),
            "instala la CLI; solo el registro la necesita",
        )
    });
    match host {
        Host::Claude => {
            match read_object(&settings_path(&env.home)) {
                Err(e) => checks.push(check(
                    "activado en settings.json",
                    Fail,
                    e.to_string(),
                    "arregla el archivo a mano; aihost no lo sobrescribe",
                )),
                Ok(doc) => {
                    let on = doc
                        .get("enabledPlugins")
                        .and_then(|m| m.get(host.plugin_id()))
                        .and_then(Value::as_bool)
                        == Some(true);
                    checks.push(if on {
                        check(
                            "activado en settings.json",
                            Pass,
                            "enabledPlugins: true".to_owned(),
                            "",
                        )
                    } else {
                        check(
                            "activado en settings.json",
                            Fail,
                            "sin entrada".to_owned(),
                            &reinstall,
                        )
                    });
                }
            }
            checks.push(match env.cli.run("claude", &["plugin", "list"]) {
                Outcome::Ok(out) if out.contains(&host.plugin_id()) => check(
                    "registrado en Claude Code",
                    Pass,
                    format!("claude plugin list nombra {}", host.plugin_id()),
                    "",
                ),
                Outcome::Ok(_) => check(
                    "registrado en Claude Code",
                    Fail,
                    format!("claude plugin list no nombra {}", host.plugin_id()),
                    &reinstall,
                ),
                Outcome::NotFound => check(
                    "registrado en Claude Code",
                    Fail,
                    "no se pudo leer: claude no está en el PATH".to_owned(),
                    "instala Claude Code y reinstala el plugin",
                ),
                Outcome::Failed(m) => check(
                    "registrado en Claude Code",
                    Fail,
                    format!("claude plugin list falló: {m}"),
                    &reinstall,
                ),
            });
        }
        Host::Codex => {
            checks.push(match read_object(&codex_index_path(&env.home)) {
                Err(e) => check(
                    "registrado en el índice de Codex",
                    Fail,
                    e.to_string(),
                    "arregla el archivo a mano; aihost no lo sobrescribe",
                ),
                Ok(doc) => {
                    let there = doc
                        .get("plugins")
                        .and_then(Value::as_array)
                        .is_some_and(|l| {
                            l.iter()
                                .any(|p| p.get("name").and_then(Value::as_str) == Some(NAME))
                        });
                    if there {
                        check(
                            "registrado en el índice de Codex",
                            Pass,
                            codex_index_path(&env.home).display().to_string(),
                            "",
                        )
                    } else {
                        check(
                            "registrado en el índice de Codex",
                            Fail,
                            "sin entrada".to_owned(),
                            &reinstall,
                        )
                    }
                }
            });
        }
    }
    Doctor {
        host,
        target: s.target,
        checks,
    }
}

#[cfg(test)]
mod tests;
