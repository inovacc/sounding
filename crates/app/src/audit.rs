//! Upload rows, log before send (Lumi spec `08` section 4.2, L4, L5): every request Sounding sends to the AI platform
//! is serialized once, the length and SHA-256 of those bytes and the data kinds it carries are committed to the local
//! index, and only then are the same bytes sent; the row is completed with the outcome, the response's size and the
//! duration. A commit that fails stops the request (`transport.audit_failed`). A row holds evidence, never content.
//!
//! As built (distances recorded in `docs/lumi/conformance/`): there is no confidentiality seam (L15, step 1), so every
//! text leaves as written; the data kinds are named by each caller.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Instant;

use serde_json::Value;
use sha2::{Digest, Sha256};

/// The provider every row names: the operator's AI platform.
pub(crate) const PROVIDER: &str = "ai.inovacc.dev";

static INDEX: OnceLock<PathBuf> = OnceLock::new();

/// Where the rows are written: the app's index, set once at start.
pub(crate) fn init(index_path: &Path) {
    let _ = INDEX.set(index_path.to_owned());
}

/// The platform's answer, read whole so its size is known.
pub(crate) struct Reply {
    pub(crate) status: u16,
    pub(crate) body: Vec<u8>,
}

impl Reply {
    pub(crate) fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }

    pub(crate) fn json(&self) -> Option<Value> {
        serde_json::from_slice(&self.body).ok()
    }

    pub(crate) fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

/// Why a request got no answer.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Failure {
    /// The upload row could not be committed; nothing was sent.
    Audit,
    Timeout,
    Unreachable,
}

impl Failure {
    /// The caller's message for a network failure; a failed commit always says so in its own words.
    pub(crate) fn or(self, message: &str) -> String {
        match self {
            Self::Audit => {
                "No se envió nada: Sounding no pudo registrar el envío en su índice local \
                            (transport.audit_failed)."
                    .to_owned()
            }
            Self::Timeout | Self::Unreachable => message.to_owned(),
        }
    }
}

/// Sends `request` (its address, headers and credential already set) with `body` as JSON, under an upload row, through
/// Sounding's blocking client ([`crate::net_config`]) within `options`.
///
/// # Errors
///
/// [`Failure::Audit`] when the row cannot be committed (nothing is sent); otherwise the network failure.
pub(crate) fn send(
    request: http::Request<net::Body>,
    options: net::RequestOptions,
    route: &str,
    model: &str,
    body: Option<&Value>,
    kinds: &[&str],
) -> Result<Reply, Failure> {
    let index = INDEX.get().ok_or(Failure::Audit)?;
    // A client that cannot be built sends nothing; no row is committed for it.
    let client = crate::net_config::blocking().map_err(|_| Failure::Unreachable)?;
    // kept to tell Lumi which key the platform refused; never logged
    let authorization = request.headers().get(http::header::AUTHORIZATION).cloned();
    let reply = send_with(index, &client, request, options, route, model, body, kinds);
    if let (Ok(reply), Some(authorization)) = (&reply, &authorization)
        && reply.status == 401
    {
        crate::lumi::authorization_rejected(authorization.as_bytes());
    }
    reply
}

#[expect(
    clippy::too_many_arguments,
    reason = "the row's fields and the request travel together"
)]
fn send_with(
    index_path: &Path,
    client: &net::BlockingClient,
    request: http::Request<net::Body>,
    options: net::RequestOptions,
    route: &str,
    model: &str,
    body: Option<&Value>,
    kinds: &[&str],
) -> Result<Reply, Failure> {
    let bytes = body.map(Value::to_string).unwrap_or_default().into_bytes();
    let (index, id) = commit(index_path, PROVIDER, model, route, &bytes, kinds)?;
    let started = Instant::now();
    let request = if body.is_some() {
        crate::net_config::with_json(request, bytes)
    } else {
        request
    };
    let result = client.send(request, options).and_then(|response| {
        let status = response.status().as_u16();
        match response.bytes() {
            Ok(b) => Ok(Reply {
                status,
                body: b.to_vec(),
            }),
            // a refusal stays a refusal even when its body is cut: the caller must see the 401
            Err(_) if status == 401 => Ok(Reply {
                status,
                body: Vec::new(),
            }),
            Err(e) => Err(e),
        }
    });
    let elapsed = started.elapsed().as_millis() as i64;
    let failure = |e: &net::Error| match e.kind() {
        net::Kind::Timeout(_) => Failure::Timeout,
        _ => Failure::Unreachable,
    };
    let (outcome, response_bytes) = match &result {
        Ok(reply) => (
            format!("http_{}", reply.status),
            Some(reply.body.len() as i64),
        ),
        Err(e) if failure(e) == Failure::Timeout => ("timeout".to_owned(), None),
        Err(_) => ("unreachable".to_owned(), None),
    };
    // A row left `committed` is the record that the request may have left; failing to complete it changes nothing.
    let _ = index.complete_upload(id, &outcome, response_bytes, elapsed);
    result.map_err(|e| failure(&e))
}

