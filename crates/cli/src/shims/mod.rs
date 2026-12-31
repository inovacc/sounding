//! Sounding in front of GitHub's `gh.exe`: `sounding shims install gh | status | restore gh | report` (B-57).
//!
//! The original is renamed where it is (`orig-gh.exe`), and `gh.exe` in Sounding's own folder is a copy of this
//! program that knows itself by its name: it runs the original with the arguments as typed and notes the call
//! ([`passthrough`]). The notes are the list of what Sounding still has to do itself. The rename is needed because
//! Windows searches the machine's PATH, where the original is, before the person's, where Sounding is.
//!
//! Every function takes the folders it works in, so a test never touches the machine's own tools.

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail};

mod passthrough;

/// The tools a copy of this program can stand for.
const TOOLS: [&str; 2] = ["gh", "git"];

/// Where one installation works.
struct Place {
    /// Sounding's own folder, where the copy goes.
    folder: PathBuf,
    /// The folders a new terminal searches, in order.
    path: Vec<PathBuf>,
    /// The person's Git configuration files, which may name `gh.exe` by its full path as credential helper.
    configs: Vec<PathBuf>,
    /// The console program to copy.
    me: PathBuf,
}

impl Place {
    fn here() -> Result<Self> {
        let exe = std::env::current_exe().context("la ruta de este programa")?;
        let folder = PathBuf::from(crate::user_path::folder_of(&exe)?);
        Ok(Self {
            // the console program of that folder: the window's, which can run this command too, is not one a terminal
            // waits for
            me: folder.join("sounding.exe"),
            folder,
            path: crate::user_path::new_terminal_path()?
                .into_iter()
                .map(PathBuf::from)
                .collect(),
            configs: [
                git2::Config::find_global().ok(),
                git2::Config::find_xdg().ok(),
            ]
            .into_iter()
            .flatten()
            .collect(),
        })
    }
    fn copy(&self, tool: &str) -> PathBuf {
        self.folder.join(format!("{tool}.exe"))
    }
}

/// What a copy needs to know, kept beside it as `<tool>.shim`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Shim {
    /// The original under its new name.
    original: PathBuf,
    /// Where the original was, and where an update of the tool puts it again.
    home: PathBuf,
}

impl Shim {
    fn beside(copy: &Path) -> PathBuf {
        copy.with_extension("shim")
    }
    fn read(copy: &Path) -> Option<Self> {
        let text = std::fs::read_to_string(Self::beside(copy)).ok()?;
        let value = |name: &str| {
            text.lines()
                .filter_map(|l| l.split_once('='))
                .find(|(k, _)| k.trim() == name)
                .map(|(_, v)| PathBuf::from(v.trim()))
        };
        Some(Self {
            original: value("original")?,
            home: value("home")?,
        })
    }
    fn write(&self, copy: &Path) -> Result<()> {
        let (Some(original), Some(home)) = (self.original.to_str(), self.home.to_str()) else {
            bail!("la ruta del original no es texto Unicode");
        };
        let file = Self::beside(copy);
        std::fs::write(&file, format!("original = {original}\nhome = {home}\n"))
            .with_context(|| format!("no se pudo escribir {}", file.display()))
    }
    /// The program to run: the one at home when it is there (an update put a newer one back), else the renamed one.
    fn target(&self) -> &Path {
        if self.home.is_file() {
            &self.home
        } else {
            &self.original
        }
    }
}

/// When this program runs under the name of a tool, runs that tool and returns its exit code; `None` when it is
/// `sounding` itself.
#[must_use]
pub fn as_tool() -> Option<i32> {
    let exe = std::env::current_exe().ok()?;
    let tool = tool_of(&exe)?;
    let Some(shim) = Shim::read(&exe) else {
        eprintln!(
            "{}: falta {} con la ruta del programa original",
            exe.display(),
            Shim::beside(&exe).display()
        );
        return Some(127);
    };
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    Some(passthrough::run(tool, shim.target(), &args, &log()))
}

fn tool_of(exe: &Path) -> Option<&'static str> {
    let stem = exe.file_stem()?.to_str()?;
    TOOLS.into_iter().find(|t| t.eq_ignore_ascii_case(stem))
}

/// The notes of the calls, beside the index.
fn log() -> PathBuf {
    index::default_path().with_file_name("passthrough.jsonl")
}

/// `sounding shims install <tool>`.
pub(crate) fn install_here(tool: &str, original: Option<&Path>) -> Result<String> {
    install(tool, original, &Place::here()?)
}

