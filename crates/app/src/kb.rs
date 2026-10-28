//! The Conocimiento tab: business-level documents Lumi writes about a repository — what it is,
//! what it does and does not, its version history, and the first three levels of the C4 model
//! (context, containers, components) with Mermaid diagrams — kept in the index until the
//! person asks for a new version.
//!
//! What leaves for the platform: the repository's documentation (Markdown and text files),
//! its build manifests, its folder outline, its tags and its commit summaries with dates and
//! authors. Never a source file: the selection below is by name, not by content.

use std::collections::BTreeMap;

use domain::{CommitInfo, FileEntry, RefInfo, RefKind};

use crate::lumi;

/// The intensive tier: these documents are long and read the whole material at once.
pub(crate) const MODEL: &str = "anthropic/medium";
const MAX_TOKENS: u32 = 4000;
const DOC_BYTES: usize = 8 * 1024;
const DOCS_TOTAL: usize = 48 * 1024;
const MANIFEST_BYTES: usize = 4 * 1024;
const MANIFESTS_TOTAL: usize = 16 * 1024;
const OUTLINE_LINES: usize = 80;
const HISTORY_COMMITS: usize = 400;

/// One document of the knowledge base: its id, its title and what Lumi is asked to write.
pub(crate) struct Kind {
    pub(crate) id: &'static str,
    pub(crate) title: &'static str,
    ask: &'static str,
}

pub(crate) const KINDS: &[Kind] = &[
    Kind {
        id: "overview",
        title: "Qué es y qué hace",
        ask: "Escribe el resumen de negocio del repositorio, para alguien que no programa. Secciones: \
## Qué es (dos o tres frases: el problema que resuelve y para quién); ## Qué hace (sus capacidades, en viñetas, \
cada una en una línea); ## Qué no hace (límites explícitos en la documentación y lo que alguien podría esperar y no \
está; marca como (inferido) lo que deduces); ## Estado (madurez y señales: versiones, actividad reciente); \
## Piezas y tecnologías (a nivel macro, sin detalle de código).",
    },
    Kind {
        id: "history",
        title: "Historia de versiones",
        ask: "Escribe la historia del repositorio a nivel de negocio, de lo más antiguo a lo más reciente. Si hay \
tags de versión, una sección ## por versión con su fecha y lo que trajo; si no, agrupa los commits en etapas con \
sus fechas. Cada entrada dice qué cambió para quien lo usa, no los detalles de implementación. Termina con \
## En qué está ahora (lo más reciente). Cita fechas y versiones exactamente como aparecen.",
    },
    Kind {
        id: "c4-context",
        title: "C4 · Contexto",
        ask: "Escribe el nivel 1 del modelo C4 (diagrama de contexto del sistema): el sistema como una caja, las \
personas que lo usan y los sistemas externos con los que habla. Incluye un diagrama Mermaid en un bloque \
```mermaid con sintaxis C4Context (Person, System, System_Ext, Rel) y después una tabla Markdown \
| Elemento | Tipo | Qué es | Cómo se relaciona |.",
    },
    Kind {
        id: "c4-container",
        title: "C4 · Contenedores",
        ask: "Escribe el nivel 2 del modelo C4 (diagrama de contenedores): las aplicaciones, servicios, bases de \
datos y colas que forman el sistema, su tecnología y cómo se comunican. Incluye un diagrama Mermaid en un bloque \
```mermaid con sintaxis C4Container (Person, System_Boundary, Container, ContainerDb, System_Ext, Rel) y \
después una tabla | Contenedor | Tecnología | Responsabilidad |.",
    },
    Kind {
        id: "c4-component",
        title: "C4 · Componentes",
        ask: "Escribe el nivel 3 del modelo C4 (diagrama de componentes) del contenedor principal: sus módulos o \
componentes y cómo colaboran, según las carpetas y la documentación. Incluye un diagrama Mermaid en un bloque \
```mermaid con sintaxis C4Component (Container_Boundary, Component, ComponentDb, Rel) y después una tabla \
| Componente | Carpeta | Responsabilidad |.",
    },
];

