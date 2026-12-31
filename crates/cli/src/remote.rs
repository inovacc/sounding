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
    serde_json::from_slice(&out.stdout)
        .map_err(|e| format!("gh answered something that is not JSON: {e}"))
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

/// The [`RepoMeta`] of `repo` out of what `gh api repos/<repo>` answered.
pub(crate) fn meta_of(repo: &str, v: &Value) -> RepoMeta {
    RepoMeta {
        full_name: v["full_name"].as_str().unwrap_or(repo).to_owned(),
        default_branch: v["default_branch"].as_str().unwrap_or("main").to_owned(),
        fork: v["fork"].as_bool().unwrap_or(false),
        parent: v["parent"]["full_name"].as_str().map(str::to_owned),
        archived: v["archived"].as_bool().unwrap_or(false),
    }
}

impl Source for Gh {
    fn meta(&self, repo: &str) -> Result<RepoMeta, String> {
        let v = gh_json(&["api", &format!("repos/{repo}")])?;
        Ok(meta_of(repo, &v))
    }

    fn branches(&self, repo: &str) -> Result<Vec<(String, String)>, String> {
        Ok(gh_pages(&format!("repos/{repo}/branches?per_page=100"))?
            .iter()
            .filter_map(|b| {
                Some((
                    b["name"].as_str()?.to_owned(),
                    b["commit"]["sha"].as_str()?.to_owned(),
                ))
            })
            .collect())
    }

    fn open_prs(&self, repo: &str) -> Result<Vec<OpenPr>, String> {
        Ok(
            gh_pages(&format!("repos/{repo}/pulls?state=open&per_page=100"))?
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
                        base: p["base"]["ref"].as_str().unwrap_or_default().to_owned(),
                    })
                })
                .collect(),
        )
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
        .map(|a| {
            a.iter()
                .filter_map(|r| r["nameWithOwner"].as_str().map(str::to_owned))
                .collect()
        })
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

/// The `<org>/<repo>` names `--repo` gives. A folder is read as its main repository's `origin` on github.com (BUG-166:
/// the path went to gh, which answered 404); anything else is taken as a name already.
///
/// # Errors
/// A folder that is not a repository, or whose `origin` is missing or not on github.com.
pub fn remote_names(repos: &[String]) -> Result<Vec<String>, String> {
    repos
        .iter()
        .map(|r| {
            let path = std::path::Path::new(r);
            // Codex review of #129: `<org>/<repo>` is a name even when a folder of that name sits in the current one
            if is_repo_name(r) || !path.is_dir() {
                return Ok(r.clone());
            }
            let repo = project::worktree::main_repository(path)
                .map_err(|e| format!("{r}: no es un repositorio: {e}"))?;
            let url = repo
                .find_remote("origin")
                .ok()
                .and_then(|o| o.url().map(str::to_owned))
                .ok_or_else(|| format!("{r}: no tiene origin, no hay nada que leer en GitHub"))?;
            match domain::origin::normalize_origin(&url) {
                Some(k) if k.host == "github.com" => Ok(format!("{}/{}", k.org, k.repo)),
                _ => Err(format!("{r}: su origin no está en GitHub ({url})")),
            }
        })
        .collect()
}

/// `<org>/<repo>`: two non-empty parts, one `/`, no `\`, no `:` and neither part `.` or `..`.
fn is_repo_name(s: &str) -> bool {
    !s.contains(['\\', ':'])
        && s.split_once('/').is_some_and(|(o, r)| {
            !o.is_empty()
                && !r.is_empty()
                && !r.contains('/')
                && ![o, r].iter().any(|p| *p == "." || *p == "..")
        })
}

