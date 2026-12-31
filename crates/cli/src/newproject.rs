//! `sounding projects` and `sounding new` (operator, 2026-11-14): the projects under the home folder by organization,
//! and a new one made where it belongs. `new` asks what the project is (each answer can come as a flag instead, which
//! is how an agent calls it after asking the person itself), shows the projects that already look like it, ranks the
//! organizations, then creates `<home>\<org>\<name>` with its bootstrap and one commit, makes the GitHub repository
//! (private unless `--public`) and pushes, indexes it, and opens Claude Code or Codex in it.

use std::io::{BufRead as _, IsTerminal as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context as _, Result, bail};
use index::Index;
use project::{Brief, Kind, Stack};

/// Where the home folder is remembered: next to the index.
fn home_file(db: &Path) -> PathBuf {
    db.with_file_name("home.txt")
}

/// The home folder: `--home`, else `SOUNDING_HOME`, else the one remembered with `sounding projects --set-home`.
///
/// # Errors
/// Fails when none is given and none was remembered.
pub fn home(db: &Path, given: Option<PathBuf>) -> Result<PathBuf> {
    if let Some(h) = given.or_else(|| std::env::var_os("SOUNDING_HOME").map(PathBuf::from)) {
        return Ok(h);
    }
    let saved = std::fs::read_to_string(home_file(db)).ok();
    match saved.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => Ok(PathBuf::from(s)),
        None => bail!(
            "no sé cuál es tu carpeta de proyectos: fíjala una vez con `sounding projects --set-home <carpeta>`"
        ),
    }
}

/// Remembers `dir` as the home folder.
///
/// # Errors
/// Fails when `dir` is not a folder or the file cannot be written.
pub fn set_home(db: &Path, dir: &Path) -> Result<()> {
    if !dir.is_dir() {
        bail!("{} no es una carpeta", dir.display());
    }
    std::fs::write(home_file(db), dir.to_string_lossy().as_bytes())
        .with_context(|| format!("writing {}", home_file(db).display()))
}

/// `sounding projects`: the organizations and their projects, or one organization's.
///
/// # Errors
/// Fails only when the JSON cannot be written.
pub fn projects(home: &Path, org: Option<&str>, json: bool) -> Result<String> {
    let mut orgs = project::orgs(home);
    if let Some(o) = org {
        orgs.retain(|x| x.name.eq_ignore_ascii_case(o));
    }
    if json {
        return Ok(serde_json::to_string_pretty(&orgs)?);
    }
    let mut out = format!("{}\n", home.display());
    for o in &orgs {
        out.push_str(&format!("\n{}  ({} proyectos)\n", o.name, o.repos.len()));
        for r in &o.repos {
            let stacks: Vec<&str> = r.stacks.iter().map(|s| s.as_str()).collect();
            out.push_str(&format!(
                "  {:<32} {:<12} {}\n",
                r.name,
                if stacks.is_empty() {
                    "-".to_owned()
                } else {
                    stacks.join(",")
                },
                r.about.as_deref().unwrap_or("")
            ));
        }
    }
    if orgs.is_empty() {
        out.push_str("\n(ninguna organización con repositorios)\n");
    }
    Ok(out)
}

/// What `sounding new` was given on the command line.
#[derive(Debug, Default)]
pub struct NewArgs {
    pub name: Option<String>,
    pub org: Option<String>,
    pub about: Option<String>,
    pub why: Option<String>,
    pub users: Option<String>,
    pub stack: Option<String>,
    pub kind: Option<String>,
    pub notes: Vec<String>,
    pub public: bool,
    pub no_github: bool,
    pub harness: Option<String>,
    pub yes: bool,
    /// Show what would be made and stop.
    pub dry_run: bool,
}

/// Asks the person on the terminal; the answer, or `default` when it is empty.
struct Asker {
    interactive: bool,
}

