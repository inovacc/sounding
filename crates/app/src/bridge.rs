//! `sounding mcp`: the MCP bridge an agent starts as a stdio server (MCP 2025-06-18). It holds no
//! data and runs no tool: every `tools/call` goes to the running Sounding's Lumi over the local
//! pipe (found in the per-user Lumi registry), which carries the call out in sight
//! ([`crate::agents`], R-14.70). Diagnostics go to stderr, never stdout (stdout is the MCP channel).
//!
//! Pairing, as Hubblr and Prumo pair ([`crate::pairing`]): until the agent is paired, every tool
//! answers that it must pair; `pair_begin` makes Sounding's Lumi panel show an eight-digit code, the
//! person reads it to the agent, and `pair_claim` presents it. The token Sounding gives back is kept
//! in the Windows Credential Manager (service [`TOKEN_SERVICE`], one entry per Sounding instance and
//! agent name), so later runs reconnect without a code; nothing else is written.
//!
//! A paired agent reaches a tool only under a grant of its scope: when Sounding answers `peer.scope_missing`, the
//! bridge asks for the scope (`lumi.scope.request`), the call waits for the person's answer in Sounding (up to two
//! minutes) and, once given, runs again once.

use std::io::{BufRead, BufReader, Write};
use std::time::Duration;

use serde_json::{Value, json};

const PROTOCOL: &str = "2025-06-18";
const SUPPORTED: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];
/// The Credential Manager service the agents' tokens are kept under.
const TOKEN_SERVICE: &str = "sounding agente";
/// Where tokens were kept before the rename. Deprecated: read (and moved) until 2026-11-26.
const LEGACY_TOKEN_SERVICE: &str = "d-coder agente";

/// A JSON-RPC error from Sounding: its message (`peer.unknown`, …) and data.
struct Refused {
    message: String,
    data: Value,
}

const LOST: &str = "lost";

struct Link {
    reader: BufReader<std::fs::File>,
    writer: std::fs::File,
    next_id: u64,
    /// The Sounding instance at the other end, which names the kept token.
    instance: String,
    paired: bool,
    /// The pairing waiting for its code; the code is in Sounding's window only.
    pairing: Option<String>,
}

impl Link {
    fn request(&mut self, method: &str, params: Value) -> Result<Value, Refused> {
        let lost = || Refused {
            message: LOST.to_owned(),
            data: Value::Null,
        };
        self.next_id += 1;
        let mut line =
            json!({ "jsonrpc": "2.0", "id": self.next_id, "method": method, "params": params })
                .to_string();
        line.push('\n');
        self.writer
            .write_all(line.as_bytes())
            .and_then(|()| self.writer.flush())
            .map_err(|_| lost())?;
        let mut reply = String::new();
        match self.reader.read_line(&mut reply) {
            Ok(0) | Err(_) => return Err(lost()),
            Ok(_) => {}
        }
        let v: Value = serde_json::from_str(&reply).map_err(|_| lost())?;
        if let Some(e) = v.get("error") {
            return Err(Refused {
                message: e["message"].as_str().unwrap_or("").to_owned(),
                data: e["data"].clone(),
            });
        }
        Ok(v["result"].clone())
    }
}

/// The pipe and instance of the running Sounding, from the registry: the newest entry named
/// `sounding`.
fn find_pipe() -> Option<(String, String)> {
    let dir = crate::agents::registry_dir()?;
    let mut best: Option<(u64, String, String)> = None;
    for e in std::fs::read_dir(dir).ok()?.flatten() {
        let Ok(text) = std::fs::read_to_string(e.path()) else {
            continue;
        };
        let Ok(v) = serde_json::from_str::<Value>(&text) else {
            continue;
        };
        if v["name"] != "sounding" {
            continue;
        }
        let (Some(pipe), Some(instance), at) = (
            v["pipe"].as_str(),
            v["instance"].as_str(),
            v["started_at"].as_u64().unwrap_or(0),
        ) else {
            continue;
        };
        if best.as_ref().is_none_or(|(t, _, _)| at > *t) {
            best = Some((at, pipe.to_owned(), instance.to_owned()));
        }
    }
    best.map(|(_, p, i)| (p, i))
}

fn token_entry(instance: &str, agent: &str) -> Option<keyring::Entry> {
    keyring::Entry::new(TOKEN_SERVICE, &format!("{instance}/{agent}")).ok()
}

