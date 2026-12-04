//! Launchers that put Sounding in front of `git.exe` and `gh.exe` (operator, 2026-12-04: Sounding is the one tool
//! responsible for Git and GitHub).
//!
//! The model is the one `inovacc/gitc` (ADR 0007) and Almanac use: a tiny Windows launcher, `shim.c` of
//! scoop-better-shimexe (MIT OR Unlicense; `UPSTREAM.toml`, `LOCAL-CHANGES.md`), reads a sibling `<name>.shim`
//! (`path = <exe>`, `args = <prefix args>`) and runs that exe with the args plus its own argv, under a kill-on-close
//! job object, Ctrl+C forwarded, the child's exit code returned. Here `git.exe` becomes that launcher, the real one
//! is renamed beside it (`orig-git.exe`), and the `.shim` makes it run `sounding passthrough git --to orig-git.exe`,
//! which runs the original unchanged and logs the call (`passthrough.rs`). The log is the list of what Sounding
//! still has to absorb before a tool can be retired.
//!
//! Every function takes the folders it works in as parameters, so a test never touches the machine's real tools.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::io;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail};
use serde::{Deserialize, Serialize};

pub mod passthrough;

/// amd64 launcher bytes (cross-compiled from `shim.c`, never by cargo).
static AMD64: &[u8] = include_bytes!("shim_amd64.exe");
/// arm64 launcher bytes.
static ARM64: &[u8] = include_bytes!("shim_arm64.exe");

/// The launcher for this process's architecture.
pub fn launcher() -> Option<&'static [u8]> {
    if cfg!(target_arch = "x86_64") {
        Some(AMD64)
    } else if cfg!(target_arch = "aarch64") {
        Some(ARM64)
    } else {
        None
    }
}

/// The tools Sounding replaces.
pub const TOOLS: [&str; 2] = ["git", "gh"];

/// Where Sounding keeps its own files for this feature.
pub struct Layout {
    /// The pinned copy of `sounding.exe` the launchers run (`<LOCALAPPDATA>\Sounding\shim`).
    pub pinned_dir: PathBuf,
    /// `shims.json`: what was installed.
    pub manifest: PathBuf,
}

impl Layout {
    /// The real locations, beside the index.
    pub fn standard() -> Self {
        let index = index::default_path();
        Self {
            pinned_dir: index.with_file_name("shim"),
            manifest: index.with_file_name("shims.json"),
        }
    }
    fn pinned(&self) -> PathBuf {
        self.pinned_dir.join("sounding.exe")
    }
}

/// What `install` did for one tool.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub tool: String,
    /// `orig-<tool>.exe`, the renamed original.
    pub original: PathBuf,
    /// `<tool>.exe`, the launcher.
    pub launcher: PathBuf,
    pub shim: PathBuf,
    pub pinned: PathBuf,
}

#[derive(Default, Serialize, Deserialize)]
struct Manifest {
    #[serde(default)]
    tools: BTreeMap<String, Entry>,
}

fn load(layout: &Layout) -> Result<Manifest> {
    match std::fs::read_to_string(&layout.manifest) {
        Ok(t) => serde_json::from_str(&t)
            .with_context(|| format!("{} no se puede leer", layout.manifest.display())),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Manifest::default()),
        Err(e) => Err(e).with_context(|| format!("no se pudo leer {}", layout.manifest.display())),
    }
}

fn save(layout: &Layout, m: &Manifest) -> Result<()> {
    if let Some(dir) = layout.manifest.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(&layout.manifest, serde_json::to_string_pretty(m)?)
        .with_context(|| format!("no se pudo escribir {}", layout.manifest.display()))
}

fn check_tool(tool: &str) -> Result<()> {
    if TOOLS.contains(&tool) {
        Ok(())
    } else {
        bail!("herramienta desconocida: {tool} (git o gh)")
    }
}

/// An error that is access denied becomes the instruction the person needs; anything else keeps its text.
fn explain(e: io::Error, what: &str) -> anyhow::Error {
    if e.kind() == io::ErrorKind::PermissionDenied {
        anyhow::anyhow!("{what}: acceso denegado; hace falta una terminal elevada (administrador). No se cambió nada")
    } else {
        anyhow::Error::new(e).context(what.to_owned())
    }
}

fn same_bytes(path: &Path, bytes: &[u8]) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.len() == bytes.len() as u64)
        && std::fs::read(path).is_ok_and(|b| b == bytes)
}

