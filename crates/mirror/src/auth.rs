//! Finding a GitHub token the way the GitHub CLI does, on Windows: environment variables, then
//! `hosts.yml`, then the Credential Manager entry `gh` stores through go-keyring.
//!
//! A token never appears in a `Debug` output or an error message.

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;

use crate::hosts::HostsConfig;

const KEYRING_BASE64_PREFIX: &str = "go-keyring-base64:";

/// A GitHub token. `Debug` is redacted; there is no `Display`.
#[derive(Clone, PartialEq, Eq)]
pub struct Token(String);

impl Token {
    /// Wraps a token value.
    #[must_use]
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// The secret itself. Call this only to hand it to the process or request that needs it.
    #[must_use]
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Token(<redacted>)")
    }
}

/// Where a token came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenSource {
    /// An environment variable, by name.
    Environment(String),
    /// A token stored in the GitHub CLI's `hosts.yml`.
    HostsFile,
    /// The Windows Credential Manager entry `gh` wrote.
    CredentialManager,
}

/// A resolved token with its account, when known.
#[derive(Debug, Clone)]
pub struct Resolved {
    /// The token.
    pub token: Token,
    /// The active account name; `None` for an environment token.
    pub user: Option<String>,
    /// Where the token was found.
    pub source: TokenSource,
}

/// Why a Credential Manager lookup failed.
#[derive(Debug, thiserror::Error)]
pub enum CredentialError {
    /// No such entry.
    #[error("credential not found")]
    NotFound,
    /// The store failed for another reason.
    #[error("{0}")]
    Failed(String),
}

/// Why no token could be resolved.
#[derive(Debug, thiserror::Error)]
pub enum AuthError {
    /// `gh` has no active account for the host and no environment token was set.
    #[error("no active GitHub CLI account configured for {host}; run gh auth login")]
    NoAccount {
        /// The host that was looked up.
        host: String,
    },
    /// `hosts.yml` exists but could not be read.
    #[error("read GitHub CLI config {path}: {source}")]
    Config {
        /// The file path.
        path: String,
        /// The I/O failure.
        source: io::Error,
    },
    /// The Credential Manager lookup failed.
    #[error("read GitHub CLI credentials for {user} on {host}: {source}")]
    Credential {
        /// The host.
        host: String,
        /// The account.
        user: String,
        /// The store's failure.
        source: CredentialError,
    },
    /// The stored value was not decodable.
    #[error("GitHub CLI keyring credential for {user} on {host} is not decodable ({reason})")]
    Decode {
        /// The host.
        host: String,
        /// The account.
        user: String,
        /// A fixed description; never derived from the value.
        reason: &'static str,
    },
    /// The stored value was empty.
    #[error("GitHub CLI credential for {user} on {host} is empty; run gh auth login")]
    Empty {
        /// The host.
        host: String,
        /// The account.
        user: String,
    },
}

type EnvLookup = Box<dyn Fn(&str) -> Option<String>>;
type FileReader = Box<dyn Fn(&Path) -> io::Result<String>>;
type KeyringGet = Box<dyn Fn(&str, &str) -> Result<String, CredentialError>>;

/// Resolves a token. Environment, file and Credential Manager access are injected so the order
/// can be tested without touching the machine.
pub struct Resolver {
    env: EnvLookup,
    read_file: FileReader,
    keyring_get: KeyringGet,
}

impl fmt::Debug for Resolver {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Resolver").finish_non_exhaustive()
    }
}

impl Resolver {
    /// Builds a resolver from its three lookups. `keyring_get(service, account)` mirrors the Go
    /// code: service `gh:<host>`, account the user or `""` for the fallback entry.
    pub fn new<E, F, K>(env: E, read_file: F, keyring_get: K) -> Self
    where
        E: Fn(&str) -> Option<String> + 'static,
        F: Fn(&Path) -> io::Result<String> + 'static,
        K: Fn(&str, &str) -> Result<String, CredentialError> + 'static,
    {
        Self {
            env: Box::new(env),
            read_file: Box::new(read_file),
            keyring_get: Box::new(keyring_get),
        }
    }

