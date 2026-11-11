//! Talking to the GitHub REST API: a rate-limit-aware GET, repository discovery and the
//! rate-limit budget.
//!
//! The HTTP layer is a trait ([`HttpGet`]) so discovery and the wait logic are tested with
//! scripted responses. The token only ever lives inside [`ReqwestGetter`] and is sent as a
//! sensitive `Authorization` header; it is not part of any error or `Debug` output.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::BoxError;
use crate::auth::Token;
use crate::clock::{Clock, SystemClock};
use crate::model::Repository;
use crate::retry::exponential_backoff;
use crate::sync::RepositorySource;

const DEFAULT_MAX_ATTEMPTS: u32 = 5;
const DEFAULT_MAX_WAIT: Duration = Duration::from_secs(15 * 60);
const BACKOFF_BASE: Duration = Duration::from_secs(1);
const BACKOFF_CEILING: Duration = Duration::from_secs(60);
const PAGE_SIZE: usize = 100;

/// Why a GitHub call failed.
#[derive(Debug, thiserror::Error)]
pub enum GithubError {
    /// The HTTP client could not be built.
    #[error("build HTTP client: {0}")]
    Client(String),
    /// The request did not complete.
    #[error("GET {path}: {message}")]
    Transport {
        /// The request path.
        path: String,
        /// What went wrong, without the URL's credentials (there are none) or any header.
        message: String,
    },
    /// GitHub answered with a non-success status.
    #[error("GET {path}: HTTP {status}{detail}")]
    Status {
        /// The request path.
        path: String,
        /// The HTTP status.
        status: u16,
        /// `: <message>` from the response body, or empty.
        detail: String,
    },
    /// The response was not the expected JSON.
    #[error("GET {path}: decode response: {message}")]
    Decode {
        /// The request path.
        path: String,
        /// The decoder's description.
        message: String,
    },
    /// Honouring a rate limit would block longer than the configured maximum. Failing loudly
    /// beats hanging silently.
    #[error("rate limit wait of {wait_secs}s exceeds the maximum of {max_secs}s")]
    WaitTooLong {
        /// The wait that was asked for.
        wait_secs: u64,
        /// The configured cap.
        max_secs: u64,
    },
    /// Listing an organization's repositories failed.
    #[error("list repositories for {organization}: {source}")]
    ListRepositories {
        /// The organization.
        organization: String,
        /// The underlying failure.
        source: Box<GithubError>,
    },
}

/// A response reduced to what the callers read. Header names are stored lowercase.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResponse {
    /// The HTTP status code.
    pub status: u16,
    headers: BTreeMap<String, String>,
    /// The body as text.
    pub body: String,
}

impl HttpResponse {
    /// A response with no headers.
    #[must_use]
    pub fn new(status: u16, body: impl Into<String>) -> Self {
        Self {
            status,
            headers: BTreeMap::new(),
            body: body.into(),
        }
    }

    /// Adds a header (name matched case-insensitively).
    #[must_use]
    pub fn with_header(mut self, name: &str, value: &str) -> Self {
        self.headers
            .insert(name.to_ascii_lowercase(), value.to_owned());
        self
    }

    /// A header's value, if present.
    #[must_use]
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .get(&name.to_ascii_lowercase())
            .map(String::as_str)
    }

    fn header_u64(&self, name: &str) -> Option<u64> {
        self.header(name)?.trim().parse().ok()
    }

    fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }
}

/// A GET against the API. `path` is relative to the API root, e.g. `rate_limit`.
pub trait HttpGet {
    /// Performs the request.
    ///
    /// # Errors
    /// [`GithubError::Transport`] when no response arrived; any HTTP status is a response, not an
    /// error.
    fn get(&self, path: &str) -> Result<HttpResponse, GithubError>;
}

/// The real client: `reqwest` blocking, bearer token, GitHub's headers, 30 s timeout.
#[derive(Debug)]
pub struct ReqwestGetter {
    client: reqwest::blocking::Client,
    base_url: String,
    token: Token,
}