fn well_formed(token: String) -> Option<String> {
    (token.len() == 64 && token.bytes().all(|b| b.is_ascii_hexdigit())).then_some(token)
}

/// The token kept for this agent; one kept under the deprecated service is moved to the new one.
fn kept_token(instance: &str, agent: &str) -> Option<String> {
    if let Some(token) = token_entry(instance, agent)
        .and_then(|e| e.get_password().ok())
        .and_then(well_formed)
    {
        return Some(token);
    }
    let legacy = keyring::Entry::new(LEGACY_TOKEN_SERVICE, &format!("{instance}/{agent}")).ok()?;
    let token = well_formed(legacy.get_password().ok()?)?;
    keep_token(instance, agent, Some(&token));
    let _ = legacy.delete_credential();
    eprintln!("sounding mcp: moved this agent's token from the deprecated {LEGACY_TOKEN_SERVICE}");
    Some(token)
}

fn keep_token(instance: &str, agent: &str, token: Option<&str>) {
    let Some(entry) = token_entry(instance, agent) else {
        return;
    };
    let done = match token {
        Some(t) => entry.set_password(t),
        None => match entry.delete_credential() {
            Err(keyring::Error::NoEntry) => Ok(()),
            other => other,
        },
    };
    if let Err(e) = done {
        eprintln!("sounding mcp: the pairing's token was not kept: {e}");
    }
}

const NOT_OPEN: &str = "Sounding no está abierto en este equipo: ábrelo y repite.";
/// `peer.refused`: Lumi is not taking agents' requests now; which state it is in is not said (spec `19` R-19.144).
const REFUSED: &str = "Sounding no atiende peticiones de agentes ahora. Pide a la persona que revise Lumi en Sounding y repite.";
const ASK_CODE: &str = "Sounding muestra un código de 8 dígitos en su panel Lumi. Pide a la persona que te lo lea y llama a pair_claim con él. El código vale 10 minutos.";

/// Opens the pipe and, with a token kept from an earlier pairing, the paired link.
fn connect(agent: &str) -> Result<Link, String> {
    let (pipe, instance) = find_pipe().ok_or(NOT_OPEN)?;
    let mut tries = 0;
    let file = loop {
        match std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&pipe)
        {
            Ok(f) => break f,
            // All instances busy: the host opens the next one as soon as it accepts.
            Err(_) if tries < 10 => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(200));
            }
            Err(_) => return Err(NOT_OPEN.to_owned()),
        }
    };
    let writer = file
        .try_clone()
        .map_err(|_| "No se pudo abrir la conexión con Sounding.".to_owned())?;
    let mut link = Link {
        reader: BufReader::new(file),
        writer,
        next_id: 0,
        instance,
        paired: false,
        pairing: None,
    };
    if let Some(token) = kept_token(&link.instance, agent) {
        match link.request("lumi.link.open", json!({ "token": token })) {
            Ok(_) => link.paired = true,
            Err(r) if r.message == "peer.unknown" => {
                eprintln!("sounding mcp: Sounding forgot this agent; it pairs again");
                keep_token(&link.instance, agent, None);
            }
            Err(r) if r.message == "peer.refused" => return Err(REFUSED.to_owned()),
            Err(_) => return Err("Se perdió la conexión con Sounding.".to_owned()),
        }
    }
    Ok(link)
}

/// Asks Sounding to show a code for this agent.
fn begin(link: &mut Link, agent: &str) -> Result<(), String> {
    match link.request(
        "lumi.pair.request",
        json!({ "name": agent, "protocols": [1], "transaction": crate::agents::ulid() }),
    ) {
        Ok(r) => {
            link.pairing = r["pairing"].as_str().map(str::to_owned);
            Ok(())
        }
        Err(r) => Err(match r.message.as_str() {
            "peer.rate_limited" => {
                "Demasiados agentes esperan un código en Sounding: espera unos minutos.".to_owned()
            }
            "peer.refused" => format!("{REFUSED} (O no acepta ese nombre de agente.)"),
            _ => "Se perdió la conexión con Sounding.".to_owned(),
        }),
    }
}

