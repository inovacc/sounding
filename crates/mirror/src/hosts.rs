//! A minimal reader for the GitHub CLI's `hosts.yml`.
//!
//! It understands only the fixed shape `gh` writes: nested mappings by indentation, scalar
//! values, optional quotes, full-line and trailing comments. No sequences, anchors or
//! multi-line scalars. A value is addressed by its key path, e.g. `github.com`, `users`,
//! `alice`, `oauth_token`.

use std::collections::BTreeMap;
use std::fmt;

const SEPARATOR: &str = "\u{1f}";

/// Parsed `hosts.yml` scalars, keyed by path.
#[derive(Default)]
pub struct HostsConfig {
    values: BTreeMap<String, String>,
}

impl HostsConfig {
    /// Parses `text`. Lines it does not understand are ignored.
    #[must_use]
    pub fn parse(text: &str) -> Self {
        let mut values = BTreeMap::new();
        let mut stack: Vec<(usize, String)> = Vec::new();
        for raw in text.lines() {
            let trimmed = raw.trim_start_matches(' ');
            if trimmed.trim().is_empty() || trimmed.starts_with('#') || trimmed.starts_with("- ") {
                continue;
            }
            let indent = raw.len() - trimmed.len();
            let Some((key, value)) = split_key_value(trimmed.trim_end()) else {
                continue;
            };
            while stack.last().is_some_and(|(open, _)| *open >= indent) {
                stack.pop();
            }
            if !value.is_empty() {
                let mut path: Vec<&str> = stack.iter().map(|(_, name)| name.as_str()).collect();
                path.push(&key);
                values.insert(path.join(SEPARATOR), value);
            }
            stack.push((indent, key));
        }
        Self { values }
    }

    /// The scalar at `keys`, if present and non-null.
    #[must_use]
    pub fn get(&self, keys: &[&str]) -> Option<&str> {
        self.values.get(&keys.join(SEPARATOR)).map(String::as_str)
    }
}

// The file can hold an `oauth_token`, so the values are never printed.
impl fmt::Debug for HostsConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HostsConfig")
            .field("entries", &self.values.len())
            .finish()
    }
}

/// Splits `key: value` at the first colon that is followed by a space or ends the line, so a
/// key such as `ghe.local:8443` survives.
fn split_key_value(line: &str) -> Option<(String, String)> {
    let bytes = line.as_bytes();
    let colon = (0..bytes.len())
        .find(|&i| bytes[i] == b':' && bytes.get(i + 1).is_none_or(|next| *next == b' '))?;
    let key = unquote(line[..colon].trim());
    if key.is_empty() {
        return None;
    }
    let rest = line[colon + 1..].trim();
    let value = if let Some(quote) = rest.chars().next().filter(|c| *c == '"' || *c == '\'') {
        // A quoted scalar ends at its closing quote; a trailing `# comment` after it is not part of it.
        let inner = &rest[1..];
        inner
            .find(quote)
            .map_or_else(|| inner.to_owned(), |end| inner[..end].to_owned())
    } else {
        let without_comment = rest.find(" #").map_or(rest, |at| &rest[..at]);
        without_comment.trim().to_owned()
    };
    Some((key, value))
}

fn unquote(text: &str) -> String {
    for quote in ['"', '\''] {
        if text.len() >= 2 && text.starts_with(quote) && text.ends_with(quote) {
            return text[1..text.len() - 1].to_owned();
        }
    }
    text.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str =
        "github.com:\n    users:\n        alice:\n    git_protocol: https\n    user: alice\n";

    #[test]
    fn reads_the_gh_sample_shape() {
        let config = HostsConfig::parse(SAMPLE);
        assert_eq!(config.get(&["github.com", "user"]), Some("alice"));
        assert_eq!(config.get(&["github.com", "git_protocol"]), Some("https"));
        // `alice:` has no scalar, so it is a mapping with no value.
        assert_eq!(config.get(&["github.com", "users", "alice"]), None);
        assert_eq!(config.get(&["github.com", "oauth_token"]), None);
    }

    #[test]
    fn reads_nested_tokens_and_dedents_back_out() {
        let text = "github.com:\n    users:\n        alice:\n            oauth_token: gho_alice\n        bob:\n            oauth_token: gho_bob\n    oauth_token: gho_host\n    user: bob\n";
        let config = HostsConfig::parse(text);
        assert_eq!(
            config.get(&["github.com", "users", "alice", "oauth_token"]),
            Some("gho_alice")
        );
        assert_eq!(
            config.get(&["github.com", "users", "bob", "oauth_token"]),
            Some("gho_bob")
        );
        assert_eq!(config.get(&["github.com", "oauth_token"]), Some("gho_host"));
        assert_eq!(config.get(&["github.com", "user"]), Some("bob"));
    }

    #[test]
    fn handles_multiple_hosts_crlf_comments_and_quotes() {
        let text = "# managed by gh\r\ngithub.com:\r\n  user: \"alice\"  # active\r\n\r\nghe.example.com:\r\n  user: 'carol'\r\n  oauth_token: tok\r\n";
        let config = HostsConfig::parse(text);
        assert_eq!(config.get(&["github.com", "user"]), Some("alice"));
        assert_eq!(config.get(&["ghe.example.com", "user"]), Some("carol"));
        assert_eq!(config.get(&["ghe.example.com", "oauth_token"]), Some("tok"));
        assert_eq!(config.get(&["github.com", "oauth_token"]), None);
    }

    #[test]
    fn a_host_with_a_port_is_one_key() {
        let config = HostsConfig::parse("ghe.local:8443:\n  user: dave\n");
        assert_eq!(config.get(&["ghe.local:8443", "user"]), Some("dave"));
    }

    #[test]
    fn empty_and_garbage_input_yield_nothing() {
        assert_eq!(HostsConfig::parse("").get(&["github.com", "user"]), None);
        assert_eq!(
            HostsConfig::parse("not yaml at all\n- item\n").get(&["x"]),
            None
        );
    }

    #[test]
    fn debug_does_not_print_values() {
        let config = HostsConfig::parse("github.com:\n  oauth_token: gho_secret\n");
        assert!(!format!("{config:?}").contains("gho_secret"));
    }
}