impl Asker {
    fn ask(&self, question: &str, default: Option<&str>, flag: &str) -> Result<String> {
        if !self.interactive {
            return match default {
                Some(d) => Ok(d.to_owned()),
                None => bail!("falta {flag} (no hay una terminal para preguntarlo)"),
            };
        }
        match default {
            Some(d) if !d.is_empty() => print!("{question} [{d}]: "),
            _ => print!("{question}: "),
        }
        std::io::stdout().flush()?;
        let mut line = String::new();
        std::io::stdin().lock().read_line(&mut line)?;
        let line = line.trim();
        Ok(if line.is_empty() {
            default.unwrap_or("").to_owned()
        } else {
            line.to_owned()
        })
    }

    fn yes(&self, question: &str, default: bool) -> Result<bool> {
        if !self.interactive {
            return Ok(default);
        }
        let a = self.ask(question, Some(if default { "S/n" } else { "s/N" }), "")?;
        Ok(match a.to_lowercase().as_str() {
            "s" | "si" | "sí" | "y" | "yes" => true,
            "n" | "no" => false,
            _ => default,
        })
    }
}

fn given(v: &Option<String>) -> Option<String> {
    v.as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

/// The brief, from the flags and, for what they leave out, the questions.
fn gather(a: &NewArgs, asker: &Asker, home: &Path) -> Result<Brief> {
    let name = match given(&a.name) {
        Some(n) => n,
        None => asker.ask("¿Cómo se llama el proyecto?", None, "el nombre")?,
    };
    let name = project::slug(&name);
    if !project::valid_name(&name) {
        bail!("el nombre «{name}» no vale: minúsculas, dígitos y «-»");
    }
    let about = match given(&a.about) {
        Some(s) => s,
        None => asker.ask("¿Qué hace, en una frase?", None, "--about")?,
    };
    let why = match given(&a.why) {
        Some(s) => s,
        None => asker.ask(
            "¿Por qué lo quieres: qué problema te quita?",
            Some(""),
            "--why",
        )?,
    };
    let users = match given(&a.users) {
        Some(s) => s,
        None => asker.ask("¿Quién lo usa?", Some(""), "--users")?,
    };
    let stack_names: Vec<&str> = Stack::ALL.iter().map(|s| s.as_str()).collect();
    let stack_text = match given(&a.stack) {
        Some(s) => s,
        None => asker.ask(
            &format!("¿Con qué se construye? ({})", stack_names.join(", ")),
            None,
            "--stack",
        )?,
    };
    let stack = Stack::parse(&stack_text)
        .with_context(|| format!("no conozco «{stack_text}»: {}", stack_names.join(", ")))?;
    let kind_default = match stack {
        Stack::Tauri => "desktop",
        _ => "cli",
    };
    let kind_names: Vec<&str> = Kind::ALL.iter().map(|k| k.as_str()).collect();
    let kind_text = match given(&a.kind) {
        Some(s) => s,
        None => asker.ask(
            &format!("¿Qué produce? ({})", kind_names.join(", ")),
            Some(kind_default),
            "--kind",
        )?,
    };
    let kind = Kind::parse(&kind_text)
        .with_context(|| format!("no conozco «{kind_text}»: {}", kind_names.join(", ")))?;
    let mut notes = a.notes.clone();
    if notes.is_empty() && asker.interactive {
        println!(
            "¿Algo más que deba saber? Funciones, integraciones, límites; una cosa por línea, línea vacía para terminar."
        );
        loop {
            let l = asker.ask(" ·", Some(""), "")?;
            if l.is_empty() {
                break;
            }
            notes.push(l);
        }
    }
    let mut brief = Brief {
        name,
        org: String::new(),
        about,
        why,
        users,
        stack,
        kind,
        notes,
        private: !a.public,
    };

    let orgs = project::orgs(home);
    let alike = project::similar(&orgs, &brief, 0.15);
    if !alike.is_empty() {
        println!("\nYa tienes proyectos que se le parecen:");
        for s in alike.iter().take(5) {
            println!(
                "  {}/{}  ({}% de palabras en común: {})  {}",
                s.org,
                s.name,
                (s.score * 100.0).round(),
                s.shared.join(", "),
                s.about.as_deref().unwrap_or("")
            );
        }
        if !asker.yes("¿Sigo con uno nuevo igualmente?", true)? {
            bail!("no se creó nada");
        }
    }

    let ranked = project::suggest(&orgs, &brief);
    brief.org = match given(&a.org) {
        Some(o) => {
            if let Some(s) = ranked.first().filter(|s| !s.org.eq_ignore_ascii_case(&o)) {
                println!(
                    "
(--org {o}; la que más se parece es {}: {})",
                    s.org,
                    s.reasons.join("; ")
                );
            }
            o
        }
        None => {
            if !ranked.is_empty() {
                println!("\n¿En qué organización?");
                for (i, s) in ranked.iter().enumerate() {
                    println!("  {}. {:<20} {}", i + 1, s.org, s.reasons.join("; "));
                }
            }
            let first = ranked.first().map(|s| s.org.clone());
            let pick = asker.ask("Número o nombre", first.as_deref(), "--org")?;
            match pick.parse::<usize>() {
                Ok(n) if n >= 1 && n <= ranked.len() => ranked[n - 1].org.clone(),
                _ => pick,
            }
        }
    };
    if brief.org.is_empty() {
        bail!("falta la organización (--org)");
    }
    Ok(brief)
}

/// The local Go toolchain's version, e.g. `1.25.1`, when `go` is installed.
fn go_version() -> Option<String> {
    let out = Command::new("go")
        .args(["env", "GOVERSION"])
        .output()
        .ok()?;
    let v = String::from_utf8_lossy(&out.stdout)
        .trim()
        .trim_start_matches("go")
        .to_owned();
    (out.status.success() && !v.is_empty()).then_some(v)
}

/// Now, as RFC 3339 UTC, and the year, from the system clock.
fn now_utc() -> (String, i32) {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let days = i64::try_from(secs / 86_400).unwrap_or(0);
    let rem = secs % 86_400;
    // civil-from-days (Howard Hinnant)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    let s = format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    );
    (s, i32::try_from(y).unwrap_or(1970))
}

/// Makes the GitHub repository for `brief` and pushes `main` to it; the repository's address.
fn publish(brief: &Brief, dir: &Path) -> Result<String> {
    let token = github::auth::token_for_host("github.com")
        .context("leyendo la sesión de GitHub")?
        .context("no hay sesión de GitHub en esta máquina (gh auth login)")?;
    let client = github::Client::new(token.expose()).context("cliente de GitHub")?;
    let mut spec = github::repo::RepoCreate::private(brief.name.clone());
    spec.owner = Some(brief.org.clone());
    spec.description = Some(brief.about.trim().to_owned());
    if !brief.private {
        spec.visibility = github::repo::RepoVisibility::Public;
    }
    let made = client
        .repo_create(&spec)
        .context("creando el repositorio en GitHub")?;
    let git = |args: &[&str]| -> Result<()> {
        let st = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .status()
            .with_context(|| format!("git {}", args.join(" ")))?;
        if !st.success() {
            bail!("git {} terminó con {st}", args.join(" "));
        }
        Ok(())
    };
    git(&["remote", "add", "origin", &made.clone_url])?;
    git(&["push", "-u", "origin", "main"])?;
    Ok(made.html_url)
}

/// The program `name` on the PATH (`.exe`, `.cmd`, `.bat`), as the command that runs it.
pub(crate) fn on_path(name: &str) -> Option<Command> {
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        for ext in ["exe", "cmd", "bat"] {
            let p = dir.join(format!("{name}.{ext}"));
            if p.is_file() {
                return Some(if ext == "exe" {
                    Command::new(p)
                } else {
                    let mut c = Command::new("cmd");
                    c.arg("/c").arg(p);
                    c
                });
            }
        }
    }
    None
}

