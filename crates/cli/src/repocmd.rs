//! `sounding repo`: repositories as `gh repo` handles them, each one in its place under the destination,
//! `<destination>\<org>\<repo>` (operator, 2026-11-15: «cuando yo dé por CLI … repo list, o repo clone, él haga el
//! clonaje»). The GitHub side is the shared `github` crate: its listing, its clone plan, and `gitcli`, which runs it.
//! Sounding adds what `gh` does not know: where each repository already is on this machine, from the index. A
//! repository the index already holds is not cloned again: another copy is what the destination exists to end.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail};
use index::Index;
use serde::Serialize;

use crate::{ScanOutcome, read_repo, store_read};

/// The destination: `given`, else the person's setting `destination`.
///
/// # Errors
/// Neither is there.
pub fn destination(idx: &Index, given: Option<PathBuf>) -> Result<PathBuf> {
    if let Some(d) = given {
        return Ok(d);
    }
    match idx.setting(index::SETTING_DESTINATION)? {
        Some(d) if !d.trim().is_empty() => Ok(PathBuf::from(d.trim())),
        _ => bail!(
            "no hay destino: dalo con --dest o guárdalo con `sounding setting destination <carpeta>`"
        ),
    }
}

pub(crate) fn client() -> Result<github::Client> {
    let token = github::auth::token_for_host("github.com")
        .context("leyendo la sesión de GitHub")?
        .context("no hay sesión de GitHub en esta máquina (gh auth login)")?;
    github::Client::new(token.expose()).context("cliente de GitHub")
}

/// Every root the index holds, by the project key of its `origin` (`github:<org>/<repo>`), only those on disk.
fn local_roots(idx: &Index) -> Result<BTreeMap<String, Vec<String>>> {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for r in idx.repositories()? {
        if let Some(k) = r.origin_key
            && Path::new(&r.root).exists()
        {
            out.entry(k).or_default().push(r.root);
        }
    }
    Ok(out)
}

/// The project key of a GitHub repository, as the index writes it.
fn key_of(name_with_owner: &str) -> String {
    format!("github:{}", name_with_owner.to_lowercase())
}

#[derive(Serialize)]
struct Listed {
    repo: String,
    private: bool,
    fork: bool,
    archived: bool,
    pushed_at: Option<String>,
    description: Option<String>,
    /// Where it is on this machine; empty when nowhere.
    local: Vec<String>,
}

/// `sounding repo list`: the repositories of `owner` on GitHub (the signed-in account's by default), each with where
/// it is on this machine.
///
/// # Errors
/// No GitHub session, GitHub refused, or the index cannot be read.
pub fn list(idx: &Index, owner: Option<String>, limit: usize, json: bool) -> Result<String> {
    let opts = github::repo::RepoListOptions {
        owner,
        limit: Some(limit),
        ..Default::default()
    };
    let got = client()?
        .repo_list(&opts)
        .context("leyendo los repositorios en GitHub")?;
    let local = local_roots(idx)?;
    let rows: Vec<Listed> = got
        .repos
        .into_iter()
        .map(|r| Listed {
            local: local
                .get(&key_of(&r.name_with_owner))
                .cloned()
                .unwrap_or_default(),
            repo: r.name_with_owner,
            private: r.is_private,
            fork: r.is_fork,
            archived: r.is_archived,
            pushed_at: r.pushed_at,
            description: r.description,
        })
        .collect();
    if json {
        return Ok(serde_json::to_string_pretty(&rows)?);
    }
    let here = rows.iter().filter(|r| !r.local.is_empty()).count();
    let mut s = format!(
        "{} repositorios{}; {here} en esta máquina, {} no\n",
        rows.len(),
        if got.truncated {
            " (la lista se cortó en el límite)"
        } else {
            ""
        },
        rows.len() - here
    );
    for r in &rows {
        let mut tags = vec![if r.private { "privado" } else { "público" }];
        if r.fork {
            tags.push("fork");
        }
        if r.archived {
            tags.push("archivado");
        }
        let at = r
            .pushed_at
            .as_deref()
            .map_or("", |p| p.get(..10).unwrap_or(p));
        let place = match r.local.as_slice() {
            [] => "no está en esta máquina".to_owned(),
            [one] => one.clone(),
            [first, rest @ ..] => format!("{first} y {} copias más", rest.len()),
        };
        let _ = writeln!(
            s,
            "{:<44} {:<22} {at:<10}  {place}",
            r.repo,
            tags.join(", ")
        );
    }
    Ok(s)
}

/// What to say when the index already holds `full` (`owner/name`) on disk: where it is, and, when no copy is under
/// `dest`, the move that brings it there. `None` when it is nowhere on this machine.
fn already_here(idx: &Index, full: &str, dest: &Path) -> Result<Option<String>> {
    let Some(roots) = local_roots(idx)?.get(&key_of(full)).cloned() else {
        return Ok(None);
    };
    // in its place only at `<dest>\<org>\<repo>`: a copy in a leftover folder under the destination is still to bring
    let dest_s = dest.to_string_lossy();
    let inside: Vec<&str> = roots
        .iter()
        .filter(|r| organize::canonical(r, &dest_s))
        .map(String::as_str)
        .collect();
    Ok(Some(if inside.is_empty() {
        format!(
            "{full} ya está en {}: no se clona otra copia; `sounding organize move <carpeta> --dest {}` lo trae con su trabajo",
            roots.join(", "),
            dest.display()
        )
    } else {
        format!(
            "{full} ya está en {}: no se clona otra copia",
            inside.join(", ")
        )
    }))
}

/// `sounding repo clone <repo>`: clones it into `<dest>\<org>\<repo>`, `upstream` added for a fork, and indexes it.
/// When the index already holds it on disk, nothing is cloned and where it is is said.
///
/// # Errors
/// No GitHub session, GitHub or git refused, the target is taken, or the index cannot be written.
pub fn clone(idx: &mut Index, arg: &str, dest: &Path) -> Result<String> {
    // GitHub is asked only when it must be: for a bare name (whose account), and to clone
    let mut session = None;
    let login = if arg.contains('/') || arg.contains(':') {
        String::new()
    } else {
        let c = client()?;
        let l = c.current_login().context("leyendo tu cuenta de GitHub")?;
        session = Some(c);
        l
    };
    let repo = github::repo::parse_clone_target(arg, &login)
        .with_context(|| format!("«{arg}» no es un repositorio"))?;
    if repo.host() != "github.com" {
        bail!("solo github.com por ahora: {}", repo.host());
    }
    let c = match session {
        Some(c) => c,
        None => client()?,
    };
    clone_target(idx, &repo, &c, dest)
}

