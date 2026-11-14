//! `sounding plugin`: Sounding's plugin for Claude Code and Codex (aihost), installed, removed and diagnosed only when
//! the person runs it (aihost `00` R-0.3).

use std::fmt::Write as _;
use std::path::Path;

use aihost::{Env, Host, Outcome, SystemCli, Verdict};
use anyhow::{Context as _, Result, bail};

/// The hosts `host` names; all of them when it names none.
fn hosts(host: Option<&str>) -> Result<Vec<Host>> {
    match host.map(str::trim).filter(|h| !h.is_empty() && *h != "all") {
        None => Ok(Host::ALL.to_vec()),
        Some(h) => Host::parse(h)
            .map(|h| vec![h])
            .with_context(|| format!("«{h}» no es claude ni codex")),
    }
}

fn outcome(o: &Outcome) -> String {
    match o {
        Outcome::Ok(_) => "hecho".to_owned(),
        Outcome::NotFound => "el programa no está en el PATH".to_owned(),
        Outcome::Failed(m) => format!("falló: {}", m.lines().next().unwrap_or("")),
    }
}

/// `sounding plugin <action>`.
///
/// # Errors
/// An unknown action or host, the home unset, or an install the person's files stop.
pub fn run(action: &str, host: Option<&str>, out: Option<&Path>, json: bool) -> Result<String> {
    let home = aihost::real_home().map_err(anyhow::Error::msg)?;
    let cli = SystemCli;
    let env = Env { home, cli: &cli };
    let hosts = hosts(host)?;
    let mut text = String::new();
    let mut values = Vec::new();
    for h in hosts {
        match action {
            "install" => {
                let d = aihost::detect(h, &env);
                if !d.present && host.is_none() {
                    let _ = writeln!(
                        text,
                        "{}: no está instalado ({} no existe); no escribo nada para él",
                        h.display_name(),
                        d.evidence.display()
                    );
                    continue;
                }
                let r = aihost::install(h, &env)?;
                let _ = writeln!(
                    text,
                    "{}: {} archivos en {}{}",
                    h.display_name(),
                    r.files,
                    r.target.display(),
                    if r.swept > 0 {
                        format!(", {} viejos quitados", r.swept)
                    } else {
                        String::new()
                    }
                );
                if let Some(p) = &r.patched {
                    let _ = writeln!(text, "  {} actualizado", p.display());
                }
                for s in &r.steps {
                    let _ = writeln!(text, "  {}: {}", s.command, outcome(&s.outcome));
                }
                let _ = writeln!(
                    text,
                    "  {}",
                    if r.registered && h == Host::Codex {
                        "añadido al índice local de Codex; que Codex lo cargue no se ha observado (aihost D-2)"
                            .to_owned()
                    } else if r.registered {
                        "registrado (las dos órdenes de claude respondieron bien)".to_owned()
                    } else {
                        format!("NO registrado; a mano: {}", r.by_hand.join("  y  "))
                    }
                );
                values.push(serde_json::to_value(&r)?);
            }
            "uninstall" => {
                let r = aihost::uninstall(h, &env)?;
                if !r.found {
                    let _ = writeln!(text, "{}: no había nada que quitar", h.display_name());
                } else {
                    for s in &r.steps {
                        let _ = writeln!(text, "  {}: {}", s.command, outcome(&s.outcome));
                    }
                    let _ = writeln!(
                        text,
                        "{}: {}",
                        h.display_name(),
                        if r.removed {
                            format!("{} quitado", r.target.display())
                        } else {
                            format!(
                                "{} se queda porque el registro no se pudo quitar; a mano: {}",
                                r.target.display(),
                                r.by_hand.join("  y  ")
                            )
                        }
                    );
                }
                values.push(serde_json::to_value(&r)?);
            }
            "status" => {
                let s = aihost::status(h, &env);
                let _ = writeln!(
                    text,
                    "{}: {}  {}  instalada {}  (este Sounding {})",
                    h.display_name(),
                    if s.detected.present {
                        "presente"
                    } else {
                        "no instalado"
                    },
                    s.target.display(),
                    s.installed_version.as_deref().unwrap_or("-"),
                    s.embedded_version
                );
                values.push(serde_json::to_value(&s)?);
            }
            "doctor" => {
                let d = aihost::doctor(h, &env);
                let v = d.verdict();
                let _ = writeln!(
                    text,
                    "{}: {}",
                    h.display_name(),
                    match v {
                        Verdict::Pass => "bien",
                        Verdict::Warn => "con avisos",
                        Verdict::Fail => "con fallos",
                    }
                );
                for c in &d.checks {
                    let mark = match c.verdict {
                        Verdict::Pass => "ok  ",
                        Verdict::Warn => "aviso",
                        Verdict::Fail => "FALLA",
                    };
                    let _ = writeln!(text, "  {mark} {}: {}", c.what, c.observed);
                    if !c.fix.is_empty() {
                        let _ = writeln!(text, "        → {}", c.fix);
                    }
                }
                values.push(serde_json::json!({ "doctor": d, "verdict": v }));
            }
            "package" => {
                let dir = out
                    .context("--out <carpeta> dice dónde dejar el paquete")?
                    .join(h.name());
                for (p, b) in h.render_package()? {
                    let f = dir.join(p.replace('/', std::path::MAIN_SEPARATOR_STR));
                    if let Some(parent) = f.parent() {
                        std::fs::create_dir_all(parent)
                            .with_context(|| format!("creando {}", parent.display()))?;
                    }
                    std::fs::write(&f, b)
                        .with_context(|| format!("escribiendo {}", f.display()))?;
                }
                let hint = h.register_hint(&dir);
                let _ = writeln!(
                    text,
                    "{}: paquete en {}; para registrarlo:\n  {}",
                    h.display_name(),
                    dir.display(),
                    hint.join("\n  ")
                );
                values.push(serde_json::json!({ "host": h, "dir": dir, "register": hint }));
            }
            other => bail!("«{other}»: install, uninstall, status, doctor o package"),
        }
    }
    if json {
        return Ok(serde_json::to_string_pretty(&values)?);
    }
    Ok(text)
}
