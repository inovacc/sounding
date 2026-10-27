//! The Esfuerzo tab: how complex a repository is, measured by `cargo complexity` (the
//! operator's deterministic analyzer, methodology "default v2"), run on the working tree.
//! It only reads the repository. Sounding does not bundle the analyzer: it runs the installed
//! `cargo-complexity` from PATH or `%USERPROFILE%\.cargo\bin`.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

const HOTSPOTS: &str = "15";

fn analyzer() -> Result<PathBuf, String> {
    let name = if cfg!(windows) {
        "cargo-complexity.exe"
    } else {
        "cargo-complexity"
    };
    let on_path = std::env::var_os("PATH")
        .map(|p| {
            std::env::split_paths(&p)
                .map(|d| d.join(name))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let in_cargo = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(|h| PathBuf::from(h).join(".cargo").join("bin").join(name));
    on_path
        .into_iter()
        .chain(in_cargo)
        .find(|p| p.is_file())
        .ok_or_else(|| {
            "No se encontró cargo-complexity en este equipo: instálalo con `cargo install --locked --path crates/complexity/cli` en el monorepo."
                .to_owned()
        })
}

fn run(exe: &Path, args: &[&str]) -> Result<Value, String> {
    let mut cmd = Command::new(exe);
    cmd.arg("complexity").args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let out = cmd
        .output()
        .map_err(|_| "No se pudo ejecutar cargo-complexity.".to_owned())?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let line = err
            .lines()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("sin detalle");
        return Err(format!("cargo-complexity terminó con error: {line}"));
    }
    serde_json::from_slice(&out.stdout)
        .map_err(|_| "La salida de cargo-complexity no se pudo leer.".to_owned())
}

/// The analyzer's size codes with the usual T-shirt name beside them.
fn alias(code: &str) -> &'static str {
    match code {
        "PP" => "XS",
        "P" => "S",
        "M" => "M",
        "G" => "L",
        "GG" => "XL",
        "XG" => "XXL",
        _ => "?",
    }
}

/// The figures the tab shows, taken from `analyze` and `hotspots`.
///
/// # Errors
///
/// The analyzer is missing, failed, or printed something else than its JSON.
pub(crate) fn measure(root: &Path) -> Result<Value, String> {
    let exe = analyzer()?;
    let root = root.to_string_lossy();
    let a = run(&exe, &["analyze", &root, "--format", "json"])?;
    // Without a single function in a language it reads, the analyzer has no distribution and
    // returns nulls instead of figures.
    if a["mccabe"].is_null() {
        return Err(
            "No hay código que cargo complexity sepa medir en este repositorio (ninguna función en un lenguaje que lea)."
                .to_owned(),
        );
    }
    let hot = run(
        &exe,
        &["hotspots", &root, "--limit", HOTSPOTS, "--format", "json"],
    )?;
    let c = &a["complexity"];
    let code = c["score"]["tshirt"].as_str().unwrap_or("");
    let hotspots: Vec<Value> = hot
        .as_array()
        .map(|l| {
            l.iter()
                .map(|h| {
                    let t = h["tshirt"].as_str().unwrap_or("");
                    json!({
                        "function": h["function"], "score": h["score"], "tshirt": t, "size": alias(t),
                        "mccabe": h["mccabe"], "cognitive": h["cognitive"], "code_lines": h["code_lines"],
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let languages: Vec<Value> = a["languages"]
        .as_array()
        .map(|l| {
            l.iter()
                .filter(|x| x["analyzed"].as_u64().unwrap_or(0) > 0)
                .map(|x| json!({ "language": x["language"], "files": x["analyzed"] }))
                .collect()
        })
        .unwrap_or_default();
    Ok(json!({
        "score": c["score"]["value"],
        "tshirt": code,
        "size": alias(code),
        "methodology": c["methodology"],
        "dimensions": c["score"]["dimensions"].as_array().map(|d| d.iter().map(|x| json!({
            "dimension": x["dimension"], "score": x["score"], "weight": x["weight"],
            "contribution": x["contribution"], "at": x["input"]["at"],
        })).collect::<Vec<_>>()).unwrap_or_default(),
        "functions": c["functions"],
        "code_lines": c["code_lines"],
        "public_items": c["public_items"],
        "hotspot_count": c["hotspots"],
        "hotspot_code_share": c["hotspot_code_share"],
        "top_decile_decision_share": c["top_decile_decision_share"],
        "mccabe": a["mccabe"],
        "confidence": {
            "value": a["confidence"]["value"],
            "analyzed": a["confidence"]["analyzed"],
            "source_files": a["confidence"]["source_files"],
            "limitations": a["confidence"]["limitations"],
        },
        "languages": languages,
        "revision": a["revision"],
        "hotspots": hotspots,
    }))
}

/// What a described change would take: the files `cargo complexity impact` finds it is about
/// (from commit messages, identifiers, comments and imports) and their relative size. Hours only
/// when the analyzer has a calibration profile; otherwise it says so.
///
/// # Errors
///
/// The analyzer is missing or failed, or the description is empty.
pub(crate) fn estimate(root: &Path, change: &str, flags: &[&str]) -> Result<Value, String> {
    let change = change.trim();
    if change.is_empty() {
        return Err("Describe el cambio que quieres estimar.".to_owned());
    }
    let exe = analyzer()?;
    let root = root.to_string_lossy();
    let mut args = vec!["impact", change, "--repo", &root, "--format", "json"];
    args.extend_from_slice(flags);
    let d = run(&exe, &args)?;
    let e = &d["estimate"];
    let size = e["relative_size"].as_str().unwrap_or("");
    Ok(json!({
        "size": alias(size),
        "tshirt": size,
        "score": e["score"],
        "model": e["model"],
        "factors": e["factors"],
        "affected": e["affected"],
        "effort": e["effort"],
        "targets": e["targets"].as_array().map(|t| t.iter().map(|x| {
            let s = x["tshirt"].as_str().unwrap_or("");
            json!({ "id": x["id"], "code_lines": x["code_lines"], "score": x["score"], "size": alias(s) })
        }).collect::<Vec<_>>()).unwrap_or_default(),
        "commits_matched": d["commits_matched"],
        "candidates": d["candidates"],
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_size_code_has_its_tshirt_name() {
        let names: Vec<&str> = ["PP", "P", "M", "G", "GG", "XG", "Z"]
            .iter()
            .map(|c| super::alias(c))
            .collect();
        assert_eq!(names, ["XS", "S", "M", "L", "XL", "XXL", "?"]);
    }
}