const SYSTEM: &str = "Eres Lumi, el asistente de Sounding. Escribes documentación de arquitectura y de negocio \
sobre un repositorio en español, en Markdown, a partir SOLO del material que se te da (su documentación, \
manifiestos, estructura de carpetas, tags y commits; no ves el código fuente). No inventes nombres, versiones, \
fechas, usuarios ni integraciones: lo que deduces sin que el material lo diga lo marcas (inferido), y lo que no \
puedes saber lo dices. Empieza directamente con el contenido, sin saludo ni título de primer nivel. En los \
diagramas Mermaid usa identificadores sin espacios ni acentos y textos entre comillas.";

/// Material read from the repository by the caller.
pub(crate) struct Material<'a> {
    pub(crate) name: &'a str,
    pub(crate) head_ref: Option<&'a str>,
    pub(crate) head: Option<&'a str>,
    pub(crate) files: &'a [FileEntry],
    pub(crate) commits: &'a [CommitInfo],
    pub(crate) refs: &'a [RefInfo],
    /// Text of the chosen documents and manifests, by path.
    pub(crate) texts: &'a [(String, String)],
    pub(crate) utc_offset_minutes: i64,
}

fn lower_name(path: &str) -> String {
    path.rsplit('/').next().unwrap_or(path).to_ascii_lowercase()
}

fn is_doc(path: &str) -> bool {
    let n = lower_name(path);
    let depth = path.matches('/').count();
    (n.ends_with(".md")
        || n.ends_with(".mdx")
        || n.ends_with(".rst")
        || n.ends_with(".adoc")
        || n == "readme")
        && (depth == 0
            || path.starts_with("docs/") && depth <= 2
            || n.starts_with("readme") && depth <= 2)
}

fn is_manifest(path: &str) -> bool {
    const NAMES: &[&str] = &[
        "cargo.toml",
        "package.json",
        "go.mod",
        "pyproject.toml",
        "requirements.txt",
        "pom.xml",
        "build.gradle",
        "build.gradle.kts",
        "settings.gradle",
        "composer.json",
        "gemfile",
        "dockerfile",
        "docker-compose.yml",
        "docker-compose.yaml",
        "compose.yaml",
        "wrangler.toml",
        "tauri.conf.json",
        "serverless.yml",
        "chart.yaml",
    ];
    let n = lower_name(path);
    path.matches('/').count() <= 2
        && (NAMES.contains(&n.as_str()) || n.ends_with(".csproj") || n.ends_with(".sln"))
}

/// The paths whose text is sent, most telling first: root README, other root and `docs/` documents,
/// then manifests, each list bounded so the material stays a few dozen KiB.
pub(crate) fn chosen(files: &[FileEntry]) -> Vec<(&FileEntry, usize)> {
    let rank = |p: &str| {
        let n = lower_name(p);
        let root = !p.contains('/');
        match () {
            () if root && n.starts_with("readme") => 0,
            () if root && (n.contains("architecture") || n.contains("overview")) => 1,
            () if root => 2,
            () if n.starts_with("readme") => 3,
            () => 4,
        }
    };
    let mut docs: Vec<&FileEntry> = files.iter().filter(|f| is_doc(&f.path)).collect();
    docs.sort_by(|a, b| {
        rank(&a.path)
            .cmp(&rank(&b.path))
            .then_with(|| a.path.cmp(&b.path))
    });
    let mut out = Vec::new();
    let mut total = 0;
    for f in docs {
        if total >= DOCS_TOTAL {
            break;
        }
        let take = DOC_BYTES.min(DOCS_TOTAL - total);
        total += take.min(f.size as usize);
        out.push((f, take));
    }
    let mut total = 0;
    let mut manifests: Vec<&FileEntry> = files.iter().filter(|f| is_manifest(&f.path)).collect();
    manifests.sort_by_key(|f| (f.path.matches('/').count(), f.path.clone()));
    for f in manifests {
        if total >= MANIFESTS_TOTAL {
            break;
        }
        let take = MANIFEST_BYTES.min(MANIFESTS_TOTAL - total);
        total += take.min(f.size as usize);
        out.push((f, take));
    }
    out
}