/// Whether the harness runs on this terminal: only when both what it reads and what it writes are one. Without
/// that, claude falls into `--print` mode with no prompt and ends at once (BUG-79).
fn runs_here(stdin_terminal: bool, stdout_terminal: bool) -> bool {
    stdin_terminal && stdout_terminal
}

/// What is said when the harness was opened in a new tab.
fn opened_in_tab(harness: &str, dir: &Path) -> String {
    format!(
        "aquí no hay una terminal: {harness} se abrió en una pestaña nueva de Windows Terminal, en {}",
        dir.display()
    )
}

/// What is said when the tab could not be opened, with the way to open the session by hand and, when it was saved
/// under `saved`, the way to open it from the list.
fn not_opened(harness: &str, dir: &Path, why: &str, saved: Option<&str>) -> String {
    let kept = saved.map_or_else(String::new, |name| {
        format!("\n  la sesión queda guardada: sounding sessions open {name}")
    });
    format!(
        "no se abrió ninguna sesión: {why}\n  para abrirla a mano: cd \"{}\" y después {harness}{kept}",
        dir.display()
    )
}

/// Saves the session about to start and says so; returns its name. A failure is said on stderr and does not stop
/// the opening.
fn keep_session(idx: &Index, harness: &str, dir: &Path) -> Option<String> {
    match crate::sessions::keep(idx, harness, dir) {
        Ok(name) => {
            println!("sesión guardada: {name} (sounding sessions open {name})");
            Some(name)
        }
        Err(e) => {
            eprintln!("la sesión no se guardó: {e:#}");
            None
        }
    }
}