    /// The real process environment, file system and Windows Credential Manager.
    #[must_use]
    pub fn system() -> Self {
        Self::new(
            |name| std::env::var(name).ok(),
            |path| std::fs::read_to_string(path),
            system_keyring_get,
        )
    }

    /// Finds a token for `host` (`github.com` or an enterprise host).
    ///
    /// Order: `GH_TOKEN`, `GITHUB_TOKEN` (the enterprise variants for other hosts); then
    /// `hosts.yml` (`<host>.users.<user>.oauth_token`, then `<host>.oauth_token`); then the
    /// Credential Manager entry for the active user, falling back to the host-only entry.
    ///
    /// # Errors
    /// [`AuthError`] when nothing yields a token.
    pub fn resolve(&self, host: &str) -> Result<Resolved, AuthError> {
        for name in token_environment_variables(host) {
            if let Some(value) = (self.env)(name) {
                let value = value.trim();
                if !value.is_empty() {
                    return Ok(Resolved {
                        token: Token::new(value),
                        user: None,
                        source: TokenSource::Environment((*name).to_owned()),
                    });
                }
            }
        }

        let config = self.load_hosts()?;
        let user = config
            .get(&[host, "user"])
            .filter(|u| !u.is_empty())
            .map(str::to_owned);
        let user_token = user
            .as_deref()
            .and_then(|name| config.get(&[host, "users", name, "oauth_token"]))
            .filter(|token| !token.is_empty());
        if let Some(token) = user_token {
            return Ok(Resolved {
                token: Token::new(token),
                user: user.clone(),
                source: TokenSource::HostsFile,
            });
        }
        if let Some(token) = config.get(&[host, "oauth_token"]).filter(|t| !t.is_empty()) {
            return Ok(Resolved {
                token: Token::new(token),
                user,
                source: TokenSource::HostsFile,
            });
        }
        let Some(user) = user else {
            return Err(AuthError::NoAccount {
                host: host.to_owned(),
            });
        };

        let service = format!("gh:{host}");
        let value = match (self.keyring_get)(&service, &user) {
            Ok(value) => value,
            Err(_) => (self.keyring_get)(&service, "").map_err(|source| AuthError::Credential {
                host: host.to_owned(),
                user: user.clone(),
                source,
            })?,
        };
        let token = decode_keyring_value(&value).map_err(|reason| AuthError::Decode {
            host: host.to_owned(),
            user: user.clone(),
            reason,
        })?;
        if token.is_empty() {
            return Err(AuthError::Empty {
                host: host.to_owned(),
                user,
            });
        }
        Ok(Resolved {
            token: Token::new(token),
            user: Some(user),
            source: TokenSource::CredentialManager,
        })
    }

    fn hosts_path(&self) -> Option<PathBuf> {
        let non_empty = |name: &str| (self.env)(name).filter(|value| !value.trim().is_empty());
        if let Some(dir) = non_empty("GH_CONFIG_DIR") {
            return Some(PathBuf::from(dir).join("hosts.yml"));
        }
        non_empty("APPDATA")
            .map(|appdata| PathBuf::from(appdata).join("GitHub CLI").join("hosts.yml"))
    }

    fn load_hosts(&self) -> Result<HostsConfig, AuthError> {
        let Some(path) = self.hosts_path() else {
            return Ok(HostsConfig::default());
        };
        match (self.read_file)(&path) {
            Ok(text) => Ok(HostsConfig::parse(&text)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(HostsConfig::default()),
            Err(source) => Err(AuthError::Config {
                path: path.to_string_lossy().into_owned(),
                source,
            }),
        }
    }
}

fn token_environment_variables(host: &str) -> &'static [&'static str] {
    if host == "github.com" {
        &["GH_TOKEN", "GITHUB_TOKEN"]
    } else {
        &["GH_ENTERPRISE_TOKEN", "GITHUB_ENTERPRISE_TOKEN"]
    }
}

