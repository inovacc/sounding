//! `synergy --between`: the lines a named set of repositories has in common, read from the files the index holds for
//! each HEAD. The repositories are read, never written.

use std::fmt::Write as _;
use std::path::Path;

use anyhow::{Context as _, Result, bail};
use index::Index;
use serde::Serialize;
use synergy::lines::{Between, FileKind, Lines, between, file_kind};

/// A file above this is data, not code.
const MAX_FILE: usize = 8 * 1024 * 1024;

/// What was read of one repository, and what was not and why.
#[derive(Debug, Default, Serialize)]
struct Read {
    root: String,
    files: usize,
    /// Lines of its lock files; they are in no other figure.
    lock_lines: u64,
    boilerplate: usize,
    binary_or_large: usize,
    /// In the index and not in the repository: the index is older than it.
    gone: usize,
}

#[derive(Debug, Serialize)]
pub(crate) struct Report {
    #[serde(flatten)]
    lines: Between,
    read: Vec<Read>,
}

/// The report over `given`, each a repository's name, `<org>/<name>` or folder.
pub(crate) fn report(idx: &Index, home: Option<&Path>, given: &[String]) -> Result<Report> {
    let mut found: Vec<(i64, String)> = Vec::new();
    for name in given {
        let path = crate::workspace::resolve_repo_known(idx, home, Some(name))?;
        let root = git::canonical_root(&path)?.to_string_lossy().into_owned();
        let id = idx.repository_id(&root).with_context(|| {
            format!("{name}: {root} no está en el índice (sounding scan {root})")
        })?;
        if found.iter().any(|(other, _)| *other == id) {
            bail!("{name}: {root} está dos veces; indica repositorios distintos");
        }
        found.push((id, root));
    }
    let mut sets = Vec::new();
    let mut read = Vec::new();
    for (id, root) in found {
        let (lines, what) = read_lines(idx, id, &root)?;
        sets.push((root, lines));
        read.push(what);
    }
    Ok(Report {
        lines: between(&sets),
        read,
    })
}

fn read_lines(idx: &Index, id: i64, root: &str) -> Result<(Lines, Read)> {
    let mut read = Read {
        root: root.to_owned(),
        ..Read::default()
    };
    let (mut code, mut locks) = (Vec::new(), Vec::new());
    for f in idx.files(id)? {
        match file_kind(&f.path) {
            FileKind::Code => code.push(f.blob_id),
            FileKind::Lock => locks.push(f.blob_id),
            FileKind::Boilerplate => read.boilerplate += 1,
        }
    }
    let mut lines = Lines::default();
    git::read_texts(Path::new(root), &code, MAX_FILE, |_, text| match text {
        git::BlobText::Text(t) => {
            read.files += 1;
            lines.add(t);
        }
        git::BlobText::Skipped => read.binary_or_large += 1,
        git::BlobText::Gone => read.gone += 1,
    })?;
    let mut lock = Lines::default();
    git::read_texts(Path::new(root), &locks, MAX_FILE, |_, text| match text {
        git::BlobText::Text(t) => lock.add(t),
        git::BlobText::Skipped => read.binary_or_large += 1,
        git::BlobText::Gone => read.gone += 1,
    })?;
    read.lock_lines = lock.total();
    Ok((lines, read))
}

#[allow(clippy::cast_precision_loss)]
fn percent(n: u64, of: u64) -> f64 {
    if of == 0 {
        0.0
    } else {
        n as f64 * 100.0 / of as f64
    }
}

pub(crate) fn render(r: &Report) -> String {
    let mut out = String::from(
        "líneas con alguna letra o cifra, del commit que tiene el índice; una repetida cuenta cada vez\n\n",
    );
    for (c, f) in r.lines.repos.iter().zip(&r.read) {
        let _ = writeln!(
            out,
            "{}\n     {} líneas en {} archivos: {} solo suyas ({:.1}%), {} también en otro",
            c.root,
            c.lines,
            f.files,
            c.alone,
            percent(c.alone, c.lines),
            c.shared
        );
        let _ = writeln!(
            out,
            "     aparte: {} líneas de archivos lock; fuera: {} de licencia o configuración común, {} binarios o de más de 8 MB",
            f.lock_lines, f.boilerplate, f.binary_or_large
        );
        if f.gone > 0 {
            let _ = writeln!(
                out,
                "     {} archivos del índice ya no están en el repositorio: el índice es más viejo (sounding repo rescan --repo {})",
                f.gone, c.root
            );
        }
    }
    out.push_str("\nen común\n");
    for p in &r.lines.pairs {
        let _ = writeln!(out, "  {:>9}  {}  ↔  {}", p.lines, p.a, p.b);
    }
    if r.lines.repos.len() > 2 {
        let _ = writeln!(out, "  {:>9}  en los {}", r.lines.all, r.lines.repos.len());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("sounding-between-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch folder");
        dir
    }

    /// `<home>/o/<name>`, one commit with `files`, in the index.
    fn repo(home: &Path, idx: &mut Index, name: &str, files: &[(&str, &str)]) {
        let root = home.join("o").join(name);
        fs::create_dir_all(&root).expect("folder");
        let r = git2::Repository::init(&root).expect("init");
        let mut tree = r.index().expect("index");
        for (path, text) in files {
            fs::write(root.join(path), text).expect("write");
            tree.add_path(Path::new(path)).expect("add");
        }
        let tree = r.find_tree(tree.write_tree().expect("tree")).expect("tree");
        let who = git2::Signature::now("t", "t@example.invalid").expect("signature");
        r.commit(Some("HEAD"), &who, &who, "one", &tree, &[])
            .expect("commit");
        idx.save_snapshot(&git::snapshot(&root, git::ScanLimits::default()).expect("snapshot"))
            .expect("save");
    }

    #[test]
    fn files_that_differ_share_their_lines_and_a_lock_file_is_counted_apart() {
        let home = scratch("two");
        let mut idx = Index::open(&home.join("index.sqlite")).expect("index");
        let lock = "name = one\nname = two\n";
        let a = [("m.rs", "fn a() {\n  same\n}\n"), ("Cargo.lock", lock)];
        let b = [("m.rs", "fn b() {\n  same\n}\n"), ("Cargo.lock", lock)];
        repo(&home, &mut idx, "a", &a);
        repo(&home, &mut idx, "b", &b);
        let r = report(&idx, Some(&home), &["a".into(), "o/b".into()]).expect("report");
        assert_eq!(r.lines.pairs[0].lines, 1, "{r:?}");
        assert!(r.lines.repos.iter().all(|c| (c.lines, c.alone) == (2, 1)));
        assert!(r.read.iter().all(|f| (f.files, f.lock_lines) == (1, 2)));
        assert!(render(&r).contains("2 líneas en 1 archivos: 1 solo suyas (50.0%)"));
        let _ = fs::remove_dir_all(home);
    }

    #[test]
    fn an_unknown_name_one_not_indexed_and_one_given_twice_are_refused_by_name() {
        let home = scratch("names");
        let mut idx = Index::open(&home.join("index.sqlite")).expect("index");
        repo(&home, &mut idx, "a", &[("m.rs", "x\n")]);
        git2::Repository::init(home.join("o").join("fresh")).expect("init");
        for (other, says) in [
            ("nobody", "nobody"),
            ("fresh", "no está en el índice"),
            ("a", "está dos veces"),
        ] {
            let e = report(&idx, Some(&home), &["a".into(), other.into()]).expect_err(other);
            assert!(format!("{e:#}").contains(says), "{other}: {e:#}");
        }
        let _ = fs::remove_dir_all(home);
    }
}
