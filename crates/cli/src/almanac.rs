//! Almanac as a source of repositories: `almanac search HEAD --drive <D> --exact --literal --format json` lists every
//! file named `HEAD` of a drive, and the ones whose folder is `.git` (or a bare `X.git` holding `objects`) name a
//! repository root. Only the index of Almanac is read; nothing here writes anywhere.

use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context as _, Result, bail};
use index::Index;

/// Hits per `almanac search` page (the most it returns).
const PAGE: usize = 1000;

/// What one page of `almanac search --format json` holds that matters here: the absolute path of each hit.
///
/// # Errors
/// Fails when `json` is not the JSON object `almanac` prints.
pub fn parse_page(json: &str) -> Result<Vec<PathBuf>> {
    let value: serde_json::Value =
        serde_json::from_str(json).context("almanac did not print JSON")?;
    let hits = value
        .get("hits")
        .and_then(serde_json::Value::as_array)
        .context("almanac's JSON has no `hits`")?;
    Ok(hits
        .iter()
        .filter(|h| h.get("name").and_then(serde_json::Value::as_str) == Some("HEAD"))
        .filter_map(|h| h.get("abs_path").and_then(serde_json::Value::as_str))
        .map(PathBuf::from)
        .collect())
}

/// The repository root a `HEAD` file belongs to: its folder's parent when the folder is `.git`, or the folder itself
/// when it is a bare `X.git` with an `objects` folder. Other `HEAD`s (`.git/logs/HEAD`, remotes) name none.
#[must_use]
pub fn root_of_head(head: &Path) -> Option<PathBuf> {
    let folder = head.parent()?;
    let name = folder.file_name()?.to_str()?;
    if name.eq_ignore_ascii_case(".git") {
        return folder.parent().map(Path::to_path_buf);
    }
    if name.len() > 4
        && name.to_ascii_lowercase().ends_with(".git")
        && folder.join("objects").is_dir()
    {
        return Some(folder.to_path_buf());
    }
    None
}

/// Repository roots among `heads`, without duplicates, sorted.
#[must_use]
pub fn roots_from_heads(heads: &[PathBuf]) -> Vec<PathBuf> {
    let set: BTreeSet<PathBuf> = heads.iter().filter_map(|h| root_of_head(h)).collect();
    set.into_iter().collect()
}

/// Runs `almanac` with `args`; its standard output.
fn run_almanac(args: &[String]) -> Result<String> {
    let out = Command::new("almanac").args(args).output().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            anyhow::anyhow!("almanac no está en el PATH: instálalo o añádelo al PATH para usar Almanac como fuente")
        } else {
            anyhow::Error::new(e).context("running almanac")
        }
    })?;
    if !out.status.success() {
        bail!(
            "almanac search failed ({}): {}",
            out.status,
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Every repository root Almanac's index holds on `drive` (a letter, mount, id or `label:foo`), found by paging
/// through `almanac search HEAD --drive <drive> --exact --literal --limit 1000 --offset N --format json`.
///
/// # Errors
/// Fails when `almanac` is not on the PATH, fails, or prints something other than JSON.
pub fn almanac_repos(drive: &str) -> Result<Vec<PathBuf>> {
    let drive = drive.trim().trim_end_matches([':', '\\', '/']);
    if drive.is_empty() {
        bail!("indica la unidad, por ejemplo F");
    }
    let mut heads = Vec::new();
    let mut offset = 0usize;
    loop {
        let args: Vec<String> = [
            "search",
            "HEAD",
            "--drive",
            drive,
            "--exact",
            "--literal",
            "--limit",
            &PAGE.to_string(),
            "--offset",
            &offset.to_string(),
            "--format",
            "json",
        ]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
        let page = run_almanac(&args)?;
        let hits = parse_page(&page)?;
        let count = serde_json::from_str::<serde_json::Value>(&page)
            .ok()
            .and_then(|v| v.get("hits").and_then(|h| h.as_array().map(Vec::len)))
            .unwrap_or(0);
        heads.extend(hits);
        if count < PAGE {
            break;
        }
        offset += PAGE;
    }
    Ok(roots_from_heads(&heads))
}

fn key(path: &str) -> String {
    path.trim_start_matches(r"\\?\")
        .replace('\\', "/")
        .trim_end_matches('/')
        .to_lowercase()
}

/// The roots the index already holds, readable or not, normalised for comparison with [`is_known`].
///
/// # Errors
/// Fails when the index cannot be read.
pub fn known_roots(idx: &Index) -> Result<HashSet<String>> {
    let mut known: HashSet<String> = idx.repositories()?.iter().map(|r| key(&r.root)).collect();
    known.extend(idx.unreadable()?.iter().map(|u| key(&u.root)));
    Ok(known)
}

/// Whether `root` is in `known` (from [`known_roots`]).
#[must_use]
pub fn is_known(known: &HashSet<String>, root: &Path) -> bool {
    known.contains(&key(&root.to_string_lossy()))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    const PAGE_JSON: &str = r#"{"hits":[
      {"name":"HEAD","abs_path":"F:\\dev\\a\\.git\\HEAD"},
      {"name":"HEAD","abs_path":"F:\\dev\\a\\.git\\logs\\HEAD"},
      {"name":"HEAD","abs_path":"F:\\dev\\a\\.git\\HEAD"},
      {"name":"HEAD","abs_path":"F:\\dev\\b\\.git\\HEAD"},
      {"name":"HEAD","abs_path":"F:\\dev\\a\\.git\\refs\\remotes\\origin\\HEAD"},
      {"name":"HEAD.md","abs_path":"F:\\dev\\c\\.git\\HEAD.md"}
    ],"hit_count":6}"#;

    #[test]
    fn a_canned_page_gives_each_repository_root_once() {
        let heads = parse_page(PAGE_JSON).expect("page");
        assert_eq!(heads.len(), 5, "{heads:?}");
        let roots = roots_from_heads(&heads);
        assert_eq!(
            roots,
            vec![PathBuf::from(r"F:\dev\a"), PathBuf::from(r"F:\dev\b")],
            "{roots:?}"
        );
    }

    #[test]
    fn a_bare_repository_counts_only_with_an_objects_folder() {
        let dir = std::env::temp_dir().join(format!("sounding-almanac-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let bare = dir.join("x.git");
        fs::create_dir_all(bare.join("objects")).expect("mkdir");
        let empty = dir.join("y.git");
        fs::create_dir_all(&empty).expect("mkdir");
        assert_eq!(root_of_head(&bare.join("HEAD")), Some(bare));
        assert_eq!(root_of_head(&empty.join("HEAD")), None);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_page_that_is_not_json_is_an_error() {
        assert!(parse_page("not json").is_err());
        assert!(parse_page("{}").is_err());
    }

    #[test]
    fn known_roots_compare_without_case_slashes_or_the_verbatim_prefix() {
        let known: HashSet<String> = [key(r"\\?\F:\Dev\A\")].into_iter().collect();
        assert!(is_known(&known, Path::new("f:/dev/a")));
        assert!(!is_known(&known, Path::new("f:/dev/b")));
    }
}