/// Commits the row of `bytes`, about to leave; the index it was written in, to complete it.
fn commit(
    index_path: &Path,
    provider: &str,
    model: &str,
    route: &str,
    bytes: &[u8],
    kinds: &[&str],
) -> Result<(index::Index, i64), Failure> {
    let sha256 = Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    let kinds = kinds.join(",");
    let index = index::Index::open(index_path).map_err(|_| Failure::Audit)?;
    let id = index
        .commit_upload(&index::UploadStart {
            provider,
            model,
            route,
            bytes: bytes.len() as i64,
            sha256: &sha256,
            kinds: &kinds,
        })
        .map_err(|_| Failure::Audit)?;
    Ok((index, id))
}

/// The provider of a peer crossing's row (spec `08` R-08.20); the peer's id goes in `model`, as `spec/14` writes it.
pub(crate) const PEER: &str = "peer";

/// The row of an answer to a paired agent, committed before the answer is returned (spec `08` R-08.20).
pub(crate) struct Answer {
    index: index::Index,
    id: i64,
    started: Instant,
}

/// Commits the row of `line`, the exact bytes about to be returned to agent `agent` for tool `tool`.
///
/// # Errors
///
/// [`Failure::Audit`] when the row cannot be committed: the answer must then not be returned.
pub(crate) fn commit_answer(
    agent: &str,
    tool: &str,
    line: &[u8],
    kinds: &[&str],
) -> Result<Answer, Failure> {
    let index = INDEX.get().ok_or(Failure::Audit)?;
    commit_answer_in(index, agent, tool, line, kinds)
}

fn commit_answer_in(
    index_path: &Path,
    agent: &str,
    tool: &str,
    line: &[u8],
    kinds: &[&str],
) -> Result<Answer, Failure> {
    let route = format!("lumi.call/{tool}");
    let (index, id) = commit(index_path, PEER, agent, &route, line, kinds)?;
    Ok(Answer {
        index,
        id,
        started: Instant::now(),
    })
}

