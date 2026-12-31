//! `sounding feature`, `sounding worktrees` and `sounding janitor`: a feature's branch and folder made and ended for
//! the person, and the branches and worktrees each repository has piled up.

use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail};
use project::janitor::{self, Janitor};
use project::worktree;

/// The repository `given` names: a path, `<org>/<repo>` under the home, or a repository name found once under the
/// home; without one, the repository the current folder is in.
///
/// # Errors
/// Fails when the name matches no repository, or more than one.
pub fn resolve_repo(home: Option<&Path>, given: Option<&str>) -> Result<PathBuf> {
    let Some(g) = given.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(std::env::current_dir()?);
    };
    let as_path = PathBuf::from(g);
    if as_path.is_dir() {
        return Ok(as_path);
    }
    let home = home.context(
        "indica una carpeta, o fija tu carpeta de proyectos (sounding projects --set-home)",
    )?;
    if let Some((org, repo)) = g.split_once(['/', '\\']) {
        let p = home.join(org).join(repo);
        if p.is_dir() {
            return Ok(p);
        }
        bail!("no existe {}", p.display());
    }
    let found: Vec<PathBuf> = project::orgs(home)
        .into_iter()
        .flat_map(|o| o.repos)
        .filter(|r| r.name.eq_ignore_ascii_case(g))
        .map(|r| r.path)
        .collect();
    match found.len() {
        0 => bail!("no hay ningún repositorio «{g}» bajo {}", home.display()),
        1 => Ok(found.into_iter().next().unwrap_or_default()),
        _ => bail!(
            "hay varios «{g}»: {}; usa <org>/{g}",
            found
                .iter()
                .map(|p| p.display().to_string())
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

/// The value of `--repo` made into one the rest of Sounding reads (wave 2 item 2.1, BUG-135, BUG-90, BUG-162): what
/// [`resolve_repo`] already finds is returned as given; an `<org>/<repo>` that is not under the home is looked for
/// under the destination (`sounding setting destination`), then in the index by its github.com `origin`, and its
/// folder is returned. Several copies by origin are listed and none is chosen.
///
/// # Errors
/// As [`resolve_repo`]; also when several copies match, or the index cannot be read.
pub fn locate(idx: &index::Index, home: Option<&Path>, given: &str) -> Result<String> {
    let err = match resolve_repo(home, Some(given)) {
        Ok(_) => return Ok(given.to_owned()),
        Err(e) => e,
    };
    let Some((org, repo)) = given.trim().split_once(['/', '\\']) else {
        return Err(err);
    };
    if repo.contains(['/', '\\']) {
        return Err(err);
    }
    if let Ok(Some(dest)) = idx.setting(index::SETTING_DESTINATION)
        && !dest.trim().is_empty()
    {
        let p = Path::new(dest.trim()).join(org).join(repo);
        if p.is_dir() {
            return Ok(p.display().to_string());
        }
    }
    // Codex review of #132: an index that cannot be read is said, not taken as «not there»
    let rows = match idx.repositories() {
        Ok(rows) => rows,
        Err(e) => bail!("{err:#}; el índice no se pudo leer para buscarlo: {e}"),
    };
    let found: Vec<String> = rows
        .into_iter()
        .filter(|r| r.linked_worktree != Some(true))
        .filter(|r| {
            r.origin
                .as_deref()
                .and_then(domain::origin::normalize_origin)
                .is_some_and(|k| {
                    k.host == "github.com"
                        && k.org.eq_ignore_ascii_case(org)
                        && k.repo.eq_ignore_ascii_case(repo)
                })
        })
        // the disk last: asked about every row of the index, a slow disk holds the command for minutes (BUG-201)
        .filter(|r| Path::new(&r.root).is_dir())
        .map(|r| r.root)
        .collect();
    match found.len() {
        0 => Err(err),
        1 => Ok(found.into_iter().next().unwrap_or_default()),
        _ => bail!(
            "{err:#}; el índice tiene varias copias de {given}: {}; indica la carpeta con --repo",
            found.join(", ")
        ),
    }
}

/// [`locate`] for each of `repos`; one it cannot locate stays as given, so the command names it as before.
#[must_use]
pub fn locate_all(idx: &index::Index, home: Option<&Path>, repos: Vec<String>) -> Vec<String> {
    repos
        .into_iter()
        .map(|r| locate(idx, home, &r).unwrap_or(r))
        .collect()
}

/// [`resolve_repo`] over the value [`locate`] makes of `given`.
///
/// # Errors
/// As [`locate`] and [`resolve_repo`].
pub fn resolve_repo_known(
    idx: &index::Index,
    home: Option<&Path>,
    given: Option<&str>,
) -> Result<PathBuf> {
    match given.map(str::trim).filter(|s| !s.is_empty()) {
        Some(g) => resolve_repo(home, Some(&locate(idx, home, g)?)),
        None => resolve_repo(home, None),
    }
}

/// Whether `a` and `b` name the same folder: compared without case, separator or trailing separator.
pub(crate) fn same_folder(a: &Path, b: &Path) -> bool {
    norm(a) == norm(b)
}

fn norm(p: &Path) -> String {
    p.to_string_lossy()
        .replace('\\', "/")
        .trim_end_matches('/')
        .to_lowercase()
}

/// Whether `p` is `root` or inside it.
pub(crate) fn is_under(p: &Path, root: &Path) -> bool {
    let (p, r) = (norm(p), norm(root));
    p == r || p.starts_with(&format!("{r}/"))
}

/// Where the worktrees of the repository at `workdir` go (wave 2 item 2.2, BUG-134).
/// `<home>\worktrees` for a repository under the home; `<work area of the destination>\worktrees` for one under the
/// destination (`D:\repos` → `D:\sounding\repos\worktrees`); `worktrees` beside the repository's folder for any other
/// (decision 2 of the waves file).
fn worktrees_root_for(home: Option<&Path>, dest: Option<&Path>, workdir: &Path) -> PathBuf {
    if let Some(h) = home
        && is_under(workdir, h)
    {
        return worktree::worktrees_root(h);
    }
    if let Some(d) = dest
        && is_under(workdir, d)
        && let Some(area) = organize::work_area(d)
    {
        return area.join("worktrees");
    }
    workdir
        .parent()
        .map_or_else(|| PathBuf::from("worktrees"), |p| p.join("worktrees"))
}

/// Every folder a worktree made by Sounding can be in, for the command that has just removed one (BUG-175):
/// `<home>\worktrees`, `<work area of the destination>\worktrees`, and the folder [`worktrees_root_for`] gives the
/// repository `repo` names. A repository that cannot be found adds nothing: the command may have just removed the
/// folder it was run from.
pub(crate) fn worktree_folders(
    idx: &index::Index,
    home: Option<&Path>,
    repo: Option<&str>,
) -> Vec<PathBuf> {
    let dest = idx
        .setting(index::SETTING_DESTINATION)
        .ok()
        .flatten()
        .filter(|d| !d.trim().is_empty())
        .map(|d| PathBuf::from(d.trim()));
    let mut out: Vec<PathBuf> = Vec::new();
    let mut add = |folder: PathBuf| {
        if !out.iter().any(|known| same_folder(known, &folder)) {
            out.push(folder);
        }
    };
    if let Some(h) = home {
        add(worktree::worktrees_root(h));
    }
    if let Some(area) = dest.as_deref().and_then(organize::work_area) {
        add(area.join("worktrees"));
    }
    if let Ok(path) = resolve_repo_known(idx, home, repo)
        && let Ok(main) = worktree::main_repository(&path)
        && let Some(workdir) = main.workdir()
    {
        add(worktrees_root_for(home, dest.as_deref(), workdir));
    }
    out
}

/// The `--repo` value a printed command gives for the repository at `path` (wave 2 item 2.3, BUG-128, BUG-136 b):
/// `<org>/<repo>` when that form finds this same folder, else the path with forward slashes inside double quotes, a
/// form no shell eats a backslash of.
fn repo_arg(idx: &index::Index, home: Option<&Path>, path: &Path) -> String {
    let p: PathBuf = path.components().collect();
    if let (Some(repo), Some(org)) = (
        p.file_name().and_then(|n| n.to_str()),
        p.parent()
            .and_then(Path::file_name)
            .and_then(|n| n.to_str()),
    ) {
        let short = format!("{org}/{repo}");
        if resolve_repo_known(idx, home, Some(&short)).is_ok_and(|back| same_folder(&back, &p)) {
            return short;
        }
    }
    format!("\"{}\"", norm_case_kept(&p))
}

/// `p` with forward slashes, its case kept.
fn norm_case_kept(p: &Path) -> String {
    p.to_string_lossy()
        .replace('\\', "/")
        .trim_end_matches('/')
        .to_owned()
}

/// What `sounding feature` was asked besides the repository and the name.
#[derive(Clone, Copy)]
pub struct FeatureAsk<'a> {
    pub from: Option<&'a str>,
    pub done: bool,
    pub harness: Option<&'a str>,
    /// The branch's kind, its prefix; `None` when `--kind` was not given (the kind is then chosen from the branches
    /// of that name, see [`resolve_kind`]).
    pub kind: Option<&'a str>,
    /// Only answer whether the branch may be made.
    pub check: bool,
    /// How long its creator estimates the workstream will take (`90m`, `2h`, `1d`); asked when absent and
    /// nothing was passed to `--done`, `--check`.
    pub estimate: Option<&'a str>,
    /// The workstream's owner; else `SOUNDING_OWNER`, else `USERNAME`.
    pub owner: Option<&'a str>,
    /// Whether the estimate can be asked on the terminal.
    pub interactive: bool,
}

/// `sounding feature <name>`: the branch `<kind>/<name>` and its folder; with `check`, only whether it may be made;
/// with `done`, the end of it.
///
/// # Errors
/// Fails when the repository cannot be found, the branch is refused, or git fails.
pub fn feature(
    home: Option<&Path>,
    repo: Option<&str>,
    name: &str,
    ask: &FeatureAsk<'_>,
    idx: &mut index::Index,
) -> Result<()> {
    let FeatureAsk {
        from,
        done,
        harness,
        kind,
        check,
        estimate,
        owner,
        interactive,
    } = *ask;
    let path = resolve_repo_known(idx, home, repo)?;
    let repo = worktree::main_repository(&path)?;
    let label = workstream_repo(home, &repo)?;
    print_claims(idx, &label);
    if done {
        // `--done` chooses no kind: it ends the worktree that answers to the name, whatever other kinds of that
        // name origin holds (BUG-152)
        println!("{}", done_said(home, idx, &repo, &label, &path, name)?);
        return Ok(());
    }
    // a repository under the destination gets its worktrees in the work area (wave 2 item 2.2, BUG-134)
    let dest = idx
        .setting(index::SETTING_DESTINATION)
        .ok()
        .flatten()
        .filter(|d| !d.trim().is_empty())
        .map(|d| PathBuf::from(d.trim()));
    let root = worktrees_root_for(
        home,
        dest.as_deref(),
        repo.workdir().unwrap_or_else(|| Path::new(".")),
    );
    let name = project::slug(name);
    if check {
        // the consultation: what would be made and whether it may be, nothing changed
        let (said, refused) = check_said(
            idx,
            home,
            &repo,
            &path,
            &CheckAsk {
                name: &name,
                kind,
                from,
                estimate,
            },
            &root,
        )?;
        print!("{said}");
        if let Some(branch) = refused {
            bail!("Sounding no deja crear {branch} ahora");
        }
        return Ok(());
    }
    // every workstream is opened with its estimate: asked, or refused, before anything is made
    let estimate_secs = if interactive {
        let stdin = std::io::stdin();
        crate::workstream::resolve_estimate(
            estimate,
            true,
            &mut stdin.lock(),
            &mut std::io::stdout(),
        )?
    } else {
        crate::workstream::resolve_estimate(
            estimate,
            false,
            &mut std::io::empty(),
            &mut std::io::sink(),
        )?
    };
    // the base is judged against the remote as it stands now, not as of the last fetch (BUG-117 c, BUG-84)
    fetch_origin_warn(&repo);
    // the kind is chosen from the branches origin holds now: after the fetch, not before it (BUG-152)
    let kind = resolve_kind(&repo, &name, kind)?;
    let kind = kind.as_str();
    if let Some(l) = base_lag_line(
        &repo,
        from.map_or_else(|| worktree::base_branch(&repo), str::to_owned)
            .as_str(),
    ) {
        println!("{l}");
    }
    if let Some(n) = open_line(idx, &label, &repo)? {
        println!("{n}");
    }
    let reopening = worktree::consult(&repo, &name, kind, from, &root)?.reopen;
    let f = worktree::start_kind(&repo, &name, kind, from, &root)?;
    println!(
        "{}",
        made_said(
            &repo,
            f.branch.as_deref().unwrap_or(""),
            &f.path,
            reopening,
            from
        )
    );
    let owner = crate::workstream::owner_from_env(owner);
    let opened = now();
    let branch = f.branch.clone().unwrap_or_else(|| format!("{kind}/{name}"));
    match idx.open_workstream(&label, &branch, &owner, opened, estimate_secs) {
        Ok(_) => println!(
            "workstream: {owner}, estimado {}, vence {}",
            crate::workstream::format_duration(estimate_secs),
            crate::workstream::local_stamp(opened.saturating_add(estimate_secs))
        ),
        Err(e) => eprintln!("workstream: no se pudo registrar la estimación: {e}"),
    }
    if f.path.join(".gitmodules").is_file() {
        // a worktree starts with its submodules empty: the build needs them
        let st = std::process::Command::new("git")
            .arg("-C")
            .arg(&f.path)
            .args(["submodule", "update", "--init", "--recursive"])
            .status();
        match st {
            Ok(s) if s.success() => println!("submódulos traídos"),
            Ok(s) => println!(
                "los submódulos no se trajeron (git terminó con {s}): corre «git submodule update --init --recursive» en la carpeta"
            ),
            Err(e) => println!(
                "los submódulos no se trajeron ({e}): corre «git submodule update --init --recursive» en la carpeta"
            ),
        }
    }
    if let Some(h @ ("claude" | "codex")) = harness.map(str::to_lowercase).as_deref() {
        crate::newproject::launch(idx, h, &f.path)?;
    }
    println!("cd \"{}\"", f.path.display());
    Ok(())
}

/// The kind a `feature` call works with: the one given, else the one whose branch `<kind>/<name>` exists here or on
/// the last-fetched `origin` ([`worktree::kind_for`]).
///
/// # Errors
/// Fails when no kind was given and several kinds have a branch of that name.
fn resolve_kind(repo: &git2::Repository, name: &str, kind: Option<&str>) -> Result<String> {
    match kind {
        Some(k) => Ok(k.to_owned()),
        None => Ok(worktree::kind_for(repo, &project::slug(name))?.to_owned()),
    }
}

/// What `--check` is asked besides the repository: the already slugged `name`, the kind when given, `--from` and
/// `--estimate`.
#[derive(Clone, Copy)]
struct CheckAsk<'a> {
    name: &'a str,
    kind: Option<&'a str>,
    from: Option<&'a str>,
    estimate: Option<&'a str>,
}

/// Everything `--check` prints, as text, and the branch it refuses when it does: [`check_verdict`] plus the line about
/// the open worktrees and the command that makes the branch. Nothing is changed.
///
/// # Errors
/// Fails when the kind cannot be chosen or git cannot be read.
fn check_said(
    idx: &index::Index,
    home: Option<&Path>,
    repo: &git2::Repository,
    path: &Path,
    ask: &CheckAsk<'_>,
    root: &Path,
) -> Result<(String, Option<String>)> {
    let CheckAsk {
        name,
        kind,
        from,
        estimate,
    } = *ask;
    // origin is asked once, before the kind is chosen: its answer gives the kind and whether the branch is there
    // (BUG-152, decision 7)
    let on_origin = origin_kinds(repo, name);
    let kind = match kind {
        Some(k) => k,
        None => {
            let here = worktree::kinds_known(repo, name);
            let found: Vec<&'static str> = worktree::KINDS
                .into_iter()
                .filter(|k| here.contains(k) || on_origin.contains(k))
                .collect();
            worktree::kind_among(name, &found)?
        }
    };
    let v = check_verdict(repo, name, kind, from, root, &on_origin)?;
    let mut out = String::new();
    let label = workstream_repo(home, repo)?;
    if let Some(n) = open_line(idx, &label, repo)? {
        out.push_str(&n);
        out.push('\n');
    }
    // the printed command is one a shell keeps whole and that finds this repository again (wave 2 item 2.3), with
    // the estimate given, when one was (amendment of wave 2: `--estimate 1d --check` still said «<duración>»)
    let arg = repo_arg(idx, home, repo.workdir().unwrap_or(path));
    let est = estimate.unwrap_or("<duración>");
    // the command keeps the base it was asked with (B-90 c)
    let from_arg = from.map(|f| format!(" --from {f}")).unwrap_or_default();
    match &v.refusal {
        None if v.reopen => out.push_str(&format!(
            "sí  {}  existe: se reabre en {}\n    ábrela con: sounding feature {name} --repo {arg} --kind {kind} --estimate {est}\n",
            v.branch,
            v.folder.display(),
        )),
        None => out.push_str(&format!(
            "sí  {}  en {}  desde {}\n    créala con: sounding feature {name} --repo {arg} --kind {kind}{from_arg} --estimate {est}\n",
            v.branch,
            v.folder.display(),
            worktree::start_ref(repo, &v.base, from.is_some()),
        )),
        Some(why) => {
            out.push_str(&format!("no  {}: {why}\n", v.branch));
            return Ok((out, Some(v.branch)));
        }
    }
    if estimate.is_none() {
        out.push_str("estimación: obligatoria (--estimate)\n");
    }
    Ok((out, None))
}

/// The kinds whose branch `refs/heads/<kind>/<name>` `origin` holds now, asked in one `git ls-remote` for the seven
/// full names and compared exactly on the ref column: git matches a pattern against the end of a name, so
/// `copia/a/fix/x` would answer for `fix/x` (BUG-152). A read: nothing is written here. Empty with no `origin`; when
/// `origin` does not answer, empty too, with one line on stderr saying the answer comes from this clone.
fn origin_kinds(repo: &git2::Repository, name: &str) -> Vec<&'static str> {
    let Some(dir) = repo.workdir() else {
        return Vec::new();
    };
    if repo.find_remote("origin").is_err() {
        return Vec::new();
    }
    let refs: Vec<String> = worktree::KINDS
        .iter()
        .map(|k| format!("refs/heads/{k}/{name}"))
        .collect();
    let mut args = vec!["ls-remote", "--heads", "origin"];
    args.extend(refs.iter().map(String::as_str));
    match git_remote(dir, &args, REMOTE_DEADLINE) {
        Ok(out) => {
            let held: Vec<&str> = out
                .lines()
                .filter_map(|l| l.split_whitespace().nth(1))
                .collect();
            worktree::KINDS
                .into_iter()
                .zip(&refs)
                .filter(|(_, r)| held.contains(&r.as_str()))
                .map(|(k, _)| k)
                .collect()
        }
        Err(e) => {
            eprintln!(
                "aviso: origin no respondió ({e:#}): se contesta con lo que este clon conoce de «{name}»"
            );
            Vec::new()
        }
    }
}

/// The line `feature` prints when `repo` already has open worktrees, `None` when it has none. After each worktree's
/// name comes whose it is: the owner of the open workstream of its branch in the repository `label`, or «sin dueño
/// registrado» (BUG-136 a, decision 6).
///
/// # Errors
/// Fails when git cannot list the worktrees or the workstream register cannot be read.
fn open_line(idx: &index::Index, label: &str, repo: &git2::Repository) -> Result<Option<String>> {
    let open = worktree::open_branches(repo)?;
    if open.is_empty() {
        return Ok(None);
    }
    let streams = idx.open_workstreams(Some(label))?;
    let named: Vec<String> = open
        .into_iter()
        .map(|(name, branch)| {
            let owner = branch
                .as_deref()
                .and_then(|b| streams.iter().find(|w| w.branch == b))
                .map_or("sin dueño registrado", |w| w.owner.as_str());
            format!("{name} ({owner})")
        })
        .collect();
    Ok(worktree::open_notice(&named))
}

/// The line a creation prints once the branch is made: where it is and where it started from.
fn made_said(
    repo: &git2::Repository,
    branch: &str,
    path: &Path,
    reopening: bool,
    from: Option<&str>,
) -> String {
    if reopening {
        format!(
            "feature  {branch}  reabierta en {}  (la rama existía; sigue desde su último commit)",
            path.display()
        )
    } else {
        format!(
            "feature  {branch}  en {}  desde {}",
            path.display(),
            // where the branch started, not only the base's name (B-90 d)
            worktree::start_ref(
                repo,
                &from.map_or_else(|| worktree::base_branch(repo), str::to_owned),
                from.is_some()
            )
        )
    }
}

/// How the workstream register names a repository: its `<org>/<repo>` under the home, else its folder with `/`.
///
/// # Errors
/// Fails when the repository has no working folder.
pub fn workstream_repo(home: Option<&Path>, main: &git2::Repository) -> Result<String> {
    let dir: PathBuf = main
        .workdir()
        .context("el repositorio no tiene carpeta de trabajo")?
        .components()
        .collect();
    Ok(repo_label(home, &dir))
}

/// One `reclamo:` line per open workstream of `label` past its estimate, on stderr; never changes the exit code.
fn print_claims(idx: &index::Index, label: &str) {
    if let Ok(lines) = crate::workstream::claims(idx, label, now()) {
        for l in lines {
            eprintln!("{l}");
        }
    }
}

/// The claims of every repository `repos` names (all under the home with `all`; the current folder's when empty),
/// printed on stderr; a repository that cannot be resolved is skipped.
pub fn print_claims_for(idx: &index::Index, home: Option<&Path>, repos: &[String], all: bool) {
    let paths: Vec<PathBuf> = if all {
        home.map(|h| {
            project::orgs(h)
                .into_iter()
                .flat_map(|o| o.repos)
                .map(|r| r.path)
                .collect()
        })
        .unwrap_or_default()
    } else if repos.is_empty() {
        resolve_repo(home, None).into_iter().collect()
    } else {
        repos
            .iter()
            .filter_map(|r| resolve_repo(home, Some(r)).ok())
            .collect()
    };
    for p in paths {
        if let Ok(main) = worktree::main_repository(&p)
            && let Ok(label) = workstream_repo(home, &main)
        {
            print_claims(idx, &label);
        }
    }
}

/// Closes the open workstreams of `<kind>/<name>`; a failure is said on stderr and stops nothing.
fn close_workstream(idx: &mut index::Index, label: &str, kind: &str, name: &str, how: &str) {
    let branch = format!("{kind}/{}", project::slug(name));
    if let Err(e) = idx.close_workstreams(label, &branch, now(), how) {
        eprintln!("workstream: no se pudo cerrar {branch}: {e}");
    }
}

/// Closes every open workstream of the repository whose branch is `<any kind>/<name>`: for a `--done` that ended a
/// worktree whose branch could not be read.
fn close_workstreams_named(idx: &mut index::Index, label: &str, name: &str, how: &str) {
    let leaf = project::slug(name);
    let open = match idx.open_workstreams(Some(label)) {
        Ok(rows) => rows,
        Err(e) => {
            eprintln!("workstream: no se pudo leer el registro: {e}");
            return;
        }
    };
    for w in open {
        if w.branch.rsplit('/').next() == Some(leaf.as_str())
            && let Err(e) = idx.close_workstreams(label, &w.branch, now(), how)
        {
            eprintln!("workstream: no se pudo cerrar {}: {e}", w.branch);
        }
    }
}

/// The verdict `--check` gives: [`worktree::consult`] over what this clone knows, plus whether `origin` holds the
/// branch: `on_origin` is the answer of [`origin_kinds`] for this name, so the branch is there only by its exact name.
fn check_verdict(
    repo: &git2::Repository,
    name: &str,
    kind: &str,
    from: Option<&str>,
    root: &Path,
    on_origin: &[&str],
) -> Result<worktree::Verdict> {
    let remote_holds = on_origin.contains(&kind);
    Ok(worktree::consult_with_remote(
        repo,
        name,
        kind,
        from,
        root,
        remote_holds,
    )?)
}

/// The commit `refs/remotes/origin/<base>` holds now, when it exists.
fn remote_base_tip(repo: &git2::Repository, base: &str) -> Option<git2::Oid> {
    repo.find_reference(&format!("refs/remotes/origin/{base}"))
        .ok()
        .and_then(|r| r.peel_to_commit().ok())
        .map(|c| c.id())
}

/// The whole of `sounding feature <name> --done`: brings `origin` up to date, ends the worktree and says what it did.
fn done_said(
    home: Option<&Path>,
    idx: &mut index::Index,
    repo: &git2::Repository,
    label: &str,
    path: &Path,
    name: &str,
) -> Result<String> {
    let base = worktree::base_branch(repo);
    let before = remote_base_tip(repo, &base);
    fetch_origin_warn(repo);
    // a forced update of origin/<base> leaves the old tip out of its history: the branch is judged from that tip
    let rewritten = before.filter(|b| {
        remote_base_tip(repo, &base)
            .is_some_and(|now| now != *b && !repo.graph_descendant_of(now, *b).unwrap_or(false))
    });
    let ended = worktree::done_against(repo, name, rewritten)?;
    let mut said = String::new();
    if let Some(b) = rewritten {
        said.push_str(&format!(
            "origin/{base} fue reescrito: su punta anterior {} ya no está en su historia\n",
            &b.to_string()[..7]
        ));
    }
    said.push_str(&done_lines(&ended));
    if let Some(line) = held_line(&ended, name, &repo_arg(idx, home, path)) {
        said.push_str(&line);
    }
    // the record says the feature ended only when its worktree really went; a held or kept folder leaves it open
    if ended.removed_folder || ended.branch_only || ended.cleared_leftover {
        // the branch that ended, not every kind of that name (BUG-200)
        match &ended.branch {
            Some(b) => {
                if let Err(e) = idx.close_workstreams(label, b, now(), "done") {
                    eprintln!("workstream: no se pudo cerrar {b}: {e}");
                }
            }
            None => close_workstreams_named(idx, label, name, "done"),
        }
    }
    Ok(said)
}

/// What `--done` says: the folder and the branch, then each reason something stayed.
fn done_lines(d: &worktree::Done) -> String {
    let mut s = format!(
        "{}: {}, rama {}",
        d.worktree,
        if d.cleared_leftover {
            "carpeta quitada (era un resto vacío de una baja a medias; registro limpiado)"
        } else if d.branch_only {
            "sin carpeta (la quitó un --done anterior)"
        } else if d.removed_folder {
            "carpeta quitada"
        } else {
            "carpeta se queda"
        },
        d.deleted_branch
            .as_deref()
            .map_or_else(|| "se queda".to_owned(), |b| format!("{b} borrada"))
    );
    for k in &d.kept {
        s.push_str("\n  ");
        s.push_str(k);
    }
    s
}

/// What stays when a process holds the folder, and the command that ends it once that process ends (BUG-150 a).
fn held_line(d: &worktree::Done, name: &str, repo: &str) -> Option<String> {
    if !d.held {
        return None;
    }
    let what = d.branch.as_deref().map_or_else(
        || "quedan la carpeta y su registro".to_owned(),
        |b| format!("quedan la carpeta, su registro y la rama {b}"),
    );
    Some(format!(
        "\n  {what}; cuando ese proceso termine: sounding feature {name} --repo {repo} --done"
    ))
}

/// A pull request as `--deliver` needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrInfo {
    pub number: u64,
    pub url: String,
}

/// An open pull request whose head branch is the one asked about, and where that head lives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenPr {
    pub info: PrInfo,
    /// The owner of the head repository; `None` when GitHub does not say (a deleted fork).
    pub head_owner: Option<String>,
    /// The head is in another repository (a fork).
    pub cross_repository: bool,
    /// The branch it would be merged into.
    pub base_ref: String,
}

/// A branch or base name git could read as an option, or that is empty.
fn check_ref(what: &str, name: &str) -> Result<()> {
    if name.is_empty() || name.starts_with('-') {
        bail!("{what} «{name}» no es un nombre de rama que se pueda pasar a git");
    }
    Ok(())
}

/// What `--deliver` asks of GitHub; the real one is [`GithubForge`], the tests' is a fake.
pub trait Forge {
    /// The owner of the repository the branch is delivered in.
    fn owner(&self) -> &str;

    /// The open pull requests whose head branch is named `branch`, wherever their head lives.
    ///
    /// # Errors
    /// GitHub could not be asked.
    fn open_prs(&self, branch: &str) -> Result<Vec<OpenPr>>;

    /// Opens a pull request of `branch` into `base`.
    ///
    /// # Errors
    /// GitHub refused.
    fn create_pr(&self, branch: &str, base: &str, title: &str, body: &str) -> Result<PrInfo>;

    /// Marks pull request `number` ready when it is a draft, then merges it with the method the repository allows: a merge commit, else squash, else rebase
    /// ([`project::remote::merge_method`]).
    ///
    /// # Errors
    /// GitHub refused (checks, conflicts, reviews); its reason is in the error.
    /// Returns the method used (`merge`, `squash`, `rebase`).
    fn merge(&self, number: u64) -> Result<&'static str>;

    /// The repository's default branch as GitHub reports it now (`defaultBranchRef`), not the clone's `origin/HEAD`,
    /// which does not follow a change of the remote's default branch.
    ///
    /// # Errors
    /// GitHub could not be asked.
    fn default_branch(&self) -> Result<String>;

    /// Every open pull request of the repository, with what `sounding land` judges them by.
    ///
    /// # Errors
    /// GitHub could not be asked, or the repository has more open pull requests than one page holds.
    fn open_pull_requests(&self) -> Result<Vec<PrState>>;

    /// Merges pull request `number` like [`Forge::merge`], but never marks a draft ready: `sounding land` skips drafts
    /// and a draft that reached here is refused by GitHub.
    ///
    /// # Errors
    /// GitHub refused (checks, conflicts, reviews); its reason is in the error.
    /// Returns the method used (`merge`, `squash`, `rebase`).
    fn merge_ready(&self, number: u64) -> Result<&'static str>;
}

/// GitHub's answer to whether a pull request merges cleanly into its base.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mergeable {
    Mergeable,
    Conflicting,
    /// GitHub has not computed it yet.
    Unknown,
}

/// The rollup state of the checks on a pull request's head commit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Checks {
    /// The head commit has no checks at all.
    None,
    Success,
    Failure,
    /// `PENDING` or `EXPECTED`: still running or not yet reported.
    Pending,
}

/// An open pull request as `sounding land` judges it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrState {
    pub number: u64,
    pub url: String,
    pub title: String,
    pub head_ref: String,
    pub head_oid: String,
    pub base_ref: String,
    pub is_draft: bool,
    pub mergeable: Mergeable,
    pub cross_repository: bool,
    pub checks: Checks,
}

/// What `sounding land` decides for one pull request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Merge,
    /// Left open, with the reason in Spanish.
    Skip(String),
}

/// Whether `sounding land` merges `pr` into `base` (the repository's default branch), or why it leaves it. The first
/// reason that applies wins. `head_in_base` is whether the head commit is already an ancestor of `origin/<base>`: such
/// a pull request is never merged again, because a base that recorded a merge "without its tree" must not get the
/// content back (specs #60, #62, #64).
#[must_use]
pub fn land_verdict(pr: &PrState, base: &str, head_in_base: bool, skip: &[u64]) -> Verdict {
    let no = |why: String| Verdict::Skip(why);
    if skip.contains(&pr.number) {
        return no("retenido (--skip)".to_owned());
    }
    if head_in_base {
        return no(format!("ya en la base: su punta está en {base}"));
    }
    if pr.is_draft {
        return no("borrador".to_owned());
    }
    if pr.cross_repository {
        return no("viene de un fork".to_owned());
    }
    if pr.base_ref != base {
        return no(format!("apunta a {}, no a {base}", pr.base_ref));
    }
    match pr.mergeable {
        Mergeable::Conflicting => return no(format!("conflicto con {base}")),
        Mergeable::Unknown => return no("GitHub aún no calculó si se puede fusionar".to_owned()),
        Mergeable::Mergeable => {}
    }
    match pr.checks {
        Checks::Failure => no("checks fallan".to_owned()),
        Checks::Pending => no("checks en curso".to_owned()),
        Checks::Success | Checks::None => Verdict::Merge,
    }
}

/// [`Forge`] over the shared `github` client.
pub struct GithubForge {
    client: github::Client,
    repo: github::Repository,
}

impl GithubForge {
    /// # Errors
    /// No GitHub session, or `origin` is not a GitHub address.
    pub fn new(origin: &str) -> Result<Self> {
        let repo = github::Repository::from_remote(origin)
            .with_context(|| format!("origin «{origin}» no es un repositorio de GitHub"))?;
        Ok(Self {
            client: crate::repocmd::client()?,
            repo,
        })
    }
}