impl ReqwestGetter {
    /// A client for `host` (`github.com` uses `api.github.com`; any other host uses
    /// `https://<host>/api/v3/`).
    ///
    /// # Errors
    /// [`GithubError::Client`] when the TLS client cannot be built.
    pub fn new(host: &str, token: Token) -> Result<Self, GithubError> {
        let client = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(30))
            .user_agent("sounding-mirror")
            .build()
            .map_err(|error| GithubError::Client(error.without_url().to_string()))?;
        let base_url = if host == "github.com" {
            "https://api.github.com/".to_owned()
        } else {
            format!("https://{host}/api/v3/")
        };
        Ok(Self {
            client,
            base_url,
            token,
        })
    }
}

impl HttpGet for ReqwestGetter {
    fn get(&self, path: &str) -> Result<HttpResponse, GithubError> {
        let transport = |error: reqwest::Error| GithubError::Transport {
            path: path.to_owned(),
            message: error.without_url().to_string(),
        };
        let response = self
            .client
            .get(format!("{}{path}", self.base_url))
            .bearer_auth(self.token.expose())
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .send()
            .map_err(transport)?;

        let status = response.status().as_u16();
        let mut reply = HttpResponse::new(status, String::new());
        for (name, value) in response.headers() {
            if let Ok(value) = value.to_str() {
                reply = reply.with_header(name.as_str(), value);
            }
        }
        reply.body = response.text().map_err(transport)?;
        Ok(reply)
    }
}

type NotifyFn = Arc<dyn Fn(&str, Duration) + Send + Sync>;

/// Wraps an [`HttpGet`] and waits out GitHub's throttling, blocking the thread.
///
/// A 429, or a 403 carrying `Retry-After` or `X-RateLimit-Remaining: 0`, waits for `Retry-After`,
/// else until `X-RateLimit-Reset`, else backs off exponentially (1 s doubling to 60 s). A 5xx and a
/// transport failure back off the same way. At most 5 attempts; a single wait over 15 minutes is
/// refused with [`GithubError::WaitTooLong`]. When attempts run out the last response is returned
/// for the caller to judge.
pub struct RateLimited<G> {
    inner: G,
    clock: Arc<dyn Clock>,
    max_attempts: u32,
    max_wait: Duration,
    notify: Option<NotifyFn>,
}

impl<G: HttpGet> RateLimited<G> {
    /// Wraps `inner` with the defaults and the real clock.
    #[must_use]
    pub fn new(inner: G) -> Self {
        Self {
            inner,
            clock: Arc::new(SystemClock::new()),
            max_attempts: DEFAULT_MAX_ATTEMPTS,
            max_wait: DEFAULT_MAX_WAIT,
            notify: None,
        }
    }

    /// Replaces the clock (tests use a fake).
    #[must_use]
    pub fn with_clock(mut self, clock: Arc<dyn Clock>) -> Self {
        self.clock = clock;
        self
    }

    /// Sets the attempt count, the first try included; values below 1 mean 1.
    #[must_use]
    pub fn with_max_attempts(mut self, attempts: u32) -> Self {
        self.max_attempts = attempts.max(1);
        self
    }

    /// Sets the cap on a single wait.
    #[must_use]
    pub fn with_max_wait(mut self, max_wait: Duration) -> Self {
        self.max_wait = max_wait;
        self
    }

    /// Calls `notify(reason, wait)` before each wait so a caller can show it instead of
    /// appearing hung.
    #[must_use]
    pub fn with_notify(mut self, notify: impl Fn(&str, Duration) + Send + Sync + 'static) -> Self {
        self.notify = Some(Arc::new(notify));
        self
    }

    fn pause(&self, reason: &str, delay: Duration) {
        if delay.is_zero() {
            return;
        }
        if let Some(notify) = &self.notify {
            notify(reason, delay);
        }
        self.clock.sleep(delay);
    }

    /// Whether a response should be retried, after how long, and why.
    fn plan(&self, response: &HttpResponse, attempt: u32) -> Option<(Duration, String)> {
        match response.status {
            429 => Some(self.throttle_delay(response, attempt, "GitHub returned 429")),
            403 if is_rate_limited(response) => {
                Some(self.throttle_delay(response, attempt, "GitHub rate limit reached"))
            }
            status if status >= 500 => Some((
                backoff(attempt),
                format!("GitHub returned {status}, retrying"),
            )),
            _ => None,
        }
    }