/// Folders down to two levels with how many files each holds, largest first.
fn outline(files: &[FileEntry]) -> String {
    let mut dirs: BTreeMap<String, usize> = BTreeMap::new();
    let mut root_files = Vec::new();
    for f in files {
        let parts: Vec<&str> = f.path.split('/').collect();
        if parts.len() == 1 {
            root_files.push(f.path.as_str());
            continue;
        }
        *dirs.entry(format!("{}/", parts[0])).or_default() += 1;
        if parts.len() > 2 {
            *dirs
                .entry(format!("{}/{}/", parts[0], parts[1]))
                .or_default() += 1;
        }
    }
    let mut s = format!("Archivos en la raíz: {}\n", root_files.join(", "));
    let mut list: Vec<(String, usize)> = dirs.into_iter().collect();
    list.sort_by(|a, b| a.0.cmp(&b.0));
    for (d, n) in list.into_iter().take(OUTLINE_LINES) {
        s.push_str(&format!("{d} ({n} archivos)\n"));
    }
    s
}

fn material_text(m: &Material<'_>, kind: &Kind) -> String {
    let mut s = format!(
        "# Material del repositorio {}\nRama: {} · HEAD: {} · {} archivos en HEAD · {} commits\n\n## Estructura de carpetas\n{}",
        m.name,
        m.head_ref.unwrap_or("(HEAD separado)"),
        m.head.map_or("(sin commits)", |h| h.get(..10).unwrap_or(h)),
        m.files.len(),
        m.commits.len(),
        outline(m.files),
    );
    let tags: Vec<&str> = m
        .refs
        .iter()
        .filter(|r| r.kind == RefKind::Tag)
        .map(|r| r.name.trim_start_matches("refs/tags/"))
        .collect();
    s.push_str(&format!(
        "\n## Tags\n{}\n",
        if tags.is_empty() {
            "(ninguno)".to_owned()
        } else {
            tags.join(", ")
        }
    ));
    // The history document reads every commit it can; the others the most recent ones.
    let n = if kind.id == "history" {
        HISTORY_COMMITS
    } else {
        60
    };
    s.push_str("\n## Commits (más reciente primero; fecha local, autor, resumen)\n");
    for c in m.commits.iter().take(n) {
        s.push_str(&format!(
            "- {} {}: {}\n",
            crate::lumi::local_day(c.author_time, m.utc_offset_minutes),
            c.author_name,
            c.summary
        ));
    }
    if m.commits.len() > n {
        s.push_str(&format!(
            "(y {} commits más antiguos)\n",
            m.commits.len() - n
        ));
    }
    for (path, text) in m.texts {
        s.push_str(&format!("\n## Archivo {path}\n```\n{text}\n```\n"));
    }
    s
}

/// Lumi's text for `kind` over `m`.
///
/// # Errors
///
/// As [`lumi::complete`].
pub(crate) fn write(m: &Material<'_>, kind: &Kind) -> Result<String, String> {
    let material = material_text(m, kind);
    let ask = format!("{}\n\nDocumento a escribir: {}.", kind.ask, kind.title);
    let messages = [
        lumi::Message {
            role: "system",
            content: SYSTEM,
        },
        lumi::Message {
            role: "user",
            content: &material,
        },
        lumi::Message {
            role: "user",
            content: &ask,
        },
    ];
    let a = lumi::complete(
        &messages,
        MODEL,
        MAX_TOKENS,
        &["file_content", "file_paths", "commit_history"],
    )?;
    if a.text.trim().is_empty() {
        return Err("Lumi respondió sin texto.".to_owned());
    }
    Ok(if a.cut_short {
        format!("{}\n\n*(Documento recortado por longitud.)*", a.text)
    } else {
        a.text
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(path: &str, size: u64) -> FileEntry {
        FileEntry {
            path: path.to_owned(),
            size,
            blob_id: String::new(),
        }
    }

    #[test]
    fn only_documents_and_manifests_are_chosen_never_source() {
        let files = [
            f("src/main.rs", 10),
            f("README.md", 10),
            f("docs/ARCHITECTURE.md", 10),
            f("docs/deep/a/b.md", 10),
            f("Cargo.toml", 10),
            f("crates/core/Cargo.toml", 10),
            f(".env", 10),
            f("web/app.ts", 10),
        ];
        let got: Vec<&str> = chosen(&files)
            .iter()
            .map(|(e, _)| e.path.as_str())
            .collect();
        assert_eq!(
            got,
            [
                "README.md",
                "docs/ARCHITECTURE.md",
                "Cargo.toml",
                "crates/core/Cargo.toml"
            ]
        );
    }

    #[test]
    fn every_document_has_a_distinct_id() {
        let mut ids: Vec<&str> = KINDS.iter().map(|k| k.id).collect();
        ids.dedup();
        assert_eq!(ids.len(), 5);
    }
}