impl GithubForge {
    /// Marks pull request `number` ready for review when it is a draft; a ready one is left as it is.
    fn mark_ready(&self, number: u64) -> Result<()> {
        const Q: &str = "query($owner:String!,$name:String!,$number:Int!){repository(owner:$owner,name:$name){pullRequest(number:$number){id isDraft}}}";
        const M: &str = "mutation($id:ID!){markPullRequestReadyForReview(input:{pullRequestId:$id}){pullRequest{id}}}";
        let mut vars = serde_json::Map::new();
        vars.insert("owner".into(), serde_json::json!(self.repo.owner()));
        vars.insert("name".into(), serde_json::json!(self.repo.name()));
        vars.insert("number".into(), serde_json::json!(number));
        let data = self.client.api().graphql(Q, &vars)?;
        let pr = data
            .pointer("/repository/pullRequest")
            .with_context(|| format!("GitHub no devolvió el pull request #{number}"))?;
        if !pr
            .get("isDraft")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false)
        {
            return Ok(());
        }
        let id = pr
            .get("id")
            .and_then(serde_json::Value::as_str)
            .with_context(|| format!("GitHub devolvió el pull request #{number} sin id"))?;
        let mut v = serde_json::Map::new();
        v.insert("id".into(), serde_json::json!(id));
        self.client.api().graphql(M, &v)?;
        Ok(())
    }
}

impl Forge for GithubForge {
    fn owner(&self) -> &str {
        self.repo.owner()
    }

    /// Read from the repository's own pull requests, not from GitHub's search: the search index lags, so a pull
    /// request opened seconds before (by `gh pr create`) was missed, `--deliver` tried to open a second one and
    /// failed with «already exists», and nothing was merged (BUG-149).
    fn open_prs(&self, branch: &str) -> Result<Vec<OpenPr>> {
        const Q: &str = "query($owner:String!,$name:String!,$branch:String!){repository(owner:$owner,name:$name){pullRequests(headRefName:$branch,states:[OPEN],first:100){nodes{number url isCrossRepository headRefName baseRefName headRepositoryOwner{login}}}}}";
        let mut vars = serde_json::Map::new();
        vars.insert("owner".into(), serde_json::json!(self.repo.owner()));
        vars.insert("name".into(), serde_json::json!(self.repo.name()));
        vars.insert("branch".into(), serde_json::json!(branch));
        let data = self
            .client
            .api()
            .graphql(Q, &vars)
            .context("leyendo los pull requests en GitHub")?;
        let nodes = data
            .pointer("/repository/pullRequests/nodes")
            .and_then(serde_json::Value::as_array)
            .with_context(|| {
                format!(
                    "GitHub no devolvió los pull requests de {}",
                    self.repo.full_name()
                )
            })?;
        let mut out = Vec::new();
        for n in nodes {
            if n.get("headRefName").and_then(serde_json::Value::as_str) != Some(branch) {
                continue;
            }
            let (Some(number), Some(url)) = (
                n.get("number").and_then(serde_json::Value::as_u64),
                n.get("url").and_then(serde_json::Value::as_str),
            ) else {
                bail!("GitHub devolvió un pull request de {branch} sin número o sin URL");
            };
            let Some(base_ref) = n.get("baseRefName").and_then(serde_json::Value::as_str) else {
                bail!("GitHub devolvió un pull request de {branch} sin su base");
            };
            out.push(OpenPr {
                base_ref: base_ref.to_owned(),
                head_owner: n
                    .pointer("/headRepositoryOwner/login")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_owned),
                cross_repository: n
                    .get("isCrossRepository")
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(false),
                info: PrInfo {
                    number,
                    url: url.to_owned(),
                },
            });
        }
        Ok(out)
    }

    fn create_pr(&self, branch: &str, base: &str, title: &str, body: &str) -> Result<PrInfo> {
        let mut spec = github::pr_write::PrCreate::new(title, branch, base);
        spec.body = Some(body.to_owned());
        let c = self
            .client
            .pr_create(&self.repo, &spec)
            .context("abriendo el pull request")?;
        Ok(PrInfo {
            number: c.number,
            url: c.url,
        })
    }

    fn merge(&self, number: u64) -> Result<&'static str> {
        self.merge_with(number, true)
    }

    fn merge_ready(&self, number: u64) -> Result<&'static str> {
        self.merge_with(number, false)
    }

    fn default_branch(&self) -> Result<String> {
        const Q: &str = "query($owner:String!,$name:String!){repository(owner:$owner,name:$name){defaultBranchRef{name}}}";
        let mut vars = serde_json::Map::new();
        vars.insert("owner".into(), serde_json::json!(self.repo.owner()));
        vars.insert("name".into(), serde_json::json!(self.repo.name()));
        let data = self
            .client
            .api()
            .graphql(Q, &vars)
            .context("leyendo la rama por defecto en GitHub")?;
        data.pointer("/repository/defaultBranchRef/name")
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned)
            .with_context(|| {
                format!(
                    "GitHub no dice cuál es la rama por defecto de {}",
                    self.repo.full_name()
                )
            })
    }

    fn open_pull_requests(&self) -> Result<Vec<PrState>> {
        const Q: &str = "query($owner:String!,$name:String!){repository(owner:$owner,name:$name){pullRequests(states:[OPEN],first:100){totalCount nodes{number url title headRefName headRefOid baseRefName isDraft mergeable isCrossRepository commits(last:1){nodes{commit{statusCheckRollup{state}}}}}}}}";
        let mut vars = serde_json::Map::new();
        vars.insert("owner".into(), serde_json::json!(self.repo.owner()));
        vars.insert("name".into(), serde_json::json!(self.repo.name()));
        let data = self
            .client
            .api()
            .graphql(Q, &vars)
            .context("leyendo los pull requests abiertos en GitHub")?;
        let prs = data.pointer("/repository/pullRequests");
        let nodes = prs
            .and_then(|p| p.get("nodes"))
            .and_then(serde_json::Value::as_array)
            .with_context(|| {
                format!(
                    "GitHub no devolvió los pull requests de {}",
                    self.repo.full_name()
                )
            })?;
        let total = prs
            .and_then(|p| p.get("totalCount"))
            .and_then(serde_json::Value::as_u64)
            .context("GitHub no dijo cuántos pull requests abiertos hay (totalCount)")?;
        if total > nodes.len() as u64 {
            bail!(
                "{} tiene {total} pull requests abiertos y solo se leen {}",
                self.repo.full_name(),
                nodes.len()
            );
        }
        nodes.iter().map(pr_state_from_node).collect()
    }
}

/// One node of the open-pull-requests query as a [`PrState`].
fn pr_state_from_node(n: &serde_json::Value) -> Result<PrState> {
    let text = |k: &str| n.get(k).and_then(serde_json::Value::as_str);
    let (Some(number), Some(url), Some(head_oid)) = (
        n.get("number").and_then(serde_json::Value::as_u64),
        text("url"),
        text("headRefOid"),
    ) else {
        bail!("GitHub devolvió un pull request sin número, URL o commit de cabeza");
    };
    let mergeable = match text("mergeable") {
        Some("MERGEABLE") => Mergeable::Mergeable,
        Some("CONFLICTING") => Mergeable::Conflicting,
        _ => Mergeable::Unknown,
    };
    let checks = match n
        .pointer("/commits/nodes/0/commit/statusCheckRollup/state")
        .and_then(serde_json::Value::as_str)
    {
        None => Checks::None,
        Some("SUCCESS") => Checks::Success,
        Some("FAILURE" | "ERROR") => Checks::Failure,
        Some(_) => Checks::Pending,
    };
    Ok(PrState {
        number,
        url: url.to_owned(),
        title: text("title").unwrap_or_default().to_owned(),
        head_ref: text("headRefName").unwrap_or_default().to_owned(),
        head_oid: head_oid.to_owned(),
        base_ref: text("baseRefName").unwrap_or_default().to_owned(),
        // a pull request whose draft state is not known is never judged mergeable
        is_draft: n
            .get("isDraft")
            .and_then(serde_json::Value::as_bool)
            .with_context(|| format!("GitHub no dijo si #{number} es un borrador"))?,
        mergeable,
        cross_repository: n
            .get("isCrossRepository")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false),
        checks,
    })
}

impl GithubForge {
    /// Merges pull request `number` with the method the repository allows; with `ready`, a draft is marked ready first.
    fn merge_with(&self, number: u64, ready: bool) -> Result<&'static str> {
        use github::pr_write::{MergeMethod, MergeOptions, MergeResult};
        const Q: &str = "query($owner:String!,$name:String!){repository(owner:$owner,name:$name){mergeCommitAllowed squashMergeAllowed rebaseMergeAllowed}}";
        let mut vars = serde_json::Map::new();
        vars.insert("owner".into(), serde_json::json!(self.repo.owner()));
        vars.insert("name".into(), serde_json::json!(self.repo.name()));
        let data = self
            .client
            .api()
            .graphql(Q, &vars)
            .context("leyendo en GitHub cómo se fusiona en el repositorio")?;
        let allowed = |f: &str| {
            data.pointer(&format!("/repository/{f}"))
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false)
        };
        let Some(name) = project::remote::merge_method(
            allowed("mergeCommitAllowed"),
            allowed("squashMergeAllowed"),
            allowed("rebaseMergeAllowed"),
        ) else {
            bail!(
                "{} no admite ningún método de fusión",
                self.repo.full_name()
            );
        };
        let method = match name {
            "merge" => MergeMethod::Merge,
            "squash" => MergeMethod::Squash,
            _ => MergeMethod::Rebase,
        };
        let n = github::tracker::PullNumber::new(number)?;
        // a pull request is opened as a draft (the rule of 2026-11-27) and GitHub refuses to merge a draft: asking for
        // the merge is asking for it to be ready (BUG-155). A ready one is left as it is. Read here with only `id` and
        // `isDraft`: the github crate's `pr_ready` reads `projectItems`, which needs the `read:project` scope a token
        // with `repo` lacks, and failed on inovacc-core/ai#91 (BUG-156).
        if ready {
            self.mark_ready(number)
                .context("marcando el pull request como listo")?;
        }
        let out = self
            .client
            .pr_merge(&self.repo, n, &MergeOptions::now(method))?;
        match out.result {
            MergeResult::Merged { .. } | MergeResult::AlreadyMerged => Ok(name),
            other => bail!("GitHub no fusionó: {other:?}"),
        }
    }
}

/// The URL of `origin` in the repository at `path`.
///
/// # Errors
/// The folder is not a repository or has no `origin`.
pub fn origin_url(path: &Path) -> Result<String> {
    let repo = worktree::main_repository(path)?;
    let remote = repo
        .find_remote("origin")
        .context("el repositorio no tiene origin")?;
    remote
        .url()
        .map(str::to_owned)
        .context("la dirección de origin no se lee")
}

/// Runs `git` in `dir` and returns its output, or git's own message when it refuses.
fn git_in(dir: &Path, args: &[&str]) -> Result<String> {
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .stdin(std::process::Stdio::null())
        .output()
        .with_context(|| format!("git {}", args.join(" ")))?;
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).into_owned());
    }
    let err = String::from_utf8_lossy(&out.stderr).trim().to_owned();
    bail!("git {}: {err}", args.join(" "))
}

/// Brings `origin` up to date in the checkout `dir` before a command judges a branch against `origin/<base>`. A
/// repository with no `origin` is skipped silently. A failed fetch returns the warning line for the caller to print on
/// stderr; the command goes on with what it has.
fn fetch_origin(dir: &Path) -> Option<String> {
    fetch_origin_within(dir, None)
}

/// The longest a git call that reaches a remote waits for it, in a command that acts on one repository (B-90 a). It
/// was 30 s until a `ls-remote` that answered in 31.9 s stopped a delivery twice (BUG-216).
const REMOTE_DEADLINE: std::time::Duration = std::time::Duration::from_secs(120);

/// The same in a listing, which asks many repositories and says of a slow one that it did not answer.
const LISTING_DEADLINE: std::time::Duration = std::time::Duration::from_secs(30);

/// A Windows job object that holds one git call and every process it starts, so the whole of it can be ended at the
/// deadline: `taskkill /T` follows parent ids and does not reach a process whose parent has gone (seen 2026-12-22:
/// `sleep.exe` under an MSYS `sh` outlived it). The job does not end its processes when it is closed: after a normal
/// exit, what git left running on purpose (an automatic gc) goes on. The handle is closed once, on drop.
#[cfg(windows)]
struct Job(windows_sys::Win32::Foundation::HANDLE);

#[cfg(windows)]
impl Job {
    /// A new job with `child` in it; `None` when Windows refuses to create the job or to put the process in it.
    #[allow(unsafe_code)]
    fn holding(child: &std::process::Child) -> Option<Self> {
        use std::os::windows::io::AsRawHandle as _;
        use windows_sys::Win32::System::JobObjects::{AssignProcessToJobObject, CreateJobObjectW};
        // SAFETY: both arguments may be null (default security, no name); a null result means it failed and is
        // checked.
        let handle = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        if handle.is_null() {
            return None;
        }
        let job = Self(handle); // from here the handle is closed by `Drop`, on every path
        // SAFETY: `job.0` is the live job handle made above and owned by `job`; the process handle is the live
        // child's, owned by `child`, which is borrowed for the whole call.
        let assigned = unsafe { AssignProcessToJobObject(job.0, child.as_raw_handle()) };
        (assigned != 0).then_some(job)
    }

    /// Ends every process in the job; whether Windows accepted it.
    #[allow(unsafe_code)]
    fn end(&self) -> bool {
        use windows_sys::Win32::System::JobObjects::TerminateJobObject;
        // SAFETY: `self.0` is the job handle this value owns, open until `Drop`.
        unsafe { TerminateJobObject(self.0, 1) != 0 }
    }
}

#[cfg(windows)]
#[allow(unsafe_code)]
impl Drop for Job {
    fn drop(&mut self) {
        // SAFETY: `self.0` is the handle `CreateJobObjectW` returned, never null here, owned by this value and
        // closed only here, once.
        unsafe {
            windows_sys::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

/// Ends `child` and the processes it started: git starts `ssh`, a credential helper or `git-remote-https`, and those
/// outlive a kill of git alone. With its `job`, every process in the job is ended; when there is no job, or Windows
/// refuses to end it, `taskkill /T /F` takes the tree it can follow by parent id. Then git itself is ended and
/// reaped.
#[cfg(windows)]
fn end_tree(child: &mut std::process::Child, job: Option<&Job>) {
    use std::process::Stdio;
    if !job.is_some_and(Job::end) {
        let _ = std::process::Command::new("taskkill")
            .args(["/T", "/F", "/PID", &child.id().to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    let _ = child.kill(); // already ended above: the error says so and nothing is lost
    let _ = child.wait();
}

/// Ends `child`. Outside Windows only git itself is ended, not the processes it started (Windows first).
#[cfg(not(windows))]
fn end_tree(child: &mut std::process::Child) {
    let _ = child.kill();
    let _ = child.wait();
}

/// Reads `pipe` to its end on a thread of its own and hands the text over a channel: the caller waits for the text
/// only as long as it chooses, so a process that still holds the pipe never holds the caller.
fn drain<R: std::io::Read + Send + 'static>(pipe: Option<R>) -> std::sync::mpsc::Receiver<String> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut p) = pipe {
            let _ = p.read_to_end(&mut bytes); // what was read before an error is still the text
        }
        let _ = tx.send(String::from_utf8_lossy(&bytes).into_owned());
    });
    rx
}

/// [`git_in`] for a call that reaches a remote (`fetch`, `ls-remote`, `push`, `pull`, `remote set-head`), wave 2 item
/// 2.1 (B-90 a): git never prompts (`GIT_TERMINAL_PROMPT=0`, `GCM_INTERACTIVE=never`), and after `deadline` git and
/// the processes it started are ended ([`end_tree`]) and the error says the seconds. The wait is on git's exit, never
/// on its pipes.
fn git_remote(dir: &Path, args: &[&str], deadline: std::time::Duration) -> Result<String> {
    let mut git = std::process::Command::new("git");
    git.arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "never");
    run_within(&mut git, &format!("git {}", args.join(" ")), deadline)
}

/// Runs `command`, which the messages call `what`, and gives what it wrote on stdout when it ends well. After
/// `deadline` the process and the ones it started are ended ([`end_tree`]) and the error says the seconds. The wait
/// is on the process's exit, never on its pipes; it gets no stdin.
pub(crate) fn run_within(
    command: &mut std::process::Command,
    what: &str,
    deadline: std::time::Duration,
) -> Result<String> {
    use std::process::Stdio;
    use std::time::{Duration, Instant};
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| what.to_owned())?;
    // the job takes the process before it has started anything of its own to speak of; it lives to the end of this
    // call
    #[cfg(windows)]
    let job = Job::holding(&child);
    let stop = |child: &mut std::process::Child| {
        #[cfg(windows)]
        end_tree(child, job.as_ref());
        #[cfg(not(windows))]
        end_tree(child);
    };
    let (out, err) = (drain(child.stdout.take()), drain(child.stderr.take()));
    let until = Instant::now() + deadline;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < until => std::thread::sleep(Duration::from_millis(50)),
            Ok(None) => {
                stop(&mut child);
                bail!(
                    "{what}: sin respuesta en {} s, se detuvo",
                    deadline.as_secs()
                );
            }
            Err(e) => {
                stop(&mut child);
                return Err(e).with_context(|| what.to_owned());
            }
        }
    };
    // the process has ended and its text is in the pipes; one it left behind may still hold them open
    let grace = Duration::from_secs(2);
    let stdout = out.recv_timeout(grace).unwrap_or_default();
    let stderr = err.recv_timeout(grace).unwrap_or_default();
    if status.success() {
        return Ok(stdout);
    }
    bail!("{what}: {}", stderr.trim())
}

/// GitHub read through `gh` for a listing: [`project::remote::Source::meta`] stops at the deadline it holds, so a
/// `gh` that never answers does not hold the listing; the rest is [`crate::remote::Gh`]'s.
struct GhWithin(std::time::Duration);

/// What a [`project::remote::Source`] answers.
type GhSaid<T> = std::result::Result<T, String>;

impl project::remote::Source for GhWithin {
    fn meta(&self, repo: &str) -> GhSaid<project::remote::RepoMeta> {
        let what = format!("gh api repos/{repo}");
        let mut gh = std::process::Command::new("gh");
        gh.args(["api", &format!("repos/{repo}")])
            .env("GH_PROMPT_DISABLED", "1");
        let out = run_within(&mut gh, &what, self.0).map_err(|e| format!("{e:#}"))?;
        let v: serde_json::Value = serde_json::from_str(&out)
            .map_err(|e| format!("gh answered something that is not JSON: {e}"))?;
        Ok(crate::remote::meta_of(repo, &v))
    }

    fn branches(&self, repo: &str) -> GhSaid<Vec<(String, String)>> {
        project::remote::Source::branches(&crate::remote::Gh, repo)
    }

    fn open_prs(&self, repo: &str) -> GhSaid<Vec<project::remote::OpenPr>> {
        project::remote::Source::open_prs(&crate::remote::Gh, repo)
    }

    fn ahead(&self, repo: &str, base: &str, sha: &str) -> GhSaid<Option<u64>> {
        project::remote::Source::ahead(&crate::remote::Gh, repo, base, sha)
    }

    fn has_commit(&self, repo: &str, sha: &str) -> GhSaid<bool> {
        project::remote::Source::has_commit(&crate::remote::Gh, repo, sha)
    }
}

/// [`fetch_origin`] with the longest each call that reaches the remote may take; `None` is [`REMOTE_DEADLINE`]. Past
/// it the call stops, git and the processes it started are ended, and the «no se pudo traer origin» line says the
/// seconds (wave 2 item 2.1, B-90 a).
fn fetch_origin_within(dir: &Path, deadline: Option<std::time::Duration>) -> Option<String> {
    let deadline = deadline.unwrap_or(REMOTE_DEADLINE);
    let has_origin =
        git_in(dir, &["remote"]).is_ok_and(|r| r.lines().any(|l| l.trim() == "origin"));
    if !has_origin {
        return None;
    }
    // --prune: a branch merged and deleted on GitHub stops counting as open (BUG-159)
    if let Err(e) = git_remote(dir, &["fetch", "--prune", "origin"], deadline) {
        return Some(format!("aviso: no se pudo traer origin: {e:#}"));
    }
    // origin/HEAD follows the remote's default branch, which a fetch never moves (BUG-163); when the remote does not
    // say it (an empty repository), the fetch still counts and only a warning is printed
    if let Err(e) = git_remote(dir, &["remote", "set-head", "origin", "--auto"], deadline) {
        eprintln!("aviso: no se pudo leer la rama por defecto de origin: {e:#}");
    }
    None
}

/// How far the local branch `base` stands from `origin/<base>`, when they differ; `None` when equal, when either is
/// missing (`base` may be a ref or a commit id) or when the count cannot be read. A local base ahead of its remote is
/// named and is not the start.
fn base_lag_line(repo: &git2::Repository, base: &str) -> Option<String> {
    let tip = |name: &str, t| {
        repo.find_branch(name, t)
            .ok()
            .and_then(|b| b.get().target())
    };
    let local = tip(base, git2::BranchType::Local)?;
    let remote = tip(&format!("origin/{base}"), git2::BranchType::Remote)?;
    let (ahead, behind) = repo.graph_ahead_behind(local, remote).ok()?;
    match (ahead, behind) {
        (0, 0) => None,
        (0, n) => Some(format!(
            "base: {base} local {n} commits detrás de origin/{base}"
        )),
        (n, 0) => Some(format!(
            "base: {base} local {n} commits por delante de origin/{base}: no se usa como inicio"
        )),
        (a, b) => Some(format!(
            "base: {base} local {a} commits por delante y {b} detrás de origin/{base}: no se usa como inicio"
        )),
    }
}

/// What a listing says about the base checkout of the repository at `path`, one line each and only when it applies:
/// [`base_lag_line`] when its base branch differs from `origin/<base>`, and «checkout base: N archivos sin commit»
/// when the checkout has uncommitted files (untracked ones included, [`worktree::uncommitted`]). Empty for a clean
/// checkout equal to its remote, or when the repository cannot be opened (BUG-141).
fn base_checkout_lines(path: &Path) -> Vec<String> {
    let Ok(repo) = worktree::main_repository(path) else {
        return Vec::new();
    };
    let mut lines: Vec<String> = base_lag_line(&repo, &worktree::base_branch(&repo))
        .into_iter()
        .collect();
    if let Some(n) = worktree::uncommitted(&repo).filter(|n| *n > 0) {
        lines.push(format!("checkout base: {n} archivos sin commit"));
    }
    lines
}

/// The warning line when this checkout's `origin/<base>` is not the tip `origin` holds (`git ls-remote`), so the
/// listing was judged against an old base. `None` when they match, when there is no `origin` or the remote cannot be
/// asked (no network message).
fn stale_origin_line(dir: &Path, base: &str) -> Option<String> {
    let has_origin =
        git_in(dir, &["remote"]).is_ok_and(|r| r.lines().any(|l| l.trim() == "origin"));
    if !has_origin {
        return None;
    }
    let remote_ref = format!("refs/heads/{base}");
    let asked = git_remote(dir, &["ls-remote", "origin", &remote_ref], REMOTE_DEADLINE);
    let theirs = asked.ok()?;
    let theirs = theirs.split_whitespace().next()?.to_owned();
    let ours = git_in(
        dir,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("refs/remotes/origin/{base}"),
        ],
    )
    .map(|o| o.trim().to_owned())
    .unwrap_or_default();
    (ours != theirs).then(|| moved_line(base))
}

/// The line for a copy whose `origin/<base>` is not the tip the remote holds.
fn moved_line(base: &str) -> String {
    format!("aviso: origin/{base} de esta copia no es la punta del remoto")
}

/// What `origin` answered to one `git ls-remote --symref origin HEAD refs/heads/*`.
#[derive(Debug, Clone, Default)]
struct RemoteAnswer {
    /// The remote's default branch, when it names one.
    default: Option<String>,
    /// Each branch `origin` has, with the commit it stands on.
    heads: Vec<(String, String)>,
}

impl RemoteAnswer {
    /// The commit `origin` has `branch` on, `None` when it has no such branch.
    fn tip(&self, branch: &str) -> Option<&str> {
        self.heads
            .iter()
            .find(|(b, _)| b == branch)
            .map(|(_, t)| t.as_str())
    }
}

/// How `origin` stood when a listing asked it.
#[derive(Debug, Clone)]
enum Asked {
    /// The repository has no `origin`: nothing was asked.
    NoOrigin,
    /// `origin` did not answer: no network, no access, or nothing within the deadline.
    Silent,
    /// What it answered.
    Answered(RemoteAnswer),
}

/// Asks the `origin` of the repository at `dir` what it has now, in one call that writes nothing here (decision 8 of
/// `docs/waves/2026-12-18-judge-fresh-state.md`: a listing asks, it never fetches).
fn ask_origin(dir: &Path, deadline: std::time::Duration) -> Asked {
    let has_origin =
        git_in(dir, &["remote"]).is_ok_and(|r| r.lines().any(|l| l.trim() == "origin"));
    if !has_origin {
        return Asked::NoOrigin;
    }
    let args = ["ls-remote", "--symref", "origin", "HEAD", "refs/heads/*"];
    let Ok(out) = git_remote(dir, &args, deadline) else {
        return Asked::Silent;
    };
    let mut answer = RemoteAnswer::default();
    for line in out.lines() {
        let Some((left, name)) = line.split_once('\t') else {
            continue;
        };
        if let Some(target) = left.strip_prefix("ref: ") {
            if name == "HEAD" {
                answer.default = target.strip_prefix("refs/heads/").map(str::to_owned);
            }
        } else if let Some(branch) = name.strip_prefix("refs/heads/") {
            answer.heads.push((branch.to_owned(), left.to_owned()));
        }
    }
    Asked::Answered(answer)
}

/// [`ask_origin`] for each repository of `paths`, [`crate::READERS`] at once: each question waits on its own remote
/// and none depends on another.
fn ask_origins(paths: &[PathBuf], deadline: std::time::Duration) -> Vec<(PathBuf, Asked)> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let next = AtomicUsize::new(0);
    let (tx, rx) = std::sync::mpsc::channel::<(usize, Asked)>();
    std::thread::scope(|s| {
        for _ in 0..crate::READERS.min(paths.len()) {
            let (tx, next) = (tx.clone(), &next);
            s.spawn(move || {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(p) = paths.get(i) else { break };
                    if tx.send((i, ask_origin(p, deadline))).is_err() {
                        break;
                    }
                }
            });
        }
        drop(tx);
        rx.into_iter()
            .map(|(i, asked)| (paths[i].clone(), asked))
            .collect()
    })
}

/// Whether the repository at `path` has any linked worktree record: only those are asked about their remote.
fn has_worktree_records(path: &Path) -> bool {
    let records = std::fs::read_dir(path.join(".git").join("worktrees"));
    records.is_ok_and(|mut d| d.next().is_some())
}

/// The repositories of `paths` a listing asks about their remote: a repository named with `--repo` always, and with
/// `all` only a main checkout that has a worktree record. The one rule for every question a listing puts to a
/// remote: what `origin` has now, and whether GitHub says it is archived.
fn remotes_to_ask(paths: &[PathBuf], all: bool) -> Vec<PathBuf> {
    paths
        .iter()
        .filter(|p| !all || (!p.join(".git").is_file() && has_worktree_records(p)))
        .cloned()
        .collect()
}

/// What a listing learned of one repository's remote: the repository, what its `origin` answered, and whether its
/// remote is archived.
type RemoteReply = (PathBuf, Asked, bool);

/// Puts both questions to the remotes [`remotes_to_ask`] picks from `paths`, [`crate::READERS`] repositories at once:
/// `origin` says what the remote has now, and `archived` says whether it is archived. `archived` is asked only of a
/// repository whose `origin` answered: one that did not answer gets its single line and nothing else.
fn ask_remotes<O, A>(paths: &[PathBuf], all: bool, origin: O, archived: A) -> Vec<RemoteReply>
where
    O: Fn(&Path) -> Asked + Sync,
    A: Fn(&Path) -> bool + Sync,
{
    use std::sync::atomic::{AtomicUsize, Ordering};
    let targets = remotes_to_ask(paths, all);
    let next = AtomicUsize::new(0);
    let (tx, rx) = std::sync::mpsc::channel::<(usize, Asked, bool)>();
    std::thread::scope(|s| {
        for _ in 0..crate::READERS.min(targets.len()) {
            let (tx, next, targets) = (tx.clone(), &next, &targets);
            let (origin, archived) = (&origin, &archived);
            s.spawn(move || {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(p) = targets.get(i) else { break };
                    let asked = origin(p.as_path());
                    let answered = matches!(asked, Asked::Answered(_));
                    let is_archived = answered && archived(p.as_path());
                    if tx.send((i, asked, is_archived)).is_err() {
                        break;
                    }
                }
            });
        }
        drop(tx);
        rx.into_iter()
            .map(|(i, asked, is_archived)| (targets[i].clone(), asked, is_archived))
            .collect()
    })
}

/// Whether GitHub says the `origin` of the repository at `dir` is archived, read through `source`
/// ([`project::remote::Source::meta`], as `janitor --remote` reads it). An `origin` that is not on github.com is not
/// asked, and a question that fails counts as not archived: nothing is said of it.
fn origin_archived(dir: &Path, source: &dyn project::remote::Source) -> bool {
    let Ok(url) = origin_url(dir) else {
        return false;
    };
    let Some(key) = domain::origin::normalize_origin(&url) else {
        return false;
    };
    if key.host != "github.com" {
        return false;
    }
    let name = format!("{}/{}", key.org, key.repo);
    source.meta(&name).is_ok_and(|m| m.archived)
}

/// What a listing says of one repository against what its remote has now.
#[derive(Debug, Clone, Default)]
struct RemoteFacts {
    /// The remote answered; when it did not, the other fields say nothing.
    answered: bool,
    /// GitHub says the remote is archived: it takes no push.
    archived: bool,
    /// This copy's `origin/<base>` is not the commit the remote has the base on.
    base_moved: bool,
    /// The remote's default branch, when it named one.
    default: Option<String>,
    /// The branches of the worktrees listed that this copy has under `refs/remotes/origin/` and the remote has not.
    gone: Vec<String>,
}

/// The [`RemoteFacts`] of `repo`, with base `base` and worktrees `list`, from what its remote answered and whether
/// that remote is `archived`; `None` for a repository with no `origin`.
fn remote_facts(
    repo: &git2::Repository,
    base: &str,
    list: &[worktree::Feature],
    asked: &Asked,
    archived: bool,
) -> Option<RemoteFacts> {
    let answer = match asked {
        Asked::NoOrigin => return None,
        Asked::Silent => return Some(RemoteFacts::default()),
        Asked::Answered(a) => a,
    };
    let here = |branch: &str| {
        repo.find_reference(&format!("refs/remotes/origin/{branch}"))
            .ok()
            .and_then(|r| r.target())
            .map(|o| o.to_string())
    };
    let base_moved = answer
        .tip(base)
        .is_some_and(|theirs| here(base).as_deref() != Some(theirs));
    let gone = list
        .iter()
        .filter_map(|f| f.branch.as_deref())
        .filter(|b| here(b).is_some() && answer.tip(b).is_none())
        .map(str::to_owned)
        .collect();
    Some(RemoteFacts {
        answered: true,
        archived,
        base_moved,
        default: answer.default.clone(),
        gone,
    })
}

/// What a listing writes on the row of a worktree whose branch was on `origin` and is not any more.
const GONE_MARK: &str = "su rama ya no está en origin";

/// What a listing says of a repository whose remote GitHub has archived (BUG-92).
const ARCHIVED_LINE: &str = "aviso: el remoto está archivado: no admite push";

/// The lines a listing adds under a repository whose base is `base`: its remote did not answer, its `origin/<base>`
/// is not the remote's tip, the remote's default branch is not this copy's base, or the remote is archived. Empty
/// when the copy is in step with a remote that takes a push.
fn remote_lines(facts: &RemoteFacts, base: &str) -> Vec<String> {
    if !facts.answered {
        return vec![
            "aviso: origin no contestó: el listado es de lo último que se trajo".to_owned(),
        ];
    }
    let mut lines = Vec::new();
    if facts.base_moved {
        lines.push(moved_line(base));
    }
    if let Some(d) = facts.default.as_deref().filter(|d| *d != base) {
        lines.push(format!(
            "aviso: la rama por defecto de origin es {d} y la base de esta copia es {base}"
        ));
    }
    if facts.archived {
        lines.push(ARCHIVED_LINE.to_owned());
    }
    lines
}

/// [`fetch_origin`] for a repository: the warning, if any, goes to stderr.
fn fetch_origin_warn(repo: &git2::Repository) {
    if let Some(dir) = repo.workdir()
        && let Some(w) = fetch_origin(dir)
    {
        eprintln!("{w}");
    }
}

