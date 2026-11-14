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

/// `sounding feature <name>`: the branch `feat/<name>` and its folder; with `done`, the end of it.
///
/// # Errors
/// Fails when the repository cannot be found or git fails.
pub fn feature(
    home: Option<&Path>,
    repo: Option<&str>,
    name: &str,
    from: Option<&str>,
    done: bool,
    harness: Option<&str>,
) -> Result<()> {
    let path = resolve_repo(home, repo)?;
    let repo = worktree::main_repository(&path)?;
    if done {
        let d = worktree::done(&repo, name)?;
        println!(
            "{}: carpeta {}, rama {}",
            d.worktree,
            if d.removed_folder {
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
    let f = worktree::start(&repo, &name, from, &root)?;
    println!(
        "feature  {}  en {}  desde {}",
        f.branch.as_deref().unwrap_or(""),
        f.path.display(),
        from.map_or_else(|| worktree::base_branch(&repo), str::to_owned)
    );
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
pub fn worktrees(home: Option<&Path>, repo: Option<&str>, json: bool) -> Result<String> {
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
        } else {
            match f.dirty {
                Some(0) => "limpio".to_owned(),
                Some(n) => format!("{n} sin commit"),
                None => "no se pudo leer".to_owned(),
            }
        };
        out.push_str(&format!(
            "  {:<36} {:<32} {:<16} {}\n",
            f.name,
            f.branch.as_deref().unwrap_or("-"),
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

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0))
}

fn render(j: &Janitor, now: i64, detail: bool) -> String {
    let days = |t: i64| (now - t) / 86_400;
    let mut out = format!(
        "{}  base {}  ramas {}  (copias {})  worktrees {}  →  {} a tener en cuenta\n",
        j.repo.display(),
        j.base,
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
    section("su rama remota ya no existe", &j.gone);
    section("sin tocar hace tiempo y no están en la base", &j.stale);
    if !j.missing_worktrees.is_empty() {
        out.push_str(&format!(
            "  worktrees cuya carpeta ya no existe ({}): {}\n",
            j.missing_worktrees.len(),
            j.missing_worktrees.join(", ")
        ));
    }
    out
}

/// `sounding janitor`: one repository in detail, or with `all` every repository under the home, most branches first.
/// With `sweep`, deletes the branches the base holds and prunes the worktrees whose folder is gone.
///
/// # Errors
/// Fails when the repository cannot be found or read.
pub fn janitor(
    home: Option<&Path>,
    repo: Option<&str>,
    all: bool,
    stale_days: i64,
    sweep: bool,
    json: bool,
) -> Result<String> {
    let now = now();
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
    let mut found: Vec<Janitor> = Vec::new();
    let mut unreadable = 0usize;
    for p in &paths {
        match janitor::inspect(p, stale_days, now) {
            Ok(j) => found.push(j),
            Err(_) => unreadable += 1,
        }
    }
    found.sort_by(|a, b| {
        b.blast_radius()
            .cmp(&a.blast_radius())
            .then(a.repo.cmp(&b.repo))
    });
    let mut swept = Vec::new();
    if sweep {
        for j in &found {
            if j.merged.is_empty() && j.missing_worktrees.is_empty() {
                continue;
            }
            swept.push((j.repo.clone(), janitor::sweep(&j.repo, j)?));
        }
    }
    if json {
        return Ok(serde_json::to_string_pretty(&serde_json::json!({
            "repositories": found,
            "unreadable": unreadable,
            "swept": swept.iter().map(|(p, s)| serde_json::json!({"repo": p, "swept": s})).collect::<Vec<_>>(),
        }))?);
    }
    let mut out = String::new();
    if all {
        let merged: usize = found.iter().map(|j| j.merged.len()).sum();
        let stale: usize = found.iter().map(|j| j.stale.len()).sum();
        let gone: usize = found.iter().map(|j| j.gone.len()).sum();
        let missing: usize = found.iter().map(|j| j.missing_worktrees.len()).sum();
        let radius: usize = found.iter().map(Janitor::blast_radius).sum();
        out.push_str(&format!(
            "{} repositorios ({} no se pudieron leer): {} ramas y worktrees a tener en cuenta; {} ya en la base, {} sin rama remota, {} viejas sin integrar, {} worktrees sin carpeta\n\n",
            found.len(),
            unreadable,
            radius,
            merged,
            gone,
            stale,
            missing
        ));
        for j in found.iter().filter(|j| j.blast_radius() > 0).take(30) {
            out.push_str(&render(j, now, false));
        }
    } else {
        for j in &found {
            out.push_str(&render(j, now, true));
        }
    }
    for (p, s) in &swept {
        out.push_str(&format!(
            "\nlimpiado {}: {} ramas borradas ({}), {} worktrees sin carpeta quitados\n",
            p.display(),
            s.deleted_branches.len(),
            s.deleted_branches.join(", "),
            s.pruned_worktrees.len()
        ));
    }
    if !sweep
        && found
            .iter()
            .any(|j| !j.merged.is_empty() || !j.missing_worktrees.is_empty())
    {
        out.push_str("\n--sweep borra las ramas que ya están en la base y quita los worktrees sin carpeta; nada más.\n");
    }
    Ok(out)
}