/// Runs the inventory over `repos` and `orgs`; a repository that fails is named and the others go on.
///
/// # Errors
/// When an organization cannot be listed.
pub fn run(repos: &[String], orgs: &[String], json: bool) -> Result<(String, usize), String> {
    let mut names: Vec<String> = remote_names(repos)?;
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
        return Ok((
            serde_json::to_string_pretty(&rows).map_err(|e| e.to_string())?,
            failed,
        ));
    }
    Ok((
        format!(
            "{} repositorios en el remoto ({failed} no se pudieron leer): {dirty} con algo además de su rama base, {prs} PR abiertos, {branches} ramas\n\n{}",
            names.len(),
            lines.join("\n")
        ),
        failed,
    ))
}

// ---- --apply: the action, with the rule of 2026-12-04 ----

use project::remote::{BranchRow, Ci, PrCheck, Verdict};
use std::io::Write as _;

/// Where every tip is written before anything on the remote changes.
fn log_path() -> std::path::PathBuf {
    let base =
        std::env::var_os("LOCALAPPDATA").map_or_else(std::env::temp_dir, std::path::PathBuf::from);
    base.join("Sounding").join("remote-janitor.log")
}

fn log(line: &str) -> Result<(), String> {
    let path = log_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("log: {e}"))?;
    }
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|e| format!("log {}: {e}", path.display()))?;
    let now = time_now();
    writeln!(f, "{now} {line}").map_err(|e| format!("log: {e}"))
}

fn time_now() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    format!("unix:{secs}")
}

fn gh_ok(args: &[&str]) -> Result<Value, String> {
    gh_json(args)
}

/// The merge method `repo` allows, read from its settings ([`project::remote::merge_method`]).
fn merge_method_of(repo: &str) -> Result<&'static str, String> {
    let v = gh_json(&["api", &format!("repos/{repo}")])?;
    let allowed = |f: &str| v.get(f).and_then(Value::as_bool).unwrap_or(false);
    project::remote::merge_method(
        allowed("allow_merge_commit"),
        allowed("allow_squash_merge"),
        allowed("allow_rebase_merge"),
    )
    .ok_or_else(|| format!("{repo} no admite ningún método de fusión"))
}

fn delete_branch(repo: &str, name: &str) -> Result<(), String> {
    let st = Command::new("gh")
        .args([
            "api",
            "-X",
            "DELETE",
            &format!("repos/{repo}/git/refs/heads/{name}"),
        ])
        .output()
        .map_err(|e| format!("gh: {e}"))?;
    if st.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&st.stderr)
            .lines()
            .next()
            .unwrap_or("delete failed")
            .to_owned())
    }
}

/// Keeps a branch's tip as `archive/<name>`, checks the tag is there, then deletes the branch.
fn tag_then_delete(repo: &str, row: &BranchRow) -> Result<(), String> {
    let tag = format!("refs/tags/archive/{}", row.name);
    let _ = gh_ok(&[
        "api",
        "-X",
        "POST",
        &format!("repos/{repo}/git/refs"),
        "-f",
        &format!("ref={tag}"),
        "-f",
        &format!("sha={}", row.tip),
    ]);
    let got = gh_ok(&["api", &format!("repos/{repo}/git/{tag}")])?;
    if got["object"]["sha"].as_str() != Some(row.tip.as_str()) {
        return Err(format!("the tag {tag} does not point at {}", row.tip));
    }
    delete_branch(repo, &row.name)
}

fn retarget_children(
    repo: &str,
    prs: &[OpenPr],
    branch: &str,
    default_branch: &str,
) -> Result<usize, String> {
    let mut n = 0;
    for child in prs.iter().filter(|p| p.base == branch) {
        gh_ok(&[
            "api",
            "-X",
            "PATCH",
            &format!("repos/{repo}/pulls/{}", child.number),
            "-f",
            &format!("base={default_branch}"),
        ])?;
        n += 1;
    }
    Ok(n)
}