/// Opens `harness` (`claude`, `codex`) in `dir` and saves the session in `idx`: on this terminal, waiting for it;
/// without a terminal, in a new Windows Terminal tab. A tab that cannot be opened is said on stderr and is not an
/// error: what the caller made is already there.
///
/// # Errors
/// Fails, on a terminal only, when the harness is not on the PATH or cannot be started.
pub(crate) fn launch(idx: &Index, harness: &str, dir: &Path) -> Result<()> {
    if !runs_here(
        std::io::stdin().is_terminal(),
        std::io::stdout().is_terminal(),
    ) {
        let saved = keep_session(idx, harness, dir);
        match crate::sessions::open_new(harness, dir, saved.as_deref()) {
            Ok(()) => println!("{}", opened_in_tab(harness, dir)),
            Err(e) => eprintln!(
                "{}",
                not_opened(harness, dir, &format!("{e:#}"), saved.as_deref())
            ),
        }
        return Ok(());
    }
    let mut cmd = on_path(harness).with_context(|| format!("«{harness}» no está en el PATH"))?;
    keep_session(idx, harness, dir);
    let st = cmd
        .current_dir(dir)
        .status()
        .with_context(|| format!("abriendo {harness}"))?;
    if !st.success() {
        eprintln!("{harness} terminó con {st}");
    }
    Ok(())
}

/// Whether the repository may be made: `--yes` said so, or there is a terminal to ask on (BUG-210).
fn may_create(yes: bool, interactive: bool) -> Result<()> {
    if yes || interactive {
        return Ok(());
    }
    bail!("no hay una terminal para preguntar si lo creo: añade --yes; no se creó nada")
}