/// Strips and decodes go-keyring's `go-keyring-base64:` wrapper; any other value is returned
/// as is. The reason is a fixed string because a decoder's own message can quote input bytes.
fn decode_keyring_value(value: &str) -> Result<String, &'static str> {
    let Some(encoded) = value.strip_prefix(KEYRING_BASE64_PREFIX) else {
        return Ok(value.to_owned());
    };
    let bytes = STANDARD.decode(encoded).map_err(|_| "not valid base64")?;
    String::from_utf8(bytes).map_err(|_| "not valid UTF-8")
}

/// Reads a credential `gh` stored with go-keyring. On Windows go-keyring's target name is
/// `<service>:<account>`, which is not keyring-rs's default, so the target is given explicitly.
fn system_keyring_get(service: &str, account: &str) -> Result<String, CredentialError> {
    let target = format!("{service}:{account}");
    // Only the target name locates the credential on Windows; the user attribute is a label
    // and must not be empty, so the fallback entry borrows the service name.
    let label = if account.is_empty() { service } else { account };
    let entry = keyring::Entry::new_with_target(&target, service, label)
        .map_err(|error| CredentialError::Failed(error.to_string()))?;
    // Not `get_password`: keyring-rs decodes the Windows blob as UTF-16, while go-keyring writes UTF-8 bytes, so
    // `get_password` returned a garbled token that GitHub rejected with 401 (seen 2026-11-11 against a real gh login).
    match entry.get_secret() {
        Ok(bytes) => credential_blob_text(&bytes).ok_or_else(|| {
            CredentialError::Failed("stored credential is not valid text".to_owned())
        }),
        Err(keyring::Error::NoEntry) => Err(CredentialError::NotFound),
        Err(error) => Err(CredentialError::Failed(error.to_string())),
    }
}

