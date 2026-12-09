//! Asking Motus for evidence (directive §5, §7): the request of the shared contract `acquisition/1` goes to Motus's
//! MCP tools under the client name `sounding`; the records it kept come back a page at a time and go into the
//! [`Store`] exactly as received; once they are stored, Motus is told they were delivered so it deletes its copy.
//!
//! Sounding never drives the desktop: Motus does, under its own checks. What comes back is untrusted data — every
//! record passes the store's validation before it counts.

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio as Piped};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use jsonschema::{Draft, Validator};
use serde_json::{Value, json};

use crate::{EvidenceError, Imported, Store};

const REQUEST_SCHEMA: &str = include_str!("../contract/acquisition/schema/request.v1.schema.json");

/// The name Motus keys requests by; one name for Sounding and its Lumi (the contract's requester).
pub const CLIENT_NAME: &str = "sounding";

/// The statuses after which an execution does not change again.
const TERMINAL: [&str; 5] = ["completed", "partial", "failed", "cancelled", "rejected"];

#[derive(Debug, thiserror::Error)]
pub enum AcquireError {
    #[error("la petición no cumple acquisition/1: {0}")]
    Request(String),
    #[error("Motus: {0}")]
    Transport(String),
    /// Motus answered the tool call with a refusal of its own (`code`), not a contract response.
    #[error("Motus rechazó {tool}: {code}")]
    Refused { tool: String, code: String },
    #[error("la respuesta de Motus no es la del contrato: {0}")]
    Response(String),
    #[error(transparent)]
    Store(#[from] EvidenceError),
}

/// Something that calls a Motus tool and returns its report (the JSON of the tool's answer).
pub trait Tools {
    /// # Errors
    /// When the call cannot be made or its answer is not JSON.
    fn call(&mut self, tool: &str, arguments: Value) -> Result<Value, AcquireError>;
}

/// What one acquisition left in the store.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Outcome {
    pub execution_id: Option<String>,
    /// The execution's last status as Motus gave it.
    pub status: String,
    pub records_total: u64,
    pub stored: usize,
    pub duplicates: usize,
    /// Records the store refused, with the reason (also kept in the store's refusals).
    pub refused: Vec<String>,
    /// Motus's error codes, `code` or `code (field)`.
    pub errors: Vec<String>,
    /// Why the evidence may be incomplete, as Motus said it.
    pub limitations: Vec<String>,
    /// Motus's own words for each error (an approval request names the command and its id).
    pub messages: Vec<String>,
    /// Motus was told the records were delivered and deleted its copy.
    pub delivered: bool,
}

/// How long to wait for an execution that is still running, and how often to ask.
#[derive(Debug, Clone, Copy)]
pub struct Waiting {
    pub poll: Duration,
    pub at_most: Duration,
    /// Records asked per page.
    pub page: u32,
}

impl Default for Waiting {
    fn default() -> Self {
        Waiting {
            poll: Duration::from_secs(5),
            at_most: Duration::from_secs(30 * 60),
            page: 100,
        }
    }
}