/// `sounding shims restore <tool>`.
pub(crate) fn restore_here(tool: &str) -> Result<String> {
    restore(tool, &Place::here()?)
}

/// `sounding shims status`.
pub(crate) fn status_here() -> Result<String> {
    let place = Place::here()?;
    Ok(TOOLS
        .iter()
        .map(|t| format!("{t}: {}\n", status(t, &place)))
        .collect())
}

/// `sounding shims report`.
pub(crate) fn report_here(since_days: Option<u32>, json: bool) -> Result<String> {
    passthrough::report(&log(), since_days, json)
}

fn known(tool: &str) -> Result<()> {
    if TOOLS.contains(&tool) {
        Ok(())
    } else {
        bail!("herramienta desconocida: {tool} (gh)")
    }
}

/// An access-denied error says what the person has to do; any other keeps its text.
fn explain(e: io::Error, what: &str) -> anyhow::Error {
    if e.kind() == io::ErrorKind::PermissionDenied {
        anyhow::anyhow!(
            "{what}: acceso denegado; hace falta una terminal de administrador. No se cambió nada"
        )
    } else {
        anyhow::Error::new(e).context(what.to_owned())
    }
}

/// Whether two paths are the same file name: without case, `/` as `\`.
fn same(a: &Path, b: &Path) -> bool {
    let plain = |p: &Path| p.to_string_lossy().replace('/', "\\").to_lowercase();
    plain(a) == plain(b)
}

fn first_on_path(tool: &str, path: &[PathBuf]) -> Option<PathBuf> {
    path.iter()
        .map(|dir| dir.join(format!("{tool}.exe")))
        .find(|exe| exe.is_file())
}

/// Puts the copy in Sounding's folder, renames the original and points Git's credential helper at its new name.
/// When a step fails the ones before it are undone. Run again, it renews the copy, and takes an updated original.
fn install(tool: &str, original: Option<&Path>, place: &Place) -> Result<String> {
    known(tool)?;
    if tool == "git" {
        bail!(
            "git no se instala todavía: espera a que inovacc-shared/github haga fetch, push, clone, commit, merge y checkout"
        );
    }
    let copy = place.copy(tool);
    let before = Shim::read(&copy);
    if before.is_none() && copy.exists() {
        bail!(
            "{} ya existe y no es de Sounding; no se toca",
            copy.display()
        );
    }
    let found = original
        .map(Path::to_path_buf)
        .or_else(|| first_on_path(tool, &place.path));
    let home = match (&before, found) {
        (Some(shim), None) => shim.home.clone(),
        (Some(shim), Some(exe)) if same(&exe, &copy) => shim.home.clone(),
        (None, None) => bail!("un terminal nuevo no encuentra {tool}.exe; indica --original"),
        (_, Some(exe)) => exe,
    };
    if before.is_some() && !home.is_file() {
        put_copy(&place.me, &copy)?;
        return Ok(format!(
            "{tool}: ya estaba instalado; copia renovada en {}\n",
            copy.display()
        ));
    }
    if !home.is_file() {
        bail!("no existe {}", home.display());
    }
    if same(&home, &copy) || Shim::beside(&home).exists() {
        bail!("{} es otro lanzador, no el original", home.display());
    }
    // with the original renamed, a new terminal has to reach the copy, and before any other program of that name
    let Some(ours) = place.path.iter().position(|d| same(d, &place.folder)) else {
        bail!(
            "{} no está en el PATH de un terminal nuevo; antes: sounding path --add",
            place.folder.display()
        );
    };
    if let Some(other) = place.path[..ours]
        .iter()
        .map(|d| d.join(format!("{tool}.exe")))
        .find(|p| p.is_file() && !same(p, &home))
    {
        bail!(
            "un terminal nuevo encontraría antes {}; no se cambió nada",
            other.display()
        );
    }
    let renamed = home.with_file_name(format!("orig-{tool}.exe"));
    if renamed.exists() && !before.as_ref().is_some_and(|s| same(&s.original, &renamed)) {
        bail!("{} ya existe; no se toca", renamed.display());
    }

    let shim = Shim {
        original: renamed,
        home,
    };
    let undo = || match &before {
        Some(old) => {
            let _ = old.write(&copy);
        }
        None => {
            let _ = std::fs::remove_file(Shim::beside(&copy));
            let _ = std::fs::remove_file(&copy);
        }
    };
    // until the rename the copy runs the original where it is (`Shim::target`)
    if let Err(e) = shim.write(&copy).and_then(|()| put_copy(&place.me, &copy)) {
        undo();
        return Err(e);
    }
    if let Err(e) = std::fs::rename(&shim.home, &shim.original) {
        undo();
        return Err(explain(
            e,
            &format!("no se pudo renombrar {}", shim.home.display()),
        ));
    }
    let pointed = match repoint_all(&place.configs, &shim.home, &shim.original) {
        Ok(n) => n,
        Err(e) => {
            return match std::fs::rename(&shim.original, &shim.home) {
                Ok(()) => {
                    undo();
                    Err(e.context(format!("{} sigue como estaba", shim.home.display())))
                }
                Err(back) => Err(e.context(format!(
                    "{} quedó renombrado y no se pudo deshacer: {back}",
                    shim.original.display()
                ))),
            };
        }
    };
    Ok(format!(
        "{tool}: {} pasa por Sounding\noriginal: {}\nconfiguración de Git: {pointed} rutas de credenciales al original\n",
        copy.display(),
        shim.original.display()
    ))
}