/// The text of a Credential Manager blob: UTF-8 as go-keyring (`gh`) writes it, else UTF-16LE as keyring-rs and
/// most Windows tools write it.
fn credential_blob_text(bytes: &[u8]) -> Option<String> {
    if let Ok(text) = std::str::from_utf8(bytes)
        && !text.contains('\0')
    {
        return Some(text.to_owned());
    }
    if !bytes.len().is_multiple_of(2) {
        return None;
    }
    let (pairs, _) = bytes.as_chunks::<2>();
    let units: Vec<u16> = pairs.iter().map(|pair| u16::from_le_bytes(*pair)).collect();
    String::from_utf16(&units).ok()
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};

    use super::*;

    #[test]
    fn a_utf8_blob_as_go_keyring_writes_it_is_read_as_is() {
        assert_eq!(credential_blob_text(b"abc123").as_deref(), Some("abc123"));
    }

    #[test]
    fn a_utf16_blob_is_decoded() {
        let bytes: Vec<u8> = "abc123".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(credential_blob_text(&bytes).as_deref(), Some("abc123"));
    }

    #[test]
    fn an_odd_length_non_utf8_blob_is_rejected() {
        assert_eq!(credential_blob_text(&[0xff, 0xfe, 0x00]), None);
    }

    fn env_from(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> + 'static {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        move |name| map.get(name).cloned()
    }

    fn file_with(text: &'static str) -> impl Fn(&Path) -> io::Result<String> + 'static {
        move |_| Ok(text.to_owned())
    }

    fn no_file(_: &Path) -> io::Result<String> {
        Err(io::Error::new(io::ErrorKind::NotFound, "missing"))
    }

    fn no_keyring(_: &str, _: &str) -> Result<String, CredentialError> {
        Err(CredentialError::NotFound)
    }

    fn encoded(token: &str) -> String {
        format!("{KEYRING_BASE64_PREFIX}{}", STANDARD.encode(token))
    }

    #[test]
    fn reads_the_active_gh_account_from_the_credential_manager() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&calls);
        let resolver = Resolver::new(
            env_from(&[("APPDATA", "C:\\Users\\me\\AppData\\Roaming")]),
            file_with("github.com:\n    user: octocat\n"),
            move |service, account| {
                seen.lock()
                    .expect("lock")
                    .push((service.to_owned(), account.to_owned()));
                Ok(encoded("gho_example_token"))
            },
        );
        let resolved = resolver.resolve("github.com").expect("resolve");
        assert_eq!(resolved.token.expose(), "gho_example_token");
        assert_eq!(resolved.user.as_deref(), Some("octocat"));
        assert_eq!(resolved.source, TokenSource::CredentialManager);
        assert_eq!(
            *calls.lock().expect("lock"),
            vec![("gh:github.com".to_owned(), "octocat".to_owned())]
        );
    }

    #[test]
    fn environment_wins_in_order_and_skips_blank_values() {
        let both = Resolver::new(
            env_from(&[("GH_TOKEN", " first "), ("GITHUB_TOKEN", "second")]),
            no_file,
            no_keyring,
        );
        let resolved = both.resolve("github.com").expect("resolve");
        assert_eq!(resolved.token.expose(), "first");
        assert_eq!(resolved.source, TokenSource::Environment("GH_TOKEN".into()));
        assert_eq!(resolved.user, None);

        let blank = Resolver::new(
            env_from(&[("GH_TOKEN", "   "), ("GITHUB_TOKEN", "second")]),
            no_file,
            no_keyring,
        );
        let resolved = blank.resolve("github.com").expect("resolve");
        assert_eq!(resolved.token.expose(), "second");
        assert_eq!(
            resolved.source,
            TokenSource::Environment("GITHUB_TOKEN".into())
        );
    }

    #[test]
    fn enterprise_hosts_use_enterprise_variables_only() {
        let resolver = Resolver::new(
            env_from(&[("GH_TOKEN", "dotcom"), ("GITHUB_ENTERPRISE_TOKEN", "ghe")]),
            no_file,
            no_keyring,
        );
        let resolved = resolver.resolve("ghe.example.com").expect("resolve");
        assert_eq!(resolved.token.expose(), "ghe");
        assert_eq!(
            resolved.source,
            TokenSource::Environment("GITHUB_ENTERPRISE_TOKEN".into())
        );
    }

    #[test]
    fn hosts_file_per_user_token_beats_host_token_and_keyring() {
        let text = "github.com:\n    users:\n        alice:\n            oauth_token: gho_alice\n    oauth_token: gho_host\n    user: alice\n";
        let resolver = Resolver::new(
            env_from(&[("GH_CONFIG_DIR", "C:\\cfg")]),
            file_with(text),
            |_, _| panic!("keyring must not be consulted"),
        );
        let resolved = resolver.resolve("github.com").expect("resolve");
        assert_eq!(resolved.token.expose(), "gho_alice");
        assert_eq!(resolved.user.as_deref(), Some("alice"));
        assert_eq!(resolved.source, TokenSource::HostsFile);
    }

    #[test]
    fn hosts_file_host_level_token_is_used_when_no_per_user_token() {
        let text = "github.com:\n    oauth_token: gho_host\n    user: alice\n";
        let resolver = Resolver::new(
            env_from(&[("GH_CONFIG_DIR", "C:\\cfg")]),
            file_with(text),
            no_keyring,
        );
        let resolved = resolver.resolve("github.com").expect("resolve");
        assert_eq!(resolved.token.expose(), "gho_host");
        assert_eq!(resolved.user.as_deref(), Some("alice"));
    }

    #[test]
    fn credential_manager_falls_back_to_the_host_only_entry() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&calls);
        let resolver = Resolver::new(
            env_from(&[("GH_CONFIG_DIR", "C:\\cfg")]),
            file_with("github.com:\n    user: octocat\n"),
            move |_service, account| {
                seen.lock().expect("lock").push(account.to_owned());
                if account.is_empty() {
                    Ok("plain-token".to_owned())
                } else {
                    Err(CredentialError::NotFound)
                }
            },
        );
        let resolved = resolver.resolve("github.com").expect("resolve");
        assert_eq!(resolved.token.expose(), "plain-token");
        assert_eq!(
            *calls.lock().expect("lock"),
            vec!["octocat".to_owned(), String::new()]
        );
    }

    #[test]
    fn credential_failure_reports_the_fallback_error_without_a_token() {
        let resolver = Resolver::new(
            env_from(&[("GH_CONFIG_DIR", "C:\\cfg")]),
            file_with("github.com:\n    user: octocat\n"),
            no_keyring,
        );
        let error = resolver.resolve("github.com").expect_err("must fail");
        assert!(matches!(error, AuthError::Credential { .. }));
        assert!(error.to_string().contains("octocat"));
    }

    #[test]
    fn no_account_and_no_file_is_a_clear_error() {
        let resolver = Resolver::new(env_from(&[("APPDATA", "C:\\a")]), no_file, no_keyring);
        let error = resolver.resolve("github.com").expect_err("must fail");
        assert!(matches!(error, AuthError::NoAccount { .. }));
        assert!(error.to_string().contains("gh auth login"));
    }

    #[test]
    fn unreadable_config_is_an_error_not_an_empty_config() {
        let resolver = Resolver::new(
            env_from(&[("APPDATA", "C:\\a")]),
            |_: &Path| Err(io::Error::new(io::ErrorKind::PermissionDenied, "denied")),
            no_keyring,
        );
        assert!(matches!(
            resolver.resolve("github.com"),
            Err(AuthError::Config { .. })
        ));
    }

    #[test]
    fn config_path_prefers_gh_config_dir_then_appdata() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let record = |seen: Arc<Mutex<Vec<PathBuf>>>| {
            move |path: &Path| {
                seen.lock().expect("lock").push(path.to_path_buf());
                Err(io::Error::new(io::ErrorKind::NotFound, "missing"))
            }
        };
        let both = Resolver::new(
            env_from(&[("GH_CONFIG_DIR", "C:\\cfg"), ("APPDATA", "C:\\app")]),
            record(Arc::clone(&seen)),
            no_keyring,
        );
        let _ = both.resolve("github.com");
        let appdata_only = Resolver::new(
            env_from(&[("APPDATA", "C:\\app")]),
            record(Arc::clone(&seen)),
            no_keyring,
        );
        let _ = appdata_only.resolve("github.com");
        let paths = seen.lock().expect("lock").clone();
        assert_eq!(paths[0], PathBuf::from("C:\\cfg").join("hosts.yml"));
        assert_eq!(
            paths[1],
            PathBuf::from("C:\\app")
                .join("GitHub CLI")
                .join("hosts.yml")
        );
    }

    #[test]
    fn keyring_values_decode_base64_or_pass_through() {
        assert_eq!(
            decode_keyring_value(&encoded("gho_abc")).as_deref(),
            Ok("gho_abc")
        );
        assert_eq!(
            decode_keyring_value("gho_plain").as_deref(),
            Ok("gho_plain")
        );
    }

    #[test]
    fn bad_base64_fails_without_echoing_the_value() {
        let reason = decode_keyring_value("go-keyring-base64:!!!secret!!!").expect_err("must fail");
        assert!(!reason.contains("secret"));
    }

    #[test]
    fn empty_credential_is_rejected() {
        let resolver = Resolver::new(
            env_from(&[("GH_CONFIG_DIR", "C:\\cfg")]),
            file_with("github.com:\n    user: octocat\n"),
            |_, _| Ok(encoded("")),
        );
        assert!(matches!(
            resolver.resolve("github.com"),
            Err(AuthError::Empty { .. })
        ));
    }

    #[test]
    fn token_and_resolved_debug_are_redacted() {
        let resolved = Resolved {
            token: Token::new("gho_secret"),
            user: None,
            source: TokenSource::HostsFile,
        };
        assert!(!format!("{resolved:?}").contains("gho_secret"));
        assert!(!format!("{:?}", Token::new("gho_secret")).contains("gho_secret"));
    }
}
