//! The folders a repository's root manifests reach by a local path (BUG-17): `keep` asks before it lets a copy go,
//! because deleting a folder another repository builds from breaks that one.
//!
//! Only the three manifests at the root of a repository are read, `Cargo.toml`, `go.mod` and `package.json`;
//! workspaces and nested manifests are not walked. They are scanned as text, not parsed, so the scan can say more
//! than the manifest means (a `path = "…"` in a multi-line string) and never less for the forms named below. A
//! manifest that cannot be read, or is larger than [`MANIFEST_MAX`], gives nothing: it never holds a copy.

use std::fs;
use std::path::{Component, Path, PathBuf};

/// A root manifest larger than this is not read.
const MANIFEST_MAX: u64 = 1024 * 1024;

/// The scan of one manifest's text: the local paths it names, as written.
type ManifestScan = fn(&str) -> Vec<String>;

/// The manifests read at the root of a repository, each with the scan that finds its local paths.
const MANIFESTS: [(&str, ManifestScan); 3] = [
    ("Cargo.toml", cargo_paths),
    ("go.mod", go_paths),
    ("package.json", npm_paths),
];

/// Every folder the root manifests of the repository at `root` reach by path, as `(manifest, folder)`: the path
/// resolved against `root`, without asking the disk (a `..` removes the folder before it).
pub(crate) fn uses(root: &Path) -> Vec<(&'static str, PathBuf)> {
    let mut out = Vec::new();
    for (name, scan) in MANIFESTS {
        let file = root.join(name);
        if !fs::metadata(&file).is_ok_and(|m| m.is_file() && m.len() <= MANIFEST_MAX) {
            continue;
        }
        let Ok(text) = fs::read_to_string(&file) else {
            continue;
        };
        out.extend(
            scan(&text)
                .into_iter()
                .map(|path| (name, resolve(root, &path))),
        );
    }
    out
}

/// `path` as written in a manifest of the folder `dir`: joined when relative, with `.` and `..` worked out by name.
fn resolve(dir: &Path, path: &str) -> PathBuf {
    let mut out = PathBuf::new();
    for step in dir.join(path).components() {
        match step {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

/// The text of the string literal `rest` starts with (`"…"` or `'…'`), and what follows it. A backslash escapes the
/// next character inside double quotes only when `escapes`; the two escapes a path carries (`\\`, `\/`) are undone.
fn literal(rest: &str, escapes: bool) -> Option<(String, &str)> {
    let mut chars = rest.char_indices();
    let (_, quote) = chars.next().filter(|(_, c)| *c == '"' || *c == '\'')?;
    let mut out = String::new();
    while let Some((at, c)) = chars.next() {
        if c == quote {
            return Some((out, rest.get(at.checked_add(c.len_utf8())?..)?));
        }
        if c == '\\' && escapes && quote == '"' {
            let (_, next) = chars.next()?;
            if next != '\\' && next != '/' && next != '"' {
                out.push('\\');
            }
            out.push(next);
        } else {
            out.push(c);
        }
    }
    None
}

/// The local paths of a `Cargo.toml`: the value of every `path = "…"` (a dependency in any table, a `[patch]`
/// entry, a `[workspace]` or `[package]` key of that name), and the entries of `members = […]`, each cut before its
/// first component with a glob. A line that starts with `#` is a comment.
fn cargo_paths(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut in_members = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('#') {
            continue;
        }
        let mut rest = line;
        if !in_members
            && let Some(after) = key_value(line, "members")
            && let Some(array) = after.strip_prefix('[')
        {
            in_members = true;
            rest = array;
        }
        if in_members {
            // the strings of the array, on this line, up to its `]`
            loop {
                rest = rest.trim_start_matches([' ', '\t', ',']);
                if rest.starts_with(']') || rest.starts_with('#') {
                    in_members = !rest.starts_with(']');
                    break;
                }
                let Some((member, after)) = literal(rest, true) else {
                    break;
                };
                out.push(before_glob(&member));
                rest = after;
            }
            continue;
        }
        // every `path = "…"` of the line: an inline table can hold one, a line of `[patch]` too
        let mut from = 0usize;
        while let Some(found) = line.get(from..).and_then(|tail| tail.find("path")) {
            let Some(at) = from.checked_add(found) else {
                break;
            };
            let Some(end) = at.checked_add("path".len()) else {
                break;
            };
            from = end;
            let part_of_a_longer_key = line
                .get(..at)
                .and_then(|before| before.chars().next_back())
                .is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '-' || c == '.');
            if part_of_a_longer_key {
                continue;
            }
            if let Some(value) = line
                .get(end..)
                .map(str::trim_start)
                .and_then(|tail| tail.strip_prefix('='))
                .map(str::trim_start)
                .and_then(|tail| literal(tail, true))
                .map(|(value, _)| value)
            {
                out.push(value);
            }
        }
    }
    out
}

/// What follows `<key> =` when `line` starts with that key, trimmed.
fn key_value<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    line.strip_prefix(key)
        .map(str::trim_start)
        .and_then(|rest| rest.strip_prefix('='))
        .map(str::trim_start)
}

