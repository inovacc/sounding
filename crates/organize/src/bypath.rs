//! The folders a repository's root manifests reach by a local path (BUG-17): `keep` asks before it lets a copy go,
//! because deleting a folder another repository builds from breaks that one.
//!
//! Only the three manifests at the root of a repository are read, `Cargo.toml`, `go.mod` and `package.json`;
//! workspaces and nested manifests are not walked. They are scanned as text, not parsed, so the scan can say more
//! than the manifest means (a `path = "…"` in a multi-line string) and never less for the forms named below. A
//! manifest of any size is read, a piece at a time, and bytes that are not UTF-8 are read lossily. A manifest that is
//! not there gives nothing; one that is there and cannot be read, or holds more than [`LINE_MAX`] in one line (in one
//! local path, for `package.json`), is said to be unread, since no one can tell which folders it reaches (BUG-179).

use std::fs;
use std::io::{self, BufRead, BufReader, Read};
use std::path::{Component, Path, PathBuf};

/// The longest line of a `Cargo.toml` or a `go.mod`, and the longest local path of a `package.json`, held in memory.
const LINE_MAX: usize = 64 * 1024;

/// The read of one manifest: the local paths it names, as written, appended to the list.
type ManifestRead = fn(&mut dyn BufRead, &mut Vec<String>) -> io::Result<()>;

/// The manifests read at the root of a repository, each with the read that finds its local paths.
const MANIFESTS: [(&str, ManifestRead); 3] = [
    ("Cargo.toml", cargo_read),
    ("go.mod", go_read),
    ("package.json", npm_read),
];

/// What the root manifests of one repository say.
pub(crate) struct Uses {
    /// Every folder they reach by path, as `(manifest, folder)`: the path resolved against the repository's root,
    /// without asking the disk (a `..` removes the folder before it).
    pub(crate) paths: Vec<(&'static str, PathBuf)>,
    /// The manifests that are there and could not be read to their end.
    pub(crate) unread: Vec<&'static str>,
}

/// What the root manifests of the repository at `root` reach by path. A repository whose folder is gone has none.
pub(crate) fn uses(root: &Path) -> Uses {
    let mut paths = Vec::new();
    let mut unread = Vec::new();
    for (name, read) in MANIFESTS {
        let file = root.join(name);
        match fs::metadata(&file) {
            Ok(m) if m.is_file() => {}
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
                ) =>
            {
                continue;
            }
            // a folder of that name, or a file that cannot be asked about
            _ => {
                unread.push(name);
                continue;
            }
        }
        // what was found before a failure holds its folders all the same
        let mut found = Vec::new();
        if fs::File::open(&file)
            .and_then(|f| read(&mut BufReader::new(f), &mut found))
            .is_err()
        {
            unread.push(name);
        }
        paths.extend(found.iter().map(|path| (name, resolve(root, path))));
    }
    Uses { paths, unread }
}

/// Every line of `input` without its end of line, one at a time; fails at a line longer than [`LINE_MAX`], of which no
/// more than that and its end of line is ever held.
fn each_line(input: &mut dyn BufRead, mut line: impl FnMut(&str)) -> io::Result<()> {
    let mut buf = Vec::new();
    loop {
        buf.clear();
        // two bytes over the cap: the `\r\n` of a line of exactly the cap
        let mut bounded = Read::take(&mut *input, LINE_MAX as u64 + 2);
        if bounded.read_until(b'\n', &mut buf)? == 0 {
            return Ok(());
        }
        if buf.last() == Some(&b'\n') {
            buf.pop();
            if buf.last() == Some(&b'\r') {
                buf.pop();
            }
        }
        if buf.len() > LINE_MAX {
            return Err(too_long());
        }
        line(&String::from_utf8_lossy(&buf));
    }
}

fn too_long() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "a line over the cap")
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
fn cargo_read(input: &mut dyn BufRead, out: &mut Vec<String>) -> io::Result<()> {
    let mut in_members = false;
    each_line(input, |line| cargo_line(line, &mut in_members, out))
}