fn pr_check(repo: &str, number: u64) -> Result<(PrCheck, String), String> {
    let mut v = gh_ok(&["api", &format!("repos/{repo}/pulls/{number}")])?;
    for _ in 0..5 {
        if !v["mergeable"].is_null() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_secs(2));
        v = gh_ok(&["api", &format!("repos/{repo}/pulls/{number}")])?;
    }
    let sha = v["head"]["sha"].as_str().unwrap_or_default().to_owned();
    let runs = gh_ok(&[
        "api",
        &format!("repos/{repo}/commits/{sha}/check-runs?per_page=100"),
    ])?;
    let status = gh_ok(&["api", &format!("repos/{repo}/commits/{sha}/status")])?;
    let mut states: Vec<&str> = runs["check_runs"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|r| r["conclusion"].as_str().unwrap_or("pending"))
                .collect()
        })
        .unwrap_or_default();
    if status["total_count"].as_u64().unwrap_or(0) > 0 {
        states.push(status["state"].as_str().unwrap_or("pending"));
    }
    let ci = if states.is_empty() {
        Ci::None
    } else if states.iter().any(|s| {
        matches!(
            *s,
            "failure" | "error" | "cancelled" | "timed_out" | "action_required"
        )
    }) {
        Ci::Failed
    } else if states
        .iter()
        .any(|s| matches!(*s, "pending" | "queued" | "in_progress"))
    {
        Ci::Pending
    } else {
        Ci::Passed
    };
    Ok((
        PrCheck {
            mergeable: v["mergeable"].as_bool(),
            ci,
            secret: diff_has_secret(repo, number),
        },
        sha,
    ))
}