    fn throttle_delay(
        &self,
        response: &HttpResponse,
        attempt: u32,
        reason: &str,
    ) -> (Duration, String) {
        if let Some(seconds) = response.header_u64("retry-after").filter(|s| *s > 0) {
            return (
                Duration::from_secs(seconds),
                format!("{reason}, honouring retry-after"),
            );
        }
        if let Some(reset) = response.header_u64("x-ratelimit-reset") {
            let wait = reset.saturating_sub(self.clock.unix_now());
            if wait > 0 {
                return (
                    Duration::from_secs(wait),
                    format!("{reason}, waiting for the reset"),
                );
            }
        }
        (backoff(attempt), format!("{reason}, backing off"))
    }
}

impl<G: HttpGet> HttpGet for RateLimited<G> {
    fn get(&self, path: &str) -> Result<HttpResponse, GithubError> {
        let mut attempt = 1;
        loop {
            match self.inner.get(path) {
                Err(error) => {
                    if attempt >= self.max_attempts {
                        return Err(error);
                    }
                    self.pause(
                        &format!("request failed ({error}), retrying"),
                        backoff(attempt),
                    );
                }
                Ok(response) => {
                    let Some((delay, reason)) = self.plan(&response, attempt) else {
                        return Ok(response);
                    };
                    if attempt >= self.max_attempts {
                        return Ok(response);
                    }
                    if delay > self.max_wait {
                        return Err(GithubError::WaitTooLong {
                            wait_secs: delay.as_secs(),
                            max_secs: self.max_wait.as_secs(),
                        });
                    }
                    self.pause(&reason, delay);
                }
            }
            attempt += 1;
        }
    }
}

/// Tells a throttled 403 from a permission error without reading the body.
fn is_rate_limited(response: &HttpResponse) -> bool {
    response
        .header("retry-after")
        .is_some_and(|value| !value.is_empty())
        || response.header_u64("x-ratelimit-remaining") == Some(0)
}

fn backoff(attempt: u32) -> Duration {
    exponential_backoff(attempt, BACKOFF_BASE, BACKOFF_CEILING)
}

/// The core REST budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct CoreRateLimit {
    /// Requests allowed per window.
    #[serde(default)]
    pub limit: u64,
    /// Requests used so far.
    #[serde(default)]
    pub used: u64,
    /// Requests left.
    #[serde(default)]
    pub remaining: u64,
    /// Unix time the window resets.
    #[serde(default)]
    pub reset: u64,
}

#[derive(Deserialize)]
struct RateLimitPayload {
    resources: RateLimitResources,
}

#[derive(Deserialize)]
struct RateLimitResources {
    core: CoreRateLimit,
}

#[derive(Deserialize)]
struct RepositoryRow {
    name: String,
    full_name: String,
    clone_url: String,
    #[serde(default)]
    default_branch: Option<String>,
    #[serde(default)]
    private: bool,
    #[serde(default)]
    archived: bool,
    #[serde(default)]
    fork: bool,
    #[serde(default)]
    open_issues_count: u32,
}

/// Lists an organization's repositories and reads the rate-limit budget.
#[derive(Debug)]
pub struct GithubSource<G> {
    client: G,
}

impl<G: HttpGet> GithubSource<G> {
    /// Wraps a client, normally `RateLimited<ReqwestGetter>`.
    #[must_use]
    pub fn new(client: G) -> Self {
        Self { client }
    }

    /// The authenticated account's core budget (`GET /rate_limit`, which does not spend it).
    ///
    /// # Errors
    /// [`GithubError`] when the call or its decoding fails.
    pub fn rate_limit(&self) -> Result<CoreRateLimit, GithubError> {
        let payload: RateLimitPayload = self.get_json("rate_limit")?;
        Ok(payload.resources.core)
    }

    fn get_json<T: DeserializeOwned>(&self, path: &str) -> Result<T, GithubError> {
        let response = self.client.get(path)?;
        if !response.is_success() {
            return Err(GithubError::Status {
                path: path.to_owned(),
                status: response.status,
                detail: status_detail(&response.body),
            });
        }
        serde_json::from_str(&response.body).map_err(|error| GithubError::Decode {
            path: path.to_owned(),
            message: error.to_string(),
        })
    }