fn clone_target(
    idx: &mut Index,
    repo: &github::Repository,
    client: &github::Client,
    dest: &Path,
) -> Result<String> {
    let full = format!("{}/{}", repo.owner(), repo.name());
    if let Some(said) = already_here(idx, &full, dest)? {
        return Ok(said);
    }
    let plan = client
        .repo_clone_plan(repo, github::repo::GitProtocol::Https)
        .with_context(|| format!("leyendo {full} en GitHub"))?;
    let key = domain::origin::normalize_origin(&plan.clone_url)
        .with_context(|| format!("la dirección de {full} no da organización y nombre"))?;
    let target = dest.join(&key.org).join(&key.repo);
    if target.exists()
        && (!target.is_dir() || std::fs::read_dir(&target).is_ok_and(|mut d| d.next().is_some()))
    {
        bail!(
            "{} existe y no está vacía: no se clona encima",
            target.display()
        );
    }
    let upstream_warning = clone_plan(&plan, &target)?;
    let mut seen = ScanOutcome::default();
    store_read(
        idx,
        &target,
        &read_repo(&target, git::ScanLimits::default()),
        &mut seen,
    )?;
    let mut s = format!("{full} clonado en {}", target.display());
    match (&plan.upstream, &upstream_warning) {
        (_, Some(w)) => {
            use std::fmt::Write as _;
            let _ = write!(s, "; aviso: {w}");
        }
        (Some(_), None) => s.push_str(", con su upstream"),
        (None, None) => {}
    }
    s.push_str(if seen.indexed > 0 {
        "; indexado"
    } else {
        "; no se pudo indexar"
    });
    Ok(s)
}

/// Clones `plan` into `target`. For a fork, the parent is then added as `upstream` and fetched; when that fetch
/// fails, the clone is kept and the reason comes back as a warning, so the repository is still indexed (BUG-170).
///
/// # Errors
/// The clone itself failed.
fn clone_plan(plan: &github::repo::ClonePlan, target: &Path) -> Result<Option<String>> {
    let mut origin_only = plan.clone();
    let upstream = origin_only.upstream.take();
    github::gitcli::clone(&origin_only, target)?;
    let Some(github::repo::RemoteAction::Add { name, url }) = upstream else {
        return Ok(None);
    };
    // git's progress stays on the terminal; only its last error line is kept for the warning
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(target)
        .args(["remote", "add", "-f", &name, &url])
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .output();
    Ok(match out {
        Ok(o) if o.status.success() => None,
        Ok(o) => {
            let err = String::from_utf8_lossy(&o.stderr);
            let reason = err
                .lines()
                .rev()
                .find(|l| {
                    l.trim_start().starts_with("error") || l.trim_start().starts_with("fatal")
                })
                .unwrap_or("git terminó con error")
                .trim()
                .to_owned();
            Some(format!(
                "{name} ({url}) no se pudo traer: {reason}; `git -C {} fetch {name}` lo intenta de nuevo",
                target.display()
            ))
        }
        Err(e) => Some(format!("{name} no se añadió: {e}")),
    })
}

/// Resolve a GitHub organization login from a login or its organization URL.
pub fn organization_owner(input: &str) -> Result<String> {
    let value = input.trim().trim_start_matches('@');
    let owner = if let Some(path) = value.strip_prefix("https://github.com/") {
        let path = path.trim_end_matches('/');
        if path.contains('/') || path.contains('?') || path.contains('#') {
            bail!("usa el perfil de la organización, por ejemplo https://github.com/usestrix");
        }
        path
    } else if value.contains("://")
        || value.contains('/')
        || value.contains('?')
        || value.contains('#')
    {
        bail!("solo se aceptan nombres de organización o perfiles https://github.com/<org>");
    } else {
        value
    };
    let bytes = owner.as_bytes();
    let valid = (1..=39).contains(&bytes.len())
        && bytes.first().is_some_and(u8::is_ascii_alphanumeric)
        && bytes.last().is_some_and(u8::is_ascii_alphanumeric)
        && bytes
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || *b == b'-')
        && !owner.contains("--");
    if !valid {
        bail!("«{input}» no es un nombre válido de organización de GitHub");
    }
    Ok(owner.to_owned())
}

/// Add every public repository of a GitHub organization under the configured destination and index it.
/// Existing indexed copies are left in place; occupied targets and per-repository failures are reported without
/// overwriting anything. A truncated GitHub listing is refused before the first clone.
pub fn add_organization(idx: &mut Index, input: &str, dest: &Path) -> Result<String> {
    add_organization_counted(idx, input, dest).map(|(text, _)| text)
}

/// [`add_organization`], with the number of repositories that failed, so that the command line can end with a
/// non-zero exit code after printing the whole report (BUG-170).
///
/// # Errors
/// As [`add_organization`].
pub fn add_organization_counted(
    idx: &mut Index,
    input: &str,
    dest: &Path,
) -> Result<(String, usize)> {
    let owner = organization_owner(input)?;
    let client = client()?;
    let listing = client
        .repo_list(&github::repo::RepoListOptions {
            owner: Some(owner.clone()),
            limit: None,
            ..Default::default()
        })
        .with_context(|| format!("listando los repositorios públicos y privados de @{owner}"))?;
    if listing.truncated {
        bail!("GitHub devolvió una lista incompleta de @{owner}; no se clonó ningún repositorio");
    }

    let repositories: Vec<_> = listing
        .repos
        .into_iter()
        .filter(|repo| {
            repo.name_with_owner
                .split_once('/')
                .is_some_and(|(repo_owner, _)| repo_owner.eq_ignore_ascii_case(&owner))
        })
        .collect();
    let private = repositories.iter().filter(|repo| repo.is_private).count();
    let public: Vec<_> = repositories
        .into_iter()
        .filter(|repo| !repo.is_private)
        .collect();
    if public.is_empty() {
        return Ok((
            format!(
                "@{owner}: no hay repositorios públicos para agregar; se omitieron {private} repositorios privados."
            ),
            0,
        ));
    }

    let mut added: Vec<String> = Vec::new();
    let mut already = Vec::new();
    let mut failures = Vec::new();
    for remote in public {
        let Ok(repo) = github::repo::parse_clone_target(&remote.name_with_owner, "") else {
            failures.push(format!(
                "{}: no se pudo interpretar el nombre",
                remote.name_with_owner
            ));
            continue;
        };
        match clone_target(idx, &repo, &client, dest) {
            Ok(result) if result.contains("ya está en") => already.push(result),
            // Codex review of #128: a clone the index could not read was not added
            Ok(result) if result.contains("; no se pudo indexar") => failures.push(result),
            Ok(result) => added.push(result),
            Err(error) => failures.push(format!("{}: {error:#}", remote.name_with_owner)),
        }
    }

    let mut output = format!(
        "@{owner}: {} repositorios públicos revisados; {} agregados en {}; {} ya estaban; {private} privados omitidos; {} con errores.",
        added.len() + already.len() + failures.len(),
        added.len(),
        dest.join(&owner).display(),
        already.len(),
        failures.len(),
    );
    let failed = failures.len();
    // a clone kept with a warning (its upstream could not be fetched) is named too
    let warned = added.into_iter().filter(|a| a.contains("; aviso: "));
    for detail in already.into_iter().chain(warned).chain(failures) {
        use std::fmt::Write as _;
        let _ = write!(output, "\n- {detail}");
    }
    Ok((output, failed))
}

