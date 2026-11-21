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

/// What `sounding feature` was asked besides the repository and the name.
#[derive(Clone, Copy)]
pub struct FeatureAsk<'a> {
    pub from: Option<&'a str>,
    pub done: bool,
    pub harness: Option<&'a str>,
    /// The branch's kind, its prefix.
    pub kind: &'a str,
    /// Only answer whether the branch may be made.
    pub check: bool,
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
) -> Result<()> {
    let FeatureAsk {
        from,
        done,
        harness,
        kind,
        check,
    } = *ask;
    let path = resolve_repo(home, repo)?;
    let repo = worktree::main_repository(&path)?;
    if done {
        let d = worktree::done(&repo, name)?;
        println!(
            "{}: carpeta {}, rama {}",
            d.worktree,
            if d.cleared_leftover {
                "quitada (era un resto vacío de una baja a medias; registro limpiado)"
            } else if d.removed_folder {
                "quitada"
            } else {
                "se queda"
            },
            d.deleted_branch
                .as_deref()
                .map_or_else(|| "se queda".to_owned(), |b| format!("{b} borrada"))
        );
        for k in &d.kept {
            println!("  {k}");
        }
        return Ok(());
    }
    let root = match home {
        Some(h) => worktree::worktrees_root(h),
        None => repo
            .workdir()
            .and_then(Path::parent)
            .map_or_else(|| PathBuf::from("worktrees"), |p| p.join("worktrees")),
    };
    let name = project::slug(name);
    if check {
        // the consultation: what would be made and whether it may be, nothing changed
        let v = worktree::consult(&repo, &name, kind, from, &root)?;
        if let Some(n) = worktree::open_notice(&worktree::open_names(&repo)?) {
            println!("{n}");
        }
        match &v.refusal {
            None => println!(
                "sí  {}  en {}  desde {}\n    créala con: sounding feature {name} --repo {} --kind {kind}",
                v.branch,
                v.folder.display(),
                v.base,
                path.display()
            ),
            Some(why) => {
                println!("no  {}: {why}", v.branch);
                bail!("Sounding no deja crear {} ahora", v.branch);
            }
        }
        return Ok(());
    }
    if let Some(n) = worktree::open_notice(&worktree::open_names(&repo)?) {
        println!("{n}");
    }
    let f = worktree::start_kind(&repo, &name, kind, from, &root)?;
    println!(
        "feature  {}  en {}  desde {}",
        f.branch.as_deref().unwrap_or(""),
        f.path.display(),
        from.map_or_else(|| worktree::base_branch(&repo), str::to_owned)
    );
    if f.path.join(".gitmodules").is_file() {
        // a worktree starts with its submodules empty: the build needs them
        let st = std::process::Command::new("git")
            .arg("-C")
            .arg(&f.path)
            .args(["submodule", "update", "--init", "--recursive"])
            .status();
        match st {
            Ok(s) if s.success() => println!("submódulos traídos"),
            Ok(s) => println!("los submódulos no se trajeron (git terminó con {s}): corre «git submodule update --init --recursive» en la carpeta"),
            Err(e) => println!("los submódulos no se trajeron ({e}): corre «git submodule update --init --recursive» en la carpeta"),
        }
    }
    if let Some(h @ ("claude" | "codex")) = harness.map(str::to_lowercase).as_deref() {
        crate::newproject::launch(h, &f.path)?;
    }
    println!("cd \"{}\"", f.path.display());
    Ok(())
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
    let mut out = format!(
        "{}  (base {})\n",
        repo.workdir().unwrap_or_else(|| repo.path()).display(),
        worktree::base_branch(&repo)
    );
    for f in &list {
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
        out.push_str(&format!(
            "  {:<44} {:<32} {:<12} {:<16} {}\n",
            f.name,
            f.branch.as_deref().unwrap_or("-"),
            f.state(),
            state,
            if f.merged {
                "ya en la base".to_owned()
            } else {
                format!("{} commits por delante", f.ahead)
            }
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
        if finish {
            match janitor::finish(p, now) {
                Ok(a) => acts = a,
                Err(e) => out.push_str(&format!("{}: {e}\n", p.display())),
            }
        }
        let Ok(list) = worktree::main_repository(p).and_then(|r| worktree::list(&r)) else {
            continue;
        };
        if list.is_empty() && acts.is_empty() {
            continue;
        }
        removed += acts.done.len();
        refused += acts.refused.len();
        out.push_str(&format!("{}\n", repo_label(home, p)));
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
            out.push_str(&row(
                if why.is_some() { "se queda" } else { f.state() },
                &f.name,
                f.branch
                    .as_deref()
                    .filter(|b| *b != "HEAD")
                    .unwrap_or("(sin rama)"),
                why.as_deref().unwrap_or(""),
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

fn now() -> i64 {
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
    let unreadable = unread.len();
    errors.extend(unread);
    let mut swept: Vec<(PathBuf, janitor::Swept)> = Vec::new();
    if sweep {
        if *worktrees {
            let mut removed = false;
            for j in &found {
                match janitor::remove_worktrees(&j.repo, what, branches, now) {
                    Ok(a) => {
                        removed |= !a.done.is_empty();
                        acts_of(&mut acts, &j.repo).absorb(a);
                    }
                    Err(e) => errors.push((j.repo.clone(), format!("worktrees: {e}"))),
                }
            }
            if removed {
                // the branches of the removed worktrees are checked out nowhere now
                found = inspect_all(&paths).0;
            }
        }
        for j in &found {
            let mut s = janitor::Swept::default();
            if !branches.is_empty() {
                match janitor::sweep_named(&j.repo, branches, now) {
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
        let missing: usize = found
            .iter()
            .map(|j| {
                j.missing_worktrees.len() + j.leftover_worktrees.len() + j.broken_worktrees.len()
            })
            .sum();
        let radius: usize = found.iter().map(Janitor::blast_radius).sum();
        out.push_str(&format!(
            "{} repositorios ({} no se pudieron leer): {} ramas y worktrees a tener en cuenta; {} ya en la base, {} respaldadas en su remoto, {} sin rama remota, {} viejas sin integrar, {} recientes, {} worktrees sin carpeta o sin gitdir\n\n",
            found.len(),
            unreadable,
            radius,
            merged,
            pushed,
            gone,
            stale,
            recent,
            missing
        ));
        let with_branches: Vec<&Janitor> = found.iter().filter(|j| j.blast_radius() > 0).collect();
        for j in with_branches.iter().take(30) {
            out.push_str(&render(j, now, false));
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
const SWEEP_HINT: &str = "\n--sweep borra las ramas que ya están en la base y quita los worktrees sin carpeta, sin gitdir o con la carpeta vacía (restos de una baja a medias); con --pushed, --gone o --stale borra también esas clases (commits que la base no tiene: nombra solo las que quieras; sin rama troncal solo van las integradas, y archive/, wip/, backup/ y snapshot/ se quedan); con --worktrees quita antes los worktrees enlazados terminados (limpios, sin bloqueo, en una rama que la base tiene, nombrada, o respaldada con --pushed/--gone); con --branch <rama> (un solo --repo, repetible) borra exactamente esa rama sea cual sea su clase. Sin --sweep: --rename-master renombra master a main; --trunk <rama> (un solo --repo) crea main en esa rama donde no hay main; --sync-main mueve main a origin/main cuando está por detrás; --adopt deja el checkout principal en main. Cada acto escribe antes su línea en .git\\sounding-janitor.log (hora, commit, clase, rama) y lo que no se hace se dice con su motivo.\n";

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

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
}
