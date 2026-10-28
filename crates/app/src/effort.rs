//! The Esfuerzo tab, using the complexity analyzer embedded in Sounding.
//! Repository files are read in place; no subprocess or analyzer installation is needed.

use std::path::Path;

use serde_json::{Value, json};

const HOTSPOTS: usize = 15;
const IMPACT_LIMIT: usize = 10;
const IMPACT_POOL: usize = 5;

fn report_value(report: serde_json::Result<String>, what: &str) -> Result<Value, String> {
    let report = report.map_err(|e| format!("No se pudo generar {what}: {e}"))?;
    serde_json::from_str(&report).map_err(|e| format!("No se pudo leer {what}: {e}"))
}

fn analyze(root: &Path) -> Result<(complexity::engine::Config, complexity::Analysis), String> {
    let config = complexity::config(root, None)
        .map_err(|e| format!("No se pudo cargar la configuración de complejidad: {e}"))?;
    let analysis = complexity::analyze(root, config.clone())
        .map_err(|e| format!("No se pudo analizar el repositorio: {e}"))?;
    Ok((config, analysis))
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

/// Measures repository complexity and returns the shape consumed by the UI.
pub(crate) fn measure(root: &Path) -> Result<Value, String> {
    let (_, analysis) = analyze(root)?;
    let a = report_value(
        complexity::output::analysis(&analysis.repository, complexity::output::Format::Json),
        "el informe del repositorio",
    )?;
    if a["mccabe"].is_null() {
        return Err(
            "No hay código que el analizador de complejidad sepa medir en este repositorio (ninguna función en un lenguaje compatible)."
                .to_owned(),
        );
    }
    let hot = report_value(
        complexity::output::hotspots(
            &analysis.repository,
            HOTSPOTS,
            complexity::output::Format::Json,
        ),
        "la lista de puntos críticos",
    )?;
    let c = &a["complexity"];
    let code = c["score"]["tshirt"].as_str().unwrap_or("");
    let hotspots: Vec<Value> = hot
        .as_array()
        .map(|items| {
            items
                .iter()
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
        .map(|items| {
            items
                .iter()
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

/// Estimates a described change using the in-process analyzer and repository history.
pub(crate) fn estimate(root: &Path, change: &str, flags: &[&str]) -> Result<Value, String> {
    let change = change.trim();
    if change.is_empty() {
        return Err("Describe el cambio que quieres estimar.".to_owned());
    }
    let (config, analysis) = analyze(root)?;
    let commits =
        complexity::git::history(root, complexity::impact::DEFAULT_HISTORY).map_err(|problem| {
            match problem {
                complexity::git::Problem::UnsafeConfig(setting) => format!(
                    "No se leyó el historial porque la configuración de Git define `{setting}`."
                ),
                complexity::git::Problem::Failed(reason) => {
                    format!("No se pudo leer el historial de Git: {reason}")
                }
                complexity::git::Problem::NotRun(error) => {
                    format!("No se pudo iniciar Git para leer el historial: {error}")
                }
                _ => "No se pudo leer el historial de Git.".to_owned(),
            }
        })?;
    let definition = complexity::engine::estimate::ChangeDefinition {
        description: change.to_owned(),
        external_integration: flags.contains(&"--external-integration"),
        schema_change: flags.contains(&"--schema-change"),
        migration: flags.contains(&"--migration"),
        ..Default::default()
    };
    let impact = complexity::impact::impact(
        &analysis.repository,
        complexity::impact::Source::Request(change),
        &commits,
        complexity::impact::Options {
            change: &definition,
            calibration: config.calibration.as_ref(),
            limit: IMPACT_LIMIT,
            pool: IMPACT_POOL,
        },
        &[],
    )
    .map_err(|e| format!("No se pudo estimar el cambio: {e}"))?;
    let d = report_value(
        complexity::output::impact(
            &impact,
            analysis.repository.profile(),
            &root.display().to_string(),
            None,
            complexity::output::Format::Json,
        ),
        "el informe del cambio",
    )?;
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
        "targets": e["targets"].as_array().map(|items| items.iter().map(|x| {
            let s = x["tshirt"].as_str().unwrap_or("");
            json!({ "id": x["id"], "code_lines": x["code_lines"], "score": x["score"], "size": alias(s) })
        }).collect::<Vec<_>>()).unwrap_or_default(),
        "commits_matched": d["commits_matched"],
        "candidates": d["candidates"],
    }))
}