/// What a move asks of GitHub; the real one is [`GithubTransfer`], the tests' is a fake.
pub trait Transfer {
    /// Asks GitHub to hand `org/repo` to `to`.
    ///
    /// # Errors
    /// GitHub refused or could not be reached.
    fn transfer(&self, org: &str, repo: &str, to: &str) -> Result<()>;

    /// Returns once `to/repo` answers on GitHub.
    ///
    /// # Errors
    /// It did not answer in time.
    fn wait_ready(&self, to: &str, repo: &str) -> Result<()>;
}

/// [`Transfer`] over the shared `github` client: `POST /repos/{org}/{repo}/transfer`, then `GET /repos/{to}/{repo}`
/// every 2 s for up to 30 s.
pub struct GithubTransfer(github::Client);

impl GithubTransfer {
    /// # Errors
    /// No GitHub session on this machine.
    pub fn new() -> Result<Self> {
        Ok(Self(client()?))
    }
}

impl Transfer for GithubTransfer {
    fn transfer(&self, org: &str, repo: &str, to: &str) -> Result<()> {
        self.0
            .api()
            .post::<serde_json::Value>(
                &format!("repos/{org}/{repo}/transfer"),
                &serde_json::json!({ "new_owner": to }),
            )
            .map(|_| ())
            .with_context(|| format!("GitHub no aceptó la transferencia de {org}/{repo} a {to}"))
    }

    fn wait_ready(&self, to: &str, repo: &str) -> Result<()> {
        let started = std::time::Instant::now();
        loop {
            if self
                .0
                .api()
                .get::<serde_json::Value>(&format!("repos/{to}/{repo}"), &[])
                .is_ok()
            {
                return Ok(());
            }
            if started.elapsed() >= std::time::Duration::from_secs(30) {
                bail!("{to}/{repo} no respondió en 30 s");
            }
            std::thread::sleep(std::time::Duration::from_secs(2));
        }
    }
}

/// The [`Transfer`] of a `--dry-run`, which never reaches GitHub: it has no session to ask for and refuses any call.
pub struct NoTransfer;

impl Transfer for NoTransfer {
    fn transfer(&self, _: &str, _: &str, _: &str) -> Result<()> {
        bail!("--dry-run no habla con GitHub")
    }

    fn wait_ready(&self, _: &str, _: &str) -> Result<()> {
        bail!("--dry-run no habla con GitHub")
    }
}

/// `url` with its GitHub owner segment replaced by `to`, the form kept (https, scp-like or ssh). `None` when `url`
/// has no `github.com/<owner>/` or `github.com:<owner>/` in it.
fn retarget_origin(url: &str, to: &str) -> Option<String> {
    let host = url.to_ascii_lowercase().find("github.com")? + "github.com".len();
    let rest = url.get(host..)?;
    rest.chars().next().filter(|c| matches!(c, '/' | ':'))?;
    let owner = rest[1..].find('/')?;
    Some(format!(
        "{}{}{to}{}",
        &url[..host],
        &rest[..1],
        &rest[1 + owner..]
    ))
}

/// The lowercase, backslash form of `p`, for comparing roots the way Windows does.
fn folded(p: &str) -> String {
    p.replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase()
}

/// Whether `path` is `root` or inside it.
fn is_under(path: &str, root: &str) -> bool {
    let (p, r) = (folded(path), folded(root));
    p == r || p.starts_with(&format!("{r}\\"))
}

/// Why the working tree at `root` cannot move, if it cannot: uncommitted or untracked files, or a linked worktree.
fn blocked(root: &Path) -> Result<Option<String>> {
    let repo =
        git2::Repository::open(root).with_context(|| format!("abriendo {}", root.display()))?;
    // counted as git counts them, the count the rest of the product uses (BUG-158): libgit2's statuses took a
    // line-ending artefact for work
    match project::worktree::uncommitted(&repo) {
        Some(0) => {}
        Some(n) => {
            return Ok(Some(format!(
                "{} tiene {n} archivos sin confirmar o sin seguimiento: confírmalos o guárdalos primero",
                root.display()
            )));
        }
        None => {
            return Ok(Some(format!(
                "no se pudo leer el estado de {}: no se mueve sin saber si tiene archivos sin confirmar",
                root.display()
            )));
        }
    }
    let linked = repo.worktrees()?;
    if !linked.is_empty() {
        let names: Vec<&str> = linked.iter().flatten().collect();
        return Ok(Some(format!(
            "{} tiene worktrees abiertos ({}): ciérralos primero",
            root.display(),
            names.join(", ")
        )));
    }
    Ok(None)
}

/// The lines (`path:line`, at most `max`) of the repository's own tracked text files that mention `needle`
/// (case-insensitive). Submodule contents, binary files and files over 1 MB are skipped.
fn mentions(root: &Path, needle: &str, max: usize) -> Vec<String> {
    let Ok(repo) = git2::Repository::open(root) else {
        return Vec::new();
    };
    let Ok(ix) = repo.index() else {
        return Vec::new();
    };
    let needle = needle.to_lowercase();
    let mut out = Vec::new();
    for e in ix.iter() {
        // 0o160000 is a submodule's own entry: its files are not this repository's
        if e.mode == 0o160_000 {
            continue;
        }
        let Ok(rel) = std::str::from_utf8(&e.path) else {
            continue;
        };
        let file = root.join(rel);
        let Ok(meta) = std::fs::metadata(&file) else {
            continue;
        };
        if !meta.is_file() || meta.len() > 1_000_000 {
            continue;
        }
        let Ok(bytes) = std::fs::read(&file) else {
            continue;
        };
        if bytes.contains(&0) {
            continue;
        }
        for (i, line) in String::from_utf8_lossy(&bytes).lines().enumerate() {
            if line.to_lowercase().contains(&needle) {
                out.push(format!("{rel}:{}", i + 1));
                if out.len() >= max {
                    return out;
                }
            }
        }
    }
    out
}