/// A workspace member up to its first component with a glob: `crates/*` is `crates`.
fn before_glob(member: &str) -> String {
    member
        .split(['/', '\\'])
        .take_while(|step| !step.contains(['*', '?', '[']))
        .collect::<Vec<_>>()
        .join("/")
}

/// The local paths of a `go.mod`: the right side of every `replace … => <path>` (on one line or inside a
/// `replace ( … )` block) that starts with `.` or is absolute. A module path with a version is not a folder.
fn go_paths(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| {
            let line = line.split("//").next().unwrap_or_default();
            let (_, right) = line.split_once("=>")?;
            let target = right.split_whitespace().next()?;
            (target.starts_with(['.', '/']) || Path::new(target).is_absolute())
                .then(|| target.to_owned())
        })
        .collect()
}

/// The local paths of a `package.json`: every string that starts with `file:` or `link:`, without that prefix.
fn npm_paths(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find('"') {
        let Some((value, after)) = rest.get(at..).and_then(|tail| literal(tail, true)) else {
            break;
        };
        if let Some(path) = value
            .strip_prefix("file:")
            .or_else(|| value.strip_prefix("link:"))
            .filter(|path| !path.is_empty())
        {
            out.push(path.to_owned());
        }
        rest = after;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cargo_manifest_gives_its_path_values_and_its_members() {
        let text = r#"
[workspace]
members = ["crates/*", "../shared/net",
    'tools/one', # the last
]
# path = "../commented"
[dependencies]
b = { path = "../B/crates/b", version = "1" }
serde = "1"
xpath = "../not-a-path-key"

[dependencies.c]
path = '..\C'

[patch.crates-io]
d = { git = "https://example.invalid/d", path="../D" }
"#;
        assert_eq!(
            cargo_paths(text),
            [
                "crates",
                "../shared/net",
                "tools/one",
                "../B/crates/b",
                "..\\C",
                "../D"
            ]
        );
    }

    #[test]
    fn a_go_manifest_gives_the_local_side_of_its_replacements() {
        let text = "module example.com/a\n\nreplace example.com/b => ../b // local\nreplace example.com/x => example.com/y v1.2.3\nreplace (\n\texample.com/c v1.0.0 => ./vendor/c\n)\n";
        assert_eq!(go_paths(text), ["../b", "./vendor/c"]);
    }

    #[test]
    fn a_package_manifest_gives_its_file_and_link_values() {
        let text = r#"{ "name": "a", "dependencies": { "b": "file:../b/pkg", "c": "link:..\\c", "d": "^1.0.0" } }"#;
        assert_eq!(npm_paths(text), ["../b/pkg", "..\\c"]);
    }

    #[test]
    fn a_path_is_resolved_by_name_against_the_manifests_folder() {
        let dir = Path::new("base").join("A");
        assert_eq!(
            resolve(&dir, "../B/./crates/b"),
            Path::new("base").join("B").join("crates").join("b")
        );
    }
}
