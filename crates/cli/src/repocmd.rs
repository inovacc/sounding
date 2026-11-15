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

fn client() -> Result<github::Client> {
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
            "{full} ya está en {}: no se clona otra copia; `sounding move <carpeta> --dest {}` lo trae con su trabajo",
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
    let full = format!("{}/{}", repo.owner(), repo.name());
    if let Some(said) = already_here(idx, &full, dest)? {
        return Ok(said);
    }
    let c = match session {
        Some(c) => c,
        None => client()?,
    };
    let plan = c
        .repo_clone_plan(&repo, github::repo::GitProtocol::Https)
        .with_context(|| format!("leyendo {full} en GitHub"))?;
    let key = domain::origin::normalize_origin(&plan.clone_url)
        .with_context(|| format!("la dirección de {full} no da organización y nombre"))?;
    let target = dest.join(&key.org).join(&key.repo);
    if target.exists() && std::fs::read_dir(&target).is_ok_and(|mut d| d.next().is_some()) {
        bail!(
            "{} existe y no está vacía: no se clona encima",
            target.display()
        );
    }
    github::gitcli::clone(&plan, &target)?;
    let mut seen = ScanOutcome::default();
    store_read(
        idx,
        &target,
        &read_repo(&target, git::ScanLimits::default()),
        &mut seen,
    )?;
    let mut s = format!("{full} clonado en {}", target.display());
    if plan.upstream.is_some() {
        s.push_str(", con su upstream");
    }
    s.push_str(if seen.indexed > 0 {
        "; indexado"
    } else {
        "; no se pudo indexar"
    });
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
            !said.contains("sounding move"),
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
            said.contains("sounding move"),
            "a copy in an old folder is brought, not taken as in place: {said}"
        );

        let elsewhere = base.join("other");
        let said = clone(&mut idx, "acme/tool", &elsewhere).expect("answer");
        assert!(
            said.contains("sounding move"),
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
}