/// The leak scanner over the pull request's diff; a scan that cannot run counts as a finding.
fn diff_has_secret(repo: &str, number: u64) -> bool {
    let Ok(diff) = Command::new("gh")
        .args(["pr", "diff", &number.to_string(), "-R", repo])
        .output()
    else {
        return true;
    };
    if !diff.status.success() {
        return true;
    }
    let child = Command::new("gitleaks")
        .args(["stdin", "--no-banner", "--redact", "--log-level", "error"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
    let Ok(mut child) = child else { return true };
    if let Some(mut stdin) = child.stdin.take()
        && stdin.write_all(&diff.stdout).is_err()
    {
        return true;
    }
    child.wait().map_or(true, |st| !st.success())
}

fn open_pr(repo: &str, branch: &str, base: &str, ahead: Option<u64>) -> Result<OpenPr, String> {
    let body = format!(
        "Opened by `sounding janitor --remote --apply` (2026-12-04 rule: only {base} stays on the remote, no work lost): branch {branch} had {} commits {base} lacks and no pull request.",
        ahead.unwrap_or(0)
    );
    let v = gh_ok(&[
        "api",
        "-X",
        "POST",
        &format!("repos/{repo}/pulls"),
        "-f",
        &format!("title=merge: {branch}"),
        "-f",
        &format!("head={branch}"),
        "-f",
        &format!("base={base}"),
        "-f",
        &format!("body={body}"),
    ])?;
    if v["base"]["repo"]["full_name"].as_str() != Some(repo) {
        return Err("the pull request was not opened in this repository".to_owned());
    }
    Ok(OpenPr {
        number: v["number"].as_u64().ok_or("no number")?,
        head: branch.to_owned(),
        draft: false,
        title: format!("merge: {branch}"),
        base: base.to_owned(),
    })
}

/// What `--apply` did in one repository.
#[derive(Debug, Default, serde::Serialize)]
pub struct Applied {
    pub repo: String,
    pub merged: Vec<u64>,
    pub opened: Vec<u64>,
    pub deleted: Vec<String>,
    pub tagged: Vec<String>,
    pub retargeted: usize,
    /// `(what, reason)` left for the operator.
    pub listed: Vec<(String, String)>,
    pub errors: Vec<String>,
}

/// Applies the rule to one repository, read again first.
#[must_use]
pub fn apply_repo(repo: &str) -> Applied {
    let mut out = Applied {
        repo: repo.to_owned(),
        ..Applied::default()
    };
    let inv = match project::remote::inventory(&Gh, repo) {
        Ok(inv) => inv,
        Err(e) => {
            out.errors.push(e);
            return out;
        }
    };
    if inv.archived {
        out.listed
            .push((repo.to_owned(), "archivado: solo lectura".to_owned()));
        return out;
    }
    let base = inv.default_branch.clone();
    let mut prs = inv.prs.clone();
    let step = |out: &mut Applied, r: Result<(), String>| {
        if let Err(e) = r {
            out.errors.push(e);
        }
    };
    if inv.fork {
        for row in &inv.branches {
            step(
                &mut out,
                log(&format!("{repo} {} {} {:?}", row.name, row.tip, row.class)),
            );
            match row.class {
                BranchClass::Upstream => match delete_branch(repo, &row.name) {
                    Ok(()) => out.deleted.push(row.name.clone()),
                    Err(e) => out.errors.push(format!("{}: {e}", row.name)),
                },
                _ => match tag_then_delete(repo, row) {
                    Ok(()) => out.tagged.push(row.name.clone()),
                    Err(e) => out.errors.push(format!("{}: {e}", row.name)),
                },
            }
        }
        return out;
    }
    // a pull request for every branch with work and none
    for row in inv
        .branches
        .iter()
        .filter(|r| r.class == BranchClass::NeedsPr)
    {
        match open_pr(repo, &row.name, &base, row.ahead) {
            Ok(pr) => {
                out.opened.push(pr.number);
                prs.push(pr);
            }
            Err(e) => out.errors.push(format!("{}: {e}", row.name)),
        }
    }
    for pr in prs.clone() {
        let (check, sha) = match pr_check(repo, pr.number) {
            Ok(c) => c,
            Err(e) => {
                out.errors.push(format!("#{}: {e}", pr.number));
                continue;
            }
        };
        match project::remote::verdict(&pr, &base, &check) {
            Verdict::List(reason) => out
                .listed
                .push((format!("#{} {}", pr.number, pr.head), reason)),
            Verdict::Merge => {
                step(
                    &mut out,
                    log(&format!("{repo} #{} {} {sha} merge", pr.number, pr.head)),
                );
                match retarget_children(repo, &prs, &pr.head, &base) {
                    Ok(n) => out.retargeted += n,
                    Err(e) => {
                        out.errors.push(format!("#{}: retarget: {e}", pr.number));
                        continue;
                    }
                }
                let method = match merge_method_of(repo) {
                    Ok(m) => m,
                    Err(e) => {
                        out.errors.push(format!("#{}: merge: {e}", pr.number));
                        continue;
                    }
                };
                let merged = gh_ok(&[
                    "api",
                    "-X",
                    "PUT",
                    &format!("repos/{repo}/pulls/{}/merge", pr.number),
                    "-f",
                    &format!("merge_method={method}"),
                    "-f",
                    &format!("sha={sha}"),
                ]);
                match merged {
                    Ok(_) => {
                        out.merged.push(pr.number);
                        match delete_branch(repo, &pr.head) {
                            Ok(()) => out.deleted.push(pr.head.clone()),
                            Err(e) => out.errors.push(format!("{}: {e}", pr.head)),
                        }
                    }
                    Err(e) => out.errors.push(format!("#{}: merge: {e}", pr.number)),
                }
            }
        }
    }
    for row in &inv.branches {
        match row.class {
            BranchClass::InBase => {
                step(
                    &mut out,
                    log(&format!("{repo} {} {} in-base", row.name, row.tip)),
                );
                match retarget_children(repo, &prs, &row.name, &base) {
                    Ok(n) => out.retargeted += n,
                    Err(e) => {
                        out.errors.push(format!("{}: retarget: {e}", row.name));
                        continue;
                    }
                }
                match delete_branch(repo, &row.name) {
                    Ok(()) => out.deleted.push(row.name.clone()),
                    Err(e) => out.errors.push(format!("{}: {e}", row.name)),
                }
            }
            BranchClass::Unrelated => {
                step(
                    &mut out,
                    log(&format!("{repo} {} {} unrelated", row.name, row.tip)),
                );
                match tag_then_delete(repo, row) {
                    Ok(()) => out.tagged.push(row.name.clone()),
                    Err(e) => out.errors.push(format!("{}: {e}", row.name)),
                }
            }
            _ => {}
        }
    }
    out
}

/// `--apply` over `repos` and `orgs`: the report, and how many errors it names (BUG-209).
///
/// # Errors
/// When an organization cannot be listed.
pub fn apply(repos: &[String], orgs: &[String], json: bool) -> Result<(String, usize), String> {
    let mut names: Vec<String> = remote_names(repos)?;
    for org in orgs {
        names.extend(org_repos(org)?);
    }
    let mut all = Vec::new();
    let mut lines = Vec::new();
    for name in &names {
        let a = apply_repo(name);
        lines.push(format!(
            "{}  fusionados {}, PR abiertos {}, ramas borradas {}, tags {}, redirigidos {}, en lista {}, errores {}",
            a.repo, a.merged.len(), a.opened.len(), a.deleted.len(), a.tagged.len(), a.retargeted, a.listed.len(), a.errors.len()
        ));
        for (what, why) in &a.listed {
            lines.push(format!("    lista  {what}: {why}"));
        }
        for e in &a.errors {
            lines.push(format!("    error  {e}"));
        }
        all.push(a);
    }
    let errors = all.iter().map(|a: &Applied| a.errors.len()).sum();
    if json {
        return Ok((
            serde_json::to_string_pretty(&all).map_err(|e| e.to_string())?,
            errors,
        ));
    }
    Ok((
        format!(
            "{} repositorios (cada punta se escribe antes de cada cambio en {})\n\n{}",
            names.len(),
            log_path().display(),
            lines.join("\n")
        ),
        errors,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("sounding-remote-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("mkdir");
        d
    }

    fn repo_with_origin(dir: &Path, origin: Option<&str>) {
        let r = git2::Repository::init(dir).expect("init");
        if let Some(o) = origin {
            r.remote("origin", o).expect("origin");
        }
    }

    #[test]
    fn a_folder_given_to_repo_is_read_as_its_github_origin() {
        // BUG-166: `janitor --repo C:\Users\dyamm\.claude --remote` passed the path to gh: «Not Found (HTTP 404)»
        let base = scratch("folder");
        let ssh = base.join("ssh");
        repo_with_origin(&ssh, Some("git@github.com:acme/app.git"));
        let https = base.join("https");
        repo_with_origin(&https, Some("https://github.com/acme/web"));
        let names = remote_names(&[
            ssh.to_string_lossy().into_owned(),
            https.to_string_lossy().into_owned(),
            "acme/api".to_owned(),
        ])
        .expect("names");
        assert_eq!(names, ["acme/app", "acme/web", "acme/api"]);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn a_folder_without_a_github_origin_is_named_not_sent_to_gh() {
        let base = scratch("no-origin");
        let none = base.join("none");
        repo_with_origin(&none, None);
        let err = remote_names(&[none.to_string_lossy().into_owned()]).expect_err("refused");
        assert!(err.contains("origin"), "{err}");
        let other = base.join("other");
        repo_with_origin(&other, Some("https://gitlab.com/acme/app.git"));
        let err = remote_names(&[other.to_string_lossy().into_owned()]).expect_err("refused");
        assert!(err.contains("GitHub"), "{err}");
        let _ = std::fs::remove_dir_all(base);
    }
}

#[cfg(test)]
mod name_tests {
    #[test]
    fn an_org_slash_repo_is_a_name_and_a_path_is_not() {
        assert!(super::is_repo_name("acme/app"));
        for p in [
            "C:\\Users\\x\\.claude",
            "./app",
            "../acme",
            "/abs/path",
            "acme/app/sub",
            "app",
            "B:/x/y",
        ] {
            assert!(!super::is_repo_name(p), "{p}");
        }
    }
}