/// Validates `request` against `acquisition/1`, submits it, waits for the execution to end, stores every record
/// and, when every record was stored or found already there, tells Motus they were delivered.
///
/// # Errors
/// A request that breaks the contract (nothing is sent), a refusal by Motus, an answer that is not the contract's,
/// a transport failure, or a store failure.
pub fn acquire(
    tools: &mut dyn Tools,
    store: &mut Store,
    request: &Value,
    waiting: Waiting,
) -> Result<Outcome, AcquireError> {
    check_request(request)?;
    let mut response = contract_response(tools, "motus_submit", json!({ "acquisition": request }))?;
    let mut out = Outcome::default();
    let until = Instant::now().checked_add(waiting.at_most);
    loop {
        out.status = text(&response, "status")?;
        if TERMINAL.contains(&out.status.as_str()) {
            break;
        }
        if until.is_none_or(|u| Instant::now() >= u) {
            out.limitations.push(format!(
                "sounding dejó de esperar con la ejecución en «{}»",
                out.status
            ));
            note(&response, &mut out);
            return Ok(out);
        }
        std::thread::sleep(waiting.poll);
        let id = execution_id(&response)?;
        response = contract_response(
            tools,
            "motus_operation",
            json!({ "operation_id": id, "records_from": 0, "records_limit": 0 }),
        )?;
    }
    note(&response, &mut out);
    let Some(id) = out.execution_id.clone() else {
        return Ok(out); // rejected: no execution, nothing to read
    };
    if out.records_total == 0 {
        return Ok(out);
    }
    let mut from: u64 = 0;
    while from < out.records_total {
        let page = contract_response(
            tools,
            "motus_operation",
            json!({ "operation_id": id, "records_from": from, "records_limit": waiting.page }),
        )?;
        let records = page["evidence_records"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        if records.is_empty() {
            out.limitations.push(format!(
                "Motus no devolvió registros desde el {from} de {}",
                out.records_total
            ));
            break;
        }
        let handoff = page["handoff_dir"].as_str().map(Path::new);
        for record in &records {
            match store.import(&record.to_string(), handoff) {
                Ok(Imported::Stored { .. }) => out.stored += 1,
                Ok(Imported::Duplicate { .. }) => out.duplicates += 1,
                Err(EvidenceError::Rejected(why)) => out.refused.push(why),
                Err(e) => return Err(e.into()),
            }
        }
        let n = u64::try_from(records.len()).map_err(|e| AcquireError::Response(e.to_string()))?;
        from = from
            .checked_add(n)
            .ok_or_else(|| AcquireError::Response("demasiados registros".into()))?;
    }
    // Motus deletes its copy only when Sounding holds every record; a refused one stays there to be looked at.
    if out.refused.is_empty() && out.stored + out.duplicates > 0 && from >= out.records_total {
        contract_response(
            tools,
            "motus_cancel",
            json!({ "operation_id": id, "delivered": true }),
        )?;
        out.delivered = true;
    }
    Ok(out)
}

/// The request checked against the vendored `request.v1`, formats asserted.
///
/// # Errors
/// [`AcquireError::Request`] with every schema error.
pub fn check_request(request: &Value) -> Result<(), AcquireError> {
    let schema: Value = serde_json::from_str(REQUEST_SCHEMA).expect("the vendored schema is JSON");
    let v: Validator = jsonschema::options()
        .with_draft(Draft::Draft202012)
        .should_validate_formats(true)
        .offline()
        .build(&schema)
        .expect("the vendored schema compiles");
    let errors: Vec<String> = v
        .iter_errors(request)
        .map(|e| format!("{e} ({})", e.instance_path()))
        .collect();
    if errors.is_empty() {
        Ok(())
    } else {
        Err(AcquireError::Request(errors.join("; ")))
    }
}

/// Calls `tool` and returns the contract response it carries under `acquisition`.
fn contract_response(
    tools: &mut dyn Tools,
    tool: &str,
    arguments: Value,
) -> Result<Value, AcquireError> {
    let report = tools.call(tool, arguments)?;
    let code = report["code"].as_str().unwrap_or("");
    if report["status"].as_str() != Some("completed") || code != "ok" {
        let code = if code.is_empty() {
            report.to_string()
        } else {
            code.to_owned()
        };
        return Err(AcquireError::Refused {
            tool: tool.to_owned(),
            code,
        });
    }
    let response = report.get("acquisition").cloned().unwrap_or(Value::Null);
    if response["protocol_version"] != "acquisition/1" {
        return Err(AcquireError::Response(format!(
            "{tool} no trae una respuesta acquisition/1"
        )));
    }
    Ok(response)
}

fn text(v: &Value, field: &str) -> Result<String, AcquireError> {
    v[field]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| AcquireError::Response(format!("falta «{field}»")))
}

fn execution_id(v: &Value) -> Result<String, AcquireError> {
    text(v, "execution_id")
}

/// Copies the response's id, total, errors and limitations into `out`.
fn note(response: &Value, out: &mut Outcome) {
    out.execution_id = response["execution_id"].as_str().map(str::to_owned);
    out.records_total = response["records_total"].as_u64().unwrap_or(0);
    for e in response["errors"].as_array().into_iter().flatten() {
        let code = e["code"].as_str().unwrap_or("?");
        if let Some(m) = e["message"].as_str() {
            out.messages.push(m.to_owned());
        }
        out.errors.push(match e["field"].as_str() {
            Some(f) => format!("{code} ({f})"),
            None => code.to_owned(),
        });
    }
    for l in response["limitations"].as_array().into_iter().flatten() {
        out.limitations.push(match l {
            Value::String(s) => s.clone(),
            other => other["code"]
                .as_str()
                .map_or_else(|| other.to_string(), str::to_owned),
        });
    }
}