fn claim(link: &mut Link, agent: &str, code: &str) -> (String, bool) {
    let Some(pairing) = link.pairing.clone() else {
        return match begin(link, agent) {
            Ok(()) => (
                format!("No había un código pedido; ya lo pedí. {ASK_CODE}"),
                true,
            ),
            Err(e) => (e, true),
        };
    };
    match link.request(
        "lumi.pair.claim",
        json!({ "pairing": pairing, "code": code }),
    ) {
        Ok(r) => {
            let token = r["token"].as_str().unwrap_or("");
            keep_token(&link.instance, agent, Some(token));
            link.paired = true;
            link.pairing = None;
            (
                "Emparejado con Sounding. El emparejamiento queda guardado: las próximas veces no hará falta código.".to_owned(),
                false,
            )
        }
        Err(r) if r.message == "peer.code_mismatch" => match r.data["tries_left"].as_u64() {
            Some(n) => (
                format!(
                    "Ese no es el código que muestra Sounding; quedan {n} intentos. Pide a la persona que lo lea otra vez."
                ),
                true,
            ),
            None => ("Falta el código (argumento code).".to_owned(), true),
        },
        Err(r) if r.message == "peer.pairing_expired" => {
            link.pairing = None;
            (
                "El código ya no vale: caducó, la persona lo rechazó o hubo demasiados intentos. Llama a pair_begin para pedir otro.".to_owned(),
                true,
            )
        }
        Err(r) if r.message == "peer.refused" => (REFUSED.to_owned(), true),
        Err(_) => ("Se perdió la conexión con Sounding.".to_owned(), true),
    }
}

fn tool_result(text: String, is_error: bool) -> Value {
    json!({ "content": [{ "type": "text", "text": text }], "isError": is_error })
}

/// The pairing tools, beside Lumi's catalogue.
fn tool_list() -> Value {
    let mut tools = vec![
        json!({ "name": "pair_begin", "description": "Pide a Sounding que muestre en su panel Lumi un código de 8 dígitos para emparejar a este agente. Hace falta una vez; después la conexión se recuerda.",
                "inputSchema": { "type": "object", "properties": {} } }),
        json!({ "name": "pair_claim", "description": "Presenta el código de 8 dígitos que la persona leyó en el panel Lumi de Sounding.",
                "inputSchema": { "type": "object", "properties": { "code": { "type": "string", "description": "El código, con o sin guion (1234-5678)." } }, "required": ["code"] } }),
    ];
    if let Value::Array(lumi) = crate::tools::catalogue() {
        tools.extend(lumi);
    }
    json!({ "tools": tools })
}

/// One `tools/call`: its text and whether it is an error.
fn call(
    link: &mut Option<Link>,
    agent: &str,
    turn: &mut u64,
    tool: &str,
    args: Value,
) -> (String, bool) {
    if link.is_none() {
        match connect(agent) {
            Ok(l) => *link = Some(l),
            Err(e) => return (e, true),
        }
    }
    let Some(l) = link.as_mut() else {
        return (NOT_OPEN.to_owned(), true);
    };
    match tool {
        "pair_begin" if l.paired => ("Ya estás emparejado con Sounding.".to_owned(), false),
        "pair_begin" => match begin(l, agent) {
            Ok(()) => (ASK_CODE.to_owned(), false),
            Err(e) => (e, true),
        },
        "pair_claim" if l.paired => ("Ya estás emparejado con Sounding.".to_owned(), false),
        "pair_claim" => claim(l, agent, args["code"].as_str().unwrap_or("")),
        _ if !l.paired => {
            if l.pairing.is_none()
                && let Err(e) = begin(l, agent)
            {
                return (e, true);
            }
            (
                format!("Antes hay que emparejar este agente con Sounding. {ASK_CODE}"),
                true,
            )
        }
        _ => {
            *turn += 1;
            let params = json!({ "tool": tool, "args": args, "turn": format!("mcp-{turn}"), "idempotency_key": crate::agents::ulid() });
            let mut answer = l.request("lumi.call", params.clone());
            // No grant for the tool's scope: ask the person for it in Sounding and, once given, call again once
            // (spec `14` section 4.3 step 2). The reason is written here, not by the agent's model.
            if let Err(r) = &answer
                && r.message == "peer.scope_missing"
            {
                let scope = r.data["scope"].as_str().unwrap_or("").to_owned();
                let reason = format!("{agent} quiere usar «{}».", crate::tools::label(tool));
                answer = l
                    .request(
                        "lumi.scope.request",
                        json!({ "scope": scope, "reason": reason }),
                    )
                    .and_then(|_| l.request("lumi.call", params));
            }
            match answer {
                Ok(r) if r["ok"] == true => (
                    serde_json::to_string_pretty(&r["json"]).unwrap_or_default(),
                    false,
                ),
                Ok(r) => (r["error"].as_str().unwrap_or("Falló.").to_owned(), true),
                Err(r) if r.message == "peer.unknown" => {
                    keep_token(&l.instance, agent, None);
                    l.paired = false;
                    (
                        "Sounding ya no reconoce a este agente (la persona lo olvidó). Llama a pair_begin para emparejarlo otra vez.".to_owned(),
                        true,
                    )
                }
                Err(r) if r.message == "peer.rate_limited" => {
                    ("Demasiadas llamadas: espera un minuto.".to_owned(), true)
                }
                Err(r) if r.message == "peer.refused" => (REFUSED.to_owned(), true),
                Err(r) if r.message == "peer.scope_refused" => (
                    format!(
                        "La persona no dio permiso a este agente para «{}» en Sounding (o no respondió en 2 minutos). No lo pidas otra vez enseguida.",
                        crate::tools::label(tool)
                    ),
                    true,
                ),
                Err(r) if r.message == "peer.scope_missing" => (
                    format!(
                        "Este agente no tiene permiso para «{}» en Sounding con estos argumentos.",
                        crate::tools::label(tool)
                    ),
                    true,
                ),
                Err(r) if r.message == LOST => {
                    *link = None;
                    ("Se perdió la conexión con Sounding.".to_owned(), true)
                }
                Err(r) => (format!("Sounding respondió {}.", r.message), true),
            }
        }
    }
}

