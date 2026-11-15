//! Lumi reviews a move (operator, 2026-11-15: «Lumi va a recibir la operación de mover, copiar, cualquier cosa. Va a
//! analizar y va a ver el gap y él va a tomar la decisión»). Sounding gathers the facts, the judgment of a move without
//! deleting ([`organize::moving_out`]): every repository that cannot go yet and why. Lumi, on the platform's highest
//! Anthropic tier, names for each one the cause and one decision from a closed list. The answer is a proposal: what is
//! deleted is still only what Sounding's own check lets go; Lumi never deletes.

use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::Value;

use crate::lumi;

/// The platform's highest Anthropic tier (its alias `opus`).
pub(crate) const MODEL: &str = "anthropic/max";
const MAX_TOKENS: u32 = 16_000;

/// What Lumi may decide for one repository; anything else it says is read as [`DECISIONS`]' last.
pub(crate) const DECISIONS: [&str; 5] = [
    "mover",
    "copiar_ignorados_y_mover",
    "traer_submodulos_y_mover",
    "traer_ramas_y_mover",
    "dejar",
];

const SYSTEM: &str = "Eres Lumi, dentro de Sounding. La persona mueve sus repositorios a una única fuente de la verdad \
(el destino): cada repositorio se trae allí con su historia, ramas, stashes y trabajo sin commit, y después se borra de \
donde estaba, solo cuando Sounding comprueba que el destino lo tiene todo. Recibes los repositorios que todavía no se \
pueden mover, cada uno con lo que Sounding comprobó. Para cada uno di la causa en una frase y una decisión de esta \
lista cerrada: mover (ya no falta nada), copiar_ignorados_y_mover (lo que falta son archivos que git ignora y que no se \
regeneran: se copian tal cual a la carpeta del repositorio en el destino), traer_submodulos_y_mover (es o contiene un \
submódulo cuya historia no está en el destino), traer_ramas_y_mover (al destino le faltan ramas o commits que el plan no \
trajo), dejar (no se puede o no se debe mover ahora: di por qué, por ejemplo un secreto, un repositorio ilegible o un \
worktree de otra carpeta). Usa solo los hechos dados; si un dato falta, dilo en la causa. Responde solo con un arreglo \
JSON, un objeto por repositorio: {\"root\": ruta tal cual, \"causa\": frase, \"decision\": una de la lista, \"motivo\": \
frase}.";

/// One repository Lumi was asked about, with what it answered.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Reviewed {
    pub root: String,
    pub facts: Vec<String>,
    pub causa: String,
    pub decision: String,
    pub motivo: String,
}

/// The review of a move out of `folder` into `dest`.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Review {
    pub folder: String,
    pub dest: String,
    pub model: String,
    pub goes: usize,
    pub repos: Vec<Reviewed>,
}