/// `sounding repo move <org>/<repo> --to <new org>`: the repository changes organization. It is transferred on GitHub,
/// its folder is renamed to `<parent of the org folder>\<new org>\<repo>`, `origin` points at the new address, the
/// index drops the old rows and reads the new root, and the saved sessions in the old folder are pointed at the new
/// one. With `dry_run` it only says what it would do. Everything is checked before GitHub is asked.
///
/// A project with several copies on this machine moves its canonical one; see [`move_repo_from`].
///
/// # Errors
/// The repository is not in the index, it has uncommitted files or a linked worktree, the target folder exists,
/// GitHub refuses or does not answer, or a local step fails; the message says what was already done.
pub fn move_repo(
    idx: &mut Index,
    arg: &str,
    to: &str,
    dry_run: bool,
    gh: &dyn Transfer,
) -> Result<String> {
    move_repo_from(idx, arg, to, None, dry_run, gh)
}

/// Whether `a` and `b` name one folder: the same text the way Windows compares paths, or the same place on disk.
fn same_folder(a: &Path, b: &Path) -> bool {
    folded(&a.to_string_lossy()) == folded(&b.to_string_lossy())
        || matches!(
            (std::fs::canonicalize(a), std::fs::canonicalize(b)),
            (Ok(x), Ok(y)) if x == y
        )
}