impl Answer {
    /// Completes the row: `returned` once the line was written to the agent, `write_failed` when it could not be.
    pub(crate) fn complete(self, returned: bool) {
        let outcome = if returned { "returned" } else { "write_failed" };
        let elapsed = self.started.elapsed().as_millis() as i64;
        // A row left `committed` is the record that the answer may have left; failing to complete it changes nothing.
        let _ = self.index.complete_upload(self.id, outcome, None, elapsed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;

    /// A loopback server that answers one request with `{}` and returns the request body it received.
    fn one_request() -> (String, std::thread::JoinHandle<Vec<u8>>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let url = format!("http://{}/v1/test", listener.local_addr().expect("addr"));
        let server = std::thread::spawn(move || {
            let Ok((stream, _)) = listener.accept() else {
                return Vec::new();
            };
            let mut reader = BufReader::new(stream.try_clone().expect("clone"));
            let mut length = 0usize;
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                    break;
                }
                if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    length = v.trim().parse().unwrap_or(0);
                }
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).expect("body");
            let mut stream = stream;
            stream
                .write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\nconnection: close\r\n\r\n{}")
                .expect("answer");
            body
        });
        (url, server)
    }

    fn temp_index(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "sounding-audit-{name}-{}.sqlite",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        path
    }

    #[test]
    fn the_row_names_the_exact_bytes_sent_and_is_completed() {
        let (url, server) = one_request();
        let path = temp_index("sent");
        let body = serde_json::json!({ "model": "m-1", "text": "hola ñ" });
        let client = crate::net_config::blocking().expect("HTTP client");
        let reply = send_with(
            &path,
            &client,
            post(&url),
            net::RequestOptions::default(),
            "/v1/test",
            "m-1",
            Some(&body),
            &["conversation", "image"],
        )
        .expect("sent");
        assert!(reply.ok());
        let received = server.join().expect("server");
        let rows = index::Index::open(&path)
            .expect("index")
            .uploads(10)
            .expect("rows");
        let row = &rows[0];
        let digest: String = Sha256::digest(&received)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(row.sha256, digest);
        assert_eq!(row.bytes, received.len() as i64);
        assert_eq!(
            (row.model.as_str(), row.kinds.as_str()),
            ("m-1", "conversation,image")
        );
        assert_eq!(row.status, "completed");
        assert_eq!(row.outcome.as_deref(), Some("http_200"));
        assert_eq!(row.response_bytes, Some(2));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn an_answer_to_an_agent_has_its_row_before_it_is_returned() {
        let path = temp_index("answer");
        let line = b"{\"jsonrpc\":\"2.0\",\"id\":7,\"result\":{\"ok\":true}}\n";
        let answer =
            commit_answer_in(&path, "claude-code", "search", line, &["search"]).expect("committed");
        let read = || {
            index::Index::open(&path)
                .expect("index")
                .uploads(10)
                .expect("rows")
        };
        let before = read();
        assert_eq!(before.len(), 1);
        assert_eq!(before[0].status, "committed");
        answer.complete(true);
        let row = &read()[0];
        let digest: String = Sha256::digest(line)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(
            (
                row.provider.as_str(),
                row.model.as_str(),
                row.route.as_str()
            ),
            ("peer", "claude-code", "lumi.call/search")
        );
        assert_eq!(
            (row.bytes, row.sha256.as_str()),
            (line.len() as i64, digest.as_str())
        );
        assert_eq!(
            (
                row.status.as_str(),
                row.outcome.as_deref(),
                row.response_bytes
            ),
            ("completed", Some("returned"), None)
        );
        assert!(
            commit_answer_in(&std::env::temp_dir(), "claude-code", "search", line, &[]).is_err()
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn nothing_is_sent_when_the_row_cannot_be_committed() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        listener.set_nonblocking(true).expect("nonblocking");
        let url = format!("http://{}/v1/test", listener.local_addr().expect("addr"));
        // A directory is not a database: the commit fails.
        let dir = std::env::temp_dir();
        let client = crate::net_config::blocking().expect("HTTP client");
        let sent = send_with(
            &dir,
            &client,
            post(&url),
            net::RequestOptions::default(),
            "/v1/test",
            "",
            Some(&serde_json::json!({})),
            &[],
        );
        assert_eq!(sent.err(), Some(Failure::Audit));
        assert!(
            listener.accept().is_err(),
            "a connection reached the server"
        );
    }

    #[test]
    fn an_answer_that_does_not_come_is_a_timeout() {
        // Reads the request's head, then never answers: the request was sent and the answer does not come.
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let url = format!("http://{}/v1/test", listener.local_addr().expect("addr"));
        let server = std::thread::spawn(move || {
            use std::io::Read as _;
            let (mut stream, _) = listener.accept().expect("accept");
            let mut head = Vec::new();
            let mut byte = [0u8; 1];
            while !head.ends_with(b"\r\n\r\n") && stream.read(&mut byte).expect("read") == 1 {
                head.push(byte[0]);
            }
            (head, stream)
        });
        let path = temp_index("timeout");
        let client = crate::net_config::blocking().expect("HTTP client");
        let sent = send_with(
            &path,
            &client,
            post(&url),
            crate::net_config::total(std::time::Duration::from_millis(300)),
            "/v1/test",
            "",
            Some(&serde_json::json!({})),
            &[],
        );
        assert_eq!(sent.err(), Some(Failure::Timeout));
        let rows = index::Index::open(&path)
            .expect("index")
            .uploads(10)
            .expect("rows");
        assert_eq!(rows[0].outcome.as_deref(), Some("timeout"));
        let (head, _stream) = server.join().expect("server thread");
        assert!(
            head.starts_with(b"POST /v1/test HTTP/1.1\r\n"),
            "the server did not receive the request"
        );
        let _ = std::fs::remove_file(&path);
    }

    fn post(url: &str) -> http::Request<net::Body> {
        crate::net_config::request(http::Method::POST, url, "k-test", &[]).expect("request")
    }
}