/// The facts of every repository under `folder` that cannot move yet, and Lumi's decision for each.
///
/// # Errors
/// The index cannot be read, or the platform refused or did not answer.
pub(crate) fn review(
    index: &index::Index,
    folder: &Path,
    dest: &Path,
    now: i64,
) -> Result<Review, String> {
    let k = organize::moving_out(index, folder, dest, now, false).map_err(|e| e.to_string())?;
    let goes = k
        .repos
        .iter()
        .filter(|r| r.verdict == organize::Fate::Goes)
        .count();
    let mut asked: Vec<(String, Vec<String>)> = Vec::new();
    for r in k
        .repos
        .iter()
        .filter(|r| r.verdict == organize::Fate::Waits)
    {
        let mut facts = r.why.clone();
        let root = PathBuf::from(&r.root);
        for parent in root.ancestors().skip(1) {
            if !parent.starts_with(folder) {
                break;
            }
            if git::tracks(parent, &root) == Some(true) {
                facts.push(format!(
                    "es un submódulo o una copia que sigue {}",
                    parent.display()
                ));
                break;
            }
        }
        if root.join(".gitmodules").is_file() {
            facts.push("tiene .gitmodules: contiene submódulos".to_owned());
        }
        asked.push((r.root.clone(), facts));
    }
    let mut out = Review {
        folder: k.folder,
        dest: k.dest,
        model: MODEL.to_owned(),
        goes,
        repos: Vec::new(),
    };
    if asked.is_empty() {
        return Ok(out);
    }
    let question = serde_json::to_string_pretty(
        &asked
            .iter()
            .map(|(root, facts)| serde_json::json!({ "root": root, "hechos": facts }))
            .collect::<Vec<_>>(),
    )
    .map_err(|e| e.to_string())?;
    let answer = lumi::complete(
        &[
            lumi::Message {
                role: "system",
                content: SYSTEM,
            },
            lumi::Message {
                role: "user",
                content: &question,
            },
        ],
        MODEL,
        MAX_TOKENS,
        &["repository_summary"],
    )?;
    let decided = parse(&answer.text);
    for (root, facts) in asked {
        let d = decided
            .iter()
            .find(|d| d["root"].as_str() == Some(root.as_str()));
        let field = |name: &str| {
            d.and_then(|d| d[name].as_str())
                .unwrap_or_default()
                .to_owned()
        };
        let decision = field("decision");
        let (decision, motivo) = if DECISIONS.contains(&decision.as_str()) {
            (decision, field("motivo"))
        } else {
            (
                "dejar".to_owned(),
                format!("Lumi no dio una decisión de la lista ({decision:?})"),
            )
        };
        out.repos.push(Reviewed {
            root,
            facts,
            causa: field("causa"),
            decision,
            motivo,
        });
    }
    Ok(out)
}

/// The JSON array in Lumi's answer, from its first `[` to its last `]`; empty when there is none.
fn parse(text: &str) -> Vec<Value> {
    let (Some(a), Some(b)) = (text.find('['), text.rfind(']')) else {
        return Vec::new();
    };
    text.get(a..=b)
        .and_then(|s| serde_json::from_str::<Vec<Value>>(s).ok())
        .unwrap_or_default()
}

/// `sounding move-review <folder> --dest <dest>`: the review printed, and written as `move-review.json` next to the
/// index. Returns the process exit code.
pub(crate) fn run(args: &[std::ffi::OsString]) -> i32 {
    let mut folder: Option<PathBuf> = None;
    let mut dest: Option<PathBuf> = None;
    let mut it = args.iter().skip(2);
    while let Some(a) = it.next() {
        if a == "--dest" {
            dest = it.next().map(PathBuf::from);
        } else if folder.is_none() {
            folder = Some(PathBuf::from(a));
        }
    }
    let (Some(folder), Some(dest)) = (folder, dest) else {
        eprintln!("uso: sounding move-review <carpeta> --dest <destino>");
        return 2;
    };
    let path = std::env::var_os("SOUNDING_DB").map_or_else(index::default_path, PathBuf::from);
    crate::audit::init(&path);
    let idx = match index::Index::open(&path) {
        Ok(i) => i,
        Err(e) => {
            eprintln!("no se pudo abrir el índice {}: {e}", path.display());
            return 1;
        }
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX));
    let r = match review(&idx, &folder, &dest, now) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    println!(
        "{}: {} se mueven ya; {} revisados por Lumi ({})",
        r.folder,
        r.goes,
        r.repos.len(),
        r.model
    );
    for x in &r.repos {
        println!("{} [{}] {} — {}", x.root, x.decision, x.causa, x.motivo);
    }
    if let Some(dir) = path.parent() {
        let file = dir.join("move-review.json");
        match serde_json::to_string_pretty(&r) {
            Ok(s) => {
                if let Err(e) = std::fs::write(&file, s) {
                    eprintln!("no se pudo escribir {}: {e}", file.display());
                } else {
                    println!("escrito en {}", file.display());
                }
            }
            Err(e) => eprintln!("{e}"),
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_array_is_read_out_of_prose_and_nothing_else_is_taken() {
        let v = parse("Aquí va:\n[{\"root\":\"B:\\\\x\",\"decision\":\"mover\"}]\nFin.");
        assert_eq!(v.len(), 1);
        assert_eq!(v[0]["decision"], "mover");
        assert!(parse("sin arreglo").is_empty());
        assert!(parse("[no es json]").is_empty());
    }
}