/// Gives the original its name back, and Git's credential helper its path, and takes the copy out.
fn restore(tool: &str, place: &Place) -> Result<String> {
    known(tool)?;
    let copy = place.copy(tool);
    let Some(shim) = Shim::read(&copy) else {
        bail!("{tool} no está instalado en {}", place.folder.display());
    };
    let renamed = !shim.home.is_file();
    if renamed {
        if !shim.original.is_file() {
            bail!("falta {}; no se puede restaurar", shim.original.display());
        }
        std::fs::rename(&shim.original, &shim.home)
            .map_err(|e| explain(e, &format!("no se pudo restaurar {}", shim.home.display())))?;
    }
    if let Err(e) = repoint_all(&place.configs, &shim.original, &shim.home) {
        // Git still names the renamed original: it has to be there
        if renamed && let Err(back) = std::fs::rename(&shim.home, &shim.original) {
            return Err(e.context(format!(
                "Git busca sus credenciales en {}, que ya no está, y no se pudo deshacer: {back}",
                shim.original.display()
            )));
        }
        return Err(e.context(format!("no se restauró; {tool} sigue pasando por Sounding")));
    }
    std::fs::remove_file(Shim::beside(&copy))
        .with_context(|| format!("no se pudo quitar {}", Shim::beside(&copy).display()))?;
    take_out(&copy)?;
    let left = if shim.original.is_file() {
        format!(
            "queda {}, la versión de antes de una actualización\n",
            shim.original.display()
        )
    } else {
        String::new()
    };
    Ok(format!(
        "{tool}: restaurado {}\n{left}",
        shim.home.display()
    ))
}

/// What a new terminal gets when it runs `tool`.
fn status(tool: &str, place: &Place) -> String {
    let copy = place.copy(tool);
    let Some(shim) = Shim::read(&copy) else {
        return "no instalado".to_owned();
    };
    if shim.home.is_file() {
        return format!(
            "no pasa por Sounding: una actualización dejó {} otra vez en su sitio; repite: sounding shims install {tool}",
            shim.home.display()
        );
    }
    if !shim.original.is_file() {
        return format!("roto: falta {}", shim.original.display());
    }
    match first_on_path(tool, &place.path) {
        Some(exe) if same(&exe, &copy) => {
            format!("pasa por Sounding; original en {}", shim.original.display())
        }
        Some(exe) => format!("no pasa por Sounding: antes está {}", exe.display()),
        None => format!(
            "roto: {} no está en el PATH de un terminal nuevo",
            place.folder.display()
        ),
    }
}

/// Copies this program over `copy`. A running program cannot be overwritten on Windows but can be renamed.
fn put_copy(me: &Path, copy: &Path) -> Result<()> {
    let new = copy.with_extension("exe.new");
    std::fs::copy(me, &new).with_context(|| format!("no se pudo copiar a {}", new.display()))?;
    if copy.exists() {
        take_out(copy)?;
    }
    std::fs::rename(&new, copy).with_context(|| format!("no se pudo colocar {}", copy.display()))
}