/// One line of a `Cargo.toml`; `in_members` carries an open `members = [` from line to line.
fn cargo_line(line: &str, in_members: &mut bool, out: &mut Vec<String>) {
    let line = line.trim();
    if line.starts_with('#') {
        return;
    }
    let mut rest = line;
    if !*in_members
        && let Some(after) = key_value(line, "members")
        && let Some(array) = after.strip_prefix('[')
    {
        *in_members = true;
        rest = array;
    }
    if *in_members {
        // the strings of the array, on this line, up to its `]`
        loop {
            rest = rest.trim_start_matches([' ', '\t', ',']);
            if rest.starts_with(']') || rest.starts_with('#') {
                *in_members = !rest.starts_with(']');
                break;
            }
            let Some((member, after)) = literal(rest, true) else {
                break;
            };
            out.push(before_glob(&member));
            rest = after;
        }
        return;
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
fn go_read(input: &mut dyn BufRead, out: &mut Vec<String>) -> io::Result<()> {
    each_line(input, |line| out.extend(go_line(line)))
}

fn go_line(line: &str) -> Option<String> {
    let line = line.split("//").next().unwrap_or_default();
    let (_, right) = line.split_once("=>")?;
    let target = right.split_whitespace().next()?;
    (target.starts_with(['.', '/']) || Path::new(target).is_absolute()).then(|| target.to_owned())
}

/// The local paths of a `package.json`: every string that starts with `file:` or `link:`, without that prefix. Read a
/// chunk at a time, since the whole file can be one line.
fn npm_read(input: &mut dyn BufRead, out: &mut Vec<String>) -> io::Result<()> {
    let mut strings = NpmStrings::default();
    loop {
        let chunk = input.fill_buf()?;
        if chunk.is_empty() {
            return Ok(());
        }
        for &byte in chunk {
            strings.byte(byte, out)?;
        }
        let read = chunk.len();
        input.consume(read);
    }
}

/// The string of a `package.json` being read, across chunks.
#[derive(Default)]
struct NpmStrings {
    /// What it holds so far, never more than [`LINE_MAX`]; `None` outside a string.
    text: Option<Vec<u8>>,
    escaped: bool,
}

impl NpmStrings {
    /// Fails when a local path is longer than [`LINE_MAX`]; a longer string of any other kind is cut and passed over.
    fn byte(&mut self, byte: u8, out: &mut Vec<String>) -> io::Result<()> {
        let Some(text) = self.text.as_mut() else {
            if byte == b'"' {
                self.text = Some(Vec::new());
            }
            return Ok(());
        };
        if self.escaped {
            self.escaped = false;
            if !matches!(byte, b'\\' | b'/' | b'"') {
                text.push(b'\\');
            }
        } else if byte == b'\\' {
            self.escaped = true;
            return Ok(());
        } else if byte == b'"' {
            let whole = self.text.take().unwrap_or_default();
            let value = String::from_utf8_lossy(&whole);
            if let Some(path) = value
                .strip_prefix("file:")
                .or_else(|| value.strip_prefix("link:"))
                .filter(|path| !path.is_empty())
            {
                out.push(path.to_owned());
            }
            return Ok(());
        }
        text.push(byte);
        if text.len() > LINE_MAX {
            if text.starts_with(b"file:") || text.starts_with(b"link:") {
                return Err(too_long());
            }
            text.truncate(LINE_MAX);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_all(read: ManifestRead, mut text: &[u8]) -> io::Result<Vec<String>> {
        let mut out = Vec::new();
        read(&mut text, &mut out).map(|()| out)
    }

    fn cargo_paths(text: &str) -> Vec<String> {
        read_all(cargo_read, text.as_bytes()).expect("read")
    }

    fn go_paths(text: &str) -> Vec<String> {
        read_all(go_read, text.as_bytes()).expect("read")
    }

    fn npm_paths(text: &str) -> Vec<String> {
        read_all(npm_read, text.as_bytes()).expect("read")
    }

    #[test]
    fn a_line_of_the_cap_is_read_and_one_byte_more_is_unknown() {
        let start = "b = { path = \"../b\" } #";
        let line = format!("{start}{}", "x".repeat(LINE_MAX - start.len()));
        assert_eq!(line.len(), LINE_MAX);
        for end in ["", "\n", "\r\n"] {
            assert_eq!(cargo_paths(&format!("{line}{end}")), ["../b"], "{end:?}");
            let longer = format!("{line}x{end}");
            assert!(read_all(cargo_read, longer.as_bytes()).is_err(), "{end:?}");
        }
    }

    #[test]
    fn a_manifest_that_is_not_utf8_is_read() {
        let dir =
            std::env::temp_dir().join(format!("sounding-bypath-latin1-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("mkdir");
        // the byte is in the line of the path itself: a line dropped for it would lose the path
        fs::write(
            dir.join("Cargo.toml"),
            b"a = { path = \"../a\" } # caf\xe9\n",
        )
        .expect("Cargo.toml");
        fs::write(dir.join("go.mod"), b"replace x => ../b // caf\xe9\n").expect("go.mod");
        fs::write(
            dir.join("package.json"),
            b"{ \"d\": \"caf\xe9\", \"c\": \"file:../c\" }",
        )
        .expect("package.json");
        let read = uses(&dir);
        assert_eq!(
            read.paths,
            [
                ("Cargo.toml", resolve(&dir, "../a")),
                ("go.mod", resolve(&dir, "../b")),
                ("package.json", resolve(&dir, "../c")),
            ]
        );
        assert!(read.unread.is_empty(), "{:?}", read.unread);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_package_string_over_the_cap_is_unknown_only_when_it_is_a_path() {
        let long = "x".repeat(LINE_MAX + 1);
        let text = format!("{{ \"d\": \"{long}\", \"b\": \"file:../b\" }}");
        // a buffer of a few bytes: every string crosses chunks
        let mut chunked = BufReader::with_capacity(4, text.as_bytes());
        let mut out = Vec::new();
        npm_read(&mut chunked, &mut out).expect("read");
        assert_eq!(out, ["../b"]);
        let path = format!("{{ \"b\": \"file:{long}\" }}");
        assert!(read_all(npm_read, path.as_bytes()).is_err());
    }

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
