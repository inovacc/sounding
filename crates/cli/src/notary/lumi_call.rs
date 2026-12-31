//! The console's one question to Lumi: the window's native Gemini route on the operator's platform, with the key of
//! the Windows Credential Manager, read per call and never printed, returned or put in an error. One request: no
//! retry, no tools, no history. An error answer's body is never read.

use std::time::{Duration, Instant};

use serde_json::{Value, json};

// The same values as the window's (crates/app/src/lumi.rs).
const BASE_URL: &str = "https://api.inovacc.dev/ai";
const NATIVE_ROUTE: &str = "kb-media";
const SERVICE: &str = "sounding";
/// The service the key was saved under before the rename. Deprecated.
const LEGACY_SERVICE: &str = "d-coder";
const USER: &str = "ai.inovacc.dev";

const MAX_TOKENS: u32 = 1500;

const NO_KEY: &str = "sin clave guardada";
const KEY_REFUSED: &str = "clave rechazada";
const NO_NETWORK: &str = "sin red";
const TOO_SLOW: &str = "tardó demasiado";
const UNREADABLE: &str = "respuesta ilegible";

/// Asks Lumi `question` under `system` and gives the text of the answer. Blocks its caller for at most about
/// `limit`, connection included.
///
/// # Errors
///
/// A short reason in closed words; it never holds the key or anything the platform wrote.
pub(super) fn ask(system: &str, question: &str, limit: Duration) -> Result<String, String> {
    let started = Instant::now();
    let key = stored_key(|service| keyring::Entry::new(service, USER)?.get_password())?;
    let client = config(limit).build().map_err(|e| of_kind(e.kind()))?;
    let request = request(&key, body(system, question).to_string().into_bytes())?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| NO_NETWORK.to_owned())?;
    let left = limit.saturating_sub(started.elapsed());
    let answered = runtime.block_on(async {
        tokio::time::timeout(left, send(&client, request))
            .await
            .unwrap_or_else(|_| Err(TOO_SLOW.to_owned()))
    });
    // dropping the runtime would wait for a name lookup still running, past the limit
    runtime.shutdown_background();
    text_of(&answered?)
}

fn config(limit: Duration) -> net::Config {
    net::Config::new(net::UserAgent::new("sounding", env!("CARGO_PKG_VERSION")))
        .trust(net::TrustProfile::Public)
        .provider(net::Provider::AwsLc)
        .proxy(net::ProxyMode::System)
        .timeouts(net::Timeouts::new(limit, limit).deadline(limit))
        // the default retries a request that carries an operation id: one request only
        .retry(net::RetryPolicy::none())
}

/// Whether a key is stored; never the key.
pub(crate) fn has_key() -> Result<(), String> {
    stored_key(|service| keyring::Entry::new(service, USER)?.get_password()).map(|_| ())
}

/// Asks the platform's public health address, with no key, and waits for at most `limit`.
pub(crate) fn platform(limit: Duration) -> Result<(), String> {
    let client = config(limit)
        .build_blocking()
        .map_err(|e| of_kind(e.kind()))?;
    let request = http::Request::get(format!("{BASE_URL}/v1/health"))
        .body(net::Body::empty())
        .map_err(|_| NO_NETWORK.to_owned())?;
    let status = client
        .send(request, net::RequestOptions::default())
        .map_err(|e| of_kind(e.kind()))?
        .status();
    if status.is_success() {
        Ok(())
    } else {
        Err(of_status(status.as_u16()))
    }
}

async fn send(client: &net::Client, request: http::Request<net::Body>) -> Result<Value, String> {
    let response = client
        .send(request, net::RequestOptions::default())
        .await
        .map_err(|e| of_kind(e.kind()))?;
    let status = response.status();
    if !status.is_success() {
        return Err(of_status(status.as_u16()));
    }
    let bytes = response.bytes().await.map_err(|e| of_kind(e.kind()))?;
    serde_json::from_slice(&bytes).map_err(|_| UNREADABLE.to_owned())
}

fn request(key: &str, bytes: Vec<u8>) -> Result<http::Request<net::Body>, String> {
    let mut authorization =
        http::HeaderValue::try_from(format!("Bearer {key}")).map_err(|_| KEY_REFUSED.to_owned())?;
    authorization.set_sensitive(true);
    http::Request::builder()
        .method(http::Method::POST)
        .uri(format!(
            "{BASE_URL}/v1/native/{NATIVE_ROUTE}/models/{NATIVE_ROUTE}:generateContent"
        ))
        .header(http::header::AUTHORIZATION, authorization)
        .header(http::header::CONTENT_TYPE, "application/json")
        .header("X-Operation-Id", operation_id())
        .body(net::Body::from(bytes))
        .map_err(|_| NO_NETWORK.to_owned())
}

/// The stored key as the window reads it: the current service, else the deprecated one.
fn stored_key(read: impl Fn(&str) -> Result<String, keyring::Error>) -> Result<String, String> {
    let mut found = read(SERVICE);
    if matches!(found, Err(keyring::Error::NoEntry)) {
        found = read(LEGACY_SERVICE);
        if found.is_ok() {
            eprintln!(
                "lumi: the key is under the deprecated service {LEGACY_SERVICE}; save it under {SERVICE}"
            );
        }
    }
    match found {
        Ok(v) if !v.trim().is_empty() => Ok(v.trim().to_owned()),
        _ => Err(NO_KEY.to_owned()),
    }
}

