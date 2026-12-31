//! The plan a session hands in before it changes anything: what the person will be able to do, how it will be shown,
//! where it writes and in which waves. It is checked for shape, not for truth: whether the value is worth it is the
//! person's word.

use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::classify::{inside, landing};

/// An example that passes, printed when a plan does not.
pub(super) const EXAMPLE: &str = r#"value: "Al terminar, el operador podrá ver sus facturas del mes en una pantalla"
demo: "Abrir la pantalla con las facturas reales de diciembre"
scope:
  - 'B:\platform\inovacc\ejemplo'
waves:
  - name: "La lista"
    deliverable: "La pantalla con las facturas del mes"
    proof: "La pantalla abierta con sus datos, y la captura"
    minutes: 90
"#;

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Raw {
    value: String,
    demo: String,
    scope: Vec<PathBuf>,
    waves: Vec<Wave>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Wave {
    name: String,
    deliverable: String,
    proof: String,
    minutes: i64,
}

/// A plan the notary accepts.
#[derive(Debug)]
pub(super) struct Plan {
    pub(super) value: String,
    pub(super) demo: String,
    /// The folders it may write in, as [`landing`] gives them.
    pub(super) scope: Vec<PathBuf>,
    pub(super) waves: usize,
}

/// Reads a plan, or says everything it lacks. `kept` are folders no plan may take in: the person's own folder and
/// Sounding's data.
pub(super) fn read(text: &str, kept: &[PathBuf]) -> Result<Plan, Vec<String>> {
    if has_secret(text) {
        return Err(vec![
            "El plan lleva 24 o más letras y cifras seguidas que parecen una clave o un token: quítalas. No se ha guardado nada.".to_owned(),
        ]);
    }
    let raw: Raw = yaml_serde::from_str(text)
        .map_err(|e| vec![format!("No se puede leer como plan YAML: {e}")])?;
    let mut gaps = Vec::new();
    let mut need = |empty: bool, field: &str, what: &str| {
        if empty {
            gaps.push(format!("{field}: {what}"));
        }
    };
    let blank = |t: &str| t.trim().is_empty();
    need(
        blank(&raw.value),
        "value",
        "di qué podrá hacer, ver o dejar de hacer el usuario al terminar",
    );
    need(
        only_activity(&raw.value),
        "value",
        "pruebas, cobertura, commits y pull requests son actividad, no valor: di qué podrá hacer el usuario",
    );
    need(
        blank(&raw.demo),
        "demo",
        "di qué se le va a enseñar, con datos reales",
    );
    need(
        raw.scope.is_empty(),
        "scope",
        "nombra al menos una carpeta donde vas a escribir",
    );
    need(
        raw.waves.is_empty(),
        "waves",
        "parte el trabajo en olas de 90 minutos como máximo; falta al menos una",
    );
    for (i, w) in raw.waves.iter().enumerate() {
        let at = |f: &str| format!("waves[{}].{f}", i.saturating_add(1));
        need(blank(&w.name), &at("name"), "ponle nombre");
        need(
            blank(&w.deliverable),
            &at("deliverable"),
            "di qué se entrega",
        );
        need(
            blank(&w.proof),
            &at("proof"),
            "di con qué prueba real se verá",
        );
        need(
            !(1..=90).contains(&w.minutes),
            &at("minutes"),
            "entre 1 y 90",
        );
    }
    let mut scope = Vec::new();
    for folder in &raw.scope {
        match folder_ok(folder, kept) {
            Ok(real) => scope.push(real),
            Err(why) => gaps.push(format!("scope: {}: {why}", folder.display())),
        }
    }
    if !gaps.is_empty() {
        return Err(gaps);
    }
    Ok(Plan {
        value: raw.value.trim().to_owned(),
        demo: raw.demo.trim().to_owned(),
        scope,
        waves: raw.waves.len(),
    })
}

/// A value that only counts work: it names activity and nobody who can do anything with it.
fn only_activity(value: &str) -> bool {
    let v = value.to_lowercase();
    let counts = [
        "test",
        "prueba",
        "cobertura",
        "coverage",
        "commit",
        "pull request",
        "líneas de código",
    ];
    let someone = ["pued", "podr", "podé", "verá", "deja", " can "];
    counts.iter().any(|w| v.contains(w)) && !someone.iter().any(|w| v.contains(w))
}

fn folders(of: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(of).map_or_else(
        |_| Vec::new(),
        |list| {
            list.flatten()
                .map(|e| e.path())
                .filter(|p| p.is_dir())
                .collect()
        },
    )
}

fn folder_ok(folder: &Path, kept: &[PathBuf]) -> Result<PathBuf, &'static str> {
    if !folder.is_absolute() {
        return Err("escribe la ruta completa");
    }
    // a folder about to be made (a new repository, a worktree) is named before it is there
    if folder.is_file() || !(folder.is_dir() || folder.parent().is_some_and(Path::is_dir)) {
        return Err("no es una carpeta, ni existe la carpeta donde estaría");
    }
    let real = landing(folder, folder);
    if real.parent().is_none() {
        return Err("una unidad entera no es un alcance");
    }
    if kept.iter().any(|k| inside(k, &real)) {
        return Err("abarca tu carpeta personal o los datos de Sounding; nombra el repositorio");
    }
    let repo = |d: &Path| d.join(".git").exists();
    // two levels down: a shelf holds repositories, or organizations that hold them
    let shelf = || {
        folders(&real)
            .iter()
            .any(|d| repo(d) || folders(d).iter().any(|r| repo(r)))
    };
    if !real.ancestors().any(repo) && shelf() {
        return Err("contiene varios repositorios; nombra el que vas a cambiar");
    }
    Ok(real)
}