/// Takes the file `copy` out of its name, running or not. One still running stays as `<name>.old.<n>` and is deleted
/// by a later call.
fn take_out(copy: &Path) -> Result<()> {
    let name = copy
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let prefix = format!("{name}.old.");
    if let Some(dir) = copy.parent()
        && let Ok(files) = std::fs::read_dir(dir)
    {
        for old in files.flatten() {
            if old.file_name().to_string_lossy().starts_with(&prefix) {
                let _ = std::fs::remove_file(old.path());
            }
        }
    }
    let aside = copy.with_file_name(format!("{prefix}{}", std::process::id()));
    std::fs::rename(copy, &aside)
        .with_context(|| format!("no se pudo apartar {}", copy.display()))?;
    let _ = std::fs::remove_file(&aside);
    Ok(())
}

/// [`repoint`] in every file, or in none: when one fails, those already written get their content back.
fn repoint_all(configs: &[PathBuf], from: &Path, to: &Path) -> Result<usize> {
    let mut before = Vec::new();
    for file in configs {
        let content =
            std::fs::read(file).with_context(|| format!("no se pudo leer {}", file.display()))?;
        before.push((file, content));
    }
    let mut n = 0usize;
    for file in configs {
        match repoint(file, from, to) {
            Ok(changed) => n = n.saturating_add(changed),
            Err(e) => {
                let mut e = e.context(format!("en {}", file.display()));
                for (file, content) in &before {
                    if std::fs::read(file).ok().as_ref() != Some(content)
                        && let Err(back) = std::fs::write(file, content)
                    {
                        e = e.context(format!("{} quedó a medias: {back}", file.display()));
                    }
                }
                return Err(e);
            }
        }
    }
    Ok(n)
}

/// In the credential helpers of one Git configuration file, the path `from` becomes `to`; how many changed.
/// `gh auth login` writes the full path of `gh.exe` there, and without this every push over HTTPS would lose its
/// credentials with the rename.
fn repoint(file: &Path, from: &Path, to: &Path) -> Result<usize> {
    let (Some(from), Some(to)) = (from.to_str(), to.to_str()) else {
        bail!("la ruta del original no es texto Unicode");
    };
    let mut config = git2::Config::open(file)?;
    let mut changes: Vec<(String, String, String)> = Vec::new();
    {
        let mut entries = config.entries(Some(r"^credential\..*helper$"))?;
        while let Some(entry) = entries.next() {
            let entry = entry?;
            let (Some(name), Some(value)) = (entry.name(), entry.value()) else {
                continue;
            };
            let new = replaced(value, from, to)
                .or_else(|| replaced(value, &from.replace('\\', "/"), &to.replace('\\', "/")));
            if let Some(new) = new {
                changes.push((name.to_owned(), value.to_owned(), new));
            }
        }
    }
    for (name, old, new) in &changes {
        set_among(&mut config, name, &format!("^{}$", literal(old)), new)?;
    }
    // read again from the disk: what Git will find there is what counts
    let written = git2::Config::open(file)?;
    for (name, _, new) in &changes {
        let mut found = false;
        let mut values = written.multivar(name, None)?;
        while let Some(value) = values.next() {
            found |= value?.value() == Some(new.as_str());
        }
        if !found {
            bail!("{name} no quedó escrito como se esperaba");
        }
    }
    Ok(changes.len())
}

/// Writes `value` over the values of `name` that match `which`. libgit2 1.9.7 escapes a value in `set_str` and not in
/// `set_multivar` (`config_file.c`), so a Windows path went in as `C:\Program` and the file no longer parsed.
fn set_among(config: &mut git2::Config, name: &str, which: &str, value: &str) -> Result<()> {
    let mut escaped = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '\\' => escaped.push_str("\\\\"),
            '"' => escaped.push_str("\\\""),
            '\n' => escaped.push_str("\\n"),
            '\t' => escaped.push_str("\\t"),
            '\u{8}' => escaped.push_str("\\b"),
            c => escaped.push(c),
        }
    }
    config.set_multivar(name, which, &escaped)?;
    Ok(())
}

/// `text` with `from` changed to `to` once, found without ASCII case; `None` when it is not there.
fn replaced(text: &str, from: &str, to: &str) -> Option<String> {
    let at = text.to_ascii_lowercase().find(&from.to_ascii_lowercase())?;
    let end = at.checked_add(from.len())?;
    Some(format!("{}{to}{}", text.get(..at)?, text.get(end..)?))
}