/// Which of `copies` (the rows of one project, each with its folder on disk) a move takes, as its position: the one
/// `from` names; else the only one; else the canonical one, by the preference `sounding organize duplicates` uses
/// ([`organize::canonical_of`], asked about these rows only).
///
/// # Errors
/// There is no copy, `from` is not one of them (they are named), or no canonical copy could be chosen.
fn copy_to_move(
    idx: &Index,
    arg: &str,
    copies: &[index::RepositoryRow],
    from: Option<&Path>,
) -> Result<usize> {
    let named = || {
        copies
            .iter()
            .map(|r| r.root.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    };
    if copies.is_empty() {
        bail!("{arg} no está en el índice de esta máquina (sounding scan)");
    }
    if let Some(from) = from {
        return copies
            .iter()
            .position(|r| same_folder(Path::new(&r.root), from))
            .with_context(|| {
                format!(
                    "{} no es una copia de {arg}; sus copias: {}",
                    from.display(),
                    named()
                )
            });
    }
    if copies.len() == 1 {
        return Ok(0);
    }
    let canonical = organize::canonical_of(idx, copies)?;
    canonical
        .and_then(|root| copies.iter().position(|r| r.root == root))
        .with_context(|| {
            format!(
                "no se pudo elegir la copia canónica de {arg}; indica una con --from: {}",
                named()
            )
        })
}

/// One line per copy of the project that is not moved: its folder and the command that points its `origin` at the
/// new owner `to` (its own address retargeted; `fallback`, the moved copy's new address, when it has none to read).
/// Nothing is done to those copies.
fn repoint_lines(others: &[&str], to: &str, fallback: &str) -> String {
    let mut out = String::new();
    for root in others {
        let own = git2::Repository::open(root)
            .ok()
            .and_then(|r| {
                r.find_remote("origin")
                    .ok()
                    .and_then(|o| o.url().map(str::to_owned))
            })
            .and_then(|url| retarget_origin(&url, to));
        let _ = write!(
            out,
            "\n  otra copia, no se mueve ni se toca: `git -C {root} remote set-url origin {}` apunta su origin",
            own.as_deref().unwrap_or(fallback)
        );
    }
    out
}

/// [`move_repo`] for a project that may have several copies on this machine (BUG-145). Without `from`, the canonical
/// copy moves, the one `sounding organize duplicates` names for the project; with it, the copy at that folder, which must be
/// one of the project's. The other copies are neither moved nor changed: the answer, and the dry run, name each with
/// the `git -C <folder> remote set-url origin <new address>` command its `origin` needs.
///
/// # Errors
/// As [`move_repo`]; and `from` is not a copy of the project, refused before GitHub is asked or anything changes.
pub fn move_repo_from(
    idx: &mut Index,
    arg: &str,
    to: &str,
    from: Option<&Path>,
    dry_run: bool,
    gh: &dyn Transfer,
) -> Result<String> {
    let projects = crate::sessions::claude_projects();
    move_repo_in(idx, arg, to, from, dry_run, gh, projects.as_deref())
}

/// [`move_repo_from`] with claude's conversations under `projects` (BUG-147); with `None` they are left alone.
///
/// # Errors
/// As [`move_repo_from`].
fn move_repo_in(
    idx: &mut Index,
    arg: &str,
    to: &str,
    from: Option<&Path>,
    dry_run: bool,
    gh: &dyn Transfer,
    projects: Option<&Path>,
) -> Result<String> {
    let Some((org, repo)) = arg.split_once('/').filter(|(o, r)| {
        !o.is_empty() && !r.is_empty() && !r.contains('/') && !o.contains(':') && !r.contains(':')
    }) else {
        bail!("«{arg}» no es <org>/<repo>");
    };
    if to.is_empty() || to.contains(['/', ':', '\\']) {
        bail!("«{to}» no es una organización");
    }
    if org.eq_ignore_ascii_case(to) {
        bail!("{org}/{repo} ya está en {to}: no hay nada que mover");
    }
    let key = key_of(arg);
    let copies: Vec<index::RepositoryRow> = idx
        .repositories()?
        .into_iter()
        .filter(|r| r.origin_key.as_deref() == Some(key.as_str()) && Path::new(&r.root).exists())
        .collect();
    let moved = copy_to_move(idx, arg, &copies, from)?;
    let Some(old) = copies.get(moved).map(|r| PathBuf::from(&r.root)) else {
        bail!("{arg} no está en el índice de esta máquina (sounding scan)");
    };
    let others: Vec<&str> = copies
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != moved)
        .map(|(_, r)| r.root.as_str())
        .collect();
    let (Some(org_dir), Some(base)) = (old.parent(), old.parent().and_then(Path::parent)) else {
        bail!("{} no está en <carpeta>\\<org>\\<repo>", old.display());
    };
    let layout_ok = org_dir
        .file_name()
        .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(org))
        && old
            .file_name()
            .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(repo));
    if !layout_ok {
        bail!(
            "{} no está en <carpeta>\\{org}\\{repo}: ponlo en su lugar antes de moverlo",
            old.display()
        );
    }
    let new = base.join(to).join(repo);
    if new.exists() {
        bail!("{} ya existe: no se mueve encima", new.display());
    }
    if let Some(why) = blocked(&old)? {
        bail!("{why}");
    }
    let origin = {
        let git_repo = git2::Repository::open(&old)?;
        git_repo
            .find_remote("origin")
            .ok()
            .and_then(|r| r.url().map(str::to_owned))
            .context("el repositorio no tiene origin")?
    };
    let new_origin = retarget_origin(&origin, to)
        .with_context(|| format!("origin «{origin}» no es una dirección de github.com"))?;
    let old_s = old.to_string_lossy().into_owned();
    let nested: Vec<(i64, String)> = idx
        .repositories()?
        .into_iter()
        .filter(|r| is_under(&r.root, &old_s))
        .map(|r| (r.id, r.root))
        .collect();
    let sessions = crate::sessions::repoint(idx, &old, &new, false)?;
    let other_copies = repoint_lines(&others, to, &new_origin);

    if dry_run {
        let conversations = match projects {
            Some(p) => crate::sessions::move_conversations(idx, p, &old, &new, false)?.lines,
            None => String::new(),
        };
        return Ok(format!(
            "con --dry-run no se cambia nada. Se haría:\n  GitHub: transferir {arg} a {to}\n  carpeta: {} -> {}\n  origin: {origin} -> {new_origin}\n  índice: se olvidan {} filas bajo la carpeta vieja y se lee la nueva\n  sesiones guardadas que apuntarían a la nueva carpeta: {sessions}{conversations}{other_copies}",
            old.display(),
            new.display(),
            nested.len()
        ));
    }

    gh.transfer(org, repo, to)?;
    gh.wait_ready(to, repo).with_context(|| {
        format!("se pidió la transferencia de {arg} a {to}, pero la carpeta local no se tocó")
    })?;
    std::fs::create_dir_all(base.join(to)).with_context(|| {
        format!(
            "creando {} (la transferencia ya se hizo)",
            base.join(to).display()
        )
    })?;
    std::fs::rename(&old, &new).with_context(|| {
        format!(
            "moviendo {} a {} (la transferencia ya se hizo)",
            old.display(),
            new.display()
        )
    })?;
    // The folder moved: from here no step aborts the rest. Each failure is a line with the command that repairs it.
    let mut failed: Vec<String> = Vec::new();
    // before the sessions are repointed: their old folders say which conversations go too
    let mut conversations = String::new();
    if let Some(p) = projects {
        match crate::sessions::move_conversations(idx, p, &old, &new, true) {
            Ok(done) => {
                conversations = done.lines;
                failed.extend(done.failed);
            }
            Err(e) => failed.push(format!(
                "conversaciones de claude: {e:#}; no se movieron: renombra su carpeta en ~/.claude/projects"
            )),
        }
    }
    let repointed = crate::sessions::repoint(idx, &old, &new, true).unwrap_or_else(|e| {
        failed.push(format!(
            "sesiones guardadas: {e:#}; se repara con `sounding sessions remove <nombre>` y `sounding sessions add <nombre> {}`",
            new.display()
        ));
        0
    });
    if let Err(e) =
        git2::Repository::open(&new).and_then(|r| r.remote_set_url("origin", &new_origin))
    {
        failed.push(format!(
            "origin: {e}; se repara con `git -C {} remote set-url origin {new_origin}`",
            new.display()
        ));
    }
    let mut seen = ScanOutcome::default();
    let mut re_read = 0usize;
    for (id, root) in &nested {
        if let Err(e) = idx.remove_repository(*id) {
            failed.push(format!(
                "índice: no se olvidó {root}: {e}; se repara con `sounding scan {}`",
                new.display()
            ));
        }
    }
    for (_, root) in &nested {
        let suffix = root.get(old_s.len()..).unwrap_or("");
        let target = PathBuf::from(format!("{}{suffix}", new.display()));
        if target.join(".git").exists() {
            match store_read(
                idx,
                &target,
                &read_repo(&target, git::ScanLimits::default()),
                &mut seen,
            ) {
                Ok(()) => re_read += 1,
                Err(e) => failed.push(format!(
                    "índice: no se leyó {}: {e:#}; se repara con `sounding scan {}`",
                    target.display(),
                    target.display()
                )),
            }
        }
    }
    let left = mentions(&new, arg, 20);
    let mut s = format!(
        "{arg} movido a {to}/{repo}\n  carpeta: {}\n  origin: {new_origin}\n  índice: {} filas viejas olvidadas, {re_read} leídas de nuevo ({} indexadas)\n  sesiones guardadas apuntadas a la nueva carpeta: {repointed}",
        new.display(),
        nested.len(),
        seen.indexed
    );
    s.push_str(&conversations);
    if re_read < nested.len() {
        let _ = write!(
            s,
            "\n  {} repositorios anidados no se leyeron de nuevo: `sounding scan {}` los trae",
            nested.len() - re_read,
            new.display()
        );
    }
    if left.is_empty() {
        s.push_str("\n  ningún archivo propio menciona la dirección vieja");
    } else {
        let _ = write!(
            s,
            "\n  menciones de {arg} que quedan (máx. 20):\n    {}",
            left.join("\n    ")
        );
    }
    s.push_str(&other_copies);
    if !failed.is_empty() {
        let _ = write!(s, "\n  pasos que fallaron:\n    {}", failed.join("\n    "));
    }
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use git2::{Repository, Signature};

    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("sounding-repocmd-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create folder");
        dir
    }

    /// A repository with one commit and `origin`, indexed.
    fn indexed(idx: &mut Index, root: &Path, origin: &str) {
        std::fs::create_dir_all(root).expect("mkdir");
        let repo = Repository::init(root).expect("init");
        std::fs::write(root.join("a.txt"), "a\n").expect("write");
        let mut ix = repo.index().expect("index");
        ix.add_path(Path::new("a.txt")).expect("add");
        ix.write().expect("write index");
        let tree = repo
            .find_tree(ix.write_tree().expect("tree"))
            .expect("tree");
        let sig = Signature::now("t", "t@t").expect("sig");
        repo.commit(Some("HEAD"), &sig, &sig, "a", &tree, &[])
            .expect("commit");
        repo.remote("origin", origin).expect("origin");
        let snap = git::snapshot(root, git::ScanLimits::default()).expect("snapshot");
        idx.save_snapshot(&snap).expect("save");
    }

    #[test]
    fn a_fork_whose_upstream_cannot_be_fetched_is_kept_cloned_with_a_warning() {
        // BUG-170: atlassian/xalan-j, kibana and cdnjs were cloned, the upstream fetch failed, and the clone was
        // neither indexed nor counted as cloned
        let base = scratch("upstream-fails");
        let source = base.join("source");
        let mut idx = Index::open_in_memory().expect("index");
        indexed(&mut idx, &source, "https://github.com/acme/source.git");
        let plan = github::repo::ClonePlan {
            clone_url: source.to_string_lossy().into_owned(),
            directory: "fork".into(),
            upstream: Some(github::repo::RemoteAction::Add {
                name: "upstream".into(),
                url: base.join("missing.git").to_string_lossy().into_owned(),
            }),
            default_branch: None,
        };
        let target = base.join("fork");
        let warning = clone_plan(&plan, &target).expect("the clone stays");
        assert!(target.join(".git").exists());
        assert!(warning.is_some_and(|w| w.contains("upstream")));
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn a_repository_the_index_holds_is_not_cloned_again_and_where_it_is_is_said() {
        let base = scratch("held");
        let dest = base.join("repos");
        let mut idx = Index::open_in_memory().expect("index");
        indexed(
            &mut idx,
            &dest.join("acme").join("tool"),
            "https://github.com/Acme/Tool.git",
        );
        let said = clone(&mut idx, "Acme/Tool", &dest).expect("answer");
        assert!(said.contains("no se clona otra copia"), "{said}");
        assert!(
            !said.contains("sounding organize move"),
            "a copy under the destination needs no move: {said}"
        );

        // a copy in a leftover folder under the destination is not in its place (BUG-21)
        indexed(
            &mut idx,
            &dest.join("_origen").join("B").join("old"),
            "https://github.com/Acme/Old.git",
        );
        let said = clone(&mut idx, "Acme/Old", &dest).expect("answer");
        assert!(
            said.contains("sounding organize move"),
            "a copy in an old folder is brought, not taken as in place: {said}"
        );

        let elsewhere = base.join("other");
        let said = clone(&mut idx, "acme/tool", &elsewhere).expect("answer");
        assert!(
            said.contains("sounding organize move"),
            "a copy outside the destination is brought, not cloned: {said}"
        );
        assert!(!elsewhere.exists(), "nothing is made under the destination");
    }

    #[test]
    fn the_destination_is_the_flag_else_the_setting_else_refused() {
        let idx = Index::open_in_memory().expect("index");
        assert!(destination(&idx, None).is_err());
        idx.set_setting(index::SETTING_DESTINATION, r"D:\somewhere")
            .expect("set");
        assert_eq!(
            destination(&idx, None).expect("setting"),
            PathBuf::from(r"D:\somewhere")
        );
        assert_eq!(
            destination(&idx, Some(PathBuf::from(r"E:\x"))).expect("flag"),
            PathBuf::from(r"E:\x")
        );
    }

    struct Fake {
        calls: std::cell::Cell<u32>,
        refuse: bool,
    }

    impl Fake {
        fn new(refuse: bool) -> Self {
            Self {
                calls: std::cell::Cell::new(0),
                refuse,
            }
        }
    }

    impl Transfer for Fake {
        fn transfer(&self, _: &str, _: &str, _: &str) -> Result<()> {
            self.calls.set(self.calls.get() + 1);
            if self.refuse {
                bail!("GitHub dijo que no");
            }
            Ok(())
        }
        fn wait_ready(&self, _: &str, _: &str) -> Result<()> {
            Ok(())
        }
    }

    fn origin_of(root: &Path) -> String {
        Repository::open(root)
            .expect("open")
            .find_remote("origin")
            .expect("origin")
            .url()
            .expect("url")
            .to_owned()
    }

    fn roots(idx: &Index) -> Vec<String> {
        idx.repositories()
            .expect("rows")
            .into_iter()
            .map(|r| r.root)
            .collect()
    }

    #[test]
    fn the_origin_keeps_its_form_and_changes_its_owner() {
        assert_eq!(
            retarget_origin("https://github.com/Acme/Tool.git", "beta").as_deref(),
            Some("https://github.com/beta/Tool.git")
        );
        assert_eq!(
            retarget_origin("git@github.com:Acme/Tool.git", "beta").as_deref(),
            Some("git@github.com:beta/Tool.git")
        );
        assert_eq!(
            retarget_origin("ssh://git@github.com/Acme/Tool", "beta").as_deref(),
            Some("ssh://git@github.com/beta/Tool")
        );
        assert_eq!(retarget_origin("https://example.com/a/b", "x"), None);
    }

    #[test]
    fn a_move_changes_the_folder_origin_index_and_sessions() {
        let base = scratch("move");
        let old = base.join("acme").join("tool");
        let mut idx = Index::open_in_memory().expect("index");
        indexed(&mut idx, &old, "https://github.com/acme/tool.git");
        // a tracked file that mentions the old address, committed so the tree is clean
        std::fs::write(old.join("a.txt"), "see acme/tool\n").expect("write");
        {
            let repo = Repository::open(&old).expect("open");
            let mut ix = repo.index().expect("ix");
            ix.add_path(Path::new("a.txt")).expect("add");
            ix.write().expect("write");
            let tree = repo
                .find_tree(ix.write_tree().expect("tree"))
                .expect("tree");
            let parent = repo.head().expect("head").peel_to_commit().expect("c");
            let sig = Signature::now("t", "t@t").expect("sig");
            repo.commit(Some("HEAD"), &sig, &sig, "b", &tree, &[&parent])
                .expect("commit");
        }
        crate::sessions::run(
            &idx,
            crate::sessions::Action::Add {
                name: "tool".into(),
                dir: old.clone(),
                harness: "claude".into(),
                args: vec![],
            },
        )
        .expect("add session");

        let fake = Fake::new(false);
        let said = move_repo(&mut idx, "acme/tool", "beta", false, &fake).expect("moved");
        let new = base.join("beta").join("tool");
        assert_eq!(fake.calls.get(), 1);
        assert!(new.join("a.txt").exists() && !old.exists(), "{said}");
        assert_eq!(origin_of(&new), "https://github.com/beta/tool.git");
        let held = roots(&idx);
        assert_eq!(held.len(), 1, "{held:?}");
        assert!(folded(&held[0]).ends_with("beta\\tool"), "{held:?}");
        let listed =
            crate::sessions::run(&idx, crate::sessions::Action::List { json: true }).expect("list");
        assert!(listed.contains("beta"), "{listed}");
        assert!(!listed.contains("acme"), "{listed}");
        assert!(said.contains("a.txt:1"), "the old address mention: {said}");
    }

    #[test]
    fn uncommitted_files_refuse_the_move_and_nothing_changes() {
        let base = scratch("dirty");
        let old = base.join("acme").join("tool");
        let mut idx = Index::open_in_memory().expect("index");
        indexed(&mut idx, &old, "https://github.com/acme/tool.git");
        std::fs::write(old.join("loose.txt"), "x").expect("write");
        let fake = Fake::new(false);
        let err = move_repo(&mut idx, "acme/tool", "beta", false, &fake).expect_err("refused");
        assert!(format!("{err}").contains("sin confirmar"), "{err}");
        assert_eq!(fake.calls.get(), 0);
        assert!(old.exists() && !base.join("beta").exists());
        assert_eq!(origin_of(&old), "https://github.com/acme/tool.git");
    }

    #[test]
    fn an_existing_target_folder_refuses_the_move() {
        let base = scratch("taken");
        let old = base.join("acme").join("tool");
        let mut idx = Index::open_in_memory().expect("index");
        indexed(&mut idx, &old, "https://github.com/acme/tool.git");
        std::fs::create_dir_all(base.join("beta").join("tool")).expect("mkdir");
        let fake = Fake::new(false);
        let err = move_repo(&mut idx, "acme/tool", "beta", false, &fake).expect_err("refused");
        assert!(format!("{err}").contains("ya existe"), "{err}");
        assert_eq!(fake.calls.get(), 0);
        assert!(old.exists());
    }

    #[test]
    fn a_dry_run_changes_nothing_and_asks_nothing_of_github() {
        let base = scratch("dry");
        let old = base.join("acme").join("tool");
        let mut idx = Index::open_in_memory().expect("index");
        indexed(&mut idx, &old, "https://github.com/acme/tool.git");
        let fake = Fake::new(false);
        let said = move_repo(&mut idx, "acme/tool", "beta", true, &fake).expect("dry");
        assert!(said.contains("dry-run"), "{said}");
        assert_eq!(fake.calls.get(), 0);
        assert!(old.exists() && !base.join("beta").exists());
        assert_eq!(origin_of(&old), "https://github.com/acme/tool.git");
        assert_eq!(roots(&idx).len(), 1);
    }

    #[test]
    fn a_transfer_github_refuses_leaves_everything_as_it_was() {
        let base = scratch("refused");
        let old = base.join("acme").join("tool");
        let mut idx = Index::open_in_memory().expect("index");
        indexed(&mut idx, &old, "https://github.com/acme/tool.git");
        let fake = Fake::new(true);
        let err = move_repo(&mut idx, "acme/tool", "beta", false, &fake).expect_err("refused");
        assert!(format!("{err}").contains("dijo que no"), "{err}");
        assert_eq!(fake.calls.get(), 1);
        assert!(old.exists() && !base.join("beta").exists());
        assert_eq!(origin_of(&old), "https://github.com/acme/tool.git");
        let held = roots(&idx);
        assert_eq!(held.len(), 1);
        assert!(folded(&held[0]).ends_with("acme\\tool"), "{held:?}");
    }

    /// A fake whose transfer succeeds and whose wait fails.
    struct NeverReady;

    impl Transfer for NeverReady {
        fn transfer(&self, _: &str, _: &str, _: &str) -> Result<()> {
            Ok(())
        }
        fn wait_ready(&self, _: &str, _: &str) -> Result<()> {
            bail!("no respondió")
        }
    }

    fn session_dirs(idx: &Index) -> std::collections::BTreeMap<String, String> {
        let text =
            crate::sessions::run(idx, crate::sessions::Action::List { json: true }).expect("list");
        let rows: Vec<serde_json::Value> = serde_json::from_str(&text).expect("json");
        rows.iter()
            .filter(|r| r["saved"] == true)
            .map(|r| {
                (
                    r["name"].as_str().expect("name").to_owned(),
                    r["dir"].as_str().expect("dir").to_owned(),
                )
            })
            .collect()
    }

    fn add_session(idx: &Index, name: &str, dir: &Path) {
        std::fs::create_dir_all(dir).expect("mkdir");
        crate::sessions::run(
            idx,
            crate::sessions::Action::Add {
                name: name.into(),
                dir: dir.to_path_buf(),
                harness: "claude".into(),
                args: vec![],
            },
        )
        .expect("add session");
    }

    #[test]
    fn sessions_in_a_subfolder_follow_and_a_sibling_with_a_longer_name_does_not() {
        let base = scratch("subsess");
        let old = base.join("acme").join("tool");
        let mut idx = Index::open_in_memory().expect("index");
        indexed(&mut idx, &old, "https://github.com/acme/tool.git");
        add_session(&idx, "sub", &old.join("docs"));
        add_session(&idx, "sibling", &base.join("acme").join("tool-extra"));
        move_repo(&mut idx, "acme/tool", "beta", false, &Fake::new(false)).expect("moved");
        let dirs = session_dirs(&idx);
        assert!(
            folded(&dirs["sub"]).ends_with(r"beta\tool\docs"),
            "{dirs:?}"
        );
        assert!(
            folded(&dirs["sibling"]).ends_with(r"acme\tool-extra"),
            "{dirs:?}"
        );
    }

    #[test]
    fn a_move_and_its_dry_run_say_and_take_the_conversations() {
        let base = scratch("conversations");
        let old = base.join("acme").join("tool");
        let new = base.join("beta").join("tool");
        let projects = base.join("projects");
        let mut idx = Index::open_in_memory().expect("index");
        indexed(&mut idx, &old, "https://github.com/acme/tool.git");
        add_session(&idx, "sub", &old.join("docs"));
        let folder = |dir: &Path| crate::sessions::conversation_folder(&projects, dir);
        for dir in [old.clone(), old.join("docs")] {
            std::fs::create_dir_all(folder(&dir)).expect("mkdir");
            let line = serde_json::json!({ "cwd": dir.display().to_string() });
            std::fs::write(folder(&dir).join("c.jsonl"), line.to_string()).expect("write");
        }
        let fake = Fake::new(false);
        let mut go = |dry| {
            move_repo_in(
                &mut idx,
                "acme/tool",
                "beta",
                None,
                dry,
                &fake,
                Some(&projects),
            )
            .expect("move")
        };

        let said = go(true);
        assert!(said.contains("irían con la carpeta"), "{said}");
        assert!(folder(&old).join("c.jsonl").exists(), "{said}");

        let said = go(false);
        assert!(said.contains("fueron con la carpeta"), "{said}");
        for dir in [new.clone(), new.join("docs")] {
            assert!(folder(&dir).join("c.jsonl").exists(), "{said}");
        }
        assert!(!folder(&old).exists(), "{said}");
    }

    #[test]
    fn a_wait_that_fails_after_the_transfer_leaves_everything_as_it_was() {
        let base = scratch("noready");
        let old = base.join("acme").join("tool");
        let mut idx = Index::open_in_memory().expect("index");
        indexed(&mut idx, &old, "https://github.com/acme/tool.git");
        add_session(&idx, "one", &old);
        let err =
            move_repo(&mut idx, "acme/tool", "beta", false, &NeverReady).expect_err("timeout");
        assert!(
            format!("{err:#}").contains("la carpeta local no se tocó"),
            "{err:#}"
        );
        assert!(old.exists() && !base.join("beta").exists());
        assert_eq!(origin_of(&old), "https://github.com/acme/tool.git");
        assert!(folded(&roots(&idx)[0]).ends_with(r"acme\tool"));
        assert!(folded(&session_dirs(&idx)["one"]).ends_with(r"acme\tool"));
    }

    #[test]
    fn a_nested_repository_is_indexed_under_the_new_root() {
        let base = scratch("nested");
        let old = base.join("acme").join("tool");
        let mut idx = Index::open_in_memory().expect("index");
        indexed(&mut idx, &old, "https://github.com/acme/tool.git");
        std::fs::write(old.join(".git").join("info").join("exclude"), "sub\n").expect("exclude");
        indexed(
            &mut idx,
            &old.join("sub"),
            "https://github.com/acme/sub.git",
        );
        assert_eq!(roots(&idx).len(), 2);
        move_repo(&mut idx, "acme/tool", "beta", false, &Fake::new(false)).expect("moved");
        let held: Vec<String> = roots(&idx).iter().map(|r| folded(r)).collect();
        assert_eq!(held.len(), 2, "{held:?}");
        assert!(held.iter().all(|r| r.contains(r"beta\tool")), "{held:?}");
        assert!(
            held.iter().any(|r| r.ends_with(r"beta\tool\sub")),
            "{held:?}"
        );
    }

    #[test]
    fn only_small_text_files_are_searched_for_the_old_address() {
        let base = scratch("mentions");
        let root = base.join("acme").join("tool");
        let mut idx = Index::open_in_memory().expect("index");
        indexed(&mut idx, &root, "https://github.com/acme/tool.git");
        let big = format!("acme/tool\n{}", "x".repeat(1_100_000));
        std::fs::write(root.join("big.txt"), big).expect("big");
        std::fs::write(root.join("bin.dat"), b"acme/tool\0\x01").expect("bin");
        std::fs::write(root.join("small.txt"), "x\nsee ACME/Tool here\n").expect("small");
        {
            let repo = Repository::open(&root).expect("open");
            let mut ix = repo.index().expect("ix");
            for f in ["big.txt", "bin.dat", "small.txt"] {
                ix.add_path(Path::new(f)).expect("add");
            }
            ix.write().expect("write");
        }
        assert_eq!(mentions(&root, "acme/tool", 20), ["small.txt:2"]);
    }

    const TOOL: &str = "https://github.com/acme/tool.git";

    /// Two copies of `acme/tool`, indexed: `repos\acme\tool`, the canonical one because `repos` is the folder of the
    /// repositories in use, and `old\acme\tool`.
    fn two_copies(idx: &mut Index, base: &Path) -> (PathBuf, PathBuf) {
        let canon = base.join("repos").join("acme").join("tool");
        let other = base.join("old").join("acme").join("tool");
        indexed(idx, &canon, TOOL);
        indexed(idx, &other, TOOL);
        idx.set_setting(
            index::SETTING_WORKSPACE,
            &base.join("repos").to_string_lossy(),
        )
        .expect("workspace");
        (canon, other)
    }

    /// Whether `said` has a line with the command that points the `origin` of the copy ending in `tail` at `beta`.
    fn names_the_repoint(said: &str, tail: &str) -> bool {
        said.lines().any(|l| {
            l.contains("git -C ")
                && folded(l).contains(&folded(tail))
                && l.contains("remote set-url origin https://github.com/beta/tool.git")
        })
    }

    #[test]
    fn of_two_copies_the_canonical_one_moves_and_the_other_is_named_with_its_command() {
        // BUG-145: «error: dyammarcano/rpm está más de una vez: …» named no way on
        let base = scratch("two-copies");
        let mut idx = Index::open_in_memory().expect("index");
        let (canon, other) = two_copies(&mut idx, &base);
        let fake = Fake::new(false);
        let said =
            move_repo(&mut idx, "acme/tool", "beta", false, &fake).expect("the canonical moves");
        let new = base.join("repos").join("beta").join("tool");
        assert_eq!(fake.calls.get(), 1);
        assert!(new.join("a.txt").exists() && !canon.exists(), "{said}");
        assert_eq!(origin_of(&new), "https://github.com/beta/tool.git");
        // the other copy is neither moved nor changed: its command is printed
        assert!(
            other.join("a.txt").exists() && !base.join("old").join("beta").exists(),
            "{said}"
        );
        assert_eq!(origin_of(&other), TOOL);
        assert!(names_the_repoint(&said, r"old\acme\tool"), "{said}");
        let held: Vec<String> = roots(&idx).iter().map(|r| folded(r)).collect();
        assert_eq!(held.len(), 2, "{held:?}");
        assert!(
            held.iter().any(|r| r.ends_with(r"repos\beta\tool"))
                && held.iter().any(|r| r.ends_with(r"old\acme\tool")),
            "{held:?}"
        );
    }

    #[test]
    fn from_names_another_copy_of_the_project_and_that_one_moves() {
        let base = scratch("from-copy");
        let mut idx = Index::open_in_memory().expect("index");
        let (canon, other) = two_copies(&mut idx, &base);
        let fake = Fake::new(false);
        let said = move_repo_from(&mut idx, "acme/tool", "beta", Some(&other), false, &fake)
            .expect("the named copy moves");
        let new = base.join("old").join("beta").join("tool");
        assert_eq!(fake.calls.get(), 1);
        assert!(new.join("a.txt").exists() && !other.exists(), "{said}");
        assert_eq!(origin_of(&new), "https://github.com/beta/tool.git");
        assert!(
            canon.join("a.txt").exists() && !base.join("repos").join("beta").exists(),
            "{said}"
        );
        assert_eq!(origin_of(&canon), TOOL);
        assert!(names_the_repoint(&said, r"repos\acme\tool"), "{said}");
    }

    #[test]
    fn a_from_that_is_not_a_copy_of_the_project_is_refused_before_anything() {
        let base = scratch("from-stranger");
        let mut idx = Index::open_in_memory().expect("index");
        let (canon, other) = two_copies(&mut idx, &base);
        // indexed, in the right folder shape, but a copy of another project
        let stranger = base.join("x").join("acme").join("tool");
        indexed(&mut idx, &stranger, "https://github.com/acme/other.git");
        let fake = Fake::new(false);
        move_repo_from(&mut idx, "acme/tool", "beta", Some(&stranger), false, &fake)
            .expect_err("refused");
        assert_eq!(fake.calls.get(), 0);
        for kept in [&canon, &other, &stranger] {
            assert!(kept.join("a.txt").exists(), "{} stays", kept.display());
        }
        for parent in ["repos", "old", "x"] {
            assert!(!base.join(parent).join("beta").exists(), "{parent}");
        }
        assert_eq!(origin_of(&canon), TOOL);
        assert_eq!(origin_of(&other), TOOL);
        assert_eq!(origin_of(&stranger), "https://github.com/acme/other.git");
        assert_eq!(roots(&idx).len(), 3);
    }
}
