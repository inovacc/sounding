//! `sounding janitor --remote`: the remote half of the janitor, read only. Each repository named by `--repo
//! <owner/name>` or every repository of `--org <owner>` (archived ones left out) is read through the GitHub CLI and
//! classed by [`project::remote::inventory`]; the answer is one line per repository and, with `--json`, the rows.

use std::process::Command;

use project::remote::{BranchClass, OpenPr, RemoteInventory, RepoMeta, Source};
use serde_json::Value;

/// The `gh`-backed [`Source`].
pub struct Gh;

fn gh_json(args: &[&str]) -> Result<Value, String> {
    let out = Command::new("gh")
        .args(args)
        .output()
        .map_err(|e| format!("gh: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(err.lines().next().unwrap_or("gh failed").trim().to_owned());
    }
    serde_json::from_slice(&out.stdout).map_err(|e| format!("gh answered something that is not JSON: {e}"))
}

/// `gh api --paginate` prints one JSON array per page back to back; this joins them.
fn gh_pages(endpoint: &str) -> Result<Vec<Value>, String> {
    let out = Command::new("gh")
        .args(["api", "--paginate", endpoint])
        .output()
        .map_err(|e| format!("gh: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(err.lines().next().unwrap_or("gh failed").trim().to_owned());
    }
    let mut items = Vec::new();
    for page in serde_json::Deserializer::from_slice(&out.stdout).into_iter::<Value>() {
        match page.map_err(|e| format!("gh answered something that is not JSON: {e}"))? {
            Value::Array(a) => items.extend(a),
            other => items.push(other),
        }
    }
    Ok(items)
}

impl Source for Gh {
    fn meta(&self, repo: &str) -> Result<RepoMeta, String> {
        let v = gh_json(&["api", &format!("repos/{repo}")])?;
        Ok(RepoMeta {
            full_name: v["full_name"].as_str().unwrap_or(repo).to_owned(),
            default_branch: v["default_branch"].as_str().unwrap_or("main").to_owned(),
            fork: v["fork"].as_bool().unwrap_or(false),
            parent: v["parent"]["full_name"].as_str().map(str::to_owned),
            archived: v["archived"].as_bool().unwrap_or(false),
        })
    }

    fn branches(&self, repo: &str) -> Result<Vec<(String, String)>, String> {
        Ok(gh_pages(&format!("repos/{repo}/branches?per_page=100"))?
            .iter()
            .filter_map(|b| Some((b["name"].as_str()?.to_owned(), b["commit"]["sha"].as_str()?.to_owned())))
            .collect())
    }

    fn open_prs(&self, repo: &str) -> Result<Vec<OpenPr>, String> {
        Ok(gh_pages(&format!("repos/{repo}/pulls?state=open&per_page=100"))?
            .iter()
            .filter_map(|p| {
                Some(OpenPr {
                    number: p["number"].as_u64()?,
                    // a pull request from another repository's branch has a head this repository does not hold
                    head: if p["head"]["repo"]["full_name"].as_str() == Some(repo) {
                        p["head"]["ref"].as_str()?.to_owned()
                    } else {
                        String::new()
                    },
                    draft: p["draft"].as_bool().unwrap_or(false),
                    title: p["title"].as_str().unwrap_or_default().to_owned(),
                })
            })
            .collect())
    }

    fn ahead(&self, repo: &str, base: &str, sha: &str) -> Result<Option<u64>, String> {
        match gh_json(&["api", &format!("repos/{repo}/compare/{base}...{sha}")]) {
            Ok(v) => Ok(v["ahead_by"].as_u64()),
            Err(e) if e.contains("No common ancestor") => Ok(None),
            Err(e) => Err(e),
        }
    }

    fn has_commit(&self, repo: &str, sha: &str) -> Result<bool, String> {
        let st = Command::new("gh")
            .args(["api", "--silent", &format!("repos/{repo}/commits/{sha}")])
            .output()
            .map_err(|e| format!("gh: {e}"))?;
        Ok(st.status.success())
    }
}

/// The repositories of `org` that are not archived.
///
/// # Errors
/// When `gh repo list` fails.
pub fn org_repos(org: &str) -> Result<Vec<String>, String> {
    let v = gh_json(&[
        "repo",
        "list",
        org,
        "--limit",
        "2000",
        "--no-archived",
        "--json",
        "nameWithOwner",
    ])?;
    Ok(v.as_array()
        .map(|a| a.iter().filter_map(|r| r["nameWithOwner"].as_str().map(str::to_owned)).collect())
        .unwrap_or_default())
}

/// One line for one repository.
#[must_use]
pub fn line(inv: &RemoteInventory) -> String {
    if inv.clean() {
        return format!("{}  {}  limpio", inv.repo, inv.default_branch);
    }
    let mut parts = vec![format!("{} PR abiertos", inv.prs.len())];
    for (class, word) in [
        (BranchClass::InBase, "ya en la base"),
        (BranchClass::WithPr, "con PR"),
        (BranchClass::NeedsPr, "con trabajo y sin PR"),
        (BranchClass::Unrelated, "sin historia común"),
        (BranchClass::Upstream, "del upstream"),
        (BranchClass::ForkOwn, "propias del fork"),
    ] {
        let n = inv.count(class);
        if n > 0 {
            parts.push(format!("{n} {word}"));
        }
    }
    format!(
        "{}  {}{}  {} ramas: {}",
        inv.repo,
        inv.default_branch,
        if inv.fork { " (fork)" } else { "" },
        inv.branches.len(),
        parts.join(", ")
    )
}

/// Runs the inventory over `repos` and `orgs`; a repository that fails is named and the others go on.
///
/// # Errors
/// When an organization cannot be listed.
pub fn run(repos: &[String], orgs: &[String], json: bool) -> Result<String, String> {
    let mut names: Vec<String> = repos.to_vec();
    for org in orgs {
        names.extend(org_repos(org)?);
    }
    let mut rows = Vec::new();
    let mut lines = Vec::new();
    let mut failed = 0usize;
    for name in &names {
        match project::remote::inventory(&Gh, name) {
            Ok(inv) => {
                lines.push(line(&inv));
                rows.push(inv);
            }
            Err(e) => {
                failed += 1;
                lines.push(format!("{name}  no se pudo leer: {e}"));
            }
        }
    }
    let dirty = rows.iter().filter(|r| !r.clean()).count();
    let prs: usize = rows.iter().map(|r| r.prs.len()).sum();
    let branches: usize = rows.iter().map(|r| r.branches.len()).sum();
    if json {
        return serde_json::to_string_pretty(&rows).map_err(|e| e.to_string());
    }
    Ok(format!(
        "{} repositorios en el remoto ({failed} no se pudieron leer): {dirty} con algo además de su rama base, {prs} PR abiertos, {branches} ramas\n\n{}",
        names.len(),
        lines.join("\n")
    ))
}