/// The first `<tool>.exe` on `path_env` that is not a launcher's folder (`WindowsApps`, scoop's `shims`). When that
/// file is already our launcher the tool is installed and this is an error.
pub fn find_original(tool: &str, path_env: &OsStr, launcher: &[u8]) -> Result<PathBuf> {
    for dir in std::env::split_paths(path_env) {
        let lower = dir.to_string_lossy().to_lowercase();
        let last = dir
            .file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        if lower.contains("windowsapps") || last == "shims" {
            continue;
        }
        let exe = dir.join(format!("{tool}.exe"));
        if exe.is_file() {
            if same_bytes(&exe, launcher) {
                bail!("{} ya es el lanzador de Sounding", exe.display());
            }
            return Ok(exe);
        }
    }
    bail!("no se encontró {tool}.exe en el PATH; indica --original")
}

/// The pinned copy of Sounding the launchers run: a later `sounding.exe` installed from another branch cannot break
/// git. A running copy cannot be overwritten on Windows but can be renamed, so it is moved aside first.
fn pin(me: &Path, pinned: &Path) -> Result<()> {
    if me == pinned || same_bytes_of(me, pinned) {
        return Ok(());
    }
    if let Some(dir) = pinned.parent() {
        std::fs::create_dir_all(dir)?;
    }
    if std::fs::copy(me, pinned).is_err() {
        if pinned.exists() {
            let aside = pinned.with_extension(format!("exe.old.{}", std::process::id()));
            std::fs::rename(pinned, &aside)
                .with_context(|| format!("no se pudo apartar {}", pinned.display()))?;
        }
        std::fs::copy(me, pinned).with_context(|| format!("no se pudo copiar a {}", pinned.display()))?;
    }
    // earlier sets-aside that are no longer running
    if let Some(dir) = pinned.parent()
        && let Ok(rd) = std::fs::read_dir(dir)
    {
        for e in rd.flatten() {
            if e.file_name().to_string_lossy().starts_with("sounding.exe.old.") {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    Ok(())
}

fn same_bytes_of(a: &Path, b: &Path) -> bool {
    std::fs::read(a).is_ok_and(|bytes| same_bytes(b, &bytes))
}

fn shim_text(pinned: &Path, tool: &str, original: &Path) -> String {
    format!(
        "path = {}\nargs = passthrough {tool} --to \"{}\"\n",
        pinned.display(),
        original.display()
    )
}

/// Replaces `<dir>\<tool>.exe` with the launcher and keeps the real one as `<dir>\<prefix><tool>.exe`. The name is
/// missing only between two renames. Nothing is changed when it fails (an access-denied error says so).
pub fn install(
    tool: &str,
    original: Option<&Path>,
    prefix: &str,
    path_env: &OsStr,
    layout: &Layout,
    launcher_bytes: &[u8],
    me: &Path,
) -> Result<Entry> {
    check_tool(tool)?;
    if prefix.is_empty() || prefix.contains(['/', '\\']) {
        bail!("el prefijo no puede estar vacío ni llevar separadores");
    }
    let exe = match original {
        Some(p) => p.to_path_buf(),
        None => find_original(tool, path_env, launcher_bytes)?,
    };
    if !exe.is_file() {
        bail!("no existe {}", exe.display());
    }
    if same_bytes(&exe, launcher_bytes) {
        bail!("{} ya es el lanzador de Sounding", exe.display());
    }
    let dir = exe.parent().context("el original no tiene carpeta")?.to_path_buf();
    let renamed = dir.join(format!("{prefix}{tool}.exe"));
    if renamed.exists() {
        bail!("{} ya existe; no se toca nada (¿ya está instalado?)", renamed.display());
    }
    let shim = dir.join(format!("{tool}.shim"));
    if shim.exists() {
        bail!("{} ya existe; no se toca nada", shim.display());
    }
    let new = dir.join(format!("{tool}.exe.new"));
    let mut manifest = load(layout)?;
    let before = manifest.tools.clone();
    let entry = Entry {
        tool: tool.to_owned(),
        original: renamed.clone(),
        launcher: exe.clone(),
        shim: shim.clone(),
        pinned: layout.pinned(),
    };

    // the first write into the tool's folder: access denied stops here with nothing changed
    std::fs::write(&shim, shim_text(&entry.pinned, tool, &renamed))
        .map_err(|e| explain(e, &format!("no se pudo escribir {}", shim.display())))?;
    let undo_files = |also_renamed: bool| {
        let _ = std::fs::remove_file(&new);
        let _ = std::fs::remove_file(&shim);
        if also_renamed {
            let _ = std::fs::rename(&renamed, &exe);
        }
    };
    if let Err(e) = pin(me, &entry.pinned) {
        undo_files(false);
        return Err(e);
    }
    if let Err(e) = std::fs::write(&new, launcher_bytes) {
        undo_files(false);
        return Err(explain(e, &format!("no se pudo escribir {}", new.display())));
    }
    manifest.tools.insert(tool.to_owned(), entry.clone());
    if let Err(e) = save(layout, &manifest) {
        undo_files(false);
        return Err(e);
    }
    let fail = |e: io::Error, what: String, also_renamed: bool, before: BTreeMap<String, Entry>| {
        undo_files(also_renamed);
        let _ = save(layout, &Manifest { tools: before });
        explain(e, &what)
    };
    if let Err(e) = std::fs::rename(&exe, &renamed) {
        return Err(fail(e, format!("no se pudo renombrar {}", exe.display()), false, before));
    }
    if let Err(e) = std::fs::rename(&new, &exe) {
        return Err(fail(e, format!("no se pudo colocar el lanzador en {}", exe.display()), true, before));
    }
    Ok(entry)
}

/// One tool's state.
#[derive(Debug, PartialEq, Eq)]
pub struct Status {
    pub tool: String,
    pub installed: bool,
    pub original: Option<PathBuf>,
    pub launcher: Option<PathBuf>,
    pub pinned_present: bool,
}

pub fn status(layout: &Layout) -> Result<Vec<Status>> {
    let m = load(layout)?;
    Ok(TOOLS
        .iter()
        .map(|t| match m.tools.get(*t) {
            Some(e) => Status {
                tool: (*t).to_owned(),
                installed: e.launcher.is_file() && e.original.is_file() && e.shim.is_file(),
                original: Some(e.original.clone()),
                launcher: Some(e.launcher.clone()),
                pinned_present: e.pinned.is_file(),
            },
            None => Status {
                tool: (*t).to_owned(),
                installed: false,
                original: None,
                launcher: None,
                pinned_present: false,
            },
        })
        .collect())
}

/// Puts the original back (the rename replaces the launcher in one step) and removes the `.shim`.
pub fn restore(tool: &str, layout: &Layout) -> Result<Entry> {
    check_tool(tool)?;
    let mut m = load(layout)?;
    let Some(e) = m.tools.get(tool).cloned() else {
        bail!("{tool} no está instalado según {}", layout.manifest.display());
    };
    if !e.original.is_file() {
        bail!("falta {}; no se puede restaurar", e.original.display());
    }
    std::fs::rename(&e.original, &e.launcher)
        .map_err(|err| explain(err, &format!("no se pudo restaurar {}", e.launcher.display())))?;
    let _ = std::fs::remove_file(&e.shim);
    m.tools.remove(tool);
    save(layout, &m)?;
    Ok(e)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAUNCHER: &[u8] = b"LAUNCHER-BYTES";

    struct Env {
        root: PathBuf,
        bin: PathBuf,
        layout: Layout,
        me: PathBuf,
    }

    fn env(name: &str) -> Env {
        let root = std::env::temp_dir().join(format!("sounding-shims-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let bin = root.join("bin");
        std::fs::create_dir_all(&bin).expect("bin");
        let me = root.join("sounding-current.exe");
        std::fs::write(&me, b"SOUNDING-BINARY").expect("me");
        Env {
            layout: Layout {
                pinned_dir: root.join("shim"),
                manifest: root.join("shims.json"),
            },
            bin,
            me,
            root,
        }
    }

    fn fake(bin: &Path, tool: &str, body: &[u8]) -> PathBuf {
        let p = bin.join(format!("{tool}.exe"));
        std::fs::write(&p, body).expect("fake");
        p
    }

    fn path_of(dirs: &[&Path]) -> std::ffi::OsString {
        std::env::join_paths(dirs).expect("path")
    }

    #[test]
    fn install_then_restore_round_trips() {
        let e = env("roundtrip");
        let git = fake(&e.bin, "git", b"REAL-GIT");
        let path = path_of(&[&e.bin]);
        let entry = install("git", None, "orig-", &path, &e.layout, LAUNCHER, &e.me).expect("install");
        assert_eq!(std::fs::read(&git).expect("launcher"), LAUNCHER);
        assert_eq!(std::fs::read(e.bin.join("orig-git.exe")).expect("orig"), b"REAL-GIT");
        assert!(!e.bin.join("git.exe.new").exists());
        let shim = std::fs::read_to_string(e.bin.join("git.shim")).expect("shim");
        assert!(shim.contains("path = ") && shim.contains("sounding.exe"));
        assert!(shim.contains(&format!("args = passthrough git --to \"{}\"", e.bin.join("orig-git.exe").display())));
        assert_eq!(std::fs::read(e.layout.pinned()).expect("pinned"), b"SOUNDING-BINARY");
        let st = status(&e.layout).expect("status");
        assert!(st[0].installed && st[0].pinned_present && !st[1].installed);
        assert_eq!(entry.original, e.bin.join("orig-git.exe"));

        // a second install is refused and changes nothing
        let again = install("git", None, "orig-", &path, &e.layout, LAUNCHER, &e.me);
        assert!(again.is_err());
        assert_eq!(std::fs::read(e.bin.join("orig-git.exe")).expect("orig"), b"REAL-GIT");

        restore("git", &e.layout).expect("restore");
        assert_eq!(std::fs::read(&git).expect("git"), b"REAL-GIT");
        assert!(!e.bin.join("orig-git.exe").exists() && !e.bin.join("git.shim").exists());
        assert!(!status(&e.layout).expect("status")[0].installed);
        assert!(restore("git", &e.layout).is_err());
        let _ = std::fs::remove_dir_all(&e.root);
    }

    #[test]
    fn original_search_skips_shims_and_windowsapps_folders() {
        let e = env("search");
        let shims = e.root.join("scoop").join("shims");
        let apps = e.root.join("WindowsApps");
        for d in [&shims, &apps] {
            std::fs::create_dir_all(d).expect("dir");
            fake(d, "git", b"STUB");
        }
        let real = fake(&e.bin, "git", b"REAL");
        let path = path_of(&[&shims, &apps, &e.bin]);
        assert_eq!(find_original("git", &path, LAUNCHER).expect("find"), real);
        assert!(find_original("gh", &path, LAUNCHER).is_err());
        let _ = std::fs::remove_dir_all(&e.root);
    }

    #[test]
    fn explicit_original_and_launcher_detection() {
        let e = env("explicit");
        let gh = fake(&e.bin, "gh", b"REAL-GH");
        let path = path_of(&[]);
        install("gh", Some(&gh), "orig-", &path, &e.layout, LAUNCHER, &e.me).expect("install");
        // the PATH's first gh is now our launcher: refused, not skipped to some other gh
        let on_path = path_of(&[&e.bin]);
        let err = find_original("gh", &on_path, LAUNCHER).expect_err("launcher");
        assert!(err.to_string().contains("ya es el lanzador"));
        assert!(install("curl", None, "orig-", &path, &e.layout, LAUNCHER, &e.me).is_err());
        assert!(install("gh", Some(&gh), "a/b", &path, &e.layout, LAUNCHER, &e.me).is_err());
        let _ = std::fs::remove_dir_all(&e.root);
    }

    #[test]
    fn existing_renamed_original_stops_install_before_any_change() {
        let e = env("exists");
        let git = fake(&e.bin, "git", b"REAL");
        std::fs::write(e.bin.join("orig-git.exe"), b"OTHER").expect("orig");
        let path = path_of(&[&e.bin]);
        assert!(install("git", None, "orig-", &path, &e.layout, LAUNCHER, &e.me).is_err());
        assert_eq!(std::fs::read(&git).expect("git"), b"REAL");
        assert!(!e.bin.join("git.shim").exists() && !e.layout.manifest.exists());
        let _ = std::fs::remove_dir_all(&e.root);
    }

    #[test]
    fn failure_after_the_shim_is_written_leaves_nothing_behind() {
        let e = env("undo");
        let git = fake(&e.bin, "git", b"REAL");
        let path = path_of(&[&e.bin]);
        // `me` does not exist: pinning fails after the .shim was written
        let missing = e.root.join("no-such-sounding.exe");
        assert!(install("git", None, "orig-", &path, &e.layout, LAUNCHER, &missing).is_err());
        assert_eq!(std::fs::read(&git).expect("git"), b"REAL");
        assert!(!e.bin.join("git.shim").exists() && !e.bin.join("git.exe.new").exists());
        assert!(!e.layout.manifest.exists());
        let _ = std::fs::remove_dir_all(&e.root);
    }

    #[test]
    fn access_denied_is_explained() {
        let msg = explain(io::Error::from(io::ErrorKind::PermissionDenied), "x").to_string();
        assert!(msg.contains("terminal elevada") && msg.contains("No se cambió nada"));
        let msg = explain(io::Error::from(io::ErrorKind::NotFound), "x").to_string();
        assert!(!msg.contains("elevada"));
    }
}