/// The subjects of the commits of `branch` that `base` does not hold, oldest first.
fn subjects_ahead(repo: &git2::Repository, branch: &str, base: &str) -> Result<Vec<String>> {
    let tip = repo
        .find_branch(branch, git2::BranchType::Local)?
        .get()
        .peel_to_commit()?
        .id();
    let base_ref = if repo
        .find_reference(&format!("refs/remotes/origin/{base}"))
        .is_ok()
    {
        format!("refs/remotes/origin/{base}")
    } else {
        format!("refs/heads/{base}")
    };
    let mut walk = repo.revwalk()?;
    walk.push(tip)?;
    walk.hide_ref(&base_ref)?;
    walk.set_sorting(git2::Sort::TOPOLOGICAL | git2::Sort::REVERSE)?;
    let mut out = Vec::new();
    for oid in walk {
        let c = repo.find_commit(oid?)?;
        out.push(c.summary().unwrap_or("").to_owned());
    }
    Ok(out)
}

/// The worktree `--deliver` means by `name` and `kind`: among the folders ending in `_<name>` (or the older `-<name>`),
/// the one whose branch is `<kind>/<name>`. One of another kind is another feature, and is never delivered in its place
/// (BUG-199).
fn find_feature<'a>(
    all: &'a [worktree::Feature],
    name: &str,
    kind: &str,
) -> Option<&'a worktree::Feature> {
    let (new, old) = (format!("_{name}"), format!("-{name}"));
    let wanted = format!("{kind}/{name}");
    all.iter()
        .filter(|f| f.name == name || f.name.ends_with(&new) || f.name.ends_with(&old))
        .find(|f| f.branch.as_deref() == Some(wanted.as_str()))
}

/// The kind `--deliver` works with: the one given; else the kind of the branch of the worktree that answers to `name`
/// among `all`, so another session's branch of that name on origin changes nothing (BUG-152, decision 7); with no
/// such worktree, the kind of the branch this clone knows after its fetch ([`worktree::kind_for`]).
///
/// # Errors
/// Fails when no kind was given and several worktrees, or with none several branches, answer to the name.
fn deliver_kind(
    main: &git2::Repository,
    all: &[worktree::Feature],
    name: &str,
    kind: Option<&str>,
) -> Result<String> {
    if let Some(k) = kind {
        return Ok(k.to_owned());
    }
    let (new, old, tail) = (format!("_{name}"), format!("-{name}"), format!("/{name}"));
    let open: Vec<&str> = all
        .iter()
        .filter(|f| f.name == name || f.name.ends_with(&new) || f.name.ends_with(&old))
        .filter_map(|f| f.branch.as_deref().and_then(|b| b.strip_suffix(&tail)))
        .collect();
    match open.as_slice() {
        [] => Ok(worktree::kind_for(main, &project::slug(name))?.to_owned()),
        [one] => Ok((*one).to_owned()),
        many => bail!(
            "hay varios worktrees «{name}»: {}; elige uno con --kind",
            many.iter()
                .map(|k| format!("{k}/{name}"))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

/// `sounding feature <name> --deliver [--merge]`: the end of a feature in one command. The worktree must be clean and
/// its branch pushed (this never pushes). An open pull request of the branch is reused, else one is opened against the
/// base; with `merge` it is merged, the base checkout is brought up to date and indexed again; then what `--done`
/// does. A refused merge stops with the worktree untouched.
///
/// # Errors
/// The feature is not found, has uncommitted files or an unpushed branch, GitHub or git refuses a step that stops the
/// delivery, or the repository cannot be read.
pub fn deliver(
    home: Option<&Path>,
    repo: Option<&str>,
    name: &str,
    kind: Option<&str>,
    merge: bool,
    forge: &dyn Forge,
    idx: &mut index::Index,
) -> Result<String> {
    let path = resolve_repo(home, repo)?;
    let main = worktree::main_repository(&path)?;
    fetch_origin_warn(&main);
    let all = worktree::list(&main)?;
    let kind = deliver_kind(&main, &all, name, kind)?;
    let kind = kind.as_str();
    let Some(f) = find_feature(&all, name, kind) else {
        // `--done` removed the folder and kept the pushed branch while its pull request waits for review: the
        // delivery goes on from the remote (B-75)
        return deliver_without_worktree(home, &main, name, kind, merge, forge, idx);
    };
    let Some(branch) = f.branch.clone().filter(|_| !f.missing) else {
        bail!(
            "el worktree {} no tiene carpeta o rama que entregar",
            f.name
        );
    };
    match f.dirty {
        Some(0) => {}
        Some(n) => bail!(
            "{} tiene {n} archivos sin commit: confírmalos antes de entregar",
            f.path.display()
        ),
        None => bail!("no se pudo leer {}", f.path.display()),
    }
    let main_dir = main
        .workdir()
        .map(Path::to_path_buf)
        .context("el repositorio no tiene carpeta de trabajo")?;
    let tip = main
        .find_branch(&branch, git2::BranchType::Local)?
        .get()
        .peel_to_commit()?
        .id()
        .to_string();
    let base = worktree::base_branch(&main);
    check_ref("la rama", &branch)?;
    check_ref("la base", &base)?;
    let remote = git_remote(
        &main_dir,
        &["ls-remote", "origin", &format!("refs/heads/{branch}")],
        REMOTE_DEADLINE,
    )?;
    if remote.split_whitespace().next() != Some(tip.as_str()) {
        bail!(
            "la rama {branch} no está en origin con la misma punta: falta `git push -u origin {branch}`"
        );
    }
    let mut lines = Vec::new();
    // only a pull request whose head is in this repository: a fork's branch of the same name is someone else's
    let own = forge.open_prs(&branch)?.into_iter().find(|p| {
        !p.cross_repository
            && p.head_owner
                .as_deref()
                .is_some_and(|o| o.eq_ignore_ascii_case(forge.owner()))
    });
    let pr = if let Some(p) = own {
        lines.push(open_pr_line(&p, &base, merge)?);
        p.info
    } else {
        let subjects = subjects_ahead(&main, &branch, &base)?;
        let title = main
            .find_branch(&branch, git2::BranchType::Local)?
            .get()
            .peel_to_commit()?
            .summary()
            .unwrap_or(&branch)
            .to_owned();
        let p = forge.create_pr(&branch, &base, &title, &subjects.join("\n"))?;
        lines.push(format!("pull request: abierto contra {base}, {}", p.url));
        p
    };
    if merge {
        let method = forge.merge(pr.number).map_err(|e| {
            anyhow::anyhow!(
                "GitHub no fusionó {}: {e:#}; el worktree no se tocó",
                pr.url
            )
        })?;
        lines.push(format!("fusión: {} fusionado ({method})", pr.url));
        lines.push(update_base(&main, &main_dir, &base)?);
    }
    // the worktree ends first: judged while `origin/<branch>` still holds the tip, a branch the base holds only by
    // content (a squash) is deleted; once the remote branch is gone it would stay (BUG-109)
    // by its whole name: a folder of the same name and another kind is another feature's (BUG-200)
    let ended = worktree::done(&main, &f.name)?;
    if merge {
        lines.push(delete_remote_branch(&main_dir, &branch, &base));
    }
    let mut said = done_lines(&ended);
    if let Some(line) = held_line(&ended, name, &repo_arg(idx, home, &path)) {
        said.push_str(&line);
    }
    lines.push(format!("worktree: {said}"));
    if let Ok(label) = workstream_repo(home, &main) {
        close_workstream(
            idx,
            &label,
            kind,
            name,
            if merge { "merged" } else { "delivered" },
        );
    }
    if merge {
        lines.push(reindex(idx, &main_dir)?);
    }
    Ok(lines.join("\n"))
}

/// The line that names the open pull request `p` of a delivery into `base`, with its own base when that is another.
///
/// # Errors
/// With `merge`, `p` goes into another branch: merging it would not put the work in `base`, against which the delivery
/// then counts the branch (BUG-178).
fn open_pr_line(p: &OpenPr, base: &str, merge: bool) -> Result<String> {
    let line = format!("pull request: ya hay uno abierto, {}", p.info.url);
    if p.base_ref == base {
        return Ok(line);
    }
    if merge {
        bail!(
            "{} apunta a {}, no a {base}: no se fusionó nada",
            p.info.url,
            p.base_ref
        );
    }
    Ok(format!("{line} (contra {})", p.base_ref))
}

/// Ends the local branch `branch` of a delivery without a folder, once merged: the `--done` that removed the folder
/// kept it (BUG-178). `None` with no such branch. Never an error: the pull request is merged and the delivery goes on.
fn end_local_branch(main: &git2::Repository, branch: &str) -> Option<String> {
    let kept = |why: String| format!("rama local {branch} sin borrar: {why}");
    match main.find_branch(branch, git2::BranchType::Local) {
        Ok(_) => {}
        Err(e) if e.code() == git2::ErrorCode::NotFound => return None,
        Err(e) => return Some(kept(e.to_string())),
    }
    Some(match worktree::done_branch(main, branch, None) {
        Ok(done) => done
            .deleted_branch
            .map_or_else(|| done.kept.join("\n"), |b| format!("rama {b} borrada")),
        Err(e) => kept(e.to_string()),
    })
}

/// `--deliver` of a feature whose folder is gone and whose branch `<kind>/<name>` is on origin: its open pull request
/// is named and, with `merge`, merged; then the base checkout is brought up to date, the local branch is ended when
/// the base holds it, and the remote branch, now in the base, is deleted. Nothing is opened here: a branch with no pull
/// request is reopened with `sounding feature`.
fn deliver_without_worktree(
    home: Option<&Path>,
    main: &git2::Repository,
    name: &str,
    kind: &str,
    merge: bool,
    forge: &dyn Forge,
    idx: &mut index::Index,
) -> Result<String> {
    let branch = format!("{kind}/{name}");
    check_ref("la rama", &branch)?;
    let main_dir = main
        .workdir()
        .map(Path::to_path_buf)
        .context("el repositorio no tiene carpeta de trabajo")?;
    let remote = git_remote(
        &main_dir,
        &["ls-remote", "origin", &format!("refs/heads/{branch}")],
        REMOTE_DEADLINE,
    )?;
    if remote.trim().is_empty() {
        bail!("no hay un worktree «{name}» ni una rama {branch} en origin");
    }
    let own = forge.open_prs(&branch)?.into_iter().find(|p| {
        !p.cross_repository
            && p.head_owner
                .as_deref()
                .is_some_and(|o| o.eq_ignore_ascii_case(forge.owner()))
    });
    let Some(own) = own else {
        bail!(
            "la rama {branch} está en origin sin worktree y sin pull request abierto: ábrela de nuevo con `sounding feature {name} --kind {kind}`"
        );
    };
    let base = worktree::base_branch(main);
    check_ref("la base", &base)?;
    let mut lines = vec![
        format!("rama: {branch} en origin, sin worktree"),
        open_pr_line(&own, &base, merge)?,
    ];
    if !merge {
        return Ok(lines.join("\n"));
    }
    let pr = own.info;
    let method = forge
        .merge(pr.number)
        .map_err(|e| anyhow::anyhow!("GitHub no fusionó {}: {e:#}", pr.url))?;
    lines.push(format!("fusión: {} fusionado ({method})", pr.url));
    lines.push(update_base(main, &main_dir, &base)?);
    // judged before the remote branch goes: a squashed branch is deleted only while origin holds its tip (BUG-109)
    lines.extend(end_local_branch(main, &branch));
    lines.push(delete_remote_branch(&main_dir, &branch, &base));
    if let Ok(label) = workstream_repo(home, main) {
        close_workstream(idx, &label, kind, name, "merged");
    }
    lines.push(reindex(idx, &main_dir)?);
    Ok(lines.join("\n"))
}

/// What `remove-worktree` reads, before it removes anything, of the branch whose worktree it was asked to remove.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemovedBranch {
    pub branch: String,
    /// The base holds the branch's tip ([`worktree::Feature::merged`], what a listing calls «ya en la base»).
    pub in_base: bool,
    /// This copy has `refs/remotes/origin/<branch>`: the branch was pushed or fetched. A local fact, no remote is
    /// asked.
    pub on_origin: bool,
    /// The address of `origin`; `None` when the repository has none.
    pub origin: Option<String>,
    /// The `--repo` value a printed command names the repository with.
    pub repo: String,
}

/// The [`RemovedBranch`] of the worktree `name` of the repository at `main_dir`. Read before the removal: afterwards
/// the worktree is not listed and its local branch may be gone. `None` when there is no such worktree or it has no
/// branch.
#[must_use]
pub fn removed_branch(
    idx: &index::Index,
    home: Option<&Path>,
    main_dir: &Path,
    name: &str,
) -> Option<RemovedBranch> {
    let main = worktree::main_repository(main_dir).ok()?;
    let all = worktree::list(&main).ok()?;
    let feature = worktree::named(&all, name).ok()??.clone();
    let branch = feature.branch?;
    let tracking = main.find_reference(&format!("refs/remotes/origin/{branch}"));
    Some(RemovedBranch {
        branch,
        in_base: feature.merged,
        on_origin: tracking.is_ok(),
        origin: origin_url(main_dir).ok(),
        repo: repo_arg(idx, home, main_dir),
    })
}

/// The command that reopens `branch` in the repository `--repo` names `repo`: `<kind>/<name>` gives the name and its
/// `--kind`; a branch without a known kind is named whole and gets no `--kind`.
fn reopen_command(branch: &str, repo: &str) -> String {
    match branch.split_once('/') {
        Some((kind, name)) if worktree::KINDS.contains(&kind) => {
            format!("sounding feature {name} --repo {repo} --kind {kind}")
        }
        _ => format!("sounding feature {branch} --repo {repo}"),
    }
}

/// What `remove-worktree` says after it removed the worktree of `removed.branch` (BUG-81: six folders went whose
/// branches had no pull request, and nothing said so). A branch the base holds needs no pull request and an `origin`
/// that is not on github.com has none to ask about, and neither has a branch this copy has no `origin/<branch>` of
/// ([`RemovedBranch::on_origin`]): for those nothing is said and `forge` is never called. Otherwise
/// GitHub is asked for the open pull requests of that head in this repository: with one, nothing more; with none,
/// the line that names the command that reopens the branch; when GitHub cannot be asked, one `aviso` line. The
/// removal is done either way: these lines never change the command's exit code.
#[must_use]
pub fn lines_after_removal<'f>(
    removed: &RemovedBranch,
    forge: impl FnOnce() -> Result<Box<dyn Forge + 'f>>,
) -> Vec<String> {
    if removed.in_base {
        return Vec::new();
    }
    // a branch this copy never saw on origin was not pushed: there is no pull request to ask about
    if !removed.on_origin {
        return Vec::new();
    }
    let on_github = removed
        .origin
        .as_deref()
        .and_then(domain::origin::normalize_origin)
        .is_some_and(|k| k.host == "github.com");
    if !on_github {
        return Vec::new();
    }
    let branch = removed.branch.as_str();
    let has_own = |github: Box<dyn Forge + 'f>| -> Result<bool> {
        Ok(github.open_prs(branch)?.iter().any(|p| {
            !p.cross_repository
                && p.head_owner
                    .as_deref()
                    .is_some_and(|o| o.eq_ignore_ascii_case(github.owner()))
        }))
    };
    match forge().and_then(has_own) {
        Ok(true) => Vec::new(),
        Ok(false) => vec![format!(
            "sin pull request: {branch} está en origin y no en la base: `{}` la reabre",
            reopen_command(branch, &removed.repo)
        )],
        Err(e) => vec![format!(
            "aviso: no se pudo preguntar a GitHub por un pull request de {branch}: {e:#}"
        )],
    }
}

/// Deletes the merged branch on origin; a refusal is said in one line, with the reference and git's reason, and does
/// not fail the delivery (BUG-157, BUG-178). A deletion that fails for a branch `origin` no longer lists (GitHub
/// deletes it on merge when the repository says so) is said as already gone.
fn delete_remote_branch(main_dir: &Path, branch: &str, base: &str) -> String {
    let args = ["push", "origin", "--delete", branch];
    let Err(e) = git_remote(main_dir, &args, REMOTE_DEADLINE) else {
        return format!("rama: {branch} borrada en origin, ya está en {base}");
    };
    let full = format!("refs/heads/{branch}");
    let listed = git_remote(main_dir, &["ls-remote", "origin", &full], REMOTE_DEADLINE);
    if listed.is_ok_and(|l| l.trim().is_empty()) {
        return format!("rama: {branch} ya no estaba en origin");
    }
    let reason = git_reason(&format!("git {}", args.join(" ")), &format!("{e:#}"));
    format!("rama: {branch} se queda en origin, no se pudo borrar {full}: {reason}")
}

/// One line of why git failed, from the error text of [`git_remote`] for the call it names `what`: that prefix is
/// dropped (it shares its line with the first line git wrote), then the reason is, in this order, what the remote said
/// (the `remote:` lines, joined), else git's first `error:` line that is not «failed to push some refs», else the
/// line of the refused reference, else the whole text on one line.
fn git_reason(what: &str, text: &str) -> String {
    let said = text
        .strip_prefix(what)
        .and_then(|rest| rest.strip_prefix(": "))
        .unwrap_or(text);
    let lines: Vec<&str> = said
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let remote: Vec<&str> = lines
        .iter()
        .filter_map(|l| l.strip_prefix("remote:"))
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    if !remote.is_empty() {
        return remote.join(" ");
    }
    lines
        .iter()
        .find(|l| l.starts_with("error:") && !l.contains("failed to push some refs"))
        .or_else(|| {
            lines
                .iter()
                .find(|l| l.contains("[rejected]") || l.contains("[remote rejected]"))
        })
        .map_or_else(|| lines.join(" "), |l| (*l).to_owned())
}

/// Brings the base checkout up to date after a merge; says what it did. `origin/<base>` is fetched first whatever
/// state the checkout is in, so that what follows counts a branch against what the merge left (BUG-178); the checkout
/// itself moves only when it is clean and on the base. A fetch that fails is an `aviso:` line before the rest.
fn update_base(main: &git2::Repository, main_dir: &Path, base: &str) -> Result<String> {
    let remote_base = format!("refs/remotes/origin/{base}");
    // not forced and without --prune: `origin/<branch>` stays, which the judging of a squashed branch needs
    let args = [
        "fetch",
        "origin",
        &format!("refs/heads/{base}:{remote_base}"),
    ];
    let warning = git_remote(main_dir, &args, REMOTE_DEADLINE).err().map(|e| {
        let reason = git_reason(&format!("git {}", args.join(" ")), &format!("{e:#}"));
        format!("aviso: no se pudo traer origin/{base}: {reason}")
    });
    let fetched = warning.is_none();
    let with_warning = |said: String| match &warning {
        Some(w) => format!("{w}\n{said}"),
        None => said,
    };
    let changes = worktree::uncommitted_paths(main);
    let clean = changes.as_ref().is_ok_and(Vec::is_empty);
    let on_base = main
        .head()
        .ok()
        .and_then(|h| h.shorthand().map(str::to_owned))
        .as_deref()
        == Some(base);
    if main.find_branch(base, git2::BranchType::Local).is_err() {
        // BUG-163: the base may be on origin only; there is then no local branch to bring up to date
        return Ok(with_warning(format!(
            "checkout base: se salta, no hay rama local {base} (la base está solo en origin)"
        )));
    }
    let said = if !(clean && on_base) {
        // BUG-143: which file, and an unreadable state (BUG-146) is not called uncommitted work
        let why = match changes.as_deref() {
            Err(e) => format!("no se pudo leer su estado: {e}"),
            Ok([]) => format!("no está en {base}"),
            Ok([first]) => format!("tiene cambios sin commit: {first}"),
            Ok([first, rest @ ..]) => {
                format!("tiene cambios sin commit: {first} (y {} más)", rest.len())
            }
        };
        format!("checkout base: se salta, {why}")
    } else if fetched {
        let step = git_in(main_dir, &["merge", "--ff-only", &remote_base])
            .and_then(|_| git_in(main_dir, &["submodule", "update", "--init"]));
        match step {
            Ok(_) => format!("checkout base: {base} al día con origin y submódulos listos"),
            Err(e) => format!("checkout base: no se pudo poner al día: {e:#}"),
        }
    } else {
        // an `origin/<base>` that could not be read again may be the one before the merge: nothing is brought from it
        "checkout base: no se pudo poner al día: no se pudo traer origin".to_owned()
    };
    Ok(with_warning(said))
}

/// Reads the base checkout into the index again after a merge; says whether it could.
fn reindex(idx: &mut index::Index, main_dir: &Path) -> Result<String> {
    let mut seen = crate::ScanOutcome::default();
    crate::store_read(
        idx,
        main_dir,
        &crate::read_repo(main_dir, git::ScanLimits::default()),
        &mut seen,
    )?;
    Ok(if seen.indexed > 0 {
        "índice: checkout base leído de nuevo".to_owned()
    } else {
        "índice: el checkout base no se pudo leer".to_owned()
    })
}

/// One pull request as `sounding land` reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LandRow {
    pub repo: String,
    pub number: u64,
    pub url: String,
    pub title: String,
    pub verdict: Verdict,
    /// `Some(true)` merged, `Some(false)` GitHub refused, `None` not attempted (no `--apply`, or left).
    pub merged: Option<bool>,
    /// GitHub's reason when it refused.
    pub error: Option<String>,
}

/// What `sounding land` did in one repository: a row per open pull request, and the lines about the base checkout
/// and the sweep that followed the merges.
#[derive(Debug, Default)]
pub struct LandRepo {
    pub rows: Vec<LandRow>,
    pub notes: Vec<String>,
}

/// Whether `head` is an ancestor of `origin/<base>` in the clone at `dir`; a head the clone does not have, or any
/// failure to ask git, is `false`.
fn head_in_base(dir: &Path, head: &str, base: &str) -> bool {
    if head.is_empty() || head.starts_with('-') || check_ref("la base", base).is_err() {
        return false;
    }
    git_in(
        dir,
        &[
            "merge-base",
            "--is-ancestor",
            head,
            &format!("refs/remotes/origin/{base}"),
        ],
    )
    .is_ok()
}

/// `sounding land` in one repository (`main` is its main checkout): the open pull requests are read through `forge`,
/// each is judged by [`land_verdict`] against the default branch GitHub reports, and with `apply` the ones to merge are
/// merged without marking any draft ready; a merge GitHub refuses is recorded with its reason and the next one goes
/// on. After the merges the base checkout is brought up to date and the janitor sweeps the branches the base holds and
/// the finished worktrees. A remote branch is never deleted and an unmerged branch never swept.
///
/// # Errors
/// GitHub could not be asked for the default branch or the pull requests.
/// The open pull requests, read again while GitHub has not yet computed whether one can be merged: GitHub computes it
/// only when asked, so the first reading of a repository nobody looked at answers `UNKNOWN` (seen 2026-12-16 on
/// inovacc-shared/specs: 15 of 56 pull requests). At most `tries` readings, `pause` apart; what is still unknown after
/// them is judged unknown.
fn settled_pull_requests(
    forge: &dyn Forge,
    tries: u32,
    pause: std::time::Duration,
) -> Result<Vec<PrState>> {
    let mut prs = forge.open_pull_requests()?;
    for _ in 1..tries {
        if !prs.iter().any(|p| p.mergeable == Mergeable::Unknown) {
            break;
        }
        std::thread::sleep(pause);
        prs = forge.open_pull_requests()?;
    }
    Ok(prs)
}

pub fn land_one(
    label: &str,
    main: &git2::Repository,
    forge: &dyn Forge,
    apply: bool,
    skip: &[u64],
) -> Result<LandRepo> {
    let main_dir = main
        .workdir()
        .map(Path::to_path_buf)
        .context("el repositorio no tiene carpeta de trabajo")?;
    // whether a head is already in the base is read from origin/<base>: a stale one could let a pull request be merged
    // again, so a repository that cannot be fetched is not judged
    if let Some(w) = fetch_origin(&main_dir) {
        bail!("{w}: no se juzga con un origin/<base> que puede estar atrasado");
    }
    let base = forge.default_branch()?;
    check_ref("la base", &base)?;
    let mut out = LandRepo::default();
    for pr in settled_pull_requests(forge, 4, std::time::Duration::from_secs(4))? {
        let verdict = land_verdict(
            &pr,
            &base,
            head_in_base(&main_dir, &pr.head_oid, &base),
            skip,
        );
        let (mut merged, mut error) = (None, None);
        if apply && verdict == Verdict::Merge {
            match forge.merge_ready(pr.number) {
                Ok(_) => merged = Some(true),
                Err(e) => {
                    merged = Some(false);
                    error = Some(format!("{e:#}"));
                }
            }
        }
        out.rows.push(LandRow {
            repo: label.to_owned(),
            number: pr.number,
            url: pr.url,
            title: pr.title,
            verdict,
            merged,
            error,
        });
    }
    if apply {
        if out.rows.iter().any(|r| r.merged == Some(true)) {
            out.notes.push(update_base(main, &main_dir, &base)?);
        }
        // the janitor's own sweep: the branches the base holds and the finished worktrees; never a remote branch,
        // never a branch the base does not hold
        let sweep = JanitorOpts {
            sweep: true,
            worktrees: true,
            stale_days: 90,
            ..JanitorOpts::default()
        };
        match janitor(None, &[main_dir.to_string_lossy().into_owned()], &sweep) {
            Ok(a) => {
                let text = a.out.trim();
                if !text.is_empty() {
                    out.notes.push(text.to_owned());
                }
                if let Some(e) = a.failure {
                    out.notes.push(format!("limpieza: {e:#}"));
                }
            }
            Err(e) => out.notes.push(format!("limpieza: {e:#}")),
        }
    }
    Ok(out)
}

/// What `sounding land` was asked.
#[derive(Debug, Clone, Default)]
pub struct LandOpts {
    pub all: bool,
    pub apply: bool,
    pub skip: Vec<u64>,
    pub json: bool,
}

/// What one `sounding land` call answers.
#[derive(Debug)]
pub struct LandAnswer {
    /// The text or JSON to print.
    pub out: String,
    /// With exactly one repository, the failure that ends the call with a non-zero exit code after the answer is
    /// printed.
    pub failure: Option<anyhow::Error>,
}

/// One row as the `--json` array holds it.
fn land_row_json(r: &LandRow) -> serde_json::Value {
    let (verdict, reason) = match &r.verdict {
        Verdict::Merge => ("merge", None),
        Verdict::Skip(why) => ("skip", Some(why.as_str())),
    };
    serde_json::json!({
        "repo": r.repo,
        "number": r.number,
        "url": r.url,
        "title": r.title,
        "verdict": verdict,
        "reason": reason,
        "merged": r.merged,
        "error": r.error,
    })
}

/// `sounding land`: [`land_one`] in the repository `repos` names (the current folder's when empty), or with `all` in
/// every repository under the home. A repository that fails is printed and the next one goes on. `forge_for` makes the
/// [`Forge`] of a repository from its main checkout's folder.
///
/// # Errors
/// Fails, before any repository is touched, when a name in `repos` resolves to no folder or `all` has no home.
pub fn land(
    home: Option<&Path>,
    repos: &[String],
    opts: &LandOpts,
    forge_for: &dyn Fn(&Path) -> Result<Box<dyn Forge>>,
    emit: &mut dyn FnMut(&str),
) -> Result<LandAnswer> {
    let paths: Vec<PathBuf> = if opts.all {
        let home =
            home.context("--all necesita tu carpeta de proyectos (sounding projects --set-home)")?;
        project::orgs(home)
            .into_iter()
            .flat_map(|o| o.repos)
            .map(|r| r.path)
            .collect()
    } else if repos.is_empty() {
        vec![resolve_repo(home, None)?]
    } else {
        let mut v = Vec::new();
        for r in repos {
            let p = resolve_repo(home, Some(r))?;
            if !v.contains(&p) {
                v.push(p);
            }
        }
        v
    };
    let many = paths.len() > 1;
    let mut rows: Vec<LandRow> = Vec::new();
    let mut failures: Vec<anyhow::Error> = Vec::new();
    // each line is said as soon as it is known (BUG-164: a ten-minute --all printed everything at its end); with --json
    // the text goes to stderr so that stdout holds only the array, and the rows go into that array
    let json = opts.json;
    let mut say = |row: bool, l: &str| {
        if !json {
            emit(l);
        } else if !row {
            eprintln!("{l}");
        }
    };
    let mut skipped = 0usize;
    for p in &paths {
        // Err(reason): with --all, a clone whose origin is not on GitHub has no pull requests to land (BUG-165)
        let step = || -> Result<std::result::Result<(String, LandRepo), String>> {
            let main = worktree::main_repository(p)?;
            let label = workstream_repo(home, &main)?;
            if opts.all {
                let origin = main
                    .find_remote("origin")
                    .ok()
                    .and_then(|r| r.url().map(str::to_owned));
                match origin {
                    None => return Ok(Err(format!("se salta {label}: no tiene origin"))),
                    // the host as the origin parser reads it (https and scp-like ssh), never a substring of the URL
                    Some(u)
                        if domain::origin::normalize_origin(&u)
                            .is_none_or(|k| k.host != "github.com") =>
                    {
                        return Ok(Err(format!(
                            "se salta {label}: su origin no está en GitHub ({u})"
                        )));
                    }
                    Some(_) => {}
                }
            }
            let forge = forge_for(p)?;
            let done = land_one(&label, &main, forge.as_ref(), opts.apply, &opts.skip)?;
            Ok(Ok((label, done)))
        };
        match step() {
            Ok(Err(why)) => {
                skipped += 1;
                say(false, &why);
            }
            Ok(Ok((label, done))) => {
                for r in &done.rows {
                    say(true, &land_line(r, many));
                }
                if !done.rows.is_empty() || !done.notes.is_empty() {
                    let to_merge = done
                        .rows
                        .iter()
                        .filter(|r| r.verdict == Verdict::Merge)
                        .count();
                    let merged = done.rows.iter().filter(|r| r.merged == Some(true)).count();
                    say(
                        false,
                        &format!(
                            "{label}: {to_merge} para fusionar, {} que se dejan{}",
                            done.rows.len() - to_merge,
                            if opts.apply {
                                format!(", {merged} fusionados")
                            } else {
                                String::new()
                            }
                        ),
                    );
                }
                for n in &done.notes {
                    say(false, n);
                }
                rows.extend(done.rows);
            }
            Err(e) => {
                say(false, &format!("error en {}: {e:#}", p.display()));
                failures.push(e);
            }
        }
    }
    if skipped > 0 {
        say(
            false,
            &format!("{skipped} repositorios sin origin en GitHub se saltaron"),
        );
    }
    if !opts.apply && rows.iter().any(|r| r.verdict == Verdict::Merge) {
        say(
            false,
            "sin --apply no se fusionó nada: --apply fusiona los que dicen «fusionar»",
        );
    }
    // with --all a failing repository does not stop the others, but the exit code still says that one failed
    let failure = if many {
        (!failures.is_empty()).then(|| anyhow::anyhow!("{} repositorios fallaron", failures.len()))
    } else {
        failures.pop()
    };
    let out = if json {
        serde_json::to_string_pretty(&rows.iter().map(land_row_json).collect::<Vec<_>>())?
    } else {
        String::new()
    };
    Ok(LandAnswer { out, failure })
}

/// One line of the listing: `fusionar  #<n> <title>` or `deja     #<n> <title>: <reason>`, with the repository in
/// front when several are read; a merge that GitHub refused says why.
fn land_line(r: &LandRow, with_repo: bool) -> String {
    let repo = if with_repo {
        format!("{} ", r.repo)
    } else {
        String::new()
    };
    match (&r.verdict, r.merged, &r.error) {
        (Verdict::Skip(why), _, _) => format!("deja     {repo}#{} {}: {why}", r.number, r.title),
        (Verdict::Merge, Some(true), _) => format!("fusionado {repo}#{} {}", r.number, r.title),
        (Verdict::Merge, Some(false), e) => format!(
            "rechazado {repo}#{} {}: {}",
            r.number,
            r.title,
            e.as_deref().unwrap_or("GitHub no lo fusionó")
        ),
        (Verdict::Merge, None, _) => format!("fusionar  {repo}#{} {}", r.number, r.title),
    }
}