/// Runs the bridge until stdin closes; the process exit code.
pub(crate) fn run() -> i32 {
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    let mut agent = "agente MCP".to_owned();
    let mut link: Option<Link> = None;
    let mut turn = 0u64;
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let Ok(msg) = serde_json::from_str::<Value>(&line) else {
            let e = json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": "parse error" } });
            let _ = writeln!(stdout, "{e}");
            let _ = stdout.flush();
            continue;
        };
        let Some(id) = msg.get("id").cloned() else {
            continue; // a notification
        };
        let params = &msg["params"];
        let result: Result<Value, (i64, String)> = match msg["method"].as_str().unwrap_or("") {
            "initialize" => {
                if let Some(n) = params["clientInfo"]["name"].as_str()
                    && !n.trim().is_empty()
                {
                    agent = n.chars().filter(|c| !c.is_control()).take(64).collect();
                }
                let asked = params["protocolVersion"].as_str().unwrap_or(PROTOCOL);
                let version = if SUPPORTED.contains(&asked) {
                    asked
                } else {
                    PROTOCOL
                };
                Ok(json!({
                    "protocolVersion": version,
                    "capabilities": { "tools": { "listChanged": false } },
                    "serverInfo": { "name": "sounding", "version": env!("CARGO_PKG_VERSION") },
                    "instructions": "Sounding lee repositorios git locales sin modificarlos. Cada llamada la hace Lumi dentro de la ventana de Sounding, a la vista de la persona. La primera vez hay que emparejarse: pair_begin hace que Sounding muestre un código de 8 dígitos; pide a la persona que te lo lea y llama a pair_claim con él.",
                }))
            }
            "ping" => Ok(json!({})),
            "tools/list" => Ok(tool_list()),
            "tools/call" => {
                let tool = params["name"].as_str().unwrap_or("").to_owned();
                let args = if params["arguments"].is_object() {
                    params["arguments"].clone()
                } else {
                    json!({})
                };
                let (text, is_error) = call(&mut link, &agent, &mut turn, &tool, args);
                Ok(tool_result(text, is_error))
            }
            other => Err((-32601, format!("method not found: {other}"))),
        };
        write_reply(&mut stdout, &id, result);
    }
    0
}

fn write_reply(out: &mut std::io::Stdout, id: &Value, result: Result<Value, (i64, String)>) {
    let v = match result {
        Ok(r) => json!({ "jsonrpc": "2.0", "id": id, "result": r }),
        Err((code, message)) => {
            json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
        }
    };
    let _ = writeln!(out, "{v}");
    let _ = out.flush();
}