    fn list(&self, organization: &str) -> Result<Vec<Repository>, GithubError> {
        let escaped = path_escape(organization);
        let mut repositories = Vec::new();
        for page in 1.. {
            let path = format!("orgs/{escaped}/repos?per_page={PAGE_SIZE}&page={page}&type=all");
            let rows: Vec<RepositoryRow> = self.get_json(&path)?;
            let count = rows.len();
            repositories.extend(rows.into_iter().map(|row| Repository {
                name: row.name,
                name_with_owner: row.full_name,
                clone_url: row.clone_url,
                default_branch: row.default_branch.unwrap_or_default(),
                private: row.private,
                archived: row.archived,
                fork: row.fork,
                open_issues: row.open_issues_count,
            }));
            if count < PAGE_SIZE {
                break;
            }
        }
        Ok(repositories)
    }
}

impl<G: HttpGet> RepositorySource for GithubSource<G> {
    fn list_repositories(&self, organization: &str) -> Result<Vec<Repository>, BoxError> {
        self.list(organization).map_err(|source| {
            Box::new(GithubError::ListRepositories {
                organization: organization.to_owned(),
                source: Box::new(source),
            }) as BoxError
        })
    }
}

/// GitHub's error bodies carry a `message`; it is safe to show and says why.
fn status_detail(body: &str) -> String {
    serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|value| {
            value
                .get("message")
                .and_then(|m| m.as_str())
                .map(str::to_owned)
        })
        .map(|message| format!(": {}", message.chars().take(200).collect::<String>()))
        .unwrap_or_default()
}

