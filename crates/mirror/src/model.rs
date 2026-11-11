//! The data a mirror run produces. JSON field names match the Go original's `metadata.json`.

use std::fmt;

use serde::{Deserialize, Serialize};

/// One repository as discovered from the organization.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Repository {
    /// Short name, used as the directory name.
    pub name: String,
    /// `owner/name`.
    #[serde(rename = "nameWithOwner")]
    pub name_with_owner: String,
    /// The HTTPS clone URL.
    #[serde(rename = "cloneURL")]
    pub clone_url: String,
    /// The default branch, when GitHub reported one.
    #[serde(rename = "defaultBranch", skip_serializing_if = "String::is_empty")]
    pub default_branch: String,
    /// Whether the repository is private.
    pub private: bool,
    /// Whether the repository is archived.
    pub archived: bool,
    /// Whether the repository is a fork.
    pub fork: bool,
    /// Open issue count at discovery time.
    #[serde(rename = "openIssues")]
    pub open_issues: u32,
}

/// What a sync did to one repository.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// A new working copy was cloned (or would be, in a dry run).
    Cloned,
    /// An existing working copy was fetched and fast-forwarded (or would be).
    Updated,
    /// Nothing needed doing. Kept for metadata compatibility; the Go sync never produced it.
    Unchanged,
    /// The working copy has local state that a fast-forward must not touch; it was left alone.
    Conflict,
    /// A git command failed.
    Error,
    /// The caller asked for this repository to be skipped.
    Skipped,
    /// A previously mirrored repository the organization no longer lists. Kept for metadata
    /// compatibility; the Go sync never produced it.
    AbsentFromDiscovery,
}

impl Outcome {
    /// The snake_case name, as written to JSON.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cloned => "cloned",
            Self::Updated => "updated",
            Self::Unchanged => "unchanged",
            Self::Conflict => "conflict",
            Self::Error => "error",
            Self::Skipped => "skipped",
            Self::AbsentFromDiscovery => "absent_from_discovery",
        }
    }
}

impl fmt::Display for Outcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(self.as_str())
    }
}

/// The result of syncing one repository.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncResult {
    /// The repository this result is for.
    pub repository: Repository,
    /// Where the working copy lives (or would live).
    #[serde(skip_serializing_if = "String::is_empty", default)]
    pub path: String,
    /// What happened.
    pub outcome: Outcome,
    /// Human-readable detail; empty on a plain success.
    #[serde(skip_serializing_if = "String::is_empty", default)]
    pub message: String,
    /// `HEAD` after the sync, when it could be read.
    #[serde(rename = "localSHA", skip_serializing_if = "String::is_empty", default)]
    pub local_sha: String,
    /// The upstream tip after the sync, when it could be read.
    #[serde(
        rename = "remoteSHA",
        skip_serializing_if = "String::is_empty",
        default
    )]
    pub remote_sha: String,
}

impl SyncResult {
    /// A result with no message or SHAs.
    #[must_use]
    pub fn new(repository: Repository, path: String, outcome: Outcome) -> Self {
        Self {
            repository,
            path,
            outcome,
            message: String::new(),
            local_sha: String::new(),
            remote_sha: String::new(),
        }
    }
}

fn is_false(value: &bool) -> bool {
    !*value
}

/// The document written to `<dest>/<org>/metadata.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Metadata {
    /// The organization that was mirrored.
    pub organization: String,
    /// UTC time the run started writing results, as RFC 3339 with whole seconds.
    #[serde(rename = "generatedAt")]
    pub generated_at: String,
    /// One result per repository handled, in discovery order.
    pub repositories: Vec<SyncResult>,
    /// True when a repository cap stopped the run before every repository was processed, so the
    /// next run has work to continue.
    #[serde(skip_serializing_if = "is_false", default)]
    pub truncated: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outcome_serializes_as_snake_case() {
        let json = serde_json::to_string(&Outcome::AbsentFromDiscovery).expect("serialize");
        assert_eq!(json, "\"absent_from_discovery\"");
        let back: Outcome = serde_json::from_str("\"cloned\"").expect("deserialize");
        assert_eq!(back, Outcome::Cloned);
    }

    #[test]
    fn outcome_display_matches_json_name_and_pads() {
        assert_eq!(Outcome::Conflict.to_string(), "conflict");
        assert_eq!(format!("{:<9}|", Outcome::Error), "error    |");
    }

    #[test]
    fn metadata_uses_the_go_field_names_and_omits_empty_fields() {
        let repository = Repository {
            name: "api".into(),
            name_with_owner: "acme/api".into(),
            clone_url: "https://github.com/acme/api.git".into(),
            ..Repository::default()
        };
        let mut result = SyncResult::new(repository, "dest/acme/api".into(), Outcome::Cloned);
        result.local_sha = "abc".into();
        let metadata = Metadata {
            organization: "acme".into(),
            generated_at: "2026-11-10T00:00:00Z".into(),
            repositories: vec![result],
            truncated: false,
        };
        let json = serde_json::to_string(&metadata).expect("serialize");
        assert!(json.contains("\"generatedAt\":\"2026-11-10T00:00:00Z\""));
        assert!(json.contains("\"nameWithOwner\":\"acme/api\""));
        assert!(json.contains("\"cloneURL\""));
        assert!(json.contains("\"localSHA\":\"abc\""));
        assert!(!json.contains("remoteSHA"));
        assert!(!json.contains("message"));
        assert!(!json.contains("defaultBranch"));
        assert!(!json.contains("truncated"));

        let truncated = Metadata {
            truncated: true,
            ..metadata
        };
        let json = serde_json::to_string(&truncated).expect("serialize");
        assert!(json.contains("\"truncated\":true"));
    }
}