/// A regular expression that matches `text` and nothing else.
fn literal(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_ascii() && !c.is_ascii_alphanumeric() {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Env {
        root: PathBuf,
        /// The original's folder, first on the PATH.
        program: PathBuf,
        place: Place,
    }

    impl Drop for Env {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    fn env(name: &str) -> Env {
        let root =
            std::env::temp_dir().join(format!("sounding-shims-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let program = root.join("GitHub CLI");
        let folder = root.join("bin");
        for dir in [&program, &folder] {
            std::fs::create_dir_all(dir).expect("dir");
        }
        let me = folder.join("sounding.exe");
        std::fs::write(&me, b"SOUNDING").expect("me");
        std::fs::write(program.join("gh.exe"), b"REAL").expect("gh");
        let config = root.join("gitconfig");
        // as `gh auth login` leaves it: an empty value that clears the list, then its own
        let shown = helper(&program.join("gh.exe")).replace('\\', "\\\\");
        let mut text = "[user]\n\tname = x\n".to_owned();
        for host in ["https://github.com", "https://gist.github.com"] {
            text += &format!("[credential \"{host}\"]\n\thelper = \n\thelper = {shown}\n");
        }
        std::fs::write(&config, text).expect("config");
        Env {
            place: Place {
                path: vec![program.clone(), folder.clone()],
                folder,
                configs: vec![config],
                me,
            },
            program,
            root,
        }
    }

    fn helper(gh: &Path) -> String {
        format!("!'{}' auth git-credential", gh.display())
    }

    /// The values of GitHub's credential helper, in order.
    fn helpers(e: &Env) -> Vec<String> {
        let c = git2::Config::open(&e.place.configs[0]).expect("config");
        let mut out = Vec::new();
        let mut entries = c
            .multivar("credential.https://github.com.helper", None)
            .expect("values");
        while let Some(v) = entries.next() {
            out.push(v.expect("value").value().unwrap_or_default().to_owned());
        }
        out
    }

    fn body(p: &Path) -> Vec<u8> {
        std::fs::read(p).unwrap_or_default()
    }

    #[test]
    fn install_renames_the_original_and_moves_git_credentials_and_restore_undoes_both() {
        let e = env("round");
        let (gh, orig) = (e.program.join("gh.exe"), e.program.join("orig-gh.exe"));
        let config = body(&e.place.configs[0]);
        let said = install("gh", None, &e.place).expect("install");
        assert!(said.contains("2 rutas de credenciales"), "{said}");
        assert!(!gh.exists());
        assert_eq!(body(&orig), b"REAL");
        assert_eq!(body(&e.place.copy("gh")), b"SOUNDING");
        assert_eq!(helpers(&e), [String::new(), helper(&orig)]);
        assert!(status("gh", &e.place).starts_with("pasa por Sounding"));

        // again: the copy is renewed and nothing else moves
        std::fs::write(&e.place.me, b"NEWER").expect("me");
        install("gh", None, &e.place).expect("again");
        assert_eq!(body(&e.place.copy("gh")), b"NEWER");
        assert_eq!(body(&orig), b"REAL");

        restore("gh", &e.place).expect("restore");
        assert_eq!(body(&gh), b"REAL");
        assert!(!orig.exists() && !e.place.copy("gh").exists());
        assert_eq!(helpers(&e), [String::new(), helper(&gh)]);
        assert_eq!(body(&e.place.configs[0]), config, "the file is as it was");
        assert_eq!(status("gh", &e.place), "no instalado");
        assert!(restore("gh", &e.place).is_err());
    }

    #[test]
    fn an_update_of_the_tool_is_told_run_and_taken() {
        let e = env("update");
        let (gh, orig) = (e.program.join("gh.exe"), e.program.join("orig-gh.exe"));
        install("gh", None, &e.place).expect("install");
        let shim = Shim::read(&e.place.copy("gh")).expect("shim");
        assert_eq!(shim.target(), orig);
        std::fs::write(&gh, b"UPDATED").expect("update");
        assert!(status("gh", &e.place).contains("una actualización"));
        assert_eq!(shim.target(), gh, "the newer one runs");
        install("gh", None, &e.place).expect("again");
        assert_eq!(body(&orig), b"UPDATED");
        assert!(!gh.exists());
        assert_eq!(helpers(&e)[1], helper(&orig));
        assert!(status("gh", &e.place).starts_with("pasa por Sounding"));
    }

    #[test]
    fn what_would_leave_a_terminal_without_gh_is_refused_with_nothing_changed() {
        let mut e = env("refuse");
        let untouched = |e: &Env| {
            assert_eq!(body(&e.program.join("gh.exe")), b"REAL");
            assert!(!e.place.copy("gh").exists());
            assert!(!Shim::beside(&e.place.copy("gh")).exists());
        };
        let refused = |e: &Env, why: &str| {
            let err = install("gh", None, &e.place).expect_err("refused");
            assert!(format!("{err:#}").contains(why), "{err:#}");
            untouched(e);
        };
        let both = e.place.path.clone();
        e.place.path.pop();
        refused(&e, "sounding path --add");

        let other = e.root.join("other");
        std::fs::create_dir_all(&other).expect("dir");
        std::fs::write(other.join("gh.exe"), b"OTHER").expect("other");
        e.place.path = vec![both[0].clone(), other, both[1].clone()];
        refused(&e, "encontraría antes");

        e.place.path = both;
        std::fs::write(e.program.join("orig-gh.exe"), b"SOMEONE").expect("orig");
        refused(&e, "ya existe");
        std::fs::remove_file(e.program.join("orig-gh.exe")).expect("rm");

        std::fs::write(Shim::beside(&e.program.join("gh.exe")), "path = x").expect("shim");
        refused(&e, "otro lanzador");
        std::fs::remove_file(e.program.join("gh.shim")).expect("rm");

        // a configuration that cannot be read stops after the rename: it is undone
        std::fs::write(&e.place.configs[0], "[credential\n").expect("broken");
        refused(&e, "sigue como estaba");
        assert!(!e.program.join("orig-gh.exe").exists());

        std::fs::write(e.place.copy("gh"), b"THEIRS").expect("theirs");
        assert!(install("gh", None, &e.place).is_err());
        assert_eq!(body(&e.place.copy("gh")), b"THEIRS");
    }

    #[test]
    fn a_git_configuration_that_fails_leaves_the_others_and_the_original_as_they_were() {
        let mut e = env("half");
        let (gh, orig) = (e.program.join("gh.exe"), e.program.join("orig-gh.exe"));
        let good = e.place.configs[0].clone();
        let bad = e.root.join("second");
        std::fs::write(&bad, "[credential\n").expect("broken");
        e.place.configs.push(bad);

        let config = body(&good);
        assert!(install("gh", None, &e.place).is_err());
        assert_eq!(body(&gh), b"REAL");
        assert_eq!(
            body(&good),
            config,
            "the first file was written and put back"
        );

        let bad = e.place.configs.pop().expect("second");
        install("gh", None, &e.place).expect("install");
        let config = body(&good);
        e.place.configs.push(bad);
        assert!(restore("gh", &e.place).is_err());
        assert_eq!(body(&orig), b"REAL", "Git still names it");
        assert!(!gh.exists());
        assert_eq!(body(&good), config);
        assert!(status("gh", &e.place).starts_with("pasa por Sounding"));
    }

    #[test]
    fn git_waits_and_an_unknown_tool_is_refused() {
        let e = env("git");
        std::fs::write(e.program.join("git.exe"), b"GIT").expect("git");
        let err = install("git", None, &e.place).expect_err("git");
        assert!(err.to_string().contains("no se instala todavía"));
        assert_eq!(body(&e.program.join("git.exe")), b"GIT");
        assert!(install("curl", None, &e.place).is_err());
        assert!(restore("curl", &e.place).is_err());
    }

    #[test]
    fn the_program_knows_the_tool_by_its_own_name() {
        assert_eq!(tool_of(Path::new(r"C:\x\gh.exe")), Some("gh"));
        assert_eq!(tool_of(Path::new(r"C:\x\GH.EXE")), Some("gh"));
        assert_eq!(tool_of(Path::new(r"C:\x\sounding.exe")), None);
        assert_eq!(tool_of(Path::new(r"C:\x\sounding-cli.exe")), None);
    }

    #[test]
    fn a_path_is_replaced_without_case_and_only_where_it_is() {
        assert_eq!(
            replaced("!'C:\\A\\GH.exe' auth", "c:\\a\\gh.exe", "D:\\o.exe").as_deref(),
            Some("!'D:\\o.exe' auth")
        );
        assert_eq!(replaced("manager", "c:\\a\\gh.exe", "x"), None);
        assert_eq!(replaced("", "c:\\a\\gh.exe", "x"), None);
    }

    #[test]
    fn access_denied_says_what_to_do() {
        let msg = explain(io::Error::from(io::ErrorKind::PermissionDenied), "x").to_string();
        assert!(msg.contains("administrador") && msg.contains("No se cambió nada"));
        let msg = explain(io::Error::from(io::ErrorKind::NotFound), "x").to_string();
        assert!(!msg.contains("administrador"));
    }
}