/// Percent-encodes everything but RFC 3986 unreserved characters.
fn path_escape(segment: &str) -> String {
    let mut escaped = String::with_capacity(segment.len());
    for byte in segment.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                escaped.push(char::from(byte))
            }
            other => escaped.push_str(&format!("%{other:02X}")),
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::VecDeque;

    use super::*;
    use crate::test_support::FakeClock;

    /// Answers from a queue and records the paths asked for.
    struct ScriptedGetter {
        script: RefCell<VecDeque<Result<HttpResponse, GithubError>>>,
        paths: RefCell<Vec<String>>,
    }

    impl ScriptedGetter {
        fn new(script: Vec<Result<HttpResponse, GithubError>>) -> Self {
            Self {
                script: RefCell::new(script.into()),
                paths: RefCell::new(Vec::new()),
            }
        }

        fn paths(&self) -> Vec<String> {
            self.paths.borrow().clone()
        }
    }

    impl HttpGet for ScriptedGetter {
        fn get(&self, path: &str) -> Result<HttpResponse, GithubError> {
            self.paths.borrow_mut().push(path.to_owned());
            self.script.borrow_mut().pop_front().unwrap_or_else(|| {
                Err(GithubError::Transport {
                    path: path.to_owned(),
                    message: "script exhausted".into(),
                })
            })
        }
    }

    impl HttpGet for &ScriptedGetter {
        fn get(&self, path: &str) -> Result<HttpResponse, GithubError> {
            (**self).get(path)
        }
    }

    fn ok(body: &str) -> Result<HttpResponse, GithubError> {
        Ok(HttpResponse::new(200, body))
    }

    fn limited(getter: &ScriptedGetter) -> (RateLimited<&ScriptedGetter>, Arc<FakeClock>) {
        let clock = Arc::new(FakeClock::new(1_000));
        (
            RateLimited::new(getter).with_clock(Arc::clone(&clock) as Arc<dyn Clock>),
            clock,
        )
    }

    fn rows(count: usize, prefix: &str) -> String {
        let items: Vec<String> = (0..count)
            .map(|i| {
                format!(
                    "{{\"name\":\"{prefix}{i}\",\"full_name\":\"acme/{prefix}{i}\",\"clone_url\":\"https://github.com/acme/{prefix}{i}.git\"}}"
                )
            })
            .collect();
        format!("[{}]", items.join(","))
    }

    #[test]
    fn lists_and_maps_organization_repositories() {
        let body = r#"[
            {"name":"private-api","full_name":"inovacc/private-api","clone_url":"https://github.com/inovacc/private-api.git","default_branch":"main","private":true,"archived":false,"fork":false,"open_issues_count":7},
            {"name":"legacy","full_name":"inovacc/legacy","clone_url":"https://github.com/inovacc/legacy.git","default_branch":"master","private":false,"archived":true,"fork":true}
        ]"#;
        let getter = ScriptedGetter::new(vec![ok(body)]);
        let repositories = GithubSource::new(&getter)
            .list_repositories("inovacc")
            .expect("list");

        assert_eq!(repositories.len(), 2);
        assert_eq!(repositories[0].name_with_owner, "inovacc/private-api");
        assert!(repositories[0].private);
        assert_eq!(
            repositories[0].clone_url,
            "https://github.com/inovacc/private-api.git"
        );
        assert_eq!(repositories[0].open_issues, 7);
        assert_eq!(repositories[1].default_branch, "master");
        assert!(repositories[1].archived && repositories[1].fork);
        assert_eq!(
            getter.paths(),
            vec!["orgs/inovacc/repos?per_page=100&page=1&type=all"]
        );
    }

    #[test]
    fn follows_pages_until_a_short_page() {
        let getter = ScriptedGetter::new(vec![ok(&rows(100, "a")), ok(&rows(2, "b"))]);
        let repositories = GithubSource::new(&getter)
            .list_repositories("acme")
            .expect("list");
        assert_eq!(repositories.len(), 102);
        assert_eq!(repositories[100].name, "b0");
        assert_eq!(
            getter.paths(),
            vec![
                "orgs/acme/repos?per_page=100&page=1&type=all",
                "orgs/acme/repos?per_page=100&page=2&type=all"
            ]
        );
    }

    #[test]
    fn a_null_default_branch_is_empty() {
        let body = r#"[{"name":"x","full_name":"a/x","clone_url":"u","default_branch":null}]"#;
        let getter = ScriptedGetter::new(vec![ok(body)]);
        let repositories = GithubSource::new(&getter)
            .list_repositories("a")
            .expect("list");
        assert_eq!(repositories[0].default_branch, "");
    }

    #[test]
    fn a_non_success_status_is_an_error_with_github_message() {
        let getter = ScriptedGetter::new(vec![Ok(HttpResponse::new(
            404,
            r#"{"message":"Not Found"}"#,
        ))]);
        let error = GithubSource::new(&getter)
            .list_repositories("ghost")
            .expect_err("must fail");
        let text = error.to_string();
        assert!(text.contains("ghost"), "{text}");
        let source = error.source().expect("has source").to_string();
        assert!(source.contains("HTTP 404: Not Found"), "{source}");
    }

    #[test]
    fn organization_names_are_path_escaped() {
        assert_eq!(path_escape("a b/c"), "a%20b%2Fc");
        assert_eq!(path_escape("Inova-cc_1.x"), "Inova-cc_1.x");
    }

    #[test]
    fn rate_limit_reads_the_core_budget() {
        let body = r#"{"resources":{"core":{"limit":5000,"used":12,"remaining":4988,"reset":1700000000},"search":{"limit":30,"used":0,"remaining":30,"reset":1}}}"#;
        let getter = ScriptedGetter::new(vec![ok(body)]);
        let core = GithubSource::new(&getter).rate_limit().expect("rate limit");
        assert_eq!(
            core,
            CoreRateLimit {
                limit: 5000,
                used: 12,
                remaining: 4988,
                reset: 1_700_000_000
            }
        );
        assert_eq!(getter.paths(), vec!["rate_limit"]);
    }

    #[test]
    fn a_429_honours_retry_after() {
        let getter = ScriptedGetter::new(vec![
            Ok(HttpResponse::new(429, "").with_header("Retry-After", "7")),
            ok("[]"),
        ]);
        let (client, clock) = limited(&getter);
        let response = client.get("x").expect("get");
        assert_eq!(response.status, 200);
        assert_eq!(clock.sleeps(), vec![Duration::from_secs(7)]);
        assert_eq!(getter.paths().len(), 2);
    }

    #[test]
    fn a_403_with_no_budget_waits_for_the_reset_header() {
        let getter = ScriptedGetter::new(vec![
            Ok(HttpResponse::new(403, "")
                .with_header("x-ratelimit-remaining", "0")
                .with_header("x-ratelimit-reset", "1030")),
            ok("[]"),
        ]);
        let (client, clock) = limited(&getter);
        assert_eq!(client.get("x").expect("get").status, 200);
        assert_eq!(clock.sleeps(), vec![Duration::from_secs(30)]);
    }

    #[test]
    fn a_plain_403_is_a_permission_error_and_is_not_retried() {
        let getter = ScriptedGetter::new(vec![Ok(HttpResponse::new(
            403,
            r#"{"message":"Forbidden"}"#,
        ))]);
        let (client, clock) = limited(&getter);
        assert_eq!(client.get("x").expect("get").status, 403);
        assert!(clock.sleeps().is_empty());
        assert_eq!(getter.paths().len(), 1);
    }

    #[test]
    fn a_wait_beyond_the_cap_fails_loudly() {
        let getter = ScriptedGetter::new(vec![Ok(
            HttpResponse::new(429, "").with_header("retry-after", "901")
        )]);
        let (client, clock) = limited(&getter);
        let error = client.get("x").expect_err("must fail");
        assert!(matches!(
            error,
            GithubError::WaitTooLong {
                wait_secs: 901,
                max_secs: 900
            }
        ));
        assert!(clock.sleeps().is_empty());
    }

    #[test]
    fn a_wait_of_exactly_the_cap_is_taken() {
        let getter = ScriptedGetter::new(vec![
            Ok(HttpResponse::new(429, "").with_header("retry-after", "900")),
            ok("[]"),
        ]);
        let (client, clock) = limited(&getter);
        assert!(client.get("x").is_ok());
        assert_eq!(clock.sleeps(), vec![Duration::from_secs(900)]);
    }

    #[test]
    fn throttling_without_signals_backs_off_and_stops_after_five_attempts() {
        let getter = ScriptedGetter::new(
            (0..5)
                .map(|_| Ok(HttpResponse::new(429, "slow down")))
                .collect(),
        );
        let (client, clock) = limited(&getter);
        let response = client.get("x").expect("last response is returned");
        assert_eq!(response.status, 429);
        assert_eq!(getter.paths().len(), 5);
        let sleeps: Vec<u64> = clock.sleeps().iter().map(Duration::as_secs).collect();
        assert_eq!(sleeps, vec![1, 2, 4, 8]);
    }

    #[test]
    fn server_errors_and_transport_failures_are_retried() {
        let getter = ScriptedGetter::new(vec![
            Ok(HttpResponse::new(502, "")),
            Err(GithubError::Transport {
                path: "x".into(),
                message: "reset".into(),
            }),
            ok("[]"),
        ]);
        let (client, clock) = limited(&getter);
        assert_eq!(client.get("x").expect("get").status, 200);
        assert_eq!(
            clock.sleeps(),
            vec![Duration::from_secs(1), Duration::from_secs(2)]
        );
    }

    #[test]
    fn notify_hears_each_wait() {
        let getter = ScriptedGetter::new(vec![
            Ok(HttpResponse::new(429, "").with_header("retry-after", "3")),
            ok("[]"),
        ]);
        let heard = Arc::new(std::sync::Mutex::new(Vec::new()));
        let sink = Arc::clone(&heard);
        let clock = Arc::new(FakeClock::new(0));
        let client = RateLimited::new(&getter)
            .with_clock(clock as Arc<dyn Clock>)
            .with_notify(move |reason, wait| {
                sink.lock().expect("lock").push((reason.to_owned(), wait))
            });
        client.get("x").expect("get");
        let heard = heard.lock().expect("lock");
        assert_eq!(heard.len(), 1);
        assert!(heard[0].0.contains("retry-after"));
        assert_eq!(heard[0].1, Duration::from_secs(3));
    }

    #[test]
    fn errors_and_debug_output_carry_no_token() {
        let getter =
            ReqwestGetter::new("github.com", Token::new("gho_secret_value")).expect("client");
        assert!(!format!("{getter:?}").contains("gho_secret_value"));
    }
}