/// A long run of letters of both cases and digits, or a key's header: what a token looks like and a plan does not.
pub(super) fn has_secret(text: &str) -> bool {
    text.contains("PRIVATE KEY")
        || text.split(|c: char| !c.is_ascii_alphanumeric()).any(|w| {
            w.len() >= 24
                && w.chars().any(|c| c.is_ascii_uppercase())
                && w.chars().any(|c| c.is_ascii_lowercase())
                && w.chars().filter(char::is_ascii_digit).count() >= 3
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("notary-plan-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(d.join("one").join(".git")).expect("dir");
        d
    }
    fn text(scope: &Path, value: &str, minutes: i64) -> String {
        format!(
            "value: \"{value}\"\ndemo: d\nscope:\n  - '{}'\nwaves:\n  - {{name: a, deliverable: b, proof: c, minutes: {minutes}}}\n",
            scope.display()
        )
    }

    #[test]
    fn a_whole_plan_is_accepted_and_each_gap_is_named() {
        let d = repo("gaps");
        let p = read(&text(&d.join("one"), "podrá ver X", 90), &[]).expect("plan");
        assert_eq!((p.waves, p.scope.len()), (1, 1));
        let gaps = read("value: \"\"\nwaves:\n  - {name: a}\n", &[])
            .expect_err("gaps")
            .join("\n");
        for f in [
            "value:",
            "demo:",
            "scope:",
            "waves[1].deliverable",
            "waves[1].proof",
            "waves[1].minutes",
        ] {
            assert!(gaps.contains(f), "{f} in {gaps}");
        }
        assert!(read("", &[]).is_err());
        assert!(
            read("valor: x", &[]).is_err(),
            "an unknown field is said, not ignored"
        );
        std::fs::remove_dir_all(&d).expect("clean");
    }

    #[test]
    fn a_wave_lasts_from_1_to_90_minutes() {
        let d = repo("minutes");
        for (m, ok) in [(0, false), (1, true), (90, true), (91, false)] {
            assert_eq!(
                read(&text(&d.join("one"), "podrá", m), &[]).is_ok(),
                ok,
                "{m}"
            );
        }
        std::fs::remove_dir_all(&d).expect("clean");
    }

    #[test]
    fn activity_is_not_value() {
        let d = repo("value");
        let one = d.join("one");
        assert!(read(&text(&one, "Subir la cobertura al 80", 9), &[]).is_err());
        assert!(read(&text(&one, "Podrá ver sus pull request abiertos", 9), &[]).is_ok());
        std::fs::remove_dir_all(&d).expect("clean");
    }

    #[test]
    fn a_scope_is_one_repository_not_a_drive_nor_a_shelf_of_them() {
        let d = repo("scope");
        assert!(
            read(&text(&d, "podrá", 9), &[]).is_err(),
            "holds repositories"
        );
        assert!(
            read(&text(Path::new("one"), "podrá", 9), &[]).is_err(),
            "relative"
        );
        assert!(
            read(&text(&d.join("gone/two"), "podrá", 9), &[]).is_err(),
            "absent"
        );
        assert!(
            read(&text(&d.join("one").join("new"), "podrá", 9), &[]).is_ok(),
            "about to be made"
        );
        std::fs::create_dir_all(d.join("org").join("deep").join(".git")).expect("dir");
        assert!(
            read(&text(&d.join("org"), "podrá", 9), &[]).is_err(),
            "an organization"
        );
        let drive = d.ancestors().last().expect("root");
        assert!(read(&text(drive, "podrá", 9), &[]).is_err(), "a drive");
        let one = d.join("one");
        let kept = landing(&one.join("data"), &one);
        assert!(
            read(&text(&one, "podrá", 9), &[kept]).is_err(),
            "takes in a kept folder"
        );
        std::fs::remove_dir_all(&d).expect("clean");
    }

    #[test]
    fn a_plan_with_a_token_is_refused_without_repeating_it() {
        // built here so that no credential-shaped text is in the source
        let token = format!("{}{}", "aB3".repeat(9), "x9");
        let said = read(&format!("value: {token}"), &[])
            .expect_err("refused")
            .join(" ");
        assert!(said.contains("token") && !said.contains(&token));
        assert!(!has_secret(
            "B:\\platform\\worktrees\\fix-BUG-140-ask-file-names 0d5d160b-ce48-4261-b1f7-610c473e5c97"
        ));
    }
}