/// `sounding worktrees`.
///
/// # Errors
/// Fails when the repository cannot be found or read.
pub fn worktrees(
    home: Option<&Path>,
    repo: Option<&str>,
    all: bool,
    finish: bool,
    json: bool,
) -> Result<String> {
    if all || finish {
        return worktrees_of_many(home, repo, all, finish, json);
    }
    let path = resolve_repo(home, repo)?;
    let repo = worktree::main_repository(&path)?;
    let list = worktree::list(&repo)?;
    if json {
        return Ok(serde_json::to_string_pretty(&list)?);
    }
    let base = worktree::base_branch(&repo);
    // decision 8: the listing asks the remote what it has now and writes no reference. A repository named with
    // `--repo` is asked whether or not it has a worktree (BUG-92: an archived remote is said of one with none)
    let facts = ask_remotes(
        std::slice::from_ref(&path),
        false,
        |p| ask_origin(p, LISTING_DEADLINE),
        |p| origin_archived(p, &GhWithin(LISTING_DEADLINE)),
    )
    .first()
    .and_then(|(_, asked, archived)| remote_facts(&repo, &base, &list, asked, *archived));
    let no_gone = Vec::new();
    let gone = facts.as_ref().map_or(&no_gone, |r| &r.gone);
    let mut out = format!(
        "{}  (base {base})\n",
        repo.workdir().unwrap_or_else(|| repo.path()).display()
    );
    for l in base_checkout_lines(&path) {
        out.push_str(&format!("  {l}\n"));
    }
    for l in facts.iter().flat_map(|r| remote_lines(r, &base)) {
        out.push_str(&format!("  {l}\n"));
    }
    let mut undecided = false;
    for f in &list {
        let is_gone = f.branch.as_ref().is_some_and(|b| gone.contains(b));
        // what is here cannot show a branch gone from origin merged: only a fetch decides it
        undecided |= is_gone && !f.merged;
        let state = if f.missing {
            "carpeta borrada".to_owned()
        } else if f.leftover {
            "carpeta vacía".to_owned()
        } else {
            match f.dirty {
                Some(0) => "limpio".to_owned(),
                Some(n) => format!("{n} sin commit"),
                None => "no se pudo leer".to_owned(),
            }
        };
        let mut note = if f.merged {
            "ya en la base".to_owned()
        } else {
            format!("{} commits por delante", f.ahead)
        };
        if is_gone {
            note.push_str(&format!(", {GONE_MARK}"));
        }
        out.push_str(&format!(
            "  {:<44} {:<32} {:<12} {:<16} {}\n",
            f.name,
            f.branch.as_deref().unwrap_or("-"),
            f.state(),
            state,
            note
        ));
    }
    if undecided {
        out.push_str(&format!(
            "  sounding worktrees --finish --repo {} lo trae y lo decide\n",
            repo_label(home, &path)
        ));
    }
    if list.is_empty() {
        out.push_str("  (ningún worktree)\n");
    }
    Ok(out)
}

/// One line of the worktree listing: state, name, branch and, when there is one, a note.
fn row(state: &str, name: &str, branch: &str, note: &str) -> String {
    format!("  {state:<12} {name:<44} {branch:<34} {note}")
        .trim_end()
        .to_owned()
        + "\n"
}

/// How a repository is named in the listing: `<org>/<repo>` under the home, else its folder.
fn repo_label(home: Option<&Path>, repo: &Path) -> String {
    home.and_then(|h| repo.strip_prefix(h).ok())
        .unwrap_or(repo)
        .display()
        .to_string()
        .replace('\\', "/")
}

/// The worktree's folder name and its branch, from what a removal is logged as (`<branch>@<folder>`, or the record's
/// name alone for a record with no folder).
fn removed_parts(what: &str) -> (String, String) {
    match what.rsplit_once('@') {
        Some((branch, path)) => (
            path.rsplit(['/', '\\']).next().unwrap_or(path).to_owned(),
            branch.to_owned(),
        ),
        None => (what.to_owned(), "(sin carpeta)".to_owned()),
    }
}

/// A refusal's reason without the folder it repeats and without its closing «el worktree se queda».
fn short_reason(reason: &str, path: &Path) -> String {
    let r = reason.replace(&format!("{} ", path.display()), "");
    r.trim_end_matches(": el worktree se queda")
        .trim_start_matches("tiene ")
        .to_owned()
}

/// `sounding worktrees --all` and `--finish`: every worktree of the repositories named (one, or all under the home)
/// with its state; with `finish`, the finished ones and the records without a folder are removed first and each act
/// and refusal is named.
fn worktrees_of_many(
    home: Option<&Path>,
    repo: Option<&str>,
    all: bool,
    finish: bool,
    json: bool,
) -> Result<String> {
    let paths: Vec<PathBuf> = if all {
        let home =
            home.context("--all necesita tu carpeta de proyectos (sounding projects --set-home)")?;
        project::orgs(home)
            .into_iter()
            .flat_map(|o| o.repos)
            .map(|r| r.path)
            .collect()
    } else {
        vec![resolve_repo(home, repo)?]
    };
    let now = now();
    // decision 8: a listing asks each remote what it has now and writes no reference; only repositories with a
    // worktree record are asked, several at once. `--finish` has just fetched: it reads what the fetch brought.
    // The same repositories are asked whether their remote is archived ([`ask_remotes`]).
    let asked = if finish {
        Vec::new()
    } else {
        ask_remotes(
            &paths,
            all,
            |p| ask_origin(p, LISTING_DEADLINE),
            |p| origin_archived(p, &GhWithin(LISTING_DEADLINE)),
        )
    };
    let no_gone = Vec::new();
    let mut remotes: Vec<serde_json::Value> = Vec::new();
    let mut out = String::new();
    let mut rows: Vec<serde_json::Value> = Vec::new();
    let (mut open, mut finished, mut missing, mut removed, mut refused) = (0, 0, 0, 0, 0);
    let mut leftover = 0;
    for p in &paths {
        // a linked worktree that sits among the repositories is its repository's, listed there
        if p.join(".git").is_file() {
            continue;
        }
        let mut acts = janitor::Acts::default();
        if finish && let Some(w) = fetch_origin(p) {
            eprintln!("{w}");
        }
        if finish {
            match janitor::finish(p, now) {
                Ok(a) => acts = a,
                Err(e) => out.push_str(&format!("{}: {e}\n", p.display())),
            }
        }
        let Ok(main) = worktree::main_repository(p) else {
            continue;
        };
        let Ok(list) = worktree::list(&main) else {
            continue;
        };
        if list.is_empty() && acts.is_empty() {
            continue;
        }
        removed += acts.done.len();
        refused += acts.refused.len();
        out.push_str(&format!("{}\n", repo_label(home, p)));
        for l in base_checkout_lines(p) {
            out.push_str(&format!("  {l}\n"));
        }
        let base = worktree::base_branch(&main);
        let facts = asked
            .iter()
            .find(|(q, _, _)| q == p)
            .and_then(|(_, a, archived)| remote_facts(&main, &base, &list, a, *archived));
        if let Some(r) = &facts {
            for l in remote_lines(r, &base) {
                out.push_str(&format!("  {l}\n"));
            }
            remotes.push(serde_json::json!({
                "repo": p, "answered": r.answered, "base_moved": r.base_moved,
                "default": r.default, "gone": r.gone, "archived": r.archived,
            }));
        }
        let gone = facts.as_ref().map_or(&no_gone, |r| &r.gone);
        for a in &acts.done {
            let (name, branch) = removed_parts(&a.what);
            let branch = if a.class == "resto-vacio" {
                "(resto vacío: carpeta y registro quitados)".to_owned()
            } else {
                branch
            };
            out.push_str(&row("quitado", &name, &branch, ""));
        }
        for f in &list {
            match f.state() {
                "abierto" => open += 1,
                "terminado" => finished += 1,
                "resto vacío" => leftover += 1,
                _ => missing += 1,
            }
            // a finished one that stayed is named once, with why
            let why = acts
                .refused
                .iter()
                .find(|r| r.what.starts_with(&format!("worktree {} (", f.name)))
                .map(|r| short_reason(&r.reason, &f.path));
            let is_gone = f.branch.as_ref().is_some_and(|b| gone.contains(b));
            let note = match (&why, is_gone) {
                (Some(w), true) => format!("{w}; {GONE_MARK}"),
                (Some(w), false) => w.clone(),
                (None, true) => GONE_MARK.to_owned(),
                (None, false) => String::new(),
            };
            out.push_str(&row(
                if why.is_some() { "se queda" } else { f.state() },
                &f.name,
                f.branch
                    .as_deref()
                    .filter(|b| *b != "HEAD")
                    .unwrap_or("(sin rama)"),
                &note,
            ));
            rows.push(serde_json::json!({
                "repo": p, "name": f.name, "path": f.path, "branch": f.branch, "state": f.state(),
                "kept": why,
            }));
        }
    }
    if json {
        return Ok(serde_json::to_string_pretty(&serde_json::json!({
            "worktrees": rows, "open": open, "finished": finished, "missing": missing,
            "leftover": leftover, "removed": removed, "refused": refused,
            "remote": remotes,
        }))?);
    }
    let total = open + finished + missing;
    // an empty leftover is no worktree: it is named apart and never counted as open
    let rest = if leftover > 0 {
        format!(", {leftover} restos vacíos (no cuentan)")
    } else {
        String::new()
    };
    let head = if finish {
        format!(
            "quitados: {removed}    se quedan con motivo: {refused}\nahora hay {total}: {open} abiertos, {finished} terminados, {missing} sin carpeta{rest}\n\n"
        )
    } else {
        format!(
            "{total} worktrees: {open} abiertos, {finished} terminados, {missing} sin carpeta{rest}{}\n\n",
            if finished + missing + leftover > 0 {
                " («sounding worktrees --all --finish» quita los terminados, los registros sin carpeta y los restos vacíos)"
            } else {
                ""
            }
        )
    };
    Ok(format!("{head}{out}").trim_end().to_owned())
}

pub(crate) fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0))
}

fn render(j: &Janitor, now: i64, detail: bool) -> String {
    let days = |t: i64| (now - t) / 86_400;
    let base = if j.base_source.is_trunk() {
        j.base.clone()
    } else {
        format!("{} (rama actual, sin troncal)", j.base)
    };
    let mut out = format!(
        "{}  base {}  ramas {}  (copias {})  worktrees {}  →  {} a tener en cuenta\n",
        j.repo.display(),
        base,
        j.branches,
        j.copies,
        j.worktrees,
        j.blast_radius()
    );
    if !detail {
        return out;
    }
    let mut section = |title: &str, v: &[janitor::BranchNote]| {
        if v.is_empty() {
            return;
        }
        out.push_str(&format!("  {title} ({}):\n", v.len()));
        for n in v.iter().take(40) {
            out.push_str(&format!(
                "    {:<48} hace {} días{}\n",
                n.name,
                days(n.last_commit),
                if n.ahead > 0 {
                    format!(", {} commits por delante", n.ahead)
                } else {
                    String::new()
                }
            ));
        }
        if v.len() > 40 {
            out.push_str(&format!("    … y {} más\n", v.len() - 40));
        }
    };
    section("ya en la base, se pueden borrar sin perder nada", &j.merged);
    section("respaldadas en su remoto, se recrean desde él", &j.pushed);
    section("su rama remota ya no existe", &j.gone);
    section("sin tocar hace tiempo y no están en la base", &j.stale);
    section("recientes, ni integradas ni respaldadas", &j.recent);
    if !j.in_use.is_empty() {
        out.push_str(&format!("  en uso por un worktree ({}):\n", j.in_use.len()));
        for (n, why) in j.in_use.iter().take(40) {
            out.push_str(&format!(
                "    {:<48} hace {} días, {why}\n",
                n.name,
                days(n.last_commit)
            ));
        }
        if j.in_use.len() > 40 {
            out.push_str(&format!("    … y {} más\n", j.in_use.len() - 40));
        }
    }
    if !j.broken_worktrees.is_empty() {
        out.push_str(&format!(
            "  registros de worktree sin gitdir ({}): {}\n",
            j.broken_worktrees.len(),
            j.broken_worktrees.join(", ")
        ));
    }
    if !j.unreadable_worktrees.is_empty() {
        out.push_str(&format!(
            "  worktrees que no se pueden leer, no se borra ninguna rama ({}): {}\n",
            j.unreadable_worktrees.len(),
            j.unreadable_worktrees.join(", ")
        ));
    }
    if !j.missing_worktrees.is_empty() {
        out.push_str(&format!(
            "  worktrees cuya carpeta ya no existe ({}): {}\n",
            j.missing_worktrees.len(),
            j.missing_worktrees.join(", ")
        ));
    }
    if !j.leftover_worktrees.is_empty() {
        out.push_str(&format!(
            "  restos vacíos de una baja a medias, no cuentan como worktrees ({}): {}\n",
            j.leftover_worktrees.len(),
            j.leftover_worktrees.join(", ")
        ));
    }
    out
}

/// What one `sounding janitor` call was asked to do.
#[derive(Debug, Clone, Default)]
#[allow(clippy::struct_excessive_bools)]
pub struct JanitorOpts {
    pub all: bool,
    pub stale_days: i64,
    pub sweep: bool,
    pub what: janitor::SweepClasses,
    pub rename_master: bool,
    /// Make `main` at the tip of this branch where no local `main` exists.
    pub trunk: Option<String>,
    pub sync_main: bool,
    pub adopt: bool,
    pub worktrees: bool,
    /// Local branches to delete whatever their class.
    pub branches: Vec<String>,
    pub json: bool,
}

/// The acts of `repo` in `v`, added when it is not there yet.
fn acts_of<'a>(v: &'a mut Vec<(PathBuf, janitor::Acts)>, repo: &Path) -> &'a mut janitor::Acts {
    if let Some(i) = v.iter().position(|(p, _)| p == repo) {
        return &mut v[i].1;
    }
    v.push((repo.to_path_buf(), janitor::Acts::default()));
    &mut v.last_mut().expect("just pushed").1
}

/// What one `sounding janitor` call answers.
#[derive(Debug)]
pub struct JanitorAnswer {
    /// The text or JSON to print: what the call read, did and refused, and every error by repository.
    pub out: String,
    /// The failure that ends the call with a non-zero exit code although it has an answer: with exactly one
    /// repository, the sweep that could not read the repository or its base. It is also in the errors of `out`,
    /// beside what the call had already done in that repository.
    pub failure: Option<anyhow::Error>,
}

/// `sounding janitor`: the repositories `repos` (several allowed), or with `all` every repository under the home, most
/// branches first. In order: `rename_master` (`master` becomes `main` where it can), `trunk`, `sync_main`, `adopt`;
/// then the reading; with `sweep`, `worktrees` removes the finished linked worktrees, the branches named in `branches`
/// are deleted, and the branches the base holds and those of the classes in `what` go with the worktree records that
/// point nowhere. Every refusal is reported with its reason and never stops the other repositories: with several
/// `repos` as with `all`, a repository that cannot be read, or whose act or sweep fails, is named in the errors of the
/// answer and the next one goes on. With exactly one repository a sweep that fails is named in the errors the same
/// way, beside what the call already did there (acts, worktrees removed, named deletions), and is returned in
/// [`JanitorAnswer::failure`] as well, so the caller prints the answer and still ends with a non-zero exit code.
///
/// # Errors
/// Fails, before any repository is touched, when a name in `repos` resolves to no folder, `all` has no home, or
/// `trunk` / `branches` are not given with exactly one repository.
pub fn janitor(home: Option<&Path>, repos: &[String], opts: &JanitorOpts) -> Result<JanitorAnswer> {
    let JanitorOpts {
        all,
        stale_days,
        sweep,
        what,
        rename_master,
        trunk,
        sync_main,
        adopt,
        worktrees,
        branches,
        json,
    } = opts;
    let (all, stale_days, sweep, what, json) = (*all, *stale_days, *sweep, *what, *json);
    if (trunk.is_some() || !branches.is_empty()) && (all || repos.len() != 1) {
        bail!("--trunk y --branch piden exactamente un --repo (y no --all)");
    }
    // refused before anything is read or changed: without a sweep no branch goes, so there is nothing to archive
    if what.archive && !sweep {
        bail!(
            "--archive pide --sweep: guarda como etiqueta archive/<rama> lo que --sweep va a borrar; sin --sweep no se lee ni se cambia nada"
        );
    }
    let now = now();
    let paths: Vec<PathBuf> = if all {
        let home =
            home.context("--all necesita tu carpeta de proyectos (sounding projects --set-home)")?;
        project::orgs(home)
            .into_iter()
            .flat_map(|o| o.repos)
            .map(|r| r.path)
            .collect()
    } else if repos.is_empty() {
        vec![resolve_repo(home, None)?]
    } else {
        let mut v = Vec::new();
        for r in repos {
            let p = resolve_repo(home, Some(r))?;
            if !v.contains(&p) {
                v.push(p);
            }
        }
        v
    };
    // With more than one repository (several `--repo`, or `--all`) a failure in one is recorded under its name and
    // the others go on; the call fails as a whole only on its arguments, before any repository is touched. With
    // exactly one, a failed sweep is recorded the same way and kept in `failure`: the answer is printed, the exit
    // code is not zero.
    let many = all || paths.len() > 1;
    let mut failure: Option<anyhow::Error> = None;
    let mut renamed: Vec<PathBuf> = Vec::new();
    let mut errors: Vec<(PathBuf, String)> = Vec::new();
    let mut acts: Vec<(PathBuf, janitor::Acts)> = Vec::new();
    for p in &paths {
        if (sweep || *sync_main)
            && let Some(w) = fetch_origin(p)
        {
            eprintln!("{w}");
        }
        if *rename_master {
            match janitor::rename_master(p, now) {
                Ok(mut a) => {
                    // a rename is said as before («renombrado master → main»); only its refusals join the acts
                    if !a.done.is_empty() {
                        renamed.push(p.clone());
                        a.done.clear();
                    }
                    acts_of(&mut acts, p).absorb(a);
                }
                Err(e) => errors.push((p.clone(), format!("renombrar master: {e}"))),
            }
        }
        let mut run = |label: &str, r: Result<janitor::Acts, project::ProjectError>| match r {
            Ok(a) => acts_of(&mut acts, p).absorb(a),
            Err(e) => errors.push((p.clone(), format!("{label}: {e}"))),
        };
        if let Some(t) = trunk {
            run("trunk", janitor::make_trunk(p, t, now));
        }
        if *sync_main {
            run("sync-main", janitor::sync_main(p, now));
        }
        if *adopt {
            run("adopt", janitor::adopt(p, branches, now));
        }
    }
    let inspect_all = |paths: &[PathBuf]| -> (Vec<Janitor>, Vec<(PathBuf, String)>) {
        let mut found: Vec<Janitor> = Vec::new();
        let mut unread: Vec<(PathBuf, String)> = Vec::new();
        for p in paths {
            match janitor::inspect(p, stale_days, now) {
                Ok(j) => found.push(j),
                Err(e) => unread.push((p.clone(), format!("leer: {e}"))),
            }
        }
        found.sort_by(|a, b| {
            b.blast_radius()
                .cmp(&a.blast_radius())
                .then(a.repo.cmp(&b.repo))
        });
        (found, unread)
    };
    let (mut found, unread) = inspect_all(&paths);
    let mut unreadable = unread.len();
    errors.extend(unread);
    let mut swept: Vec<(PathBuf, janitor::Swept)> = Vec::new();
    let mut removed_wt: Vec<(PathBuf, Vec<String>)> = Vec::new();
    if sweep {
        if *worktrees {
            let mut removed = false;
            for j in &found {
                match janitor::remove_worktrees(&j.repo, what, branches, now) {
                    Ok(a) => {
                        removed |= !a.done.is_empty();
                        // what the line «worktrees quitados» counts with the pruned records (wave 6 item 6.1)
                        removed_wt.push((
                            j.repo.clone(),
                            a.done
                                .iter()
                                .filter(|d| d.class == "worktree")
                                .map(|d| d.what.clone())
                                .collect::<Vec<_>>(),
                        ));
                        acts_of(&mut acts, &j.repo).absorb(a);
                    }
                    Err(e) => errors.push((j.repo.clone(), format!("worktrees: {e}"))),
                }
            }
            if removed {
                // the branches of the removed worktrees are checked out nowhere now
                // a repository that cannot be read again is named, not dropped (Codex review of #140)
                let (again, unread) = inspect_all(&paths);
                found = again;
                for (p, e) in unread {
                    if !errors.iter().any(|(q, f)| q == &p && f == &e) {
                        unreadable += 1;
                        errors.push((p, e));
                    }
                }
            }
        }
        for j in &found {
            let mut s = janitor::Swept::default();
            for (_, names) in removed_wt.iter().filter(|(p, _)| p == &j.repo) {
                s.pruned_worktrees.extend(names.iter().cloned());
            }
            if !branches.is_empty() {
                match janitor::sweep_named(&j.repo, branches, what.archive, now) {
                    Ok(n) => s.absorb(n),
                    Err(e) => errors.push((j.repo.clone(), format!("ramas nombradas: {e}"))),
                }
            }
            let mine = !j.merged.is_empty()
                || (what.pushed && !j.pushed.is_empty())
                || (what.gone && !j.gone.is_empty())
                || (what.stale && !j.stale.is_empty())
                || !j.missing_worktrees.is_empty()
                || !j.leftover_worktrees.is_empty()
                || !j.broken_worktrees.is_empty();
            if mine {
                match janitor::sweep(&j.repo, j, what, now) {
                    Ok(n) => s.absorb(n),
                    Err(e) => {
                        errors.push((j.repo.clone(), e.to_string()));
                        if !many {
                            failure = Some(e.into());
                        }
                    }
                }
            }
            if s != janitor::Swept::default() {
                swept.push((j.repo.clone(), s));
            }
        }
        if !swept.is_empty() {
            // the tables show the repository as this call left it (wave 6 item 6.2)
            // a repository that cannot be read again is named, not dropped (Codex review of #140)
            let (again, unread) = inspect_all(&paths);
            found = again;
            for (p, e) in unread {
                if !errors.iter().any(|(q, f)| q == &p && f == &e) {
                    unreadable += 1;
                    errors.push((p, e));
                }
            }
        }
    }
    acts.retain(|(_, a)| !a.is_empty());
    if json {
        let out = serde_json::to_string_pretty(&serde_json::json!({
            "repositories": found,
            "unreadable": unreadable,
            "renamed": renamed,
            "acts": acts.iter().map(|(p, a)| serde_json::json!({"repo": p, "done": a.done, "refused": a.refused})).collect::<Vec<_>>(),
            "errors": errors.iter().map(|(p, e)| serde_json::json!({"repo": p, "error": e})).collect::<Vec<_>>(),
            "swept": swept.iter().map(|(p, s)| serde_json::json!({"repo": p, "swept": s})).collect::<Vec<_>>(),
        }))?;
        return Ok(JanitorAnswer { out, failure });
    }
    let mut out = String::new();
    for p in &renamed {
        out.push_str(&format!("renombrado master → main: {}\n", p.display()));
    }
    for (p, a) in &acts {
        for d in &a.done {
            out.push_str(&format!(
                "hecho {} en {}: {}\n",
                d.class,
                p.display(),
                d.what
            ));
        }
        for r in &a.refused {
            out.push_str(&format!(
                "no se hizo en {}: {}: {}\n",
                p.display(),
                r.what,
                r.reason
            ));
        }
    }
    if all {
        let merged: usize = found.iter().map(|j| j.merged.len()).sum();
        let pushed: usize = found.iter().map(|j| j.pushed.len()).sum();
        let stale: usize = found.iter().map(|j| j.stale.len()).sum();
        let gone: usize = found.iter().map(|j| j.gone.len()).sum();
        let recent: usize = found.iter().map(|j| j.recent.len()).sum();
        let in_use: usize = found.iter().map(|j| j.in_use.len()).sum();
        let missing: usize = found
            .iter()
            .map(|j| {
                j.missing_worktrees.len() + j.leftover_worktrees.len() + j.broken_worktrees.len()
            })
            .sum();
        let radius: usize = found.iter().map(Janitor::blast_radius).sum();
        out.push_str(&format!(
            "{} repositorios ({} no se pudieron leer): {} ramas y worktrees a tener en cuenta; {} ya en la base, {} respaldadas en su remoto, {} sin rama remota, {} viejas sin integrar, {} en uso por un worktree, {} recientes, {} worktrees sin carpeta o sin gitdir\n\n",
            found.len(),
            unreadable,
            radius,
            merged,
            pushed,
            gone,
            stale,
            in_use,
            recent,
            missing
        ));
        let with_branches: Vec<&Janitor> = found.iter().filter(|j| j.blast_radius() > 0).collect();
        // BUG-127 (a): the repositories printed are asked what their remote has now, several at once; nothing is
        // fetched or written (decision 8)
        let printed: Vec<PathBuf> = with_branches
            .iter()
            .take(30)
            .map(|j| j.repo.clone())
            .collect();
        let asked = ask_origins(&printed, LISTING_DEADLINE);
        for j in with_branches.iter().take(30) {
            out.push_str(&render(j, now, false));
            for l in base_checkout_lines(&j.repo) {
                out.push_str(&format!("  {l}\n"));
            }
            let moved = asked
                .iter()
                .find(|(p, _)| p == &j.repo)
                .zip(worktree::main_repository(&j.repo).ok())
                .and_then(|((_, a), repo)| remote_facts(&repo, &j.base, &[], a, false))
                .is_some_and(|r| r.base_moved);
            if moved {
                out.push_str(&format!("  {}\n", moved_line(&j.base)));
            }
        }
        if with_branches.len() > 30 {
            out.push_str(&format!(
                "… y {} repositorios más con ramas; --json los nombra todos\n",
                with_branches.len() - 30
            ));
        }
    } else {
        for j in &found {
            out.push_str(&render(j, now, true));
            for l in base_checkout_lines(&j.repo) {
                out.push_str(&format!("  {l}\n"));
            }
            if let Some(w) = stale_origin_line(&j.repo, &j.base) {
                out.push_str(&w);
                out.push('\n');
            }
        }
    }
    for (p, e) in &errors {
        out.push_str(&format!("error en {}: {e}\n", p.display()));
    }
    for (p, s) in &swept {
        let count = |c: &str| s.deleted.iter().filter(|d| d.class == c).count();
        out.push_str(&format!(
            "\nlimpiado {}: {} ramas borradas ({} ya en la base, {} respaldadas, {} sin rama remota, {} viejas, {} nombradas) ({}), {} worktrees quitados\n",
            p.display(),
            s.deleted_branches.len(),
            count("merged"),
            count("pushed"),
            count("gone"),
            count("stale"),
            count("named"),
            s.deleted_branches.join(", "),
            s.pruned_worktrees.len()
        ));
        for line in &s.config_left {
            out.push_str(&format!("  aviso: {line}\n"));
        }
        if let Some(why) = &s.skipped_classes {
            out.push_str(&format!("  {why}\n"));
        }
        if !s.kept_archives.is_empty() {
            out.push_str(&format!(
                "  {} ramas guardadas por su nombre (archive/, wip/, backup/, snapshot/): {}\n",
                s.kept_archives.len(),
                s.kept_archives.join(", ")
            ));
        }
        if !s.archived_tags.is_empty() {
            out.push_str(&format!(
                "  {} ramas que la base no tenía quedan guardadas como etiqueta: {}\n",
                s.archived_tags.len(),
                s.archived_tags.join(", ")
            ));
        }
        for f in &s.failed {
            out.push_str(&format!("  no se pudo {}: {}\n", f.what, f.error));
        }
    }
    if !sweep
        && found.iter().any(|j| {
            !j.merged.is_empty()
                || !j.pushed.is_empty()
                || !j.gone.is_empty()
                || !j.stale.is_empty()
                || !j.missing_worktrees.is_empty()
                || !j.leftover_worktrees.is_empty()
                || !j.broken_worktrees.is_empty()
        })
    {
        out.push_str(SWEEP_HINT);
    }
    Ok(JanitorAnswer { out, failure })
}