/// `sounding new`.
///
/// # Errors
/// Fails when the brief is incomplete without a terminal, there is neither a terminal nor `--yes` to say it may be
/// made (BUG-210), the person declines, or the local repository cannot be made. A GitHub or push failure leaves the
/// local repository in place, indexed, and is the error at the end.
pub fn new(idx: &mut Index, home: &Path, a: &NewArgs) -> Result<()> {
    let asker = Asker {
        interactive: std::io::stdin().is_terminal() && !a.yes,
    };
    let brief = gather(a, &asker, home)?;
    let dir = home.join(&brief.org).join(&brief.name);
    let (owner, email) =
        project::identity().context("tu identidad de git (user.name, user.email)")?;
    let (now, year) = now_utc();
    let ctx = project::Context {
        owner: owner.clone(),
        year,
        now,
        go_version: if brief.stack == Stack::Go {
            go_version()
        } else {
            None
        },
    };
    let files = project::files(&brief, &ctx);

    println!(
        "\n{}  ({} {}, {})\n  {}\n  archivos: {}\n  GitHub: {}",
        dir.display(),
        brief.stack.as_str(),
        brief.kind.as_str(),
        if brief.private { "privado" } else { "público" },
        brief.about.trim(),
        files
            .iter()
            .map(|(p, _)| p.as_str())
            .collect::<Vec<_>>()
            .join(", "),
        if a.no_github {
            "no".to_owned()
        } else {
            format!("github.com/{}/{}", brief.org, brief.name)
        }
    );
    if a.dry_run {
        println!("(--dry-run: no se creó nada)");
        return Ok(());
    }
    may_create(a.yes, asker.interactive)?;
    if !asker.yes("¿Lo creo?", true)? {
        bail!("no se creó nada");
    }

    let sig = git2::Signature::now(&owner, &email)?;
    let made = project::create(&dir, &files, &sig)?;
    println!(
        "creado  {}  {} en main",
        made.path.display(),
        &made.commit[..10]
    );

    let mut unpublished = false;
    if a.no_github {
        println!("GitHub: no (--no-github)");
    } else {
        match publish(&brief, &dir) {
            Ok(url) => println!("GitHub: {url}"),
            Err(e) => {
                unpublished = true;
                eprintln!(
                    "GitHub: no se publicó: {e:#}\n  el repositorio local queda en {}",
                    dir.display()
                );
            }
        }
    }

    match crate::scan_into(idx, &dir, 0, git::ScanLimits::default(), &mut |_| {}) {
        Ok(o) => println!("índice: {} repositorio", o.found),
        Err(e) => eprintln!("índice: no se indexó: {e:#}"),
    }

    let harness = match given(&a.harness) {
        Some(h) => h,
        None => asker.ask(
            "¿Abro claude, codex o nada?",
            Some(if asker.interactive { "claude" } else { "nada" }),
            "",
        )?,
    };
    let harness = harness.to_lowercase();
    if harness == "claude" || harness == "codex" {
        launch(idx, &harness, &dir)?;
    }
    println!("cd \"{}\"", dir.display());
    if unpublished {
        bail!("el repositorio está hecho en esta máquina, pero no se publicó en GitHub");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_made_without_a_yes_or_a_terminal() {
        assert!(may_create(false, false).is_err());
        assert!(may_create(true, false).is_ok());
        assert!(may_create(false, true).is_ok());
    }

    #[test]
    fn the_harness_runs_here_only_with_a_terminal_on_both_ends() {
        assert!(runs_here(true, true));
        assert!(!runs_here(false, true));
        assert!(!runs_here(true, false));
        assert!(!runs_here(false, false));
    }

    #[test]
    fn the_messages_say_the_folder_and_how_to_open_it_by_hand() {
        let dir = Path::new(r"B:\a folder");
        let opened = opened_in_tab("claude", dir);
        assert!(opened.contains("pestaña nueva"), "{opened}");
        assert!(opened.contains(r"B:\a folder"), "{opened}");
        let failed = not_opened("codex", dir, "wt no está", None);
        assert!(failed.starts_with("no se abrió ninguna sesión: wt no está"));
        assert!(
            failed.contains("cd \"B:\\a folder\" y después codex"),
            "{failed}"
        );
        assert!(!failed.contains("guardada"), "{failed}");
        let kept = not_opened("codex", dir, "wt no está", Some("tool-2"));
        assert!(kept.contains("sounding sessions open tool-2"), "{kept}");
    }
}