/// A fresh operation id (`sounding-` and 16 hexadecimal digits): the platform replays a repeat of the same id
/// instead of charging it twice.
fn operation_id() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos()),
    );
    format!("sounding-{:016x}", h.finish())
}

/// The request's body: the instruction, the one question and the bounds of the answer.
fn body(system: &str, question: &str) -> Value {
    json!({
        "systemInstruction": { "parts": [{ "text": system }] },
        "contents": [{ "role": "user", "parts": [{ "text": question }] }],
        "generationConfig": { "maxOutputTokens": MAX_TOKENS, "temperature": 0 },
    })
}

/// The text of the first candidate, its parts joined.
fn text_of(answer: &Value) -> Result<String, String> {
    let text: String = answer["candidates"][0]["content"]["parts"]
        .as_array()
        .map(|parts| parts.iter().filter_map(|p| p["text"].as_str()).collect())
        .unwrap_or_default();
    match text.trim() {
        "" => Err(UNREADABLE.to_owned()),
        said => Ok(said.to_owned()),
    }
}

/// The reason of an answer that is not a success.
fn of_status(status: u16) -> String {
    match status {
        401 | 403 => KEY_REFUSED.to_owned(),
        other => format!("el servicio respondió {other}"),
    }
}

/// The reason of a call that got no answer.
fn of_kind(kind: net::Kind) -> String {
    match kind {
        net::Kind::Timeout(_) => TOO_SLOW.to_owned(),
        _ => NO_NETWORK.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_body_holds_the_instruction_the_question_and_the_bounds() {
        let body = body("ordena", "¿qué sigue?");
        assert_eq!(body["systemInstruction"]["parts"][0]["text"], "ordena");
        assert_eq!(body["contents"].as_array().map(Vec::len), Some(1));
        assert_eq!(body["contents"][0]["role"], "user");
        assert_eq!(body["contents"][0]["parts"][0]["text"], "¿qué sigue?");
        assert_eq!(body["generationConfig"]["maxOutputTokens"], 1500);
        assert_eq!(body["generationConfig"]["temperature"], 0);
        assert!(body.get("tools").is_none());
    }

    #[test]
    fn the_text_of_an_answer_joins_its_parts() {
        let answer = json!({ "candidates": [{ "content": { "parts": [
            { "text": "Primero " }, { "functionCall": {} }, { "text": "la prueba.\n" }
        ] } }] });
        assert_eq!(text_of(&answer), Ok("Primero la prueba.".to_owned()));
    }

    #[test]
    fn an_answer_with_no_text_is_unreadable() {
        for answer in [
            json!({}),
            json!({ "candidates": [] }),
            json!({ "candidates": [{ "finishReason": "MAX_TOKENS", "content": {} }] }),
            json!({ "candidates": [{ "content": { "parts": "no" } }] }),
            json!({ "candidates": [{ "content": { "parts": [{ "text": " \n" }] } }] }),
        ] {
            assert_eq!(text_of(&answer), Err(UNREADABLE.to_owned()), "{answer}");
        }
    }

    #[test]
    fn a_status_becomes_its_reason() {
        assert_eq!(of_status(401), "clave rechazada");
        assert_eq!(of_status(403), "clave rechazada");
        assert_eq!(of_status(402), "el servicio respondió 402");
        assert_eq!(of_status(503), "el servicio respondió 503");
    }

    #[test]
    fn a_failure_without_an_answer_is_slow_or_no_network() {
        assert_eq!(
            of_kind(net::Kind::Timeout(net::TimeoutKind::Total)),
            "tardó demasiado"
        );
        assert_eq!(of_kind(net::Kind::Connect), "sin red");
    }

    fn holding(current: Option<&'static str>, old: Option<&'static str>) -> Result<String, String> {
        stored_key(|service| {
            let held = if service == SERVICE { current } else { old };
            held.map(str::to_owned).ok_or(keyring::Error::NoEntry)
        })
    }

    #[test]
    fn the_stored_value_is_the_current_one_else_the_deprecated_one() {
        assert_eq!(
            holding(Some(" de ahora\n"), Some("de antes")),
            Ok("de ahora".to_owned())
        );
        assert_eq!(holding(None, Some("de antes")), Ok("de antes".to_owned()));
        assert_eq!(holding(None, None), Err(NO_KEY.to_owned()));
        assert_eq!(
            holding(Some("  "), Some("de antes")),
            Err(NO_KEY.to_owned())
        );
    }

    #[test]
    fn each_operation_id_is_new_and_shaped_as_the_platform_expects() {
        let (first, second) = (operation_id(), operation_id());
        assert_ne!(first, second);
        let digits = first.strip_prefix("sounding-").unwrap_or_default();
        assert_eq!(digits.len(), 16);
        assert!(digits.bytes().all(|b| b.is_ascii_hexdigit()));
    }
}