/// Said after the reading when something could be swept and `--sweep` was not given: every flag that acts.
const SWEEP_HINT: &str = "\n--sweep borra las ramas que ya están en la base y quita los worktrees sin carpeta, sin gitdir o con la carpeta vacía (restos de una baja a medias); con --pushed, --gone o --stale borra también esas clases (commits que la base no tiene: nombra solo las que quieras; sin rama troncal solo van las integradas, y archive/, wip/, backup/ y snapshot/ se quedan); con --worktrees quita antes los worktrees enlazados terminados (limpios, sin bloqueo, en una rama que la base tiene, nombrada, o respaldada con --pushed/--gone); con --branch <rama> (un solo --repo, repetible) borra exactamente esa rama sea cual sea su clase; con --archive, antes de borrar una rama que la base no tiene guarda su commit como etiqueta archive/<rama>, y si la etiqueta no se puede escribir o ya está en otro commit la rama se queda. Sin --sweep: --rename-master renombra master a main; --trunk <rama> (un solo --repo) crea main en esa rama donde no hay main; --sync-main mueve main a origin/main cuando está por detrás; --adopt deja el checkout principal en main. Cada acto escribe antes su línea en .git\\sounding-janitor.log (hora, commit, clase, rama) y lo que no se hace se dice con su motivo.\n";

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn a_held_folder_names_what_stays_and_the_command_that_ends_it() {
        let mut d = worktree::Done {
            worktree: "inovacc_sounding_held-a".to_owned(),
            removed_folder: false,
            cleared_leftover: false,
            deleted_branch: None,
            kept: vec!["… la tiene en uso pwsh.exe (1): no se borró nada (…)".to_owned()],
            branch_only: false,
            held: true,
            branch: Some("docs/held-a".to_owned()),
        };
        let line =
            held_line(&d, "held-a", "inovacc/sounding").expect("a held folder gets the line");
        assert!(
            line.contains("quedan la carpeta, su registro y la rama docs/held-a"),
            "{line}"
        );
        assert!(
            line.contains("sounding feature held-a --repo inovacc/sounding --done"),
            "{line}"
        );
        d.held = false;
        assert_eq!(held_line(&d, "held-a", "inovacc/sounding"), None);
    }

    #[test]
    fn a_listing_line_names_the_folder_once_and_the_reason_without_its_path() {
        assert_eq!(
            removed_parts("feat/dot-folders@B:/platform-worktrees/almanac-dotfolders"),
            (
                "almanac-dotfolders".to_owned(),
                "feat/dot-folders".to_owned()
            )
        );
        assert_eq!(
            removed_parts("lost-record"),
            ("lost-record".to_owned(), "(sin carpeta)".to_owned())
        );
        let path = Path::new("B:/wt/app-x");
        assert_eq!(
            short_reason(
                "B:/wt/app-x tiene archivos que git ignora y ningún build rehace (tmp/): el worktree se queda",
                path
            ),
            "archivos que git ignora y ningún build rehace (tmp/)"
        );
        assert_eq!(short_reason("bloqueado", path), "bloqueado");
        assert_eq!(
            repo_label(
                Some(Path::new("B:/platform")),
                Path::new("B:/platform/inovacc/almanac")
            ),
            "inovacc/almanac"
        );
        let line = row("abierto", "app-x", "feat/x", "");
        assert_eq!(
            line,
            format!("  {:<12} {:<44} feat/x\n", "abierto", "app-x")
        );
    }

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("sounding-ws-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).expect("mkdir");
        d
    }

    #[test]
    fn a_fetch_prunes_deleted_branches_and_follows_the_remotes_default_branch() {
        // BUG-159: a branch merged and deleted on GitHub kept origin/<branch> until a fetch with prune
        // BUG-163: origin/HEAD kept naming monorepo after the default branch on GitHub became main
        let (base, dir, _wt, remote) = delivery("fetch-follow");
        git_in(&dir, &["push", "origin", "main:gone-later", "main:trunk"]).expect("push");
        git_in(&dir, &["fetch", "origin"]).expect("first fetch");
        assert!(
            git_in(
                &dir,
                &["rev-parse", "--verify", "refs/remotes/origin/gone-later"]
            )
            .is_ok()
        );
        git_in(&remote, &["branch", "-D", "gone-later"]).expect("deleted on the remote");
        git_in(&remote, &["symbolic-ref", "HEAD", "refs/heads/trunk"]).expect("default moved");
        assert_eq!(fetch_origin(&dir), None, "the fetch itself works");
        assert!(
            git_in(
                &dir,
                &["rev-parse", "--verify", "refs/remotes/origin/gone-later"]
            )
            .is_err(),
            "the deleted branch is pruned"
        );
        assert_eq!(
            git_in(&dir, &["symbolic-ref", "refs/remotes/origin/HEAD"])
                .expect("origin/HEAD")
                .trim(),
            "refs/remotes/origin/trunk"
        );
        let _ = fs::remove_dir_all(base);
    }

    /// A repository at `dir` with one commit and `origin` at `url`, saved in `idx`.
    fn indexed(idx: &mut index::Index, dir: &Path, url: &str) {
        let r = init(dir, "main");
        commit(&r, dir, "a.txt");
        r.remote("origin", url).expect("origin");
        let snap = git::snapshot(dir, git::ScanLimits::default()).expect("snapshot");
        idx.save_snapshot(&snap).expect("save");
    }

    #[test]
    fn an_org_repo_resolves_under_the_destination_then_by_its_origin() {
        // wave 2 item 2.1 (BUG-135, BUG-90): `--repo <org>/<repo>` knew only the home
        let base = scratch("repo-locate");
        let home = base.join("home");
        let dest = base.join("repos");
        fs::create_dir_all(&home).expect("home");
        let mut idx = index::Index::open_in_memory().expect("index");
        idx.set_setting(index::SETTING_DESTINATION, &dest.display().to_string())
            .expect("destination");
        // the short form of a repository under the destination
        let under_dest = dest.join("acme").join("tool");
        indexed(&mut idx, &under_dest, "https://github.com/acme/tool");
        let got = resolve_repo_known(&idx, Some(&home), Some("acme/tool")).expect("destination");
        assert!(same_folder(&got, &under_dest), "{}", got.display());
        // one found only by its origin
        let by_origin = base.join("elsewhere").join("notch");
        indexed(&mut idx, &by_origin, "git@github.com:inovacc/notch.git");
        let got = resolve_repo_known(&idx, Some(&home), Some("inovacc/notch")).expect("origin");
        assert!(same_folder(&got, &by_origin), "{}", got.display());
        // two copies are listed and none is chosen
        let second = base.join("other").join("notch");
        indexed(&mut idx, &second, "https://github.com/inovacc/notch");
        let text = format!(
            "{:#}",
            resolve_repo_known(&idx, Some(&home), Some("inovacc/notch")).expect_err("two")
        );
        assert!(
            text.contains(&by_origin.display().to_string())
                && text.contains(&second.display().to_string()),
            "{text}"
        );
        // a name in no place keeps the error
        let text = format!(
            "{:#}",
            resolve_repo_known(&idx, Some(&home), Some("acme/absent")).expect_err("absent")
        );
        assert!(text.contains("no existe"), "{text}");
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn a_repository_under_the_destination_gets_its_worktrees_in_the_work_area() {
        // wave 2 item 2.2 (BUG-134)
        let home = Path::new("B:/platform");
        let dest = Path::new("D:/repos");
        assert_eq!(
            worktrees_root_for(Some(home), Some(dest), Path::new("D:/repos/acme/tool/")),
            Path::new("D:/sounding/repos/worktrees")
        );
        assert_eq!(
            worktrees_root_for(
                Some(home),
                Some(dest),
                Path::new("B:/platform/inovacc/sounding/")
            ),
            Path::new("B:/platform/worktrees")
        );
        assert_eq!(
            worktrees_root_for(Some(home), Some(dest), Path::new("E:/x/acme/tool")),
            Path::new("E:/x/acme/worktrees")
        );
    }

    #[test]
    fn the_command_check_prints_names_the_repository_in_a_form_that_resolves_back() {
        // wave 2 item 2.3 (BUG-128, BUG-136 b)
        let base = scratch("repo-arg");
        let home = base.join("home");
        let under_home = home.join("inovacc").join("sounding");
        fs::create_dir_all(&under_home).expect("repo");
        let idx = index::Index::open_in_memory().expect("index");
        assert_eq!(repo_arg(&idx, Some(&home), &under_home), "inovacc/sounding");
        let loose = base.join("loose folder").join("tool");
        fs::create_dir_all(&loose).expect("loose");
        let arg = repo_arg(&idx, Some(&home), &loose);
        assert!(arg.starts_with('"') && !arg.contains('\\'), "{arg}");
        let back = resolve_repo(Some(&home), Some(arg.trim_matches('"'))).expect("resolves back");
        assert!(same_folder(&back, &loose), "{}", back.display());
        let _ = fs::remove_dir_all(base);
    }

    fn init(dir: &Path, head: &str) -> git2::Repository {
        fs::create_dir_all(dir).expect("mkdir");
        let mut o = git2::RepositoryInitOptions::new();
        o.initial_head(head);
        git2::Repository::init_opts(dir, &o).expect("init")
    }

    fn commit(repo: &git2::Repository, dir: &Path, file: &str) -> git2::Oid {
        fs::write(dir.join(file), file).expect("write");
        let mut idx = repo.index().expect("index");
        idx.add_path(Path::new(file)).expect("add");
        idx.write().expect("write");
        let tree = repo
            .find_tree(idx.write_tree().expect("tree"))
            .expect("tree");
        let sig = git2::Signature::now("t", "t@example.invalid").expect("sig");
        let parent = repo.head().ok().and_then(|h| h.peel_to_commit().ok());
        let parents: Vec<&git2::Commit<'_>> = parent.iter().collect();
        repo.commit(Some("HEAD"), &sig, &sig, "c", &tree, &parents)
            .expect("commit")
    }

    fn has(repo: &git2::Repository, branch: &str) -> bool {
        repo.find_branch(branch, git2::BranchType::Local).is_ok()
    }

    /// A repository whose sweep fails: branches `x`, `y`, `z` and a worktree record without `gitdir` (something to
    /// sweep), with `HEAD` on a `main` that has no commit, so the base the reading names cannot be read. Three
    /// branches put it before a repository with one, in the order the sweep takes them.
    fn unsweepable(dir: &Path) -> git2::Repository {
        let repo = init(dir, "x");
        let first = repo.find_commit(commit(&repo, dir, "a")).expect("c");
        repo.branch("y", &first, false).expect("branch");
        repo.branch("z", &first, false).expect("branch");
        drop(first);
        repo.set_head("refs/heads/main").expect("head");
        fs::create_dir_all(repo.commondir().join("worktrees").join("ghost")).expect("mkdir");
        repo
    }

    /// `main` with one commit and a branch `done` at it.
    fn sweepable(dir: &Path) -> git2::Repository {
        let repo = init(dir, "main");
        let first = repo.find_commit(commit(&repo, dir, "a")).expect("c");
        repo.branch("done", &first, false).expect("branch");
        drop(first);
        repo
    }

    fn sweep_opts() -> JanitorOpts {
        JanitorOpts {
            stale_days: 90,
            sweep: true,
            ..JanitorOpts::default()
        }
    }

    #[test]
    fn with_several_repositories_a_failed_sweep_is_named_and_the_next_one_is_still_swept() {
        let base = scratch("several");
        let (a, b) = (base.join("a-broken"), base.join("b-fine"));
        let _broken = unsweepable(&a);
        let fine = sweepable(&b);
        let repos = [
            a.to_string_lossy().into_owned(),
            b.to_string_lossy().into_owned(),
        ];
        let answer = janitor(None, &repos, &sweep_opts())
            .expect("one repository failing does not fail the call");
        assert!(
            answer.failure.is_none(),
            "nor the exit code: {:?}",
            answer.failure
        );
        let out = answer.out;
        assert!(!has(&fine, "done"), "the second repository was swept");
        assert!(has(&fine, "main"));
        let line = out
            .lines()
            .find(|l| l.starts_with("error en "))
            .unwrap_or_else(|| panic!("the failure is named: {out}"));
        assert!(line.contains("a-broken"), "{line}");
        assert!(out.contains("limpiado "), "{out}");
        let _ = fs::remove_dir_all(base);
    }

    /// [`unsweepable`] with a linked worktree `w` on `z` at `<dir>-w`: `--sweep --worktrees --branch y --branch z`
    /// removes the worktree and deletes both branches before the sweep fails on the base.
    fn unsweepable_with_worktree(dir: &Path) -> (git2::Repository, PathBuf) {
        let repo = unsweepable(dir);
        let wt = dir.with_file_name(format!(
            "{}-w",
            dir.file_name().expect("name").to_string_lossy()
        ));
        {
            let z = repo
                .find_branch("z", git2::BranchType::Local)
                .expect("branch");
            let mut o = git2::WorktreeAddOptions::new();
            o.reference(Some(z.get()));
            repo.worktree("w", &wt, Some(&o)).expect("worktree");
        }
        (repo, wt)
    }

    fn worktrees_and_named() -> JanitorOpts {
        JanitorOpts {
            worktrees: true,
            branches: vec!["y".to_owned(), "z".to_owned()],
            ..sweep_opts()
        }
    }

    #[test]
    fn with_one_repository_a_failed_sweep_reports_what_was_already_done_and_fails_the_call() {
        let base = scratch("single");
        let a = base.join("a-broken");
        let (repo, wt) = unsweepable_with_worktree(&a);
        let repos = [a.to_string_lossy().into_owned()];
        let answer = janitor(None, &repos, &worktrees_and_named())
            .expect("the answer comes back with the failure, not instead of it");
        assert!(!wt.exists(), "the worktree was removed");
        assert!(
            !has(&repo, "y") && !has(&repo, "z"),
            "the named branches went"
        );
        assert!(has(&repo, "x"));
        let failure = answer.failure.expect("the exit code is not zero");
        let out = answer.out;
        let done = out
            .lines()
            .find(|l| l.starts_with("hecho worktree en "))
            .unwrap_or_else(|| panic!("the removed worktree is said: {out}"));
        assert!(done.contains("z@"), "{done}");
        let cleaned = out
            .lines()
            .find(|l| l.starts_with("limpiado "))
            .unwrap_or_else(|| panic!("the named deletions are said: {out}"));
        assert!(
            cleaned.contains("2 nombradas") && cleaned.contains("(y, z)"),
            "{cleaned}"
        );
        let error = out
            .lines()
            .find(|l| l.starts_with("error en "))
            .unwrap_or_else(|| panic!("the failure is said: {out}"));
        assert!(
            error.contains("a-broken") && error.contains(&failure.to_string()),
            "{error}"
        );

        // the same in JSON
        let b = base.join("b-broken");
        let (repo, wt) = unsweepable_with_worktree(&b);
        let repos = [b.to_string_lossy().into_owned()];
        let opts = JanitorOpts {
            json: true,
            ..worktrees_and_named()
        };
        let answer = janitor(None, &repos, &opts)
            .expect("the answer comes back with the failure, not instead of it");
        assert!(!wt.exists() && !has(&repo, "y") && !has(&repo, "z"));
        let failure = answer.failure.expect("the exit code is not zero");
        let v: serde_json::Value = serde_json::from_str(&answer.out).expect("json");
        assert_eq!(v["acts"][0]["done"][0]["class"], "worktree", "{v:#}");
        assert_eq!(
            v["swept"][0]["swept"]["deleted_branches"],
            serde_json::json!(["y", "z"]),
            "{v:#}"
        );
        assert_eq!(v["errors"][0]["error"], failure.to_string(), "{v:#}");
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn a_sweep_counts_the_worktrees_it_removed_and_lists_the_repository_as_it_left_it() {
        // wave 6 items 6.1 and 6.2 (BUG-132): «0 worktrees quitados» after removing two, and the tables still listed
        // the branches the same call had deleted
        let base = scratch("jan-report");
        let dir = base.join("r");
        let repo = sweepable(&dir);
        let head = repo.head().expect("h").peel_to_commit().expect("c");
        let sig = git2::Signature::now("t", "t@example.invalid").expect("sig");
        let tree = head.tree().expect("tree");
        for n in ["w1", "w2", "w3"] {
            repo.branch(n, &head, false).expect("branch");
            repo.commit(
                Some(&format!("refs/heads/{n}")),
                &sig,
                &sig,
                n,
                &tree,
                &[&head],
            )
            .expect("commit");
            let b = repo.find_branch(n, git2::BranchType::Local).expect("b");
            let mut o = git2::WorktreeAddOptions::new();
            o.reference(Some(b.get()));
            repo.worktree(n, &base.join(format!("wt-{n}")), Some(&o))
                .expect("worktree");
        }
        let opts = JanitorOpts {
            worktrees: true,
            branches: vec!["w1".to_owned(), "w2".to_owned()],
            ..sweep_opts()
        };
        let out = janitor(None, &[dir.to_string_lossy().into_owned()], &opts)
            .expect("janitor")
            .out;
        let cleaned = out
            .lines()
            .find(|l| l.starts_with("limpiado "))
            .unwrap_or_else(|| panic!("{out}"));
        assert!(cleaned.contains(", 2 worktrees quitados"), "{cleaned}");
        let tables: String = out
            .lines()
            .take_while(|l| !l.starts_with("limpiado "))
            .filter(|l| !l.starts_with("hecho "))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            tables.contains("recientes, ni integradas ni respaldadas (1):"),
            "{tables}"
        );
        assert!(!tables.contains("w1") && !tables.contains("w2"), "{tables}");
        let _ = fs::remove_dir_all(base);
    }

    /// [`sweepable`] with a branch `own` one commit ahead of `main`. Returns `own`'s tip.
    fn with_own_branch(dir: &Path) -> (git2::Repository, git2::Oid) {
        let repo = sweepable(dir);
        let tip = {
            let head = repo.head().expect("h").peel_to_commit().expect("c");
            let sig = git2::Signature::now("t", "t@example.invalid").expect("sig");
            let tree = head.tree().expect("tree");
            repo.branch("own", &head, false).expect("branch");
            repo.commit(Some("refs/heads/own"), &sig, &sig, "own", &tree, &[&head])
                .expect("commit")
        };
        (repo, tip)
    }

    fn archive_opts() -> JanitorOpts {
        JanitorOpts {
            what: janitor::SweepClasses {
                archive: true,
                ..janitor::SweepClasses::default()
            },
            branches: vec!["own".to_owned()],
            ..sweep_opts()
        }
    }

    #[test]
    fn archive_without_sweep_is_refused_before_anything_is_read_or_changed() {
        // B-61
        let base = scratch("jan-archive-nosweep");
        let dir = base.join("r");
        let (repo, tip) = with_own_branch(&dir);
        let opts = JanitorOpts {
            sweep: false,
            branches: Vec::new(),
            ..archive_opts()
        };
        let err = janitor(None, &[dir.to_string_lossy().into_owned()], &opts)
            .expect_err("--archive without --sweep is refused");
        let said = err.to_string();
        assert!(
            said.contains("--archive") && said.contains("--sweep"),
            "{said}"
        );
        assert!(has(&repo, "main") && has(&repo, "done"), "nothing went");
        let own = repo.refname_to_id("refs/heads/own").ok();
        assert_eq!(own, Some(tip), "the branch is where it was");
        let tags = repo.references_glob("refs/tags/*").expect("tags").count();
        assert_eq!(tags, 0, "no tag was written");
        let log = repo.commondir().join("sounding-janitor.log");
        assert!(!log.exists(), "nothing was logged");
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn a_sweep_with_archive_names_the_tag_that_keeps_each_branch_the_base_lacked() {
        // B-61
        let base = scratch("jan-archive-said");
        let dir = base.join("r");
        let (repo, tip) = with_own_branch(&dir);
        let out = janitor(None, &[dir.to_string_lossy().into_owned()], &archive_opts())
            .expect("janitor")
            .out;
        assert!(!has(&repo, "own") && !has(&repo, "done"), "{out}");
        let tag = repo.refname_to_id("refs/tags/archive/own").ok();
        assert_eq!(tag, Some(tip), "the tag is at the old tip");
        let done = repo.refname_to_id("refs/tags/archive/done").ok();
        assert_eq!(done, None, "a branch the base holds gets no tag");
        let said = out
            .lines()
            .skip_while(|l| !l.starts_with("limpiado "))
            .find(|l| l.contains("archive/own"))
            .unwrap_or_else(|| panic!("the tag is said: {out}"));
        assert!(said.contains("etiqueta"), "{said}");

        // the same in JSON
        let dir = base.join("j");
        let (repo, tip) = with_own_branch(&dir);
        let opts = JanitorOpts {
            json: true,
            ..archive_opts()
        };
        let out = janitor(None, &[dir.to_string_lossy().into_owned()], &opts)
            .expect("janitor")
            .out;
        let tag = repo.refname_to_id("refs/tags/archive/own").ok();
        assert_eq!(tag, Some(tip));
        let v: serde_json::Value = serde_json::from_str(&out).expect("json");
        assert_eq!(
            v["swept"][0]["swept"]["archived_tags"],
            serde_json::json!(["archive/own"]),
            "{v:#}"
        );
        let _ = fs::remove_dir_all(base);
    }

    /// What the fake GitHub knows and was asked.
    struct FakeForge {
        open: Vec<OpenPr>,
        refuse_merge: bool,
        remote: PathBuf,
        created: std::cell::RefCell<Vec<(String, String, String, String)>>,
        merges: std::cell::Cell<u32>,
        /// The squash is already on the remote's `main`: merging moves nothing.
        squashed_already: bool,
        /// Merging writes a squash commit on the remote's `main`.
        squashes: bool,
    }

    impl FakeForge {
        fn new(remote: &Path, open: Option<PrInfo>, refuse_merge: bool) -> Self {
            Self {
                open: open
                    .map(|info| OpenPr {
                        info,
                        head_owner: Some("Acme".into()),
                        cross_repository: false,
                        base_ref: "main".into(),
                    })
                    .into_iter()
                    .collect(),
                refuse_merge,
                remote: remote.to_path_buf(),
                created: std::cell::RefCell::default(),
                merges: std::cell::Cell::new(0),
                squashed_already: false,
                squashes: false,
            }
        }

        /// Merging is a squash: `main` gets one new commit with the branch's tree, and the branch stays.
        fn squashing(mut self) -> Self {
            self.squashes = true;
            self
        }

        /// The merge was a squash another clone already pushed to `main`.
        fn squashed_already(mut self) -> Self {
            self.squashed_already = true;
            self
        }

        /// The open pull request goes into `base`.
        fn into_base(mut self, base: &str) -> Self {
            for p in &mut self.open {
                base.clone_into(&mut p.base_ref);
            }
            self
        }

        /// An open pull request of the same branch name from somebody's fork.
        fn with_fork_pr(mut self, info: PrInfo) -> Self {
            self.open.push(OpenPr {
                info,
                head_owner: Some("stranger".into()),
                cross_repository: true,
                base_ref: "main".into(),
            });
            self
        }
    }

    impl Forge for FakeForge {
        fn owner(&self) -> &str {
            "acme"
        }
        fn open_prs(&self, _: &str) -> Result<Vec<OpenPr>> {
            Ok(self.open.clone())
        }
        fn create_pr(&self, branch: &str, base: &str, title: &str, body: &str) -> Result<PrInfo> {
            self.created
                .borrow_mut()
                .push((branch.into(), base.into(), title.into(), body.into()));
            Ok(PrInfo {
                number: 7,
                url: "https://example.invalid/pull/7".into(),
            })
        }
        fn merge(&self, _: u64) -> Result<&'static str> {
            self.merges.set(self.merges.get() + 1);
            if self.refuse_merge {
                bail!("checks pendientes");
            }
            // the branch holds the base, so merging it is moving the base to its tip
            if self.squashes {
                let squash = git_in(
                    &self.remote,
                    &[
                        "-c",
                        "user.name=t",
                        "-c",
                        "user.email=t@example.invalid",
                        "commit-tree",
                        "refs/heads/feat/login^{tree}",
                        "-p",
                        "refs/heads/main",
                        "-m",
                        "squash",
                    ],
                )?;
                git_in(
                    &self.remote,
                    &["update-ref", "refs/heads/main", squash.trim()],
                )?;
                return Ok("squash");
            }
            if !self.squashed_already {
                git_in(
                    &self.remote,
                    &["update-ref", "refs/heads/main", "refs/heads/feat/login"],
                )?;
            }
            Ok("merge")
        }
        fn default_branch(&self) -> Result<String> {
            bail!("no se usa en --deliver")
        }
        fn open_pull_requests(&self) -> Result<Vec<PrState>> {
            bail!("no se usa en --deliver")
        }
        fn merge_ready(&self, _: u64) -> Result<&'static str> {
            bail!("no se usa en --deliver")
        }
    }

    /// A bare remote, a main checkout on `main` pushed to it, and a worktree `feat/login` with one commit. Returns
    /// `(base, main checkout, worktree folder, remote)`; the branch is not pushed.
    fn delivery(name: &str) -> (PathBuf, PathBuf, PathBuf, PathBuf) {
        let base = scratch(name);
        let remote = base.join("remote.git");
        let mut o = git2::RepositoryInitOptions::new();
        o.bare(true).initial_head("main");
        git2::Repository::init_opts(&remote, &o).expect("bare");
        let dir = base.join("app");
        let repo = init(&dir, "main");
        commit(&repo, &dir, "a.txt");
        repo.remote("origin", &remote.to_string_lossy())
            .expect("origin");
        git_in(&dir, &["push", "origin", "main"]).expect("push main");
        let f = worktree::start(&repo, "login", None, &base.join("wts")).expect("start");
        let wt = git2::Repository::open(&f.path).expect("open wt");
        commit(&wt, &f.path, "login.txt");
        (base, dir, f.path, remote)
    }

    fn deliver_in(
        dir: &Path,
        merge: bool,
        forge: &FakeForge,
        idx: &mut index::Index,
    ) -> Result<String> {
        deliver(
            None,
            Some(&dir.to_string_lossy()),
            "login",
            Some("feat"),
            merge,
            forge,
            idx,
        )
    }

    /// The `origin` of the repository the removal tests below remove a worktree of.
    const HUB: &str = "https://github.com/acme/app.git";

    /// What `remove-worktree` read of the pushed branch `branch` of `acme/app`, whose `origin` is `origin`.
    fn removed(branch: &str, in_base: bool, origin: Option<&str>) -> RemovedBranch {
        RemovedBranch {
            branch: branch.to_owned(),
            in_base,
            on_origin: true,
            origin: origin.map(str::to_owned),
            repo: "acme/app".to_owned(),
        }
    }

    /// The fake GitHub of the deliver tests, with `open` as the open pull request of the branch asked about.
    fn hub(open: Option<PrInfo>) -> Result<Box<dyn Forge>> {
        Ok(Box::new(FakeForge::new(Path::new("unused"), open, false)))
    }

    fn pr_five() -> PrInfo {
        PrInfo {
            number: 5,
            url: "https://example.invalid/pull/5".into(),
        }
    }

    /// Wave 3 item 3.1 (BUG-81): a worktree removed by name whose branch is on a github.com `origin`, not in the base
    /// and without an open pull request of this repository: the removal says so and names the command that reopens
    /// the branch, with its kind when the branch has one. A pull request from a fork's branch of that name is not
    /// this branch's.
    #[test]
    fn removing_a_pushed_branch_without_a_pull_request_says_so() {
        let found = "sin pull request: fix/reopen está en origin y no en la base";
        let reopen = "`sounding feature reopen --repo acme/app --kind fix` la reabre";
        let asked = std::cell::Cell::new(false);
        let said = lines_after_removal(&removed("fix/reopen", false, Some(HUB)), || {
            asked.set(true);
            hub(None)
        });
        assert!(asked.get(), "GitHub was not asked");
        assert_eq!(said, [format!("{found}: {reopen}")]);

        // a branch with no known kind is named whole and gets no --kind
        let said = lines_after_removal(&removed("spike", false, Some(HUB)), || hub(None));
        let found = "sin pull request: spike está en origin y no en la base";
        let reopen = "`sounding feature spike --repo acme/app` la reabre";
        assert_eq!(said, [format!("{found}: {reopen}")]);

        // a fork's pull request of the same branch name does not count
        let said = lines_after_removal(&removed("spike", false, Some(HUB)), || {
            let fake = FakeForge::new(Path::new("unused"), None, false).with_fork_pr(pr_five());
            Ok(Box::new(fake))
        });
        assert_eq!(said, [format!("{found}: {reopen}")]);
    }

    /// Wave 3 item 3.1 (BUG-81): with an open pull request of that head in this repository, the removal says nothing
    /// more.
    #[test]
    fn removing_a_pushed_branch_with_an_open_pull_request_says_nothing() {
        let asked = std::cell::Cell::new(false);
        let said = lines_after_removal(&removed("fix/reopen", false, Some(HUB)), || {
            asked.set(true);
            hub(Some(pr_five()))
        });
        assert!(asked.get(), "GitHub was not asked");
        assert!(said.is_empty(), "{said:?}");
    }

    /// Wave 3 item 3.1 (BUG-81): a branch the base holds needs no pull request: nothing is said and GitHub is not
    /// asked at all.
    #[test]
    fn removing_a_pushed_branch_whose_branch_the_base_holds_asks_nothing() {
        let asked = std::cell::Cell::new(false);
        let said = lines_after_removal(&removed("fix/reopen", true, Some(HUB)), || {
            asked.set(true);
            hub(None)
        });
        assert!(said.is_empty(), "{said:?}");
        assert!(
            !asked.get(),
            "GitHub was asked about a branch the base holds"
        );
    }

    /// A branch this copy has no `origin/<branch>` of was never pushed: nothing is said of a pull request and GitHub
    /// is not asked at all.
    #[test]
    fn removing_a_branch_origin_does_not_have_asks_nothing() {
        let asked = std::cell::Cell::new(false);
        let never_pushed = RemovedBranch {
            on_origin: false,
            ..removed("fix/reopen", false, Some(HUB))
        };
        let said = lines_after_removal(&never_pushed, || {
            asked.set(true);
            hub(None)
        });
        assert!(said.is_empty(), "{said:?}");
        assert!(
            !asked.get(),
            "GitHub was asked about a branch origin does not have"
        );
    }

    /// Wave 3 item 3.1 (BUG-81): an `origin` that is not on github.com, or no `origin` at all, has no pull request to
    /// ask about: nothing is said and GitHub is not asked. The host is the one the origin parser reads, never a
    /// substring of the address.
    #[test]
    fn removing_a_pushed_branch_of_another_host_asks_nothing() {
        for origin in [
            Some("https://gitlab.com/acme/app.git"),
            Some("https://github.com.evil.example/acme/app.git"),
            Some("C:/remotes/app.git"),
            None,
        ] {
            let asked = std::cell::Cell::new(false);
            let said = lines_after_removal(&removed("fix/reopen", false, origin), || {
                asked.set(true);
                hub(None)
            });
            assert!(said.is_empty(), "{origin:?}: {said:?}");
            assert!(!asked.get(), "GitHub was asked for {origin:?}");
        }
    }

    /// Wave 3 item 3.1 (BUG-81): when GitHub cannot be asked, the removal says so in one `aviso` line with the reason.
    #[test]
    fn removing_a_pushed_branch_when_github_cannot_be_asked_says_so_in_one_line() {
        let said = lines_after_removal(&removed("fix/reopen", false, Some(HUB)), || {
            bail!("no hay sesión de GitHub")
        });
        let aviso = "aviso: no se pudo preguntar a GitHub por un pull request de fix/reopen";
        assert_eq!(said, [format!("{aviso}: no hay sesión de GitHub")]);
    }

    /// Wave 3 item 3.1 (BUG-81): what `remove-worktree` reads before it removes anything: the worktree's branch, its
    /// `origin`, and whether the base holds the branch, as the listing decides it ([`worktree::Feature::merged`]).
    #[test]
    fn what_remove_worktree_reads_first_says_whether_the_base_holds_the_branch() {
        let (base, dir, _wt, remote) = delivery("removed-branch");
        let idx = index::Index::open_in_memory().expect("index");
        let read = removed_branch(&idx, None, &dir, "login").expect("read");
        assert_eq!(read.branch, "feat/login");
        assert!(!read.in_base, "one commit the base lacks");
        assert_eq!(read.origin.as_deref(), Some(&*remote.to_string_lossy()));
        assert!(!read.repo.is_empty());
        assert!(!read.on_origin, "the branch was never pushed");
        assert!(removed_branch(&idx, None, &dir, "no-such-worktree").is_none());

        // pushed: this copy has origin/feat/login now
        git_in(&dir, &["push", "origin", "feat/login"]).expect("push branch");
        let read = removed_branch(&idx, None, &dir, "login").expect("read");
        assert!(read.on_origin, "the branch is on origin");
        assert!(!read.in_base, "pushed, and still not in the base");

        // the base takes the branch: what is read now says so
        git_in(&dir, &["merge", "--ff-only", "feat/login"]).expect("merge");
        git_in(&dir, &["push", "origin", "main"]).expect("push main");
        let read = removed_branch(&idx, None, &dir, "login").expect("read");
        assert!(read.in_base, "the base holds the branch");
        let _ = fs::remove_dir_all(base);
    }

    fn feature_at(name: &str, branch: &str) -> worktree::Feature {
        worktree::Feature {
            name: name.to_owned(),
            path: PathBuf::from(name),
            branch: Some(branch.to_owned()),
            missing: false,
            dirty: Some(0),
            merged: false,
            ahead: 1,
            pushed: true,
            gone: false,
            leftover: false,
        }
    }

    #[test]
    fn deliver_finds_the_branch_as_kind_slash_name() {
        let all = [
            feature_at("o_app_login", "feat/login"),
            feature_at("o_app_other", "fix/other"),
            feature_at("o_app_x_login", "fix/login"),
        ];
        let fix = find_feature(&all, "login", "fix").expect("found");
        assert_eq!(fix.branch.as_deref(), Some("fix/login"));
        let feat = find_feature(&all, "login", "feat").expect("found");
        assert_eq!(feat.branch.as_deref(), Some("feat/login"));
        // the one folder of that name is of another kind: it is another feature (BUG-199)
        let only = [feature_at("o_app_other", "fix/other")];
        assert!(find_feature(&only, "other", "feat").is_none());
        assert!(find_feature(&only, "missing", "fix").is_none());
        let two = [
            feature_at("o_app_login", "docs/login"),
            feature_at("o_app_x_login", "fix/login"),
        ];
        assert!(find_feature(&two, "login", "feat").is_none());
        // a folder that only ends in the name belongs to another feature
        let longer = [feature_at("o_app_sso-login", "feat/sso-login")];
        assert!(find_feature(&longer, "login", "feat").is_none());
    }

    /// The branch is merged into `main` on the remote by another clone and this clone has not fetched: `--done` brings
    /// `origin` up to date before it judges, so the branch is deleted and not kept as "ahead of origin/main".
    #[test]
    fn done_fetches_origin_before_judging_a_branch_merged_elsewhere() {
        let (base, dir, wt, remote) = delivery("done-fetch");
        git_in(&wt, &["push", "origin", "feat/login"]).expect("push");
        // another clone merges the branch into main and pushes; here, the same effect on the bare remote
        git_in(
            &remote,
            &["update-ref", "refs/heads/main", "refs/heads/feat/login"],
        )
        .expect("merge elsewhere");
        let ask = FeatureAsk {
            from: None,
            done: true,
            harness: None,
            kind: Some("feat"),
            check: false,
            estimate: None,
            owner: None,
            interactive: false,
        };
        let mut idx = index::Index::open_in_memory().expect("index");
        feature(None, Some(&dir.to_string_lossy()), "login", &ask, &mut idx).expect("done");
        let repo = git2::Repository::open(&dir).expect("open");
        assert!(
            repo.find_branch("feat/login", git2::BranchType::Local)
                .is_err(),
            "la rama feat/login se queda: se juzgó contra un origin/main sin traer"
        );
        let _ = fs::remove_dir_all(base);
    }

    /// A branch another clone pushed to `origin` that this clone never fetched: `--check` says it exists and would be
    /// reopened, and writes nothing (BUG-64).
    #[test]
    fn check_sees_a_branch_pushed_by_another_clone_without_fetching() {
        let (base, dir, wt, remote) = delivery("check-unfetched");
        git_in(
            &dir,
            &["worktree", "remove", "--force", &wt.to_string_lossy()],
        )
        .expect("remove wt");
        let other = base.join("other");
        git_in(
            &base,
            &["clone", &remote.to_string_lossy(), &other.to_string_lossy()],
        )
        .expect("clone");
        let orepo = git2::Repository::open(&other).expect("open other");
        commit(&orepo, &other, "fetch-c.txt");
        git_in(&other, &["push", "origin", "HEAD:refs/heads/docs/fetch-c"]).expect("push");
        let repo = git2::Repository::open(&dir).expect("open");
        let root = base.join("wts");
        let on_origin = origin_kinds(&repo, "fetch-c");
        let v = check_verdict(&repo, "fetch-c", "docs", None, &root, &on_origin).expect("verdict");
        assert_eq!(v.refusal, None);
        assert!(
            v.reopen,
            "la rama docs/fetch-c está en origin y --check no la vio: {v:?}"
        );
        assert!(!v.folder.exists(), "--check hizo la carpeta");
        assert!(
            repo.find_branch("docs/fetch-c", git2::BranchType::Local)
                .is_err(),
            "--check hizo la rama local"
        );
        assert!(
            repo.find_reference("refs/remotes/origin/docs/fetch-c")
                .is_err(),
            "--check trajo origin"
        );
        let _ = fs::remove_dir_all(base);
    }

    /// What `--check` prints for `name` in the repository at `dir`, worktrees made under `<base>\wts`.
    fn said(dir: &Path, base: &Path, name: &str, kind: Option<&str>, from: Option<&str>) -> String {
        let repo = git2::Repository::open(dir).expect("open");
        let idx = index::Index::open_in_memory().expect("index");
        let ask = CheckAsk {
            name,
            kind,
            from,
            estimate: Some("1h"),
        };
        check_said(&idx, None, &repo, dir, &ask, &base.join("wts"))
            .expect("check")
            .0
    }

    /// `delivery`'s repository with its open worktree removed, and a second clone of its remote.
    fn delivery_with_other(name: &str) -> (PathBuf, PathBuf, PathBuf, PathBuf, PathBuf) {
        let (base, dir, wt, remote) = delivery(name);
        git_in(
            &dir,
            &["worktree", "remove", "--force", &wt.to_string_lossy()],
        )
        .expect("remove wt");
        let other = base.join("other");
        git_in(
            &base,
            &["clone", &remote.to_string_lossy(), &other.to_string_lossy()],
        )
        .expect("clone");
        let orepo = git2::Repository::open(&other).expect("open other");
        commit(&orepo, &other, &format!("{name}.txt"));
        (base, dir, wt, remote, other)
    }

    /// BUG-136 (a): the line about open worktrees names each one's owner, the owner of the open workstream of its
    /// branch, or says there is none; with no worktree open there is no line.
    #[test]
    fn the_open_line_names_the_owner_of_each_worktree_or_says_there_is_none() {
        let base = scratch("open-owners");
        let dir = base.join("app");
        let repo = init(&dir, "main");
        commit(&repo, &dir, "a.txt");
        let mut idx = index::Index::open_in_memory().expect("index");
        let label = workstream_repo(None, &repo).expect("label");
        assert_eq!(open_line(&idx, &label, &repo).expect("line"), None);
        let root = base.join("wts");
        worktree::start(&repo, "one", None, &root).expect("start one");
        worktree::start(&repo, "two", None, &root).expect("start two");
        idx.open_workstream(&label, "feat/one", "ana", now(), 3_600)
            .expect("workstream");
        let line = open_line(&idx, &label, &repo)
            .expect("line")
            .expect("a line: two are open");
        assert!(line.contains("ya tiene 2 abiertos"), "{line}");
        assert!(line.contains("_one (ana)"), "{line}");
        assert!(line.contains("_two (sin dueño registrado)"), "{line}");
        let _ = fs::remove_dir_all(base);
    }

    /// BUG-152: a branch another clone pushed after this clone's last fetch is found by `--check` with no `--kind`
    /// (`fix/kin-a`, not a new `feat/kin-a`), and `--check` leaves no new reference here.
    #[test]
    fn check_without_a_kind_finds_a_branch_another_clone_pushed_after_the_last_fetch() {
        let (base, dir, _wt, _remote, other) = delivery_with_other("kin-a");
        git_in(&other, &["push", "origin", "HEAD:refs/heads/fix/kin-a"]).expect("push");
        let text = said(&dir, &base, "kin-a", None, None);
        assert!(
            text.contains("fix/kin-a  existe: se reabre"),
            "no se vio fix/kin-a, que está en origin: {text}"
        );
        let repo = git2::Repository::open(&dir).expect("open");
        assert!(
            repo.find_reference("refs/remotes/origin/fix/kin-a")
                .is_err(),
            "--check trajo origin"
        );
        assert!(
            repo.find_branch("fix/kin-a", git2::BranchType::Local)
                .is_err(),
            "--check hizo la rama local"
        );
        let _ = fs::remove_dir_all(base);
    }

    /// BUG-152: `git ls-remote fix/kin-d` matches the end of a name, so `copia/a/fix/kin-d` answered for `fix/kin-d`:
    /// with `--kind fix` that branch is not said to exist.
    #[test]
    fn check_with_a_kind_does_not_take_a_longer_branch_name_for_the_one_asked() {
        let (base, dir, _wt, _remote, other) = delivery_with_other("kin-d1");
        git_in(
            &other,
            &["push", "origin", "HEAD:refs/heads/copia/a/fix/kin-d"],
        )
        .expect("push");
        let text = said(&dir, &base, "kin-d", Some("fix"), None);
        assert!(
            text.contains("sí  fix/kin-d  en") && !text.contains("existe"),
            "copia/a/fix/kin-d se tomó por fix/kin-d: {text}"
        );
        let _ = fs::remove_dir_all(base);
    }

    /// BUG-152, same row without `--kind`: the longer name is not a branch of any kind of `kin-d`.
    #[test]
    fn check_without_a_kind_does_not_take_a_longer_branch_name_for_a_branch_of_that_name() {
        let (base, dir, _wt, _remote, other) = delivery_with_other("kin-d2");
        git_in(
            &other,
            &["push", "origin", "HEAD:refs/heads/copia/a/fix/kin-d"],
        )
        .expect("push");
        let text = said(&dir, &base, "kin-d", None, None);
        assert!(
            !text.contains("existe") && !text.contains("fix/kin-d"),
            "copia/a/fix/kin-d se tomó por una rama de kin-d: {text}"
        );
        let _ = fs::remove_dir_all(base);
    }

    /// BUG-152: `--done` takes the kind of the worktree that answers to the name. `fix/kin-c` is open here and
    /// `docs/kin-c`, another session's, is on origin and fetched: `--done` with no kind ends `fix/kin-c`, it does not
    /// refuse for the two kinds.
    #[test]
    fn done_without_a_kind_ends_the_worktree_and_ignores_another_kind_on_origin() {
        let (base, dir, _wt, _remote, other) = delivery_with_other("kin-c");
        let repo = git2::Repository::open(&dir).expect("open");
        let f =
            worktree::start_kind(&repo, "kin-c", "fix", None, &base.join("wts")).expect("start");
        git_in(&other, &["push", "origin", "HEAD:refs/heads/docs/kin-c"]).expect("push");
        git_in(&dir, &["fetch", "origin"]).expect("fetch");
        let mut idx = index::Index::open_in_memory().expect("index");
        let ask = FeatureAsk {
            from: None,
            done: true,
            harness: None,
            kind: None,
            check: false,
            estimate: None,
            owner: None,
            interactive: false,
        };
        feature(None, Some(&dir.to_string_lossy()), "kin-c", &ask, &mut idx)
            .expect("--done refuses for the two kinds of kin-c");
        assert!(!f.path.exists(), "la carpeta de fix/kin-c sigue");
        let _ = fs::remove_dir_all(base);
    }

    /// BUG-152: `--deliver` with no kind takes the kind of the worktree that answers to the name (`fix/dk-a`), not
    /// of another kind's branch of that name on origin (`docs/dk-a`, fetched); with no worktree, the kind of the
    /// branch origin holds.
    #[test]
    fn deliver_without_a_kind_takes_the_kind_of_the_worktree_of_that_name() {
        let (base, dir, _wt, _remote, other) = delivery_with_other("dk-a");
        let repo = git2::Repository::open(&dir).expect("open");
        worktree::start_kind(&repo, "dk-a", "fix", None, &base.join("wts")).expect("start");
        git_in(
            &other,
            &[
                "push",
                "origin",
                "HEAD:refs/heads/docs/dk-a",
                "HEAD:refs/heads/chore/dk-b",
            ],
        )
        .expect("push");
        git_in(&dir, &["fetch", "origin"]).expect("fetch");
        let all = worktree::list(&repo).expect("list");
        assert_eq!(
            deliver_kind(&repo, &all, "dk-a", None).expect("the worktree's kind"),
            "fix"
        );
        assert_eq!(
            deliver_kind(&repo, &all, "dk-a", Some("docs")).expect("given"),
            "docs"
        );
        assert_eq!(
            deliver_kind(&repo, &all, "dk-b", None).expect("the kind on origin"),
            "chore"
        );
        let _ = fs::remove_dir_all(base);
    }

    /// BUG-152: with `origin` unreachable `--check` answers from what this clone knows (a local `fix/kin-e`).
    /// Passes today: it guards the fallback; the line on stderr has no seam to read it.
    #[test]
    fn check_answers_from_this_clone_when_origin_cannot_be_reached() {
        let (base, dir, _wt, remote, _other) = delivery_with_other("kin-e");
        git_in(&dir, &["branch", "fix/kin-e", "main"]).expect("branch");
        fs::remove_dir_all(&remote).expect("origin gone");
        let text = said(&dir, &base, "kin-e", None, None);
        assert!(
            text.contains("fix/kin-e  existe: se reabre"),
            "sin origin no se contestó con lo de esta copia: {text}"
        );
        let _ = fs::remove_dir_all(base);
    }

    /// B-90 (c): the command `--check` prints keeps the `--from` it was given.
    #[test]
    fn check_prints_a_command_that_keeps_from() {
        let (base, dir, _wt, _remote, _other) = delivery_with_other("from-a");
        let text = said(&dir, &base, "from-a", Some("docs"), Some("main"));
        assert!(
            text.contains("créala con:") && text.contains("--from main"),
            "el comando impreso perdió --from: {text}"
        );
        let _ = fs::remove_dir_all(base);
    }

    /// B-90 (d): with `origin/<base>` known, `--check` and a creation say the branch starts from `origin/<base>`.
    #[test]
    fn check_and_a_creation_say_where_the_branch_starts_when_it_is_the_remote_base() {
        let (base, dir, _wt, _remote, _other) = delivery_with_other("from-b");
        let text = said(&dir, &base, "from-b", Some("docs"), None);
        assert!(
            text.contains("desde origin/main"),
            "--check dice la base y no de dónde parte: {text}"
        );
        let repo = git2::Repository::open(&dir).expect("open");
        let f =
            worktree::start_kind(&repo, "from-b", "docs", None, &base.join("wts")).expect("start");
        let made = made_said(&repo, "docs/from-b", &f.path, false, None);
        assert!(
            made.contains("desde origin/main"),
            "la creación dice la base y no de dónde parte: {made}"
        );
        let _ = fs::remove_dir_all(base);
    }

    /// B-90 (d): with no remote the branch starts from the local base, said `desde <base>`. Passes today: it guards
    /// the case the change must keep.
    #[test]
    fn check_and_a_creation_say_the_local_base_when_there_is_no_remote() {
        let base = scratch("from-c");
        let dir = base.join("app");
        let repo = init(&dir, "main");
        commit(&repo, &dir, "a.txt");
        let text = said(&dir, &base, "from-c", Some("docs"), None);
        assert!(
            text.contains("desde main") && !text.contains("origin/"),
            "{text}"
        );
        let f =
            worktree::start_kind(&repo, "from-c", "docs", None, &base.join("wts")).expect("start");
        let made = made_said(&repo, "docs/from-c", &f.path, false, None);
        assert!(
            made.contains("desde main") && !made.contains("origin/"),
            "{made}"
        );
        let _ = fs::remove_dir_all(base);
    }

    /// BUG-127 (c): a branch merged into `main` on the remote by another clone is judged against the remote's tip, and
    /// the listing says when this copy's `origin/main` is not that tip.
    #[test]
    fn janitor_judges_against_origin_main_and_warns_when_the_copy_is_behind_the_remote() {
        let (base, dir, wt, remote) = delivery("jan-origin");
        git_in(
            &dir,
            &["worktree", "remove", "--force", &wt.to_string_lossy()],
        )
        .expect("rm wt");
        git_in(&dir, &["branch", "docs/fetch-d", "feat/login"]).expect("branch");
        git_in(&dir, &["push", "origin", "docs/fetch-d"]).expect("push");
        let opts = JanitorOpts {
            stale_days: 90,
            ..JanitorOpts::default()
        };
        let quiet = janitor(None, &[dir.to_string_lossy().into_owned()], &opts).expect("janitor");
        assert!(!quiet.out.contains("aviso: origin/main"), "{}", quiet.out);
        // another clone merges the branch into main and pushes; here, the same effect on the bare remote
        git_in(
            &remote,
            &["update-ref", "refs/heads/main", "refs/heads/docs/fetch-d"],
        )
        .expect("merge elsewhere");
        let answer = janitor(None, &[dir.to_string_lossy().into_owned()], &opts).expect("janitor");
        assert!(
            answer
                .out
                .contains("aviso: origin/main de esta copia no es la punta del remoto"),
            "{}",
            answer.out
        );
        let swept = JanitorOpts {
            sweep: true,
            ..opts
        };
        let answer = janitor(None, &[dir.to_string_lossy().into_owned()], &swept).expect("sweep");
        assert!(answer.out.contains("ya en la base"), "{}", answer.out);
        let repo = git2::Repository::open(&dir).expect("open");
        assert!(
            repo.find_branch("docs/fetch-d", git2::BranchType::Local)
                .is_err(),
            "la rama sigue: {}",
            answer.out
        );
        let _ = fs::remove_dir_all(base);
    }

    /// The remote's `main` moves after this clone's last fetch: a new feature starts at the remote's tip, with or
    /// without `--from main`, and `--from origin/main` is taken as given (BUG-117 c, BUG-84, BUG-91 a).
    #[test]
    fn feature_fetches_origin_before_starting_from_the_base() {
        let (base, dir, wt, remote) = delivery("feature-fetch");
        // the open worktree of `delivery` would count against the limit: end it, keeping nothing of it
        git_in(
            &dir,
            &["worktree", "remove", "--force", &wt.to_string_lossy()],
        )
        .expect("remove wt");
        // another clone pushes a new commit to main; this clone has not fetched
        let other = base.join("other");
        git_in(
            &base,
            &["clone", &remote.to_string_lossy(), &other.to_string_lossy()],
        )
        .expect("clone");
        let orepo = git2::Repository::open(&other).expect("open other");
        commit(&orepo, &other, "moved.txt");
        git_in(&other, &["push", "origin", "main"]).expect("push moved");
        let tip = git_in(&remote, &["rev-parse", "refs/heads/main"])
            .expect("remote tip")
            .trim()
            .to_owned();
        let stale = git_in(&dir, &["rev-parse", "refs/remotes/origin/main"])
            .expect("local origin/main")
            .trim()
            .to_owned();
        assert_ne!(
            tip, stale,
            "la prueba necesita un origin/main local atrasado"
        );
        let mut idx = index::Index::open_in_memory().expect("index");
        for (name, from) in [("sin-from", None), ("con-from", Some("main"))] {
            let ask = FeatureAsk {
                from,
                done: false,
                harness: None,
                kind: Some("feat"),
                check: false,
                estimate: Some("1h"),
                owner: None,
                interactive: false,
            };
            feature(None, Some(&dir.to_string_lossy()), name, &ask, &mut idx).expect("feature");
            let head = git_in(&dir, &["rev-parse", &format!("refs/heads/feat/{name}")])
                .expect("branch")
                .trim()
                .to_owned();
            assert_eq!(
                head, tip,
                "feat/{name} no empezó en la punta de origin/main"
            );
            git_in(&dir, &["worktree", "prune"]).expect("prune");
            let wts = git_in(&dir, &["worktree", "list", "--porcelain"]).expect("list");
            for l in wts.lines().filter_map(|l| l.strip_prefix("worktree ")) {
                if Path::new(l) != dir {
                    git_in(&dir, &["worktree", "remove", "--force", l]).expect("remove made");
                }
            }
        }
        let ask = FeatureAsk {
            from: Some("origin/main"),
            done: false,
            harness: None,
            kind: Some("feat"),
            check: false,
            estimate: Some("1h"),
            owner: None,
            interactive: false,
        };
        feature(None, Some(&dir.to_string_lossy()), "dado", &ask, &mut idx).expect("feature given");
        let head = git_in(&dir, &["rev-parse", "refs/heads/feat/dado"])
            .expect("branch")
            .trim()
            .to_owned();
        assert_eq!(head, tip, "--from origin/main cambió de comportamiento");
        let _ = fs::remove_dir_all(base);
    }

    fn feature_ask<'a>(done: bool, check: bool, estimate: Option<&'a str>) -> FeatureAsk<'a> {
        FeatureAsk {
            from: None,
            done,
            harness: None,
            kind: Some("feat"),
            check,
            estimate,
            owner: Some("ana"),
            interactive: false,
        }
    }

    #[test]
    fn feature_opens_a_workstream_with_its_estimate_and_done_closes_it() {
        let base = scratch("ws-feature");
        let dir = base.join("app");
        let repo = init(&dir, "main");
        commit(&repo, &dir, "a.txt");
        let mut idx = index::Index::open_in_memory().expect("index");
        let label = workstream_repo(None, &repo).expect("label");
        let d = dir.to_string_lossy().into_owned();
        feature(
            None,
            Some(d.as_str()),
            "ws",
            &feature_ask(false, false, Some("2h")),
            &mut idx,
        )
        .expect("feature");
        let open = idx.open_workstreams(Some(&label)).expect("rows");
        assert_eq!(open.len(), 1, "{open:?}");
        assert_eq!(open[0].branch, "feat/ws");
        assert_eq!(open[0].owner, "ana");
        assert_eq!(open[0].estimate_secs, 7_200);
        assert_eq!(open[0].due, open[0].opened + 7_200);
        feature(
            None,
            Some(d.as_str()),
            "ws",
            &feature_ask(true, false, None),
            &mut idx,
        )
        .expect("done");
        assert!(idx.open_workstreams(Some(&label)).expect("rows").is_empty());
        let all = idx.workstream_history(&label).expect("history");
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].how.as_deref(), Some("done"));
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn done_without_the_kind_closes_the_workstream_of_a_docs_branch() {
        // seen 2026-12-16 on a scratch home: `feature ws-a --kind docs --estimate 1m`, then `feature ws-a --done`
        // (no --kind, so the default `feat`) left `docs/ws-a` open and claimed
        let base = scratch("ws-done-kind");
        let dir = base.join("app");
        let repo = init(&dir, "main");
        commit(&repo, &dir, "a.txt");
        let mut idx = index::Index::open_in_memory().expect("index");
        let label = workstream_repo(None, &repo).expect("label");
        let d = dir.to_string_lossy().into_owned();
        let mut open_docs = feature_ask(false, false, Some("1h"));
        open_docs.kind = Some("docs");
        feature(None, Some(d.as_str()), "ws", &open_docs, &mut idx).expect("feature");
        feature(
            None,
            Some(d.as_str()),
            "ws",
            &feature_ask(true, false, None),
            &mut idx,
        )
        .expect("done");
        let open = idx.open_workstreams(Some(&label)).expect("rows");
        assert!(
            open.is_empty(),
            "docs/ws stayed open after --done without --kind: {open:?}"
        );
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn feature_without_an_estimate_and_without_a_terminal_makes_nothing() {
        let base = scratch("ws-refuse");
        let dir = base.join("app");
        let repo = init(&dir, "main");
        commit(&repo, &dir, "a.txt");
        let mut idx = index::Index::open_in_memory().expect("index");
        let d = dir.to_string_lossy().into_owned();
        let err = feature(
            None,
            Some(d.as_str()),
            "ws",
            &feature_ask(false, false, None),
            &mut idx,
        )
        .expect_err("refused");
        assert!(format!("{err}").contains("falta --estimate"), "{err}");
        assert!(
            repo.find_branch("feat/ws", git2::BranchType::Local)
                .is_err(),
            "no branch was made"
        );
        assert!(idx.open_workstreams(None).expect("rows").is_empty());
        feature(
            None,
            Some(d.as_str()),
            "ws",
            &feature_ask(false, true, None),
            &mut idx,
        )
        .expect("--check asks nothing");
        assert!(idx.open_workstreams(None).expect("rows").is_empty());
        assert!(
            repo.find_branch("feat/ws", git2::BranchType::Local)
                .is_err(),
            "--check made nothing"
        );
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn deliver_closes_the_workstream_as_delivered_or_merged() {
        for (merge, how) in [(false, "delivered"), (true, "merged")] {
            let (base, dir, wt, remote) = delivery(&format!("ws-deliver-{merge}"));
            git_in(&wt, &["push", "origin", "feat/login"]).expect("push");
            let mut idx = index::Index::open_in_memory().expect("index");
            let main = git2::Repository::open(&dir).expect("open");
            let label = workstream_repo(None, &main).expect("label");
            idx.open_workstream(&label, "feat/login", "ana", 10, 60)
                .expect("open");
            let open = PrInfo {
                number: 3,
                url: "https://example.invalid/pull/3".into(),
            };
            let forge = FakeForge::new(&remote, Some(open), false);
            deliver_in(&dir, merge, &forge, &mut idx).expect("delivered");
            assert!(idx.open_workstreams(Some(&label)).expect("rows").is_empty());
            let all = idx.workstream_history(&label).expect("history");
            assert_eq!(all.len(), 1);
            assert_eq!(all[0].how.as_deref(), Some(how));
            let _ = fs::remove_dir_all(base);
        }
    }

    #[test]
    fn the_repository_is_named_by_its_folder_with_forward_slashes() {
        let base = scratch("ws-label");
        let dir = base.join("app");
        let repo = init(&dir, "main");
        let label = workstream_repo(None, &repo).expect("label");
        assert!(label.ends_with("/app"), "{label}");
        assert!(!label.contains('\\') && !label.ends_with('/'), "{label}");
        let home = workstream_repo(Some(&base), &repo).expect("under home");
        assert_eq!(home, "app");
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn deliver_refuses_uncommitted_files_and_an_unpushed_branch() {
        let (base, dir, wt, remote) = delivery("deliver-refuse");
        let mut idx = index::Index::open_in_memory().expect("index");
        let forge = FakeForge::new(&remote, None, false);
        let err = deliver_in(&dir, false, &forge, &mut idx).expect_err("unpushed");
        assert!(format!("{err}").contains("git push"), "{err}");
        git_in(&wt, &["push", "origin", "feat/login"]).expect("push");
        fs::write(wt.join("loose.txt"), "x").expect("write");
        let err = deliver_in(&dir, false, &forge, &mut idx).expect_err("dirty");
        assert!(format!("{err}").contains("sin commit"), "{err}");
        assert!(forge.created.borrow().is_empty() && wt.exists());
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn deliver_without_a_worktree_merges_the_pushed_branch_through_its_open_pull_request() {
        let (base, dir, wt, remote) = delivery("deliver-remote");
        git_in(&wt, &["push", "origin", "feat/login"]).expect("push");
        git_in(&dir, &["worktree", "remove", &wt.to_string_lossy()]).expect("remove wt");
        let mut idx = index::Index::open_in_memory().expect("index");
        let none = FakeForge::new(&remote, None, false);
        let err = deliver_in(&dir, true, &none, &mut idx).expect_err("no pull request");
        assert!(format!("{err}").contains("sin pull request"), "{err}");
        assert_eq!(none.merges.get(), 0);
        let open = PrInfo {
            number: 5,
            url: "https://example.invalid/pull/5".into(),
        };
        let forge = FakeForge::new(&remote, Some(open), false);
        let said = deliver_in(&dir, true, &forge, &mut idx).expect("delivered");
        assert_eq!(forge.merges.get(), 1, "{said}");
        assert!(said.contains("sin worktree"), "{said}");
        assert!(said.contains("borrada en origin"), "{said}");
        let left = git_in(&dir, &["ls-remote", "origin", "refs/heads/feat/login"]).expect("ls");
        assert!(left.trim().is_empty(), "{left}");
        let _ = fs::remove_dir_all(base);
    }

    /// `delivery` with `feat/login` pushed and its folder removed, as `--done` leaves it while a review waits.
    fn delivery_without_folder(name: &str) -> (PathBuf, PathBuf, PathBuf) {
        let (base, dir, wt, remote) = delivery(name);
        git_in(&wt, &["push", "origin", "feat/login"]).expect("push");
        git_in(&dir, &["worktree", "remove", &wt.to_string_lossy()]).expect("remove wt");
        (base, dir, remote)
    }

    fn has_login(dir: &Path) -> bool {
        has(&git2::Repository::open(dir).expect("open"), "feat/login")
    }

    /// Wave 2 item 2.1 (BUG-178): merged or squashed, the local branch goes with the delivery; with none, no line.
    #[test]
    fn deliver_without_a_worktree_deletes_the_local_branch_the_base_holds() {
        for squash in [false, true] {
            let (base, dir, remote) = delivery_without_folder(&format!("local-gone-{squash}"));
            let mut forge = FakeForge::new(&remote, Some(pr_five()), false);
            if squash {
                forge = forge.squashing();
            }
            let mut idx = index::Index::open_in_memory().expect("index");
            let said = deliver_in(&dir, true, &forge, &mut idx).expect("delivered");
            assert!(
                said.lines().any(|l| l == "rama feat/login borrada"),
                "{said}"
            );
            assert!(!has_login(&dir), "{said}");
            let _ = fs::remove_dir_all(base);
        }

        let (base, dir, remote) = delivery_without_folder("local-none");
        git_in(&dir, &["branch", "-D", "feat/login"]).expect("delete");
        let forge = FakeForge::new(&remote, Some(pr_five()), false);
        let mut idx = index::Index::open_in_memory().expect("index");
        let said = deliver_in(&dir, true, &forge, &mut idx).expect("delivered");
        assert!(
            !said.contains("rama local") && !said.lines().any(|l| l == "rama feat/login borrada"),
            "{said}"
        );
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn deliver_without_a_worktree_keeps_and_names_a_branch_with_a_commit_not_pushed() {
        let (base, dir, wt, remote) = delivery("local-ahead");
        git_in(&wt, &["push", "origin", "feat/login"]).expect("push");
        commit(
            &git2::Repository::open(&wt).expect("open wt"),
            &wt,
            "later.txt",
        );
        git_in(&dir, &["worktree", "remove", &wt.to_string_lossy()]).expect("remove wt");
        let forge = FakeForge::new(&remote, Some(pr_five()), false);
        let mut idx = index::Index::open_in_memory().expect("index");
        let said = deliver_in(&dir, true, &forge, &mut idx).expect("delivered");
        assert!(
            said.contains("la rama feat/login tiene 1 commits que origin/main no tiene: se queda"),
            "{said}"
        );
        assert!(has_login(&dir), "{said}");
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn deliver_without_a_worktree_keeps_a_branch_checked_out_somewhere_and_goes_on() {
        let (base, dir, remote) = delivery_without_folder("local-in-main");
        git_in(&dir, &["checkout", "feat/login"]).expect("checkout");
        let forge = FakeForge::new(&remote, Some(pr_five()), false);
        let mut idx = index::Index::open_in_memory().expect("index");
        let said = deliver_in(&dir, true, &forge, &mut idx).expect("delivered");
        assert!(
            said.contains("la rama feat/login es la del checkout principal"),
            "{said}"
        );
        assert!(said.contains("borrada en origin"), "{said}");
        assert!(has_login(&dir), "{said}");
        let _ = fs::remove_dir_all(base);

        // a worktree whose folder does not end in the name
        let (base, dir, remote) = delivery_without_folder("local-elsewhere");
        let other = base.join("wts").join("elsewhere");
        git_in(
            &dir,
            &["worktree", "add", &other.to_string_lossy(), "feat/login"],
        )
        .expect("add");
        let forge = FakeForge::new(&remote, Some(pr_five()), false);
        let said = deliver_in(&dir, true, &forge, &mut idx).expect("delivered");
        assert!(
            said.contains("la rama feat/login está puesta en un worktree: se queda"),
            "{said}"
        );
        assert!(has_login(&dir) && other.exists(), "{said}");
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn deliver_without_a_worktree_leaves_a_folder_of_the_same_name_and_another_kind() {
        let (base, dir, remote) = delivery_without_folder("local-other-kind");
        let docs = base.join("wts").join("other_login");
        git_in(
            &dir,
            &[
                "worktree",
                "add",
                &docs.to_string_lossy(),
                "-b",
                "docs/login",
            ],
        )
        .expect("add");
        let forge = FakeForge::new(&remote, Some(pr_five()), false);
        let mut idx = index::Index::open_in_memory().expect("index");
        let said = deliver_in(&dir, true, &forge, &mut idx).expect("delivered");
        let main = git2::Repository::open(&dir).expect("open");
        assert!(!has_login(&dir), "{said}");
        assert!(docs.exists() && has(&main, "docs/login"), "{said}");
        let _ = fs::remove_dir_all(base);
    }

    /// BUG-200: the delivery ends the folder it delivered, not the first one whose name ends the same.
    #[test]
    fn deliver_ends_its_own_folder_and_not_one_of_the_same_name_and_another_kind() {
        let (base, dir, wt, remote) = delivery("own-folder");
        git_in(&wt, &["push", "origin", "feat/login"]).expect("push");
        // git lists it before the folder of `feat/login`
        let docs = base.join("wts").join("a-login");
        git_in(
            &dir,
            &[
                "worktree",
                "add",
                &docs.to_string_lossy(),
                "-b",
                "docs/login",
            ],
        )
        .expect("add");
        let forge = FakeForge::new(&remote, Some(pr_five()), false);
        let mut idx = index::Index::open_in_memory().expect("index");
        let said = deliver_in(&dir, true, &forge, &mut idx).expect("delivered");
        assert!(!wt.exists() && !has_login(&dir), "{said}");
        let main = git2::Repository::open(&dir).expect("open");
        assert!(docs.exists() && has(&main, "docs/login"), "{said}");
        let _ = fs::remove_dir_all(base);
    }

    /// Wave 2 item 2.2 (BUG-178): a pull request into another base is not merged, with or without a folder.
    #[test]
    fn deliver_refuses_a_pull_request_into_another_base_before_any_merge() {
        for with_folder in [true, false] {
            let (base, dir, wt, remote) = delivery(&format!("other-base-{with_folder}"));
            git_in(&wt, &["push", "origin", "feat/login"]).expect("push");
            if !with_folder {
                git_in(&dir, &["worktree", "remove", &wt.to_string_lossy()]).expect("remove wt");
            }
            let forge = FakeForge::new(&remote, Some(pr_five()), false).into_base("release");
            let mut idx = index::Index::open_in_memory().expect("index");
            let err = deliver_in(&dir, true, &forge, &mut idx).expect_err("other base");
            assert!(
                format!("{err}").contains("apunta a release, no a main"),
                "{err}"
            );
            assert_eq!(forge.merges.get(), 0);
            assert_eq!(wt.exists(), with_folder);
            assert!(has_login(&dir));
            let left = git_in(&dir, &["ls-remote", "origin", "refs/heads/feat/login"]).expect("ls");
            assert!(!left.trim().is_empty(), "{left}");

            let said = deliver_in(&dir, false, &forge, &mut idx).expect("without --merge");
            assert!(said.contains("(contra release)"), "{said}");
            assert_eq!(forge.merges.get(), 0);
            let _ = fs::remove_dir_all(base);
        }
    }

    #[test]
    fn deliver_opens_a_pull_request_or_reuses_the_open_one() {
        let (base, dir, wt, remote) = delivery("deliver-pr");
        git_in(&wt, &["push", "origin", "feat/login"]).expect("push");
        let mut idx = index::Index::open_in_memory().expect("index");
        let forge = FakeForge::new(&remote, None, false);
        let said = deliver_in(&dir, false, &forge, &mut idx).expect("delivered");
        {
            let created = forge.created.borrow();
            assert_eq!(created.len(), 1, "{said}");
            assert_eq!(created[0].0, "feat/login");
            assert_eq!(created[0].1, "main");
            assert_eq!(created[0].2, "c");
            assert_eq!(
                created[0].3, "c",
                "the commits the base lacks, one per line"
            );
        }
        assert!(said.contains("pull/7"), "{said}");
        let _ = fs::remove_dir_all(&base);

        let (base, dir, wt, remote) = delivery("deliver-reuse");
        git_in(&wt, &["push", "origin", "feat/login"]).expect("push");
        let open = PrInfo {
            number: 3,
            url: "https://example.invalid/pull/3".into(),
        };
        let forge = FakeForge::new(&remote, Some(open), false);
        let said = deliver_in(&dir, false, &forge, &mut idx).expect("delivered");
        assert!(forge.created.borrow().is_empty(), "{said}");
        assert!(said.contains("pull/3"), "{said}");
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn deliver_without_merge_removes_the_worktree_and_keeps_the_branch() {
        let (base, dir, wt, remote) = delivery("deliver-nomerge");
        git_in(&wt, &["push", "origin", "feat/login"]).expect("push");
        let mut idx = index::Index::open_in_memory().expect("index");
        let forge = FakeForge::new(&remote, None, false);
        let said = deliver_in(&dir, false, &forge, &mut idx).expect("delivered");
        assert_eq!(forge.merges.get(), 0);
        assert!(!wt.exists(), "{said}");
        assert!(has(
            &git2::Repository::open(&dir).expect("open"),
            "feat/login"
        ));
        assert!(said.contains("se queda"), "{said}");
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn deliver_with_merge_updates_the_base_and_removes_worktree_and_branch() {
        let (base, dir, wt, remote) = delivery("deliver-merge");
        git_in(&wt, &["push", "origin", "feat/login"]).expect("push");
        let mut idx = index::Index::open_in_memory().expect("index");
        let forge = FakeForge::new(&remote, None, false);
        let said = deliver_in(&dir, true, &forge, &mut idx).expect("delivered");
        assert_eq!(forge.merges.get(), 1);
        assert!(
            dir.join("login.txt").exists(),
            "base fast-forwarded: {said}"
        );
        assert!(!wt.exists(), "{said}");
        assert!(!has(
            &git2::Repository::open(&dir).expect("open"),
            "feat/login"
        ));
        assert_eq!(idx.repositories().expect("rows").len(), 1, "{said}");
        let _ = fs::remove_dir_all(base);
    }

    /// BUG-157: with a worktree, `--deliver --merge` deletes the branch on origin once merged; without `--merge`, or
    /// with a refused merge, the remote branch stays.
    #[test]
    fn deliver_with_merge_deletes_the_remote_branch_and_without_merge_keeps_it() {
        let (base, dir, wt, remote) = delivery("deliver-remote-branch");
        git_in(&wt, &["push", "origin", "feat/login"]).expect("push");
        let mut idx = index::Index::open_in_memory().expect("index");
        let forge = FakeForge::new(&remote, None, true);
        deliver_in(&dir, true, &forge, &mut idx).expect_err("refused");
        let left = git_in(&dir, &["ls-remote", "origin", "refs/heads/feat/login"]).expect("ls");
        assert!(!left.trim().is_empty(), "a refused merge deleted it");
        let forge = FakeForge::new(&remote, None, false);
        let said = deliver_in(&dir, true, &forge, &mut idx).expect("delivered");
        assert!(said.contains("borrada en origin"), "{said}");
        let left = git_in(&dir, &["ls-remote", "origin", "refs/heads/feat/login"]).expect("ls");
        assert!(left.trim().is_empty(), "queda en origin: {left}");
        let _ = fs::remove_dir_all(base);

        let (base, dir, wt, remote) = delivery("deliver-remote-keep");
        git_in(&wt, &["push", "origin", "feat/login"]).expect("push");
        let forge = FakeForge::new(&remote, None, false);
        deliver_in(&dir, false, &forge, &mut idx).expect("delivered");
        let left = git_in(&dir, &["ls-remote", "origin", "refs/heads/feat/login"]).expect("ls");
        assert!(!left.trim().is_empty(), "sin --merge se borró: {left}");
        let _ = fs::remove_dir_all(base);
    }

    /// Wave 1 item 1.1 (BUG-109): another clone squash-merged the branch and pushed `main`; `--deliver --merge` judges
    /// the branch while `origin/<branch>` still holds its tip, then deletes the remote branch.
    #[test]
    fn deliver_with_merge_judges_a_squashed_branch_before_it_deletes_the_remote_branch() {
        let (base, dir, wt, remote) = delivery("deliver-squash");
        git_in(&wt, &["push", "-u", "origin", "feat/login"]).expect("push");
        let other = base.join("other");
        git_in(&base, &["clone", &remote.to_string_lossy(), "other"]).expect("clone");
        let id = ["-c", "user.name=t", "-c", "user.email=t@example.invalid"];
        let run = |args: &[&str]| {
            let all: Vec<&str> = id.iter().copied().chain(args.iter().copied()).collect();
            git_in(&other, &all).expect("other");
        };
        run(&["merge", "--squash", "origin/feat/login"]);
        run(&["commit", "-m", "login"]);
        run(&["push", "origin", "main"]);
        let mut idx = index::Index::open_in_memory().expect("index");
        let forge = FakeForge::new(&remote, None, false).squashed_already();
        let said = deliver_in(&dir, true, &forge, &mut idx).expect("delivered");
        assert!(said.contains("borrada en origin"), "{said}");
        assert!(
            !has(&git2::Repository::open(&dir).expect("open"), "feat/login"),
            "la rama quedó: se juzgó con origin/feat/login ya borrada: {said}"
        );
        let _ = fs::remove_dir_all(base);
    }

    /// Wave 1 item 1.2 (BUG-118): `origin/main` was forced to a rewrite that drops a file after this clone fetched the
    /// branch merged into it; `--done` says the base was rewritten, ends the branch (origin holds it) and leaves the
    /// local `main` where it was.
    #[test]
    fn done_says_the_remote_base_was_rewritten_and_leaves_the_local_base_alone() {
        let (base, dir, wt, remote) = delivery("done-rewrite");
        git_in(&wt, &["push", "-u", "origin", "feat/login"]).expect("push");
        let other = base.join("other");
        git_in(&base, &["clone", &remote.to_string_lossy(), "other"]).expect("clone");
        let id = ["-c", "user.name=t", "-c", "user.email=t@example.invalid"];
        let run = |args: &[&str]| {
            let all: Vec<&str> = id.iter().copied().chain(args.iter().copied()).collect();
            git_in(&other, &all).expect("other");
        };
        run(&["merge", "--ff-only", "origin/feat/login"]);
        run(&["push", "origin", "main"]);
        git_in(&dir, &["fetch", "origin"]).expect("fetch the merge");
        let main_before = git_in(&dir, &["rev-parse", "main"]).expect("rev-parse");
        // the rewrite: main goes back to its first commit, loses a.txt and gets login.txt in a new commit
        run(&["reset", "--hard", "HEAD~1"]);
        run(&["rm", "-q", "a.txt"]);
        run(&["checkout", "origin/feat/login", "--", "login.txt"]);
        run(&["commit", "-m", "rewritten"]);
        run(&["push", "--force", "origin", "main"]);
        let repo = git2::Repository::open(&dir).expect("open");
        let mut idx = index::Index::open_in_memory().expect("index");
        let said = done_said(None, &mut idx, &repo, "t", &dir, "login").expect("done");
        assert!(
            said.contains("origin/main fue reescrito: su punta anterior"),
            "{said}"
        );
        assert!(said.contains("rama feat/login borrada"), "{said}");
        assert!(!has(&repo, "feat/login"), "{said}");
        assert_eq!(
            git_in(&dir, &["rev-parse", "main"]).expect("rev-parse"),
            main_before,
            "the local main moved"
        );
        let _ = fs::remove_dir_all(base);
    }

    /// A clone whose `main` stands 1 commit ahead of and 2 behind `origin/main`, with one untracked file, and a
    /// worktree open (so no listing skips it). Returns `(base, main checkout)`.
    fn diverged_base(name: &str) -> (PathBuf, PathBuf) {
        let (base, dir, _wt, remote) = delivery(name);
        let other = base.join("other");
        git_in(&base, &["clone", &remote.to_string_lossy(), "other"]).expect("clone");
        let orepo = git2::Repository::open(&other).expect("open other");
        commit(&orepo, &other, "r1.txt");
        commit(&orepo, &other, "r2.txt");
        git_in(&other, &["push", "origin", "main"]).expect("push");
        git_in(&dir, &["fetch", "origin"]).expect("fetch");
        let repo = git2::Repository::open(&dir).expect("open");
        commit(&repo, &dir, "local.txt");
        fs::write(dir.join("nota.txt"), "n").expect("untracked");
        (base, dir)
    }

    /// BUG-143: a base checkout with changes is skipped, and the line says which file.
    #[test]
    fn a_skipped_base_checkout_names_the_file_with_changes() {
        let (base, dir, _wt, _remote) = delivery("skip-names");
        let repo = git2::Repository::open(&dir).expect("open");
        fs::write(dir.join("a.txt"), "changed by hand").expect("edit");
        let said = update_base(&repo, &dir, "main").expect("update");
        assert_eq!(
            said,
            "checkout base: se salta, tiene cambios sin commit: a.txt"
        );
        fs::write(dir.join("b.txt"), "n").expect("untracked");
        let said = update_base(&repo, &dir, "main").expect("update");
        assert!(said.ends_with("sin commit: a.txt (y 1 más)"), "{said}");
        let _ = fs::remove_dir_all(base);
    }

    /// Wave 1 item 1.3 (BUG-141): `worktrees` and `janitor` name a base checkout apart from its remote and its
    /// uncommitted files (`git status --porcelain` counts the untracked one); a clean clone equal to its remote
    /// prints neither line.
    #[test]
    fn worktrees_and_janitor_name_the_base_checkout_apart_from_its_remote() {
        let (base, dir) = diverged_base("lag-listing");
        let arg = dir.to_string_lossy().into_owned();
        let lag = "base: main local 1 commits por delante y 2 detrás de origin/main";
        let dirty = "checkout base: 1 archivos sin commit";
        let one = worktrees(None, Some(&arg), false, false, false).expect("worktrees");
        assert!(one.contains(lag), "{one}");
        assert!(one.contains(dirty), "{one}");
        let many = worktrees(None, Some(&arg), false, true, false).expect("worktrees --finish");
        assert!(many.contains(lag), "{many}");
        assert!(many.contains(dirty), "{many}");
        let opts = JanitorOpts {
            stale_days: 90,
            ..JanitorOpts::default()
        };
        let jan = janitor(None, std::slice::from_ref(&arg), &opts).expect("janitor");
        assert!(jan.out.contains(lag), "{}", jan.out);
        assert!(jan.out.contains(dirty), "{}", jan.out);
        let _ = fs::remove_dir_all(base);

        let (base, dir, _wt, _remote) = delivery("lag-clean");
        let arg = dir.to_string_lossy().into_owned();
        let one = worktrees(None, Some(&arg), false, false, false).expect("worktrees");
        let many = worktrees(None, Some(&arg), false, true, false).expect("worktrees --finish");
        let jan = janitor(None, std::slice::from_ref(&arg), &opts).expect("janitor");
        for text in [&one, &many, &jan.out] {
            assert!(!text.contains("base: main local"), "{text}");
            assert!(!text.contains("checkout base:"), "{text}");
        }
        let _ = fs::remove_dir_all(base);
    }

    /// Wave 2 item 2.1 (B-90 a): a remote that never answers gives the «no se pudo traer origin» line within the
    /// deadline, which the line names, and nothing git started is left running. The transport is `core.sshCommand`:
    /// it sleeps 6 s and then writes a file, so a process that outlives the deadline of 2 s leaves the file. The call
    /// runs in a thread so the test itself ends after 20 s whatever the code does.
    #[test]
    fn a_remote_that_never_answers_stops_at_the_deadline_and_leaves_no_process() {
        use std::time::{Duration, Instant};
        let base = scratch("fetch-deadline");
        let dir = base.join("app");
        let repo = init(&dir, "main");
        commit(&repo, &dir, "a.txt");
        repo.remote("origin", "ssh://nadie/x.git").expect("origin");
        let marker = base.join("left-running.txt");
        // the sleep and the file are a subshell's, in the background: ending the `sh` git started does not end it,
        // so the file is written by whatever outlives its parent, which is the process a tree kill by parent id
        // misses
        let ssh = format!(
            "(sleep 6; touch '{}') & wait; exit 1;",
            marker.to_string_lossy().replace('\\', "/")
        );
        git_in(&dir, &["config", "core.sshCommand", &ssh]).expect("ssh command");
        // no `-G` probe of the command: it runs once
        git_in(&dir, &["config", "ssh.variant", "simple"]).expect("ssh variant");
        let started = Instant::now();
        let (tx, rx) = std::sync::mpsc::channel();
        let asked = dir.clone();
        std::thread::spawn(move || {
            let line = fetch_origin_within(&asked, Some(Duration::from_secs(2)));
            let _ = tx.send((line, started.elapsed()));
        });
        let (line, took) = rx
            .recv_timeout(Duration::from_secs(20))
            .expect("el fetch no había vuelto a los 20 s");
        let line = line.expect("un remoto que no contesta da su línea de aviso");
        assert!(line.contains("no se pudo traer origin"), "{line}");
        assert!(
            took < Duration::from_secs(5),
            "el plazo era de 2 s y la llamada tardó {took:?}: {line}"
        );
        assert!(line.contains("2 s"), "la línea no dice el plazo: {line}");
        // past the transport's own sleep: whatever was left running has written its file by now
        std::thread::sleep(Duration::from_secs(9).saturating_sub(started.elapsed()));
        assert!(
            !marker.exists(),
            "un proceso que git arrancó siguió vivo después del plazo"
        );
        let _ = fs::remove_dir_all(base);
    }

    /// The deadline holds for any command [`run_within`] runs, which is how a listing asks `gh` whether a remote is
    /// archived: a child that never answers within it (git running a shell alias that sleeps 6 s; no network, no
    /// `gh`) is stopped at the deadline of 1 s, and the error says the seconds. The call runs in a thread so the test
    /// itself ends after 20 s whatever the code does.
    #[test]
    fn a_command_that_never_answers_stops_at_the_deadline() {
        use std::time::{Duration, Instant};
        let started = Instant::now();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            // `!`: git hands the rest to its own `sh`, so the test needs no path to it
            let mut never = std::process::Command::new("git");
            never.args(["-c", "alias.never=!sleep 6", "never"]);
            let said = run_within(&mut never, "nunca", Duration::from_secs(1));
            let _ = tx.send((said.map_err(|e| format!("{e:#}")), started.elapsed()));
        });
        let (said, took) = rx
            .recv_timeout(Duration::from_secs(20))
            .expect("la orden no había vuelto a los 20 s");
        let err = said.expect_err("una orden que no contesta no da respuesta");
        assert!(err.contains("nunca: sin respuesta en 1 s"), "{err}");
        assert!(
            took < Duration::from_secs(4),
            "el plazo era de 1 s y la llamada tardó {took:?}"
        );
    }

    /// BUG-174: the process a tree kill by parent id misses is ended by the job. git runs a shell alias, as it runs
    /// `core.sshCommand`, inside [`Job::holding`]; the shell leaves a subshell in the background and exits, and git
    /// with it, so nothing leads from git's process id to the subshell any more. The subshell writes `started.txt`
    /// at once and `left-running.txt` 5 s later: after [`end_tree`] with the job, the second file never appears.
    #[cfg(windows)]
    #[test]
    fn a_process_that_lost_its_parent_is_ended_by_the_job() {
        use std::process::Stdio;
        use std::time::{Duration, Instant};
        let base = scratch("job-orphan");
        let posix = |p: &Path| p.to_string_lossy().replace('\\', "/");
        let (started, marker) = (base.join("started.txt"), base.join("left-running.txt"));
        // `!`: git hands the rest to its own `sh`, so the test needs no path to it
        let alias = format!(
            "alias.orphan=!(touch '{}'; sleep 5; touch '{}') & exit 0;",
            posix(&started),
            posix(&marker)
        );
        let mut child = std::process::Command::new("git")
            .arg("-C")
            .arg(&base)
            .args(["-c", &alias, "orphan"])
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GCM_INTERACTIVE", "never")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("git");
        let job = Job::holding(&child).expect("a job with git in it");
        let until = Instant::now() + Duration::from_secs(10);
        while !started.exists() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(
            started.exists(),
            "el subshell no llegó a arrancar: la prueba no dice nada"
        );
        // the parent ends on its own: from here a kill by parent id has nothing to follow
        let until = Instant::now() + Duration::from_secs(10);
        let mut exited = false;
        while !exited && Instant::now() < until {
            exited = child.try_wait().expect("wait").is_some();
            if !exited {
                std::thread::sleep(Duration::from_millis(50));
            }
        }
        assert!(exited, "git no había terminado a los 10 s");
        end_tree(&mut child, Some(&job));
        // past the subshell's own sleep: whatever was left running has written its file by now
        std::thread::sleep(Duration::from_secs(15));
        assert!(
            !marker.exists(),
            "un proceso que perdió a su padre siguió vivo después de end_tree"
        );
        drop(job);
        let _ = fs::remove_dir_all(base);
    }

    /// BUG-174: the line of a copy behind its remote names the base it was asked about.
    #[test]
    fn moved_line_names_the_base() {
        assert_eq!(moved_line("main"), MOVED);
        assert_eq!(
            moved_line("develop"),
            "aviso: origin/develop de esta copia no es la punta del remoto"
        );
    }

    /// BUG-174: [`remote_lines`] writes one line per fact and no line twice. A remote that did not answer gives its
    /// one line whatever the other fields hold; a default branch equal to the base and the branches gone from
    /// `origin` (marked on their rows, not here) give none.
    #[test]
    fn remote_lines_say_each_fact_once() {
        fn facts(
            answered: bool,
            base_moved: bool,
            default: Option<&str>,
            gone: &[&str],
        ) -> RemoteFacts {
            RemoteFacts {
                answered,
                archived: false,
                base_moved,
                default: default.map(str::to_owned),
                gone: gone.iter().map(|g| (*g).to_owned()).collect(),
            }
        }
        let archived = |facts: RemoteFacts| RemoteFacts {
            archived: true,
            ..facts
        };
        let silent = "aviso: origin no contestó: el listado es de lo último que se trajo";
        let default_line =
            "aviso: la rama por defecto de origin es trunk y la base de esta copia es main";
        // not answered: the single line, and nothing of the fields that then say nothing
        assert_eq!(remote_lines(&RemoteFacts::default(), "main"), [silent]);
        assert_eq!(
            remote_lines(&facts(false, true, Some("trunk"), &["feat/login"]), "main"),
            [silent]
        );
        let unanswered = archived(facts(false, true, Some("trunk"), &["feat/login"]));
        assert_eq!(remote_lines(&unanswered, "main"), [silent]);
        // answered and in step: no line
        assert!(remote_lines(&facts(true, false, None, &[]), "main").is_empty());
        assert!(remote_lines(&facts(true, false, Some("main"), &[]), "main").is_empty());
        // each fact alone
        assert_eq!(remote_lines(&facts(true, true, None, &[]), "main"), [MOVED]);
        assert_eq!(
            remote_lines(&facts(true, false, Some("trunk"), &[]), "main"),
            [default_line]
        );
        let gone = remote_lines(&facts(true, false, None, &["feat/login"]), "main");
        assert!(
            gone.is_empty(),
            "a gone branch is marked on its row: {gone:?}"
        );
        // every fact at once: each line once, in this order
        let all = remote_lines(&facts(true, true, Some("trunk"), &["feat/login"]), "main");
        assert_eq!(all, [MOVED, default_line]);
        for line in [silent, GONE, ARCHIVED_LINE] {
            assert!(!all.iter().any(|l| l.contains(line)), "{all:?}");
        }
        // the same with an archived remote: its line once, after the others
        let every = archived(facts(true, true, Some("trunk"), &["feat/login"]));
        let all = remote_lines(&every, "main");
        assert_eq!(all, [MOVED, default_line, ARCHIVED_LINE]);
    }

    /// Wave 3 item 3.2 (BUG-92): a remote GitHub has archived gets its `aviso` line, alone when the copy is otherwise
    /// in step; a remote that is not archived gets none, and one that did not answer keeps its single line.
    #[test]
    fn remote_lines_say_an_archived_remote() {
        let facts = |answered: bool, archived: bool| RemoteFacts {
            answered,
            archived,
            ..RemoteFacts::default()
        };
        assert_eq!(
            remote_lines(&facts(true, true), "main"),
            ["aviso: el remoto está archivado: no admite push"]
        );
        assert!(remote_lines(&facts(true, false), "main").is_empty());
        let silent = remote_lines(&facts(false, true), "main");
        assert_eq!(silent.len(), 1, "{silent:?}");
        assert!(silent[0].contains(SILENT), "{silent:?}");
    }

    /// Wave 3 item 3.2 (BUG-92): whether a remote is archived is asked of the repositories asked what their `origin`
    /// has, and of no other: with `--all` only those with a worktree record, a repository named with `--repo` always,
    /// and never one whose `origin` did not answer. What was answered reaches the facts of the listing. No remote is
    /// asked here: both questions are closures that write down who they were asked about.
    #[test]
    fn worktrees_asks_archived_only_where_it_asks_origin() {
        use std::sync::Mutex;
        let base = scratch("asks-archived");
        // `with` and `silent` have a worktree record, `without` has none; `silent`'s origin does not answer
        let with = base.join("with");
        let without = base.join("without");
        let silent = base.join("silent");
        for dir in [&with, &silent] {
            fs::create_dir_all(dir.join(".git").join("worktrees").join("w")).expect("record");
        }
        fs::create_dir_all(without.join(".git")).expect("no record");
        let paths = [with.clone(), without.clone(), silent.clone()];
        let (origins, archives) = (Mutex::new(Vec::new()), Mutex::new(Vec::new()));
        let origin = |p: &Path| {
            origins.lock().expect("lock").push(p.to_path_buf());
            if p == silent {
                Asked::Silent
            } else {
                Asked::Answered(RemoteAnswer::default())
            }
        };
        let archived = |p: &Path| {
            archives.lock().expect("lock").push(p.to_path_buf());
            true
        };
        let taken = |asked: &Mutex<Vec<PathBuf>>| {
            let mut v = std::mem::take(&mut *asked.lock().expect("lock"));
            v.sort();
            v
        };

        // --all: only the repositories with a worktree record, and archived only where origin answered
        let mut replies = ask_remotes(&paths, true, origin, archived);
        replies.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(taken(&origins), [silent.clone(), with.clone()]);
        assert_eq!(taken(&archives), std::slice::from_ref(&with));
        let said: Vec<(&Path, bool)> = replies.iter().map(|r| (r.0.as_path(), r.2)).collect();
        assert_eq!(said, [(silent.as_path(), false), (with.as_path(), true)]);

        // named with --repo: asked both, worktree record or not
        let replies = ask_remotes(std::slice::from_ref(&without), false, origin, archived);
        assert_eq!(taken(&origins), std::slice::from_ref(&without));
        assert_eq!(taken(&archives), std::slice::from_ref(&without));
        assert_eq!(replies.len(), 1);
        assert!(replies[0].2);

        // what was answered is what the listing says
        let repo = init(&base.join("repo"), "main");
        let answered = Asked::Answered(RemoteAnswer::default());
        let facts = remote_facts(&repo, "main", &[], &answered, true).expect("facts");
        assert!(facts.archived);
        assert_eq!(remote_lines(&facts, "main"), [ARCHIVED_LINE]);
        let facts = remote_facts(&repo, "main", &[], &answered, false).expect("facts");
        assert!(!facts.archived);
        let _ = fs::remove_dir_all(base);
    }

    /// What [`origin_archived`] is answered in the test below, and the repositories it was asked about.
    struct FakeSource {
        archived: Said<bool>,
        asked: std::cell::RefCell<Vec<String>>,
    }

    /// What a [`project::remote::Source`] answers.
    type Said<T> = std::result::Result<T, String>;

    impl project::remote::Source for FakeSource {
        fn meta(&self, repo: &str) -> Said<project::remote::RepoMeta> {
            self.asked.borrow_mut().push(repo.to_owned());
            let archived = self.archived.clone()?;
            Ok(project::remote::RepoMeta {
                full_name: repo.to_owned(),
                default_branch: "main".to_owned(),
                fork: false,
                parent: None,
                archived,
            })
        }
        fn branches(&self, _: &str) -> Said<Vec<(String, String)>> {
            Err("no se usa".to_owned())
        }
        fn open_prs(&self, _: &str) -> Said<Vec<project::remote::OpenPr>> {
            Err("no se usa".to_owned())
        }
        fn ahead(&self, _: &str, _: &str, _: &str) -> Said<Option<u64>> {
            Err("no se usa".to_owned())
        }
        fn has_commit(&self, _: &str, _: &str) -> Said<bool> {
            Err("no se usa".to_owned())
        }
    }

    /// Wave 3 item 3.2 (BUG-92): [`origin_archived`] asks GitHub by the `<org>/<repo>` of a github.com `origin` and
    /// says what it answered; an `origin` elsewhere is not asked, and a question that fails counts as not archived.
    #[test]
    fn origin_archived_asks_github_by_the_name_of_a_github_origin() {
        let base = scratch("origin-archived");
        let source = |archived: Said<bool>| FakeSource {
            archived,
            asked: std::cell::RefCell::default(),
        };
        let hub = base.join("hub");
        init(&hub, "main")
            .remote("origin", "https://github.com/acme/app.git")
            .expect("origin");
        let yes = source(Ok(true));
        assert!(origin_archived(&hub, &yes));
        assert_eq!(*yes.asked.borrow(), ["acme/app"]);
        assert!(!origin_archived(&hub, &source(Ok(false))));
        assert!(!origin_archived(&hub, &source(Err("HTTP 404".to_owned()))));

        let lab = base.join("lab");
        init(&lab, "main")
            .remote("origin", "https://gitlab.com/acme/app.git")
            .expect("origin");
        let elsewhere = source(Ok(true));
        assert!(!origin_archived(&lab, &elsewhere));
        assert!(elsewhere.asked.borrow().is_empty());
        let _ = fs::remove_dir_all(base);
    }

    /// What a listing writes on the row of a worktree whose branch was on `origin` and is not any more.
    const GONE: &str = "su rama ya no está en origin";
    /// The line of a listing whose `origin/main` is not the tip the remote holds.
    const MOVED: &str = "aviso: origin/main de esta copia no es la punta del remoto";
    /// What a listing says, in any tense, of a remote that did not answer («origin no contestó», «origin no contesta»).
    const SILENT: &str = "origin no contest";

    /// A home `<base>\home` with one clone `acme\app` of a bare remote and two worktrees of one commit each, pushed
    /// with their upstream: `feat/login` and `fix/gon-b`. Returns `(base, home, clone, remote)`.
    fn pushed_pair(name: &str) -> (PathBuf, PathBuf, PathBuf, PathBuf) {
        let base = scratch(name);
        let remote = base.join("remote.git");
        let mut o = git2::RepositoryInitOptions::new();
        o.bare(true).initial_head("main");
        git2::Repository::init_opts(&remote, &o).expect("bare");
        let home = base.join("home");
        let dir = home.join("acme").join("app");
        let repo = init(&dir, "main");
        commit(&repo, &dir, "a.txt");
        repo.remote("origin", &remote.to_string_lossy())
            .expect("origin");
        git_in(&dir, &["push", "-u", "origin", "main"]).expect("push main");
        for (feature, kind) in [("login", "feat"), ("gon-b", "fix")] {
            let f =
                worktree::start_kind(&repo, feature, kind, None, &base.join("wts")).expect("start");
            let wt = git2::Repository::open(&f.path).expect("open wt");
            commit(&wt, &f.path, &format!("{feature}.txt"));
            let branch = format!("{kind}/{feature}");
            git_in(&f.path, &["push", "-u", "origin", &branch]).expect("push");
        }
        (base, home, dir, remote)
    }

    /// A clone `<home>\acme\<name>` of its own bare remote `<base>\<name>.git` with two worktrees under `<base>\wts`,
    /// one commit each, pushed with their upstream. `feat/login` is finished: the remote's `main` was moved to its tip
    /// (a merged pull request) and nothing is uncommitted. `fix/gon-b` has one uncommitted file.
    fn finished_and_kept(base: &Path, home: &Path, name: &str) {
        let remote = base.join(format!("{name}.git"));
        let mut o = git2::RepositoryInitOptions::new();
        o.bare(true).initial_head("main");
        git2::Repository::init_opts(&remote, &o).expect("bare");
        let dir = home.join("acme").join(name);
        let repo = init(&dir, "main");
        commit(&repo, &dir, "a.txt");
        repo.remote("origin", &remote.to_string_lossy())
            .expect("origin");
        git_in(&dir, &["push", "-u", "origin", "main"]).expect("push main");
        for (feature, kind) in [("login", "feat"), ("gon-b", "fix")] {
            let f =
                worktree::start_kind(&repo, feature, kind, None, &base.join("wts")).expect("start");
            {
                // closed before the listing removes the folder
                let wt = git2::Repository::open(&f.path).expect("open wt");
                commit(&wt, &f.path, &format!("{feature}.txt"));
            }
            let branch = format!("{kind}/{feature}");
            git_in(&f.path, &["push", "-u", "origin", &branch]).expect("push");
            if feature == "gon-b" {
                fs::write(f.path.join("loose.txt"), "x\n").expect("uncommitted");
            }
        }
        git_in(
            &remote,
            &["update-ref", "refs/heads/main", "refs/heads/feat/login"],
        )
        .expect("merged on the remote");
    }

    /// Wave 4 item 4.9 (BUG-49): `worktrees --all --finish` over two repositories, each with one finished worktree
    /// and one with uncommitted work, and a third repository with no worktree. The text has one heading per
    /// repository that has something to show, names each worktree on exactly one line (the removed one as «quitado»,
    /// the other as «abierto»), and gives the repository with nothing neither a heading nor a `(0 worktrees)` one.
    #[test]
    fn finish_prints_each_worktree_once_under_one_heading_per_repository() {
        let base = scratch("finish-layout");
        let home = base.join("home");
        for name in ["app", "web"] {
            finished_and_kept(&base, &home, name);
        }
        let idle = home.join("acme").join("idle");
        commit(&init(&idle, "main"), &idle, "a.txt");

        let text =
            worktrees(Some(&home), None, true, true, false).expect("worktrees --all --finish");
        let headings = |label: &str| text.lines().filter(|l| *l == label).count();
        let lines_with = |what: &str| text.lines().filter(|l| l.contains(what)).count();
        assert!(
            text.starts_with("quitados: 2    se quedan con motivo: 0\n"),
            "{text}"
        );
        for name in ["app", "web"] {
            assert_eq!(headings(&format!("acme/{name}")), 1, "{text}");
            let removed = format!("acme_{name}_login");
            let kept = format!("acme_{name}_gon-b");
            assert_eq!(lines_with(&removed), 1, "{removed}: {text}");
            assert_eq!(lines_with(&kept), 1, "{kept}: {text}");
            assert!(
                row_of(&text, &removed).trim_start().starts_with("quitado "),
                "{text}"
            );
            assert!(
                row_of(&text, &kept).trim_start().starts_with("abierto "),
                "{text}"
            );
            assert!(!base.join("wts").join(&removed).exists(), "{removed} stays");
            assert!(base.join("wts").join(&kept).exists(), "{kept} is gone");
        }
        assert_eq!(lines_with("acme/idle"), 0, "{text}");
        assert!(!text.contains("(0 worktrees)"), "{text}");
        let _ = fs::remove_dir_all(base);
    }

    /// [`pushed_pair`], then, with no fetch in the clone: another clone merges `feat/login` into `main`, adds a commit
    /// this clone does not have, pushes `main` and deletes `feat/login` on the remote.
    fn gone_and_moved(name: &str) -> (PathBuf, PathBuf, PathBuf, PathBuf) {
        let (base, home, dir, remote) = pushed_pair(name);
        let other = base.join("other");
        git_in(
            &base,
            &["clone", &remote.to_string_lossy(), &other.to_string_lossy()],
        )
        .expect("clone");
        git_in(&other, &["merge", "--ff-only", "origin/feat/login"]).expect("merge elsewhere");
        let orepo = git2::Repository::open(&other).expect("open other");
        commit(&orepo, &other, "after.txt");
        git_in(&other, &["push", "origin", "main"]).expect("push main");
        git_in(&other, &["push", "origin", "--delete", "feat/login"]).expect("delete on origin");
        (base, home, dir, remote)
    }

    /// The line of `text` that holds `branch`: the row of its worktree.
    fn row_of<'a>(text: &'a str, branch: &str) -> &'a str {
        text.lines()
            .find(|l| l.contains(branch))
            .unwrap_or_else(|| panic!("no hay fila de {branch}: {text}"))
    }

    /// `janitor --all` as a reading, nothing swept.
    fn janitor_all() -> JanitorOpts {
        JanitorOpts {
            all: true,
            stale_days: 90,
            ..JanitorOpts::default()
        }
    }

    /// What the three listings answer for the home `home` and its one clone `dir`: `worktrees` of that repository,
    /// `worktrees --all` and `janitor --all`.
    fn listings(home: &Path, dir: &Path) -> [String; 3] {
        let arg = dir.to_string_lossy().into_owned();
        [
            worktrees(None, Some(&arg), false, false, false).expect("worktrees"),
            worktrees(Some(home), None, true, false, false).expect("worktrees --all"),
            janitor(Some(home), &[], &janitor_all())
                .expect("janitor --all")
                .out,
        ]
    }

    /// Wave 2 item 2.3 (BUG-159, BUG-127 a; decision 8): `worktrees` of one repository asks the remote and writes
    /// nothing. The row of the branch merged and deleted on `origin` since the last fetch is marked, the other row is
    /// not, the base that moved gets its `aviso` line, and the command that fetches and decides is named.
    #[test]
    fn worktrees_of_one_repository_marks_a_branch_gone_from_origin_and_a_base_that_moved() {
        let (base, _home, dir, _remote) = gone_and_moved("gone-one");
        let arg = dir.to_string_lossy().into_owned();
        let before = git_in(&dir, &["for-each-ref"]).expect("refs");
        let text = worktrees(None, Some(&arg), false, false, false).expect("worktrees");
        assert_eq!(
            git_in(&dir, &["for-each-ref"]).expect("refs"),
            before,
            "el listado escribió referencias"
        );
        assert!(row_of(&text, "feat/login").contains(GONE), "{text}");
        assert!(!row_of(&text, "fix/gon-b").contains(GONE), "{text}");
        assert!(text.contains(MOVED), "{text}");
        assert!(
            text.contains("worktrees --finish --repo") && text.contains("lo trae y lo decide"),
            "no se nombra el comando que trae y decide: {text}"
        );
        let _ = fs::remove_dir_all(base);
    }

    /// Wave 2 item 2.3 (BUG-159, BUG-127 a): `worktrees --all` gives the same mark and the same `aviso` line as the
    /// listing of one repository, and writes no reference either.
    #[test]
    fn worktrees_all_marks_a_branch_gone_from_origin_and_a_base_that_moved() {
        let (base, home, dir, _remote) = gone_and_moved("gone-all");
        let before = git_in(&dir, &["for-each-ref"]).expect("refs");
        let text = worktrees(Some(&home), None, true, false, false).expect("worktrees --all");
        assert_eq!(
            git_in(&dir, &["for-each-ref"]).expect("refs"),
            before,
            "el listado escribió referencias"
        );
        assert!(row_of(&text, "feat/login").contains(GONE), "{text}");
        assert!(!row_of(&text, "fix/gon-b").contains(GONE), "{text}");
        assert!(text.contains(MOVED), "{text}");
        let _ = fs::remove_dir_all(base);
    }

    /// Wave 2 item 2.3 (BUG-127 a): `janitor --all` gives, for a repository it prints, the `aviso` line that only a
    /// named repository got, and writes no reference.
    #[test]
    fn janitor_all_says_when_the_copy_of_origin_main_is_not_the_tip_of_the_remote() {
        let (base, home, dir, _remote) = gone_and_moved("gone-janitor");
        let before = git_in(&dir, &["for-each-ref"]).expect("refs");
        let answer = janitor(Some(&home), &[], &janitor_all()).expect("janitor --all");
        assert_eq!(
            git_in(&dir, &["for-each-ref"]).expect("refs"),
            before,
            "el listado escribió referencias"
        );
        assert!(answer.out.contains("acme"), "{}", answer.out);
        assert!(answer.out.contains(MOVED), "{}", answer.out);
        let _ = fs::remove_dir_all(base);
    }

    /// Wave 2 item 2.3 (decision 8): with `origin` unreachable both forms of `worktrees` still list every row, say
    /// that the remote did not answer, and call no branch gone and no base moved on an answer they did not get.
    #[test]
    fn worktrees_with_origin_unreachable_lists_the_rows_and_says_the_remote_did_not_answer() {
        let (base, home, dir, remote) = gone_and_moved("gone-silent");
        fs::remove_dir_all(&remote).expect("origin gone");
        let arg = dir.to_string_lossy().into_owned();
        let one = worktrees(None, Some(&arg), false, false, false).expect("worktrees");
        let all = worktrees(Some(&home), None, true, false, false).expect("worktrees --all");
        for text in [&one, &all] {
            assert!(
                text.contains("feat/login") && text.contains("fix/gon-b"),
                "{text}"
            );
            assert!(!text.contains(GONE), "{text}");
            assert!(!text.contains(MOVED), "{text}");
            assert!(
                text.contains(SILENT),
                "no se dice que origin no contestó: {text}"
            );
        }
        let _ = fs::remove_dir_all(base);
    }

    /// Wave 2 item 2.3: `worktrees --all --json` has the field `remote`, one entry per repository listed, with the
    /// same facts as the text: `repo`, `answered` (the remote answered), `base_moved` (this copy's `origin/<base>` is
    /// not the remote's tip) and `gone` (the branches of its worktrees that were on `origin` and are not any more).
    #[test]
    fn worktrees_json_has_one_remote_entry_per_repository_with_what_the_remote_answered() {
        let (base, home, _dir, remote) = gone_and_moved("gone-json");
        let read = || -> serde_json::Value {
            let text = worktrees(Some(&home), None, true, false, true).expect("worktrees --json");
            serde_json::from_str(&text).expect("json")
        };
        let gone_of = |entry: &serde_json::Value| -> Vec<String> {
            entry["gone"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|b| b.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default()
        };
        let v = read();
        let entries = v["remote"]
            .as_array()
            .unwrap_or_else(|| panic!("el JSON no tiene el campo remote: {v:#}"));
        assert_eq!(entries.len(), 1, "{v:#}");
        let entry = &entries[0];
        assert!(
            entry["repo"]
                .as_str()
                .is_some_and(|p| p.replace('\\', "/").ends_with("acme/app")),
            "{v:#}"
        );
        assert_eq!(entry["answered"], true, "{v:#}");
        assert_eq!(entry["base_moved"], true, "{v:#}");
        assert_eq!(gone_of(entry), ["feat/login"], "{v:#}");
        assert_eq!(v["open"], 2, "the counts stay: {v:#}");

        fs::remove_dir_all(&remote).expect("origin gone");
        let v = read();
        let entry = &v["remote"][0];
        assert_eq!(entry["answered"], false, "{v:#}");
        assert_eq!(entry["base_moved"], false, "{v:#}");
        assert!(gone_of(entry).is_empty(), "{v:#}");
        let _ = fs::remove_dir_all(base);
    }

    /// Wave 2 item 2.3, a guard that passes today: a clone in step with its remote, whose branches are all on
    /// `origin`, gets no mark, no `aviso` and no word about a silent remote in any of the three listings, and its
    /// rows are there.
    #[test]
    fn a_listing_of_a_clone_in_step_with_its_remote_has_no_remote_mark() {
        let (base, home, dir, _remote) = pushed_pair("gone-none");
        let before = git_in(&dir, &["for-each-ref"]).expect("refs");
        let [one, all, jan] = listings(&home, &dir);
        assert_eq!(git_in(&dir, &["for-each-ref"]).expect("refs"), before);
        for text in [&one, &all] {
            assert!(
                text.contains("feat/login") && text.contains("fix/gon-b"),
                "{text}"
            );
        }
        for text in [&one, &all, &jan] {
            assert!(!text.contains(GONE), "{text}");
            assert!(!text.contains("aviso:"), "{text}");
            assert!(!text.contains(SILENT), "{text}");
        }
        let _ = fs::remove_dir_all(base);
    }

    /// Wave 2 item 2.3, a guard that passes today: a repository with no remote at all has no remote line in any of
    /// the three listings: nothing was asked, so nothing is said to be gone, moved or silent.
    #[test]
    fn a_listing_of_a_repository_with_no_remote_has_no_remote_line() {
        let base = scratch("gone-no-remote");
        let home = base.join("home");
        let dir = home.join("acme").join("app");
        let repo = init(&dir, "main");
        commit(&repo, &dir, "a.txt");
        worktree::start_kind(&repo, "solo", "fix", None, &base.join("wts")).expect("start");
        let [one, all, jan] = listings(&home, &dir);
        for text in [&one, &all] {
            assert!(text.contains("fix/solo"), "{text}");
        }
        for text in [&one, &all, &jan] {
            assert!(!text.contains(GONE), "{text}");
            assert!(!text.contains("aviso:"), "{text}");
            assert!(!text.contains(SILENT), "{text}");
            assert!(!text.contains("lo trae y lo decide"), "{text}");
        }
        let _ = fs::remove_dir_all(base);
    }

    /// Wave 2 item 2.3: the line that asks for a push names the command that also sets the upstream,
    /// `git push -u origin <branch>`.
    #[test]
    fn deliver_asks_for_a_push_that_sets_the_upstream() {
        let (base, dir, _wt, remote) = delivery("deliver-push-u");
        let mut idx = index::Index::open_in_memory().expect("index");
        let forge = FakeForge::new(&remote, None, false);
        let err = deliver_in(&dir, false, &forge, &mut idx).expect_err("unpushed");
        assert!(
            format!("{err}").contains("git push -u origin feat/login"),
            "{err}"
        );
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn deliver_with_a_refused_merge_leaves_the_worktree() {
        let (base, dir, wt, remote) = delivery("deliver-refused");
        git_in(&wt, &["push", "origin", "feat/login"]).expect("push");
        let mut idx = index::Index::open_in_memory().expect("index");
        let forge = FakeForge::new(&remote, None, true);
        let err = deliver_in(&dir, true, &forge, &mut idx).expect_err("refused");
        assert!(format!("{err}").contains("checks pendientes"), "{err}");
        assert!(wt.exists());
        assert!(has(
            &git2::Repository::open(&dir).expect("open"),
            "feat/login"
        ));
        assert!(!dir.join("login.txt").exists());
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn deliver_does_not_reuse_a_pull_request_from_a_fork_with_the_same_branch_name() {
        let (base, dir, wt, remote) = delivery("deliver-fork");
        git_in(&wt, &["push", "origin", "feat/login"]).expect("push");
        let mut idx = index::Index::open_in_memory().expect("index");
        let fork = PrInfo {
            number: 9,
            url: "https://example.invalid/pull/9".into(),
        };
        let forge = FakeForge::new(&remote, None, false).with_fork_pr(fork);
        let said = deliver_in(&dir, false, &forge, &mut idx).expect("delivered");
        assert_eq!(forge.created.borrow().len(), 1, "{said}");
        assert!(
            said.contains("pull/7") && !said.contains("pull/9"),
            "{said}"
        );
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn a_delivery_from_a_dirty_base_checkout_ends_the_branch_its_merge_put_in_the_base() {
        let (base, dir, wt, remote) = delivery("deliver-dirtybase");
        git_in(&wt, &["push", "origin", "feat/login"]).expect("push");
        fs::write(dir.join("loose.txt"), "x").expect("write");
        let mut idx = index::Index::open_in_memory().expect("index");
        let forge = FakeForge::new(&remote, None, false);
        let said = deliver_in(&dir, true, &forge, &mut idx).expect("delivered");
        assert!(said.contains("checkout base: se salta"), "{said}");
        assert!(!dir.join("login.txt").exists(), "{said}");
        assert!(!wt.exists(), "the worktree goes by --done's rules: {said}");
        assert!(dir.join("loose.txt").exists(), "{said}");
        // BUG-178: origin/main was read again after the merge, so the base holds the branch
        assert!(
            !has(&git2::Repository::open(&dir).expect("open"), "feat/login"),
            "{said}"
        );
        let _ = fs::remove_dir_all(base);
    }

    /// BUG-178: the same with a squash merge, judged by content while `origin/feat/login` is still there.
    #[test]
    fn a_delivery_from_a_dirty_base_checkout_ends_the_branch_after_a_squash() {
        let (base, dir, wt, remote) = delivery("deliver-dirtybase-squash");
        git_in(&wt, &["push", "-u", "origin", "feat/login"]).expect("push");
        fs::write(dir.join("loose.txt"), "x").expect("write");
        let mut idx = index::Index::open_in_memory().expect("index");
        let forge = FakeForge::new(&remote, None, false).squashing();
        let said = deliver_in(&dir, true, &forge, &mut idx).expect("delivered");
        assert!(said.contains("checkout base: se salta"), "{said}");
        assert!(!dir.join("login.txt").exists(), "{said}");
        assert!(dir.join("loose.txt").exists(), "{said}");
        assert!(
            !has(&git2::Repository::open(&dir).expect("open"), "feat/login"),
            "{said}"
        );
        assert!(said.contains("borrada en origin"), "{said}");
        let _ = fs::remove_dir_all(base);
    }

    /// BUG-178: a deletion `origin` refuses is one line with the reference and what its hook said.
    #[test]
    fn a_remote_deletion_that_is_refused_is_one_line_with_the_reference_and_the_reason() {
        let (base, dir, wt, remote) = delivery("delete-refused");
        git_in(&wt, &["push", "origin", "feat/login"]).expect("push");
        let hooks = remote.join("hooks");
        fs::create_dir_all(&hooks).expect("hooks");
        let hook = hooks.join("pre-receive");
        fs::write(
            &hook,
            "#!/bin/sh\necho \"la rama esta protegida por el hook\" >&2\nexit 1\n",
        )
        .expect("hook");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).expect("chmod");
        }
        // the machine's own `core.hooksPath` must not stand in for this folder
        git_in(
            &remote,
            &["config", "core.hooksPath", &hooks.to_string_lossy()],
        )
        .expect("config");

        let said = delete_remote_branch(&dir, "feat/login", "main");

        assert!(!said.contains('\n'), "{said}");
        assert!(
            said.starts_with("rama: feat/login se queda en origin"),
            "{said}"
        );
        assert!(said.contains("refs/heads/feat/login"), "{said}");
        assert!(
            said.contains("la rama esta protegida por el hook"),
            "{said}"
        );
        assert!(!said.contains("failed to push some refs"), "{said}");
        let left = git_in(&dir, &["ls-remote", "origin", "refs/heads/feat/login"]).expect("ls");
        assert!(!left.trim().is_empty(), "{said}");
        let _ = fs::remove_dir_all(base);
    }

    /// BUG-178: a branch `origin` deleted by itself is said as gone, not as a failure.
    #[test]
    fn a_branch_already_gone_from_origin_is_said_as_gone() {
        let (base, dir, wt, remote) = delivery("delete-gone");
        git_in(&wt, &["push", "origin", "feat/login"]).expect("push");
        git_in(&remote, &["branch", "-D", "feat/login"]).expect("deleted on the remote");
        assert_eq!(
            delete_remote_branch(&dir, "feat/login", "main"),
            "rama: feat/login ya no estaba en origin"
        );
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn git_reason_takes_what_the_remote_said_before_what_git_said() {
        let what = "git push origin --delete feat/x";
        let reason = |stderr: &str| git_reason(what, &format!("{what}: {stderr}"));
        // the first `remote:` line shares its line with the call's name; padding and empty ones go
        assert_eq!(
            reason(
                "remote: protected branch        \nremote:        \nremote: ask an owner\nerror: failed to push some refs to 'o'"
            ),
            "protected branch ask an owner"
        );
        assert_eq!(
            reason("error: failed to push some refs to 'o'\nerror: remote ref does not exist"),
            "error: remote ref does not exist"
        );
        assert_eq!(
            reason(
                "To o\n ! [remote rejected] feat/x (denied)\nerror: failed to push some refs to 'o'"
            ),
            "! [remote rejected] feat/x (denied)"
        );
        assert_eq!(
            reason("fatal: unable to access 'o'\n  Could not resolve host"),
            "fatal: unable to access 'o' Could not resolve host"
        );
    }

    #[test]
    fn deliver_reports_a_base_that_cannot_fast_forward_and_keeps_the_branch() {
        let (base, dir, wt, remote) = delivery("deliver-diverged");
        git_in(&wt, &["push", "origin", "feat/login"]).expect("push");
        let main = git2::Repository::open(&dir).expect("open");
        commit(&main, &dir, "local-only.txt");
        drop(main);
        let mut idx = index::Index::open_in_memory().expect("index");
        let forge = FakeForge::new(&remote, None, false);
        let said = deliver_in(&dir, true, &forge, &mut idx).expect("delivered");
        assert!(said.contains("no se pudo poner al día"), "{said}");
        // origin/main holds the merged branch (BUG-115): the local branch goes, nothing of it is lost; the local
        // main keeps its own commit for the person to settle
        let r = git2::Repository::open(&dir).expect("open");
        assert!(!has(&r, "feat/login"), "{said}");
        assert!(r.revparse_single("main:local-only.txt").is_ok());
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn a_name_that_git_would_read_as_an_option_is_refused() {
        assert!(check_ref("la rama", "-delete").is_err());
        assert!(check_ref("la base", "").is_err());
        assert!(check_ref("la base", "main").is_ok());
    }

    fn open_pr() -> PrState {
        PrState {
            number: 1,
            url: "https://example.invalid/pull/1".into(),
            title: "t".into(),
            head_ref: "feat/x".into(),
            head_oid: "0".repeat(40),
            base_ref: "main".into(),
            is_draft: false,
            mergeable: Mergeable::Mergeable,
            cross_repository: false,
            checks: Checks::None,
        }
    }

    fn skipped(v: Verdict) -> String {
        match v {
            Verdict::Skip(why) => why,
            Verdict::Merge => "fusionar".to_owned(),
        }
    }

    #[test]
    fn land_verdict_holds_back_a_pull_request_named_in_skip() {
        let pr = open_pr();
        assert_eq!(
            skipped(land_verdict(&pr, "main", false, &[1])),
            "retenido (--skip)"
        );
        assert_eq!(land_verdict(&pr, "main", false, &[2]), Verdict::Merge);
    }

    #[test]
    fn land_verdict_never_merges_again_a_head_the_base_already_holds() {
        assert_eq!(
            skipped(land_verdict(&open_pr(), "main", true, &[])),
            "ya en la base: su punta está en main"
        );
    }

    #[test]
    fn land_verdict_leaves_a_draft() {
        let pr = PrState {
            is_draft: true,
            ..open_pr()
        };
        assert_eq!(skipped(land_verdict(&pr, "main", false, &[])), "borrador");
    }

    #[test]
    fn land_verdict_leaves_a_fork() {
        let pr = PrState {
            cross_repository: true,
            ..open_pr()
        };
        assert_eq!(
            skipped(land_verdict(&pr, "main", false, &[])),
            "viene de un fork"
        );
    }

    #[test]
    fn land_verdict_leaves_a_pull_request_aimed_at_another_branch() {
        let pr = PrState {
            base_ref: "feat/y".into(),
            ..open_pr()
        };
        assert_eq!(
            skipped(land_verdict(&pr, "main", false, &[])),
            "apunta a feat/y, no a main"
        );
    }

    #[test]
    fn land_verdict_leaves_a_conflict_and_an_unknown_mergeability() {
        let conflicting = PrState {
            mergeable: Mergeable::Conflicting,
            ..open_pr()
        };
        assert_eq!(
            skipped(land_verdict(&conflicting, "main", false, &[])),
            "conflicto con main"
        );
        let unknown = PrState {
            mergeable: Mergeable::Unknown,
            ..open_pr()
        };
        assert_eq!(
            skipped(land_verdict(&unknown, "main", false, &[])),
            "GitHub aún no calculó si se puede fusionar"
        );
    }

    #[test]
    fn land_verdict_leaves_failing_and_running_checks() {
        let failing = PrState {
            checks: Checks::Failure,
            ..open_pr()
        };
        assert_eq!(
            skipped(land_verdict(&failing, "main", false, &[])),
            "checks fallan"
        );
        let running = PrState {
            checks: Checks::Pending,
            ..open_pr()
        };
        assert_eq!(
            skipped(land_verdict(&running, "main", false, &[])),
            "checks en curso"
        );
    }

    #[test]
    fn land_verdict_merges_with_passing_checks_and_with_no_checks_at_all() {
        let passing = PrState {
            checks: Checks::Success,
            ..open_pr()
        };
        assert_eq!(land_verdict(&passing, "main", false, &[]), Verdict::Merge);
        assert_eq!(land_verdict(&open_pr(), "main", false, &[]), Verdict::Merge);
    }

    #[test]
    fn land_verdict_names_the_first_reason_that_applies() {
        // a draft, from a fork, aimed elsewhere, in conflict, failing: each earlier reason hides the later ones
        let pr = PrState {
            is_draft: true,
            cross_repository: true,
            base_ref: "feat/y".into(),
            mergeable: Mergeable::Conflicting,
            checks: Checks::Failure,
            ..open_pr()
        };
        assert_eq!(
            skipped(land_verdict(&pr, "main", true, &[1])),
            "retenido (--skip)"
        );
        assert_eq!(
            skipped(land_verdict(&pr, "main", true, &[])),
            "ya en la base: su punta está en main"
        );
        assert_eq!(skipped(land_verdict(&pr, "main", false, &[])), "borrador");
        let pr = PrState {
            is_draft: false,
            ..pr
        };
        assert_eq!(
            skipped(land_verdict(&pr, "main", false, &[])),
            "viene de un fork"
        );
        let pr = PrState {
            cross_repository: false,
            ..pr
        };
        assert_eq!(
            skipped(land_verdict(&pr, "main", false, &[])),
            "apunta a feat/y, no a main"
        );
        let pr = PrState {
            base_ref: "main".into(),
            ..pr
        };
        assert_eq!(
            skipped(land_verdict(&pr, "main", false, &[])),
            "conflicto con main"
        );
        let pr = PrState {
            mergeable: Mergeable::Mergeable,
            ..pr
        };
        assert_eq!(
            skipped(land_verdict(&pr, "main", false, &[])),
            "checks fallan"
        );
    }

    /// What the fake GitHub knows for `land`: the open pull requests, and which merges it was asked for.
    struct LandForge {
        prs: Vec<PrState>,
        remote: PathBuf,
        /// The pull request whose merge moves the remote's `main` to `feat/login`; any other merge is refused.
        mergeable: u64,
        merged: std::cell::RefCell<Vec<u64>>,
        /// Calls of [`Forge::merge`], the path that marks a draft ready: `land` must make none.
        ready_marking_merges: std::cell::Cell<u32>,
        /// Readings still to answer with every pull request `UNKNOWN`, as GitHub does before it computes them.
        unknown_reads: std::cell::Cell<u32>,
        reads: std::cell::Cell<u32>,
    }

    impl Forge for LandForge {
        fn owner(&self) -> &str {
            "acme"
        }
        fn open_prs(&self, _: &str) -> Result<Vec<OpenPr>> {
            Ok(Vec::new())
        }
        fn create_pr(&self, _: &str, _: &str, _: &str, _: &str) -> Result<PrInfo> {
            bail!("land no abre pull requests")
        }
        fn merge(&self, _: u64) -> Result<&'static str> {
            self.ready_marking_merges
                .set(self.ready_marking_merges.get() + 1);
            bail!("land no debe marcar listo ningún pull request")
        }
        fn default_branch(&self) -> Result<String> {
            Ok("main".to_owned())
        }
        fn open_pull_requests(&self) -> Result<Vec<PrState>> {
            self.reads.set(self.reads.get() + 1);
            if self.unknown_reads.get() > 0 {
                self.unknown_reads.set(self.unknown_reads.get() - 1);
                return Ok(self
                    .prs
                    .iter()
                    .map(|p| PrState {
                        mergeable: Mergeable::Unknown,
                        ..p.clone()
                    })
                    .collect());
            }
            Ok(self.prs.clone())
        }
        fn merge_ready(&self, number: u64) -> Result<&'static str> {
            if number != self.mergeable {
                bail!("GitHub rechazó la fusión de #{number}");
            }
            self.merged.borrow_mut().push(number);
            git_in(
                &self.remote,
                &["update-ref", "refs/heads/main", "refs/heads/feat/login"],
            )?;
            Ok("merge")
        }
    }

    /// `delivery` with `feat/login` pushed, and three open pull requests: #1 from `feat/login` (clean), #2 in conflict
    /// and #3 a draft, the last two from heads this clone does not have.
    fn landing(name: &str) -> (PathBuf, PathBuf, PathBuf, LandForge) {
        let (base, dir, wt, remote) = delivery(name);
        git_in(&wt, &["push", "origin", "feat/login"]).expect("push");
        let head = git_in(&wt, &["rev-parse", "HEAD"])
            .expect("head")
            .trim()
            .to_owned();
        let prs = vec![
            PrState {
                number: 1,
                head_ref: "feat/login".into(),
                head_oid: head,
                ..open_pr()
            },
            PrState {
                number: 2,
                head_ref: "feat/other".into(),
                head_oid: "1".repeat(40),
                mergeable: Mergeable::Conflicting,
                ..open_pr()
            },
            PrState {
                number: 3,
                head_ref: "feat/draft".into(),
                head_oid: "2".repeat(40),
                is_draft: true,
                ..open_pr()
            },
        ];
        let forge = LandForge {
            prs,
            remote: remote.clone(),
            mergeable: 1,
            merged: std::cell::RefCell::default(),
            ready_marking_merges: std::cell::Cell::new(0),
            unknown_reads: std::cell::Cell::new(0),
            reads: std::cell::Cell::new(0),
        };
        (base, dir, remote, forge)
    }

    #[test]
    fn a_pull_request_without_its_draft_state_is_an_error_not_a_ready_one() {
        // Codex review of #123: a missing isDraft defaulted to false and could be merged
        let node = serde_json::json!({"number": 7, "url": "u", "headRefOid": "a".repeat(40), "mergeable": "MERGEABLE"});
        assert!(pr_state_from_node(&node).is_err());
        let mut ok = node.clone();
        ok["isDraft"] = serde_json::json!(false);
        assert!(pr_state_from_node(&ok).is_ok());
    }

    #[test]
    fn land_does_not_judge_a_repository_it_cannot_fetch() {
        // Codex review of #123: a failed fetch was only warned about and the stale origin/<base> was trusted
        let (base, dir, remote, forge) = landing("land-nofetch");
        fs::rename(&remote, remote.with_extension("gone")).expect("move the origin away");
        let main = git2::Repository::open(&dir).expect("open");
        assert!(land_one("acme/app", &main, &forge, true, &[]).is_err());
        assert!(forge.merged.borrow().is_empty());
        let _ = fs::remove_dir_all(base);
    }

    /// A home `acme/` with `a-local` (no origin), `b-file` (origin a local folder) and `c-gh` (origin on GitHub).
    fn home_of_three(name: &str) -> PathBuf {
        let home = scratch(name);
        let org = home.join("acme");
        let a = org.join("a-local");
        commit(&init(&a, "main"), &a, "a.txt");
        let b = org.join("b-file");
        let rb = init(&b, "main");
        commit(&rb, &b, "b.txt");
        // Codex review of #127: a host that only contains «github.com» is not GitHub
        rb.remote("origin", "https://github.com.evil.example/acme/b-file.git")
            .expect("origin b");
        let c = org.join("c-gh");
        let rc = init(&c, "main");
        commit(&rc, &c, "c.txt");
        rc.remote("origin", "git@github.com:acme/c-gh.git")
            .expect("origin c");
        home
    }

    #[test]
    fn land_all_skips_a_clone_without_a_github_origin_and_does_not_count_it_as_failed() {
        // BUG-165: «el repositorio no tiene origin» and a file:// origin were counted as failures
        let home = home_of_three("land-skip");
        let opts = LandOpts {
            all: true,
            ..LandOpts::default()
        };
        let asked = std::cell::RefCell::new(Vec::new());
        let mut said = Vec::new();
        let answer = land(
            Some(&home),
            &[],
            &opts,
            &|dir: &Path| {
                asked.borrow_mut().push(dir.to_path_buf());
                bail!("sin red en la prueba")
            },
            &mut |l: &str| said.push(l.to_owned()),
        )
        .expect("land");
        let text = said.join("\n");
        assert_eq!(
            asked.borrow().len(),
            1,
            "only the GitHub clone reaches the forge: {text}"
        );
        assert!(
            text.contains("a-local") && text.contains("b-file") && text.contains("se salta"),
            "{text}"
        );
        let failure = answer.failure.expect("c-gh failed");
        assert!(format!("{failure}").starts_with("1 "), "{failure}");
        let _ = fs::remove_dir_all(home);
    }

    #[test]
    fn land_names_an_explicit_repository_without_a_github_origin_as_a_failure() {
        let home = home_of_three("land-explicit");
        let answer = land(
            Some(&home),
            &["acme/a-local".to_owned()],
            &LandOpts::default(),
            &|_: &Path| bail!("not reached"),
            &mut |_: &str| {},
        )
        .expect("land");
        assert!(answer.failure.is_some());
        let _ = fs::remove_dir_all(home);
    }

    #[test]
    fn land_prints_each_repository_before_it_reads_the_next() {
        // BUG-164: every line came at the end of a ten-minute --all
        let home = home_of_three("land-stream");
        let events = std::cell::RefCell::new(Vec::new());
        let _ = land(
            Some(&home),
            &[],
            &LandOpts {
                all: true,
                ..LandOpts::default()
            },
            &|_: &Path| {
                events.borrow_mut().push("forge c-gh".to_owned());
                bail!("sin red en la prueba")
            },
            &mut |l: &str| events.borrow_mut().push(l.to_owned()),
        )
        .expect("land");
        let ev = events.borrow();
        let first_skip = ev
            .iter()
            .position(|e| e.contains("a-local"))
            .expect("a-local said");
        let forge = ev
            .iter()
            .position(|e| e == "forge c-gh")
            .expect("forge asked");
        assert!(first_skip < forge, "{ev:?}");
        let _ = fs::remove_dir_all(home);
    }

    #[test]
    fn land_reads_again_while_github_has_not_computed_mergeability() {
        // seen 2026-12-16 on inovacc-shared/specs: the first reading gave UNKNOWN for 15 of 56 pull requests
        let (base, _dir, _remote, forge) = landing("land-unknown");
        forge.unknown_reads.set(2);
        let prs = settled_pull_requests(&forge, 4, std::time::Duration::ZERO).expect("prs");
        assert_eq!(forge.reads.get(), 3);
        assert!(prs.iter().all(|p| p.mergeable != Mergeable::Unknown));
        forge.unknown_reads.set(9);
        forge.reads.set(0);
        let prs = settled_pull_requests(&forge, 4, std::time::Duration::ZERO).expect("prs");
        assert_eq!(forge.reads.get(), 4);
        assert!(prs.iter().all(|p| p.mergeable == Mergeable::Unknown));
        let _ = fs::remove_dir_all(base);
    }

    fn remote_main(remote: &Path) -> String {
        git_in(remote, &["rev-parse", "refs/heads/main"])
            .expect("main")
            .trim()
            .to_owned()
    }

    #[test]
    fn land_without_apply_names_each_verdict_and_merges_nothing() {
        let (base, dir, remote, forge) = landing("land-dry");
        let before = remote_main(&remote);
        let main = git2::Repository::open(&dir).expect("open");
        let answer = land_one("acme/app", &main, &forge, false, &[]).expect("land");
        let verdicts: Vec<(u64, Verdict)> = answer
            .rows
            .iter()
            .map(|r| (r.number, r.verdict.clone()))
            .collect();
        assert_eq!(
            verdicts,
            vec![
                (1, Verdict::Merge),
                (2, Verdict::Skip("conflicto con main".into())),
                (3, Verdict::Skip("borrador".into())),
            ]
        );
        assert!(answer.rows.iter().all(|r| r.merged.is_none()));
        assert!(forge.merged.borrow().is_empty());
        assert_eq!(remote_main(&remote), before);
        assert!(!dir.join("login.txt").exists());
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn land_with_apply_merges_the_clean_one_and_brings_the_base_checkout_up_to_date() {
        let (base, dir, remote, forge) = landing("land-apply");
        let before = remote_main(&remote);
        let main = git2::Repository::open(&dir).expect("open");
        let answer = land_one("acme/app", &main, &forge, true, &[]).expect("land");
        assert_eq!(*forge.merged.borrow(), vec![1]);
        assert_ne!(remote_main(&remote), before);
        let merged: Vec<(u64, Option<bool>)> =
            answer.rows.iter().map(|r| (r.number, r.merged)).collect();
        assert_eq!(merged, vec![(1, Some(true)), (2, None), (3, None)]);
        assert!(
            dir.join("login.txt").is_file(),
            "el checkout base no se puso al día: {:?}",
            answer.notes
        );
        assert!(
            answer.notes.iter().any(|n| n.contains("al día con origin")),
            "{:?}",
            answer.notes
        );
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn land_records_a_refused_merge_with_its_reason_and_goes_on() {
        let (base, dir, _remote, mut forge) = landing("land-refused");
        // #2 becomes mergeable on paper, but the fake refuses it: #1 must still be merged after it
        forge.prs[1].mergeable = Mergeable::Mergeable;
        let main = git2::Repository::open(&dir).expect("open");
        let answer = land_one("acme/app", &main, &forge, true, &[]).expect("land");
        let second = &answer.rows[1];
        assert_eq!(second.merged, Some(false));
        assert!(
            second
                .error
                .as_deref()
                .is_some_and(|e| e.contains("rechazó la fusión de #2")),
            "{second:?}"
        );
        assert_eq!(answer.rows[0].merged, Some(true));
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn land_never_merges_again_a_pull_request_whose_head_the_base_holds() {
        let (base, dir, remote, forge) = landing("land-inbase");
        // the base already holds the head of #1 (merged elsewhere, then the pull request left open)
        git_in(
            &remote,
            &["update-ref", "refs/heads/main", "refs/heads/feat/login"],
        )
        .expect("merge elsewhere");
        let main = git2::Repository::open(&dir).expect("open");
        let answer = land_one("acme/app", &main, &forge, true, &[]).expect("land");
        assert_eq!(
            answer.rows[0].verdict,
            Verdict::Skip("ya en la base: su punta está en main".into())
        );
        assert!(forge.merged.borrow().is_empty());
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn land_never_marks_a_draft_ready_nor_calls_the_merge_that_does() {
        let (base, dir, _remote, mut forge) = landing("land-draft");
        // even a draft GitHub reports as mergeable, with no checks, is left alone
        forge.prs[2].mergeable = Mergeable::Mergeable;
        let main = git2::Repository::open(&dir).expect("open");
        let answer = land_one("acme/app", &main, &forge, true, &[]).expect("land");
        assert_eq!(forge.ready_marking_merges.get(), 0);
        assert!(!forge.merged.borrow().contains(&3));
        assert_eq!(answer.rows[2].verdict, Verdict::Skip("borrador".into()));
        assert_eq!(answer.rows[2].merged, None);
        let _ = fs::remove_dir_all(base);
    }
}