/// Motus's MCP over `motus mcp stdio`, a child process this value owns and ends.
pub struct StdioMotus {
    child: Child,
    stdin: ChildStdin,
    replies: Receiver<String>,
    id: u64,
    wait: Duration,
}

impl StdioMotus {
    /// Starts `program mcp stdio` (with `home` as `MOTUS_HOME` when given) and opens the MCP session as `sounding`.
    ///
    /// # Errors
    /// When the program does not start or does not answer the handshake as Motus within `wait`.
    pub fn start(
        program: &Path,
        home: Option<&Path>,
        wait: Duration,
    ) -> Result<StdioMotus, AcquireError> {
        let mut cmd = Command::new(program);
        cmd.args(["mcp", "stdio"])
            .stdin(Piped::piped())
            .stdout(Piped::piped())
            .stderr(Piped::null());
        if let Some(h) = home {
            cmd.env("MOTUS_HOME", h);
        }
        let mut child = cmd
            .spawn()
            .map_err(|e| AcquireError::Transport(format!("{}: {e}", program.display())))?;
        let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            let _ = child.kill();
            return Err(AcquireError::Transport("sin entrada o salida".into()));
        };
        let (tx, replies) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        let mut m = StdioMotus {
            child,
            stdin,
            replies,
            id: 0,
            wait,
        };
        let init = m.ask(
            "initialize",
            json!({
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": { "name": CLIENT_NAME, "version": env!("CARGO_PKG_VERSION") }
            }),
        )?;
        if init["result"]["serverInfo"]["name"] != "motus" {
            return Err(AcquireError::Transport(
                "el programa no se presentó como motus".into(),
            ));
        }
        m.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))?;
        Ok(m)
    }

    fn send(&mut self, message: &Value) -> Result<(), AcquireError> {
        writeln!(self.stdin, "{message}")
            .and_then(|()| self.stdin.flush())
            .map_err(|e| AcquireError::Transport(e.to_string()))
    }

    fn ask(&mut self, method: &str, params: Value) -> Result<Value, AcquireError> {
        self.id = self
            .id
            .checked_add(1)
            .ok_or_else(|| AcquireError::Transport("ids agotados".into()))?;
        let id = self.id;
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }))?;
        let until = Instant::now() + self.wait;
        loop {
            let left = until
                .checked_duration_since(Instant::now())
                .ok_or_else(|| {
                    AcquireError::Transport(format!("{method}: sin respuesta a tiempo"))
                })?;
            let line = self.replies.recv_timeout(left).map_err(|_| {
                AcquireError::Transport(format!("{method}: sin respuesta a tiempo"))
            })?;
            let Ok(reply) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            if reply["id"] == json!(id) {
                if let Some(err) = reply.get("error") {
                    return Err(AcquireError::Transport(format!("{method}: {err}")));
                }
                return Ok(reply);
            }
        }
    }
}

impl Tools for StdioMotus {
    fn call(&mut self, tool: &str, arguments: Value) -> Result<Value, AcquireError> {
        let reply = self.ask(
            "tools/call",
            json!({ "name": tool, "arguments": arguments }),
        )?;
        let body = reply["result"]["content"][0]["text"]
            .as_str()
            .ok_or_else(|| AcquireError::Response(format!("{tool}: la respuesta no trae texto")))?;
        serde_json::from_str(body).map_err(|e| AcquireError::Response(format!("{tool}: {e}")))
    }
}

impl Drop for StdioMotus {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// What the person has to do for an acquisition Motus refused for a reason only the person can lift, in Spanish, with
/// Motus's own message; `None` when nothing is asked of the person.
#[must_use]
pub fn person_action(out: &Outcome) -> Option<String> {
    let has = |code: &str| {
        out.errors
            .iter()
            .any(|e| e == code || e.starts_with(&format!("{code} ")))
    };
    let what = if has("requester_not_admitted") {
        "Aprueba a Sounding en Motus (motus approvals approve <id>, o en su configuración \
         [acquisition.requesters] sounding = [\"gmail\", \"google_chat\", \"jira\"]) y vuelve a pedir la evidencia."
    } else if has("source_not_configured") {
        "Indica en la configuración de Motus la dirección de esa fuente ([acquisition.origins], por ejemplo la de Jira) \
         y vuelve a pedir la evidencia."
    } else {
        return None;
    };
    Some(if out.messages.is_empty() {
        what.to_owned()
    } else {
        format!("{what} Motus dice: {}", out.messages.join(" | "))
    })
}
