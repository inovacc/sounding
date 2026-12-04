//! Sounding's one `net` configuration (inovacc-shared/net, `docs/designs/net-implementation-prompt.md` section 7.3):
//! every HTTPS call of the application goes through the [`net::Client`] or [`net::BlockingClient`] built here, once.
//! The public trust profile takes the bundled roots and the Windows certificate store, where a TLS-inspecting proxy
//! (Netskope, a corporate firewall) puts its own root; a failure is a named [`net::Error`].

use std::sync::OnceLock;
use std::time::Duration;

use http::HeaderValue;
use http::header::{AUTHORIZATION, CONTENT_TYPE};

/// The health check's bound: the platform answers it at once or not at all.
pub(crate) const HEALTH_TOTAL: Duration = Duration::from_secs(8);
/// A model call: a long answer takes minutes.
pub(crate) const CHAT_TOTAL: Duration = Duration::from_secs(180);
/// The key check, which runs no model.
pub(crate) const KEY_CHECK_TOTAL: Duration = Duration::from_secs(20);
/// The vector database and embeddings calls.
pub(crate) const EMBEDDINGS_TOTAL: Duration = Duration::from_secs(60);
/// The list of models.
pub(crate) const MODELS_TOTAL: Duration = Duration::from_secs(30);
/// The installer download.
pub(crate) const DOWNLOAD_TOTAL: Duration = Duration::from_secs(300);

static CLIENT: OnceLock<net::Client> = OnceLock::new();
static BLOCKING: OnceLock<net::BlockingClient> = OnceLock::new();

/// The configuration every client of Sounding is built from.
pub(crate) fn config() -> net::Config {
    net::Config::new(net::UserAgent::new("sounding", env!("CARGO_PKG_VERSION")))
        .trust(net::TrustProfile::Public)
        .provider(net::Provider::AwsLc)
        .proxy(net::ProxyMode::System)
        .timeouts(net::Timeouts::new(
            Duration::from_secs(20),
            Duration::from_secs(30),
        ))
}

/// The async client, built at the first call; a failed build is returned and tried again at the next call.
///
/// # Errors
///
/// The [`net::Error`] of the build.
pub(crate) fn client() -> Result<net::Client, net::Error> {
    if let Some(client) = CLIENT.get() {
        return Ok(client.clone());
    }
    let built = config().build()?;
    Ok(CLIENT.get_or_init(|| built).clone())
}

/// The blocking client, built at the first call like [`client`].
///
/// # Errors
///
/// The [`net::Error`] of the build.
pub(crate) fn blocking() -> Result<net::BlockingClient, net::Error> {
    if let Some(client) = BLOCKING.get() {
        return Ok(client.clone());
    }
    let built = config().build_blocking()?;
    Ok(BLOCKING.get_or_init(|| built).clone())
}

/// The options of one call bounded by `total`.
pub(crate) fn total(total: Duration) -> net::RequestOptions {
    net::RequestOptions::default().total(total)
}

/// A request of `method` to `url` carrying `key` as a bearer credential (marked sensitive, so it is never logged) and
/// `headers`; no body.
///
/// # Errors
///
/// The URL or a header value is not valid in a request.
pub(crate) fn request(
    method: http::Method,
    url: &str,
    key: &str,
    headers: &[(&str, &str)],
) -> Result<http::Request<net::Body>, http::Error> {
    let mut authorization = HeaderValue::try_from(format!("Bearer {key}"))?;
    authorization.set_sensitive(true);
    let mut builder = http::Request::builder()
        .method(method)
        .uri(url)
        .header(AUTHORIZATION, authorization);
    for (name, value) in headers {
        builder = builder.header(*name, *value);
    }
    builder.body(net::Body::empty())
}

/// `request` with `bytes` as its JSON body.
pub(crate) fn with_json(
    request: http::Request<net::Body>,
    bytes: Vec<u8>,
) -> http::Request<net::Body> {
    let (mut parts, _) = request.into_parts();
    parts
        .headers
        .insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    http::Request::from_parts(parts, net::Body::from(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_credential_is_sensitive_and_the_body_is_json() {
        let request = request(
            http::Method::POST,
            "https://api.inovacc.dev/ai/v1/chat/completions",
            "k-1",
            &[("X-Operation-Id", "op-1")],
        )
        .expect("request");
        let authorization = request.headers().get(AUTHORIZATION).expect("authorization");
        assert!(authorization.is_sensitive());
        assert_eq!(authorization, "Bearer k-1");
        assert_eq!(request.headers()["x-operation-id"], "op-1");
        let request = with_json(request, b"{}".to_vec());
        assert_eq!(request.headers()[CONTENT_TYPE], "application/json");
        assert!(request.headers().get(AUTHORIZATION).is_some());
    }

    #[test]
    fn the_json_body_is_the_bytes_given() {
        let ca = testkit::TestCa::generate();
        let server = testkit::TestServer::https(&ca, testkit::Leaf::Valid, testkit::Script::ok());
        let client = config()
            .trust(net::TrustProfile::PrivateCa(vec![ca.cert_der()]))
            .build_blocking()
            .expect("client");
        let body = br#"{"input":["uma frase"]}"#;
        let request = request(
            http::Method::POST,
            &server.url("/v1/embeddings"),
            "k-1",
            &[],
        )
        .expect("request");
        client
            .send(with_json(request, body.to_vec()), total(HEALTH_TOTAL))
            .expect("sent");
        let received = server.requests();
        assert_eq!(received.len(), 1);
        assert_eq!(received[0].line, "POST /v1/embeddings HTTP/1.1");
        assert_eq!(received[0].header("content-type"), Some("application/json"));
        assert_eq!(
            received[0].header("content-length"),
            Some(body.len().to_string().as_str())
        );
    }

    #[test]
    fn both_clients_are_built() {
        assert!(client().is_ok());
        assert!(blocking().is_ok());
    }
}
